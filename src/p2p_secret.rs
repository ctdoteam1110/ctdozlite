//! Secret peer-to-peer messaging MVP, deliberately separate from Zalo.
//!
//! This module is a self-contained building block for a future opt-in
//! device-to-device channel. It does not read or write Zalo accounts,
//! sessions, databases, or message stores, and it is not wired into the
//! application yet. A coordinator is expected to add the module declaration
//! and decide where identity material, queues, and user consent live.
//!
//! # What this provides
//!
//! - A long-term X25519 identity keypair with a human-comparable fingerprint.
//! - A short-lived, one-time invite payload (JSON, base64url encoded) that
//!   fits in a QR code, plus a matching invite response payload.
//! - X25519 agreement followed by HKDF-SHA256 session keys, one key per
//!   direction, bound to both public keys and the invite nonce.
//! - ChaCha20-Poly1305 message envelopes with a random message id, a
//!   monotonic counter, authenticated header fields, and a replay window.
//! - Length-prefixed framing for a direct TCP connection, intended for LAN
//!   use, as pure functions plus Tokio send and receive helpers.
//! - An in-memory store-and-forward queue for ciphertext envelopes with a
//!   time-to-live and item and byte quotas, plus JSON persistence that a
//!   RAM-only flag can disable.
//! - Emergency wipe helpers that zeroize in-memory secret material.
//!
//! # Honest limits
//!
//! This code has not been independently audited. Treat it as an MVP for
//! review and testing, not as a finished secure messenger.
//!
//! - The identity key is an X25519 agreement key, not a signing key. An
//!   invite is therefore a bearer payload: whoever obtains the QR contents
//!   can attempt to pair. Authenticity comes from comparing fingerprints
//!   over a channel the users already trust, and from keeping the invite
//!   private until it expires or is redeemed.
//! - There is no forward secrecy ratchet. Compromise of a long-term identity
//!   secret can expose recorded sessions derived from that identity and a
//!   known invite nonce. A future version should add ephemeral keys and a
//!   ratchet before making stronger claims.
//! - Metadata is not hidden. A LAN observer can see IP addresses, connection
//!   timing, frame sizes, and message counts. Queue persistence stores
//!   ciphertext, but recipient fingerprints, timestamps, and sizes remain
//!   visible in the JSON file.
//! - The one-time invite nonce is only enforceable by a party that records
//!   redeemed nonces. [`UsedInviteNonces`] provides that record in memory;
//!   persisting it across restarts is the coordinator's responsibility, and
//!   RAM-only mode trades that protection away.
//! - Zeroization is best effort. It overwrites the copies this module owns,
//!   but it cannot erase copies made by the operating system, swap,
//!   hibernation images, backups, or other code that handled the same bytes.
//! - Session keys must never be re-derived with the same identity pair and
//!   the same invite nonce after counters reset, because the counter is part
//!   of the AEAD nonce. Redeeming each invite nonce once is what keeps a
//!   derived session unique.
//!
//! # Cryptographic choices
//!
//! X25519 uses `curve25519-dalek` Montgomery arithmetic in the same style as
//! `sync_v2_crypto`: a clamped scalar, `MontgomeryPoint::mul_base_clamped`
//! for the public key, and `mul_clamped` for agreement. All-zero agreement
//! output from a low-order public key is rejected. HKDF-SHA256 separates the
//! two direction keys and the session id with distinct info strings.
//! ChaCha20-Poly1305 provides authenticated encryption; the envelope header
//! fields are authenticated as associated data, so tampering with the
//! message id, counter, timestamp, or session id fails decryption.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64URL, Engine as _};
use chacha20poly1305::aead::{Aead as _, Payload};
use chacha20poly1305::{ChaCha20Poly1305, KeyInit as _, Nonce};
use curve25519_dalek::montgomery::MontgomeryPoint;
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use zeroize::{Zeroize as _, Zeroizing};

/// Wire protocol version for invites, responses, envelopes, and queue files.
pub const PROTOCOL_VERSION: u8 = 1;
/// Prefix for the QR-suitable invite string.
pub const INVITE_PREFIX: &str = "ctdoz-p2p1:";
/// Prefix for the QR-suitable invite response string.
pub const INVITE_RESPONSE_PREFIX: &str = "ctdoz-p2p1-resp:";
/// Maximum plaintext accepted by one envelope, in bytes.
pub const MAX_PLAINTEXT_BYTES: usize = 512 * 1024;
/// Maximum payload accepted by one LAN frame, in bytes.
pub const MAX_FRAME_PAYLOAD_BYTES: usize = 1024 * 1024;
/// Maximum invite lifetime accepted by this module, in seconds.
pub const MAX_INVITE_TTL_SECS: u64 = 7 * 24 * 60 * 60;
/// Default invite lifetime suggested for QR pairing, in seconds.
pub const DEFAULT_INVITE_TTL_SECS: u64 = 10 * 60;
/// Number of recent counters tracked by the replay window.
pub const REPLAY_WINDOW_BITS: u64 = 128;
/// Default store-and-forward lifetime for queued ciphertext, in seconds.
pub const DEFAULT_QUEUE_TTL_SECS: u64 = 7 * 24 * 60 * 60;
/// Default maximum number of queued ciphertext envelopes.
pub const DEFAULT_QUEUE_MAX_ITEMS: usize = 1000;
/// Default maximum total serialized size of queued envelopes, in bytes.
pub const DEFAULT_QUEUE_MAX_BYTES: usize = 8 * 1024 * 1024;

const FINGERPRINT_DOMAIN: &[u8] = b"ctdozlite-p2p-secret-fingerprint-v1";
const SESSION_SALT_DOMAIN: &[u8] = b"ctdozlite-p2p-secret-session-salt-v1";
const KEY_A_TO_B_INFO: &[u8] = b"ctdozlite-p2p-secret-v1 key a-to-b";
const KEY_B_TO_A_INFO: &[u8] = b"ctdozlite-p2p-secret-v1 key b-to-a";
const SESSION_ID_INFO: &[u8] = b"ctdozlite-p2p-secret-v1 session-id";
const ENVELOPE_AAD_DOMAIN: &[u8] = b"ctdozlite-p2p-secret-envelope-v1";

/// Result type returned by this module.
pub type P2pResult<T> = Result<T, P2pError>;

/// Errors returned by the secret P2P module.
///
/// Error messages never contain secret key material, plaintext, or invite
/// contents, so they are safe to log at a coarse level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum P2pError {
    /// The operating system random number generator failed.
    Random(String),
    /// A key, nonce, or identifier had the wrong length or encoding.
    InvalidEncoding(String),
    /// The peer public key produced an all-zero agreement output.
    LowOrderPublicKey,
    /// The peer public key equals the local public key.
    SamePublicKey,
    /// The invite payload was malformed or failed validation.
    InvalidInvite(String),
    /// The invite payload had already expired.
    ExpiredInvite,
    /// The invite nonce had already been redeemed.
    InviteNonceReused,
    /// The envelope counter was already accepted.
    Replay,
    /// The envelope counter fell behind the replay window.
    CounterTooOld,
    /// The sending counter space for this session is exhausted.
    CounterExhausted,
    /// AEAD verification failed, which indicates tampering or a wrong key.
    TamperOrWrongKey,
    /// The envelope belongs to a different session.
    WrongSession,
    /// A plaintext, frame, or payload exceeded its size limit.
    TooLarge(String),
    /// A frame ended before its declared length arrived.
    FrameTruncated,
    /// A frame header declared a length above the accepted maximum.
    FrameTooLarge,
    /// The ciphertext queue reached its item or byte quota.
    QueueQuotaExceeded,
    /// The same envelope was already present in the queue.
    DuplicateQueued,
    /// Persistence was requested while RAM-only mode was enabled.
    RamOnly,
    /// Secret material had been wiped and can no longer be used.
    Wiped,
    /// A filesystem or socket operation failed.
    Io(String),
}

impl fmt::Display for P2pError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Random(msg) => write!(f, "random generation failed: {msg}"),
            Self::InvalidEncoding(msg) => write!(f, "invalid encoding: {msg}"),
            Self::LowOrderPublicKey => {
                write!(f, "peer public key produced an all-zero shared secret")
            }
            Self::SamePublicKey => write!(f, "peer public key equals local public key"),
            Self::InvalidInvite(msg) => write!(f, "invalid invite: {msg}"),
            Self::ExpiredInvite => write!(f, "invite has expired"),
            Self::InviteNonceReused => write!(f, "invite nonce has already been redeemed"),
            Self::Replay => write!(f, "envelope counter has already been accepted"),
            Self::CounterTooOld => write!(f, "envelope counter is behind the replay window"),
            Self::CounterExhausted => write!(f, "session counter space is exhausted"),
            Self::TamperOrWrongKey => {
                write!(f, "envelope authentication failed (tamper or wrong key)")
            }
            Self::WrongSession => write!(f, "envelope belongs to a different session"),
            Self::TooLarge(msg) => write!(f, "payload too large: {msg}"),
            Self::FrameTruncated => write!(f, "frame ended before its declared length"),
            Self::FrameTooLarge => write!(f, "frame length exceeds the accepted maximum"),
            Self::QueueQuotaExceeded => write!(f, "ciphertext queue quota exceeded"),
            Self::DuplicateQueued => write!(f, "envelope is already queued"),
            Self::RamOnly => write!(f, "persistence is disabled in RAM-only mode"),
            Self::Wiped => write!(f, "secret material has been wiped"),
            Self::Io(msg) => write!(f, "io error: {msg}"),
        }
    }
}

impl std::error::Error for P2pError {}

/// Returns the current Unix time in seconds, saturating at zero before 1970.
#[must_use]
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fill_random(buf: &mut [u8]) -> P2pResult<()> {
    getrandom::fill(buf).map_err(|err| P2pError::Random(err.to_string()))
}

fn random_array<const N: usize>() -> P2pResult<[u8; N]> {
    let mut buf = [0_u8; N];
    fill_random(&mut buf)?;
    Ok(buf)
}

fn b64_encode(bytes: &[u8]) -> String {
    B64URL.encode(bytes)
}

fn b64_decode_array<const N: usize>(text: &str, what: &str) -> P2pResult<[u8; N]> {
    let decoded = B64URL
        .decode(text)
        .map_err(|_| P2pError::InvalidEncoding(format!("{what} is not valid base64url")))?;
    decoded
        .try_into()
        .map_err(|_| P2pError::InvalidEncoding(format!("{what} has the wrong length")))
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Computes the grouped-hex fingerprint for a public key.
///
/// The fingerprint is the first 16 bytes of a domain-separated SHA-256 hash
/// of the public key, shown as eight groups of four uppercase hex digits.
/// It is meant for humans to compare over a trusted channel. User interfaces
/// should show all of it and encourage full comparison, not just the first
/// group.
#[must_use]
pub fn fingerprint_for_public_key(public_key: &[u8; 32]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(FINGERPRINT_DOMAIN);
    hasher.update(public_key);
    let digest = hasher.finalize();
    let hex = hex_lower(&digest[..16]).to_uppercase();
    let mut groups = Vec::with_capacity(8);
    for chunk in hex.as_bytes().chunks(4) {
        groups.push(std::str::from_utf8(chunk).unwrap_or(""));
    }
    groups.join(" ")
}

/// Computes a grouped base32-style fingerprint for a public key.
///
/// This uses the RFC 4648 base32 alphabet over the first 15 bytes of the
/// same domain-separated hash as [`fingerprint_for_public_key`], grouped in
/// fours. The two forms encode different truncations of the same hash, so
/// one form must never be compared against the other.
#[must_use]
pub fn fingerprint_base32_for_public_key(public_key: &[u8; 32]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut hasher = Sha256::new();
    hasher.update(FINGERPRINT_DOMAIN);
    hasher.update(public_key);
    let digest = hasher.finalize();
    let mut encoded = String::with_capacity(24);
    for chunk in digest[..15].chunks(5) {
        let mut acc: u64 = 0;
        for &byte in chunk {
            acc = (acc << 8) | u64::from(byte);
        }
        let bits = chunk.len() * 8;
        let chars = bits / 5;
        for i in 0..chars {
            let shift = bits - 5 * (i + 1);
            let idx = ((acc >> shift) & 31) as usize;
            encoded.push(ALPHABET[idx] as char);
        }
    }
    let mut groups = Vec::with_capacity(6);
    for chunk in encoded.as_bytes().chunks(4) {
        groups.push(std::str::from_utf8(chunk).unwrap_or(""));
    }
    groups.join(" ")
}

/// A long-term X25519 identity keypair for secret P2P pairing.
///
/// The secret is clamped at construction, matching the X25519 usage in
/// `sync_v2_crypto`, and is zeroized on drop and on [`Self::wipe`]. The
/// public key is a raw 32-byte Montgomery u-coordinate without any prefix
/// byte, because this protocol is independent of Zalo and Signal formats.
pub struct IdentityKeypair {
    public_key: [u8; 32],
    secret_key: [u8; 32],
    wiped: bool,
}

impl fmt::Debug for IdentityKeypair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IdentityKeypair")
            .field("fingerprint", &self.fingerprint())
            .field("secret_key", &"[REDACTED]")
            .field("wiped", &self.wiped)
            .finish()
    }
}

impl Drop for IdentityKeypair {
    fn drop(&mut self) {
        self.secret_key.zeroize();
    }
}

impl IdentityKeypair {
    /// Generates a fresh identity keypair from operating system randomness.
    ///
    /// # Errors
    /// Returns [`P2pError::Random`] if the operating system RNG fails.
    pub fn generate() -> P2pResult<Self> {
        let raw = Zeroizing::new(random_array::<32>()?);
        Ok(Self::from_secret_bytes(*raw))
    }

    /// Builds an identity keypair from 32 secret bytes, applying X25519 clamping.
    ///
    /// The caller remains responsible for zeroizing any other copy of the
    /// secret bytes it holds.
    #[must_use]
    pub fn from_secret_bytes(mut secret_key: [u8; 32]) -> Self {
        secret_key[0] &= 248;
        secret_key[31] = (secret_key[31] & 63) | 64;
        let public_key = MontgomeryPoint::mul_base_clamped(secret_key).to_bytes();
        Self {
            public_key,
            secret_key,
            wiped: false,
        }
    }

    /// Returns the raw 32-byte Montgomery public key.
    #[must_use]
    pub fn public_key(&self) -> [u8; 32] {
        self.public_key
    }

    /// Returns the grouped-hex fingerprint of this identity.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        fingerprint_for_public_key(&self.public_key)
    }

    /// Returns the grouped base32-style fingerprint of this identity.
    #[must_use]
    pub fn fingerprint_base32(&self) -> String {
        fingerprint_base32_for_public_key(&self.public_key)
    }

    /// Returns whether the secret has been wiped.
    #[must_use]
    pub fn is_wiped(&self) -> bool {
        self.wiped
    }

    /// Exports the clamped secret bytes for coordinator-managed storage.
    ///
    /// The returned buffer zeroizes on drop. Persisting it is a coordinator
    /// decision; this module never writes identity secrets to disk, and
    /// RAM-only mode should refuse to call this at all.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`] after [`Self::wipe`].
    pub fn export_secret(&self) -> P2pResult<Zeroizing<[u8; 32]>> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        Ok(Zeroizing::new(self.secret_key))
    }

    /// Creates a short-lived invite payload for this identity.
    ///
    /// # Errors
    /// Returns an error if the TTL is zero or above [`MAX_INVITE_TTL_SECS`],
    /// if the optional labels are too long, if randomness fails, or if this
    /// identity has been wiped.
    pub fn create_invite(
        &self,
        now: u64,
        ttl_secs: u64,
        display_name: Option<String>,
        lan_hint: Option<String>,
    ) -> P2pResult<InvitePayload> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        InvitePayload::create(self, now, ttl_secs, display_name, lan_hint)
    }

    /// Zeroizes the secret key and marks this identity unusable.
    ///
    /// The public key and fingerprint remain readable so a user interface can
    /// still show which identity was wiped.
    pub fn wipe(&mut self) {
        self.secret_key.zeroize();
        self.wiped = true;
    }
}

/// A short-lived, one-time pairing invite suitable for a QR code.
///
/// The encoded form is [`INVITE_PREFIX`] followed by base64url without
/// padding of the JSON payload. With no optional labels it stays well under
/// 300 characters, which ordinary QR codes handle comfortably. The invite
/// carries the inviter public key, its fingerprint, a random 16-byte nonce,
/// and an expiry. It carries no secret material.
///
/// Because the identity key cannot sign, anyone holding this payload can
/// attempt to pair until it expires or its nonce is redeemed. Show the
/// fingerprint to the invitee through a trusted channel and treat a
/// photographed QR code as a compromised invite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvitePayload {
    /// Protocol version, currently [`PROTOCOL_VERSION`].
    pub v: u8,
    /// Base64url raw 32-byte Montgomery public key of the inviter.
    pub public_key: String,
    /// Grouped-hex fingerprint of `public_key`, checked on decode.
    pub fingerprint: String,
    /// Base64url random 16-byte one-time nonce.
    pub nonce: String,
    /// Unix time in seconds when the invite was issued.
    pub issued_at: u64,
    /// Unix time in seconds after which the invite must be rejected.
    pub expires_at: u64,
    /// Optional human label for the inviter, at most 64 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Optional LAN address hint such as a host and port, at most 128 characters.
    ///
    /// A hint is unauthenticated routing help only. It must never be treated
    /// as proof of identity; the envelope AEAD and fingerprint do that work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lan_hint: Option<String>,
}

impl InvitePayload {
    /// Creates an invite for `identity` with a fresh random nonce.
    ///
    /// # Errors
    /// Returns an error for a zero or over-long TTL, over-long labels, or an
    /// RNG failure.
    pub fn create(
        identity: &IdentityKeypair,
        now: u64,
        ttl_secs: u64,
        display_name: Option<String>,
        lan_hint: Option<String>,
    ) -> P2pResult<Self> {
        if ttl_secs == 0 || ttl_secs > MAX_INVITE_TTL_SECS {
            return Err(P2pError::InvalidInvite(format!(
                "ttl must be between 1 and {MAX_INVITE_TTL_SECS} seconds"
            )));
        }
        validate_label(display_name.as_deref(), 64, "display_name")?;
        validate_label(lan_hint.as_deref(), 128, "lan_hint")?;
        let nonce = random_array::<16>()?;
        Ok(Self {
            v: PROTOCOL_VERSION,
            public_key: b64_encode(&identity.public_key()),
            fingerprint: identity.fingerprint(),
            nonce: b64_encode(&nonce),
            issued_at: now,
            expires_at: now.saturating_add(ttl_secs),
            display_name,
            lan_hint,
        })
    }

    /// Encodes this invite as a QR-suitable string.
    ///
    /// # Errors
    /// Returns an error only if JSON serialization unexpectedly fails.
    pub fn encode_qr(&self) -> P2pResult<String> {
        let json = serde_json::to_vec(self)
            .map_err(|err| P2pError::InvalidEncoding(format!("invite json: {err}")))?;
        Ok(format!("{INVITE_PREFIX}{}", b64_encode(&json)))
    }

    /// Decodes and validates a QR invite string at time `now`.
    ///
    /// Validation checks the prefix, protocol version, key and nonce
    /// lengths, fingerprint consistency, label lengths, and expiry.
    ///
    /// # Errors
    /// Returns [`P2pError::ExpiredInvite`] for an expired invite and
    /// [`P2pError::InvalidInvite`] for malformed or inconsistent payloads.
    pub fn decode_qr(text: &str, now: u64) -> P2pResult<Self> {
        let body = text
            .trim()
            .strip_prefix(INVITE_PREFIX)
            .ok_or_else(|| P2pError::InvalidInvite("missing invite prefix".to_string()))?;
        let json = B64URL
            .decode(body)
            .map_err(|_| P2pError::InvalidInvite("invite is not valid base64url".to_string()))?;
        if json.len() > 4096 {
            return Err(P2pError::InvalidInvite(
                "invite payload too large".to_string(),
            ));
        }
        let invite: Self = serde_json::from_slice(&json)
            .map_err(|_| P2pError::InvalidInvite("invite json is malformed".to_string()))?;
        invite.validate(now)?;
        Ok(invite)
    }

    /// Validates this invite at time `now` without decoding it again.
    ///
    /// # Errors
    /// Returns [`P2pError::ExpiredInvite`] or [`P2pError::InvalidInvite`].
    pub fn validate(&self, now: u64) -> P2pResult<()> {
        if self.v != PROTOCOL_VERSION {
            return Err(P2pError::InvalidInvite(format!(
                "unsupported invite version {}",
                self.v
            )));
        }
        let public_key = self.public_key_bytes()?;
        let _nonce = self.nonce_bytes()?;
        if self.fingerprint != fingerprint_for_public_key(&public_key) {
            return Err(P2pError::InvalidInvite(
                "fingerprint does not match public key".to_string(),
            ));
        }
        if self.expires_at <= self.issued_at
            || self.expires_at - self.issued_at > MAX_INVITE_TTL_SECS
        {
            return Err(P2pError::InvalidInvite(
                "invite lifetime is out of range".to_string(),
            ));
        }
        validate_label(self.display_name.as_deref(), 64, "display_name")
            .map_err(|_| P2pError::InvalidInvite("display_name too long".to_string()))?;
        validate_label(self.lan_hint.as_deref(), 128, "lan_hint")
            .map_err(|_| P2pError::InvalidInvite("lan_hint too long".to_string()))?;
        if now >= self.expires_at {
            return Err(P2pError::ExpiredInvite);
        }
        Ok(())
    }

    /// Returns the inviter public key bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored key is malformed.
    pub fn public_key_bytes(&self) -> P2pResult<[u8; 32]> {
        b64_decode_array(&self.public_key, "invite public_key")
    }

    /// Returns the one-time nonce bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored nonce is malformed.
    pub fn nonce_bytes(&self) -> P2pResult<[u8; 16]> {
        b64_decode_array(&self.nonce, "invite nonce")
    }

    /// Builds the invitee response payload for this invite.
    ///
    /// The response carries the invitee public key and echoes the invite
    /// nonce, which is what lets the inviter derive the same session. It is
    /// not a signature, so the inviter must still compare the response
    /// fingerprint with the invitee over a trusted channel.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`] if the invitee identity has been wiped,
    /// or an invite error if this invite has expired.
    pub fn respond(&self, identity: &IdentityKeypair, now: u64) -> P2pResult<InviteResponse> {
        self.validate(now)?;
        if identity.is_wiped() {
            return Err(P2pError::Wiped);
        }
        Ok(InviteResponse {
            v: PROTOCOL_VERSION,
            public_key: b64_encode(&identity.public_key()),
            fingerprint: identity.fingerprint(),
            nonce: self.nonce.clone(),
            created_at: now,
        })
    }
}

fn validate_label(label: Option<&str>, max_chars: usize, what: &str) -> P2pResult<()> {
    if let Some(text) = label {
        if text.chars().count() > max_chars {
            return Err(P2pError::InvalidInvite(format!(
                "{what} exceeds {max_chars} characters"
            )));
        }
    }
    Ok(())
}

/// The invitee half of pairing, echoing the invite nonce.
///
/// Encoded as [`INVITE_RESPONSE_PREFIX`] plus base64url JSON, suitable for a
/// return QR code, a LAN handshake message, or manual paste.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteResponse {
    /// Protocol version, currently [`PROTOCOL_VERSION`].
    pub v: u8,
    /// Base64url raw 32-byte Montgomery public key of the invitee.
    pub public_key: String,
    /// Grouped-hex fingerprint of `public_key`, checked on decode.
    pub fingerprint: String,
    /// Base64url invite nonce echoed from the invite.
    pub nonce: String,
    /// Unix time in seconds when the response was created.
    pub created_at: u64,
}

impl InviteResponse {
    /// Encodes this response as a QR-suitable string.
    ///
    /// # Errors
    /// Returns an error only if JSON serialization unexpectedly fails.
    pub fn encode_qr(&self) -> P2pResult<String> {
        let json = serde_json::to_vec(self)
            .map_err(|err| P2pError::InvalidEncoding(format!("response json: {err}")))?;
        Ok(format!("{INVITE_RESPONSE_PREFIX}{}", b64_encode(&json)))
    }

    /// Decodes and validates a QR response string.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidInvite`] for malformed payloads or a
    /// fingerprint that does not match the public key.
    pub fn decode_qr(text: &str) -> P2pResult<Self> {
        let body = text
            .trim()
            .strip_prefix(INVITE_RESPONSE_PREFIX)
            .ok_or_else(|| P2pError::InvalidInvite("missing invite response prefix".to_string()))?;
        let json = B64URL
            .decode(body)
            .map_err(|_| P2pError::InvalidInvite("response is not valid base64url".to_string()))?;
        if json.len() > 4096 {
            return Err(P2pError::InvalidInvite(
                "response payload too large".to_string(),
            ));
        }
        let response: Self = serde_json::from_slice(&json)
            .map_err(|_| P2pError::InvalidInvite("response json is malformed".to_string()))?;
        if response.v != PROTOCOL_VERSION {
            return Err(P2pError::InvalidInvite(format!(
                "unsupported response version {}",
                response.v
            )));
        }
        let public_key = response.public_key_bytes()?;
        let _nonce = response.nonce_bytes()?;
        if response.fingerprint != fingerprint_for_public_key(&public_key) {
            return Err(P2pError::InvalidInvite(
                "response fingerprint does not match public key".to_string(),
            ));
        }
        Ok(response)
    }

    /// Returns the invitee public key bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored key is malformed.
    pub fn public_key_bytes(&self) -> P2pResult<[u8; 32]> {
        b64_decode_array(&self.public_key, "response public_key")
    }

    /// Returns the echoed invite nonce bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored nonce is malformed.
    pub fn nonce_bytes(&self) -> P2pResult<[u8; 16]> {
        b64_decode_array(&self.nonce, "response nonce")
    }
}

/// In-memory record of redeemed invite nonces, enforcing one-time use.
///
/// Each party that accepts an invite or a response should redeem the nonce
/// here before deriving a session. Entries can be pruned once the invite
/// expiry has passed. This record is memory-only in the MVP; a coordinator
/// that needs one-time enforcement across restarts must persist it, which
/// RAM-only mode intentionally prevents.
#[derive(Debug, Default)]
pub struct UsedInviteNonces {
    seen: HashMap<String, u64>,
}

impl UsedInviteNonces {
    /// Creates an empty nonce record.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Redeems an invite nonce, rejecting a second redemption.
    ///
    /// The invite is validated first, so an expired invite reports expiry
    /// rather than nonce reuse.
    ///
    /// # Errors
    /// Returns [`P2pError::InviteNonceReused`] on a second redemption, plus
    /// the validation errors of [`InvitePayload::validate`].
    pub fn redeem_invite(&mut self, invite: &InvitePayload, now: u64) -> P2pResult<()> {
        invite.validate(now)?;
        self.redeem_nonce(&invite.nonce, invite.expires_at)
    }

    /// Redeems a response nonce against the expiry of its invite.
    ///
    /// # Errors
    /// Returns [`P2pError::InviteNonceReused`] on a second redemption.
    pub fn redeem_response(
        &mut self,
        response: &InviteResponse,
        invite_expires_at: u64,
    ) -> P2pResult<()> {
        let _nonce = response.nonce_bytes()?;
        self.redeem_nonce(&response.nonce, invite_expires_at)
    }

    fn redeem_nonce(&mut self, nonce: &str, expires_at: u64) -> P2pResult<()> {
        if self.seen.contains_key(nonce) {
            return Err(P2pError::InviteNonceReused);
        }
        self.seen.insert(nonce.to_string(), expires_at);
        Ok(())
    }

    /// Returns whether a nonce string has already been redeemed.
    #[must_use]
    pub fn contains(&self, nonce: &str) -> bool {
        self.seen.contains_key(nonce)
    }

    /// Drops records whose invite expiry has passed and returns the count.
    pub fn prune_expired(&mut self, now: u64) -> usize {
        let before = self.seen.len();
        self.seen.retain(|_, expires_at| *expires_at > now);
        before - self.seen.len()
    }

    /// Returns the number of recorded nonces.
    #[must_use]
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// Returns whether no nonces are recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// Clears every recorded nonce, as part of an emergency wipe.
    ///
    /// Clearing also removes one-time protection for still-valid invites, so
    /// a wipe should be paired with discarding outstanding invites.
    pub fn wipe(&mut self) {
        for (mut nonce, _) in self.seen.drain() {
            nonce.zeroize();
        }
    }
}

/// A sliding replay window over envelope counters.
///
/// Counters start at 1. The window remembers the highest accepted counter
/// and a bitmap of the previous [`REPLAY_WINDOW_BITS`] counters, so
/// out-of-order delivery inside the window is accepted exactly once and
/// anything older is rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayWindow {
    highest: Option<u64>,
    bitmap: u128,
}

impl Default for ReplayWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayWindow {
    /// Creates an empty replay window.
    #[must_use]
    pub fn new() -> Self {
        Self {
            highest: None,
            bitmap: 0,
        }
    }

    /// Returns the highest accepted counter, if any.
    #[must_use]
    pub fn highest(&self) -> Option<u64> {
        self.highest
    }

    /// Checks whether a counter would be accepted, without recording it.
    ///
    /// Decryption uses this as a pre-check, then records the counter only
    /// after AEAD verification succeeds, so a tampered envelope cannot burn
    /// a legitimate counter.
    ///
    /// # Errors
    /// Returns [`P2pError::Replay`] for an accepted counter and
    /// [`P2pError::CounterTooOld`] for one behind the window.
    pub fn check(&self, counter: u64) -> P2pResult<()> {
        if counter == 0 {
            return Err(P2pError::CounterTooOld);
        }
        let Some(highest) = self.highest else {
            return Ok(());
        };
        if counter > highest {
            return Ok(());
        }
        let behind = highest - counter;
        if behind >= REPLAY_WINDOW_BITS {
            return Err(P2pError::CounterTooOld);
        }
        if (self.bitmap >> behind) & 1 == 1 {
            return Err(P2pError::Replay);
        }
        Ok(())
    }

    /// Records a counter as accepted.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::check`] for a counter that must
    /// not be accepted.
    pub fn mark(&mut self, counter: u64) -> P2pResult<()> {
        self.check(counter)?;
        match self.highest {
            None => {
                self.highest = Some(counter);
                self.bitmap = 1;
            }
            Some(highest) if counter > highest => {
                let shift = counter - highest;
                self.bitmap = if shift >= REPLAY_WINDOW_BITS {
                    1
                } else {
                    (self.bitmap << shift) | 1
                };
                self.highest = Some(counter);
            }
            Some(highest) => {
                let behind = highest - counter;
                self.bitmap |= 1_u128 << behind;
            }
        }
        Ok(())
    }

    /// Exports a serializable snapshot for coordinator-managed persistence.
    ///
    /// Persisting the snapshot alongside a re-derived session prevents
    /// replay across restarts. In RAM-only mode the snapshot stays in
    /// memory and a restart must use a fresh invite instead.
    #[must_use]
    pub fn snapshot(&self) -> ReplaySnapshot {
        ReplaySnapshot {
            highest: self.highest,
            bitmap_hex: format!("{:032x}", self.bitmap),
        }
    }

    /// Restores a window from a snapshot.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] for a malformed bitmap.
    pub fn from_snapshot(snapshot: &ReplaySnapshot) -> P2pResult<Self> {
        let bitmap = u128::from_str_radix(&snapshot.bitmap_hex, 16)
            .map_err(|_| P2pError::InvalidEncoding("replay bitmap is not hex".to_string()))?;
        Ok(Self {
            highest: snapshot.highest,
            bitmap,
        })
    }

    /// Clears all recorded counters.
    pub fn wipe(&mut self) {
        self.highest = None;
        self.bitmap.zeroize();
    }
}

/// Serializable snapshot of a [`ReplayWindow`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaySnapshot {
    /// Highest accepted counter, if any.
    pub highest: Option<u64>,
    /// Window bitmap as 32 lowercase hex digits.
    pub bitmap_hex: String,
}

/// One encrypted message envelope.
///
/// Header fields are plaintext but authenticated as AEAD associated data.
/// The ciphertext field is base64url ChaCha20-Poly1305 output including the
/// 16-byte authentication tag. An envelope reveals its session id, counter,
/// timestamp, and approximate plaintext length to anyone who sees it; that
/// metadata exposure is a known MVP limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Envelope {
    /// Protocol version, currently [`PROTOCOL_VERSION`].
    pub v: u8,
    /// Base64url 16-byte session identifier shared by both directions.
    pub session_id: String,
    /// Base64url random 16-byte message identifier.
    pub message_id: String,
    /// Monotonic per-direction counter starting at 1.
    pub counter: u64,
    /// Unix time in seconds when the sender created the envelope.
    pub sent_at: u64,
    /// Base64url AEAD ciphertext including the authentication tag.
    pub ciphertext: String,
}

impl Envelope {
    /// Returns the session id bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored id is malformed.
    pub fn session_id_bytes(&self) -> P2pResult<[u8; 16]> {
        b64_decode_array(&self.session_id, "envelope session_id")
    }

    /// Returns the message id bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] if the stored id is malformed.
    pub fn message_id_bytes(&self) -> P2pResult<[u8; 16]> {
        b64_decode_array(&self.message_id, "envelope message_id")
    }

    /// Checks structural validity without attempting decryption.
    ///
    /// # Errors
    /// Returns an encoding or size error for malformed fields.
    pub fn validate_structure(&self) -> P2pResult<()> {
        if self.v != PROTOCOL_VERSION {
            return Err(P2pError::InvalidEncoding(format!(
                "unsupported envelope version {}",
                self.v
            )));
        }
        let _session = self.session_id_bytes()?;
        let _message = self.message_id_bytes()?;
        if self.counter == 0 {
            return Err(P2pError::InvalidEncoding(
                "envelope counter must start at 1".to_string(),
            ));
        }
        let ciphertext = B64URL.decode(&self.ciphertext).map_err(|_| {
            P2pError::InvalidEncoding("envelope ciphertext is not base64url".to_string())
        })?;
        if ciphertext.len() < 16 || ciphertext.len() > MAX_PLAINTEXT_BYTES + 16 {
            return Err(P2pError::TooLarge(
                "envelope ciphertext length is out of range".to_string(),
            ));
        }
        Ok(())
    }

    /// Serializes this envelope as JSON bytes for framing or queue storage.
    ///
    /// # Errors
    /// Returns an error only if JSON serialization unexpectedly fails.
    pub fn to_json_bytes(&self) -> P2pResult<Vec<u8>> {
        serde_json::to_vec(self)
            .map_err(|err| P2pError::InvalidEncoding(format!("envelope json: {err}")))
    }

    /// Parses an envelope from JSON bytes and checks its structure.
    ///
    /// # Errors
    /// Returns an encoding error for malformed JSON or fields.
    pub fn from_json_bytes(bytes: &[u8]) -> P2pResult<Self> {
        if bytes.len() > MAX_FRAME_PAYLOAD_BYTES {
            return Err(P2pError::TooLarge("envelope json too large".to_string()));
        }
        let envelope: Self = serde_json::from_slice(bytes)
            .map_err(|_| P2pError::InvalidEncoding("envelope json is malformed".to_string()))?;
        envelope.validate_structure()?;
        Ok(envelope)
    }

    fn associated_data(&self) -> P2pResult<Vec<u8>> {
        let session_id = self.session_id_bytes()?;
        let message_id = self.message_id_bytes()?;
        let mut aad = Vec::with_capacity(ENVELOPE_AAD_DOMAIN.len() + 1 + 16 + 16 + 8 + 8);
        aad.extend_from_slice(ENVELOPE_AAD_DOMAIN);
        aad.push(self.v);
        aad.extend_from_slice(&session_id);
        aad.extend_from_slice(&message_id);
        aad.extend_from_slice(&self.counter.to_be_bytes());
        aad.extend_from_slice(&self.sent_at.to_be_bytes());
        Ok(aad)
    }

    fn zeroize_ciphertext(&mut self) {
        self.ciphertext.zeroize();
        self.message_id.zeroize();
        self.session_id.zeroize();
    }
}

/// A successfully decrypted envelope.
///
/// The plaintext buffer zeroizes on drop. Callers that copy it into a user
/// interface or a database take responsibility for those copies.
pub struct DecryptedMessage {
    /// Random 16-byte message identifier from the envelope.
    pub message_id: [u8; 16],
    /// Per-direction counter from the envelope.
    pub counter: u64,
    /// Sender timestamp from the envelope, in Unix seconds.
    pub sent_at: u64,
    /// Decrypted plaintext, zeroized on drop.
    pub plaintext: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for DecryptedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DecryptedMessage")
            .field("message_id", &hex_lower(&self.message_id))
            .field("counter", &self.counter)
            .field("sent_at", &self.sent_at)
            .field("plaintext_len", &self.plaintext.len())
            .finish()
    }
}

/// An established secret P2P session with one AEAD key per direction.
///
/// Both sides derive the same pair of keys from X25519 agreement and
/// HKDF-SHA256. Which key is the sending key is decided by comparing the
/// two public keys, so the inviter and invitee need no extra role
/// negotiation and a reflected envelope fails authentication. The invite
/// nonce is bound into the HKDF salt, which makes each redeemed invite
/// produce a distinct session for the same identity pair.
///
/// Keys are zeroized on drop and on [`Self::wipe`]. The sending counter is
/// part of the AEAD nonce, so a session must never be re-derived with the
/// same identities and invite nonce after the counter resets.
pub struct SecretSession {
    session_id: [u8; 16],
    local_public_key: [u8; 32],
    remote_public_key: [u8; 32],
    send_key: [u8; 32],
    recv_key: [u8; 32],
    send_counter: u64,
    replay: ReplayWindow,
    ram_only: bool,
    wiped: bool,
}

impl fmt::Debug for SecretSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretSession")
            .field("session_id", &hex_lower(&self.session_id))
            .field(
                "remote_fingerprint",
                &fingerprint_for_public_key(&self.remote_public_key),
            )
            .field("send_counter", &self.send_counter)
            .field("ram_only", &self.ram_only)
            .field("wiped", &self.wiped)
            .field("keys", &"[REDACTED]")
            .finish()
    }
}

impl Drop for SecretSession {
    fn drop(&mut self) {
        self.send_key.zeroize();
        self.recv_key.zeroize();
    }
}

impl SecretSession {
    /// Derives a session from the local identity, a peer public key, and a
    /// context value that must be unique per pairing, normally the invite
    /// nonce bytes.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`] for a wiped identity,
    /// [`P2pError::SamePublicKey`] when the peer key equals the local key,
    /// and [`P2pError::LowOrderPublicKey`] when agreement produces an
    /// all-zero shared secret.
    pub fn derive(
        identity: &IdentityKeypair,
        remote_public_key: &[u8; 32],
        context: &[u8],
        ram_only: bool,
    ) -> P2pResult<Self> {
        if identity.is_wiped() {
            return Err(P2pError::Wiped);
        }
        let local_public_key = identity.public_key();
        if &local_public_key == remote_public_key {
            return Err(P2pError::SamePublicKey);
        }
        let shared = Zeroizing::new(
            MontgomeryPoint(*remote_public_key)
                .mul_clamped(identity.secret_key)
                .to_bytes(),
        );
        if shared.iter().all(|byte| *byte == 0) {
            return Err(P2pError::LowOrderPublicKey);
        }
        let (first, second, local_is_first) = if local_public_key < *remote_public_key {
            (local_public_key, *remote_public_key, true)
        } else {
            (*remote_public_key, local_public_key, false)
        };
        let mut salt_hasher = Sha256::new();
        salt_hasher.update(SESSION_SALT_DOMAIN);
        salt_hasher.update(first);
        salt_hasher.update(second);
        salt_hasher.update((context.len() as u64).to_be_bytes());
        salt_hasher.update(context);
        let salt = salt_hasher.finalize();
        let hkdf = Hkdf::<Sha256>::new(Some(&salt), &*shared);
        let mut key_a_to_b = Zeroizing::new([0_u8; 32]);
        let mut key_b_to_a = Zeroizing::new([0_u8; 32]);
        let mut session_id = [0_u8; 16];
        hkdf.expand(KEY_A_TO_B_INFO, &mut *key_a_to_b)
            .map_err(|_| P2pError::InvalidEncoding("hkdf expand failed".to_string()))?;
        hkdf.expand(KEY_B_TO_A_INFO, &mut *key_b_to_a)
            .map_err(|_| P2pError::InvalidEncoding("hkdf expand failed".to_string()))?;
        hkdf.expand(SESSION_ID_INFO, &mut session_id)
            .map_err(|_| P2pError::InvalidEncoding("hkdf expand failed".to_string()))?;
        let (send_key, recv_key) = if local_is_first {
            (*key_a_to_b, *key_b_to_a)
        } else {
            (*key_b_to_a, *key_a_to_b)
        };
        Ok(Self {
            session_id,
            local_public_key,
            remote_public_key: *remote_public_key,
            send_key,
            recv_key,
            send_counter: 1,
            replay: ReplayWindow::new(),
            ram_only,
            wiped: false,
        })
    }

    /// Derives the invitee side of a session from a validated invite.
    ///
    /// The caller should redeem the invite nonce through
    /// [`UsedInviteNonces`] before calling this, so the same invite cannot
    /// establish two sessions.
    ///
    /// # Errors
    /// Returns the validation errors of the invite plus the derivation
    /// errors of [`Self::derive`].
    pub fn derive_from_invite(
        identity: &IdentityKeypair,
        invite: &InvitePayload,
        now: u64,
        ram_only: bool,
    ) -> P2pResult<Self> {
        invite.validate(now)?;
        Self::derive(
            identity,
            &invite.public_key_bytes()?,
            &invite.nonce_bytes()?,
            ram_only,
        )
    }

    /// Derives the inviter side of a session from an invite response.
    ///
    /// The caller should redeem the response nonce through
    /// [`UsedInviteNonces`] before calling this.
    ///
    /// # Errors
    /// Returns the derivation errors of [`Self::derive`].
    pub fn derive_from_response(
        identity: &IdentityKeypair,
        response: &InviteResponse,
        ram_only: bool,
    ) -> P2pResult<Self> {
        Self::derive(
            identity,
            &response.public_key_bytes()?,
            &response.nonce_bytes()?,
            ram_only,
        )
    }

    /// Returns the 16-byte session identifier carried in every envelope.
    #[must_use]
    pub fn session_id(&self) -> [u8; 16] {
        self.session_id
    }

    /// Returns the local public key for this session.
    #[must_use]
    pub fn local_public_key(&self) -> [u8; 32] {
        self.local_public_key
    }

    /// Returns the peer public key for this session.
    #[must_use]
    pub fn remote_public_key(&self) -> [u8; 32] {
        self.remote_public_key
    }

    /// Returns the peer fingerprint for display and comparison.
    #[must_use]
    pub fn remote_fingerprint(&self) -> String {
        fingerprint_for_public_key(&self.remote_public_key)
    }

    /// Returns whether this session is marked RAM-only.
    ///
    /// RAM-only is a policy flag for the coordinator: session state, replay
    /// snapshots, and queued ciphertext for this session must not be
    /// persisted. The flag is enforced by the queue and state helpers in
    /// this module and must be honored by any other storage code.
    #[must_use]
    pub fn is_ram_only(&self) -> bool {
        self.ram_only
    }

    /// Returns whether the session keys have been wiped.
    #[must_use]
    pub fn is_wiped(&self) -> bool {
        self.wiped
    }

    /// Returns the next sending counter that will be used.
    #[must_use]
    pub fn next_send_counter(&self) -> u64 {
        self.send_counter
    }

    /// Exports the replay window snapshot for persistence.
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`] when this session is RAM-only, because
    /// writing the snapshot would break that policy.
    pub fn replay_snapshot(&self) -> P2pResult<ReplaySnapshot> {
        if self.ram_only {
            return Err(P2pError::RamOnly);
        }
        Ok(self.replay.snapshot())
    }

    /// Restores a previously exported replay window snapshot.
    ///
    /// # Errors
    /// Returns [`P2pError::InvalidEncoding`] for a malformed snapshot.
    pub fn restore_replay(&mut self, snapshot: &ReplaySnapshot) -> P2pResult<()> {
        self.replay = ReplayWindow::from_snapshot(snapshot)?;
        Ok(())
    }

    /// Encrypts plaintext into an envelope stamped with the current time.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`], [`P2pError::TooLarge`] for plaintext
    /// above [`MAX_PLAINTEXT_BYTES`], or [`P2pError::Random`].
    pub fn encrypt(&mut self, plaintext: &[u8]) -> P2pResult<Envelope> {
        self.encrypt_at(plaintext, now_unix_secs())
    }

    /// Encrypts plaintext into an envelope stamped with `sent_at`.
    ///
    /// The counter advances only after successful encryption, so a failed
    /// call never consumes a counter or reuses an AEAD nonce.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`], [`P2pError::TooLarge`],
    /// [`P2pError::CounterExhausted`], or [`P2pError::Random`].
    pub fn encrypt_at(&mut self, plaintext: &[u8], sent_at: u64) -> P2pResult<Envelope> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        if plaintext.len() > MAX_PLAINTEXT_BYTES {
            return Err(P2pError::TooLarge(format!(
                "plaintext exceeds {MAX_PLAINTEXT_BYTES} bytes"
            )));
        }
        if self.send_counter == u64::MAX {
            return Err(P2pError::CounterExhausted);
        }
        let counter = self.send_counter;
        let message_id = random_array::<16>()?;
        let envelope = Envelope {
            v: PROTOCOL_VERSION,
            session_id: b64_encode(&self.session_id),
            message_id: b64_encode(&message_id),
            counter,
            sent_at,
            ciphertext: String::new(),
        };
        let aad = envelope.associated_data()?;
        let cipher = ChaCha20Poly1305::new((&self.send_key).into());
        let nonce = counter_nonce(counter);
        let ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|_| P2pError::TamperOrWrongKey)?;
        self.send_counter += 1;
        Ok(Envelope {
            ciphertext: b64_encode(&ciphertext),
            ..envelope
        })
    }

    /// Decrypts an envelope from the peer.
    ///
    /// The replay window is checked before decryption but only recorded
    /// after AEAD verification succeeds, so tampered envelopes cannot burn
    /// legitimate counters. Timestamp freshness is not enforced here,
    /// because store-and-forward delivery can legitimately be delayed;
    /// queue TTL policy handles staleness.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`], [`P2pError::WrongSession`],
    /// [`P2pError::Replay`], [`P2pError::CounterTooOld`], or
    /// [`P2pError::TamperOrWrongKey`] when authentication fails.
    pub fn decrypt(&mut self, envelope: &Envelope) -> P2pResult<DecryptedMessage> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        envelope.validate_structure()?;
        if envelope.session_id_bytes()? != self.session_id {
            return Err(P2pError::WrongSession);
        }
        self.replay.check(envelope.counter)?;
        let ciphertext = B64URL.decode(&envelope.ciphertext).map_err(|_| {
            P2pError::InvalidEncoding("envelope ciphertext is not base64url".to_string())
        })?;
        let aad = envelope.associated_data()?;
        let cipher = ChaCha20Poly1305::new((&self.recv_key).into());
        let nonce = counter_nonce(envelope.counter);
        let plaintext = cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &ciphertext,
                    aad: &aad,
                },
            )
            .map_err(|_| P2pError::TamperOrWrongKey)?;
        self.replay.mark(envelope.counter)?;
        Ok(DecryptedMessage {
            message_id: envelope.message_id_bytes()?,
            counter: envelope.counter,
            sent_at: envelope.sent_at,
            plaintext: Zeroizing::new(plaintext),
        })
    }

    /// Zeroizes both direction keys and clears replay state.
    ///
    /// After wiping, encryption and decryption return [`P2pError::Wiped`].
    /// A new session requires a fresh invite nonce.
    pub fn wipe(&mut self) {
        self.send_key.zeroize();
        self.recv_key.zeroize();
        self.replay.wipe();
        self.send_counter = 0;
        self.wiped = true;
    }
}

fn counter_nonce(counter: u64) -> [u8; 12] {
    let mut nonce = [0_u8; 12];
    nonce[4..12].copy_from_slice(&counter.to_be_bytes());
    nonce
}

/// Encodes one LAN frame as a 4-byte big-endian length plus the payload.
///
/// # Errors
/// Returns [`P2pError::FrameTooLarge`] above [`MAX_FRAME_PAYLOAD_BYTES`].
pub fn encode_frame(payload: &[u8]) -> P2pResult<Vec<u8>> {
    if payload.len() > MAX_FRAME_PAYLOAD_BYTES {
        return Err(P2pError::FrameTooLarge);
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// Decodes one LAN frame from the front of `bytes`.
///
/// Returns the payload and the number of bytes consumed, so callers can
/// handle several coalesced frames in one buffer.
///
/// # Errors
/// Returns [`P2pError::FrameTruncated`] when fewer bytes than the declared
/// length are present and [`P2pError::FrameTooLarge`] when the declared
/// length exceeds [`MAX_FRAME_PAYLOAD_BYTES`].
pub fn decode_frame(bytes: &[u8]) -> P2pResult<(Vec<u8>, usize)> {
    if bytes.len() < 4 {
        return Err(P2pError::FrameTruncated);
    }
    let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if len > MAX_FRAME_PAYLOAD_BYTES {
        return Err(P2pError::FrameTooLarge);
    }
    if bytes.len() < 4 + len {
        return Err(P2pError::FrameTruncated);
    }
    Ok((bytes[4..4 + len].to_vec(), 4 + len))
}

/// Incremental decoder for LAN frames arriving in arbitrary chunks.
///
/// Feed bytes as they arrive and collect complete payloads. An over-large
/// declared length is rejected as soon as its header is complete, before
/// buffering the claimed payload.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    /// Creates an empty frame decoder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of buffered, not yet decoded bytes.
    #[must_use]
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    /// Pushes a chunk and returns every payload completed by it.
    ///
    /// # Errors
    /// Returns [`P2pError::FrameTooLarge`] when a header declares a length
    /// above [`MAX_FRAME_PAYLOAD_BYTES`]. The decoder should be discarded
    /// after an error, because stream alignment is lost.
    pub fn push(&mut self, chunk: &[u8]) -> P2pResult<Vec<Vec<u8>>> {
        self.buffer.extend_from_slice(chunk);
        let mut payloads = Vec::new();
        loop {
            if self.buffer.len() < 4 {
                break;
            }
            let len = u32::from_be_bytes([
                self.buffer[0],
                self.buffer[1],
                self.buffer[2],
                self.buffer[3],
            ]) as usize;
            if len > MAX_FRAME_PAYLOAD_BYTES {
                return Err(P2pError::FrameTooLarge);
            }
            if self.buffer.len() < 4 + len {
                break;
            }
            let payload = self.buffer[4..4 + len].to_vec();
            self.buffer.drain(..4 + len);
            payloads.push(payload);
        }
        Ok(payloads)
    }

    /// Clears buffered bytes, zeroizing them first.
    pub fn wipe(&mut self) {
        self.buffer.zeroize();
        self.buffer.clear();
    }
}

/// Encodes an envelope as one LAN frame carrying its JSON form.
///
/// # Errors
/// Returns a serialization or frame size error.
pub fn encode_envelope_frame(envelope: &Envelope) -> P2pResult<Vec<u8>> {
    encode_frame(&envelope.to_json_bytes()?)
}

/// Decodes one envelope from a LAN frame payload.
///
/// # Errors
/// Returns an encoding error for malformed envelope JSON.
pub fn decode_envelope_payload(payload: &[u8]) -> P2pResult<Envelope> {
    Envelope::from_json_bytes(payload)
}

/// Binds a TCP listener for LAN secret P2P connections.
///
/// Binding is explicit so the coordinator chooses the interface. Binding a
/// wildcard address exposes the port to the whole local network; the
/// transport itself is unauthenticated and envelope AEAD plus fingerprint
/// comparison provide peer authentication. Connection metadata remains
/// visible to LAN observers.
///
/// # Errors
/// Returns [`P2pError::Io`] when binding fails.
pub async fn listen_lan(addr: SocketAddr) -> P2pResult<TcpListener> {
    TcpListener::bind(addr)
        .await
        .map_err(|err| P2pError::Io(format!("bind {addr}: {err}")))
}

/// Connects to a peer LAN listener.
///
/// # Errors
/// Returns [`P2pError::Io`] when connecting fails.
pub async fn connect_lan(addr: SocketAddr) -> P2pResult<TcpStream> {
    TcpStream::connect(addr)
        .await
        .map_err(|err| P2pError::Io(format!("connect {addr}: {err}")))
}

/// Accepts one LAN connection from a listener.
///
/// # Errors
/// Returns [`P2pError::Io`] when accepting fails.
pub async fn accept_lan(listener: &TcpListener) -> P2pResult<(TcpStream, SocketAddr)> {
    listener
        .accept()
        .await
        .map_err(|err| P2pError::Io(format!("accept: {err}")))
}

/// Sends one length-prefixed frame over a TCP stream.
///
/// # Errors
/// Returns [`P2pError::FrameTooLarge`] or [`P2pError::Io`].
pub async fn send_frame(stream: &mut TcpStream, payload: &[u8]) -> P2pResult<()> {
    let frame = encode_frame(payload)?;
    stream
        .write_all(&frame)
        .await
        .map_err(|err| P2pError::Io(format!("write frame: {err}")))?;
    stream
        .flush()
        .await
        .map_err(|err| P2pError::Io(format!("flush frame: {err}")))
}

/// Receives one length-prefixed frame from a TCP stream.
///
/// Returns `Ok(None)` on a clean end of stream at a frame boundary.
///
/// # Errors
/// Returns [`P2pError::FrameTooLarge`] for an over-large declared length,
/// [`P2pError::FrameTruncated`] for end of stream inside a frame, and
/// [`P2pError::Io`] for socket failures.
pub async fn recv_frame(stream: &mut TcpStream) -> P2pResult<Option<Vec<u8>>> {
    let mut first = [0_u8; 1];
    let read = stream
        .read(&mut first)
        .await
        .map_err(|err| P2pError::Io(format!("read frame header: {err}")))?;
    if read == 0 {
        return Ok(None);
    }
    let mut rest = [0_u8; 3];
    stream
        .read_exact(&mut rest)
        .await
        .map_err(|_| P2pError::FrameTruncated)?;
    let len = u32::from_be_bytes([first[0], rest[0], rest[1], rest[2]]) as usize;
    if len > MAX_FRAME_PAYLOAD_BYTES {
        return Err(P2pError::FrameTooLarge);
    }
    let mut payload = vec![0_u8; len];
    stream
        .read_exact(&mut payload)
        .await
        .map_err(|_| P2pError::FrameTruncated)?;
    Ok(Some(payload))
}

/// Sends one envelope as a LAN frame.
///
/// # Errors
/// Returns a serialization, frame size, or IO error.
pub async fn send_envelope(stream: &mut TcpStream, envelope: &Envelope) -> P2pResult<()> {
    send_frame(stream, &envelope.to_json_bytes()?).await
}

/// Receives one envelope from a LAN stream, or `None` at a clean close.
///
/// # Errors
/// Returns a framing, encoding, or IO error.
pub async fn recv_envelope(stream: &mut TcpStream) -> P2pResult<Option<Envelope>> {
    match recv_frame(stream).await? {
        Some(payload) => Ok(Some(Envelope::from_json_bytes(&payload)?)),
        None => Ok(None),
    }
}

/// Configuration for a [`CiphertextQueue`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueConfig {
    /// Maximum number of queued envelopes.
    pub max_items: usize,
    /// Maximum total serialized envelope size in bytes.
    pub max_bytes: usize,
    /// Store-and-forward lifetime applied at enqueue time, in seconds.
    pub ttl_secs: u64,
    /// When true, JSON persistence of the queue is refused.
    pub ram_only: bool,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            max_items: DEFAULT_QUEUE_MAX_ITEMS,
            max_bytes: DEFAULT_QUEUE_MAX_BYTES,
            ttl_secs: DEFAULT_QUEUE_TTL_SECS,
            ram_only: false,
        }
    }
}

/// One queued ciphertext envelope with delivery bookkeeping.
///
/// Only ciphertext is stored. The recipient fingerprint, timestamps, attempt
/// count, and envelope header metadata are plaintext, in memory and in the
/// optional JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedCiphertext {
    /// Recipient fingerprint the envelope is addressed to.
    pub recipient_fingerprint: String,
    /// The encrypted envelope awaiting delivery.
    pub envelope: Envelope,
    /// Unix time in seconds when the envelope was queued.
    pub enqueued_at: u64,
    /// Unix time in seconds after which the envelope must be dropped.
    pub expires_at: u64,
    /// Number of delivery attempts recorded by the coordinator.
    pub attempts: u32,
    /// Serialized envelope size in bytes, used for quota accounting.
    pub size_bytes: usize,
}

/// Store-and-forward queue for ciphertext envelopes.
///
/// The queue enforces a time-to-live, an item quota, and a byte quota, and
/// rejects duplicate envelopes by session and message id. It holds
/// ciphertext only, so it can sit on an untrusted relay or disk with the
/// metadata caveats documented on [`QueuedCiphertext`]. JSON persistence is
/// refused in RAM-only mode.
#[derive(Debug, Clone)]
pub struct CiphertextQueue {
    config: QueueConfig,
    items: VecDeque<QueuedCiphertext>,
    total_bytes: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct QueueSnapshot {
    v: u8,
    items: Vec<QueuedCiphertext>,
}

impl CiphertextQueue {
    /// Creates an empty queue with the given configuration.
    #[must_use]
    pub fn new(config: QueueConfig) -> Self {
        Self {
            config,
            items: VecDeque::new(),
            total_bytes: 0,
        }
    }

    /// Returns the queue configuration.
    #[must_use]
    pub fn config(&self) -> &QueueConfig {
        &self.config
    }

    /// Returns whether this queue is RAM-only.
    #[must_use]
    pub fn is_ram_only(&self) -> bool {
        self.config.ram_only
    }

    /// Returns the number of queued envelopes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns whether the queue is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the total serialized size of queued envelopes in bytes.
    #[must_use]
    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Queues an envelope for later delivery.
    ///
    /// Expired entries are pruned first, so quota reflects live ciphertext.
    ///
    /// # Errors
    /// Returns [`P2pError::DuplicateQueued`] for an envelope already in the
    /// queue and [`P2pError::QueueQuotaExceeded`] when the item or byte
    /// quota would be exceeded.
    pub fn enqueue(
        &mut self,
        recipient_fingerprint: String,
        envelope: Envelope,
        now: u64,
    ) -> P2pResult<()> {
        envelope.validate_structure()?;
        self.prune_expired(now);
        if self.items.iter().any(|item| {
            item.envelope.session_id == envelope.session_id
                && item.envelope.message_id == envelope.message_id
        }) {
            return Err(P2pError::DuplicateQueued);
        }
        let size_bytes = envelope.to_json_bytes()?.len();
        if self.items.len() >= self.config.max_items
            || self.total_bytes.saturating_add(size_bytes) > self.config.max_bytes
        {
            return Err(P2pError::QueueQuotaExceeded);
        }
        self.total_bytes += size_bytes;
        self.items.push_back(QueuedCiphertext {
            recipient_fingerprint,
            envelope,
            enqueued_at: now,
            expires_at: now.saturating_add(self.config.ttl_secs),
            attempts: 0,
            size_bytes,
        });
        Ok(())
    }

    /// Drops expired entries and returns how many were removed.
    pub fn prune_expired(&mut self, now: u64) -> usize {
        let before = self.items.len();
        let mut kept = VecDeque::with_capacity(self.items.len());
        let mut kept_bytes = 0_usize;
        for mut item in self.items.drain(..) {
            if item.expires_at > now {
                kept_bytes += item.size_bytes;
                kept.push_back(item);
            } else {
                item.envelope.zeroize_ciphertext();
            }
        }
        self.items = kept;
        self.total_bytes = kept_bytes;
        before - self.items.len()
    }

    /// Returns the oldest live entry without removing it.
    pub fn peek(&mut self, now: u64) -> Option<&QueuedCiphertext> {
        self.prune_expired(now);
        self.items.front()
    }

    /// Removes and returns the oldest live entry, for a delivery attempt.
    ///
    /// If delivery fails, the coordinator can enqueue the envelope again;
    /// its expiry then restarts, which callers should keep in mind.
    pub fn pop_front(&mut self, now: u64) -> Option<QueuedCiphertext> {
        self.prune_expired(now);
        let item = self.items.pop_front()?;
        self.total_bytes = self.total_bytes.saturating_sub(item.size_bytes);
        Some(item)
    }

    /// Returns up to `limit` live entries addressed to a fingerprint.
    ///
    /// Entries stay queued until [`Self::ack`] removes them, which suits a
    /// relay that hands ciphertext to a reconnecting peer and waits for an
    /// acknowledgement.
    pub fn ready_for(
        &mut self,
        recipient_fingerprint: &str,
        now: u64,
        limit: usize,
    ) -> Vec<QueuedCiphertext> {
        self.prune_expired(now);
        self.items
            .iter()
            .filter(|item| item.recipient_fingerprint == recipient_fingerprint)
            .take(limit)
            .cloned()
            .collect()
    }

    /// Records a delivery attempt for a queued message id.
    ///
    /// Returns false when no matching entry is queued.
    pub fn record_attempt(&mut self, message_id: &str) -> bool {
        for item in &mut self.items {
            if item.envelope.message_id == message_id {
                item.attempts = item.attempts.saturating_add(1);
                return true;
            }
        }
        false
    }

    /// Removes a queued envelope by message id after delivery.
    ///
    /// Returns false when no matching entry is queued.
    pub fn ack(&mut self, message_id: &str) -> bool {
        if let Some(pos) = self
            .items
            .iter()
            .position(|item| item.envelope.message_id == message_id)
        {
            if let Some(mut item) = self.items.remove(pos) {
                self.total_bytes = self.total_bytes.saturating_sub(item.size_bytes);
                item.envelope.zeroize_ciphertext();
                return true;
            }
        }
        false
    }

    /// Serializes the queue as JSON for coordinator-managed persistence.
    ///
    /// The file contains ciphertext plus plaintext metadata. It contains no
    /// identity secrets and no session keys.
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`] when the queue is RAM-only.
    pub fn to_json(&self) -> P2pResult<String> {
        if self.config.ram_only {
            return Err(P2pError::RamOnly);
        }
        let snapshot = QueueSnapshot {
            v: PROTOCOL_VERSION,
            items: self.items.iter().cloned().collect(),
        };
        serde_json::to_string(&snapshot)
            .map_err(|err| P2pError::InvalidEncoding(format!("queue json: {err}")))
    }

    /// Restores a queue from JSON produced by [`Self::to_json`].
    ///
    /// Entries are validated, expired entries are dropped, and quota is
    /// enforced against the supplied configuration, keeping the oldest
    /// entries that fit.
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`] when the supplied configuration is
    /// RAM-only, and an encoding error for malformed JSON.
    pub fn from_json(text: &str, config: QueueConfig, now: u64) -> P2pResult<Self> {
        if config.ram_only {
            return Err(P2pError::RamOnly);
        }
        let snapshot: QueueSnapshot = serde_json::from_str(text)
            .map_err(|_| P2pError::InvalidEncoding("queue json is malformed".to_string()))?;
        if snapshot.v != PROTOCOL_VERSION {
            return Err(P2pError::InvalidEncoding(format!(
                "unsupported queue version {}",
                snapshot.v
            )));
        }
        let mut queue = Self::new(config);
        for item in snapshot.items {
            if item.expires_at <= now {
                continue;
            }
            item.envelope.validate_structure()?;
            let size_bytes = item.envelope.to_json_bytes()?.len();
            if queue.items.len() >= queue.config.max_items
                || queue.total_bytes.saturating_add(size_bytes) > queue.config.max_bytes
            {
                continue;
            }
            queue.total_bytes += size_bytes;
            queue
                .items
                .push_back(QueuedCiphertext { size_bytes, ..item });
        }
        Ok(queue)
    }

    /// Writes the queue JSON to a path, replacing any existing file.
    ///
    /// The write goes to a sibling temporary file first and is renamed into
    /// place, so a crash mid-write does not leave a torn queue file. File
    /// permissions are the coordinator's responsibility.
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`] in RAM-only mode and [`P2pError::Io`]
    /// for filesystem failures.
    pub fn save_to_path(&self, path: &Path) -> P2pResult<()> {
        let json = self.to_json()?;
        let tmp_path = path.with_extension("tmp");
        std::fs::write(&tmp_path, json.as_bytes())
            .map_err(|err| P2pError::Io(format!("write queue file: {err}")))?;
        std::fs::rename(&tmp_path, path)
            .map_err(|err| P2pError::Io(format!("rename queue file: {err}")))
    }

    /// Loads a queue previously written by [`Self::save_to_path`].
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`], [`P2pError::Io`], or an encoding error.
    pub fn load_from_path(path: &Path, config: QueueConfig, now: u64) -> P2pResult<Self> {
        if config.ram_only {
            return Err(P2pError::RamOnly);
        }
        let text = std::fs::read_to_string(path)
            .map_err(|err| P2pError::Io(format!("read queue file: {err}")))?;
        Self::from_json(&text, config, now)
    }

    /// Zeroizes queued ciphertext strings and empties the queue.
    pub fn wipe(&mut self) {
        for item in &mut self.items {
            item.envelope.zeroize_ciphertext();
            item.recipient_fingerprint.zeroize();
        }
        self.items.clear();
        self.total_bytes = 0;
    }
}

/// Aggregate secret P2P state with a single emergency wipe.
///
/// Holds the identity, at most one established session in this MVP, the
/// ciphertext queue, and redeemed invite nonces. The RAM-only flag is
/// propagated to the queue configuration and session derivation, and blocks
/// queue persistence. Coordinators with several peers can hold several
/// states or extend this shape later.
pub struct SecretState {
    identity: IdentityKeypair,
    session: Option<SecretSession>,
    queue: CiphertextQueue,
    used_nonces: UsedInviteNonces,
    ram_only: bool,
    wiped: bool,
}

impl fmt::Debug for SecretState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretState")
            .field("fingerprint", &self.identity.fingerprint())
            .field("has_session", &self.session.is_some())
            .field("queued", &self.queue.len())
            .field("ram_only", &self.ram_only)
            .field("wiped", &self.wiped)
            .finish()
    }
}

impl SecretState {
    /// Creates state around an identity, with a default queue configuration
    /// whose RAM-only flag matches `ram_only`.
    #[must_use]
    pub fn new(identity: IdentityKeypair, ram_only: bool) -> Self {
        let config = QueueConfig {
            ram_only,
            ..QueueConfig::default()
        };
        Self {
            identity,
            session: None,
            queue: CiphertextQueue::new(config),
            used_nonces: UsedInviteNonces::new(),
            ram_only,
            wiped: false,
        }
    }

    /// Creates state with an explicit queue configuration.
    ///
    /// The queue RAM-only flag is forced to match `ram_only`, so the two
    /// can never disagree.
    #[must_use]
    pub fn with_queue_config(
        identity: IdentityKeypair,
        ram_only: bool,
        mut queue_config: QueueConfig,
    ) -> Self {
        queue_config.ram_only = ram_only;
        Self {
            identity,
            session: None,
            queue: CiphertextQueue::new(queue_config),
            used_nonces: UsedInviteNonces::new(),
            ram_only,
            wiped: false,
        }
    }

    /// Returns whether this state is RAM-only.
    #[must_use]
    pub fn is_ram_only(&self) -> bool {
        self.ram_only
    }

    /// Returns whether an emergency wipe has run.
    #[must_use]
    pub fn is_wiped(&self) -> bool {
        self.wiped
    }

    /// Returns the identity fingerprint.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.identity.fingerprint()
    }

    /// Returns a reference to the identity keypair.
    #[must_use]
    pub fn identity(&self) -> &IdentityKeypair {
        &self.identity
    }

    /// Returns a mutable reference to the ciphertext queue.
    pub fn queue_mut(&mut self) -> &mut CiphertextQueue {
        &mut self.queue
    }

    /// Returns a reference to the ciphertext queue.
    #[must_use]
    pub fn queue(&self) -> &CiphertextQueue {
        &self.queue
    }

    /// Returns a mutable reference to the established session, if any.
    pub fn session_mut(&mut self) -> Option<&mut SecretSession> {
        self.session.as_mut()
    }

    /// Creates an invite from the held identity.
    ///
    /// # Errors
    /// Returns [`P2pError::Wiped`] after a wipe, plus invite creation errors.
    pub fn create_invite(
        &self,
        now: u64,
        ttl_secs: u64,
        display_name: Option<String>,
        lan_hint: Option<String>,
    ) -> P2pResult<InvitePayload> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        self.identity
            .create_invite(now, ttl_secs, display_name, lan_hint)
    }

    /// Accepts an invite as the invitee, redeeming its nonce once and
    /// establishing the session.
    ///
    /// Returns the response payload to send back to the inviter. Any
    /// previous session is wiped before replacement.
    ///
    /// # Errors
    /// Returns invite validation, nonce reuse, or derivation errors.
    pub fn accept_invite(&mut self, invite: &InvitePayload, now: u64) -> P2pResult<InviteResponse> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        self.used_nonces.redeem_invite(invite, now)?;
        let response = invite.respond(&self.identity, now)?;
        let session =
            SecretSession::derive_from_invite(&self.identity, invite, now, self.ram_only)?;
        self.replace_session(session);
        Ok(response)
    }

    /// Accepts an invite response as the inviter, redeeming the nonce once
    /// and establishing the session.
    ///
    /// `invite_expires_at` is the expiry of the invite this state issued,
    /// used to prune the nonce record later.
    ///
    /// # Errors
    /// Returns nonce reuse or derivation errors.
    pub fn accept_response(
        &mut self,
        response: &InviteResponse,
        invite_expires_at: u64,
    ) -> P2pResult<()> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        self.used_nonces
            .redeem_response(response, invite_expires_at)?;
        let session = SecretSession::derive_from_response(&self.identity, response, self.ram_only)?;
        self.replace_session(session);
        Ok(())
    }

    fn replace_session(&mut self, session: SecretSession) {
        if let Some(mut old) = self.session.take() {
            old.wipe();
        }
        self.session = Some(session);
    }

    /// Checks that persistence is allowed under the current policy.
    ///
    /// # Errors
    /// Returns [`P2pError::RamOnly`] in RAM-only mode and
    /// [`P2pError::Wiped`] after a wipe.
    pub fn ensure_persistence_allowed(&self) -> P2pResult<()> {
        if self.wiped {
            return Err(P2pError::Wiped);
        }
        if self.ram_only {
            return Err(P2pError::RamOnly);
        }
        Ok(())
    }

    /// Emergency wipe of every secret this state owns.
    ///
    /// Zeroizes the identity secret and session keys, clears queued
    /// ciphertext and redeemed nonces, and marks the state unusable.
    /// Outstanding invites should be treated as compromised after a wipe,
    /// because their nonce records are gone. This cannot erase copies held
    /// elsewhere, including anything already written to disk in non-RAM-only
    /// mode; deleting persisted files is a separate coordinator step.
    pub fn emergency_wipe(&mut self) {
        self.identity.wipe();
        if let Some(session) = &mut self.session {
            session.wipe();
        }
        self.session = None;
        self.queue.wipe();
        self.used_nonces.wipe();
        self.wiped = true;
    }
}
