use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use zalo_rust::account_manager::{account_vault_path_in, delete_saved_account_in};
use zalo_rust::api_mcp::resolve_mcp_send_file;
use zalo_rust::auth::{resolve_key_for, KeySource};
use zalo_rust::chat::{
    load_gui_thread_summaries, load_threads_cache_for, save_threads_cache_for, ChatMessage, Thread,
};
use zalo_rust::ctdo_vault::{
    is_ctdo_envelope, load_account_threads, load_or_migrate_llm_api_key_in,
    load_or_migrate_sync_identity, load_or_migrate_sync_rsa, open_ctdo_bytes, save_account_threads,
    save_llm_api_key_in, save_sync_identity, save_sync_rsa, seal_ctdo_bytes, SyncIdentityRecord,
    SyncRsaRecord, APP_SECRETS_FILE, CTDO_VAULT_ALG, CTDO_VAULT_VERSION,
};
use zalo_rust::data_dir::migrate_legacy_data;
use zalo_rust::history_sync::{generate_sync_public_key_for, generate_sync_v2_keys_for};
use zalo_rust::store::{
    db_path_for_account, decrypt_account_history_db, encrypt_account_history_db,
    encrypted_db_path_for_account, persist_threads, plain_db_path_for_account, MessageStore,
};
use zalo_rust::sync_v2_crypto::SyncCurveKeyPair;

static CWD_LOCK: Mutex<()> = Mutex::new(());

struct CwdGuard {
    prev: PathBuf,
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl CwdGuard {
    fn enter(dir: &std::path::Path) -> Self {
        let guard = CWD_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let prev = std::env::current_dir().expect("capture cwd");
        std::env::set_current_dir(dir).expect("switch cwd");
        Self { prev, _guard: guard }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.prev);
    }
}

fn sample_thread(id: &str, name: &str, preview: &str, msg_text: &str, ts: i64) -> Thread {
    Thread {
        id: id.to_string(),
        name: name.to_string(),
        preview: preview.to_string(),
        time: "14:20".to_string(),
        messages: vec![ChatMessage {
            id: format!("msg_{ts}"),
            sender: name.to_string(),
            text: msg_text.to_string(),
            time: "14:20".to_string(),
            ts,
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn envelope_format_nonce_uniqueness_and_tamper_rejection() {
    let secret = b"top-secret-ctdo-payload-0123456789";
    let sealed_a = seal_ctdo_bytes("account-vault:1001", secret).expect("seal a");
    let sealed_b = seal_ctdo_bytes("account-vault:1001", secret).expect("seal b");

    let text_a = std::str::from_utf8(&sealed_a).expect("utf8 a");
    assert!(is_ctdo_envelope(text_a));
    assert!(!text_a.contains("top-secret-ctdo-payload"));

    let env_a: Value = serde_json::from_slice(&sealed_a).expect("json a");
    let env_b: Value = serde_json::from_slice(&sealed_b).expect("json b");

    assert_eq!(env_a["v"], CTDO_VAULT_VERSION);
    assert_eq!(env_a["alg"], CTDO_VAULT_ALG);
    assert!(env_a["backend"].as_str().is_some_and(|s| !s.is_empty()));
    assert_eq!(B64.decode(env_a["iv"].as_str().unwrap()).unwrap().len(), 12);
    assert_eq!(B64.decode(env_a["tag"].as_str().unwrap()).unwrap().len(), 16);

    assert_ne!(env_a["iv"], env_b["iv"], "IV must be unique on every save");
    assert_ne!(env_a["tag"], env_b["tag"], "tag must change on every save");
    assert_ne!(env_a["data"], env_b["data"], "ciphertext must change on every save");
    assert_ne!(
        env_a["wrapped_key"], env_b["wrapped_key"],
        "fresh DEK must produce unique wrapped_key"
    );

    let opened = open_ctdo_bytes("account-vault:1001", &sealed_a).expect("decrypt valid");
    assert_eq!(opened.as_slice(), secret);

    assert!(
        open_ctdo_bytes("account-vault:9999", &sealed_a).is_err(),
        "cross-UIN AAD mismatch must fail closed"
    );
    assert!(
        open_ctdo_bytes("app-secrets", &sealed_a).is_err(),
        "cross-purpose AAD mismatch must fail closed"
    );

    for (field, bad_val) in [
        ("data", json!("AAAA")),
        ("tag", json!(B64.encode([0u8; 16]))),
        ("iv", json!(B64.encode([0u8; 12]))),
        ("alg", json!("aes-128-ecb")),
        ("backend", json!("tampered-backend")),
        ("wrapped_key", json!("AAAA")),
    ] {
        let mut tampered = env_a.clone();
        tampered[field] = bad_val;
        let bytes = serde_json::to_vec(&tampered).unwrap();
        assert!(
            open_ctdo_bytes("account-vault:1001", &bytes).is_err(),
            "tampering field `{field}` must fail closed"
        );
    }
}

#[test]
fn legacy_sync_identity_migrates_without_loss_and_removes_plaintext() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    let uin = "200000001";

    let kp = SyncCurveKeyPair::generate().expect("generate keypair");
    let pub_b64 = kp.public_key_base64();
    let priv_b64 = B64.encode(kp.priv_key_32);
    let legacy_path = dir.path().join("accounts").join(uin).join("sync_identity.json");
    std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
    let legacy_json = json!({
        "public_key": pub_b64,
        "private_key": priv_b64,
    });
    std::fs::write(&legacy_path, serde_json::to_string_pretty(&legacy_json).unwrap()).unwrap();

    let keys = generate_sync_v2_keys_for(uin).expect("migrate sync identity");
    assert_eq!(keys.ik_pub, pub_b64);
    assert_eq!(
        keys.ik_priv,
        kp.priv_key_32
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    assert!(
        !legacy_path.exists(),
        "legacy plaintext sync_identity.json must be removed after verified vault migration"
    );

    let vault_raw = std::fs::read_to_string(account_vault_path_in(dir.path(), uin)).unwrap();
    assert!(is_ctdo_envelope(&vault_raw));
    assert!(!vault_raw.contains(&priv_b64));
    assert!(!vault_raw.contains(&pub_b64));
}

#[test]
fn legacy_sync_rsa_migrates_without_loss_and_removes_plaintext() {
    use base64::engine::general_purpose::STANDARD;
    use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey};
    use rsa::{PrivateKey, PublicKey};

    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    let uin = "200000002";

    let mut rng = getrandom::SysRng;
    let priv_key = PrivateKey::new(&mut rng, 2048).expect("generate rsa key");
    let expected_pub = STANDARD.encode(
        PublicKey::from(&priv_key)
            .to_public_key_der()
            .unwrap()
            .as_bytes(),
    );
    let pem = priv_key
        .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
        .unwrap();

    let legacy_path = dir
        .path()
        .join("accounts")
        .join(uin)
        .join("sync_rsa_identity.json");
    std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
    std::fs::write(
        &legacy_path,
        serde_json::to_string_pretty(&json!({ "private_pem": pem.as_str() })).unwrap(),
    )
    .unwrap();

    let migrated_pub = generate_sync_public_key_for(uin);
    assert_eq!(migrated_pub, expected_pub);
    assert!(
        !legacy_path.exists(),
        "legacy plaintext sync_rsa_identity.json must be removed after verified vault migration"
    );

    let vault_raw = std::fs::read_to_string(account_vault_path_in(dir.path(), uin)).unwrap();
    assert!(is_ctdo_envelope(&vault_raw));
    assert!(!vault_raw.contains("BEGIN PRIVATE KEY"));
}

#[test]
fn legacy_threads_json_migrates_via_cache_and_startup_loader_with_zero_loss() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());

    let uin_a = "200000003";
    let legacy_a = dir.path().join("accounts").join(format!("{uin_a}_threads.json"));
    std::fs::create_dir_all(legacy_a.parent().unwrap()).unwrap();
    let threads_a = vec![sample_thread(
        "peer_a",
        "Alice Test",
        "Xin chào bí mật",
        "Nội dung tin nhắn Alice",
        1_795_980_000_000,
    )];
    std::fs::write(&legacy_a, serde_json::to_string(&threads_a).unwrap()).unwrap();

    let loaded_a = load_threads_cache_for(uin_a);
    assert_eq!(loaded_a.len(), 1);
    assert_eq!(loaded_a[0].name, "Alice Test");
    assert_eq!(loaded_a[0].preview, "Xin chào bí mật");
    assert!(!legacy_a.exists());

    let vault_raw_a = std::fs::read_to_string(account_vault_path_in(dir.path(), uin_a)).unwrap();
    assert!(is_ctdo_envelope(&vault_raw_a));
    assert!(!vault_raw_a.contains("Alice Test"));
    assert!(!vault_raw_a.contains("Xin chào bí mật"));

    let uin_b = "200000004";
    let legacy_b = dir.path().join("accounts").join(format!("{uin_b}_threads.json"));
    let threads_b = vec![sample_thread(
        "peer_b",
        "Bob Test",
        "Tin mật startup",
        "Nội dung phải giữ trong SQLite",
        1_795_980_001_000,
    )];
    std::fs::write(&legacy_b, serde_json::to_string(&threads_b).unwrap()).unwrap();

    let summaries_b = load_gui_thread_summaries(uin_b, "").expect("startup migrate");
    assert_eq!(summaries_b.len(), 1);
    assert_eq!(summaries_b[0].id, "peer_b");
    assert!(summaries_b[0].messages.is_empty());
    assert!(!legacy_b.exists());
    assert!(
        !legacy_b.with_extension("startup-migration").exists(),
        "startup migration temp file must be cleaned up after vault write"
    );

    let vault_raw_b = std::fs::read_to_string(account_vault_path_in(dir.path(), uin_b)).unwrap();
    assert!(is_ctdo_envelope(&vault_raw_b));
    assert!(!vault_raw_b.contains("Bob Test"));

    let store = MessageStore::open(&db_path_for_account(uin_b)).expect("open sqlite");
    let mut reloaded = summaries_b.clone();
    store.hydrate_threads(&mut reloaded, 20).expect("hydrate msgs");
    let msgs = &reloaded[0].messages;
    assert_eq!(msgs.len(), 1);
    assert_eq!(msgs[0].text, "Nội dung phải giữ trong SQLite");
}

#[test]
fn single_account_vault_preserves_sync_keys_and_threads_together() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    let uin = "200000005";

    let id_rec = SyncIdentityRecord {
        public_key: "cHViLWtleS10ZXN0".into(),
        private_key: "cHJpdi1rZXktdGVzdA==".into(),
    };
    let rsa_rec = SyncRsaRecord {
        private_pem: "-----BEGIN PRIVATE KEY-----\nsynthetic\n-----END PRIVATE KEY-----\n".into(),
    };
    save_sync_identity(uin, id_rec.clone()).expect("save ik");
    save_sync_rsa(uin, rsa_rec.clone()).expect("save rsa");
    save_threads_cache_for(
        uin,
        &[sample_thread(
            "peer_c",
            "Charlie",
            "Hello",
            "Hello",
            1_795_980_002_000,
        )],
    );

    assert_eq!(load_or_migrate_sync_identity(uin).unwrap(), Some(id_rec.clone()));
    assert_eq!(load_or_migrate_sync_rsa(uin).unwrap(), Some(rsa_rec.clone()));
    let threads = load_account_threads(uin).unwrap().unwrap();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].name, "Charlie");

    save_sync_identity(uin, id_rec.clone()).expect("resave ik");
    save_account_threads(uin, &threads).expect("resave threads");
    assert_eq!(load_or_migrate_sync_identity(uin).unwrap(), Some(id_rec));
    assert_eq!(load_or_migrate_sync_rsa(uin).unwrap(), Some(rsa_rec));
    assert_eq!(load_account_threads(uin).unwrap().unwrap().len(), 1);
}

#[test]
fn secrets_ctdo_migrates_llm_api_key_and_resolves_as_vault_source() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());

    let (resolved, should_strip) =
        load_or_migrate_llm_api_key_in(dir.path(), "sk-synthetic-secret-999");
    assert_eq!(resolved, "sk-synthetic-secret-999");
    assert!(should_strip);

    let secrets_raw = std::fs::read_to_string(dir.path().join(APP_SECRETS_FILE)).unwrap();
    assert!(is_ctdo_envelope(&secrets_raw));
    assert!(!secrets_raw.contains("sk-synthetic-secret-999"));

    let (k, src) = resolve_key_for("", None);
    assert_eq!(k, "sk-synthetic-secret-999");
    assert_eq!(src, KeySource::Vault);

    save_llm_api_key_in(dir.path(), "").expect("clear vault key");
    let (after_clear, strip_after) = load_or_migrate_llm_api_key_in(dir.path(), "");
    assert_eq!(after_clear, "");
    assert!(!strip_after);
}

#[test]
fn mcp_rejects_ctdo_delete_removes_vault_and_data_dir_migrates_ctdo() {
    let dir = tempfile::tempdir().expect("tempdir");
    let allowed = dir.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let secret_file = allowed.join("backup_vault.ctdo");
    std::fs::write(&secret_file, b"{}").unwrap();
    assert!(
        resolve_mcp_send_file(secret_file.to_str().unwrap(), &[allowed], None).is_err(),
        "MCP send_file must reject .ctdo files"
    );

    let uin = "200000006";
    let vault_file = account_vault_path_in(dir.path(), uin);
    std::fs::create_dir_all(vault_file.parent().unwrap()).unwrap();
    std::fs::write(&vault_file, b"vault-bytes").unwrap();
    delete_saved_account_in(dir.path(), uin).expect("delete saved account");
    assert!(!vault_file.exists());

    let legacy_root = dir.path().join("legacy");
    let target_root = dir.path().join("target");
    std::fs::create_dir_all(legacy_root.join("accounts")).unwrap();
    std::fs::write(legacy_root.join("session.json"), b"{}").unwrap();
    std::fs::write(legacy_root.join(APP_SECRETS_FILE), b"enc-secrets").unwrap();
    std::fs::write(
        legacy_root.join("accounts").join("200000007_vault.ctdo"),
        b"enc-vault",
    )
    .unwrap();

    let migrated = migrate_legacy_data(&target_root, &[legacy_root]).expect("migrate");
    assert!(migrated.is_some());
    assert!(target_root.join(APP_SECRETS_FILE).is_file());
    assert!(target_root.join("accounts").join("200000007_vault.ctdo").is_file());
}

#[test]
fn startup_loader_migrates_legacy_sync_identity_and_rsa_keys() {
    use base64::engine::general_purpose::STANDARD;
    use rsa::pkcs8::EncodePrivateKey;
    use rsa::PrivateKey;

    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    let uin = "200000008";

    let kp = SyncCurveKeyPair::generate().expect("generate curve keypair");
    let id_path = dir.path().join("accounts").join(uin).join("sync_identity.json");
    std::fs::create_dir_all(id_path.parent().unwrap()).unwrap();
    std::fs::write(
        &id_path,
        serde_json::to_string_pretty(&json!({
            "public_key": kp.public_key_base64(),
            "private_key": STANDARD.encode(kp.priv_key_32),
        }))
        .unwrap(),
    )
    .unwrap();

    let mut rng = getrandom::SysRng;
    let rsa_priv = PrivateKey::new(&mut rng, 2048).expect("generate rsa");
    let pem = rsa_priv
        .to_pkcs8_pem(rsa::pkcs8::LineEnding::LF)
        .unwrap();
    let rsa_path = dir
        .path()
        .join("accounts")
        .join(uin)
        .join("sync_rsa_identity.json");
    std::fs::write(
        &rsa_path,
        serde_json::to_string_pretty(&json!({ "private_pem": pem.as_str() })).unwrap(),
    )
    .unwrap();

    let _ = load_gui_thread_summaries(uin, "").expect("startup loader");
    assert!(!id_path.exists(), "sync_identity.json must migrate at startup");
    assert!(!rsa_path.exists(), "sync_rsa_identity.json must migrate at startup");

    let vault_raw = std::fs::read_to_string(account_vault_path_in(dir.path(), uin)).unwrap();
    assert!(is_ctdo_envelope(&vault_raw));
    assert!(!vault_raw.contains("BEGIN PRIVATE KEY"));
    assert_eq!(
        load_or_migrate_sync_identity(uin).unwrap().unwrap().public_key,
        kp.public_key_base64()
    );
    assert!(load_or_migrate_sync_rsa(uin)
        .unwrap()
        .unwrap()
        .private_pem
        .contains("BEGIN PRIVATE KEY"));
}

#[test]
fn pure_rust_sqlcipher_provider_encrypts_supports_fts5_and_rejects_wrong_key() {
    let dir = tempfile::tempdir().expect("tempdir");
    let db_path = dir.path().join("cipher_selftest.ctdo");
    let db_str = db_path.to_string_lossy().to_string();
    let key_hex = "a1b2c3d4e5f60718293a4b5c6d7e8f900f1e2d3c4b5a69788796a5b4c3d2e1f0";
    let wrong_hex = "f0e1d2c3b4a5968778695a4b3c2d1e0f0123456789abcdef0123456789abcdef";

    let mut store = MessageStore::open_with_raw_key(&db_str, key_hex).expect("open encrypted db");
    let sample = sample_thread(
        "t_vn",
        "Đỗ Thành",
        "Kiểm thử",
        "Xin chào Việt Nam kiểm thử mã hóa dữ liệu",
        1_795_990_000_000,
    );
    persist_threads(&mut store, &[sample]).expect("persist thread");
    store.maintenance_compact().expect("checkpoint wal");

    let hits_accent = store.search_messages("kiểm thử", 10).expect("fts accented");
    assert_eq!(hits_accent.len(), 1);
    let hits_unaccent = store.search_messages("kiem thu ma hoa", 10).expect("fts unaccented");
    assert_eq!(hits_unaccent.len(), 1);
    drop(store);

    let raw = std::fs::read(&db_path).expect("read raw ctdo db");
    assert!(!raw.starts_with(b"SQLite format 3\0"));
    let needle = "Xin chào Việt Nam kiểm thử mã hóa dữ liệu".as_bytes();
    assert!(!raw.windows(needle.len()).any(|w| w == needle));

    assert!(
        MessageStore::open_with_raw_key(&db_str, wrong_hex).is_err(),
        "wrong key must fail closed"
    );

    let reopened = MessageStore::open_with_raw_key(&db_str, key_hex).expect("reopen valid key");
    assert_eq!(reopened.count_messages("t_vn").unwrap(), 1);
}

#[test]
fn account_history_db_round_trips_encrypt_and_decrypt_without_data_loss() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    let uin = "200000009";
    let plain_path = plain_db_path_for_account(uin);
    let enc_path = encrypted_db_path_for_account(uin);

    let mut plain_store = MessageStore::open(&plain_path).expect("open plaintext db");
    let t = sample_thread(
        "peer_sec",
        "Bảo Mật",
        "Tin nhắn gốc",
        "Đây là tin nhắn mật cần mã hóa SQLCipher đầy đủ",
        1_796_000_000_000,
    );
    persist_threads(&mut plain_store, &[t]).expect("persist initial thread");
    plain_store
        .set_draft("peer_sec", "Bản nháp bí mật", "", 1_796_000_000)
        .expect("draft");
    plain_store
        .set_group_note("peer_sec", "Ghi chú nhóm bí mật", 1_796_000_000)
        .expect("group note");
    plain_store
        .set_saved_note_due("msg_1796000000000", "peer_sec", "Lưu quan trọng", 0)
        .expect("saved");
    plain_store
        .add_reminder(
            "peer_sec",
            "msg_1796000000000",
            1_800_000_000,
            "Nhắc bí mật",
            1_796_000_000,
        )
        .expect("reminder");
    plain_store
        .record_message_edit(
            "msg_1796000000000",
            "msg_1796000000000",
            "peer_sec",
            "Bản cũ",
            1_796_000_005_000,
        )
        .expect("edit history");
    drop(plain_store);

    let enc_report = encrypt_account_history_db(uin).expect("encrypt db");
    assert_eq!(enc_report.messages, 1);
    assert_eq!(enc_report.threads, 1);
    assert_eq!(enc_report.drafts, 1);
    assert_eq!(enc_report.saved_items, 1);
    assert_eq!(enc_report.reminders, 1);
    assert_eq!(enc_report.edits, 1);
    assert_eq!(enc_report.group_notes, 1);

    assert!(!std::path::Path::new(&plain_path).exists());
    assert!(std::path::Path::new(&enc_path).exists());
    assert_eq!(db_path_for_account(uin), enc_path);

    let raw_enc = std::fs::read(&enc_path).expect("read encrypted db");
    assert!(!raw_enc.starts_with(b"SQLite format 3\0"));
    let leak = "Đây là tin nhắn mật cần mã hóa SQLCipher đầy đủ".as_bytes();
    assert!(!raw_enc.windows(leak.len()).any(|w| w == leak));

    let mut active = MessageStore::open(&db_path_for_account(uin)).expect("open via db_path");
    assert_eq!(active.search_messages("tin nhan mat", 10).unwrap().len(), 1);
    let t2 = sample_thread(
        "peer_sec",
        "Bảo Mật",
        "Tin nhắn mới",
        "Tin nhắn ghi thêm khi đang ở chế độ mã hóa ctdo",
        1_796_000_100_000,
    );
    persist_threads(&mut active, &[t2]).expect("persist extra encrypted msg");
    drop(active);

    let dec_report = decrypt_account_history_db(uin).expect("decrypt db");
    assert_eq!(dec_report.messages, 2);
    assert_eq!(dec_report.threads, 1);
    assert_eq!(dec_report.drafts, 1);
    assert_eq!(dec_report.saved_items, 1);
    assert_eq!(dec_report.reminders, 1);
    assert_eq!(dec_report.edits, 1);
    assert_eq!(dec_report.group_notes, 1);

    assert!(!std::path::Path::new(&enc_path).exists());
    assert!(std::path::Path::new(&plain_path).exists());
    assert_eq!(db_path_for_account(uin), plain_path);

    let raw_dec = std::fs::read(&plain_path).expect("read decrypted db");
    assert!(raw_dec.starts_with(b"SQLite format 3\0"));

    let restored = MessageStore::open(&plain_path).expect("open restored db");
    assert_eq!(restored.count_messages("peer_sec").unwrap(), 2);
    assert_eq!(restored.search_messages("ghi them", 10).unwrap().len(), 1);
    assert_eq!(restored.get_group_note("peer_sec"), "Ghi chú nhóm bí mật");
    assert_eq!(restored.get_draft("peer_sec").unwrap().text, "Bản nháp bí mật");
}

#[test]
fn invalid_uin_and_missing_db_fail_safely() {
    let dir = tempfile::tempdir().expect("tempdir");
    let _cwd = CwdGuard::enter(dir.path());
    assert!(encrypt_account_history_db("../escape").is_err());
    assert!(decrypt_account_history_db("../escape").is_err());
    assert!(encrypt_account_history_db("200000099").is_err());
    assert!(decrypt_account_history_db("200000099").is_err());
}
