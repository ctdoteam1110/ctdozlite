//! Per-attachment download state and detection of files that were already saved.
//!
//! The chat cards show progress, the saved path and an "open folder" action from
//! [`FileDownloadState`]. After a download finishes, [`find_identical_download`] looks for an
//! earlier copy (same name or a ` (N)` collision variant) with byte-identical content, so
//! repeated clicks and app restarts never keep `name (1).zip` copies of the same file. Name and
//! size only narrow the candidates; reuse requires equal content, so two different attachments
//! that share a name and size are never confused.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Minimum gap between two progress events sent to the GUI for one download.
pub const PROGRESS_REPORT_INTERVAL: Duration = Duration::from_millis(150);

/// Rate limiter for download progress events, so a fast stream does not flood the UI channel.
#[derive(Debug)]
pub struct ProgressThrottle {
    interval: Duration,
    last_report: Instant,
}

impl ProgressThrottle {
    /// Starts the clock now: the first report is allowed once `interval` has passed.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_report: Instant::now(),
        }
    }

    /// Returns `true` (and restarts the clock) when a progress event may be sent now.
    pub fn ready(&mut self) -> bool {
        if self.last_report.elapsed() < self.interval {
            return false;
        }
        self.last_report = Instant::now();
        true
    }
}

/// Lifecycle of one attachment download, keyed by message id in the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDownloadState {
    Downloading { received: u64, total: Option<u64> },
    Done { path: String },
    Failed { error: String },
}

impl FileDownloadState {
    /// Completed percentage when the total size is known, clamped to 0..=100.
    pub fn percent(&self) -> Option<u8> {
        match self {
            Self::Downloading {
                received,
                total: Some(total),
            } if *total > 0 => Some(((*received).min(*total) * 100 / *total) as u8),
            _ => None,
        }
    }
}

/// True when `name` is `file_name` itself or a ` (N)` collision variant of it.
fn is_name_variant(name: &str, file_name: &str) -> bool {
    if name == file_name {
        return true;
    }
    let (stem, ext) = match file_name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < file_name.len() => {
            (&file_name[..dot], Some(&file_name[dot..]))
        }
        _ => (file_name, None),
    };
    let rest = match ext {
        Some(ext) => match name.strip_suffix(ext) {
            Some(rest) => rest,
            None => return false,
        },
        None => name,
    };
    rest.strip_prefix(stem)
        .and_then(|r| r.strip_prefix(" ("))
        .and_then(|r| r.strip_suffix(')'))
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Byte-for-byte comparison of two files of equal length.
fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    let mut fa = std::fs::File::open(a)?;
    let mut fb = std::fs::File::open(b)?;
    let mut ba = vec![0u8; 64 * 1024];
    let mut bb = vec![0u8; 64 * 1024];
    loop {
        let na = fa.read(&mut ba)?;
        if na == 0 {
            return Ok(fb.read(&mut bb[..1])? == 0);
        }
        fb.read_exact(&mut bb[..na])?;
        if ba[..na] != bb[..na] {
            return Ok(false);
        }
    }
}

/// Returns an earlier download in `new_file`'s folder whose name is `file_name` (or one of its
/// ` (N)` variants) and whose content equals `new_file`. The caller then deletes `new_file`
/// and keeps the earlier copy. Blocking file I/O: call it off the UI thread.
pub fn find_identical_download(new_file: &Path, file_name: &str) -> Option<PathBuf> {
    let dir = new_file.parent()?;
    let new_len = std::fs::metadata(new_file).ok()?.len();
    let mut candidates: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| is_name_variant(name, file_name))
        })
        .map(|entry| entry.path())
        .filter(|path| path != new_file)
        .filter(|path| {
            std::fs::metadata(path)
                .map(|meta| meta.is_file() && meta.len() == new_len)
                .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    candidates
        .into_iter()
        .find(|path| same_content(path, new_file).unwrap_or(false))
}
