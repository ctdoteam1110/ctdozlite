use std::path::Path;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use zalo_rust::{account_manager, chat, scheduler::ScheduledDispatchScope, store::MessageStore};

fn wait_file(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {}",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

struct TestChild(Child);

impl Drop for TestChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn child(role: &str, dir: &Path) -> TestChild {
    TestChild(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "gui_wipe_invalidates_headless_context_across_processes",
                "--nocapture",
            ])
            .env("CTDOZ_LIFECYCLE_ROLE", role)
            .current_dir(dir)
            .spawn()
            .unwrap(),
    )
}

fn join(mut child: TestChild) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success(), "lifecycle child failed: {status}");
            return;
        }
        if Instant::now() >= deadline {
            panic!("lifecycle child deadlocked");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn gui_wipe_invalidates_headless_context_across_processes() {
    match std::env::var("CTDOZ_LIFECYCLE_ROLE").as_deref() {
        Ok("headless") => {
            account_manager::set_active_uin("account-a");
            let scope = ScheduledDispatchScope::capture();
            let db = zalo_rust::store::db_path_for_account("account-a");
            let threads = vec![chat::Thread {
                id: "thread-a".into(),
                ..Default::default()
            }];
            // SQLite failure must retain the current batch and its cache fallback.
            std::fs::create_dir(&db).unwrap();
            chat::persist_polled_threads(&scope, &db, &threads).unwrap();
            assert_eq!(chat::load_threads_cache_for("account-a")[0].id, "thread-a");
            std::fs::remove_dir(&db).unwrap();
            chat::persist_polled_threads(&scope, &db, &threads).unwrap();
            let script = zalo_rust::thread_script::ThreadScript {
                name: "note".into(),
                code: "set_note(thread_id, \"valid note\"); \"ok\"".into(),
                enabled: true,
                ..Default::default()
            };
            zalo_rust::thread_script::run_script_scoped(
                &scope,
                &db,
                &threads,
                "thread-a",
                &script,
                &zalo_rust::thread_script::ScriptEvent::manual(),
            )
            .unwrap();
            assert_eq!(
                MessageStore::open(&db).unwrap().get_group_note("thread-a"),
                "valid note"
            );
            let gate = account_manager::lock_local_data_lifecycle("account-a").unwrap();
            std::fs::write("headless-ready", "").unwrap();
            wait_file(Path::new("release-headless"));
            drop(gate);
            wait_file(Path::new("wipe-done"));
            // Poll/LLM/network completion retains the original context generation (INV-4).
            assert!(chat::persist_polled_threads(&scope, &db, &threads).is_err());
            assert!(zalo_rust::thread_script::run_script_scoped(
                &scope,
                &db,
                &threads,
                "thread-a",
                &script,
                &zalo_rust::thread_script::ScriptEvent::manual(),
            )
            .is_err());
            assert!(
                !Path::new(&db).exists(),
                "stale callbacks reopened wiped SQLite"
            );
            assert!(!account_manager::threads_snapshot_path("account-a").exists());
            let fresh = ScheduledDispatchScope::capture();
            chat::persist_polled_threads(&fresh, &db, &[]).unwrap();
            assert!(MessageStore::open(&db)
                .unwrap()
                .get_group_note("thread-a")
                .is_empty());
            account_manager::set_active_uin("account-b");
            account_manager::set_active_uin("account-a");
            assert!(chat::persist_polled_threads(&fresh, &db, &threads).is_err());
        }
        Ok("gui-wipe") => {
            std::fs::write("wipe-started", "").unwrap();
            {
                let _wipe = account_manager::begin_local_data_wipe("account-a").unwrap();
                std::fs::remove_file(zalo_rust::store::db_path_for_account("account-a")).unwrap();
                std::fs::remove_file(account_manager::threads_snapshot_path("account-a")).unwrap();
            }
            std::fs::write("wipe-done", "").unwrap();
        }
        _ => {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join("accounts")).unwrap();
            std::fs::write(
                dir.path().join("accounts/account-b_history.db"),
                "account B unchanged",
            )
            .unwrap();
            let headless = child("headless", dir.path());
            wait_file(&dir.path().join("headless-ready"));
            let gui = child("gui-wipe", dir.path());
            wait_file(&dir.path().join("wipe-started"));
            std::thread::sleep(Duration::from_millis(100));
            assert!(
                !dir.path().join("wipe-done").exists(),
                "wipe bypassed another process's gate"
            );
            std::fs::write(dir.path().join("release-headless"), "").unwrap();
            join(gui);
            join(headless);
            assert_eq!(
                std::fs::read_to_string(dir.path().join("accounts/account-b_history.db")).unwrap(),
                "account B unchanged"
            );
        }
    }
}
