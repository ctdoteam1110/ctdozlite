//! AES-256-GCM `.ctdo` encrypted vault storage for sensitive JSON, sync keys, and app secrets.
//!
//! Each write generates a fresh 256-bit data encryption key and a fresh 96-bit CSPRNG IV,
//! binds the envelope header and purpose/account identifier via AAD, wraps the data key with
//! [`crate::session_vault`], writes atomically with private file permissions, and verifies a
//! read-back decryption before any legacy plaintext file is removed.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use zeroize::Zeroizing;

/// Current `.ctdo` envelope format version.
pub const CTDO_VAULT_VERSION: u32 = 1;
/// Authenticated encryption algorithm identifier stored in `.ctdo` envelopes.
pub const CTDO_VAULT_ALG: &str = "aes-256-gcm";
/// Default filename for encrypted application-level secrets (e.g. `llm_api_key`).
pub const APP_SECRETS_FILE: &str = "secrets.ctdo";

const CTDO_AAD_PREFIX: &str = "ctdo-vault-v1";
const IV_LEN: usize = 12;
const TAG_LEN: usize = 16;
const KEY_LEN: usize = 32;
const PAYLOAD_SCHEMA_VERSION: u32 = 1;

static ACCOUNT_VAULT_LOCK: Mutex<()> = Mutex::new(());
static APP_SECRETS_LOCK: Mutex<()> = Mutex::new(());
static DB_KEY_CACHE: Mutex<Option<HashMap<String, Zeroizing<String>>>> = Mutex::new(None);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CtdoEnvelope {
    v: u32,
    alg: String,
    backend: String,
    iv: String,
    tag: String,
    wrapped_key: String,
    data: String,
}

/// Persisted Sync V2 Curve25519 identity keypair stored inside an account `.ctdo` vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncIdentityRecord {
    pub public_key: String,
    pub private_key: String,
}

/// Persisted Sync V1 RSA-2048 private key PEM stored inside an account `.ctdo` vault.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRsaRecord {
    pub private_pem: String,
}

/// Consolidated per-account encrypted payload stored in `accounts/<uin>_vault.ctdo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountVaultPayload {
    pub schema: u32,
    pub uin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_identity: Option<SyncIdentityRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_rsa_identity: Option<SyncRsaRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threads: Option<Vec<crate::chat::Thread>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub db_key_hex: Option<String>,
    #[serde(default)]
    pub db_encrypted: bool,
}

/// Consolidated encrypted app-level secrets payload stored in `secrets.ctdo`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSecretsPayload {
    pub schema: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub llm_api_key: String,
}

fn random_u64() -> Result<u64> {
    getrandom::u64().map_err(|e| anyhow::anyhow!("OS CSPRNG error: {e}"))
}

fn random_u32() -> Result<u32> {
    getrandom::u32().map_err(|e| anyhow::anyhow!("OS CSPRNG error: {e}"))
}

fn random_iv() -> Result<[u8; IV_LEN]> {
    let hi = random_u64()?.to_ne_bytes();
    let lo = random_u32()?.to_ne_bytes();
    Ok([
        hi[0], hi[1], hi[2], hi[3], hi[4], hi[5], hi[6], hi[7], lo[0], lo[1], lo[2], lo[3],
    ])
}

fn random_key_256() -> Result<Zeroizing<[u8; KEY_LEN]>> {
    let b0 = Zeroizing::new(random_u64()?.to_ne_bytes());
    let b1 = Zeroizing::new(random_u64()?.to_ne_bytes());
    let b2 = Zeroizing::new(random_u64()?.to_ne_bytes());
    let b3 = Zeroizing::new(random_u64()?.to_ne_bytes());
    Ok(Zeroizing::new([
        b0[0], b0[1], b0[2], b0[3], b0[4], b0[5], b0[6], b0[7], b1[0], b1[1], b1[2], b1[3], b1[4],
        b1[5], b1[6], b1[7], b2[0], b2[1], b2[2], b2[3], b2[4], b2[5], b2[6], b2[7], b3[0], b3[1],
        b3[2], b3[3], b3[4], b3[5], b3[6], b3[7],
    ]))
}

fn envelope_aad(backend: &str, purpose: &str) -> Vec<u8> {
    format!("{CTDO_AAD_PREFIX}|{CTDO_VAULT_ALG}|{backend}|{purpose}").into_bytes()
}

fn account_vault_purpose(uin: &str) -> String {
    format!("account-vault:{uin}")
}

fn lock_guard(mutex: &'static Mutex<()>) -> std::sync::MutexGuard<'static, ()> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn remove_file_if_exists(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn legacy_sync_identity_path_in(data_dir: &Path, uin: &str) -> PathBuf {
    if crate::account_manager::is_safe_uin(uin) {
        data_dir
            .join("accounts")
            .join(uin)
            .join("sync_identity.json")
    } else {
        data_dir.join("sync_identity.json")
    }
}

fn legacy_sync_rsa_path_in(data_dir: &Path, uin: &str) -> PathBuf {
    if crate::account_manager::is_safe_uin(uin) {
        data_dir
            .join("accounts")
            .join(uin)
            .join("sync_rsa_identity.json")
    } else {
        data_dir.join("sync_rsa_identity.json")
    }
}

/// Return `true` when `raw` matches the structured AES-256-GCM `.ctdo` envelope schema.
pub fn is_ctdo_envelope(raw: &str) -> bool {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    val.get("v").and_then(Value::as_u64).is_some()
        && val.get("alg").and_then(Value::as_str) == Some(CTDO_VAULT_ALG)
        && val.get("iv").and_then(Value::as_str).is_some()
        && val.get("tag").and_then(Value::as_str).is_some()
        && val.get("wrapped_key").and_then(Value::as_str).is_some()
        && val.get("data").and_then(Value::as_str).is_some()
}

/// Encrypt `plaintext` into a `.ctdo` AES-256-GCM envelope bound to `purpose`.
pub fn seal_ctdo_bytes(purpose: &str, plaintext: &[u8]) -> Result<Vec<u8>> {
    let dek = random_key_256()?;
    let iv = random_iv()?;

    let (backend, wrapped_key) = crate::session_vault::wrap_data_key(&dek)?;
    let aad = envelope_aad(&backend, purpose);
    let cipher = Aes256Gcm::new_from_slice(&*dek)
        .map_err(|_| anyhow::anyhow!("không khởi tạo được bộ mã hóa AES-256-GCM"))?;
    let combined = cipher
        .encrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| anyhow::anyhow!("không thể mã hóa dữ liệu .ctdo"))?;
    if combined.len() < TAG_LEN {
        bail!("dữ liệu mã hóa AES-256-GCM thiếu auth tag");
    }
    let (ciphertext, tag) = combined.split_at(combined.len() - TAG_LEN);

    let envelope = CtdoEnvelope {
        v: CTDO_VAULT_VERSION,
        alg: CTDO_VAULT_ALG.to_string(),
        backend,
        iv: B64.encode(iv),
        tag: B64.encode(tag),
        wrapped_key: B64.encode(&wrapped_key),
        data: B64.encode(ciphertext),
    };
    serde_json::to_vec_pretty(&envelope).context("không thể đóng gói tệp .ctdo")
}

/// Decrypt a `.ctdo` AES-256-GCM envelope and verify its `purpose`-bound AAD and auth tag.
pub fn open_ctdo_bytes(purpose: &str, raw: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    let env: CtdoEnvelope =
        serde_json::from_slice(raw).context("cấu trúc tệp .ctdo không hợp lệ")?;
    if env.v != CTDO_VAULT_VERSION {
        bail!("phiên bản tệp .ctdo không được hỗ trợ (v{})", env.v);
    }
    if env.alg != CTDO_VAULT_ALG {
        bail!("thuật toán mã hóa .ctdo không được hỗ trợ: {}", env.alg);
    }

    let iv = B64
        .decode(env.iv.trim())
        .context("iv trong tệp .ctdo không hợp lệ")?;
    if iv.len() != IV_LEN {
        bail!("độ dài iv trong tệp .ctdo không hợp lệ");
    }
    let tag = B64
        .decode(env.tag.trim())
        .context("tag trong tệp .ctdo không hợp lệ")?;
    if tag.len() != TAG_LEN {
        bail!("độ dài tag trong tệp .ctdo không hợp lệ");
    }
    let wrapped_key = B64
        .decode(env.wrapped_key.trim())
        .context("wrapped_key trong tệp .ctdo không hợp lệ")?;
    let ciphertext = B64
        .decode(env.data.trim())
        .context("nội dung mã hóa trong tệp .ctdo không hợp lệ")?;

    let dek = crate::session_vault::unwrap_data_key(&env.backend, &wrapped_key)
        .context("không thể mở khóa .ctdo trên máy/tài khoản hệ điều hành này")?;
    let aad = envelope_aad(&env.backend, purpose);
    let cipher = Aes256Gcm::new_from_slice(&*dek)
        .map_err(|_| anyhow::anyhow!("khóa giải mã .ctdo không hợp lệ"))?;

    let mut combined = Zeroizing::new(Vec::with_capacity(ciphertext.len() + tag.len()));
    combined.extend_from_slice(&ciphertext);
    combined.extend_from_slice(&tag);
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: combined.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| {
            anyhow::anyhow!("dữ liệu .ctdo đã bị thay đổi hoặc không khớp ngữ cảnh/tài khoản")
        })?;
    Ok(Zeroizing::new(plaintext))
}

/// Seal, atomically write with private permissions, and verify decryption round-trip on disk.
pub fn write_ctdo_atomic_verified(path: &Path, purpose: &str, plaintext: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("không tạo được thư mục {}", parent.display()))?;
    }
    let sealed = seal_ctdo_bytes(purpose, plaintext)?;
    crate::data_dir::write_private_atomic(path, &sealed)?;
    let on_disk = std::fs::read(path)
        .with_context(|| format!("không đọc lại được {} để kiểm chứng", path.display()))?;
    let verified = open_ctdo_bytes(purpose, &on_disk)?;
    if verified.as_slice() != plaintext {
        bail!("kiểm chứng dữ liệu .ctdo sau khi ghi không khớp");
    }
    Ok(())
}

fn load_account_vault_unlocked(path: &Path, uin: &str) -> Result<Option<AccountVaultPayload>> {
    let raw = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("không đọc được {}", path.display())),
    };
    let purpose = account_vault_purpose(uin);
    let plain = open_ctdo_bytes(&purpose, &raw)?;
    let payload: AccountVaultPayload =
        serde_json::from_slice(plain.as_slice()).context("JSON bên trong vault không hợp lệ")?;
    if !payload.uin.is_empty() && payload.uin != uin {
        bail!("vault .ctdo không thuộc tài khoản {uin}");
    }
    Ok(Some(payload))
}

fn save_account_vault_unlocked(
    path: &Path,
    uin: &str,
    payload: &mut AccountVaultPayload,
) -> Result<()> {
    payload.schema = PAYLOAD_SCHEMA_VERSION;
    payload.uin = uin.to_string();
    let encoded =
        Zeroizing::new(serde_json::to_vec(payload).context("không mã hóa JSON vault được")?);
    let purpose = account_vault_purpose(uin);
    write_ctdo_atomic_verified(path, &purpose, encoded.as_slice())
}

fn read_legacy_sync_identity(path: &Path) -> Option<SyncIdentityRecord> {
    let mut raw = Zeroizing::new(std::fs::read_to_string(path).ok()?);
    let parsed = serde_json::from_str::<Value>(raw.as_str()).ok()?;
    raw.clear();
    let public_key = parsed.get("public_key")?.as_str()?.to_string();
    let private_key = parsed.get("private_key")?.as_str()?.to_string();
    if public_key.is_empty() || private_key.is_empty() {
        return None;
    }
    Some(SyncIdentityRecord {
        public_key,
        private_key,
    })
}

fn read_legacy_sync_rsa(path: &Path) -> Option<SyncRsaRecord> {
    let mut raw = Zeroizing::new(std::fs::read_to_string(path).ok()?);
    let parsed = serde_json::from_str::<Value>(raw.as_str()).ok()?;
    raw.clear();
    let private_pem = parsed.get("private_pem")?.as_str()?.to_string();
    if private_pem.is_empty() {
        return None;
    }
    Some(SyncRsaRecord { private_pem })
}

fn load_or_migrate_sync_identity_in(
    data_dir: &Path,
    uin: &str,
) -> Result<Option<SyncIdentityRecord>> {
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let legacy_path = legacy_sync_identity_path_in(data_dir, uin);
    let is_safe = crate::account_manager::is_safe_uin(uin);
    let vault_path = if is_safe {
        crate::account_manager::account_vault_path_in(data_dir, uin)
    } else {
        data_dir.join("sync_identity.ctdo")
    };
    let purpose_id = if is_safe { uin } else { "default-sync-identity" };

    if is_safe {
        let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
        if let Some(rec) = payload.sync_identity {
            if legacy_path.exists() {
                remove_file_if_exists(&legacy_path);
            }
            return Ok(Some(rec));
        }
        let Some(rec) = read_legacy_sync_identity(&legacy_path) else {
            return Ok(None);
        };
        payload.sync_identity = Some(rec.clone());
        match save_account_vault_unlocked(&vault_path, uin, &mut payload) {
            Ok(()) => {
                remove_file_if_exists(&legacy_path);
                crate::logger::log_sync("ik: đã chuyển sang vault .ctdo");
            }
            Err(e) => {
                crate::logger::log_sync(&format!("ik: chưa chuyển được sang vault .ctdo: {e}"));
            }
        }
        return Ok(Some(rec));
    }

    if let Ok(raw) = std::fs::read(&vault_path) {
        let plain = open_ctdo_bytes(purpose_id, &raw)?;
        let rec: SyncIdentityRecord = serde_json::from_slice(plain.as_slice())?;
        if legacy_path.exists() {
            remove_file_if_exists(&legacy_path);
        }
        return Ok(Some(rec));
    }
    let Some(rec) = read_legacy_sync_identity(&legacy_path) else {
        return Ok(None);
    };
    let encoded = Zeroizing::new(serde_json::to_vec(&rec)?);
    if write_ctdo_atomic_verified(&vault_path, purpose_id, encoded.as_slice()).is_ok() {
        remove_file_if_exists(&legacy_path);
    }
    Ok(Some(rec))
}

/// Load the Sync V2 Curve25519 identity keypair, migrating legacy plaintext JSON only after verified write.
pub fn load_or_migrate_sync_identity(uin: &str) -> Result<Option<SyncIdentityRecord>> {
    load_or_migrate_sync_identity_in(Path::new("."), uin)
}

fn save_sync_identity_in(data_dir: &Path, uin: &str, rec: SyncIdentityRecord) -> Result<()> {
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let legacy_path = legacy_sync_identity_path_in(data_dir, uin);
    let is_safe = crate::account_manager::is_safe_uin(uin);
    if is_safe {
        let vault_path = crate::account_manager::account_vault_path_in(data_dir, uin);
        let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
        payload.sync_identity = Some(rec);
        save_account_vault_unlocked(&vault_path, uin, &mut payload)?;
        remove_file_if_exists(&legacy_path);
        return Ok(());
    }
    let vault_path = data_dir.join("sync_identity.ctdo");
    let encoded = Zeroizing::new(serde_json::to_vec(&rec)?);
    write_ctdo_atomic_verified(&vault_path, "default-sync-identity", encoded.as_slice())?;
    remove_file_if_exists(&legacy_path);
    Ok(())
}

/// Persist the Sync V2 Curve25519 identity keypair into the account `.ctdo` vault.
pub fn save_sync_identity(uin: &str, rec: SyncIdentityRecord) -> Result<()> {
    save_sync_identity_in(Path::new("."), uin, rec)
}

fn load_or_migrate_sync_rsa_in(data_dir: &Path, uin: &str) -> Result<Option<SyncRsaRecord>> {
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let legacy_path = legacy_sync_rsa_path_in(data_dir, uin);
    let is_safe = crate::account_manager::is_safe_uin(uin);
    let vault_path = if is_safe {
        crate::account_manager::account_vault_path_in(data_dir, uin)
    } else {
        data_dir.join("sync_rsa_identity.ctdo")
    };
    let purpose_id = if is_safe { uin } else { "default-sync-rsa" };

    if is_safe {
        let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
        if let Some(rec) = payload.sync_rsa_identity {
            if legacy_path.exists() {
                remove_file_if_exists(&legacy_path);
            }
            return Ok(Some(rec));
        }
        let Some(rec) = read_legacy_sync_rsa(&legacy_path) else {
            return Ok(None);
        };
        payload.sync_rsa_identity = Some(rec.clone());
        match save_account_vault_unlocked(&vault_path, uin, &mut payload) {
            Ok(()) => {
                remove_file_if_exists(&legacy_path);
                crate::logger::log_sync("rsa: đã chuyển sang vault .ctdo");
            }
            Err(e) => {
                crate::logger::log_sync(&format!("rsa: chưa chuyển được sang vault .ctdo: {e}"));
            }
        }
        return Ok(Some(rec));
    }

    if let Ok(raw) = std::fs::read(&vault_path) {
        let plain = open_ctdo_bytes(purpose_id, &raw)?;
        let rec: SyncRsaRecord = serde_json::from_slice(plain.as_slice())?;
        if legacy_path.exists() {
            remove_file_if_exists(&legacy_path);
        }
        return Ok(Some(rec));
    }
    let Some(rec) = read_legacy_sync_rsa(&legacy_path) else {
        return Ok(None);
    };
    let encoded = Zeroizing::new(serde_json::to_vec(&rec)?);
    if write_ctdo_atomic_verified(&vault_path, purpose_id, encoded.as_slice()).is_ok() {
        remove_file_if_exists(&legacy_path);
    }
    Ok(Some(rec))
}

/// Load the Sync V1 RSA-2048 identity key, migrating legacy plaintext JSON only after verified write.
pub fn load_or_migrate_sync_rsa(uin: &str) -> Result<Option<SyncRsaRecord>> {
    load_or_migrate_sync_rsa_in(Path::new("."), uin)
}

fn save_sync_rsa_in(data_dir: &Path, uin: &str, rec: SyncRsaRecord) -> Result<()> {
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let legacy_path = legacy_sync_rsa_path_in(data_dir, uin);
    let is_safe = crate::account_manager::is_safe_uin(uin);
    if is_safe {
        let vault_path = crate::account_manager::account_vault_path_in(data_dir, uin);
        let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
        payload.sync_rsa_identity = Some(rec);
        save_account_vault_unlocked(&vault_path, uin, &mut payload)?;
        remove_file_if_exists(&legacy_path);
        return Ok(());
    }
    let vault_path = data_dir.join("sync_rsa_identity.ctdo");
    let encoded = Zeroizing::new(serde_json::to_vec(&rec)?);
    write_ctdo_atomic_verified(&vault_path, "default-sync-rsa", encoded.as_slice())?;
    remove_file_if_exists(&legacy_path);
    Ok(())
}

/// Persist the Sync V1 RSA-2048 identity key into the account `.ctdo` vault.
pub fn save_sync_rsa(uin: &str, rec: SyncRsaRecord) -> Result<()> {
    save_sync_rsa_in(Path::new("."), uin, rec)
}

/// Read encrypted summary threads from `accounts/<uin>_vault.ctdo`.
pub fn load_account_threads(uin: &str) -> Result<Option<Vec<crate::chat::Thread>>> {
    if !crate::account_manager::is_safe_uin(uin) {
        return Ok(None);
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    Ok(load_account_vault_unlocked(&vault_path, uin)?.and_then(|p| p.threads))
}

/// Persist summary threads into `accounts/<uin>_vault.ctdo` while preserving existing sync keys.
pub fn save_account_threads(uin: &str, threads: &[crate::chat::Thread]) -> Result<()> {
    if !crate::account_manager::is_safe_uin(uin) {
        bail!("từ chối lưu vault khi thiếu UIN hợp lệ");
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
    payload.threads = Some(threads.to_vec());
    save_account_vault_unlocked(&vault_path, uin, &mut payload)
}

fn load_app_secrets_unlocked(path: &Path) -> Result<Option<AppSecretsPayload>> {
    let raw = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("không đọc được {}", path.display())),
    };
    let plain = open_ctdo_bytes("app-secrets", &raw)?;
    let payload: AppSecretsPayload =
        serde_json::from_slice(plain.as_slice()).context("JSON bên trong secrets.ctdo không hợp lệ")?;
    Ok(Some(payload))
}

/// Load the encrypted `llm_api_key` from `<data_dir>/secrets.ctdo`, if present and non-empty.
pub fn load_llm_api_key_in(data_dir: &Path) -> Option<String> {
    let _guard = lock_guard(&APP_SECRETS_LOCK);
    let path = data_dir.join(APP_SECRETS_FILE);
    let payload = load_app_secrets_unlocked(&path).ok()??;
    let trimmed = payload.llm_api_key.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Load the encrypted `llm_api_key` from `secrets.ctdo` in the active data directory.
pub fn load_llm_api_key() -> Option<String> {
    load_llm_api_key_in(Path::new("."))
}

/// Return `true` when `secrets.ctdo` in the active data directory stores a non-empty LLM key.
pub fn has_vault_llm_entry() -> bool {
    let _guard = lock_guard(&APP_SECRETS_LOCK);
    let path = Path::new(".").join(APP_SECRETS_FILE);
    load_app_secrets_unlocked(&path)
        .ok()
        .flatten()
        .is_some_and(|payload| !payload.llm_api_key.trim().is_empty())
}

/// Save `llm_api_key` into `<data_dir>/secrets.ctdo` with read-back decryption verification.
pub fn save_llm_api_key_in(data_dir: &Path, key: &str) -> Result<()> {
    let _guard = lock_guard(&APP_SECRETS_LOCK);
    let path = data_dir.join(APP_SECRETS_FILE);
    let trimmed = key.trim();
    if trimmed.is_empty() && !path.exists() {
        return Ok(());
    }
    let mut payload = load_app_secrets_unlocked(&path)?.unwrap_or_default();
    payload.schema = PAYLOAD_SCHEMA_VERSION;
    payload.llm_api_key = trimmed.to_string();
    let encoded =
        Zeroizing::new(serde_json::to_vec(&payload).context("không mã hóa JSON secrets được")?);
    write_ctdo_atomic_verified(&path, "app-secrets", encoded.as_slice())
}

/// Save `llm_api_key` into `secrets.ctdo` in the active data directory.
pub fn save_llm_api_key(key: &str) -> Result<()> {
    save_llm_api_key_in(Path::new("."), key)
}

/// Load `llm_api_key` from `<data_dir>/secrets.ctdo` or migrate a legacy plaintext key.
///
/// Returns `(effective_key, should_strip_plaintext_settings)`. The plaintext setting is only
/// flagged for stripping after `secrets.ctdo` has been written and verified on disk.
pub fn load_or_migrate_llm_api_key_in(data_dir: &Path, legacy_key: &str) -> (String, bool) {
    let legacy_trimmed = legacy_key.trim();
    if let Some(vault_key) = load_llm_api_key_in(data_dir) {
        return (vault_key, !legacy_trimmed.is_empty());
    }
    if !legacy_trimmed.is_empty() {
        if save_llm_api_key_in(data_dir, legacy_trimmed).is_ok() {
            return (legacy_trimmed.to_string(), true);
        }
        return (legacy_trimmed.to_string(), false);
    }
    (String::new(), false)
}

/// Load or migrate `llm_api_key` using `secrets.ctdo` in the active data directory.
pub fn load_or_migrate_llm_api_key(legacy_key: &str) -> (String, bool) {
    load_or_migrate_llm_api_key_in(Path::new("."), legacy_key)
}

/// Migrate legacy plaintext Sync V1/V2 identity key files into `accounts/<uin>_vault.ctdo`
/// at startup so stale key JSONs are not left behind until a manual phone sync.
pub fn migrate_account_sync_keys_at_startup(uin: &str) {
    if !crate::account_manager::is_safe_uin(uin) {
        return;
    }
    let _ = load_or_migrate_sync_identity(uin);
    let _ = load_or_migrate_sync_rsa(uin);
}

/// Return `true` when `s` is a valid 64-character hex-encoded 256-bit key.
pub fn is_valid_hex_key_256(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn cache_db_key(uin: &str, key_hex: &str) {
    let mut guard = DB_KEY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.insert(uin.to_string(), Zeroizing::new(key_hex.to_ascii_lowercase()));
}

fn get_cached_db_key(uin: &str) -> Option<Zeroizing<String>> {
    let guard = DB_KEY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard
        .as_ref()
        .and_then(|map| map.get(uin))
        .map(|k| Zeroizing::new(k.as_str().to_string()))
}

/// Clear and zeroize the cached database encryption key for `uin`.
pub fn clear_cached_db_key(uin: &str) {
    let mut guard = DB_KEY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(map) = guard.as_mut() {
        map.remove(uin);
    }
}

/// Clear and zeroize all cached database encryption keys across accounts.
pub fn clear_all_cached_db_keys() {
    let mut guard = DB_KEY_CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(map) = guard.as_mut() {
        map.clear();
    }
}

/// Return the stored 64-hex SQLCipher key for `uin`, or generate, verify, and persist a new one.
pub fn get_or_create_db_key_hex(uin: &str) -> Result<Zeroizing<String>> {
    if !crate::account_manager::is_safe_uin(uin) {
        bail!("UIN không hợp lệ cho khóa cơ sở dữ liệu");
    }
    if let Some(cached) = get_cached_db_key(uin) {
        if is_valid_hex_key_256(cached.as_str()) {
            return Ok(cached);
        }
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
    if let Some(existing) = payload.db_key_hex.as_deref() {
        if is_valid_hex_key_256(existing) {
            let normalized = Zeroizing::new(existing.to_ascii_lowercase());
            drop(_guard);
            cache_db_key(uin, normalized.as_str());
            return Ok(normalized);
        }
    }
    let raw_key = random_key_256()?;
    let key_hex = Zeroizing::new(encode_hex_lower(&*raw_key));
    payload.db_key_hex = Some(key_hex.as_str().to_string());
    save_account_vault_unlocked(&vault_path, uin, &mut payload)?;
    drop(_guard);
    cache_db_key(uin, key_hex.as_str());
    Ok(key_hex)
}

/// Load the 64-hex SQLCipher key for `uin` from memory cache or `accounts/<uin>_vault.ctdo`.
pub fn load_db_key_hex(uin: &str) -> Result<Zeroizing<String>> {
    if !crate::account_manager::is_safe_uin(uin) {
        bail!("UIN không hợp lệ cho khóa cơ sở dữ liệu");
    }
    if let Some(cached) = get_cached_db_key(uin) {
        if is_valid_hex_key_256(cached.as_str()) {
            return Ok(cached);
        }
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    let Some(payload) = load_account_vault_unlocked(&vault_path, uin)? else {
        bail!("không tìm thấy vault khóa cơ sở dữ liệu cho tài khoản {uin}");
    };
    let Some(existing) = payload.db_key_hex.as_deref() else {
        bail!("vault chưa lưu khóa cơ sở dữ liệu cho tài khoản {uin}");
    };
    if !is_valid_hex_key_256(existing) {
        bail!("khóa cơ sở dữ liệu trong vault không hợp lệ cho tài khoản {uin}");
    }
    let normalized = Zeroizing::new(existing.to_ascii_lowercase());
    drop(_guard);
    cache_db_key(uin, normalized.as_str());
    Ok(normalized)
}

/// Update the persisted `db_encrypted` state inside `accounts/<uin>_vault.ctdo`.
pub fn set_account_db_encrypted(uin: &str, encrypted: bool) -> Result<()> {
    if !crate::account_manager::is_safe_uin(uin) {
        bail!("UIN không hợp lệ khi cập nhật trạng thái mã hóa DB");
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    let mut payload = load_account_vault_unlocked(&vault_path, uin)?.unwrap_or_default();
    payload.db_encrypted = encrypted;
    save_account_vault_unlocked(&vault_path, uin, &mut payload)
}

/// Return `true` when `uin` uses an encrypted `accounts/<uin>_history.ctdo` database.
pub fn is_account_db_encrypted(uin: &str) -> bool {
    if !crate::account_manager::is_safe_uin(uin) {
        return false;
    }
    let enc_path = format!("accounts/{uin}_history.ctdo");
    if Path::new(&enc_path).exists() {
        return true;
    }
    let _guard = lock_guard(&ACCOUNT_VAULT_LOCK);
    let vault_path = crate::account_manager::account_vault_path(uin);
    load_account_vault_unlocked(&vault_path, uin)
        .ok()
        .flatten()
        .is_some_and(|p| p.db_encrypted)
}
