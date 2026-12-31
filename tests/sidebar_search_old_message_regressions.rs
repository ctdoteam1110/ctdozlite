//! Regression tests for Issue #478:
//! Clicking a sidebar search result whose message lies outside the newest 20
//! preloaded messages must preserve `target_msg_id` on `LocalHistoryRequest`,
//! hydrate the page containing that message via `hydrate_thread_for_local_request`,
//! and jump to it once `LocalHistoryLoaded` arrives.

use zalo_rust::chat::{ChatMessage, Thread};
use zalo_rust::gui::LocalHistoryRequest;
use zalo_rust::store::MessageStore;

#[test]
fn hydrate_thread_for_local_request_loads_old_message_outside_newest_20() {
    let mut store = MessageStore::open(":memory:").expect("open in-memory store");

    let mut msgs = Vec::with_capacity(40);
    for i in 1..=40_usize {
        let mut m = ChatMessage::default();
        m.id = format!("m_{i:03}");
        m.sender = "Peer".to_string();
        m.ts = 1_700_000_000_000 + (i as i64) * 1_000;
        m.text = if i == 1 || i == 20 {
            format!("QUYETTOAN_{i}")
        } else {
            format!("normal message {i}")
        };
        msgs.push(m);
    }
    let full = Thread {
        id: "peer_b".to_string(),
        name: "Peer B".to_string(),
        messages: msgs,
        ..Default::default()
    };
    let snap = serde_json::to_vec(&[&full]).expect("serialize snapshot");
    store
        .ingest_startup_snapshot(snap.as_slice())
        .expect("ingest 40 messages");

    // Without target_msg_id: only newest 20 messages (21..=40) are preloaded.
    let mut plain = Thread {
        id: "peer_b".to_string(),
        ..Default::default()
    };
    store
        .hydrate_thread_for_local_request(&mut plain, None)
        .expect("plain preload");
    assert_eq!(plain.messages.len(), MessageStore::PRELOAD_MSGS);
    assert!(
        plain.messages.iter().all(|m| !m.text.contains("QUYETTOAN")),
        "plain preload must stay bounded to newest 20 messages"
    );

    // With target_msg_id at position 1 and position 20: target message must be hydrated.
    for target in ["m_001", "m_020"] {
        let req = LocalHistoryRequest::new("acc1", "peer_b", 1, 1)
            .with_target_msg_id(Some(target.to_string()));
        assert_eq!(req.target_msg_id(), Some(target));

        let mut hydrated = Thread {
            id: "peer_b".to_string(),
            ..Default::default()
        };
        store
            .hydrate_thread_for_local_request(&mut hydrated, req.target_msg_id())
            .expect("targeted hydrate");
        assert!(
            zalo_rust::message_navigation::unique_reference_index(&hydrated.messages, target)
                .is_some(),
            "target {target} must be present after hydrate_thread_for_local_request (#478)"
        );
    }
}

#[test]
fn sidebar_search_click_and_local_history_loaded_preserve_target_msg_id() {
    let ws = include_str!("../src/gui/workspace.rs");
    assert!(
        ws.contains("self.load_selected_local_history_for_target(Some(msg_id));"),
        "sidebar search click must request targeted local history when msg_id is not yet loaded (#478)"
    );

    let worker = include_str!("../src/gui/worker.rs");
    assert!(
        worker.contains("hydrate_thread_for_local_request("),
        "worker LoadLocalHistory must use hydrate_thread_for_local_request (#478)"
    );

    let gui = include_str!("../src/gui.rs");
    let loaded_start = gui
        .find("GuiEvent::LocalHistoryLoaded { request, thread } => {")
        .expect("LocalHistoryLoaded handler must exist");
    let loaded_end = gui[loaded_start..]
        .find("self.local_history_failed = true;")
        .expect("fallback branch follows LocalHistoryLoaded merge");
    let block = &gui[loaded_start..loaded_start + loaded_end];
    assert!(
        block.contains("request.target_msg_id()")
            && block.contains("self.quote_jump = Some(QuoteJump::new("),
        "LocalHistoryLoaded must jump to request.target_msg_id() once hydrated (#478)"
    );
}
