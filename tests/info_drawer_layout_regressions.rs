#[test]
fn info_drawer_uses_floating_scroll_and_symmetric_geometry() {
    let src = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/gui/workspace.rs"
    ))
    .expect("read src/gui/workspace.rs");
    let start = src
        .find("let mut render_drawer_inner")
        .expect("render_drawer_inner present");
    let end = src[start..]
        .find("chat_area_rect_override =")
        .map(|off| start + off)
        .unwrap_or(src.len());
    let body = &src[start..end];

    assert!(body.contains("ScrollStyle::floating()"));
    assert!(body.contains("compute_info_drawer_geometry(drawer_w)"));
    assert!(
        !body.contains("drawer_w - 14.0"),
        "info_drawer_scroll must not shrink inner_w by hardcoded 14px"
    );
    assert!(
        !body.contains("pill_pad - pill_gap"),
        "utility pills must not shift left by pill_gap"
    );
    assert!(body.contains("ui.spacing_mut().item_spacing.x = 6.0;"));
    assert!(body.contains("ui.set_width(content_w);"));
}
