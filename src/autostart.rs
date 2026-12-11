//! Start with Windows: one `HKCU\...\Run` entry per data folder.
//!
//! The entry launches the GUI minimised to the tray and passes `--data-dir` explicitly,
//! because a Run entry starts with an unrelated working directory and the Windows data folder
//! defaults to the working directory. Each GUI instance (one per data folder, e.g. one per
//! account) owns the entry of its own folder, so several accounts all come back after a reboot.
//!
//! The planning helpers are platform independent so they stay testable; only the registry
//! access is Windows specific. Registry calls can block, so callers run [`sync`] on a worker
//! thread, never on the UI thread.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Registry key (under `HKEY_CURRENT_USER`) Windows reads for per-user startup programs.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Value name used for the instance whose data folder is the install folder.
const DEFAULT_VALUE_NAME: &str = "ctdozlite";

/// What [`sync`] should do with the Run entry of one data folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunEntryPlan {
    /// Store this command line under the value name.
    Write(String),
    /// Delete the value (setting turned off).
    Remove,
    /// Setting is on but the executable lives in a Cargo `target` folder: never register a
    /// development binary for startup.
    SkipDevelopmentBuild,
}

/// A path as shown to the user and written to the registry: Windows `canonicalize` yields
/// `\\?\C:\...`, which Run-entry parsers and humans do not expect.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{share}");
    }
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

/// Latest requested autostart value plus a lock that serialises registry writes.
///
/// Toggling quickly starts several writer threads. Each one records the new value first and
/// then applies whatever value is latest while holding the lock, so the last write always
/// matches the last toggle even when threads finish out of order.
pub struct LatestSetting {
    desired: AtomicU8,
    apply_lock: Mutex<()>,
    /// When the newest write failed (`None` after a success), so the UI thread can retry it.
    failed_at: Mutex<Option<Instant>>,
}

impl LatestSetting {
    pub const fn new() -> Self {
        Self {
            desired: AtomicU8::new(0),
            apply_lock: Mutex::new(()),
            failed_at: Mutex::new(None),
        }
    }

    /// Records `enabled` as the newest request. Call before spawning the writer.
    pub fn request(&self, enabled: bool) {
        self.desired
            .store(if enabled { 2 } else { 1 }, Ordering::Release);
    }

    /// Runs `apply` with the newest requested value, one writer at a time.
    pub fn apply_latest<R>(&self, apply: impl FnOnce(bool) -> R) -> Option<R> {
        let _guard = self
            .apply_lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match self.desired.load(Ordering::Acquire) {
            0 => None,
            value => Some(apply(value == 2)),
        }
    }

    /// Records whether the write just applied failed. Call it inside [`Self::apply_latest`]:
    /// writes are serialised there, so the flag always describes the newest write.
    pub fn record_write(&self, failed: bool) {
        *self.failed_at() = failed.then(Instant::now);
    }

    /// Returns `true` once, `delay` after a failed write, so the caller retries it exactly once
    /// per failure instead of every frame.
    pub fn retry_due(&self, delay: Duration) -> bool {
        let mut failed_at = self.failed_at();
        match *failed_at {
            Some(at) if at.elapsed() >= delay => {
                *failed_at = None;
                true
            }
            _ => false,
        }
    }

    fn failed_at(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.failed_at
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl Default for LatestSetting {
    fn default() -> Self {
        Self::new()
    }
}

/// Process-wide request slot used by the GUI autostart writer threads.
pub static LATEST: LatestSetting = LatestSetting::new();

fn comparable(path: &Path) -> String {
    display_path(path)
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// FNV-1a, 64-bit: stable across Rust releases, so old and new builds agree on value names.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Run value name for the instance that stores its data in `data_dir`: the plain app name for
/// the install-folder instance, `ctdozlite-<hash>` for every other folder.
pub fn run_value_name(exe: &Path, data_dir: &Path) -> String {
    let exe_dir = exe.parent().unwrap_or(exe);
    if comparable(exe_dir) == comparable(data_dir) {
        DEFAULT_VALUE_NAME.to_string()
    } else {
        format!(
            "{DEFAULT_VALUE_NAME}-{:08x}",
            fnv1a(comparable(data_dir).as_bytes()) as u32
        )
    }
}

/// Wrap `text` in double quotes for a Windows command line. Backslashes before the closing
/// quote are doubled so a drive root such as `D:\` is not read as an escaped `"`.
fn quote_arg(text: &str) -> String {
    let trailing = text.len() - text.trim_end_matches('\\').len();
    format!("\"{text}{}\"", "\\".repeat(trailing))
}

/// Command line stored in the Run entry.
pub fn run_command(exe: &Path, data_dir: &Path) -> String {
    format!(
        "{} --gui --minimized --data-dir {}",
        quote_arg(&display_path(exe)),
        quote_arg(&display_path(data_dir))
    )
}

/// True when `exe` sits below a folder named `target` (a `cargo run` / `cargo build` binary).
pub fn is_development_build(exe: &Path) -> bool {
    exe.components().any(|c| {
        c.as_os_str()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case("target"))
    })
}

/// Decide the registry change for the current setting.
pub fn plan(enabled: bool, exe: &Path, data_dir: &Path) -> (String, RunEntryPlan) {
    let name = run_value_name(exe, data_dir);
    let plan = if !enabled {
        RunEntryPlan::Remove
    } else if is_development_build(exe) {
        RunEntryPlan::SkipDevelopmentBuild
    } else {
        RunEntryPlan::Write(run_command(exe, data_dir))
    };
    (name, plan)
}

/// Result of a [`sync`] call, for logging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncOutcome {
    Written,
    AlreadyCurrent,
    Removed,
    NothingToRemove,
    SkippedDevelopmentBuild,
    /// Registry autostart is only implemented for Windows.
    Unsupported,
}

/// Apply the setting to the Run entry of the current executable and data folder.
///
/// # Errors
/// Returns the Windows error text when the registry cannot be read or written.
pub fn sync_current(enabled: bool, data_dir: &Path) -> Result<SyncOutcome, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let data_dir: PathBuf =
        std::fs::canonicalize(data_dir).unwrap_or_else(|_| data_dir.to_path_buf());
    let (name, plan) = plan(enabled, &exe, &data_dir);
    apply(&name, &plan)
}

#[cfg(windows)]
fn apply(name: &str, plan: &RunEntryPlan) -> Result<SyncOutcome, String> {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    if matches!(plan, RunEntryPlan::SkipDevelopmentBuild) {
        return Ok(SyncOutcome::SkippedDevelopmentBuild);
    }
    let key_path = wide(RUN_KEY);
    let value_name = wide(name);
    let mut key: HKEY = std::ptr::null_mut();
    // SAFETY: all pointers reference live, nul-terminated UTF-16 buffers or a valid out slot;
    // the opened key is closed below on every path.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW failed: {status}"));
    }

    let read_current = || -> Option<String> {
        let mut len: u32 = 0;
        // SAFETY: `key` is open; a null data pointer asks only for the byte length.
        let probe = unsafe {
            RegQueryValueExW(
                key,
                value_name.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut len,
            )
        };
        if probe != ERROR_SUCCESS || len == 0 {
            return None;
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        let mut buf_len = len;
        // SAFETY: `buf` holds at least `buf_len` bytes.
        let read = unsafe {
            RegQueryValueExW(
                key,
                value_name.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                buf.as_mut_ptr().cast::<u8>(),
                &mut buf_len,
            )
        };
        if read != ERROR_SUCCESS {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    };

    let result = match plan {
        RunEntryPlan::Write(command) => {
            if read_current().as_deref() == Some(command.as_str()) {
                Ok(SyncOutcome::AlreadyCurrent)
            } else {
                let data = wide(command);
                // SAFETY: `data` is a nul-terminated UTF-16 buffer; the byte count includes it.
                let status = unsafe {
                    RegSetValueExW(
                        key,
                        value_name.as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr().cast::<u8>(),
                        (data.len() * 2) as u32,
                    )
                };
                if status == ERROR_SUCCESS {
                    Ok(SyncOutcome::Written)
                } else {
                    Err(format!("RegSetValueExW failed: {status}"))
                }
            }
        }
        RunEntryPlan::Remove => {
            // SAFETY: `key` is open and `value_name` is nul-terminated.
            let status = unsafe { RegDeleteValueW(key, value_name.as_ptr()) };
            match status {
                ERROR_SUCCESS => Ok(SyncOutcome::Removed),
                ERROR_FILE_NOT_FOUND => Ok(SyncOutcome::NothingToRemove),
                other => Err(format!("RegDeleteValueW failed: {other}")),
            }
        }
        RunEntryPlan::SkipDevelopmentBuild => Ok(SyncOutcome::SkippedDevelopmentBuild),
    };
    // SAFETY: `key` was opened above and is not used afterwards.
    unsafe { RegCloseKey(key) };
    result
}

#[cfg(not(windows))]
fn apply(_name: &str, _plan: &RunEntryPlan) -> Result<SyncOutcome, String> {
    Ok(SyncOutcome::Unsupported)
}
