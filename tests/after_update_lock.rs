//! The version started by an update waits for the old one to release the instance lock.
#![cfg(any(unix, windows))]

use std::path::PathBuf;
use std::time::Duration;
use zalo_rust::single_instance::{acquire, acquire_within, Acquired};

/// Fresh empty folder under the system temp dir, unique per test.
fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctdz-update-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn launch_after_an_update_waits_for_the_old_process_to_close() {
    let dir = temp_dir("closes");
    let Ok(Acquired::Primary(old)) = acquire(&dir) else {
        panic!("first acquire must win");
    };
    let closing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(old);
    });
    let new = acquire_within(&dir, Duration::from_secs(10)).unwrap();
    assert!(matches!(new, Acquired::Primary(_)));
    closing.join().unwrap();
    drop(new);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn waiting_ends_when_the_old_process_stays_open() {
    let dir = temp_dir("stays");
    let old = acquire(&dir).unwrap();
    assert!(matches!(old, Acquired::Primary(_)));
    for wait in [Duration::ZERO, Duration::from_millis(120)] {
        let second = acquire_within(&dir, wait).unwrap();
        assert!(matches!(second, Acquired::AlreadyRunning));
    }
    drop(old);
    let _ = std::fs::remove_dir_all(&dir);
}
