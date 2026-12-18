//! Composer `:shortcode` suggestions backed by the `emojis` (gemoji) crate.
//!
//! Glyphs are gated by [`super::color_emoji::can_paint`] so every hit paints as Twemoji.

use std::sync::OnceLock;

/// `(shortcode, unicode)` pairs for default-skin-tone emoji that Twemoji can paint.
fn catalog() -> &'static [(&'static str, &'static str)] {
    static CATALOG: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut out = Vec::new();
        for emoji in emojis::iter() {
            let glyph = emoji.as_str();
            if !super::color_emoji::can_paint(glyph) {
                continue;
            }
            for code in emoji.shortcodes() {
                out.push((code, glyph));
            }
        }
        out.sort_by(|a, b| a.0.cmp(b.0));
        out.dedup_by(|a, b| a.0 == b.0);
        out
    })
}

/// Max rows shown in the composer popover.
pub(super) const EMOJI_SUGGEST_LIMIT: usize = 20;

/// One suggestion row: gemoji shortcode + Unicode glyph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EmojiCandidate {
    pub shortcode: String,
    pub glyph: String,
}

/// Prefix/contains filter over the Twemoji-gated gemoji catalog.
///
/// Ranking: case-insensitive `starts_with` first (stable by shortcode), then `contains`.
pub(crate) fn filter_emoji_shortcodes(query: &str) -> Vec<EmojiCandidate> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut starts = Vec::new();
    let mut contains = Vec::new();
    for &(code, glyph) in catalog() {
        let lower = code.to_ascii_lowercase();
        if lower.starts_with(&q) {
            starts.push(EmojiCandidate {
                shortcode: code.to_string(),
                glyph: glyph.to_string(),
            });
        } else if lower.contains(&q) {
            contains.push(EmojiCandidate {
                shortcode: code.to_string(),
                glyph: glyph.to_string(),
            });
        }
    }
    starts.extend(contains);
    starts.truncate(EMOJI_SUGGEST_LIMIT);
    starts
}
