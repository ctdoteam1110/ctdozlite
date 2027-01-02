//! Run the workspace renderer with counters injected into a disposable source tree.
//! This keeps instrumentation out of release builds and exercises the pre-fix renderer too.
use std::{fs, path::Path, process::Command};

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let dest = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &dest);
        } else {
            fs::copy(path, dest).unwrap();
        }
    }
}

#[test]
fn search_frame_work_and_scroll_endpoints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tmp = tempfile::tempdir().unwrap();
    let project = tmp.path();
    copy_tree(&root.join("src"), &project.join("src"));
    let manifest = fs::read_to_string(root.join("Cargo.toml"))
        .unwrap()
        .replace(
            "path = \"crates/",
            &format!(
                "path = \"{}/crates/",
                root.display().to_string().replace('\\', "/")
            ),
        );
    fs::write(project.join("Cargo.toml"), manifest).unwrap();
    fs::copy(root.join("Cargo.lock"), project.join("Cargo.lock")).unwrap();
    let ws = project.join("src/gui/workspace.rs");
    let mut code = fs::read_to_string(&ws).unwrap();
    for (anchor, counter) in [
        (
            "if let Some(target_tid) = query.in_thread.as_deref()",
            "super::MATCHES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
        ),
        (
            "let row = crate::gui::with_media_fetch_allowed(",
            "super::ROWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
        ),
    ] {
        assert_eq!(code.matches(anchor).count(), 1);
        code = code.replace(anchor, &format!("{counter}\n{anchor}"));
    }
    fs::write(ws, code).unwrap();
    let gui = project.join("src/gui.rs");
    let mut code = fs::read_to_string(&gui).unwrap();
    // Suppress external services in the synthetic account.
    for line in [
        "spawn_session_worker(session, gui_tx, cc.egui_ctx.clone());",
        "screenshot_overlay::install_global_hotkey(cc.egui_ctx.clone());",
    ] {
        assert!(code.contains(line));
        code = code.replace(line, "");
    }
    code = code.replace("tray: tray::spawn(cc.egui_ctx.clone()),", "tray: None,");
    code = code.replace(
        "crate::store::db_path_for_account(&user_uin);",
        "String::from(\":memory:\");",
    );
    code.push_str(HARNESS);
    fs::write(gui, code).unwrap();
    fs::create_dir(project.join("examples")).unwrap();
    fs::write(
        project.join("examples/search_frames.rs"),
        "fn main() { zalo_rust::gui::search_frames() }",
    )
    .unwrap();
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
    let status = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "run",
            "--offline",
            "--locked",
            "--example",
            "search_frames",
            "--manifest-path",
        ])
        .arg(project.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(target)
        .env("SEARCH_FRAME_DATA", project.join("data"))
        .status()
        .unwrap();
    assert!(status.success());
}

const HARNESS: &str = r##"
static MATCHES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static ROWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn search_frames() {
    use std::sync::atomic::Ordering::Relaxed;
    let dir = std::env::var("SEARCH_FRAME_DATA").unwrap();
    crate::data_dir::initialize(&["test".into(), "--data-dir".into(), dir]).unwrap();
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let thread = Thread {
        id: "peer".into(), name: "Hội thoại".into(), preview: "Bản xem trước".into(),
        messages: (1..=2000).map(|i| ChatMessage {
            id: i.to_string(), sender: "Peer".into(),
            ts: 1_700_000_000_000 + i * 1000,
            text: format!("Thanh toán cuối tháng #{i:04}"),
            ..Default::default()
        }).collect(),
        ..Default::default()
    };
    let mut app = ZaloGuiApp::new(&cc, Session::new(false, false, false).unwrap(), false, vec![thread]);
    app.in_chat_search_open = true;
    let pal = app.palette();
    let events = std::cell::RefCell::new(Vec::new());
    let screen_width = std::cell::Cell::new(1280.0_f32);
    let frame_items = |app: &mut ZaloGuiApp| {
        let raw = egui::RawInput {
            events: events.take(),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(screen_width.get(), 800.))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.render_chat_workspace(ui, &pal));
        out.textures_delta.clear();
        let min_x = app.settings.sidebar_width.unwrap_or(350.) + 62.;
        out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.pos.x > min_x
                && s.clip_rect.intersects(t.visual_bounding_rect()) => Some((t.pos.y, t.galley.text().to_owned())),
            _ => None
        }).collect::<Vec<_>>()
    };
    let frame = |app: &mut ZaloGuiApp| {
        frame_items(app).into_iter().map(|(_, text)| text).collect::<Vec<_>>()
    };
    let top_visible = |items: &[(f32, String)]| -> (f32, String) {
        let (y, text) = items
            .iter()
            .filter(|(_, text)| text.contains("Thanh toán cuối tháng #"))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("expected a visible search message");
        let tag = text
            .split("Thanh toán cuối tháng #")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .expect("expected message tag");
        (*y, format!("#{tag}"))
    };
    let assert_steady = |app: &mut ZaloGuiApp, label: &str| {
        for _ in 0..4 { frame(app); }
        for _ in 0..5 {
            MATCHES.store(0, Relaxed);
            ROWS.store(0, Relaxed);
            frame(app);
            let work = (MATCHES.load(Relaxed), ROWS.load(Relaxed));
            assert!(work.0 == 0 && work.1 <= 80, "{label}: {work:?} (matches, layouts)");
        }
    };
    for (query, count) in [("thanh toán", 2000), ("cuoi thang", 2000), ("hoanphi", 0)] {
        app.in_chat_search_query = query.into();
        for _ in 0..4 { frame(&mut app); }
        let mut times = Vec::new();
        for _ in 0..21 {
            MATCHES.store(0, Relaxed);
            ROWS.store(0, Relaxed);
            let start = std::time::Instant::now();
            let labels = frame(&mut app);
            times.push(start.elapsed());
            assert!(labels.contains(&format!("{count} kết quả")));
            let work = (MATCHES.load(Relaxed), ROWS.load(Relaxed));
            assert!(work.0 == 0 && work.1 <= 80, "{query}: {work:?} (matches, layouts)");
        }
        times.sort();
        eprintln!("{query} median {:?}", times[10]);
        if count > 0 {
            for (delta, endpoint) in [(300_000., "#0001"), (-300_000., "#2000")] {
                events.replace(vec![
                    egui::Event::PointerMoved(Pos2::new(900., 400.)),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0., delta),
                        phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
                let reached = (0..30).any(|_| frame(&mut app).iter().any(|s| s.contains(endpoint)));
                assert!(reached, "{query} {endpoint}");
            }
        }
    }
    app.threads[0].messages[37].text = "hoanphi #0038".into();
    let labels = frame(&mut app);
    assert!(labels.contains(&"1 kết quả".to_owned()));
    assert!(labels.iter().any(|s| s.contains("hoanphi #0038")));

    app.in_chat_search_query = "thanh toán".into();
    for msg in &mut app.threads[0].messages[970..1030] {
        msg.text.push_str("\ndòng hai\ndòng ba\ndòng bốn");
    }
    frame(&mut app);
    app.quote_jump = Some(QuoteJump::new("peer".into(), "1000".into(), Duration::from_secs(30)));
    frame(&mut app);
    assert!(app.quote_jump.as_ref().unwrap().scroll_pending);
    for _ in 0..12 { frame(&mut app); }
    assert!(!app.quote_jump.as_ref().unwrap().scroll_pending);
    assert!(frame(&mut app).iter().any(|s| s.contains("#1000")));

    // Varying-height rows: verify revision bumps, inserts, and removals above the viewport
    // keep the top message and its sub-row offset anchored.
    app.quote_jump = None;
    app.in_chat_search_query = "thanh toán".into();
    for (idx, msg) in app.threads[0].messages.iter_mut().enumerate() {
        let n = idx + 1;
        let mut text = format!("Thanh toán cuối tháng #{n:04}");
        match idx % 5 {
            0 => text.push_str("\ndòng hai\ndòng ba\ndòng bốn\ndòng năm"),
            2 => text.push_str("\ndòng hai\ndòng ba"),
            _ => {}
        }
        msg.text = text;
    }
    for _ in 0..6 { frame(&mut app); }
    for delta in [20_000., -19.] {
        events.replace(vec![
            egui::Event::PointerMoved(Pos2::new(900., 400.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0., delta),
                phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        // Wheel scrolling is smoothed, so let it settle before comparing positions.
        for _ in 0..60 { frame(&mut app); }
    }
    assert_steady(&mut app, "middle steady before rebuild");
    let (top_y, top_tag) = top_visible(&frame_items(&mut app));
    let top_num: usize = top_tag.trim_start_matches('#').parse().unwrap();
    assert!(top_num > 100 && top_num < 1900, "expected middle row, got {top_tag}");

    // Periodic compaction trims nothing here, so the cached result stays.
    MATCHES.store(0, Relaxed);
    app.compact_session_memory();
    let (after_compact_y, after_compact_tag) = top_visible(&frame_items(&mut app));
    assert_eq!(after_compact_tag, top_tag, "compaction jumped from {top_tag} to {after_compact_tag}");
    assert!((after_compact_y - top_y).abs() <= 1.0, "compaction shifted y: {top_y} -> {after_compact_y}");
    assert_eq!(MATCHES.load(Relaxed), 0, "compaction that trims nothing must not search again");
    let _ = app.threads.as_mut_slice();
    let (after_rev_y, after_rev_tag) = top_visible(&frame_items(&mut app));
    assert_eq!(after_rev_tag, top_tag, "revision bump jumped from {top_tag} to {after_rev_tag}");
    assert!((after_rev_y - top_y).abs() <= 1.0, "revision bump shifted y: {top_y} -> {after_rev_y}");
    assert_steady(&mut app, "middle steady after revision bump");

    // Insert tall matching messages both far above and immediately above the viewport.
    let top_idx = app.threads[0]
        .messages
        .iter()
        .position(|m| m.id == top_num.to_string())
        .unwrap();
    for k in 0..10 {
        app.threads[0].messages.insert(0, ChatMessage {
            id: format!("ins_far_{k}"),
            sender: "Peer".into(),
            ts: 1_699_999_000_000 + k as i64 * 1000,
            text: format!("Thanh toán cuối tháng #ins_far_{k}\ndòng thêm hai\ndòng thêm ba\ndòng thêm bốn"),
            ..Default::default()
        });
    }
    let near_insert_at = top_idx + 10 - 2;
    let base_ts = app.threads[0].messages[near_insert_at].ts;
    for k in 0..4 {
        app.threads[0].messages.insert(near_insert_at, ChatMessage {
            id: format!("ins_near_{k}"),
            sender: "Peer".into(),
            ts: base_ts - (4 - k as i64),
            text: format!("Thanh toán cuối tháng #ins_near_{k}\ndòng gần hai\ndòng gần ba\ndòng gần bốn\ndòng gần năm"),
            ..Default::default()
        });
    }
    let mut after_ins = top_visible(&frame_items(&mut app));
    for _ in 0..3 { after_ins = top_visible(&frame_items(&mut app)); }
    assert_eq!(after_ins.1, top_tag, "insert above viewport jumped from {top_tag} to {}", after_ins.1);
    assert!((after_ins.0 - top_y).abs() <= 1.0, "insert above viewport shifted y: {top_y} -> {}", after_ins.0);
    assert_steady(&mut app, "middle steady after insert above");

    // Remove matching messages both immediately above and far above the viewport.
    let cur_top_idx = app.threads[0]
        .messages
        .iter()
        .position(|m| m.id == top_num.to_string())
        .unwrap();
    app.threads[0].messages.drain(cur_top_idx - 6..cur_top_idx - 1);
    app.threads[0].messages.drain(0..15);
    let mut after_rem = top_visible(&frame_items(&mut app));
    for _ in 0..3 { after_rem = top_visible(&frame_items(&mut app)); }
    assert_eq!(after_rem.1, top_tag, "remove above viewport jumped from {top_tag} to {}", after_rem.1);
    assert!((after_rem.0 - top_y).abs() <= 1.0, "remove above viewport shifted y: {top_y} -> {}", after_rem.0);
    assert_steady(&mut app, "middle steady after remove above");

    // Mutate a row right below the top message and verify its height updates instead of staying stale.
    let next_tag = format!("#{:04}", top_num + 1);
    let after_next_tag = format!("#{:04}", top_num + 2);
    let y_of = |items: &[(f32, String)], needle: &str| -> f32 {
        items
            .iter()
            .find(|(_, text)| text.contains(needle))
            .map(|(y, _)| *y)
            .unwrap_or_else(|| panic!("missing visible message {needle}"))
    };
    let before_items = frame_items(&mut app);
    let before_gap = y_of(&before_items, &after_next_tag) - y_of(&before_items, &next_tag);
    let next_idx = app.threads[0]
        .messages
        .iter()
        .position(|m| m.id == (top_num + 1).to_string())
        .unwrap();
    app.threads[0].messages[next_idx]
        .text
        .push_str("\nthêm dòng 1\nthêm dòng 2\nthêm dòng 3\nthêm dòng 4\nthêm dòng 5\nthêm dòng 6");
    let mut after_edit_items = frame_items(&mut app);
    for _ in 0..2 { after_edit_items = frame_items(&mut app); }
    let after_gap = y_of(&after_edit_items, &after_next_tag) - y_of(&after_edit_items, &next_tag);
    assert!(after_gap > before_gap + 50.0, "changed message kept stale height: gap {before_gap} -> {after_gap}");
    assert_eq!(top_visible(&after_edit_items).1, top_tag);

    // Resize width and verify layout invalidates old heights while keeping the viewport anchored.
    screen_width.set(760.0);
    let mut after_resize = top_visible(&frame_items(&mut app));
    for _ in 0..4 { after_resize = top_visible(&frame_items(&mut app)); }
    assert_eq!(after_resize.1, top_tag, "width resize jumped from {top_tag} to {}", after_resize.1);
    assert_steady(&mut app, "middle steady after width resize");
    screen_width.set(1280.0);
    for _ in 0..4 { frame(&mut app); }

    // Start deep inside a tall message with measured tall messages above it, so resetting the
    // heights moves it out of the drawn range: a resize must return to the same place in it.
    let tall_idx = app.threads[0].messages.iter().position(|m| m.id == top_num.to_string()).unwrap();
    for msg in &mut app.threads[0].messages[tall_idx - 5..=tall_idx] {
        msg.text.push_str(&"\ndòng cao".repeat(40));
    }
    let scroll = |app: &mut ZaloGuiApp, delta: f32| {
        events.replace(vec![
            egui::Event::PointerMoved(Pos2::new(700., 400.)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0., delta),
                phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..60 { frame(app); }
    };
    for _ in 0..10 { scroll(&mut app, 400.); }
    for _ in 0..40 {
        let (y, tag) = top_visible(&frame_items(&mut app));
        if tag == top_tag && y < -100. { break; }
        scroll(&mut app, -200.);
    }
    let (tall_y, tall_tag) = top_visible(&frame_items(&mut app));
    assert_eq!(tall_tag, top_tag, "expected to start inside the tall message");
    for width in [760.0, 1280.0] {
        screen_width.set(width);
        let mut after = top_visible(&frame_items(&mut app));
        for _ in 0..6 { after = top_visible(&frame_items(&mut app)); }
        assert_eq!(after.1, tall_tag, "resize to {width} jumped from {tall_tag} to {}", after.1);
        assert!((after.0 - tall_y).abs() <= 2.0, "resize to {width} shifted y: {tall_y} -> {}", after.0);
    }
    assert_steady(&mut app, "tall message steady after resize");

    // Sticking to the bottom keeps working when new matching messages arrive.
    events.replace(vec![
        egui::Event::PointerMoved(Pos2::new(900., 400.)),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point, delta: Vec2::new(0., -300_000.),
            phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ]);
    let reached_bottom = (0..30).any(|_| frame(&mut app).iter().any(|s| s.contains("#2000")));
    assert!(reached_bottom, "expected to reach bottom #2000");
    app.threads[0].messages.push(ChatMessage {
        id: "2001".into(),
        sender: "Peer".into(),
        ts: 1_700_000_000_000 + 2001 * 1000,
        text: "Thanh toán cuối tháng #2001".into(),
        ..Default::default()
    });
    let stuck_bottom = (0..8).any(|_| frame(&mut app).iter().any(|s| s.contains("#2001")));
    assert!(stuck_bottom, "expected stick_to_bottom to show new #2001");
}
"##;
