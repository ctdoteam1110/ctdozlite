use zalo_rust::emoji_pack::{
    expand_fallbacks, find_shortcodes, valid_shortcode, EmojiPackManifest, PackError,
};
use zalo_rust::theme_package::{
    builtin_commands, contrast_ratio, palette_search, parse_hex_color, parse_theme_toml,
    WorkspacePreset,
};

#[test]
fn emoji_manifest_validates() {
    let pack = EmojiPackManifest::parse(
        r#"{"name":"meo","assets":[{"shortcode":"meo_cuoi","file":"meo.gif","fallback":"😹","animated":true}]}"#,
    )
    .unwrap();
    assert_eq!(pack.lookup("meo_cuoi").unwrap().file, "meo.gif");
    assert!(valid_shortcode("meo_cuoi-2"));
    assert!(!valid_shortcode("Meo Cuoi"));
}

#[test]
fn emoji_manifest_rejects_escape_and_duplicates() {
    let escape = EmojiPackManifest::parse(
        r#"{"name":"x","assets":[{"shortcode":"a","file":"../a.png"}]}"#,
    );
    assert!(matches!(escape, Err(PackError::PathEscape(_))));
    let dup = EmojiPackManifest::parse(
        r#"{"name":"x","assets":[{"shortcode":"a","file":"a.png"},{"shortcode":"a","file":"b.png"}]}"#,
    );
    assert!(matches!(dup, Err(PackError::DuplicateShortcode(_))));
}

#[test]
fn shortcode_scan_and_fallback() {
    let pack = EmojiPackManifest::parse(
        r#"{"name":"x","assets":[{"shortcode":"hi","file":"hi.webp","fallback":"👋"}]}"#,
    )
    .unwrap();
    assert_eq!(find_shortcodes("a :hi: b :no:").len(), 2);
    assert_eq!(expand_fallbacks("a :hi: :no:", &pack), "a 👋 :no:");
}

#[test]
fn theme_toml_and_contrast() {
    let vars = parse_theme_toml("background = \"#ffffff\"\ntext = \"#111111\"\nradius = 12\nfont = \"Inter\"\n").unwrap();
    assert_eq!(vars.colors["text"], [17, 17, 17]);
    assert_eq!(vars.numbers["radius"], 12.0);
    assert!(contrast_ratio([0, 0, 0], [255, 255, 255]) > 20.0);
    assert_eq!(parse_hex_color("#ff8000"), Some([255, 128, 0]));
    assert!(parse_theme_toml("text = \"#xyz\"").is_err());
}

#[test]
fn workspace_presets_and_palette() {
    assert_eq!(WorkspacePreset::builtins().len(), 4);
    let commands = builtin_commands();
    let hits = palette_search(&commands, "bi mat");
    assert_eq!(hits[0].id, "p2p.open");
    let hits = palette_search(&commands, "dong bo");
    assert_eq!(hits[0].id, "sync.phone");
}
