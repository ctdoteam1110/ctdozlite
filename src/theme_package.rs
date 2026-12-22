//! Theme packages, workspace presets and command palette search.
//! A theme package is data only: manifest.json plus theme.toml key/value pairs.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const MAX_THEME_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeManifest {
    pub name: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub dark: bool,
    #[serde(default)]
    pub snippets: Vec<String>,
}

fn default_version() -> u32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeVars {
    pub colors: BTreeMap<String, [u8; 3]>,
    pub numbers: BTreeMap<String, f32>,
    pub strings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeError {
    EmptyName,
    BadColor(String, String),
    BadLine(String),
    Io(String),
    Json(String),
    TooLarge(u64),
}

impl std::fmt::Display for ThemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for ThemeError {}

pub fn parse_hex_color(value: &str) -> Option<[u8; 3]> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn parse_theme_toml(raw: &str) -> Result<ThemeVars, ThemeError> {
    let mut vars = ThemeVars::default();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || (line.starts_with('[') && line.ends_with(']'))
        {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(ThemeError::BadLine(line.to_string()));
        };
        let key = key.trim().to_string();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        if value.starts_with('#') {
            let color = parse_hex_color(value)
                .ok_or_else(|| ThemeError::BadColor(key.clone(), value.to_string()))?;
            vars.colors.insert(key, color);
        } else if let Ok(number) = value.parse::<f32>() {
            vars.numbers.insert(key, number);
        } else {
            vars.strings.insert(key, value.to_string());
        }
    }
    Ok(vars)
}

fn relative_luminance(rgb: [u8; 3]) -> f64 {
    let channel = |c: u8| {
        let v = f64::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(rgb[0]) + 0.7152 * channel(rgb[1]) + 0.0722 * channel(rgb[2])
}

pub fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

#[derive(Debug, Clone)]
pub struct LoadedTheme {
    pub manifest: ThemeManifest,
    pub vars: ThemeVars,
    pub warnings: Vec<String>,
}

impl LoadedTheme {
    pub fn load_dir(root: &Path) -> Result<Self, ThemeError> {
        let manifest_raw = std::fs::read_to_string(root.join("manifest.json"))
            .map_err(|e| ThemeError::Io(e.to_string()))?;
        let manifest: ThemeManifest =
            serde_json::from_str(&manifest_raw).map_err(|e| ThemeError::Json(e.to_string()))?;
        if manifest.name.trim().is_empty() {
            return Err(ThemeError::EmptyName);
        }
        let toml_path = root.join("theme.toml");
        let meta = std::fs::metadata(&toml_path).map_err(|e| ThemeError::Io(e.to_string()))?;
        if meta.len() > MAX_THEME_BYTES {
            return Err(ThemeError::TooLarge(meta.len()));
        }
        let raw = std::fs::read_to_string(&toml_path).map_err(|e| ThemeError::Io(e.to_string()))?;
        let vars = parse_theme_toml(&raw)?;
        let mut warnings = Vec::new();
        if let (Some(text), Some(bg)) = (vars.colors.get("text"), vars.colors.get("background")) {
            let ratio = contrast_ratio(*text, *bg);
            if ratio < 4.5 {
                warnings.push(format!(
                    "contrast text/background {ratio:.2} below WCAG AA 4.5"
                ));
            }
        }
        Ok(Self {
            manifest,
            vars,
            warnings,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspacePreset {
    pub name: String,
    pub show_threads: bool,
    pub show_info: bool,
    pub show_notes: bool,
    pub show_ai: bool,
    pub thread_list_width: f32,
    pub info_width: f32,
}

impl WorkspacePreset {
    pub fn builtins() -> Vec<Self> {
        vec![
            Self {
                name: "Làm việc".into(),
                show_threads: true,
                show_info: true,
                show_notes: false,
                show_ai: false,
                thread_list_width: 320.0,
                info_width: 280.0,
            },
            Self {
                name: "Dự án".into(),
                show_threads: true,
                show_info: true,
                show_notes: true,
                show_ai: true,
                thread_list_width: 300.0,
                info_width: 320.0,
            },
            Self {
                name: "Đọc sách".into(),
                show_threads: false,
                show_info: false,
                show_notes: true,
                show_ai: false,
                thread_list_width: 260.0,
                info_width: 300.0,
            },
            Self {
                name: "Bí mật".into(),
                show_threads: true,
                show_info: false,
                show_notes: false,
                show_ai: false,
                thread_list_width: 280.0,
                info_width: 240.0,
            },
        ]
    }

    pub fn clamped(mut self) -> Self {
        self.thread_list_width = self.thread_list_width.clamp(180.0, 560.0);
        self.info_width = self.info_width.clamp(180.0, 560.0);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteCommand {
    pub id: String,
    pub title: String,
    pub hint: String,
}

pub fn builtin_commands() -> Vec<PaletteCommand> {
    [
        ("sync.phone", "Đồng bộ tin nhắn từ điện thoại", "sync"),
        ("theme.switch", "Đổi theme", "giao diện"),
        ("workspace.switch", "Đổi workspace", "bố cục"),
        ("emoji.insert", "Chèn emoji tùy biến", ":shortcode:"),
        ("md.open", "Mở file Markdown", ".md"),
        ("ai.digest", "Tóm tắt việc cần xử lý", "AI"),
        ("ai.outbox", "Duyệt nháp AI", "approval"),
        ("p2p.open", "Mở phòng bí mật P2P", "không qua Zalo"),
        ("cli.doctor", "Kiểm tra hệ thống", "doctor"),
        ("export.thread", "Xuất hội thoại", "md/json/txt"),
    ]
    .iter()
    .map(|(id, title, hint)| PaletteCommand {
        id: (*id).into(),
        title: (*title).into(),
        hint: (*hint).into(),
    })
    .collect()
}

fn fold_ascii(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
            | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
            | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            other => other,
        })
        .collect()
}

pub fn palette_search<'a>(commands: &'a [PaletteCommand], query: &str) -> Vec<&'a PaletteCommand> {
    let q = fold_ascii(query.trim());
    if q.is_empty() {
        return commands.iter().collect();
    }
    let mut scored: Vec<(i32, &PaletteCommand)> = commands
        .iter()
        .filter_map(|cmd| {
            let hay = fold_ascii(&format!("{} {} {}", cmd.title, cmd.id, cmd.hint));
            if hay.contains(&q) {
                Some((0, cmd))
            } else {
                let mut score = 0;
                let mut chars = hay.chars();
                for qc in q.chars().filter(|c| !c.is_whitespace()) {
                    if chars.any(|hc| hc == qc) {
                        score += 1;
                    } else {
                        return None;
                    }
                }
                Some((100 - score, cmd))
            }
        })
        .collect();
    scored.sort_by_key(|(score, _)| *score);
    scored.into_iter().map(|(_, cmd)| cmd).collect()
}
