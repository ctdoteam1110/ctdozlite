//! Attachment download state and reuse of already-saved files.
use std::path::PathBuf;
use zalo_rust::file_download::{find_existing_download, FileDownloadState};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctdozlite-file-dl-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn find_existing_download_reuses_file_when_name_and_size_match() {
    let dir = temp_dir("exact");
    std::fs::write(dir.join("hathanh.zip"), vec![0u8; 10]).unwrap();
    let found = find_existing_download(&dir, "hathanh.zip", Some(10));
    assert_eq!(found, Some(dir.join("hathanh.zip")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn find_existing_download_finds_collision_variant_with_same_size() {
    let dir = temp_dir("variant");
    std::fs::write(dir.join("hathanh.zip"), vec![0u8; 5]).unwrap();
    std::fs::write(dir.join("hathanh (1).zip"), vec![0u8; 10]).unwrap();
    let found = find_existing_download(&dir, "hathanh.zip", Some(10));
    assert_eq!(found, Some(dir.join("hathanh (1).zip")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn find_existing_download_ignores_same_name_with_different_size() {
    let dir = temp_dir("size");
    std::fs::write(dir.join("hathanh.zip"), vec![0u8; 5]).unwrap();
    assert_eq!(find_existing_download(&dir, "hathanh.zip", Some(10)), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn find_existing_download_never_matches_when_size_unknown() {
    let dir = temp_dir("unknown");
    std::fs::write(dir.join("hathanh.zip"), vec![0u8; 5]).unwrap();
    assert_eq!(find_existing_download(&dir, "hathanh.zip", None), None);
    assert_eq!(find_existing_download(&dir, "hathanh.zip", Some(0)), None);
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
