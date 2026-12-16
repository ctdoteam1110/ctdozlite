//! Plan and execute moving `media/` and `cache/` between storage roots.

use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::storage_manager::{canonicalize_for_compare, format_bytes};

const SUBDIRS: [&str; 2] = ["media", "cache"];
const FREE_SPACE_MARGIN_PERCENT: u64 = 5;
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryState {
    New,
    Identical,
    Conflict,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictPolicy {
    Skip,
    Overwrite,
    KeepBoth,
}

#[derive(Clone, Debug)]
pub struct PlanEntry {
    pub rel: PathBuf,
    pub size: u64,
    pub dst_size: Option<u64>,
    pub state: EntryState,
}

#[derive(Clone, Debug)]
pub struct MovePlan {
    pub old_root: PathBuf,
    pub new_root: PathBuf,
    pub entries: Vec<PlanEntry>,
    pub total_bytes: u64,
}

impl MovePlan {
    pub fn conflicts(&self) -> impl Iterator<Item = &PlanEntry> {
        self.entries
            .iter()
            .filter(|e| e.state == EntryState::Conflict)
    }

    pub fn conflict_count(&self) -> usize {
        self.conflicts().count()
    }

    pub fn identical_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|e| e.state == EntryState::Identical)
            .count()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveReport {
    pub moved: usize,
    pub identical: usize,
    pub overwritten: usize,
    pub kept_both: usize,
    pub skipped: usize,
    pub cleanup_failed: usize,
}

#[derive(Debug)]
pub enum RelocateError {
    Cancelled,
    Failed(String),
}

impl std::fmt::Display for RelocateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Đã hủy chuyển dữ liệu."),
            Self::Failed(msg) => f.write_str(msg),
        }
    }
}

fn fs_err(action_vi: &str, op_en: &str, path: &Path, err: impl std::fmt::Display) -> String {
    eprintln!("[storage_relocate] {op_en} failed for {}: {err}", path.display());
    format!("{action_vi}: {}", path.display())
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<(), String> {
    let read = std::fs::read_dir(dir)
        .map_err(|e| fs_err("Không thể đọc thư mục", "read_dir", dir, e))?;
    for entry in read {
        let entry = entry
            .map_err(|e| fs_err("Không thể đọc mục trong thư mục", "read_dir entry", dir, e))?;
        let path = entry.path();
        let ty = entry
            .file_type()
            .map_err(|e| fs_err("Không thể xác định loại mục", "file_type", &path, e))?;
        if ty.is_dir() {
            collect_files(root, &path, out)?;
        } else if ty.is_file() {
            let size = entry
                .metadata()
                .map_err(|e| fs_err("Không thể đọc thông tin tệp", "metadata", &path, e))?
                .len();
            let rel = path.strip_prefix(root).map_err(|e| {
                fs_err("Không thể tính đường dẫn tương đối", "strip_prefix", &path, e)
            })?;
            out.push((rel.to_path_buf(), size));
        } else {
            return Err(format!("Không hỗ trợ mục: {}", path.display()));
        }
    }
    Ok(())
}

fn hash_file(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher.finalize().into())
}

fn same_dir_identity(a: &Path, b: &Path) -> bool {
    if canonicalize_for_compare(a) == canonicalize_for_compare(b) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return (ma.dev(), ma.ino()) == (mb.dev(), mb.ino());
        }
    }
    false
}

fn reject_symlink_ancestors(root: &Path, path: &Path) -> Result<(), String> {
    let mut cur = path.parent();
    while let Some(dir) = cur {
        if let Ok(meta) = dir.symlink_metadata() {
            if meta.file_type().is_symlink() {
                return Err(format!(
                    "Không hỗ trợ liên kết tượng trưng tại đích: {}",
                    dir.display()
                ));
            }
        }
        if dir == root || !dir.starts_with(root) {
            break;
        }
        cur = dir.parent();
    }
    Ok(())
}

fn classify(
    new_root: &Path,
    src: &Path,
    dst: &Path,
    size: u64,
) -> Result<(EntryState, Option<u64>), String> {
    reject_symlink_ancestors(new_root, dst)?;
    if let (Some(sp), Some(dp)) = (src.parent(), dst.parent()) {
        if sp.exists() && dp.exists() && same_dir_identity(sp, dp) {
            return Err(format!(
                "Thư mục đích trỏ tới cùng vị trí với nguồn: {}",
                dp.display()
            ));
        }
    }
    let Ok(meta) = dst.symlink_metadata() else {
        return Ok((EntryState::New, None));
    };
    if meta.file_type().is_symlink() {
        return Err(format!(
            "Không hỗ trợ liên kết tượng trưng tại đích: {}",
            dst.display()
        ));
    }
    if !meta.is_file() {
        return Err(format!(
            "Đích đã tồn tại và không phải tập tin: {}",
            dst.display()
        ));
    }
    if canonicalize_for_compare(src) == canonicalize_for_compare(dst) {
        return Err(format!(
            "Đích trỏ tới cùng tập tin với nguồn: {}",
            dst.display()
        ));
    }
    let dst_size = meta.len();
    if dst_size == size {
        if let (Ok(a), Ok(b)) = (hash_file(src), hash_file(dst)) {
            if a == b {
                return Ok((EntryState::Identical, Some(dst_size)));
            }
        }
    }
    Ok((EntryState::Conflict, Some(dst_size)))
}

/// Scan `old_root` and classify every file against `new_root` without writing anything.
/// `free_bytes` is the free space on the destination volume when known (pass `None` for same-volume moves).
pub fn plan_relocation(
    old_root: &Path,
    new_root: &Path,
    free_bytes: Option<u64>,
) -> Result<MovePlan, String> {
    let old_canon = canonicalize_for_compare(old_root);
    let new_canon = canonicalize_for_compare(new_root);
    if old_canon == new_canon {
        return Err("Vị trí mới trùng với vị trí hiện tại.".to_string());
    }
    if new_canon.starts_with(&old_canon) || old_canon.starts_with(&new_canon) {
        return Err(
            "Thư mục lưu trữ mới không được lồng bên trong hoặc chứa thư mục hiện tại.".to_string(),
        );
    }

    for sub in SUBDIRS {
        let old_sub = old_root.join(sub);
        let new_sub = new_root.join(sub);
        if new_sub
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return Err(format!(
                "Không hỗ trợ liên kết tượng trưng tại đích: {}",
                new_sub.display()
            ));
        }
        if old_sub.exists() && new_sub.exists() {
            let old_sub_c = canonicalize_for_compare(&old_sub);
            let new_sub_c = canonicalize_for_compare(&new_sub);
            if old_sub_c == new_sub_c
                || new_sub_c.starts_with(&old_sub_c)
                || old_sub_c.starts_with(&new_sub_c)
                || same_dir_identity(&old_sub, &new_sub)
            {
                return Err(format!(
                    "Thư mục {sub} đích trỏ tới hoặc lồng với thư mục nguồn."
                ));
            }
        }
    }

    let mut files = Vec::new();
    for sub in SUBDIRS {
        let dir = old_root.join(sub);
        if dir.is_dir() {
            collect_files(old_root, &dir, &mut files)?;
        }
    }

    let mut entries = Vec::with_capacity(files.len());
    let mut total_bytes = 0u64;
    let mut write_bytes = 0u64;
    for (rel, size) in files {
        let (state, dst_size) =
            classify(new_root, &old_root.join(&rel), &new_root.join(&rel), size)?;
        total_bytes += size;
        if state == EntryState::New {
            write_bytes += size;
        }
        entries.push(PlanEntry {
            rel,
            size,
            dst_size,
            state,
        });
    }

    if let Some(free) = free_bytes {
        let margin = write_bytes.saturating_mul(FREE_SPACE_MARGIN_PERCENT) / 100;
        let needed = write_bytes.saturating_add(margin);
        if needed > free {
            return Err(format!(
                "Ổ đĩa đích không đủ dung lượng trống (cần {}, còn {}).",
                format_bytes(needed),
                format_bytes(free)
            ));
        }
    }

    Ok(MovePlan {
        old_root: old_root.to_path_buf(),
        new_root: new_root.to_path_buf(),
        entries,
        total_bytes,
    })
}

fn prepare_target(new_root: &Path) -> Result<(), RelocateError> {
    std::fs::create_dir_all(new_root).map_err(|e| {
        RelocateError::Failed(fs_err(
            "Không thể tạo thư mục lưu trữ mới",
            "create_dir_all",
            new_root,
            e,
        ))
    })?;
    let (probe, mut file) = loop {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let cand = new_root.join(format!(".zalo_storage_probe_{}_{seq}", std::process::id()));
        match OpenOptions::new().write(true).create_new(true).open(&cand) {
            Ok(file) => break (cand, file),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(RelocateError::Failed(fs_err(
                    "Thư mục mới không có quyền ghi",
                    "create probe",
                    &cand,
                    e,
                )));
            }
        }
    };
    use std::io::Write;
    let write_res = file.write_all(b"ok");
    drop(file);
    let _ = std::fs::remove_file(&probe);
    write_res.map_err(|e| {
        RelocateError::Failed(fs_err(
            "Thư mục mới không có quyền ghi",
            "write probe",
            &probe,
            e,
        ))
    })
}

fn reserve_key(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(path.to_string_lossy().to_ascii_lowercase())
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

fn unique_sibling(dst: &Path, reserved: &mut HashSet<PathBuf>) -> PathBuf {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    let stem = dst
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = dst.extension().map(|e| e.to_string_lossy().into_owned());
    let chosen = (1u32..)
        .map(|n| match &ext {
            Some(ext) => parent.join(format!("{stem} ({n}).{ext}")),
            None => parent.join(format!("{stem} ({n})")),
        })
        .find(|p| !reserved.contains(&reserve_key(p)) && p.symlink_metadata().is_err())
        .expect("unbounded counter yields a free name");
    reserved.insert(reserve_key(&chosen));
    chosen
}

fn copy_to_unique_temp(src: &Path, dst_dir: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dst_dir)
        .map_err(|e| fs_err("Không thể tạo thư mục đích", "create_dir_all", dst_dir, e))?;
    let (tmp, mut tmp_file) = loop {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let cand = dst_dir.join(format!(".zalo_relocate_{}_{seq}.tmp", std::process::id()));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&cand) {
            Ok(file) => break (cand, file),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(fs_err("Không thể tạo tệp tạm", "create temp", &cand, e)),
        }
    };
    let copy_res = (|| -> Result<(), String> {
        let mut src_file = std::fs::File::open(src)
            .map_err(|e| fs_err("Không thể mở tệp nguồn", "open source", src, e))?;
        let src_meta = src_file
            .metadata()
            .map_err(|e| fs_err("Không thể đọc thông tin tệp nguồn", "source metadata", src, e))?;
        let expected = src_meta.len();
        let copied = std::io::copy(&mut src_file, &mut tmp_file)
            .map_err(|e| fs_err("Không thể chép tệp", "copy", src, e))?;
        if copied != expected {
            return Err(format!(
                "Kích thước không khớp sau khi chép: {}",
                src.display()
            ));
        }
        tmp_file
            .set_permissions(src_meta.permissions())
            .map_err(|e| fs_err("Không thể áp dụng quyền tệp", "set_permissions", &tmp, e))?;
        Ok(())
    })();
    drop(tmp_file);
    if let Err(e) = copy_res {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

enum CommitError {
    AlreadyExists,
    Failed(String),
}

fn stage_file_no_replace(src: &Path, dst: &Path) -> Result<(), CommitError> {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| {
        CommitError::Failed(fs_err(
            "Không thể tạo thư mục đích",
            "create_dir_all",
            parent,
            e,
        ))
    })?;

    match std::fs::hard_link(src, dst) {
        Ok(()) => return Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Err(CommitError::AlreadyExists),
        Err(_) => {}
    }

    let tmp = copy_to_unique_temp(src, parent).map_err(CommitError::Failed)?;
    let link_res = std::fs::hard_link(&tmp, dst);
    let _ = match link_res {
        Ok(()) => {
            let _ = std::fs::remove_file(&tmp);
            return Ok(());
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let _ = std::fs::remove_file(&tmp);
            return Err(CommitError::AlreadyExists);
        }
        Err(e) => e,
    };

    // Filesystems without hard-link support (FAT32/exFAT) fall back to rename after checking dst.
    if dst.symlink_metadata().is_ok() {
        let _ = std::fs::remove_file(&tmp);
        return Err(CommitError::AlreadyExists);
    }
    if let Err(e) = std::fs::rename(&tmp, dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(CommitError::Failed(fs_err(
            "Không thể lưu tệp đích",
            "rename",
            dst,
            e,
        )));
    }
    Ok(())
}

fn stage_file_overwrite(src: &Path, dst: &Path) -> Result<(), String> {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    let tmp = copy_to_unique_temp(src, parent)?;
    if let Err(e) = std::fs::rename(&tmp, dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(fs_err("Không thể ghi đè tệp đích", "rename overwrite", dst, e));
    }
    Ok(())
}

fn remove_empty_dirs_bottom_up(dir: &Path) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        if let Ok(ty) = entry.file_type() {
            if ty.is_dir() && !ty.is_symlink() {
                remove_empty_dirs_bottom_up(&entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(dir);
}

fn check_additional_space(
    old_root: &Path,
    new_root: &Path,
    extra_bytes: u64,
) -> Result<(), RelocateError> {
    if extra_bytes == 0 || crate::storage_manager::is_same_volume(old_root, new_root) {
        return Ok(());
    }
    if let Some((_, free)) = crate::storage_manager::disk_space_for_path(new_root) {
        let margin = extra_bytes.saturating_mul(FREE_SPACE_MARGIN_PERCENT) / 100;
        let needed = extra_bytes.saturating_add(margin);
        if needed > free {
            return Err(RelocateError::Failed(format!(
                "Ổ đĩa đích không đủ dung lượng trống (cần {}, còn {}).",
                format_bytes(needed),
                format_bytes(free)
            )));
        }
    }
    Ok(())
}

/// Two-phase move of planned files: Phase 1 stages every file at the destination while keeping
/// all source files intact; Phase 2 deletes staged sources and empty source directories only
/// after every entry succeeds without cancellation.
pub fn execute_relocation(
    plan: &MovePlan,
    resolver: &mut dyn FnMut(&PlanEntry) -> Option<ConflictPolicy>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(&Path, u64, u64),
) -> Result<MoveReport, RelocateError> {
    prepare_target(&plan.new_root)?;
    let mut reserved: HashSet<PathBuf> = plan
        .entries
        .iter()
        .map(|e| reserve_key(&plan.new_root.join(&e.rel)))
        .collect();
    let mut sources_to_remove: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(plan.entries.len());
    let mut created_keep_both: Vec<PathBuf> = Vec::new();
    let mut report = MoveReport::default();
    let mut done = 0u64;

    let phase1: Result<(), RelocateError> = (|| {
        for entry in &plan.entries {
            if cancel.load(Ordering::Relaxed) {
                return Err(RelocateError::Cancelled);
            }
            let src = plan.old_root.join(&entry.rel);
            let dst = plan.new_root.join(&entry.rel);
            let fail = |e: String| RelocateError::Failed(format!("{}: {e}", entry.rel.display()));
            let src_size = std::fs::metadata(&src)
                .map_err(|e| fail(fs_err("Không thể đọc thông tin tệp nguồn", "metadata", &src, e)))?
                .len();
            let (mut live_state, mut live_dst_size) =
                classify(&plan.new_root, &src, &dst, src_size).map_err(fail)?;

            if live_state == EntryState::New {
                match stage_file_no_replace(&src, &dst) {
                    Ok(()) => {
                        sources_to_remove.push((src, dst));
                        report.moved += 1;
                        done += entry.size;
                        progress(&entry.rel, done, plan.total_bytes);
                        continue;
                    }
                    Err(CommitError::AlreadyExists) => {
                        (live_state, live_dst_size) =
                            classify(&plan.new_root, &src, &dst, src_size).map_err(fail)?;
                    }
                    Err(CommitError::Failed(e)) => return Err(fail(e)),
                }
            }

            match live_state {
                EntryState::New => {
                    // Destination disappeared again right after AlreadyExists; try once more.
                    stage_file_no_replace(&src, &dst).map_err(|e| match e {
                        CommitError::AlreadyExists => fail("Tập tin đích thay đổi liên tục".into()),
                        CommitError::Failed(msg) => fail(msg),
                    })?;
                    sources_to_remove.push((src, dst));
                    report.moved += 1;
                }
                EntryState::Identical => {
                    sources_to_remove.push((src, dst));
                    report.identical += 1;
                }
                EntryState::Conflict => {
                    let live_entry = PlanEntry {
                        rel: entry.rel.clone(),
                        size: src_size,
                        dst_size: live_dst_size,
                        state: EntryState::Conflict,
                    };
                    let policy = resolver(&live_entry).ok_or(RelocateError::Cancelled)?;
                    if cancel.load(Ordering::Relaxed) {
                        return Err(RelocateError::Cancelled);
                    }
                    match policy {
                        ConflictPolicy::Skip => {
                            report.skipped += 1;
                        }
                        ConflictPolicy::Overwrite => {
                            let extra = src_size.saturating_sub(live_dst_size.unwrap_or(0));
                            check_additional_space(&plan.old_root, &plan.new_root, extra)?;
                            stage_file_overwrite(&src, &dst).map_err(fail)?;
                            sources_to_remove.push((src, dst));
                            report.overwritten += 1;
                        }
                        ConflictPolicy::KeepBoth => {
                            check_additional_space(&plan.old_root, &plan.new_root, src_size)?;
                            let chosen = loop {
                                let cand = unique_sibling(&dst, &mut reserved);
                                match stage_file_no_replace(&src, &cand) {
                                    Ok(()) => break cand,
                                    Err(CommitError::AlreadyExists) => continue,
                                    Err(CommitError::Failed(e)) => return Err(fail(e)),
                                }
                            };
                            created_keep_both.push(chosen.clone());
                            sources_to_remove.push((src, chosen));
                            report.kept_both += 1;
                        }
                    }
                }
            }
            done += entry.size;
            progress(&entry.rel, done, plan.total_bytes);
        }

        for sub in SUBDIRS {
            let sub_dir = plan.new_root.join(sub);
            std::fs::create_dir_all(&sub_dir).map_err(|e| {
                RelocateError::Failed(fs_err(
                    "Không thể tạo thư mục đích",
                    "create_dir_all",
                    &sub_dir,
                    e,
                ))
            })?;
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(RelocateError::Cancelled);
        }
        Ok(())
    })();

    if let Err(err) = phase1 {
        for path in created_keep_both {
            let _ = std::fs::remove_file(&path);
        }
        return Err(err);
    }

    for (_, actual_dst) in &sources_to_remove {
        if !actual_dst.symlink_metadata().is_ok_and(|m| m.is_file()) {
            return Err(RelocateError::Failed(format!(
                "Tập tin đích bị mất trước khi dọn nguồn: {}",
                actual_dst.display()
            )));
        }
    }
    for (src, _) in sources_to_remove {
        if let Err(e) = std::fs::remove_file(&src) {
            eprintln!(
                "[storage_relocate] remove_file failed for {}: {e}",
                src.display()
            );
            report.cleanup_failed += 1;
        }
    }
    for sub in SUBDIRS {
        remove_empty_dirs_bottom_up(&plan.old_root.join(sub));
    }
    Ok(report)
}

/// Rate-limits progress callbacks to avoid saturating the UI event channel.
pub struct ProgressThrottle {
    interval: Duration,
    last_emit: Option<Instant>,
}

impl ProgressThrottle {
    /// Creates a throttle allowing the first update and subsequent ones after `interval`.
    pub fn new(interval: Duration) -> Self {
        Self {
            interval,
            last_emit: None,
        }
    }

    /// Returns `true` when progress should be emitted for `done_bytes` of `total_bytes`.
    pub fn should_emit(&mut self, done_bytes: u64, total_bytes: u64) -> bool {
        let now = Instant::now();
        let due = self
            .last_emit
            .is_none_or(|prev| now.duration_since(prev) >= self.interval);
        if done_bytes >= total_bytes || due {
            self.last_emit = Some(now);
            true
        } else {
            false
        }
    }
}
