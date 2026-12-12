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
    assert!(old_root.join("media/100/photos/first.jpg").is_file());
    assert!(old_root.join("media/100/photos/second.jpg").is_file());

    // Re-plan and finish: staged file is identical, remaining file moves, sources cleaned.
    let plan2 = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel2 = AtomicBool::new(false);
    let report = execute_relocation(
        &plan2,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel2,
        &mut |_, _, _| {},
    )
    .expect("resume succeeds");

    assert_eq!(report.identical, 1);
    assert_eq!(report.moved, 1);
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
fn execute_preserves_all_sources_when_later_entry_fails() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/a.jpg"), b"aaa");
    write_file(&old_root.join("media/100/photos/b.jpg"), b"bbb");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    // Create a blocking directory at one destination after preflight so staging that entry fails.
    std::fs::create_dir_all(new_root.join("media/100/photos/b.jpg")).unwrap();

    let cancel = AtomicBool::new(false);
    let err = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect_err("directory at destination must fail relocation");
    assert!(matches!(err, RelocateError::Failed(_)));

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
fn execute_revalidates_identical_when_dest_removed_after_plan() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    let src = old_root.join("media/100/photos/same.jpg");
    let dst = new_root.join("media/100/photos/same.jpg");
    write_file(&src, b"only-copy");
    write_file(&dst, b"only-copy");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    assert_eq!(plan.identical_count(), 1);
    std::fs::remove_file(&dst).unwrap();

    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("revalidated move succeeds");

    assert_eq!(report.moved, 1);
    assert_eq!(report.identical, 0);
    assert_eq!(std::fs::read(&dst).unwrap(), b"only-copy");
    assert!(!src.exists());
}

#[test]
fn execute_prompts_conflict_when_new_dest_appears_after_plan() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    let src = old_root.join("media/100/photos/race.jpg");
    let dst = new_root.join("media/100/photos/race.jpg");
    write_file(&src, b"source-payload");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    assert_eq!(plan.conflict_count(), 0);
    write_file(&dst, b"late-dest-payload");

    let mut prompted = 0usize;
    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| {
            prompted += 1;
            Some(ConflictPolicy::Skip)
        },
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("skip preserves both files");

    assert_eq!(prompted, 1);
    assert_eq!(report.skipped, 1);
    assert_eq!(std::fs::read(&src).unwrap(), b"source-payload");
    assert_eq!(std::fs::read(&dst).unwrap(), b"late-dest-payload");
}

#[test]
fn execute_avoids_planned_collision_when_keep_both_renames() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/pic.jpg"), b"src-pic");
    write_file(&old_root.join("media/100/photos/pic (1).jpg"), b"src-pic-1");
    write_file(&new_root.join("media/100/photos/pic.jpg"), b"dst-pic");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    let report = execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::KeepBoth),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("keep both avoids planned collision");

    assert_eq!(report.kept_both, 1);
    assert_eq!(report.moved, 1);
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/pic.jpg")).unwrap(),
        b"dst-pic"
    );
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/pic (1).jpg")).unwrap(),
        b"src-pic-1"
    );
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/pic (2).jpg")).unwrap(),
        b"src-pic"
    );
}

#[test]
fn execute_preserves_unplanned_files_when_cleaning_source_dirs() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/a.jpg"), b"a");
    let plan = plan_relocation(&old_root, &new_root, None).unwrap();

    let late_src = old_root.join("media/100/photos/late.jpg");
    write_file(&late_src, b"late-write");

    let cancel = AtomicBool::new(false);
    execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Skip),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("relocation finishes");

    assert_eq!(std::fs::read(&late_src).unwrap(), b"late-write");
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/a.jpg")).unwrap(),
        b"a"
    );
}

#[test]
fn execute_preserves_existing_part_file_when_copying() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");

    write_file(&old_root.join("media/100/photos/pic.jpg"), b"new-pic");
    write_file(&new_root.join("media/100/photos/pic.jpg"), b"old-pic");
    let existing_part = new_root.join("media/100/photos/pic.jpg.part");
    write_file(&existing_part, b"keep-this-part");

    let plan = plan_relocation(&old_root, &new_root, None).unwrap();
    let cancel = AtomicBool::new(false);
    execute_relocation(
        &plan,
        &mut |_| Some(ConflictPolicy::Overwrite),
        &cancel,
        &mut |_, _, _| {},
    )
    .expect("overwrite succeeds");

    assert_eq!(std::fs::read(&existing_part).unwrap(), b"keep-this-part");
    assert_eq!(
        std::fs::read(new_root.join("media/100/photos/pic.jpg")).unwrap(),
        b"new-pic"
    );
}

#[cfg(unix)]
#[test]
fn plan_rejects_when_dest_subdir_symlinks_source() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");
    write_file(&old_root.join("media/100/photos/a.jpg"), b"payload");
    std::fs::create_dir_all(&new_root).unwrap();
    std::os::unix::fs::symlink(old_root.join("media"), new_root.join("media")).unwrap();

    let err = plan_relocation(&old_root, &new_root, None).expect_err("aliased subdir rejected");
    assert!(!err.is_empty());
}

#[cfg(unix)]
#[test]
fn plan_rejects_when_dest_nested_subdir_symlinks_source() {
    let base = tempdir().expect("tempdir");
    let old_root = base.path().join("old");
    let new_root = base.path().join("new");
    write_file(&old_root.join("media/100/photos/a.jpg"), b"payload");
    std::fs::create_dir_all(new_root.join("media")).unwrap();
    std::os::unix::fs::symlink(old_root.join("media/100"), new_root.join("media/100")).unwrap();

    let err =
        plan_relocation(&old_root, &new_root, None).expect_err("aliased nested subdir rejected");
    assert!(!err.is_empty());
}

#[cfg(windows)]
#[test]
fn default_target_appends_zalodata_when_given_drive_root() {
    let target = default_target_for_drive(Path::new(r"D:\"));
    assert_eq!(target, Path::new(r"D:\ZaloData"));
}

#[cfg(unix)]
#[test]
fn default_target_appends_zalodata_when_given_unix_root() {
    let target = default_target_for_drive(Path::new("/mnt/data"));
    assert_eq!(target, Path::new("/mnt/data/ZaloData"));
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
