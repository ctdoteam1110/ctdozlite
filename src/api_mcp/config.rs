//! Configuration, sandboxing, and safety guardrails for the `ctdozlite` MCP server.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Bound thread scope for a per-thread agent session (`--mcp --thread <id>`).
/// `None` permits all threads (subject to `allowed_threads`); `Some(tid)` locks to a single thread.
pub type BoundThread = Option<String>;

/// Runtime security and guardrail configuration for the MCP & local REST server.
#[derive(Debug, Clone)]
pub struct McpConfig {
    /// When `true`, blocks all outbound writes, calls, file sends, and mutating actions.
    pub read_only: bool,
    /// Optional allow-list of thread IDs (`None` permits all conversations).
    pub allowed_threads: Option<HashSet<String>>,
    /// Optional single-thread lock enforced when started with `--thread <id>`.
    pub bound_thread: BoundThread,
    /// Sandboxed directory where downloaded attachments and call recordings are saved.
    pub download_dir: PathBuf,
    /// Optional allow-list of parent directories from which files may be uploaded.
    pub upload_roots: Option<Vec<PathBuf>>,
    /// Maximum size in bytes permitted for a single file download.
    pub max_download_bytes: u64,
    /// Maximum size in bytes permitted for a single file upload.
    pub max_upload_bytes: u64,
    /// Optional Bearer token required on HTTP requests.
    pub api_token: Option<String>,
    /// Whether headless WebSocket/polling/scheduler background loops should run inside `McpRuntime`.
    pub enable_background_sync: bool,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            read_only: false,
            allowed_threads: None,
            bound_thread: None,
            download_dir: default_download_dir(),
            upload_roots: None,
            max_download_bytes: 100 * 1024 * 1024,
            max_upload_bytes: 100 * 1024 * 1024,
            api_token: None,
            enable_background_sync: false,
        }
    }
}

/// Resolve the default attachment download directory.
pub fn default_download_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|p| {
            PathBuf::from(p)
                .join("Downloads")
                .join("Zalo Received Files")
        })
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|h| {
                    PathBuf::from(h)
                        .join("Downloads")
                        .join("Zalo Received Files")
                })
        })
        .unwrap_or_else(|| PathBuf::from("mcp_downloads"))
}

/// Normalize a Zalo thread ID for allow-list comparisons (stripping `group_` / `g` prefix on numeric group IDs).
pub fn normalize_thread_key(tid: &str) -> String {
    let trimmed = tid.trim();
    if let Some(rest) = trimmed.strip_prefix("group_") {
        if !rest.is_empty() {
            return rest.to_string();
        }
    }
    if let Some(rest) = trimmed
        .strip_prefix('g')
        .or_else(|| trimmed.strip_prefix('G'))
    {
        if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
            return rest.to_string();
        }
    }
    trimmed.to_string()
}

/// Constant-time byte-slice equality check for Bearer token verification.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let max_len = a.len().max(b.len());
    let mut diff: u8 = u8::from(a.len() != b.len());
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0
}

fn parse_bool_env(name: &str) -> Option<bool> {
    std::env::var(name).ok().map(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

fn cli_value(args: &[String], flag: &str) -> Option<String> {
    let prefix = format!("{flag}=");
    if let Some(v) = args.iter().find_map(|a| a.strip_prefix(&prefix)) {
        return Some(v.to_string());
    }
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

fn parse_csv_set(raw: &str) -> Option<HashSet<String>> {
    let items: HashSet<String> = raw
        .split(',')
        .map(normalize_thread_key)
        .filter(|s| !s.is_empty())
        .collect();
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

fn parse_upload_roots(raw: &str) -> Option<Vec<PathBuf>> {
    let sep = if cfg!(windows) { ';' } else { ',' };
    let roots: Vec<PathBuf> = raw
        .split(sep)
        .flat_map(|s| s.split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect();
    if roots.is_empty() {
        None
    } else {
        Some(roots)
    }
}

impl McpConfig {
    /// Construct configuration from CLI flags and `CTDOZLITE_*` environment variables.
    pub fn from_cli_and_env(args: &[String]) -> Self {
        let mut cfg = Self::default();

        if args.iter().any(|a| a == "--mcp-read-only")
            || parse_bool_env("CTDOZLITE_MCP_READ_ONLY").unwrap_or(false)
        {
            cfg.read_only = true;
        }

        if let Some(raw) = cli_value(args, "--mcp-allow-threads")
            .or_else(|| std::env::var("CTDOZLITE_MCP_ALLOW_THREADS").ok())
        {
            cfg.allowed_threads = parse_csv_set(&raw);
        }

        if let Some(raw) = cli_value(args, "--mcp-download-dir")
            .or_else(|| std::env::var("CTDOZLITE_MCP_DOWNLOAD_DIR").ok())
        {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                cfg.download_dir = PathBuf::from(trimmed);
            }
        }

        if let Some(raw) = cli_value(args, "--mcp-upload-dir")
            .or_else(|| std::env::var("CTDOZLITE_MCP_UPLOAD_DIRS").ok())
        {
            cfg.upload_roots = parse_upload_roots(&raw);
        }

        if let Some(raw) = cli_value(args, "--thread") {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                cfg.bound_thread = Some(trimmed.to_string());
            }
        }

        cfg.api_token = std::env::var("CTDOZLITE_API_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        cfg
    }

    /// Reject mutating or outbound actions when `read_only` mode is enabled.
    ///
    /// # Errors
    /// Returns a descriptive Vietnamese error message if `self.read_only` is `true`.
    pub fn check_write_allowed(&self, action: &str) -> Result<(), String> {
        if self.read_only {
            return Err(format!(
                "Chế độ chỉ đọc (--mcp-read-only) đang bật: từ chối thao tác '{action}'"
            ));
        }
        Ok(())
    }

    /// Reject a tool call targeting a thread outside `bound_thread` (`--mcp --thread <id>`).
    ///
    /// # Errors
    /// Returns a `wrong_thread:` error when `bound_thread` is set and `got` is missing or differs.
    pub fn check_thread_bound(&self, tool: &str, got: Option<&str>) -> Result<(), String> {
        match (
            &self.bound_thread,
            got.map(str::trim).filter(|s| !s.is_empty()),
        ) {
            (Some(want), Some(got_tid)) if got_tid != want => Err(format!(
                "wrong_thread: tool '{tool}' locked to thread '{want}'"
            )),
            (Some(want), None) => Err(format!(
                "wrong_thread: tool '{tool}' requires thread '{want}'"
            )),
            _ => Ok(()),
        }
    }

    /// Verify `thread_id` against `bound_thread` and `allowed_threads` when configured.
    ///
    /// # Errors
    /// Returns an error when a bound thread or allow-list is active and `thread_id` does not match.
    pub fn check_thread_allowed(&self, thread_id: &str) -> Result<(), String> {
        let raw = thread_id.trim();
        let norm = normalize_thread_key(thread_id);
        if let Some(ref want) = self.bound_thread {
            let want_norm = normalize_thread_key(want);
            if raw != want && norm != want_norm {
                return Err(format!(
                    "wrong_thread: thread '{raw}' is outside bound scope '{want}'"
                ));
            }
        }
        let Some(ref allowed) = self.allowed_threads else {
            return Ok(());
        };
        if allowed.contains(&norm) || allowed.contains(raw) {
            return Ok(());
        }
        Err(format!(
            "Hội thoại '{raw}' không nằm trong danh sách cho phép (--mcp-allow-threads)"
        ))
    }

    /// Return `true` if `thread_id` is permitted under the active bound scope and allow-list.
    pub fn is_thread_allowed(&self, thread_id: &str) -> bool {
        self.check_thread_allowed(thread_id).is_ok()
    }

    /// Sanitize `filename` and allocate a collision-free path strictly inside `self.download_dir`.
    ///
    /// # Errors
    /// Returns an error if the directory cannot be prepared or the resolved path escapes `download_dir`.
    pub fn resolve_safe_download_path(&self, filename: &str) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.download_dir)
            .map_err(|e| format!("Không tạo được thư mục tải xuống: {e}"))?;
        let canon_dir = self
            .download_dir
            .canonicalize()
            .map_err(|e| format!("Không xác định được thư mục tải xuống: {e}"))?;

        let raw_base = Path::new(filename)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tap_tin_zalo");
        let resolved = crate::chat::resolve_attachment_file_name(Some(raw_base), raw_base, "");
        let sanitized: String = resolved
            .replace("..", "_")
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                    || c.is_control()
                {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let clean_name = sanitized.trim().trim_matches('.');
        let clean_name = if clean_name.is_empty() {
            "tap_tin_zalo".to_string()
        } else {
            clean_name.to_string()
        };

        let (stem, ext) = match clean_name.rfind('.') {
            Some(dot_idx) if dot_idx > 0 && dot_idx + 1 < clean_name.len() => {
                (&clean_name[..dot_idx], Some(&clean_name[dot_idx + 1..]))
            }
            _ => (clean_name.as_str(), None),
        };

        let mut candidate = canon_dir.join(&clean_name);
        let mut idx = 1_u32;
        while candidate.exists() {
            let next_name = match ext {
                Some(e) => format!("{stem} ({idx}).{e}"),
                None => format!("{stem} ({idx})"),
            };
            candidate = canon_dir.join(next_name);
            idx += 1;
        }

        if candidate.parent() != Some(canon_dir.as_path()) {
            return Err("Đường dẫn tệp tải xuống không hợp lệ".into());
        }
        Ok(candidate)
    }

    /// Validate an existing local file path for upload or virtual media streaming.
    ///
    /// # Errors
    /// Returns an error if the path is invalid, missing, exceeds `max_upload_bytes`, or falls
    /// outside `upload_roots` when configured.
    pub fn validate_upload_path(&self, raw_path: &str) -> Result<PathBuf, String> {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() || trimmed.contains('\0') {
            return Err("Đường dẫn tệp tải lên không hợp lệ".into());
        }
        let path = Path::new(trimmed);
        let canon = path
            .canonicalize()
            .map_err(|e| format!("Không tìm thấy tệp '{trimmed}': {e}"))?;
        let meta = std::fs::metadata(&canon)
            .map_err(|e| format!("Không đọc được thông tin tệp '{trimmed}': {e}"))?;
        if !meta.is_file() {
            return Err(format!("'{trimmed}' không phải tệp tin hợp lệ"));
        }
        if meta.len() == 0 {
            return Err(format!("Tệp '{trimmed}' rỗng (0 byte)"));
        }
        if meta.len() > self.max_upload_bytes {
            return Err(format!(
                "Tệp '{}' ({} byte) vượt quá giới hạn {} byte",
                trimmed,
                meta.len(),
                self.max_upload_bytes
            ));
        }

        if let Some(ref roots) = self.upload_roots {
            let allowed = roots.iter().any(|root| {
                root.canonicalize()
                    .map(|cr| canon.starts_with(cr))
                    .unwrap_or(false)
            });
            if !allowed {
                return Err(format!(
                    "Tệp '{trimmed}' nằm ngoài các thư mục được phép (--mcp-upload-dir)"
                ));
            }
        }
        Ok(canon)
    }
}
