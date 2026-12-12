use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use tempfile::tempdir;
use zalo_rust::storage_manager::default_target_for_drive;
use zalo_rust::storage_relocate::{
    execute_relocation, plan_relocation, ConflictPolicy, EntryState, RelocateError,
};

fn write_file(path: &Path, data: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dirs");
    }
    std::fs::write(path, data).expect("write test file");
}

#[test]
fn plan_rejects_target_when_nested_in_source() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("src");
    write_file(&old_root.join("media/100/photos/a.jpg"), b"img");

    let nested = old_root.join("media/sub");
    let err = plan_relocation(&old_root, &nested, None).expect_err("nested target rejected");
    assert!(!err.is_empty());

    let parent_err =
        plan_relocation(&old_root, base.path(), None).expect_err("parent target rejected");
    assert!(!parent_err.is_empty());
}

#[test]
fn plan_rejects_target_when_same_as_source() {
    let base = tempdir().expect("tempdir");
    let root = base.path().join("same");
    std::fs::create_dir_all(&root).unwrap();

    let err = plan_relocation(&root, &root, None).expect_err("same target rejected");
    assert!(!err.is_empty());
}

#[test]
fn plan_rejects_when_free_space_insufficient() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");
    write_file(&old_root.join("media/100/files/big.bin"), &vec![7u8; 1000]);

    // 1000 bytes + 5% safety margin = 1050 bytes required.
    let err = plan_relocation(&old_root, &new_root, Some(1049))
        .expect_err("insufficient free space must be rejected");
    assert!(err.contains("dung lượng"), "unexpected error: {err}");

    let plan = plan_relocation(&old_root, &new_root, Some(1050))
        .expect("exact required space with margin succeeds");
    assert_eq!(plan.total_bytes, 1000);
}

#[test]
fn plan_marks_identical_when_size_and_hash_match() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/same.jpg"), b"exact-bytes");
    write_file(&new_root.join("media/100/photos/same.jpg"), b"exact-bytes");
    write_file(&old_root.join("media/100/photos/diff.jpg"), b"aaaa");
    write_file(&new_root.join("media/100/photos/diff.jpg"), b"bbbb");

    let plan = plan_relocation(&old_root, &new_root, None).expect("plan succeeds");
    assert_eq!(plan.identical_count(), 1);
    assert_eq!(plan.conflict_count(), 1);

    let diff_entry = plan.conflicts().next().expect("one conflict");
    assert_eq!(diff_entry.state, EntryState::Conflict);
    assert_eq!(diff_entry.size, 4);
    assert_eq!(diff_entry.dst_size, Some(4));
}

#[test]
fn execute_skips_conflict_when_policy_skip() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    let src = old_root.join("media/100/photos/pic.jpg");
    let dst = new_root.join("media/100/photos/pic.jpg");
    write_file(&src, b"source-data");
    write_file(&dst, b"dest-data");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("skip succeeds");

    assert_eq!(report.skipped, 1);
    assert_eq!(std::fs::read(&dst).unwrap(), b"dest-data");
    assert_eq!(std::fs::read(&src).unwrap(), b"source-data");
}

#[test]
fn execute_overwrites_when_policy_overwrite() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    let src = old_root.join("media/100/photos/pic.jpg");
    let dst = new_root.join("media/100/photos/pic.jpg");
    write_file(&src, b"source-newer");
    write_file(&dst, b"dest-older");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Overwrite),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("overwrite succeeds");

    assert_eq!(report.overwritten, 1);
    assert_eq!(std::fs::read(&dst).unwrap(), b"source-newer");
    assert!(!src.exists());
}

#[test]
fn execute_keeps_both_with_suffix_when_policy_keep_both() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    let src = old_root.join("media/100/photos/pic.jpg");
    let dst = new_root.join("media/100/photos/pic.jpg");
    write_file(&src, b"source-copy");
    write_file(&dst, b"dest-original");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::KeepBoth),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("keep both succeeds");

    assert_eq!(report.kept_both, 1);
    assert_eq!(std::fs::read(&dst).unwrap(), b"dest-original");
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/pic (1).jpg")).unwrap(),
        b"source-copy"
    );
    assert!(!src.exists());
}

#[test]
fn execute_keeps_source_intact_when_cancelled() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/a.jpg"), b"aaa");
    write_file(&old_root.join("media/100/photos/b.jpg"), b"bbb");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(true);
    let err = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect_err("cancelled before start");

    assert!(matches!(err, RelocateError::Cancelled));
    assert_eq!(
        std::fs::read(old_root.join("media/100/photos/a.jpg")).unwrap(),
        b"aaa"
    );
    assert_eq!(
        std::fs::read(old_root.join("media/100/photos/b.jpg")).unwrap(),
        b"bbb"
    );
}

#[test]
fn execute_resumes_when_rerun_after_partial() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/first.jpg"), b"first-data");
    write_file(
        &old_root.join("media/100/photos/second.jpg"),
        b"second-data",
    );

    let plan1 = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    let err = execute_relocation(
        &plan1,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {
            cancel.store(true, Ordering::Relaxed);
        },
    )
    .expect_err("cancelled after first file");
    assert!(matches!(err, RelocateError::Cancelled));

    // Re-plan and finish: remaining file moves cleanly, total data preserved.
    let plan2 = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel2 = AtomicBool::new(false);
    let report = execute_relocation(
        &plan2,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel2,
        &mut |_, _, _| {},
    )
    .expect("resume succeeds");

    assert_eq!(report.moved + report.identical, 1);
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/first.jpg")).unwrap(),
        b"first-data"
    );
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/second.jpg")).unwrap(),
        b"second-data"
    );
    assert!(!old_root.join("media").exists());
}

#[test]
fn default_target_appends_zalodata_when_given_drive_root() {
    let target = default_target_for_drive(Path::new(r"D:\"));
    assert_eq!(target, Path::new(r"D:\ZaloData"));
}

#[cfg(windows)]
#[test]
fn list_drives_marks_current_when_root_on_drive() {
    let drives = zalo_rust::storage_manager::list_drives();
    assert!(
        !drives.is_empty(),
        "Windows host should report at least one drive"
    );
    assert_eq!(
        drives.iter().filter(|d| d.is_current).count(),
        1,
        "exactly one drive should match the active storage root"
    );
}
