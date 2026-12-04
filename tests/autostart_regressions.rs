//! Run-entry planning for start-with-Windows (pure logic; the registry itself is Windows only).
use std::path::Path;
use zalo_rust::autostart::{
    display_path, is_development_build, plan, run_command, run_value_name, RunEntryPlan,
};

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

#[test]
fn plan_writes_entry_when_setting_is_on_for_installed_build() {
    let (name, plan) = plan(true, Path::new(EXE), Path::new(INSTALL_DIR));
    assert_eq!(name, "ctdozlite");
    assert!(matches!(plan, RunEntryPlan::Write(cmd) if cmd.contains("--minimized")));
}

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
