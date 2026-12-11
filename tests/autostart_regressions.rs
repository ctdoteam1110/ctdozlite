//! Run-entry planning for start-with-Windows (pure logic; the registry itself is Windows only).
use std::path::Path;
use zalo_rust::autostart::{display_path, plan, run_command, LatestSetting, RunEntryPlan};
#[cfg(windows)]
use zalo_rust::autostart::{is_development_build, run_value_name};

const EXE: &str = r"C:\Users\a\AppData\Local\Programs\ctdozlite\ctdozlite.exe";
const INSTALL_DIR: &str = r"C:\Users\a\AppData\Local\Programs\ctdozlite";

#[test]
fn run_command_passes_gui_minimized_and_explicit_data_dir() {
    let cmd = run_command(Path::new(EXE), Path::new(INSTALL_DIR));
    assert_eq!(
        cmd,
        format!("\"{EXE}\" --gui --minimized --data-dir \"{INSTALL_DIR}\"")
    );
}

#[test]
fn display_path_strips_windows_verbatim_prefix() {
    assert_eq!(
        display_path(Path::new(r"\\?\C:\data\acc1")),
        r"C:\data\acc1"
    );
}

/// Windows path fixtures: `Path` splits on `\` only on Windows hosts.
#[cfg(windows)]
#[test]
fn run_value_name_is_plain_for_install_folder_and_hashed_for_other_folders() {
    assert_eq!(
        run_value_name(Path::new(EXE), Path::new(INSTALL_DIR)),
        "ctdozlite"
    );
    // Case and trailing separators do not change the identity of the folder.
    assert_eq!(
        run_value_name(
            Path::new(EXE),
            Path::new(&format!("{}\\", INSTALL_DIR.to_uppercase()))
        ),
        "ctdozlite"
    );
    let a = run_value_name(Path::new(EXE), Path::new(r"D:\zalo\acc-a"));
    let b = run_value_name(Path::new(EXE), Path::new(r"D:\zalo\acc-b"));
    assert!(a.starts_with("ctdozlite-") && b.starts_with("ctdozlite-"));
    assert_ne!(a, b, "two accounts must not share one Run entry");
    assert_eq!(
        a,
        run_value_name(Path::new(EXE), Path::new(r"d:\ZALO\acc-a"))
    );
}

#[test]
fn plan_removes_entry_when_setting_is_off() {
    let (_, plan) = plan(false, Path::new(EXE), Path::new(INSTALL_DIR));
    assert_eq!(plan, RunEntryPlan::Remove);
}

#[cfg(windows)]
#[test]
fn plan_writes_entry_when_setting_is_on_for_installed_build() {
    let (name, plan) = plan(true, Path::new(EXE), Path::new(INSTALL_DIR));
    assert_eq!(name, "ctdozlite");
    assert!(matches!(plan, RunEntryPlan::Write(cmd) if cmd.contains("--minimized")));
}

#[cfg(windows)]
#[test]
fn plan_never_registers_cargo_target_binaries() {
    let dev = Path::new(r"C:\src\ctdozlite\target\debug\ctdozlite.exe");
    assert!(is_development_build(dev));
    let (_, on) = plan(true, dev, Path::new(r"C:\src\ctdozlite"));
    assert_eq!(on, RunEntryPlan::SkipDevelopmentBuild);
    // Turning the setting off still cleans up a stale entry.
    let (_, off) = plan(false, dev, Path::new(r"C:\src\ctdozlite"));
    assert_eq!(off, RunEntryPlan::Remove);
    assert!(!is_development_build(Path::new(EXE)));
}

#[test]
fn display_path_keeps_unc_shares_absolute() {
    assert_eq!(
        display_path(Path::new(r"\\?\UNC\server\share\acc1")),
        r"\\server\share\acc1"
    );
}

#[test]
fn latest_setting_applies_newest_request_even_when_an_older_writer_runs_last() {
    let slot = LatestSetting::new();
    assert_eq!(slot.apply_latest(|v| v), None, "nothing requested yet");
    slot.request(true);
    slot.request(false);
    // Both writers run after the toggle settled: each applies the newest value.
    assert_eq!(slot.apply_latest(|v| v), Some(false));
    assert_eq!(slot.apply_latest(|v| v), Some(false));
    slot.request(true);
    assert_eq!(slot.apply_latest(|v| v), Some(true));
}

#[test]
fn latest_setting_schedules_one_retry_after_a_failed_write() {
    use std::time::Duration;
    let slot = LatestSetting::new();
    assert!(!slot.retry_due(Duration::ZERO), "no write yet");
    slot.request(true);
    slot.apply_latest(|_| slot.record_write(true));
    assert!(
        !slot.retry_due(Duration::from_secs(3600)),
        "waits for the delay"
    );
    assert!(slot.retry_due(Duration::ZERO), "failure is retried");
    assert!(
        !slot.retry_due(Duration::ZERO),
        "retried once, not every frame"
    );
    slot.apply_latest(|_| slot.record_write(true));
    slot.apply_latest(|_| slot.record_write(false));
    assert!(
        !slot.retry_due(Duration::ZERO),
        "a later successful write supersedes the failure"
    );
}

#[test]
fn run_command_doubles_trailing_backslash_before_closing_quote() {
    // A drive root keeps its separator after canonicalize; `"D:\"` would escape the quote.
    let cmd = run_command(Path::new(EXE), Path::new(r"D:\"));
    assert_eq!(
        cmd,
        format!("\"{EXE}\" --gui --minimized --data-dir \"D:\\\\\"")
    );
    // Paths without a trailing separator are quoted as before.
    let cmd = run_command(Path::new(EXE), Path::new(r"D:\account"));
    assert_eq!(
        cmd,
        format!("\"{EXE}\" --gui --minimized --data-dir \"D:\\account\"")
    );
}
