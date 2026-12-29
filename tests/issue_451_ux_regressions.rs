//! Regression tests for issue #451: poll voter pill wrapping, scrollable sidebar tab strips,
//! and per-account recent searches.

use serde_json::{json, Value};
use zalo_rust::gui::{
    compute_tab_strip_scroll, pack_voter_pill_rows, record_recent_search_query,
    record_recent_search_thread, remove_recent_search_entry, should_show_recent_search_panel,
    switch_account_settings_json, RecentSearchEntry, MAX_RECENT_SEARCH_QUERIES,
    MAX_RECENT_SEARCH_THREADS,
};

#[test]
fn poll_voter_pills_wrap_across_rows_without_crushing_names() {
    let widths: Vec<f32> = vec![
        106.0, 112.0, 118.0, 96.0, 134.0, 88.0, 122.0, 104.0, 140.0, 98.0, 110.0, 116.0, 108.0,
        92.0, 126.0, 102.0, 130.0, 114.0, 100.0, 124.0, 111.0, 95.0, 120.0, 107.0, 620.0,
    ];
    let max_row_w = 420.0;
    let gap_x = 6.0;
    let rows = pack_voter_pill_rows(&widths, max_row_w, gap_x);

    assert!(rows.len() >= 7, "expected multi-row wrap, got {} rows", rows.len());
    let flattened: Vec<usize> = rows.iter().flat_map(|r| r.iter().copied()).collect();
    let expected: Vec<usize> = (0..widths.len()).collect();
    assert_eq!(flattened, expected);

    for row in &rows {
        let total_w: f32 = row
            .iter()
            .map(|&idx| widths[idx].min(max_row_w))
            .sum::<f32>()
            + gap_x * (row.len().saturating_sub(1) as f32);
        assert!(
            total_w <= max_row_w + 0.5,
            "row width {total_w} exceeded {max_row_w}"
        );
    }
    assert_eq!(rows.last().map(Vec::as_slice), Some(&[24][..]));
}

#[test]
fn tab_strip_scroll_handles_vertical_wheel_trackpad_and_chevrons() {
    let fits = compute_tab_strip_scroll(0.0, 220.0, 260.0, 0.0, -40.0, 0.0);
    assert_eq!(fits.offset_x, 0.0);
    assert_eq!(fits.max_offset_x, 0.0);
    assert!(!fits.can_scroll_left);
    assert!(!fits.can_scroll_right);

    let initial = compute_tab_strip_scroll(0.0, 360.0, 240.0, 0.0, 0.0, 0.0);
    assert_eq!(initial.max_offset_x, 120.0);
    assert!(!initial.can_scroll_left);
    assert!(initial.can_scroll_right);

    let after_vertical_wheel = compute_tab_strip_scroll(0.0, 360.0, 240.0, 0.0, -60.0, 0.0);
    assert_eq!(after_vertical_wheel.offset_x, 60.0);
    assert!(after_vertical_wheel.can_scroll_left);
    assert!(after_vertical_wheel.can_scroll_right);

    let trackpad_wins = compute_tab_strip_scroll(60.0, 360.0, 240.0, -25.0, -100.0, 0.0);
    assert_eq!(trackpad_wins.offset_x, 85.0);

    let clamped_end = compute_tab_strip_scroll(85.0, 360.0, 240.0, 0.0, 0.0, 110.0);
    assert_eq!(clamped_end.offset_x, 120.0);
    assert!(clamped_end.can_scroll_left);
    assert!(!clamped_end.can_scroll_right);

    let clamped_start = compute_tab_strip_scroll(20.0, 360.0, 240.0, 0.0, 0.0, -110.0);
    assert_eq!(clamped_start.offset_x, 0.0);
    assert!(!clamped_start.can_scroll_left);
    assert!(clamped_start.can_scroll_right);
}

#[test]
fn recent_searches_dedup_cap_remove_and_panel_visibility() {
    let mut entries: Vec<RecentSearchEntry> = Vec::new();
    for i in 0..(MAX_RECENT_SEARCH_THREADS + 2) {
        record_recent_search_thread(&mut entries, &format!("t{i}"), &format!("Nhóm {i}"), true);
    }
    record_recent_search_thread(&mut entries, "t3", "Nhóm 3 mới", true);
    let threads: Vec<&str> = entries
        .iter()
        .filter(|e| e.kind == "thread")
        .map(|e| e.thread_id.as_str())
        .collect();
    assert_eq!(threads.len(), MAX_RECENT_SEARCH_THREADS);
    assert_eq!(threads.first().copied(), Some("t3"));
    assert_eq!(entries[0].label, "Nhóm 3 mới");

    record_recent_search_query(&mut entries, "a");
    assert!(!entries.iter().any(|e| e.kind == "query"));

    for i in 0..(MAX_RECENT_SEARCH_QUERIES + 2) {
        record_recent_search_query(&mut entries, &format!("từ khóa {i}"));
    }
    record_recent_search_query(&mut entries, "TỪ KHÓA 4");
    let queries: Vec<&str> = entries
        .iter()
        .filter(|e| e.kind == "query")
        .map(|e| e.label.as_str())
        .collect();
    assert_eq!(queries.len(), MAX_RECENT_SEARCH_QUERIES);
    assert_eq!(queries.first().copied(), Some("TỪ KHÓA 4"));

    remove_recent_search_entry(&mut entries, "thread", "t3", "Nhóm 3 mới");
    assert!(!entries.iter().any(|e| e.thread_id == "t3"));
    remove_recent_search_entry(&mut entries, "query", "", "từ khóa 4");
    assert!(!entries.iter().any(|e| e.label == "TỪ KHÓA 4"));

    assert!(should_show_recent_search_panel(true, true, "", false));
    assert!(should_show_recent_search_panel(true, true, "   ", false));
    assert!(!should_show_recent_search_panel(false, true, "", false));
    assert!(!should_show_recent_search_panel(true, false, "", false));
    assert!(!should_show_recent_search_panel(true, true, "quan", false));
    assert!(!should_show_recent_search_panel(true, true, "", true));
}

#[test]
fn app_settings_isolates_recent_searches_per_uin() {
    let initial = json!({
        "show_recent_searches_on_focus": true,
        "recent_searches": [
            { "kind": "thread", "thread_id": "100", "label": "Bạn A", "is_group": false },
            { "kind": "query", "thread_id": "", "label": "lịch học", "is_group": false }
        ],
        "preferences_owner_uin": "111111"
    })
    .to_string();

    let switched_to_b: Value = serde_json::from_str(
        &switch_account_settings_json(&initial, Some("111111"), "222222", 1_700_000_000).unwrap(),
    )
    .unwrap();
    assert_eq!(switched_to_b["recent_searches"], json!([]));
    assert_eq!(switched_to_b["recent_searches_by_uin"]["111111"].as_array().unwrap().len(), 2);

    let switched_back_a: Value = serde_json::from_str(
        &switch_account_settings_json(
            &switched_to_b.to_string(),
            Some("222222"),
            "111111",
            1_700_000_010,
        )
        .unwrap(),
    )
    .unwrap();
    let restored = switched_back_a["recent_searches"].as_array().unwrap();
    assert_eq!(restored.len(), 2);
    assert_eq!(restored[0]["thread_id"], "100");
    assert_eq!(restored[1]["label"], "lịch học");
}
