//! Regression tests for the secret P2P MVP module.
//!
//! The module is included by path so these tests run before the coordinator
//! adds the module declaration to `lib.rs`. After integration the include
//! can be replaced with a crate import without changing the test bodies.

#[allow(dead_code)]
#[path = "../src/p2p_secret.rs"]
mod p2p_secret;

use p2p_secret::{
    connect_lan, decode_envelope_payload, decode_frame, encode_envelope_frame, encode_frame,
    fingerprint_base32_for_public_key, fingerprint_for_public_key, listen_lan, recv_envelope,
    recv_frame, send_envelope, send_frame, CiphertextQueue, FrameDecoder, IdentityKeypair,
    InvitePayload, InviteResponse, P2pError, QueueConfig, ReplayWindow, SecretSession, SecretState,
    UsedInviteNonces, INVITE_PREFIX, MAX_FRAME_PAYLOAD_BYTES,
};

const NOW: u64 = 1_800_000_000;

fn paired_sessions() -> (SecretSession, SecretSession) {
    let alice = IdentityKeypair::generate().expect("alice identity");
    let bob = IdentityKeypair::generate().expect("bob identity");
    let invite = alice
        .create_invite(NOW, 600, Some("Alice".to_string()), None)
        .expect("invite");
    let mut bob_nonces = UsedInviteNonces::new();
    bob_nonces.redeem_invite(&invite, NOW).expect("redeem");
    let response = invite.respond(&bob, NOW).expect("response");
    let mut alice_nonces = UsedInviteNonces::new();
    alice_nonces
        .redeem_response(&response, invite.expires_at)
        .expect("redeem response");
    let alice_session =
        SecretSession::derive_from_response(&alice, &response, false).expect("alice session");
    let bob_session =
        SecretSession::derive_from_invite(&bob, &invite, NOW, false).expect("bob session");
    (alice_session, bob_session)
}

#[test]
fn identity_fingerprint_is_stable_grouped_and_distinct() {
    let alice = IdentityKeypair::from_secret_bytes([7_u8; 32]);
    let same = IdentityKeypair::from_secret_bytes([7_u8; 32]);
    let other = IdentityKeypair::from_secret_bytes([9_u8; 32]);
    assert_eq!(alice.public_key(), same.public_key());
    assert_eq!(alice.fingerprint(), same.fingerprint());
    assert_ne!(alice.fingerprint(), other.fingerprint());
    let fingerprint = alice.fingerprint();
    let groups: Vec<&str> = fingerprint.split(' ').collect();
    assert_eq!(groups.len(), 8);
    assert!(groups.iter().all(|g| g.len() == 4
        && g.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_lowercase())));
    assert_eq!(
        alice.fingerprint(),
        fingerprint_for_public_key(&alice.public_key())
    );
    let base32 = alice.fingerprint_base32();
    assert_eq!(
        base32,
        fingerprint_base32_for_public_key(&alice.public_key())
    );
    let b32_groups: Vec<&str> = base32.split(' ').collect();
    assert_eq!(b32_groups.len(), 6);
    assert!(b32_groups.iter().all(|g| g.len() == 4));
    let debug = format!("{alice:?}");
    assert!(debug.contains("REDACTED"));
}

#[test]
fn invite_qr_roundtrip_is_compact_and_validated() {
    let alice = IdentityKeypair::generate().expect("identity");
    let invite = alice
        .create_invite(
            NOW,
            600,
            Some("Alice".to_string()),
            Some("192.168.1.20:45123".to_string()),
        )
        .expect("invite");
    let encoded = invite.encode_qr().expect("encode");
    assert!(encoded.starts_with(INVITE_PREFIX));
    assert!(
        encoded.len() < 400,
        "invite too long for QR: {}",
        encoded.len()
    );
    let decoded = InvitePayload::decode_qr(&encoded, NOW + 1).expect("decode");
    assert_eq!(decoded, invite);
    assert_eq!(decoded.public_key_bytes().expect("key"), alice.public_key());
    assert_eq!(decoded.fingerprint, alice.fingerprint());
}

#[test]
fn invite_expired_and_tampered_are_rejected() {
    let alice = IdentityKeypair::generate().expect("identity");
    let invite = alice.create_invite(NOW, 60, None, None).expect("invite");
    let encoded = invite.encode_qr().expect("encode");
    assert_eq!(
        InvitePayload::decode_qr(&encoded, NOW + 60).unwrap_err(),
        P2pError::ExpiredInvite
    );
    let mut tampered = invite.clone();
    tampered.fingerprint = IdentityKeypair::generate().expect("other").fingerprint();
    let tampered_encoded = tampered.encode_qr().expect("encode tampered");
    assert!(matches!(
        InvitePayload::decode_qr(&tampered_encoded, NOW),
        Err(P2pError::InvalidInvite(_))
    ));
    assert!(InvitePayload::decode_qr("not-an-invite", NOW).is_err());
    assert!(alice.create_invite(NOW, 0, None, None).is_err());
}

#[test]
fn invite_nonce_is_one_time() {
    let alice = IdentityKeypair::generate().expect("alice");
    let bob = IdentityKeypair::generate().expect("bob");
    let invite = alice.create_invite(NOW, 600, None, None).expect("invite");
    let mut used = UsedInviteNonces::new();
    used.redeem_invite(&invite, NOW).expect("first redeem");
    assert_eq!(
        used.redeem_invite(&invite, NOW).unwrap_err(),
        P2pError::InviteNonceReused
    );
    let response = invite.respond(&bob, NOW).expect("response");
    let encoded = response.encode_qr().expect("encode response");
    let decoded = InviteResponse::decode_qr(&encoded).expect("decode response");
    assert_eq!(decoded, response);
    let mut inviter_used = UsedInviteNonces::new();
    inviter_used
        .redeem_response(&decoded, invite.expires_at)
        .expect("first response redeem");
    assert_eq!(
        inviter_used
            .redeem_response(&decoded, invite.expires_at)
            .unwrap_err(),
        P2pError::InviteNonceReused
    );
    assert_eq!(inviter_used.prune_expired(invite.expires_at), 1);
    assert!(inviter_used.is_empty());
}

#[test]
fn session_encrypts_both_directions_with_distinct_keys() {
    let (mut alice, mut bob) = paired_sessions();
    assert_eq!(alice.session_id(), bob.session_id());
    assert_eq!(alice.remote_public_key(), bob.local_public_key());
    let first = alice.encrypt_at(b"hello bob", NOW).expect("encrypt");
    let second = alice.encrypt_at(b"hello bob", NOW).expect("encrypt again");
    assert_ne!(first.ciphertext, second.ciphertext);
    assert_ne!(first.message_id, second.message_id);
    assert_eq!(first.counter, 1);
    assert_eq!(second.counter, 2);
    let opened = bob.decrypt(&first).expect("bob decrypts");
    assert_eq!(&*opened.plaintext, b"hello bob");
    assert_eq!(opened.counter, 1);
    assert!(alice.decrypt(&second).is_err(), "reflection must fail");
    let reply = bob.encrypt_at(b"hi alice", NOW).expect("reply");
    let opened_reply = alice.decrypt(&reply).expect("alice decrypts reply");
    assert_eq!(&*opened_reply.plaintext, b"hi alice");
    let json = String::from_utf8(first.to_json_bytes().expect("json")).expect("utf8");
    assert!(
        !json.contains("hello bob"),
        "plaintext leaked into envelope"
    );
}

#[test]
fn tampered_envelope_fails_and_does_not_burn_counter() {
    let (mut alice, mut bob) = paired_sessions();
    let envelope = alice.encrypt_at(b"secret text", NOW).expect("encrypt");
    let mut bad_ciphertext = envelope.clone();
    let mut chars: Vec<char> = bad_ciphertext.ciphertext.chars().collect();
    chars[0] = if chars[0] == 'A' { 'B' } else { 'A' };
    bad_ciphertext.ciphertext = chars.into_iter().collect();
    assert_eq!(
        bob.decrypt(&bad_ciphertext).unwrap_err(),
        P2pError::TamperOrWrongKey
    );
    let mut bad_counter = envelope.clone();
    bad_counter.counter += 10;
    assert_eq!(
        bob.decrypt(&bad_counter).unwrap_err(),
        P2pError::TamperOrWrongKey
    );
    let mut bad_time = envelope.clone();
    bad_time.sent_at += 1;
    assert_eq!(
        bob.decrypt(&bad_time).unwrap_err(),
        P2pError::TamperOrWrongKey
    );
    let mut bad_id = envelope.clone();
    bad_id.message_id = "AAAAAAAAAAAAAAAAAAAAAA".to_string();
    assert_eq!(
        bob.decrypt(&bad_id).unwrap_err(),
        P2pError::TamperOrWrongKey
    );
    let opened = bob
        .decrypt(&envelope)
        .expect("legitimate envelope still opens");
    assert_eq!(&*opened.plaintext, b"secret text");
}

#[test]
fn replay_and_too_old_counters_are_rejected() {
    let (mut alice, mut bob) = paired_sessions();
    let mut envelopes = Vec::new();
    for i in 0..140_u64 {
        envelopes.push(
            alice
                .encrypt_at(format!("msg {i}").as_bytes(), NOW)
                .expect("encrypt"),
        );
    }
    bob.decrypt(&envelopes[139]).expect("newest first");
    assert_eq!(bob.decrypt(&envelopes[139]).unwrap_err(), P2pError::Replay);
    bob.decrypt(&envelopes[138])
        .expect("out of order inside window");
    assert_eq!(
        bob.decrypt(&envelopes[0]).unwrap_err(),
        P2pError::CounterTooOld
    );
    let mut window = ReplayWindow::new();
    window.mark(5).expect("mark 5");
    window.mark(3).expect("mark 3 out of order");
    assert_eq!(window.mark(3).unwrap_err(), P2pError::Replay);
    let snapshot = window.snapshot();
    let restored = ReplayWindow::from_snapshot(&snapshot).expect("restore");
    assert_eq!(restored.highest(), Some(5));
    assert_eq!(restored.check(5).unwrap_err(), P2pError::Replay);
}

#[test]
fn wrong_peer_and_low_order_keys_are_rejected() {
    let alice = IdentityKeypair::generate().expect("alice");
    let bob = IdentityKeypair::generate().expect("bob");
    let eve = IdentityKeypair::generate().expect("eve");
    let mut alice_session =
        SecretSession::derive(&alice, &bob.public_key(), b"nonce-context", false)
            .expect("alice session");
    let mut eve_session = SecretSession::derive(&eve, &alice.public_key(), b"nonce-context", false)
        .expect("eve session");
    let envelope = alice_session
        .encrypt_at(b"for bob only", NOW)
        .expect("encrypt");
    assert!(eve_session.decrypt(&envelope).is_err());
    assert!(matches!(
        SecretSession::derive(&alice, &[0_u8; 32], b"ctx", false),
        Err(P2pError::LowOrderPublicKey)
    ));
    assert!(matches!(
        SecretSession::derive(&alice, &alice.public_key(), b"ctx", false),
        Err(P2pError::SamePublicKey)
    ));
    let mut other_context =
        SecretSession::derive(&bob, &alice.public_key(), b"different-context", false)
            .expect("other context session");
    assert_ne!(other_context.session_id(), alice_session.session_id());
    assert!(other_context.decrypt(&envelope).is_err());
}

#[test]
fn frame_codec_handles_partial_coalesced_and_oversize() {
    let frame_a = encode_frame(b"alpha").expect("frame a");
    let frame_b = encode_frame(b"beta").expect("frame b");
    let mut joined = frame_a.clone();
    joined.extend_from_slice(&frame_b);
    let (payload, consumed) = decode_frame(&joined).expect("decode first");
    assert_eq!(payload, b"alpha");
    let (payload_b, _) = decode_frame(&joined[consumed..]).expect("decode second");
    assert_eq!(payload_b, b"beta");
    assert_eq!(
        decode_frame(&frame_a[..3]).unwrap_err(),
        P2pError::FrameTruncated
    );
    let oversize_header = ((MAX_FRAME_PAYLOAD_BYTES as u32) + 1).to_be_bytes();
    assert_eq!(
        decode_frame(&oversize_header).unwrap_err(),
        P2pError::FrameTooLarge
    );
    let mut decoder = FrameDecoder::new();
    let mut payloads = Vec::new();
    for byte in &joined {
        payloads.extend(decoder.push(&[*byte]).expect("push byte"));
    }
    assert_eq!(payloads, vec![b"alpha".to_vec(), b"beta".to_vec()]);
    let mut decoder = FrameDecoder::new();
    assert_eq!(
        decoder.push(&oversize_header).unwrap_err(),
        P2pError::FrameTooLarge
    );
    let (mut alice, mut bob) = paired_sessions();
    let envelope = alice.encrypt_at(b"framed", NOW).expect("encrypt");
    let framed = encode_envelope_frame(&envelope).expect("envelope frame");
    let (payload, _) = decode_frame(&framed).expect("decode envelope frame");
    let decoded = decode_envelope_payload(&payload).expect("decode envelope");
    assert_eq!(decoded, envelope);
    assert_eq!(
        &*bob.decrypt(&decoded).expect("decrypt framed").plaintext,
        b"framed"
    );
}

#[tokio::test]
async fn lan_tcp_roundtrip_over_loopback() {
    let listener = listen_lan("127.0.0.1:0".parse().expect("addr"))
        .await
        .expect("listen");
    let addr = listener.local_addr().expect("local addr");
    let (mut alice, mut bob) = paired_sessions();
    let envelope = alice.encrypt_at(b"over lan", NOW).expect("encrypt");
    let server = tokio::spawn(async move {
        let (mut stream, _peer) = p2p_secret::accept_lan(&listener).await.expect("accept");
        let received = recv_envelope(&mut stream)
            .await
            .expect("recv envelope")
            .expect("envelope present");
        let opened = bob.decrypt(&received).expect("decrypt over lan");
        assert_eq!(&*opened.plaintext, b"over lan");
        send_frame(&mut stream, b"ack").await.expect("send ack");
        let closed = recv_frame(&mut stream).await.expect("recv close");
        assert!(closed.is_none());
    });
    let mut client = connect_lan(addr).await.expect("connect");
    send_envelope(&mut client, &envelope).await.expect("send");
    let ack = recv_frame(&mut client)
        .await
        .expect("recv ack")
        .expect("ack present");
    assert_eq!(ack, b"ack");
    drop(client);
    server.await.expect("server task");
}

#[test]
fn queue_ttl_quota_dedup_and_ack() {
    let (mut alice, _bob) = paired_sessions();
    let config = QueueConfig {
        max_items: 2,
        max_bytes: 1024 * 1024,
        ttl_secs: 60,
        ram_only: false,
    };
    let mut queue = CiphertextQueue::new(config);
    let first = alice.encrypt_at(b"one", NOW).expect("encrypt one");
    let second = alice.encrypt_at(b"two", NOW).expect("encrypt two");
    let third = alice.encrypt_at(b"three", NOW).expect("encrypt three");
    queue
        .enqueue("FP-BOB".to_string(), first.clone(), NOW)
        .expect("enqueue first");
    assert_eq!(
        queue
            .enqueue("FP-BOB".to_string(), first.clone(), NOW)
            .unwrap_err(),
        P2pError::DuplicateQueued
    );
    queue
        .enqueue("FP-BOB".to_string(), second, NOW)
        .expect("enqueue second");
    assert_eq!(
        queue
            .enqueue("FP-BOB".to_string(), third.clone(), NOW)
            .unwrap_err(),
        P2pError::QueueQuotaExceeded
    );
    assert_eq!(queue.ready_for("FP-BOB", NOW, 10).len(), 2);
    assert!(queue.record_attempt(&first.message_id));
    assert!(queue.ack(&first.message_id));
    assert!(!queue.ack(&first.message_id));
    queue
        .enqueue("FP-BOB".to_string(), third, NOW)
        .expect("enqueue after ack");
    assert_eq!(queue.prune_expired(NOW + 61), 2);
    assert!(queue.is_empty());
    assert_eq!(queue.total_bytes(), 0);
}

#[test]
fn queue_byte_quota_and_json_persistence() {
    let (mut alice, _bob) = paired_sessions();
    let envelope = alice.encrypt_at(b"persist me", NOW).expect("encrypt");
    let size = envelope.to_json_bytes().expect("json").len();
    let tight = QueueConfig {
        max_items: 10,
        max_bytes: size - 1,
        ttl_secs: 3600,
        ram_only: false,
    };
    let mut tight_queue = CiphertextQueue::new(tight);
    assert_eq!(
        tight_queue
            .enqueue("FP".to_string(), envelope.clone(), NOW)
            .unwrap_err(),
        P2pError::QueueQuotaExceeded
    );
    let config = QueueConfig {
        ttl_secs: 3600,
        ..QueueConfig::default()
    };
    let mut queue = CiphertextQueue::new(config.clone());
    queue
        .enqueue("FP-BOB".to_string(), envelope.clone(), NOW)
        .expect("enqueue");
    let json = queue.to_json().expect("queue json");
    assert!(!json.contains("persist me"));
    let mut restored = CiphertextQueue::from_json(&json, config, NOW + 10).expect("restore");
    assert_eq!(restored.len(), 1);
    let item = restored.pop_front(NOW + 10).expect("pop restored");
    assert_eq!(item.envelope, envelope);
    let expired = CiphertextQueue::from_json(&json, QueueConfig::default(), NOW + 7200)
        .expect("restore expired");
    assert!(expired.is_empty());
}

#[test]
fn ram_only_blocks_persistence_and_wipe_clears_secrets() {
    let alice_id = IdentityKeypair::generate().expect("alice");
    let bob_id = IdentityKeypair::generate().expect("bob");
    let mut alice = SecretState::new(alice_id, true);
    let mut bob = SecretState::new(bob_id, true);
    assert!(alice.is_ram_only());
    assert_eq!(
        alice.ensure_persistence_allowed().unwrap_err(),
        P2pError::RamOnly
    );
    let invite = alice.create_invite(NOW, 600, None, None).expect("invite");
    let response = bob.accept_invite(&invite, NOW).expect("bob accepts");
    alice
        .accept_response(&response, invite.expires_at)
        .expect("alice accepts");
    assert_eq!(
        alice
            .accept_response(&response, invite.expires_at)
            .unwrap_err(),
        P2pError::InviteNonceReused
    );
    let envelope = alice
        .session_mut()
        .expect("alice session")
        .encrypt_at(b"ram only hello", NOW)
        .expect("encrypt");
    assert_eq!(
        alice
            .session_mut()
            .expect("alice session")
            .replay_snapshot()
            .unwrap_err(),
        P2pError::RamOnly
    );
    let bob_fp = bob.fingerprint();
    alice
        .queue_mut()
        .enqueue(bob_fp, envelope.clone(), NOW)
        .expect("enqueue");
    assert_eq!(alice.queue().to_json().unwrap_err(), P2pError::RamOnly);
    let opened = bob
        .session_mut()
        .expect("bob session")
        .decrypt(&envelope)
        .expect("bob decrypts");
    assert_eq!(&*opened.plaintext, b"ram only hello");
    alice.emergency_wipe();
    assert!(alice.is_wiped());
    assert!(alice.session_mut().is_none());
    assert!(alice.queue().is_empty());
    assert!(alice.create_invite(NOW, 600, None, None).is_err());
    assert!(alice.identity().export_secret().is_err());
}

#[test]
fn wiped_identity_and_session_refuse_use() {
    let mut identity = IdentityKeypair::generate().expect("identity");
    let peer = IdentityKeypair::generate().expect("peer");
    let mut session =
        SecretSession::derive(&identity, &peer.public_key(), b"ctx", false).expect("session");
    session.wipe();
    assert!(session.is_wiped());
    assert_eq!(session.encrypt_at(b"x", NOW).unwrap_err(), P2pError::Wiped);
    identity.wipe();
    assert!(identity.is_wiped());
    assert!(matches!(
        SecretSession::derive(&identity, &peer.public_key(), b"ctx", false),
        Err(P2pError::Wiped)
    ));
    assert!(!identity.fingerprint().is_empty());
}

#[test]
fn queue_file_persistence_and_state_config() {
    let (mut alice, mut bob) = paired_sessions();
    let envelope = alice.encrypt(b"file queue").expect("encrypt now");
    let mut queue = CiphertextQueue::new(QueueConfig::default());
    assert!(!queue.is_ram_only());
    assert_eq!(queue.config().max_items, 1000);
    queue
        .enqueue("FP-BOB".to_string(), envelope.clone(), NOW)
        .expect("enqueue");
    assert_eq!(
        queue.peek(NOW).expect("peek").envelope.message_id,
        envelope.message_id
    );
    let path = std::env::temp_dir().join(format!(
        "ctdozlite-p2p-queue-test-{}.json",
        std::process::id()
    ));
    queue.save_to_path(&path).expect("save queue");
    let mut loaded =
        CiphertextQueue::load_from_path(&path, QueueConfig::default(), NOW).expect("load queue");
    assert_eq!(loaded.len(), 1);
    let item = loaded.pop_front(NOW).expect("pop loaded");
    assert_eq!(
        &*bob
            .decrypt(&item.envelope)
            .expect("decrypt loaded")
            .plaintext,
        b"file queue"
    );
    let _ = std::fs::remove_file(&path);
    let identity = IdentityKeypair::generate().expect("identity");
    let state = SecretState::with_queue_config(identity, false, QueueConfig::default());
    assert!(!state.is_ram_only());
    state
        .ensure_persistence_allowed()
        .expect("persistence allowed");
    let snapshot = bob.replay_snapshot().expect("replay snapshot");
    bob.restore_replay(&snapshot).expect("restore replay");
    assert_eq!(bob.decrypt(&envelope).unwrap_err(), P2pError::Replay);
}
