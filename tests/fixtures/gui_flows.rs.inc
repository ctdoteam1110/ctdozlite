#[cfg(test)]
mod gui_flow_regressions {
    use super::*;
    use std::sync::{Mutex, OnceLock};

    static GUI_LOCK: Mutex<()> = Mutex::new(());
    static COMMANDS: OnceLock<Mutex<tokio::sync::mpsc::UnboundedReceiver<WorkerCmd>>> =
        OnceLock::new();

    fn thread(id: &str) -> Thread {
        Thread {
            id: id.into(),
            name: format!("Synthetic {id}"),
            messages: vec![ChatMessage {
                id: "quoted-message".into(),
                text: "Synthetic quoted text".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn setup(uin: &str) -> (ZaloGuiApp, egui::Context) {
        COMMANDS.get_or_init(|| {
            let data =
                std::env::var("CTDOZ_GUI_FLOW_DATA").expect("fixture requires isolated storage");
            crate::data_dir::initialize(&["gui-flow".into(), "--data-dir".into(), data])
                .expect("initialize synthetic storage before constructing GUI");
            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            assert!(WORKER_TX.set(tx).is_ok(), "real worker must never start");
            Mutex::new(rx)
        });
        let ctx = egui::Context::default();
        let mut session = Session::new(false, false, false).expect("synthetic session");
        session.login = Some(crate::session::LoginInfo {
            uin: uin.into(),
            display_name: "Synthetic offline account".into(),
            ..Default::default()
        });
        let mut app = ZaloGuiApp::new_for_test(
            ctx.clone(),
            session,
            false,
            vec![thread("thread-a"), thread("thread-b")],
        );
        app.selected_thread_index = 0;
        app.load_draft_for("thread-a");
        app.settings.enable_notifications = false;
        app.settings.animations_enabled = false;
        app.app_locked = false;
        drain_commands();
        (app, ctx)
    }

    fn drain_commands() -> Vec<WorkerCmd> {
        let mut receiver = COMMANDS
            .get()
            .unwrap()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut commands = Vec::new();
        while let Ok(command) = receiver.try_recv() {
            commands.push(command);
        }
        commands
    }

    fn event(app: &mut ZaloGuiApp, ctx: &egui::Context, event: GuiEvent) {
        app.event_tx
            .send(event)
            .expect("inject worker boundary event");
        app.check_events(ctx);
    }

    fn input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1100.0, 900.0))),
            events,
            ..Default::default()
        }
    }

    fn render(
        app: &mut ZaloGuiApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(input(events), |ctx| {
            let pal = app.palette();
            app.render_chat_workspace(ctx, &pal);
        })
    }

    fn render_forward(
        app: &mut ZaloGuiApp,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        ctx.run(input(events), |ctx| {
            let pal = app.palette();
            app.render_forward_dialog(ctx, &pal);
        })
    }

    fn seed_target_draft(app: &mut ZaloGuiApp) -> String {
        let db = crate::store::db_path_for_account(&app.user_uin);
        let mut store = crate::store::MessageStore::open(&db).unwrap();
        store
            .set_draft("thread-b", "Unsent target draft", "quoted-message", 1000)
            .unwrap();
        app.draft_map
            .insert("thread-b".into(), "Unsent target draft".into());
        app.draft_reply_map
            .insert("thread-b".into(), "quoted-message".into());
        app.draft_threads.insert("thread-b".into());
        app.input_message = "Current unrelated composer".into();
        db
    }

    fn assert_target_draft(app: &ZaloGuiApp, db: &str) {
        assert_eq!(
            app.draft_map.get("thread-b").map(String::as_str),
            Some("Unsent target draft")
        );
        assert_eq!(
            app.draft_reply_map.get("thread-b").map(String::as_str),
            Some("quoted-message")
        );
        assert!(app.draft_threads.contains("thread-b"));
        let store = crate::store::MessageStore::open(db).unwrap();
        let draft = store
            .get_draft("thread-b")
            .expect("persisted draft survives completion");
        assert_eq!(draft.text, "Unsent target draft");
        assert_eq!(draft.reply_ref, "quoted-message");
        assert_eq!(app.input_message, "Current unrelated composer");
    }

    fn failed_text_history(account_uin: &str) -> FailedTextHistory {
        let db = crate::store::db_path_for_account(account_uin);
        crate::store::MessageStore::open(&db).expect("create failed-send history file");
        FailedTextHistory::capture_at(account_uin, db, std::sync::Arc::new(Mutex::new(())))
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn forwarded_completion_preserves_target_draft_memory_reply_and_sqlite() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91001");
        let db = seed_target_draft(&mut app);
        let account_uin = app.user_uin.clone();
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountMessageSent {
                account_uin,
                client_message_id: "forward-client".into(),
                thread_id: "thread-b".into(),
                text: "Forwarded location".into(),
                msg_id: "forward-server".into(),
            },
        );
        assert_target_draft(&app, &db);
        assert!(app.threads[1]
            .messages
            .iter()
            .any(|m| m.id == "forward-server"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn switching_accounts_clears_forwarded_private_content_targets_and_note() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91047");
        let mut private = app.threads[0].messages[0].clone();
        private.text = "Private forwarded content belonging to A".into();
        app.forward_msg = Some(private);
        app.forward_note = "Private note belonging to A".into();
        app.forward_selected_ids = vec!["thread-b".into()];
        app.forward_filter = "Private contact search".into();
        app.forward_category = Some("Private category".into());
        app.forward_tab = 1;
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountSwitched {
                uin: "91048".into(),
                name: "Synthetic account B".into(),
                avatar: None,
                threads: vec![thread("thread-a"), thread("thread-b")],
                drafts: Vec::new(),
            },
        );
        assert_eq!(app.user_uin, "91048");
        assert!(
            app.forward_msg.is_none(),
            "B must not retain A's forward modal content"
        );
        assert!(app.forward_note.is_empty());
        assert!(app.forward_selected_ids.is_empty());
        assert!(app.forward_filter.is_empty());
        assert!(app.forward_category.is_none());
        assert_eq!(app.forward_tab, 0);
        let output = render_forward(&mut app, &ctx, Vec::new());
        assert!(!output.shapes.iter().any(|shape| {
            find_text(&shape.shape, "Private forwarded content belonging to A").is_some()
        }));
        assert!(!drain_commands().iter().any(|command| matches!(
            command,
            WorkerCmd::Forward { .. } | WorkerCmd::SendMessage { .. }
        )));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn pending_account_switch_disables_real_forward_submit_and_retains_private_intent() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91049");
        app.forward_msg = Some(app.threads[0].messages[0].clone());
        app.forward_note = "Private pending note".into();
        app.forward_selected_ids = vec!["thread-b".into()];
        app.account_switch_pending = true;
        drain_commands();
        let _ = render_forward(&mut app, &ctx, Vec::new());
        let output = render_forward(&mut app, &ctx, Vec::new());
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| find_text(&shape.shape, "Chia sẻ (1)"))
            .expect("real forward submit control is rendered");
        for pressed in [true, false] {
            let _ = render_forward(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(
            !drain_commands().iter().any(|command| matches!(
                command,
                WorkerCmd::Forward { .. } | WorkerCmd::SendMessage { .. }
            )),
            "forward click during switch must not queue either content or note"
        );
        assert!(
            app.forward_msg.is_some(),
            "pending switch is reversible until success"
        );
        assert_eq!(app.forward_note, "Private pending note");
        assert_eq!(app.forward_selected_ids, ["thread-b"]);
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn text_and_forward_submission_keep_gui_account_ownership_before_switch_event_arrives() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91050");
        let original_active = crate::account_manager::active_uin();
        crate::account_manager::set_active_uin("91051");
        assert!(!app.account_switch_pending);
        app.input_message = "Text still belonging to visible account A".into();
        let submitted = app.submit_composer_text("thread-a", false);
        app.forward_msg = Some(app.threads[0].messages[0].clone());
        app.forward_note = "Forward note still belonging to visible account A".into();
        app.forward_selected_ids = vec!["thread-b".into()];
        let _ = render_forward(&mut app, &ctx, Vec::new());
        let output = render_forward(&mut app, &ctx, Vec::new());
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| find_text(&shape.shape, "Chia sẻ (1)"));
        if let Some(pos) = pos {
            for pressed in [true, false] {
                let _ = render_forward(
                    &mut app,
                    &ctx,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
        }
        let commands = drain_commands();
        let mut replacement_session = Session::new(false, false, false).unwrap();
        replacement_session.login = Some(crate::session::LoginInfo {
            uin: "91051".into(),
            display_name: "Synthetic active account B".into(),
            ..Default::default()
        });
        let accepts_replacement = commands
            .iter()
            .filter_map(|command| match command {
                WorkerCmd::SendMessage { scope, .. } | WorkerCmd::Forward { scope, .. } => {
                    Some(scope.matches_session(&replacement_session))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        // Restore process globals before any assertion that intentionally fails in a red run.
        crate::account_manager::set_active_uin(&original_active);
        assert!(submitted);
        assert!(pos.is_some(), "real forward submit control is rendered");
        let sends: Vec<_> = commands
            .iter()
            .filter_map(|command| match command {
                WorkerCmd::SendMessage { scope, .. } | WorkerCmd::Forward { scope, .. } => {
                    Some(scope)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            sends.len(),
            3,
            "plain text, forwarded content and its note are submitted once"
        );
        assert!(
            accepts_replacement.iter().all(|accepts| !accepts),
            "worker session gate rejects every intent under B"
        );
        for scope in sends {
            assert_eq!(
                scope.account_uin(),
                "91050",
                "queued intents belong to the visible account"
            );
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn scheduled_completion_preserves_target_draft_memory_reply_and_sqlite() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91002");
        let db = seed_target_draft(&mut app);
        let account_uin = app.user_uin.clone();
        event(
            &mut app,
            &ctx,
            GuiEvent::ScheduledMessageSent {
                account_uin,
                client_message_id: "scheduled-client".into(),
                thread_id: "thread-b".into(),
                text: "Scheduled text".into(),
                msg_id: "scheduled-server".into(),
            },
        );
        assert_target_draft(&app, &db);
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_other_account_completion_does_not_modify_current_account_or_draft() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91003");
        let db = seed_target_draft(&mut app);
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountMessageSent {
                account_uin: "91004".into(),
                client_message_id: "stale-client".into(),
                thread_id: "thread-b".into(),
                text: "Other account text".into(),
                msg_id: "stale-server".into(),
            },
        );
        assert_target_draft(&app, &db);
        assert!(!app.threads[1]
            .messages
            .iter()
            .any(|m| m.id == "stale-server"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_ordinary_completion_preserves_newer_saved_draft_and_reply() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91015");
        let db = seed_target_draft(&mut app);
        let account_uin = app.user_uin.clone();
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountMessageSent {
                account_uin,
                client_message_id: "earlier-send-client".into(),
                thread_id: "thread-b".into(),
                text: "Earlier already-submitted composer text".into(),
                msg_id: "earlier-send-server".into(),
            },
        );
        assert_target_draft(&app, &db);
        assert!(app.threads[1]
            .messages
            .iter()
            .any(|m| m.id == "earlier-send-server"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_quote_completion_preserves_newer_saved_draft_and_reply() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91016");
        let db = seed_target_draft(&mut app);
        event(
            &mut app,
            &ctx,
            GuiEvent::QuoteSent {
                client_message_id: "earlier-quote-client".into(),
                thread_id: "thread-b".into(),
                text: "Earlier already-submitted quoted text".into(),
                msg_id: "earlier-quote-server".into(),
                quoted: thread("thread-b").messages.remove(0),
            },
        );
        assert_target_draft(&app, &db);
        assert!(app.threads[1]
            .messages
            .iter()
            .any(|m| m.id == "earlier-quote-server"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn failed_send_restores_only_original_recipient_draft_after_navigation() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (uin, current_text) in [
            ("91040", ""),
            ("91041", "Newer text for the other recipient"),
        ] {
            let (mut app, ctx) = setup(uin);
            app.input_message = "Failed text for original recipient".into();
            assert!(app.submit_composer_text("thread-a", false));
            app.switch_thread_with_draft(1);
            app.input_message = current_text.into();
            let current_reply = app.threads[1].messages[0].clone();
            app.replying_to = Some(current_reply.clone());
            let history = failed_text_history(&app.user_uin);
            event(
                &mut app,
                &ctx,
                GuiEvent::SendFailed {
                    thread_id: "thread-a".into(),
                    text: "Failed text for original recipient".into(),
                    history: Some(history),
                    error: "Synthetic send failure".into(),
                },
            );
            assert_eq!(
                app.input_message, current_text,
                "late failure must never populate another recipient's composer"
            );
            assert_eq!(
                app.replying_to.as_ref().map(|m| &m.id),
                Some(&current_reply.id)
            );
            assert_eq!(
                app.draft_map.get("thread-a").map(String::as_str),
                Some("Failed text for original recipient"),
                "failed text remains recoverable only for its original recipient"
            );
            assert!(app.draft_threads.contains("thread-a"));

            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            for command in drain_commands() {
                match command {
                    WorkerCmd::SaveDraft { account_uin, draft } => runtime
                        .block_on(worker::persist_account_draft(account_uin, draft))
                        .unwrap(),
                    WorkerCmd::SaveFailedTextDraft { history, draft } => {
                        runtime
                            .block_on(super::account_send::persist_failed_text_draft(
                                history, draft,
                            ))
                            .expect("persist history-guarded recovered draft");
                    }
                    _ => {}
                }
            }
            let db = crate::store::db_path_for_account(uin);
            let store = crate::store::MessageStore::open(&db).unwrap();
            let draft = store.get_draft("thread-a").expect("failed text persisted");
            assert_eq!(draft.text, "Failed text for original recipient");
            drop(store);
            app.switch_thread_with_draft(0);
            assert_eq!(app.input_message, "Failed text for original recipient");
            assert!(app.replying_to.is_none());
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_failed_send_preserves_newer_original_recipient_draft_and_reply() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91042");
        app.input_message = "Older failed text".into();
        assert!(app.submit_composer_text("thread-a", false));
        app.input_message = "Newer original-recipient draft".into();
        app.replying_to = Some(app.threads[0].messages[0].clone());
        app.switch_thread_with_draft(1);
        let history = failed_text_history(&app.user_uin);
        event(
            &mut app,
            &ctx,
            GuiEvent::SendFailed {
                thread_id: "thread-a".into(),
                text: "Older failed text".into(),
                history: Some(history),
                error: "Synthetic late failure".into(),
            },
        );
        assert!(app.input_message.is_empty());
        assert!(app.replying_to.is_none());
        assert_eq!(
            app.draft_map.get("thread-a").map(String::as_str),
            Some("Newer original-recipient draft")
        );
        assert_eq!(
            app.draft_reply_map.get("thread-a").map(String::as_str),
            Some("quoted-message")
        );
        app.switch_thread_with_draft(0);
        assert_eq!(app.input_message, "Newer original-recipient draft");
        assert_eq!(
            app.replying_to.as_ref().map(|m| m.id.as_str()),
            Some("quoted-message")
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_text_failure_merges_original_failed_bubble_before_safe_draft_recovery() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91043");
        app.switch_thread_with_draft(1);
        drain_commands();
        let failed = failed_text_message(44001, "Failed owned text".into(), None);
        let history = failed_text_history(&app.user_uin);
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountSendFinished {
                account_uin: "91043".into(),
                result: AccountSendResult::TextFailed {
                    thread_id: "thread-a".into(),
                    is_group: false,
                    history: Some(history),
                    msg: failed,
                    error: "Synthetic request failure".into(),
                },
            },
        );
        let matching: Vec<_> = app.threads[0]
            .messages
            .iter()
            .filter(|message| message.client_message_id == "44001")
            .collect();
        assert_eq!(
            matching.len(),
            1,
            "one recoverable bubble keeps the original identity"
        );
        assert_eq!(matching[0].id, "out_44001");
        assert_eq!(matching[0].text, "Failed owned text");
        assert_eq!(
            matching[0].delivery,
            crate::message_model::DeliveryState::Failed
        );
        assert!(app.input_message.is_empty());
        assert_eq!(
            app.draft_map.get("thread-a").map(String::as_str),
            Some("Failed owned text")
        );
        assert!(drain_commands().iter().any(|command| matches!(command,
            WorkerCmd::SaveFailedTextDraft { draft, .. }
            if draft.thread_id == "thread-a" && draft.text == "Failed owned text"
        )));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn late_text_failure_preserves_single_delivered_server_echo_without_restoring_draft() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91044");
        app.threads[0].messages.push(ChatMessage {
            id: "server-44002".into(),
            client_message_id: "44002".into(),
            sender: "Tôi".into(),
            text: "Already delivered text".into(),
            ts: 1000,
            is_outgoing: true,
            delivery: crate::message_model::DeliveryState::Delivered,
            ..Default::default()
        });
        let mut failed = failed_text_message(44002, "Already delivered text".into(), None);
        failed.ts = 1001;
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountSendFinished {
                account_uin: "91044".into(),
                result: AccountSendResult::TextFailed {
                    thread_id: "thread-a".into(),
                    is_group: false,
                    history: None,
                    msg: failed,
                    error: "Synthetic ambiguous request timeout".into(),
                },
            },
        );
        let matching: Vec<_> = app.threads[0]
            .messages
            .iter()
            .filter(|message| message.client_message_id == "44002")
            .collect();
        assert_eq!(
            matching.len(),
            1,
            "late error must not duplicate the delivered server echo"
        );
        assert_eq!(matching[0].id, "server-44002");
        assert_eq!(
            matching[0].delivery,
            crate::message_model::DeliveryState::Delivered
        );
        assert!(
            app.input_message.is_empty(),
            "delivered text must not become a resend draft"
        );
        assert!(!app.draft_map.contains_key("thread-a"));
        assert!(!app.draft_threads.contains("thread-a"));
        assert!(!drain_commands()
            .iter()
            .any(|command| matches!(command, WorkerCmd::SaveDraft { .. })));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn other_account_text_failure_never_inserts_bubble_or_draft_into_current_account() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91045");
        let failed = failed_text_message(44003, "Private other-account failure".into(), None);
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountSendFinished {
                account_uin: "91046".into(),
                result: AccountSendResult::TextFailed {
                    thread_id: "thread-a".into(),
                    is_group: false,
                    history: None,
                    msg: failed,
                    error: "Synthetic late failure".into(),
                },
            },
        );
        assert!(!app.threads[0]
            .messages
            .iter()
            .any(|message| message.client_message_id == "44003"));
        assert!(app.input_message.is_empty());
        assert!(!app.draft_map.contains_key("thread-a"));
        assert!(!app.draft_threads.contains("thread-a"));
        assert!(drain_commands().is_empty());
    }

    fn seed_schedule(app: &mut ZaloGuiApp) -> String {
        let db = crate::store::db_path_for_account(&app.user_uin);
        let scheduled = crate::scheduler::schedule_message(
            &db,
            "thread-b",
            "Synthetic B",
            false,
            "Original scheduled text",
            2000,
            1000,
        )
        .unwrap();
        app.scheduled_items = vec![scheduled.clone()];
        app.schedule_editor.edit(&scheduled);
        *app.schedule_editor.text_mut(&mut app.input_message) = "Unsaved scheduled edit".into();
        app.schedule_modal_open = true;
        app.schedule_custom_input = "Synthetic custom time".into();
        app.input_message = "Unrelated chat draft".into();
        db
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn failed_schedule_refresh_preserves_unsaved_editor_and_chat_draft() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91005");
        let db = seed_schedule(&mut app);
        let cached = app.scheduled_items.clone();
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch("ALTER TABLE scheduled_messages RENAME TO unavailable_schedule_table; CREATE TABLE scheduled_messages (bad_column INTEGER);").unwrap();
        assert!(crate::scheduler::list_pending_scheduled(&db, None).is_err());
        event(&mut app, &ctx, GuiEvent::ScheduledListUpdated);
        let _ = ctx.run(input(Vec::new()), |ctx| {
            let pal = app.palette();
            app.render_schedule_modal(ctx, &pal);
        });
        assert_eq!(
            app.scheduled_items, cached,
            "SQLite query error must retain cached schedule"
        );
        assert!(app.schedule_modal_open);
        assert_eq!(app.schedule_editor.editing_id(), Some(cached[0].id));
        assert_eq!(
            app.schedule_editor.text(&app.input_message),
            "Unsaved scheduled edit"
        );
        assert_eq!(app.input_message, "Unrelated chat draft");
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn confirmed_schedule_deletion_closes_editor_and_preserves_chat_draft() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91006");
        let db = seed_schedule(&mut app);
        assert!(
            crate::scheduler::cancel_scheduled_message(&db, app.scheduled_items[0].id).unwrap()
        );
        event(&mut app, &ctx, GuiEvent::ScheduledListUpdated);
        let _ = ctx.run(input(Vec::new()), |ctx| {
            let pal = app.palette();
            app.render_schedule_modal(ctx, &pal);
        });
        assert!(!app.schedule_modal_open);
        assert_eq!(app.schedule_editor.editing_id(), None);
        assert!(app.schedule_custom_input.is_empty());
        assert_eq!(app.input_message, "Unrelated chat draft");
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn failed_switch_preserves_edit_attachments_and_rejects_old_preparation() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91007");
        app.input_message = "Uncommitted edit text".into();
        app.editing_message = Some(EditingMessage {
            thread_id: "thread-a".into(),
            is_group: false,
            msg_id: "old-message".into(),
            msg_ts: 1000,
            old_text: "Original sent text".into(),
            draft: "Suspended composer".into(),
        });
        app.pending_attachments
            .push(attachments::PendingAttachment {
                path: "synthetic-file.txt".into(),
                dims: None,
                thumb: None,
            });
        let old_scope = app.composer_attachment_scope();
        app.switch_to_saved_account("91008".into());
        assert!(app.account_switch_pending);
        assert!(drain_commands()
            .iter()
            .any(|c| matches!(c, WorkerCmd::SwitchAccount { .. })));
        event(
            &mut app,
            &ctx,
            GuiEvent::AccountSwitchFailed("Synthetic failure".into()),
        );
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentsPrepared {
                scope: old_scope,
                batch: attachments::PreparedBatch {
                    items: vec![attachments::PreparedAttachment {
                        path: "stale-file.txt".into(),
                        preview: None,
                    }],
                    truncated: 0,
                },
            },
        );
        assert!(!app.account_switch_pending);
        assert_eq!(app.input_message, "Uncommitted edit text");
        assert_eq!(
            app.editing_message.as_ref().unwrap().draft,
            "Suspended composer"
        );
        assert_eq!(app.pending_attachments.len(), 1);
        assert_eq!(
            app.pending_attachments[0].path,
            std::path::PathBuf::from("synthetic-file.txt")
        );
    }

    fn find_text(shape: &egui::epaint::Shape, needle: &str) -> Option<Pos2> {
        match shape {
            egui::epaint::Shape::Text(text) if text.galley.job.text.contains(needle) => {
                Some(text.pos + text.galley.size() * 0.5)
            }
            egui::epaint::Shape::Vec(shapes) => shapes.iter().find_map(|s| find_text(s, needle)),
            _ => None,
        }
    }

    fn finish_captured_switch(app: &mut ZaloGuiApp, ctx: &egui::Context) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let mut target = None;
        for command in drain_commands() {
            match command {
                WorkerCmd::SaveDraft { account_uin, draft } => {
                    runtime
                        .block_on(worker::persist_account_draft(account_uin, draft))
                        .unwrap();
                }
                WorkerCmd::SwitchAccount {
                    target_uin,
                    outgoing_draft,
                } => {
                    if let Some((account_uin, draft)) = outgoing_draft {
                        runtime
                            .block_on(worker::persist_account_draft(account_uin, draft))
                            .unwrap();
                    }
                    assert!(
                        target.replace(target_uin).is_none(),
                        "exactly one switch intent"
                    );
                }
                _ => {}
            }
        }
        let uin = target.expect("real GUI submitted account switch");
        let db = crate::store::db_path_for_account(&uin);
        let store = crate::store::MessageStore::open(&db).unwrap();
        let drafts = store
            .list_draft_threads()
            .into_iter()
            .map(|thread_id| store.get_draft(&thread_id).expect("listed persisted draft"))
            .collect();
        drop(store);
        event(
            app,
            ctx,
            GuiEvent::AccountSwitched {
                uin,
                name: "Synthetic target account".into(),
                avatar: None,
                threads: vec![thread("thread-a"), thread("thread-b")],
                drafts,
            },
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn successful_account_round_trip_restores_latest_unsent_text_and_reply() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91011");
        app.input_message = "Older queued draft".into();
        app.save_current_draft();
        app.input_message = "Latest uncommitted A draft".into();
        app.replying_to = Some(app.threads[0].messages[0].clone());
        app.switch_to_saved_account("91012".into());
        finish_captured_switch(&mut app, &ctx);
        assert_eq!(app.user_uin, "91012");
        assert!(
            app.input_message.is_empty(),
            "A draft must not appear in B composer"
        );
        assert!(app.replying_to.is_none());
        let db_a = crate::store::db_path_for_account("91011");
        let store = crate::store::MessageStore::open(&db_a).unwrap();
        let draft = store
            .get_draft("thread-a")
            .expect("latest snapshot persisted before switch");
        assert_eq!(draft.text, "Latest uncommitted A draft");
        assert_eq!(draft.reply_ref, "quoted-message");
        drop(store);
        app.switch_to_saved_account("91011".into());
        finish_captured_switch(&mut app, &ctx);
        assert_eq!(app.input_message, "Latest uncommitted A draft");
        assert_eq!(
            app.replying_to.as_ref().map(|m| m.id.as_str()),
            Some("quoted-message")
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn successful_switch_preserves_suspended_composer_instead_of_active_message_edit() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91013");
        app.input_message = "Replacement for an old sent message".into();
        app.editing_message = Some(EditingMessage {
            thread_id: "thread-a".into(),
            is_group: false,
            msg_id: "old-sent-message".into(),
            msg_ts: 1000,
            old_text: "Old sent message".into(),
            draft: "Suspended unsent A composer".into(),
        });
        app.switch_to_saved_account("91014".into());
        finish_captured_switch(&mut app, &ctx);
        assert!(app.editing_message.is_none());
        let db_a = crate::store::db_path_for_account("91013");
        let store = crate::store::MessageStore::open(&db_a).unwrap();
        assert_eq!(
            store.get_draft("thread-a").unwrap().text,
            "Suspended unsent A composer"
        );
        drop(store);
        app.switch_to_saved_account("91013".into());
        finish_captured_switch(&mut app, &ctx);
        assert_eq!(app.input_message, "Suspended unsent A composer");
        assert!(app.editing_message.is_none());
    }

    fn interrupted_request(account_uin: &str, thread_id: &str) -> AttachmentSendRequest {
        AttachmentSendRequest {
            admission: try_reserve_attachment_send().expect("synthetic batch capacity"),
            lifetime: AttachmentSendLifetime::capture(account_uin),
            caption_history: None,
            scope: crate::scheduler::ScheduledDispatchScope::capture_for_account(account_uin),
            to_id: thread_id.into(),
            is_group: false,
            paths: vec![
                "synthetic-unsent-one.txt".into(),
                "synthetic-unsent-two.txt".into(),
            ],
            caption: "Original unstarted caption".into(),
            original_hd: false,
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn interrupted_other_account_batch_never_populates_current_composer_with_same_thread_id() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91017");
        let request = interrupted_request("91017", "thread-a");
        app.switch_to_saved_account("91018".into());
        finish_captured_switch(&mut app, &ctx);
        drain_commands();
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request },
        );
        assert_eq!(app.user_uin, "91018");
        assert_eq!(app.threads[app.selected_thread_index].id, "thread-a");
        assert!(app.input_message.is_empty());
        assert!(app.pending_attachments.is_empty());
        assert_eq!(app.interrupted_attachment_sends.len(), 1);
        assert!(!app.restore_interrupted_attachments(0));
        assert!(app.input_message.is_empty());
        assert!(app.pending_attachments.is_empty());
        assert!(
            drain_commands().is_empty(),
            "recovery must never submit work automatically"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn interrupted_batch_can_be_explicitly_restored_only_in_original_account_and_recipient() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91019");
        let request = interrupted_request("91019", "thread-b");
        app.switch_to_saved_account("91020".into());
        finish_captured_switch(&mut app, &ctx);
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request },
        );
        app.switch_to_saved_account("91019".into());
        finish_captured_switch(&mut app, &ctx);
        drain_commands();
        assert_eq!(app.user_uin, "91019");
        assert_eq!(app.threads[app.selected_thread_index].id, "thread-a");
        assert!(
            !app.restore_interrupted_attachments(0),
            "another recipient cannot receive recovery"
        );
        assert_eq!(app.interrupted_attachment_sends.len(), 1);
        app.switch_thread_with_draft(1);
        assert!(app.restore_interrupted_attachments(0));
        assert_eq!(app.input_message, "Original unstarted caption");
        assert_eq!(
            app.pending_attachments
                .iter()
                .map(|item| item.path.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
            vec!["synthetic-unsent-one.txt", "synthetic-unsent-two.txt"]
        );
        assert!(!app.send_hd_original);
        assert!(app.interrupted_attachment_sends.is_empty());
        assert!(
            !drain_commands().iter().any(|command| matches!(
                command,
                WorkerCmd::SendAttachments { .. }
                    | WorkerCmd::SendMessage { .. }
                    | WorkerCmd::SendQuote { .. }
            )),
            "explicit restore only fills original composer"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn interrupted_batch_recovery_preserves_newer_active_draft() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91021");
        let request = interrupted_request("91021", "thread-a");
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request },
        );
        app.input_message = "Newer unsent composer".into();
        assert!(!app.restore_interrupted_attachments(0));
        assert_eq!(app.input_message, "Newer unsent composer");
        assert!(app.pending_attachments.is_empty());
        assert_eq!(app.interrupted_attachment_sends.len(), 1);
        assert_eq!(
            app.interrupted_attachment_sends[0].caption,
            "Original unstarted caption"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn full_recovery_capacity_rejects_new_attachment_send_before_consuming_composer() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91026");
        for _ in 0..MAX_ATTACHMENT_SEND_BATCHES {
            let request = interrupted_request("91026", "thread-a");
            event(
                &mut app,
                &ctx,
                GuiEvent::AttachmentBatchInterrupted { request },
            );
        }
        assert!(try_reserve_attachment_send().is_none());
        app.input_message = "Caption awaiting capacity".into();
        app.pending_attachments
            .push(attachments::PendingAttachment {
                path: "new-unsent-file.txt".into(),
                dims: None,
                thumb: None,
            });
        assert!(!app.submit_composer_attachments("thread-a", false));
        assert_eq!(app.input_message, "Caption awaiting capacity");
        assert_eq!(
            app.pending_attachments[0].path,
            std::path::PathBuf::from("new-unsent-file.txt")
        );
        assert_eq!(
            app.interrupted_attachment_sends.len(),
            MAX_ATTACHMENT_SEND_BATCHES
        );
        assert!(drain_commands().is_empty());
        drop(app);
        assert!(
            try_reserve_attachment_send().is_some(),
            "dropping retained recovery releases capacity"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn composer_submission_consumes_only_the_submitted_draft_through_ordered_worker_commands() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, _ctx) = setup("91022");
        app.input_message = "Text being submitted".into();
        app.replying_to = Some(app.threads[0].messages[0].clone());
        app.draft_map
            .insert("thread-a".into(), "Text being submitted".into());
        app.draft_reply_map
            .insert("thread-a".into(), "quoted-message".into());
        app.draft_threads.insert("thread-a".into());
        assert!(app.submit_composer_text("thread-a", false));
        assert!(app.input_message.is_empty());
        assert!(app.replying_to.is_none());
        assert!(!app.draft_map.contains_key("thread-a"));
        assert!(!app.draft_reply_map.contains_key("thread-a"));
        assert!(!app.draft_threads.contains("thread-a"));
        let commands = drain_commands();
        assert_eq!(commands.len(), 2, "one send plus one ordered draft write");
        assert!(
            matches!(&commands[0], WorkerCmd::SendQuote { to_id, text, .. }
            if to_id == "thread-a" && text == "Text being submitted")
        );
        assert!(
            matches!(&commands[1], WorkerCmd::SaveDraft { account_uin, draft }
            if account_uin == "91022" && draft.thread_id == "thread-a" && draft.text.is_empty() && draft.reply_ref.is_empty())
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn failed_add_account_preparation_retains_current_text_and_reply() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91023");
        app.input_message = "Unsent before adding account".into();
        app.replying_to = Some(app.threads[0].messages[0].clone());
        app.begin_add_account();
        assert!(app.is_logged_in);
        assert!(app.account_switch_pending);
        assert_eq!(app.input_message, "Unsent before adding account");
        let mut generation = None;
        for command in drain_commands() {
            if let WorkerCmd::PrepareAddAccount {
                account_uin,
                generation: current,
                outgoing_draft,
            } = command
            {
                assert_eq!(account_uin, "91023");
                assert_eq!(outgoing_draft.unwrap().text, "Unsent before adding account");
                generation = Some(current);
            }
        }
        event(
            &mut app,
            &ctx,
            GuiEvent::AddAccountPrepared {
                account_uin: "91023".into(),
                generation: generation.unwrap(),
                result: Err("Synthetic write failure".into()),
            },
        );
        assert!(app.is_logged_in);
        assert!(!app.account_switch_pending);
        assert_eq!(app.user_uin, "91023");
        assert_eq!(app.input_message, "Unsent before adding account");
        assert_eq!(
            app.replying_to.as_ref().map(|m| m.id.as_str()),
            Some("quoted-message")
        );
        assert!(!drain_commands()
            .iter()
            .any(|c| matches!(c, WorkerCmd::RequestQr)));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn stale_add_account_preparation_cannot_clear_current_composer() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91024");
        app.input_message = "Newer current-account draft".into();
        app.begin_add_account();
        let stale_generation = app.composer_attachment_generation;
        drain_commands();
        app.invalidate_composer_attachment_work();
        event(
            &mut app,
            &ctx,
            GuiEvent::AddAccountPrepared {
                account_uin: "91024".into(),
                generation: stale_generation,
                result: Ok(()),
            },
        );
        assert!(app.is_logged_in);
        assert_eq!(app.user_uin, "91024");
        assert_eq!(app.input_message, "Newer current-account draft");
        assert!(!drain_commands()
            .iter()
            .any(|c| matches!(c, WorkerCmd::RequestQr)));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn pending_switch_renders_recorder_and_cancel_click_stops_capture_without_sending() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91009");
        app.input_message = "Unsent current draft".into();
        let (recorder, stopped) = crate::audio::VoiceRecorder::synthetic_gui_flow();
        app.voice_recorder = Some(recorder);
        app.switch_to_saved_account("91010".into());
        assert!(app.account_switch_pending);
        drain_commands();
        let output = render(&mut app, &ctx, Vec::new());
        assert!(
            output
                .shapes
                .iter()
                .any(|s| find_text(&s.shape, "Đang ghi âm").is_some()),
            "pending switch must show active microphone capture"
        );
        let pos = output
            .shapes
            .iter()
            .find_map(|s| find_text(&s.shape, "Hủy ghi âm"))
            .expect("pending switch must expose recorder cancel control");
        for pressed in [true, false] {
            let _ = render(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert!(
            app.voice_recorder.is_none(),
            "native egui cancel click must release recorder"
        );
        assert!(stopped.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(app.input_message, "Unsent current draft");
        assert!(
            drain_commands().is_empty(),
            "cancellation must not submit a send"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn explicit_signout_frees_recovery_capacity_and_rejects_late_batches_after_account_return() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (uin, other, forgot) in [("91031", "91032", false), ("91033", "91034", true)] {
            let (mut app, ctx) = setup(uin);
            for _ in 0..MAX_ATTACHMENT_SEND_BATCHES - 2 {
                let request = interrupted_request(uin, "thread-a");
                event(
                    &mut app,
                    &ctx,
                    GuiEvent::AttachmentBatchInterrupted { request },
                );
            }
            let late_while_other = interrupted_request(uin, "thread-a");
            let late_after_return = interrupted_request(uin, "thread-a");
            assert!(try_reserve_attachment_send().is_none());
            let signed_out = if forgot {
                GuiEvent::ForgotLockSignedOut
            } else {
                GuiEvent::LoggedOut
            };
            event(&mut app, &ctx, signed_out);
            assert!(!app.is_logged_in);
            assert!(
                app.interrupted_attachment_sends.is_empty(),
                "explicit signout must erase retained paths and captions"
            );
            assert!(!late_while_other.lifetime.is_current());
            assert!(!late_after_return.lifetime.is_current());
            assert!(
                try_reserve_attachment_send().is_some(),
                "new account must not inherit exhausted recovery slots"
            );
            event(
                &mut app,
                &ctx,
                GuiEvent::LoginSuccess {
                    name: "New synthetic account".into(),
                    uin: other.into(),
                    avatar: None,
                },
            );
            event(
                &mut app,
                &ctx,
                GuiEvent::AttachmentBatchInterrupted {
                    request: late_while_other,
                },
            );
            assert!(app.interrupted_attachment_sends.is_empty());
            event(
                &mut app,
                &ctx,
                GuiEvent::LoginSuccess {
                    name: "Returned synthetic account".into(),
                    uin: uin.into(),
                    avatar: None,
                },
            );
            event(
                &mut app,
                &ctx,
                GuiEvent::AttachmentBatchInterrupted {
                    request: late_after_return,
                },
            );
            assert!(
                app.interrupted_attachment_sends.is_empty(),
                "signout revocation survives returning to the same account"
            );
            let slots = (0..MAX_ATTACHMENT_SEND_BATCHES)
                .map(|_| try_reserve_attachment_send().expect("all stale recovery slots released"))
                .collect::<Vec<_>>();
            assert!(try_reserve_attachment_send().is_none());
            drop(slots);
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn deleting_account_recovery_revokes_its_late_events_and_preserves_other_account_recovery() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91035");
        let retained_a = interrupted_request("91035", "thread-a");
        let late_a = interrupted_request("91035", "thread-a");
        let retained_b = interrupted_request("91036", "thread-b");
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted {
                request: retained_a,
            },
        );
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted {
                request: retained_b,
            },
        );
        app.discard_account_attachment_recovery("91035");
        assert!(!late_a.lifetime.is_current());
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request: late_a },
        );
        assert_eq!(app.interrupted_attachment_sends.len(), 1);
        assert_eq!(
            app.interrupted_attachment_sends[0].scope.account_uin(),
            "91036"
        );
        assert!(app.interrupted_attachment_sends[0].lifetime.is_current());
        assert!(app.input_message.is_empty());
        assert!(app.pending_attachments.is_empty());
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn missing_recipient_recovery_can_be_discarded_by_real_gui_without_touching_other_accounts() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91037");
        app.user_name.clear();
        let missing_a = interrupted_request("91037", "missing-recipient-a");
        let missing_b = interrupted_request("91038", "missing-recipient-b");
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request: missing_a },
        );
        event(
            &mut app,
            &ctx,
            GuiEvent::AttachmentBatchInterrupted { request: missing_b },
        );
        app.threads.clear();
        drain_commands();
        let output = render(&mut app, &ctx, Vec::new());
        assert!(output
            .shapes
            .iter()
            .any(|shape| find_text(&shape.shape, "Tài khoản hiện tại").is_some()));
        assert!(output
            .shapes
            .iter()
            .any(|shape| find_text(&shape.shape, "Tài khoản khác").is_some()));
        assert!(output
            .shapes
            .iter()
            .all(|shape| find_text(&shape.shape, "91037").is_none()));
        assert!(output
            .shapes
            .iter()
            .all(|shape| find_text(&shape.shape, "91038").is_none()));
        let pos = output
            .shapes
            .iter()
            .find_map(|shape| find_text(&shape.shape, "Bỏ các lô chưa gửi"))
            .expect(
                "a missing recipient must not strand a retained batch without a discard control",
            );
        for pressed in [true, false] {
            let _ = render(
                &mut app,
                &ctx,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(app.interrupted_attachment_sends.len(), 1);
        assert_eq!(
            app.interrupted_attachment_sends[0].scope.account_uin(),
            "91038"
        );
        assert!(app.input_message.is_empty());
        assert!(app.pending_attachments.is_empty());
        assert!(
            !drain_commands().iter().any(|command| matches!(
                command,
                WorkerCmd::SendAttachments { .. }
                    | WorkerCmd::SendMessage { .. }
                    | WorkerCmd::SendQuote { .. }
            )),
            "discarding recovery must never send it to another recipient"
        );
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn same_account_reauthentication_preserves_composer_and_editor_but_stops_expired_microphone() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (uin, editing) in [("91027", false), ("91028", true)] {
            let (mut app, ctx) = setup(uin);
            let db = seed_target_draft(&mut app);
            app.input_message = "Current unsent or edited text".into();
            app.replying_to = Some(app.threads[0].messages[0].clone());
            app.pending_attachments
                .push(attachments::PendingAttachment {
                    path: "prepared-before-expiry.txt".into(),
                    dims: None,
                    thumb: None,
                });
            if editing {
                app.editing_message = Some(EditingMessage {
                    thread_id: "thread-a".into(),
                    is_group: false,
                    msg_id: "message-being-edited".into(),
                    msg_ts: 1000,
                    old_text: "Old sent text".into(),
                    draft: "Suspended unsent text".into(),
                });
            }
            let scheduled = crate::scheduler::ScheduledMessage {
                id: 7,
                thread_id: "thread-b".into(),
                thread_name: "Synthetic B".into(),
                is_group: false,
                text: "Private scheduled editor text".into(),
                deliver_at: 2000,
                created_at: 1000,
                status: "pending".into(),
                error_msg: String::new(),
            };
            app.scheduled_items = vec![scheduled.clone()];
            app.schedule_editor.edit(&scheduled);
            app.schedule_modal_open = true;
            let old_scope = app.composer_attachment_scope();
            let (recorder, stopped) = crate::audio::VoiceRecorder::synthetic_gui_flow();
            app.voice_recorder = Some(recorder);
            event(
                &mut app,
                &ctx,
                GuiEvent::SessionExpired("Synthetic authentication expiry".into()),
            );
            assert!(!app.is_logged_in);
            assert!(
                app.voice_recorder.is_none(),
                "hidden expired-session UI must release microphone"
            );
            assert!(stopped.load(std::sync::atomic::Ordering::Relaxed));
            assert!(!old_scope.is_current(&app.user_uin, app.composer_attachment_generation));
            event(
                &mut app,
                &ctx,
                GuiEvent::LoginSuccess {
                    name: "Same account reauthenticated".into(),
                    uin: uin.into(),
                    avatar: None,
                },
            );
            event(
                &mut app,
                &ctx,
                GuiEvent::AttachmentsPrepared {
                    scope: old_scope,
                    batch: attachments::PreparedBatch {
                        items: vec![attachments::PreparedAttachment {
                            path: "late-expired-session-file.txt".into(),
                            preview: None,
                        }],
                        truncated: 0,
                    },
                },
            );
            assert!(app.is_logged_in);
            assert_eq!(app.user_uin, uin);
            assert_eq!(app.threads.len(), 2);
            assert_eq!(app.input_message, "Current unsent or edited text");
            assert_eq!(
                app.pending_attachments[0].path,
                std::path::PathBuf::from("prepared-before-expiry.txt")
            );
            assert_eq!(
                app.pending_attachments.len(),
                1,
                "old preparation must remain stale after same-account login"
            );
            assert_eq!(
                app.replying_to.as_ref().map(|m| m.id.as_str()),
                Some("quoted-message")
            );
            assert_eq!(app.editing_message.is_some(), editing);
            if editing {
                assert_eq!(
                    app.editing_message.as_ref().unwrap().draft,
                    "Suspended unsent text"
                );
            }
            assert_eq!(app.schedule_editor.editing_id(), Some(7));
            assert_eq!(
                app.schedule_editor.text(&app.input_message),
                "Private scheduled editor text"
            );
            assert!(app.schedule_modal_open);
            assert_eq!(
                app.draft_map.get("thread-b").map(String::as_str),
                Some("Unsent target draft")
            );
            let store = crate::store::MessageStore::open(&db).unwrap();
            assert_eq!(
                store.get_draft("thread-b").unwrap().text,
                "Unsent target draft"
            );
            assert!(
                app.voice_recorder.is_none(),
                "reauthentication must not restart capture"
            );
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn different_account_login_clears_previous_composer_attachments_and_editors() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91029");
        seed_schedule(&mut app);
        app.pending_attachments
            .push(attachments::PendingAttachment {
                path: "previous-account-file.txt".into(),
                dims: None,
                thumb: None,
            });
        app.replying_to = Some(app.threads[0].messages[0].clone());
        app.editing_message = Some(EditingMessage {
            thread_id: "thread-a".into(),
            is_group: false,
            msg_id: "old-message".into(),
            msg_ts: 1000,
            old_text: "Old text".into(),
            draft: "Private A draft".into(),
        });
        event(
            &mut app,
            &ctx,
            GuiEvent::LoginSuccess {
                name: "Different account B".into(),
                uin: "91030".into(),
                avatar: None,
            },
        );
        assert_eq!(app.user_uin, "91030");
        assert!(app.input_message.is_empty());
        assert!(app.pending_attachments.is_empty());
        assert!(app.editing_message.is_none());
        assert!(app.replying_to.is_none());
        assert!(!app.schedule_modal_open);
        assert_eq!(app.schedule_editor.editing_id(), None);
        assert!(app.draft_map.is_empty());
        assert!(app.draft_reply_map.is_empty());
        assert!(app.threads.is_empty());
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn new_account_login_saves_its_first_draft_when_switching_away() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91031");
        assert_eq!(app.composer_draft_loaded_for.as_deref(), Some("thread-a"));
        event(
            &mut app,
            &ctx,
            GuiEvent::LoginSuccess {
                name: "New account B".into(),
                uin: "91032".into(),
                avatar: None,
            },
        );
        event(
            &mut app,
            &ctx,
            GuiEvent::ThreadsUpdated(vec![thread("first-thread-b")]),
        );
        assert_eq!(app.threads[app.selected_thread_index].id, "first-thread-b");
        app.input_message = "First B draft".into();
        drain_commands();

        app.switch_to_saved_account("91031".into());

        assert!(drain_commands().iter().any(|command| matches!(
            command,
            WorkerCmd::SwitchAccount { outgoing_draft: Some((uin, draft)), .. }
                if uin == "91032"
                    && draft.thread_id == "first-thread-b"
                    && draft.text == "First B draft"
        )));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn script_success_and_failure_queued_before_wipe_do_not_restore_content() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91101");
        let scope = crate::scheduler::ScheduledDispatchScope::capture();
        let failed_history = failed_text_history("91101");
        {
            let _wipe = crate::account_manager::begin_local_data_wipe("91101").unwrap();
            std::fs::remove_file(crate::store::db_path_for_account("91101")).unwrap();
        }
        drop(
            crate::store::MessageStore::open(&crate::store::db_path_for_account("91101")).unwrap(),
        );
        app.toast_notice = None;
        event(
            &mut app,
            &ctx,
            GuiEvent::ScriptMessageSent {
                scope: scope.clone(),
                thread_id: "thread-a".into(),
                msg: ChatMessage {
                    id: "stale-script".into(),
                    text: "wiped script".into(),
                    ..Default::default()
                },
            },
        );
        event(
            &mut app,
            &ctx,
            GuiEvent::ScriptSendFailed {
                scope,
                error: "stale error".into(),
            },
        );
        assert!(app.toast_notice.is_none());
        event(
            &mut app,
            &ctx,
            GuiEvent::TextSendFailed {
                thread_id: "thread-a".into(),
                history: Some(failed_history),
                msg: ChatMessage {
                    id: "stale-failure".into(),
                    text: "wiped failure".into(),
                    ..Default::default()
                },
                error: "late request failure".into(),
            },
        );
        assert!(!app.threads[0]
            .messages
            .iter()
            .any(|m| m.id == "stale-script" || m.id == "stale-failure"));
        event(
            &mut app,
            &ctx,
            GuiEvent::TextSendFailed {
                thread_id: "thread-a".into(),
                history: None,
                msg: ChatMessage {
                    id: "offline-failure".into(),
                    text: "offline user text".into(),
                    ..Default::default()
                },
                error: "offline".into(),
            },
        );
        assert!(app.threads[0]
            .messages
            .iter()
            .any(|m| m.id == "offline-failure"));
        let current = crate::scheduler::ScheduledDispatchScope::capture();
        event(
            &mut app,
            &ctx,
            GuiEvent::ScriptMessageSent {
                scope: current,
                thread_id: "thread-a".into(),
                msg: ChatMessage {
                    id: "current-script".into(),
                    text: "current script".into(),
                    ..Default::default()
                },
            },
        );
        assert!(app.threads[0]
            .messages
            .iter()
            .any(|m| m.id == "current-script"));
        let scope = drain_commands()
            .into_iter()
            .find_map(|command| match command {
                WorkerCmd::PersistThreads { scope, .. } => Some(scope),
                _ => None,
            })
            .expect("script completion queues generation-owned persistence");
        let db = crate::store::db_path_for_account("91101");
        {
            let _wipe = crate::account_manager::begin_local_data_wipe("91101").unwrap();
            std::fs::remove_file(&db).unwrap();
        }
        assert!(crate::chat::persist_polled_threads(&scope, &db, &app.threads).is_err());
        assert!(!std::path::Path::new(&db).exists());
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn stale_refresh_threads_after_wipe_cannot_restore_gui_or_account_data() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91111");
        let scope = crate::scheduler::ScheduledDispatchScope::capture();
        let db = crate::store::db_path_for_account("91111");
        crate::store::MessageStore::open(&db).expect("seed account history");
        let cache = crate::account_manager::threads_snapshot_path("91111");
        crate::chat::save_threads_cache_for("91111", &[thread("stale-refresh")]);
        {
            let _wipe = crate::account_manager::begin_local_data_wipe("91111").unwrap();
            for path in [
                std::path::PathBuf::from(&db),
                std::path::PathBuf::from(format!("{db}-wal")),
                std::path::PathBuf::from(format!("{db}-shm")),
                cache.clone(),
            ] {
                let _ = std::fs::remove_file(path);
            }
        }

        event(
            &mut app,
            &ctx,
            GuiEvent::ScopedThreadsUpdated {
                scope,
                threads: vec![thread("stale-refresh")],
            },
        );

        assert!(!app.threads.iter().any(|t| t.id == "stale-refresh"));
        assert!(!std::path::Path::new(&db).exists());
        assert!(!cache.exists());
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn expired_script_send_requests_login_without_creating_failed_user_history() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91102");
        let scope = crate::scheduler::ScheduledDispatchScope::capture();
        let error: anyhow::Error = crate::session::SessionError {
            code: 600,
            message: "expired".into(),
            url: String::new(),
        }
        .into();
        let tx = GuiTx::new(app.event_tx.clone(), ctx.clone());
        worker::report_script_send_error(scope.clone(), &error, &tx, &ctx);
        let commands = drain_commands();
        assert!(commands
            .iter()
            .any(|cmd| matches!(cmd, WorkerCmd::RequestQrForAccount { .. })));
        app.check_events(&ctx);
        assert!(app.toast_notice.as_ref().unwrap().0.contains("Script"));
        assert_eq!(app.threads[0].messages.len(), 1);
        assert!(app.input_message.is_empty());
        crate::account_manager::set_active_uin("91103");
        crate::account_manager::set_active_uin("91102");
        worker::report_script_send_error(scope, &error, &tx, &ctx);
        assert!(drain_commands().is_empty());
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn script_load_after_expiry_cannot_consume_new_request_for_same_account() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91104");
        let old_scope = crate::scheduler::ScheduledDispatchScope::capture();
        app.script_loading_threads.insert("thread-a".into(), 1);
        event(&mut app, &ctx, GuiEvent::SessionExpired("expired".into()));
        assert!(app.script_loading_threads.is_empty());
        event(
            &mut app,
            &ctx,
            GuiEvent::LoginSuccess {
                name: "same account".into(),
                uin: "91104".into(),
                avatar: None,
            },
        );
        app.script_loading_threads.insert("thread-a".into(), 2);
        event(
            &mut app,
            &ctx,
            GuiEvent::ThreadScriptsLoaded {
                scope: old_scope,
                request_id: 1,
                thread_id: "thread-a".into(),
                scripts: vec![],
                logs: vec![],
            },
        );
        assert_eq!(app.script_loading_threads.get("thread-a"), Some(&2));
        let scope = crate::scheduler::ScheduledDispatchScope::capture();
        event(
            &mut app,
            &ctx,
            GuiEvent::ThreadScriptsLoaded {
                scope,
                request_id: 2,
                thread_id: "thread-a".into(),
                scripts: vec![],
                logs: vec![],
            },
        );
        assert!(app.script_loading_threads.is_empty());
        assert!(app.script_list_cache.contains_key("thread-a"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn draft_storage_error_is_distinct_from_invalidated_history() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91105");
        event(&mut app, &ctx, GuiEvent::FailedTextDraftSaved(Ok(false)));
        assert!(app
            .toast_notice
            .as_ref()
            .unwrap()
            .0
            .contains("lịch sử đã thay đổi"));
        event(
            &mut app,
            &ctx,
            GuiEvent::FailedTextDraftSaved(Err("database is locked".into())),
        );
        assert!(app
            .toast_notice
            .as_ref()
            .unwrap()
            .0
            .contains("Không lưu được bản nháp"));
        assert!(!app
            .toast_notice
            .as_ref()
            .unwrap()
            .0
            .contains("lịch sử đã thay đổi"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn account_deletion_and_privacy_do_not_wait_on_lifecycle_gate_on_gui() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, ctx) = setup("91106");
        let gate = crate::account_manager::lock_local_data_lifecycle("91106").unwrap();
        app.account_switch_pending = true;
        app.request_saved_account_deletion("91110".into(), &ctx);
        assert!(!app.deleting_accounts.contains("91110"));
        app.account_switch_pending = false;
        let start = std::time::Instant::now();
        app.request_script_privacy("thread-a", None, &ctx);
        app.request_saved_account_deletion("91107".into(), &ctx);
        assert!(
            start.elapsed() < std::time::Duration::from_millis(500),
            "GUI waited on lifecycle gate"
        );
        assert!(app.script_privacy_pending.contains_key("thread-a"));
        app.switch_to_saved_account("91107".into());
        assert!(
            !app.account_switch_pending,
            "an account being deleted cannot become active"
        );
        app.toast_notice = None;
        assert!(!app
            .event_rx
            .try_iter()
            .any(|ev| matches!(ev, GuiEvent::SavedAccountDeleted { .. })));
        drop(gate);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.script_privacy_pending.contains_key("thread-a") || app.toast_notice.is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "background task did not finish"
            );
            app.check_events(&ctx);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(app.script_privacy_cache.contains_key("thread-a"));
        assert!(!app.deleting_accounts.contains("91107"));
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn profile_direct_message_preserves_drafts_for_existing_and_new_conversations() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for (uin, uid) in [("91108", "thread-b"), ("91109", "new-thread")] {
            let (mut app, ctx) = setup(uin);
            app.input_message = "original draft".into();
            app.replying_to = Some(app.threads[0].messages[0].clone());
            app.mention_profile_sheet = Some(MentionProfileSheet {
                uid: uid.into(),
                name: "Synthetic peer".into(),
                avatar: None,
                role_label: String::new(),
                role_kind: String::new(),
                thread_id: "thread-a".into(),
                is_group_context: false,
            });
            let draw = |app: &mut ZaloGuiApp, events| {
                ctx.run(input(events), |ctx| {
                    let pal = app.palette();
                    app.render_mention_profile_sheet(ctx, &pal);
                })
            };
            draw(&mut app, vec![]);
            let output = draw(&mut app, vec![]);
            let pos = output
                .shapes
                .iter()
                .find_map(|s| find_text(&s.shape, "Nhắn tin riêng"))
                .expect("DM row rendered");
            for pressed in [true, false] {
                draw(
                    &mut app,
                    vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            assert_eq!(app.threads[app.selected_thread_index].id, uid);
            assert_eq!(
                app.draft_map.get("thread-a").map(String::as_str),
                Some("original draft")
            );
            app.input_message = "peer draft".into();
            let original = app.threads.iter().position(|t| t.id == "thread-a").unwrap();
            app.switch_thread_with_draft(original);
            assert_eq!(app.input_message, "original draft");
            assert_eq!(
                app.replying_to.as_ref().map(|m| m.id.as_str()),
                Some("quoted-message")
            );
            assert_eq!(
                app.draft_map.get(uid).map(String::as_str),
                Some("peer draft")
            );
        }
    }

    #[test]
    #[ignore = "run by Cargo isolated GUI flow wrapper"]
    fn zz_closed_command_channel_retains_text_reply_active_edit_and_attachments() {
        let _guard = GUI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (mut app, _ctx) = setup("91025");
        COMMANDS
            .get()
            .unwrap()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .close();
        app.input_message = "Unsent text on worker failure".into();
        app.replying_to = Some(app.threads[0].messages[0].clone());
        assert!(!app.submit_composer_text("thread-a", false));
        assert_eq!(app.input_message, "Unsent text on worker failure");
        assert_eq!(
            app.replying_to.as_ref().map(|m| m.id.as_str()),
            Some("quoted-message")
        );
        app.editing_message = Some(EditingMessage {
            thread_id: "thread-a".into(),
            is_group: false,
            msg_id: "old-sent-message".into(),
            msg_ts: 1000,
            old_text: "Original sent message".into(),
            draft: "Suspended unsent composer".into(),
        });
        assert!(!app.submit_composer_text("thread-a", false));
        assert_eq!(app.input_message, "Unsent text on worker failure");
        assert_eq!(
            app.editing_message.as_ref().unwrap().draft,
            "Suspended unsent composer"
        );
        app.pending_attachments
            .push(attachments::PendingAttachment {
                path: "unsent-on-closed-worker.txt".into(),
                dims: None,
                thumb: None,
            });
        assert!(!app.submit_composer_attachments("thread-a", false));
        assert_eq!(app.input_message, "Unsent text on worker failure");
        assert_eq!(
            app.pending_attachments[0].path,
            std::path::PathBuf::from("unsent-on-closed-worker.txt")
        );
        assert_eq!(
            app.editing_message.as_ref().unwrap().draft,
            "Suspended unsent composer"
        );
        app.begin_add_account();
        assert!(!app.account_switch_pending);
        assert!(app.is_logged_in);
        assert_eq!(app.input_message, "Unsent text on worker failure");
    }
}
