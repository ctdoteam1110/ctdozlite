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
    let frame = |app: &mut ZaloGuiApp| {
        let raw = egui::RawInput {
            events: events.take(),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280., 800.))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.render_chat_workspace(ui, &pal));
        out.textures_delta.clear();
        out.shapes.iter().filter_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.pos.x > app.settings.sidebar_width.unwrap_or(350.) + 62.
                && s.clip_rect.intersects(t.visual_bounding_rect()) => Some(t.galley.text().to_owned()),
            _ => None
        }).collect::<Vec<_>>()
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
}
"##;
