//! Attachment download state and reuse of byte-identical earlier downloads.
use std::path::PathBuf;
use zalo_rust::file_download::{
    find_identical_download, settle_download, ActiveDownload, FileDownloadState, ProgressThrottle,
};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctdozlite-file-dl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn reuses_earlier_copy_with_identical_content() {
    let dir = temp_dir("identical");
    std::fs::write(dir.join("hathanh.zip"), b"abc").unwrap();
    std::fs::write(dir.join("hathanh (1).zip"), b"abc").unwrap();
    let found = find_identical_download(&dir.join("hathanh (1).zip"), "hathanh.zip");
    assert_eq!(found, Some(dir.join("hathanh.zip")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn different_attachment_with_same_name_and_size_is_not_reused() {
    let dir = temp_dir("collide");
    std::fs::write(dir.join("report.txt"), b"abc").unwrap();
    std::fs::write(dir.join("report (1).txt"), b"xyz").unwrap();
    assert_eq!(
        find_identical_download(&dir.join("report (1).txt"), "report.txt"),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finds_variants_beyond_fifty() {
    let dir = temp_dir("far");
    std::fs::write(dir.join("report (51).txt"), b"same").unwrap();
    std::fs::write(dir.join("report (52).txt"), b"same").unwrap();
    assert_eq!(
        find_identical_download(&dir.join("report (52).txt"), "report.txt"),
        Some(dir.join("report (51).txt"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unrelated_names_are_ignored() {
    let dir = temp_dir("names");
    std::fs::write(dir.join("report-old.txt"), b"same").unwrap();
    std::fs::write(dir.join("report (x).txt"), b"same").unwrap();
    std::fs::write(dir.join("report (1).txt"), b"same").unwrap();
    assert_eq!(
        find_identical_download(&dir.join("report (1).txt"), "report.txt"),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn percent_reports_known_totals_and_clamps() {
    let half = FileDownloadState::Downloading {
        received: 50,
        total: Some(100),
    };
    assert_eq!(half.percent(), Some(50));
    let over = FileDownloadState::Downloading {
        received: 150,
        total: Some(100),
    };
    assert_eq!(over.percent(), Some(100));
    let unknown = FileDownloadState::Downloading {
        received: 50,
        total: None,
    };
    assert_eq!(unknown.percent(), None);
}

#[test]
fn progress_throttle_holds_reports_until_the_interval_passes() {
    let mut slow = ProgressThrottle::new(std::time::Duration::from_secs(3600));
    assert!(!slow.ready(), "no report before the interval");
    let mut open = ProgressThrottle::new(std::time::Duration::ZERO);
    assert!(open.ready());
    assert!(open.ready());
}

#[test]
fn concurrent_identical_downloads_never_delete_each_other() {
    let dir = temp_dir("concurrent");
    let first = ActiveDownload::register(dir.join("hathanh.zip"));
    let second = ActiveDownload::register(dir.join("hathanh (1).zip"));
    std::fs::write(first.path(), b"abc").unwrap();
    std::fs::write(second.path(), b"abc").unwrap();
    // The second download is still active, so the first keeps its own file.
    let kept = settle_download(first, "hathanh.zip");
    assert_eq!(kept, dir.join("hathanh.zip"));
    // The first is settled now, so the second reuses it and removes its own copy.
    let reused = settle_download(second, "hathanh.zip");
    assert_eq!(reused, dir.join("hathanh.zip"));
    assert!(reused.exists());
    assert!(!dir.join("hathanh (1).zip").exists());
    let _ = std::fs::remove_dir_all(&dir);
}
