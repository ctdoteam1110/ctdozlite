//! Per-attachment download state and detection of files that were already saved.
//!
//! The chat cards show progress, the saved path and an "open folder" action from
//! [`FileDownloadState`]. Reusing a previous download is decided by [`find_existing_download`]
//! (same file name, or its ` (N)` collision variants, with the same byte size), so repeated
//! clicks and app restarts never create `name (1).zip` copies of an identical file.
use std::path::{Path, PathBuf};

/// Largest ` (N)` collision suffix probed, in line with `create_unique_file_atomic` naming.
const MAX_COLLISION_SUFFIX: u32 = 50;

/// Lifecycle of one attachment download, keyed by message id in the GUI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDownloadState {
    Downloading { received: u64, total: Option<u64> },
    Done { path: String },
    Failed { error: String },
}

impl FileDownloadState {
    /// Completed percentage when the total size is known, clamped to 0..=100.
    pub fn percent(&self) -> Option<u8> {
        match self {
            Self::Downloading {
                received,
                total: Some(total),
            } if *total > 0 => Some(((*received).min(*total) * 100 / *total) as u8),
            _ => None,
        }
    }
}

/// Candidate on-disk names for `file_name`: itself, then `stem (1).ext`, `stem (2).ext`, ...
fn candidate_names(file_name: &str) -> Vec<String> {
    let (stem, ext) = match file_name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < file_name.len() => {
            (&file_name[..dot], Some(&file_name[dot + 1..]))
        }
        _ => (file_name, None),
    };
    let mut names = vec![file_name.to_string()];
    for n in 1..=MAX_COLLISION_SUFFIX {
        names.push(match ext {
            Some(ext) => format!("{stem} ({n}).{ext}"),
            None => format!("{stem} ({n})"),
        });
    }
    names
}

/// Returns a file in `dir` that is already a download of `file_name` with exactly
/// `expected_size` bytes. An unknown or zero size never matches: without it we cannot tell a
/// real earlier download from an unrelated file that happens to share the name.
pub fn find_existing_download(
    dir: &Path,
    file_name: &str,
    expected_size: Option<u64>,
) -> Option<PathBuf> {
    let expected = expected_size.filter(|size| *size > 0)?;
    candidate_names(file_name)
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| {
            std::fs::metadata(path)
                .map(|meta| meta.is_file() && meta.len() == expected)
                .unwrap_or(false)
        })
}
