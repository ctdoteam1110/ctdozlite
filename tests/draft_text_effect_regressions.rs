//! Regression tests for Issue #475:
//! Switching threads must isolate `composer_text_effect` and reset
//! `composer_last_selection` per thread so thread A's bold/styled draft never
//! leaks into thread B and thread A keeps its formatting after sending B.

#[test]
fn draft_save_and_load_isolate_composer_text_effect_and_selection_per_thread() {
    let gui_src = include_str!("../src/gui.rs");

    assert!(
        gui_src.contains("draft_text_effect_map: HashMap<String, crate::chat::TextEffect>"),
        "ZaloGuiApp must store per-thread draft text effects (#475)"
    );

    let save_idx = gui_src
        .find("pub(super) fn save_current_draft(&mut self) {")
        .expect("save_current_draft must exist");
    let load_idx = gui_src[save_idx..]
        .find("pub(super) fn load_draft_for(&mut self, thread_id: &str) {")
        .expect("load_draft_for follows save_current_draft");
    let save_block = &gui_src[save_idx..save_idx + load_idx];
    assert!(
        save_block.contains("self.composer_text_effect.has_visual_style()")
            && save_block.contains("self.draft_text_effect_map")
            && save_block.contains(".insert(old_tid.clone(), self.composer_text_effect.clone())"),
        "save_current_draft must persist styled composer_text_effect per thread (#475)"
    );

    let load_start = save_idx + load_idx;
    let load_end = gui_src[load_start..]
        .find("if let Some(ref_id) = self.draft_reply_map")
        .expect("draft_reply_map block follows text_effect load");
    let load_block = &gui_src[load_start..load_start + load_end];
    assert!(
        load_block.contains("self.draft_text_effect_map")
            && load_block.contains("self.composer_text_effect = crate::chat::TextEffect::default();")
            && load_block.contains("self.composer_last_selection = None;"),
        "load_draft_for must restore or reset composer_text_effect and clear composer_last_selection (#475)"
    );
}
