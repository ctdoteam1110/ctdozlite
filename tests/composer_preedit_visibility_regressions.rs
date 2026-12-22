//! Composer IME preedit visibility regressions.
//!
//! While a Vietnamese IME composition is active the composer hides the
//! selection *background*. egui paints selected text using the selection
//! stroke colour, so the stroke must not be cleared to `Stroke::NONE`, or the
//! preedit text becomes invisible until composition ends.

#[test]
fn composer_preedit_selection_keeps_text_visible() {
    let ws = std::fs::read_to_string("src/gui/workspace.rs")
        .expect("workspace")
        .replace("\r\n", "\n");

    let marker = "if hide_vi_preedit_sel {";
    let start = ws
        .find(marker)
        .expect("composer must gate preedit selection tweaks on hide_vi_preedit_sel");
    let rest = &ws[start..];
    let end = rest
        .find("if vis_lines <= 1 {")
        .expect("single-line composer branch after preedit block");
    let block = &rest[..end];

    assert!(
        block.contains("selection.bg_fill = Color32::TRANSPARENT"),
        "preedit block must keep hiding the selection background:\n{block}"
    );
    assert!(
        !block.contains("selection.stroke = Stroke::NONE"),
        "preedit block must not clear the selection stroke (text becomes invisible):\n{block}"
    );
    assert!(
        block.contains("selection.stroke ="),
        "preedit block must set the selection stroke to the normal text colour:\n{block}"
    );
}
