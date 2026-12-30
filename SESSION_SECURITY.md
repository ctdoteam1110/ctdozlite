# Session Security Notice

`session.json` stores live authentication credentials, session tokens (`zpw_sek`, `zpw_enk`), encryption keys, and hardware identifiers (IMEI) for your Zalo account.

**Encryption at Rest (`v0.1.7+` & `.ctdo` vault):**
- Local session files (`session.json`, `accounts/<uin>.json`) are encrypted on disk by `session_vault` (Windows DPAPI scoped to the current user; OS Keychain / Secret Service AEAD on macOS and Linux) so copying them to another machine cannot replay your account session.
- Sensitive account JSON (`accounts/<uin>_threads.json`, Sync V1/V2 identity keys) is sealed automatically into `accounts/<uin>_vault.ctdo`, and `llm_api_key` is separated into `secrets.ctdo`, using **AES-256-GCM** with fresh CSPRNG DEK/IV and purpose/UIN-bound AAD.
- Local history databases default to `accounts/<uin>_history.db` (SQLite schema v10) and can be switched with one click in **Settings → Privacy → Mã hóa lịch sử cục bộ (.ctdo)** to **`accounts/<uin>_history.ctdo`** (pure-Rust **SQLCipher 4.21** page encryption with `PRAGMA secure_delete = ON` and full FTS5 support). See [`docs/BAO_MAT_VA_MA_HOA.md`](docs/BAO_MAT_VA_MA_HOA.md).

**Security Requirements:**
- **Never commit** `session.json`, `*.ctdo*`, `*.db*`, `app_settings.json`, or `*.log` to version control (ensure they remain in `.gitignore`).
- **Never share** these files or their contents with anyone or paste them into issue trackers or public chats.
- Never run untrusted code under the same OS user account that holds your active session.
- If your machine or credentials are compromised, log out of Zalo immediately from your mobile app (Settings > Account & Security > Login History / Active Sessions) to invalidate all session keys and cookies.
