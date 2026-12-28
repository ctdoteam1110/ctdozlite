//! System fonts must be mapped, not copied: one CJK collection alone is about 19 MB.
//! Kept in its own test binary because it measures whole-process memory.
#![cfg(target_os = "linux")]

const FONT_BYTES: usize = 32 * 1024 * 1024;
const MAX_COPIED_BYTES: usize = 4 * 1024 * 1024;

fn anonymous_rss_bytes() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").expect("read process status");
    let kib: usize = status
        .lines()
        .find_map(|line| line.strip_prefix("RssAnon:"))
        .and_then(|value| value.trim().strip_suffix("kB"))
        .and_then(|value| value.trim().parse().ok())
        .expect("parse RssAnon");
    kib * 1024
}

#[test]
fn system_fonts_are_not_copied_to_the_heap() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("font.ttc");
    std::fs::write(&path, vec![7u8; FONT_BYTES]).expect("write font");

    let baseline = anonymous_rss_bytes();
    let font = zalo_rust::gui::map_system_font(&path).expect("map font");
    assert_eq!(font.bytes().len(), FONT_BYTES);
    assert!(font.bytes().iter().all(|&byte| byte == 7));
    let copied = anonymous_rss_bytes().saturating_sub(baseline);

    assert!(
        copied < MAX_COPIED_BYTES,
        "{} MiB of the font was copied to the heap; load system fonts with map_system_font()",
        copied / (1024 * 1024)
    );
}

#[test]
fn missing_system_font_is_skipped() {
    assert!(zalo_rust::gui::map_system_font("/nonexistent/font.ttf").is_none());
}
