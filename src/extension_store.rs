//! Cookieless Community Extension Store client and zip-slip-safe installer/updater.
//!
//! Fetches `registry/extensions.json` exclusively over HTTPS from allowlisted GitHub asset hosts
//! without touching Zalo session cookies, verifies SHA-256 digests before unpacking, and preserves
//! existing `storage.json` on in-place extension updates.

use crate::extension_manifest::{ExtensionPermission, ExtensionTier};
use crate::theme_plugin::is_valid_plugin_id;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

/// Default community extension registry URL (GitHub-hosted, cookieless).
pub const DEFAULT_STORE_REGISTRY_URL: &str =
    "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/extensions.json";
/// Community documentation URL explaining how to submit a plugin to `registry/extensions.json`.
pub const PLUGIN_SUBMISSION_GUIDE_URL: &str =
    "https://github.com/ctdoteam1110/ctdozlite/blob/main/docs/PLUGIN_MARKETPLACE.md";
/// Maximum downloaded registry index JSON size (512 KiB).
pub const MAX_STORE_INDEX_BYTES: usize = 512 * 1024;
/// Maximum downloaded extension archive size (5 MiB).
pub const MAX_EXTENSION_ARCHIVE_BYTES: usize = 5 * 1024 * 1024;
/// Maximum total extracted uncompressed bytes per extension archive (16 MiB).
pub const MAX_EXTENSION_UNPACKED_BYTES: u64 = 16 * 1024 * 1024;

/// Allowed HTTPS hostnames for the cookieless Community Store client (including GitHub Release redirects).
const ALLOWED_STORE_HOSTS: [&str; 4] = [
    "raw.githubusercontent.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// OS/architecture-specific archive descriptor for Tier-2 sidecar plugins so native
/// plugins stay outside the core binary and download only the matching OS build.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformPackage {
    pub download_url: String,
    pub sha256: String,
}

/// An entry in the community extension registry (`registry/extensions.json`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tier: ExtensionTier,
    #[serde(default)]
    pub permissions: Vec<ExtensionPermission>,
    /// HTTPS download URL for a cross-platform `.zip` package.
    #[serde(default)]
    pub download_url: String,
    /// Required lowercase hex SHA-256 checksum of the downloaded bytes.
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub preview_colors: Vec<String>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub min_app_version: String,
    #[serde(default)]
    pub platform_packages: BTreeMap<String, PlatformPackage>,
}

impl StoreEntry {
    /// Resolve `(download_url, sha256)` for `platform_key`, falling back to top-level
    /// cross-platform fields when both are non-empty.
    pub fn resolve_package_for(&self, platform_key: &str) -> Option<(&str, &str)> {
        if let Some(pkg) = self.platform_packages.get(platform_key) {
            let url = pkg.download_url.trim();
            let sha = pkg.sha256.trim();
            if !url.is_empty() && !sha.is_empty() {
                return Some((url, sha));
            }
            return None;
        }
        let url = self.download_url.trim();
        let sha = self.sha256.trim();
        if !url.is_empty() && !sha.is_empty() {
            Some((url, sha))
        } else {
            None
        }
    }

    /// Resolve `(download_url, sha256)` for the current runtime OS/architecture.
    pub fn resolve_package_for_current_platform(&self) -> Option<(&str, &str)> {
        self.resolve_package_for(current_platform_key())
    }

    /// Return `true` when every configured download URL and optional homepage uses an
    /// allowlisted HTTPS GitHub host.
    pub fn has_valid_sources(&self) -> bool {
        let has_top = !self.download_url.trim().is_empty();
        let has_platform = !self.platform_packages.is_empty();
        if !has_top && !has_platform {
            return false;
        }
        if has_top && !is_allowed_store_url(&self.download_url) {
            return false;
        }
        if !self
            .platform_packages
            .values()
            .all(|pkg| is_allowed_store_url(&pkg.download_url))
        {
            return false;
        }
        self.homepage.trim().is_empty() || is_allowed_store_url(&self.homepage)
    }
}

/// Canonical OS/architecture key matching `platform_packages` in `registry/extensions.json`.
pub fn current_platform_key() -> &'static str {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        "windows-x86_64"
    }
    #[cfg(all(target_os = "windows", target_arch = "aarch64"))]
    {
        "windows-aarch64"
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        "linux-x86_64"
    }
    #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
    {
        "linux-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        "macos-aarch64"
    }
    #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
    {
        "macos-x86_64"
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "windows", target_arch = "aarch64"),
        all(target_os = "linux", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "aarch64"),
        all(target_os = "macos", target_arch = "x86_64"),
    )))]
    {
        "unknown"
    }
}

/// Parse a `major.minor[.patch]` semantic version triple, ignoring leading `v`/`V`
/// and any `-prerelease` or `+build` suffix.
pub fn parse_semver_triple(version: &str) -> Option<(u64, u64, u64)> {
    let stripped = version
        .trim()
        .strip_prefix('v')
        .or_else(|| version.trim().strip_prefix('V'))
        .unwrap_or(version.trim());
    let core = stripped.split(&['-', '+'][..]).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = match parts.next() {
        Some(p) => p.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Return `true` iff `candidate` parses to a strictly higher `(major, minor, patch)` than `installed`.
pub fn version_is_newer(candidate: &str, installed: &str) -> bool {
    match (parse_semver_triple(candidate), parse_semver_triple(installed)) {
        (Some(c), Some(i)) => c > i,
        _ => false,
    }
}

/// Return `true` when `min_required` is empty or `current_app >= min_required` by semver triple.
pub fn app_version_satisfies_min(current_app: &str, min_required: &str) -> bool {
    let min_trimmed = min_required.trim();
    if min_trimmed.is_empty() {
        return true;
    }
    match (parse_semver_triple(current_app), parse_semver_triple(min_trimmed)) {
        (Some(cur), Some(min)) => cur >= min,
        _ => false,
    }
}

/// Top-level JSON document hosted at [`DEFAULT_STORE_REGISTRY_URL`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreIndex {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub extensions: Vec<StoreEntry>,
}

/// Return `true` iff `url` is HTTPS and targets one of [`ALLOWED_STORE_HOSTS`].
pub fn is_allowed_store_url(url: &str) -> bool {
    let Ok(parsed) = reqwest::Url::parse(url.trim()) else {
        return false;
    };
    is_allowed_store_parsed_url(&parsed)
}

fn is_allowed_store_parsed_url(parsed: &reqwest::Url) -> bool {
    if parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let low = host.to_ascii_lowercase();
    ALLOWED_STORE_HOSTS.iter().any(|h| *h == low)
}

/// Build a dedicated cookieless `reqwest::Client` restricted to [`ALLOWED_STORE_HOSTS`].
pub fn build_cookieless_store_client() -> Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            attempt.error("too many store redirects")
        } else if is_allowed_store_parsed_url(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("store redirect to untrusted host blocked")
        }
    });
    reqwest::Client::builder()
        .redirect(policy)
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("ctdozlite/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("Không tạo được store HTTP client: {e}"))
}

/// Download up to `max_bytes` from an allowlisted HTTPS store URL.
pub async fn fetch_bounded_store_bytes(
    client: &reqwest::Client,
    url: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, String> {
    if !is_allowed_store_url(url) {
        return Err("URL kho tiện ích không thuộc danh sách HTTPS GitHub được phép.".to_string());
    }
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Lỗi kết nối kho tiện ích: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Kho tiện ích trả về HTTP {}", resp.status()));
    }
    if resp
        .content_length()
        .is_some_and(|n| n > max_bytes as u64)
    {
        return Err("Tệp tải từ kho vượt quá giới hạn dung lượng.".to_string());
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Lỗi đọc dữ liệu từ kho: {e}"))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err("Tệp tải từ kho vượt quá giới hạn dung lượng.".to_string());
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

/// Fetch and parse [`StoreIndex`] from `url`.
pub async fn fetch_store_index(client: &reqwest::Client, url: &str) -> Result<StoreIndex, String> {
    let bytes = fetch_bounded_store_bytes(client, url, MAX_STORE_INDEX_BYTES).await?;
    let mut idx: StoreIndex =
        serde_json::from_slice(&bytes).map_err(|e| format!("Lỗi JSON registry: {e}"))?;
    let mut seen_ids: HashSet<String> = HashSet::new();
    idx.extensions.retain(|e| {
        is_valid_plugin_id(&e.id) && e.has_valid_sources() && seen_ids.insert(e.id.clone())
    });
    Ok(idx)
}

/// Compute lowercase hex SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Verify SHA-256, manifest integrity, tier/permission parity, and safely unpack a `.zip`
/// extension archive into `<extensions_dir>/<id>/` with rollback on failure.
pub fn install_extension_archive(
    extensions_dir: &Path,
    entry: &StoreEntry,
    archive_bytes: &[u8],
) -> Result<PathBuf, String> {
    install_extension_archive_for_platform(
        extensions_dir,
        entry,
        current_platform_key(),
        archive_bytes,
    )
}

/// Platform-explicit variant of [`install_extension_archive`] used for cross-OS verification.
pub fn install_extension_archive_for_platform(
    extensions_dir: &Path,
    entry: &StoreEntry,
    platform_key: &str,
    archive_bytes: &[u8],
) -> Result<PathBuf, String> {
    if !is_valid_plugin_id(&entry.id) {
        return Err(format!("ID extension '{}' không hợp lệ", entry.id));
    }
    let Some((_, expected_sha_raw)) = entry.resolve_package_for(platform_key) else {
        return Err(format!(
            "Tiện ích '{}' chưa có gói hỗ trợ cho nền tảng {platform_key}.",
            entry.id
        ));
    };
    if archive_bytes.is_empty() || archive_bytes.len() > MAX_EXTENSION_ARCHIVE_BYTES {
        return Err("Gói extension rỗng hoặc vượt quá giới hạn 5 MiB.".to_string());
    }
    let expected_sha = expected_sha_raw.trim().to_ascii_lowercase();
    if expected_sha.len() != 64 || !expected_sha.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("SHA-256 trong registry không hợp lệ.".to_string());
    }
    let actual_sha = sha256_hex(archive_bytes);
    if actual_sha != expected_sha {
        return Err(format!(
            "Sai mã kiểm tra SHA-256 (mong đợi {}, thực tế {}).",
            &expected_sha[..12],
            &actual_sha[..12]
        ));
    }

    std::fs::create_dir_all(extensions_dir)
        .map_err(|e| format!("Không tạo được thư mục extensions/: {e}"))?;
    let stage_dir = extensions_dir.join(format!(".staging_{}", entry.id));
    if stage_dir.exists() {
        let _ = std::fs::remove_dir_all(&stage_dir);
    }
    std::fs::create_dir_all(&stage_dir)
        .map_err(|e| format!("Không tạo được thư mục tạm: {e}"))?;

    if let Err(err) = unpack_zip_safely(archive_bytes, &stage_dir) {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(err);
    }
    let manifest_path = stage_dir.join("manifest.json");
    if !manifest_path.is_file() {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err("Gói extension thiếu manifest.json ở thư mục gốc.".to_string());
    }
    let manifest_raw = match std::fs::read_to_string(&manifest_path) {
        Ok(raw) => raw,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&stage_dir);
            return Err(format!("Không đọc được manifest.json: {e}"));
        }
    };
    let manifest: crate::extension_manifest::ExtensionManifest =
        match serde_json::from_str(&manifest_raw) {
            Ok(m) => m,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&stage_dir);
                return Err(format!("manifest.json không hợp lệ: {e}"));
            }
        };
    if manifest.id != entry.id {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(format!(
            "manifest.id ('{}') không khớp ID trong registry ('{}').",
            manifest.id, entry.id
        ));
    }
    if manifest.tier != entry.tier {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err("Gói extension tự thay đổi tier so với khai báo trong registry.".to_string());
    }
    if manifest
        .permissions
        .iter()
        .any(|p| !entry.permissions.contains(p))
    {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(
            "Gói extension khai báo quyền vượt quá danh sách đã công bố trong registry."
                .to_string(),
        );
    }
    if let Err(errs) = crate::extension_manifest::validate_extension_dir(&stage_dir) {
        let _ = std::fs::remove_dir_all(&stage_dir);
        return Err(format!("Gói extension không hợp lệ: {}", errs.join("; ")));
    }
    #[cfg(unix)]
    if manifest.tier == ExtensionTier::Sidecar {
        if let Some(rt) = manifest.runtime.as_ref() {
            if let Ok(resolved) =
                crate::extension_manifest::validate_runtime_command(&stage_dir, rt)
            {
                if resolved.is_native_binary {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        &resolved.program,
                        std::fs::Permissions::from_mode(0o755),
                    );
                }
            }
        }
    }

    let final_dir = extensions_dir.join(&entry.id);
    let backup_dir = extensions_dir.join(format!(".backup_{}", entry.id));
    let saved_storage = std::fs::read(final_dir.join("storage.json")).ok();
    if backup_dir.exists() {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }
    let moved_backup = if final_dir.exists() {
        std::fs::rename(&final_dir, &backup_dir)
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&stage_dir);
                format!("Không sao lưu được phiên bản cũ: {e}")
            })?;
        true
    } else {
        false
    };
    if let Err(e) = std::fs::rename(&stage_dir, &final_dir) {
        let _ = std::fs::remove_dir_all(&stage_dir);
        if moved_backup {
            let _ = std::fs::rename(&backup_dir, &final_dir);
        }
        return Err(format!("Không hoàn tất cài đặt extension: {e}"));
    }
    if let Some(storage_bytes) = saved_storage {
        let _ = std::fs::write(final_dir.join("storage.json"), storage_bytes);
    }
    if moved_backup {
        let _ = std::fs::remove_dir_all(&backup_dir);
    }
    Ok(final_dir)
}

fn unpack_zip_safely(archive_bytes: &[u8], dest_dir: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive_bytes))
        .map_err(|e| format!("Tệp không phải gói ZIP hợp lệ: {e}"))?;
    let mut total_unpacked: u64 = 0;

    for idx in 0..archive.len() {
        let file = archive
            .by_index(idx)
            .map_err(|e| format!("Lỗi đọc mục ZIP #{idx}: {e}"))?;
        let entry_name = file
            .name()
            .map_err(|e| format!("Tên mục ZIP #{idx} không hợp lệ: {e}"))?
            .into_owned();
        if file.is_symlink() {
            return Err(format!("Từ chối symlink trong gói ZIP: {entry_name}"));
        }
        let rel = Path::new(&entry_name);
        if rel.is_absolute()
            || rel.components().any(|c| {
                matches!(
                    c,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(format!(
                "Từ chối đường dẫn zip-slip trong gói ZIP: {entry_name}"
            ));
        }
        let out_path = dest_dir.join(rel);
        if file.is_dir() {
            std::fs::create_dir_all(&out_path)
                .map_err(|e| format!("Không tạo được thư mục con: {e}"))?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Không tạo được thư mục cha: {e}"))?;
        }
        let remaining = MAX_EXTENSION_UNPACKED_BYTES.saturating_sub(total_unpacked);
        let mut limited = file.take(remaining.saturating_add(1));
        let mut content = Vec::new();
        limited
            .read_to_end(&mut content)
            .map_err(|e| format!("Lỗi giải nén mục ZIP: {e}"))?;
        total_unpacked = total_unpacked.saturating_add(content.len() as u64);
        if total_unpacked > MAX_EXTENSION_UNPACKED_BYTES {
            return Err("Gói extension giải nén vượt quá giới hạn 16 MiB.".to_string());
        }
        std::fs::write(&out_path, &content)
            .map_err(|e| format!("Không ghi được tệp giải nén: {e}"))?;
    }
    Ok(())
}

/// Remove an installed community extension folder safely.
pub fn uninstall_extension(extensions_dir: &Path, id: &str) -> Result<(), String> {
    if !is_valid_plugin_id(id) {
        return Err("ID extension không hợp lệ.".to_string());
    }
    let dir = extensions_dir.join(id);
    if !dir.exists() {
        return Ok(());
    }
    if std::fs::symlink_metadata(&dir).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("Từ chối xoá symlink.".to_string());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| format!("Không gỡ được extension: {e}"))
}
