//! Regression tests for Issue #484:
//! Replying to a message with pending attachments must consume `replying_to`
//! immediately (never leaking the quote banner onto the next message) and
//! attach the quote to the follow-up caption text when the queued files do not
//! carry an inline photo/video caption.

#[test]
fn send_attachments_consumes_replying_to_and_forwards_quote_to_worker() {
    let ws_src = include_str!("../src/gui/workspace.rs");
    let send_idx = ws_src
        .find("let cap = self.input_message.trim().to_string();")
        .expect("composer SendAttachments branch must exist");
    let send_end = ws_src[send_idx..]
        .find("} else if (send_clicked || enter_pressed)")
        .expect("next send branch follows SendAttachments");
    let send_block = &ws_src[send_idx..send_idx + send_end];

    assert!(
        send_block.contains("let quoted = self.replying_to.take();"),
        "composer SendAttachments must consume replying_to so the quote never leaks into the next message (#484)"
    );
    assert!(
        send_block.contains("self.draft_reply_map.remove(&thread_id);"),
        "composer SendAttachments must clear draft_reply_map for the thread (#484)"
    );
    assert!(
        send_block.contains("WorkerCmd::SendAttachments") && send_block.contains("quoted,"),
        "composer SendAttachments must forward `quoted` to WorkerCmd::SendAttachments (#484)"
    );
}

#[test]
fn worker_send_attachments_sends_standalone_caption_as_quote_when_replying() {
    let worker_src = include_str!("../src/gui/worker.rs");
    let cap_idx = worker_src
        .find("if caption_idx.is_none() && !caption.trim().is_empty() {")
        .expect("standalone caption branch in SendAttachments must exist");
    let cap_block = &worker_src[cap_idx..cap_idx + 1400];

    assert!(
        cap_block.contains("if let Some(quoted) = quoted {")
            && cap_block.contains("send_quote_message_with_mentions_and_client_id")
            && cap_block.contains("GuiEvent::QuoteSent"),
        "standalone caption in SendAttachments must send as a quote when `quoted` is present (#484)"
    );
}
