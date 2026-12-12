//! Plan and execute moving `media/` and `cache/` between storage roots.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest, Sha256};

use crate::storage_manager::{canonicalize_for_compare, format_bytes};

const SUBDIRS: [&str; 2] = ["media", "cache"];
const FREE_SPACE_MARGIN_PERCENT: u64 = 5;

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

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<(), String> {
    let read = std::fs::read_dir(dir)
        .map_err(|e| format!("Không thể đọc thư mục {}: {e}", dir.display()))?;
    for entry in read {
        let entry = entry.map_err(|e| format!("Không thể đọc thư mục {}: {e}", dir.display()))?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let path = entry.path();
        if ty.is_dir() {
            collect_files(root, &path, out)?;
        } else if ty.is_file() {
            let size = entry.metadata().map_err(|e| e.to_string())?.len();
            let rel = path.strip_prefix(root).map_err(|e| e.to_string())?;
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

fn classify(src: &Path, dst: &Path, size: u64) -> Result<(EntryState, Option<u64>), String> {
    let Ok(meta) = dst.symlink_metadata() else {
        return Ok((EntryState::New, None));
    };
    if !meta.is_file() {
        return Err(format!(
            "Đích đã tồn tại và không phải tập tin: {}",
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
        let (state, dst_size) = classify(&old_root.join(&rel), &new_root.join(&rel), size)?;
        total_bytes += size;
        if state != EntryState::Identical {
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
    std::fs::create_dir_all(new_root)
        .map_err(|e| RelocateError::Failed(format!("Không thể tạo thư mục lưu trữ mới: {e}")))?;
    let probe = new_root.join(".zalo_storage_probe");
    std::fs::write(&probe, b"ok")
        .map_err(|e| RelocateError::Failed(format!("Thư mục mới không có quyền ghi: {e}")))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

fn unique_sibling(dst: &Path) -> PathBuf {
    let parent = dst.parent().unwrap_or_else(|| Path::new("."));
    let stem = dst
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = dst.extension().map(|e| e.to_string_lossy().into_owned());
    (1u32..)
        .map(|n| match &ext {
            Some(ext) => parent.join(format!("{stem} ({n}).{ext}")),
            None => parent.join(format!("{stem} ({n})")),
        })
        .find(|p| p.symlink_metadata().is_err())
        .expect("unbounded counter yields a free name")
}

fn move_file_verified(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let mut tmp_name = dst.as_os_str().to_os_string();
    tmp_name.push(".part");
    let tmp = PathBuf::from(tmp_name);
    let result = (|| -> Result<(), String> {
        let expected = std::fs::metadata(src).map_err(|e| e.to_string())?.len();
        let copied = std::fs::copy(src, &tmp).map_err(|e| e.to_string())?;
        if copied != expected {
            return Err(format!(
                "Kích thước không khớp sau khi chép: {}",
                src.display()
            ));
        }
        std::fs::rename(&tmp, dst).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return result;
    }
    std::fs::remove_file(src).map_err(|e| e.to_string())
}

/// Move every planned file; the source of each file is removed only after its copy is verified.
/// `resolver` is called for each `EntryState::Conflict` and returns `None` to cancel.
/// Cancelling leaves already-moved files in place, so re-planning resumes cleanly
/// (identical files are skipped).
pub fn execute_relocation(
    plan: &MovePlan,
    resolver: &mut dyn FnMut(&PlanEntry) -> Option<ConflictPolicy>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(&Path, u64, u64),
) -> Result<MoveReport, RelocateError> {
    prepare_target(&plan.new_root)?;
    let mut report = MoveReport::default();
    let mut left_behind = false;
    let mut done = 0u64;
    for entry in &plan.entries {
        if cancel.load(Ordering::Relaxed) {
            return Err(RelocateError::Cancelled);
        }
        let src = plan.old_root.join(&entry.rel);
        let mut dst = plan.new_root.join(&entry.rel);
        let fail = |e: String| RelocateError::Failed(format!("{}: {e}", entry.rel.display()));
        match entry.state {
            EntryState::Identical => {
                std::fs::remove_file(&src).map_err(|e| fail(e.to_string()))?;
                report.identical += 1;
            }
            EntryState::New => {
                move_file_verified(&src, &dst).map_err(fail)?;
                report.moved += 1;
            }
            EntryState::Conflict => {
                let policy = resolver(entry).ok_or(RelocateError::Cancelled)?;
                if cancel.load(Ordering::Relaxed) {
                    return Err(RelocateError::Cancelled);
                }
                match policy {
                    ConflictPolicy::Skip => {
                        report.skipped += 1;
                        left_behind = true;
                    }
                    ConflictPolicy::Overwrite => {
                        move_file_verified(&src, &dst).map_err(fail)?;
                        report.overwritten += 1;
                    }
                    ConflictPolicy::KeepBoth => {
                        dst = unique_sibling(&dst);
                        move_file_verified(&src, &dst).map_err(fail)?;
                        report.kept_both += 1;
                    }
                }
            }
        }
        done += entry.size;
        progress(&entry.rel, done, plan.total_bytes);
    }
    for sub in SUBDIRS {
        std::fs::create_dir_all(plan.new_root.join(sub))
            .map_err(|e| RelocateError::Failed(format!("Không thể tạo thư mục {sub}: {e}")))?;
        if !left_behind {
            let _ = std::fs::remove_dir_all(plan.old_root.join(sub));
        }
    }
    Ok(report)
}
