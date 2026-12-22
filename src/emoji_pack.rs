//! Custom emoji packs: manifest validation, asset checks, shortcode lookup.
//! Packs are data only. No code in a pack is ever executed.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MAX_PACK_ASSETS: usize = 512;
pub const MAX_ASSET_BYTES: u64 = 2 * 1024 * 1024;
pub const MAX_PACK_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmojiAsset {
    pub shortcode: String,
    pub file: String,
    #[serde(default)]
    pub fallback: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub animated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EmojiPackManifest {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_version")]
    pub version: u32,
    pub assets: Vec<EmojiAsset>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackError {
    EmptyName,
    TooManyAssets(usize),
    BadShortcode(String),
    DuplicateShortcode(String),
    BadExtension(String),
    PathEscape(String),
    AssetTooLarge(String, u64),
    PackTooLarge(u64),
    HashMismatch(String),
    MissingFile(String),
    Io(String),
    Json(String),
}

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for PackError {}

pub fn valid_shortcode(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 48
        && code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-' || c == '+')
}

fn allowed_extension(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    [".png", ".webp", ".gif", ".webm", ".json"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

pub fn is_animated_file(file: &str) -> bool {
    let lower = file.to_ascii_lowercase();
    lower.ends_with(".gif") || lower.ends_with(".webm") || lower.ends_with(".webp")
}

impl EmojiPackManifest {
    pub fn parse(json: &str) -> Result<Self, PackError> {
        let manifest: Self =
            serde_json::from_str(json).map_err(|e| PackError::Json(e.to_string()))?;
        manifest.validate_shape()?;
        Ok(manifest)
    }

    pub fn validate_shape(&self) -> Result<(), PackError> {
        if self.name.trim().is_empty() {
            return Err(PackError::EmptyName);
        }
        if self.assets.len() > MAX_PACK_ASSETS {
            return Err(PackError::TooManyAssets(self.assets.len()));
        }
        let mut seen = std::collections::HashSet::new();
        for asset in &self.assets {
            if !valid_shortcode(&asset.shortcode) {
                return Err(PackError::BadShortcode(asset.shortcode.clone()));
            }
            if !seen.insert(asset.shortcode.clone()) {
                return Err(PackError::DuplicateShortcode(asset.shortcode.clone()));
            }
            if asset.file.contains("..")
                || asset.file.starts_with('/')
                || asset.file.starts_with('\\')
                || asset.file.contains(':')
            {
                return Err(PackError::PathEscape(asset.file.clone()));
            }
            if !allowed_extension(&asset.file) {
                return Err(PackError::BadExtension(asset.file.clone()));
            }
        }
        Ok(())
    }

    pub fn lookup(&self, shortcode: &str) -> Option<&EmojiAsset> {
        self.assets.iter().find(|a| a.shortcode == shortcode)
    }

    pub fn shortcode_map(&self) -> HashMap<String, EmojiAsset> {
        self.assets
            .iter()
            .map(|a| (a.shortcode.clone(), a.clone()))
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct LoadedEmojiPack {
    pub manifest: EmojiPackManifest,
    pub root: PathBuf,
}

impl LoadedEmojiPack {
    pub fn load_dir(root: &Path) -> Result<Self, PackError> {
        let manifest_path = root.join("manifest.json");
        let raw = std::fs::read_to_string(&manifest_path)
            .map_err(|e| PackError::Io(format!("{}: {e}", manifest_path.display())))?;
        let manifest = EmojiPackManifest::parse(&raw)?;
        let mut total: u64 = 0;
        for asset in &manifest.assets {
            let path = root.join(&asset.file);
            let meta = std::fs::metadata(&path)
                .map_err(|_| PackError::MissingFile(asset.file.clone()))?;
            if !meta.is_file() {
                return Err(PackError::MissingFile(asset.file.clone()));
            }
            if meta.len() > MAX_ASSET_BYTES {
                return Err(PackError::AssetTooLarge(asset.file.clone(), meta.len()));
            }
            total += meta.len();
            if total > MAX_PACK_BYTES {
                return Err(PackError::PackTooLarge(total));
            }
            if !asset.sha256.is_empty() {
                let bytes = std::fs::read(&path)
                    .map_err(|e| PackError::Io(format!("{}: {e}", path.display())))?;
                let digest = format!("{:x}", Sha256::digest(&bytes));
                if !digest.eq_ignore_ascii_case(&asset.sha256) {
                    return Err(PackError::HashMismatch(asset.file.clone()));
                }
            }
        }
        Ok(Self {
            manifest,
            root: root.to_path_buf(),
        })
    }

    pub fn asset_path(&self, shortcode: &str) -> Option<PathBuf> {
        self.manifest
            .lookup(shortcode)
            .map(|a| self.root.join(&a.file))
    }
}

pub fn find_shortcodes(text: &str) -> Vec<(usize, usize, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b':' {
            let start = i;
            let mut j = i + 1;
            while j < bytes.len()
                && (bytes[j].is_ascii_lowercase()
                    || bytes[j].is_ascii_digit()
                    || bytes[j] == b'_'
                    || bytes[j] == b'-'
                    || bytes[j] == b'+')
            {
                j += 1;
            }
            if j > start + 1 && j < bytes.len() && bytes[j] == b':' {
                out.push((start, j + 1, text[start + 1..j].to_string()));
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

pub fn expand_fallbacks(text: &str, pack: &EmojiPackManifest) -> String {
    let codes = find_shortcodes(text);
    if codes.is_empty() {
        return text.to_string();
    }
    let mut out = String::new();
    let mut last = 0;
    for (start, end, code) in codes {
        out.push_str(&text[last..start]);
        match pack.lookup(&code) {
            Some(asset) if !asset.fallback.is_empty() => out.push_str(&asset.fallback),
            _ => out.push_str(&text[start..end]),
        }
        last = end;
    }
    out.push_str(&text[last..]);
    out
}
