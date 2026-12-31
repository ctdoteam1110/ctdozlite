//! System fonts must be mapped, not copied: one CJK collection alone is about 19 MB.
//! A file that a non-root user can write to must be copied, or changing it can crash the app.
#![cfg(target_os = "linux")]

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use zalo_rust::gui::load_system_font;

/// Path of the file mapped at the address of `bytes`; `None` for heap memory.
fn mapped_file(bytes: &[u8]) -> Option<String> {
    let address = bytes.as_ptr() as usize;
    let maps = std::fs::read_to_string("/proc/self/maps").expect("read memory maps");
    let line = maps.lines().find(|line| {
        let range = line.split(' ').next().expect("address range");
        let (start, end) = range.split_once('-').expect("start-end");
        let parse = |hex| usize::from_str_radix(hex, 16).expect("hex address");
        (parse(start)..parse(end)).contains(&address)
    })?;
    line.find('/').map(|at| line[at..].to_owned())
}

#[test]
fn root_owned_files_are_mapped() {
    // Not a font, but every Linux system has it and only root can write to it.
    let path = std::fs::canonicalize("/usr/bin/env").expect("resolve path");
    let font = load_system_font(&path).expect("load file");

    assert_eq!(
        mapped_file(font.bytes()).as_deref(),
        path.to_str(),
        "the file was copied to the heap; map_root_only_file() must accept root-only files"
    );
    assert!(font.bytes() == std::fs::read(&path).expect("read file"));
}

#[test]
fn files_others_can_write_are_copied_and_survive_truncation() {
    let dir = tempfile::tempdir().expect("temp dir");
    for mode in [0o644, 0o664, 0o646] {
        let path = dir.path().join(format!("font-{mode:o}.ttf"));
        let content = vec![7u8; 64 * 1024];
        std::fs::write(&path, &content).expect("write font");
        std::fs::set_permissions(&path, PermissionsExt::from_mode(mode)).expect("set mode");
        let owned_by_root = std::fs::metadata(&path).expect("metadata").uid() == 0;
        if mode == 0o644 && owned_by_root {
            continue; // Tests run as root: this one is a root-only file.
        }

        let font = load_system_font(&path).expect("load font");
        assert_eq!(
            mapped_file(font.bytes()),
            None,
            "mode {mode:o}: a file non-root users can write to must not be mapped"
        );
        std::fs::File::create(&path).expect("truncate font in place");
        assert!(font.bytes() == content, "mode {mode:o}");
    }
}

#[test]
fn missing_system_font_is_skipped() {
    assert!(load_system_font("/nonexistent/font.ttf").is_none());
}
