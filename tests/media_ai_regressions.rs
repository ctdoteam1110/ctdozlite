//! Regression tests for pure-Rust media WAV codecs, TX audio injection queue, and RX recording.

use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use zalo_rust::media;

static MEDIA_LOCK: Mutex<()> = Mutex::new(());
static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

struct MediaTestGuard<'a> {
    _lock: MutexGuard<'a, ()>,
    dir: PathBuf,
}

impl<'a> MediaTestGuard<'a> {
    fn new(tag: &str) -> Self {
        let lock = MEDIA_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        media::reset_call_audio_buffers();
        media::clear_failed_rx_exports();
        let n = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "ctdozlite_media_reg_{tag}_{}_{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self { _lock: lock, dir }
    }
}

impl Drop for MediaTestGuard<'_> {
    fn drop(&mut self) {
        media::reset_call_audio_buffers();
        media::clear_failed_rx_exports();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn build_test_wav_with_junk(
    format: u16,
    channels: u16,
    sample_rate: u32,
    bits: u16,
    junk_len: usize,
    data: &[u8],
) -> Vec<u8> {
    let block_align = channels * (bits / 8);
    let byte_rate = sample_rate * u32::from(block_align);
    let data_len = data.len() as u32;
    let junk_block = if junk_len > 0 { 8 + junk_len as u32 } else { 0 };
    let riff_len = 4 + 24 + junk_block + 8 + data_len;
    let mut out = Vec::with_capacity(12 + 24 + junk_block as usize + 8 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16_u32.to_le_bytes());
    out.extend_from_slice(&format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    if junk_len > 0 {
        out.extend_from_slice(b"JUNK");
        out.extend_from_slice(&(junk_len as u32).to_le_bytes());
        out.resize(out.len() + junk_len, 0);
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(data);
    out
}

#[test]
fn wav_encode_decode_roundtrip_16k_mono() {
    let src: Vec<f32> = (0..320)
        .map(|i| ((i as f32 / 320.0) * std::f32::consts::TAU).sin() * 0.6)
        .collect();
    let wav_16k = media::encode_pcm_16k_to_wav(&src);
    let dec_16k = media::decode_wav_bytes_to_pcm_16k(&wav_16k).expect("decode 16k mono wav");
    assert_eq!(dec_16k.len(), src.len());
    for (a, b) in src.iter().zip(dec_16k.iter()) {
        assert!((a - b).abs() < 0.002, "sample drift too large: {a} vs {b}");
    }
}

#[test]
fn wav_decode_downmixes_48k_stereo_to_16k_mono() {
    let mut stereo_48k_bytes = Vec::with_capacity(480 * 4);
    for _ in 0..480 {
        let l: i16 = 16_384;
        let r: i16 = 0;
        stereo_48k_bytes.extend_from_slice(&l.to_le_bytes());
        stereo_48k_bytes.extend_from_slice(&r.to_le_bytes());
    }
    let wav_48k = build_test_wav_with_junk(1, 2, 48_000, 16, 0, &stereo_48k_bytes);
    let dec_48k = media::decode_wav_bytes_to_pcm_16k(&wav_48k).expect("decode 48k stereo wav");
    assert_eq!(dec_48k.len(), 160);
    assert!(dec_48k.iter().all(|&s| (s - 0.25).abs() < 0.01));
}

#[test]
fn wav_decode_supports_float32_and_rejects_invalid_bytes() {
    let mut float_bytes = Vec::with_capacity(160 * 4);
    for _ in 0..160 {
        float_bytes.extend_from_slice(&(-0.35_f32).to_le_bytes());
    }
    let wav_f32 = build_test_wav_with_junk(3, 1, 16_000, 32, 0, &float_bytes);
    let dec_f32 = media::decode_wav_bytes_to_pcm_16k(&wav_f32).expect("decode float32 wav");
    assert_eq!(dec_f32.len(), 160);
    assert!(dec_f32.iter().all(|&s| (s + 0.35).abs() < 0.001));
    assert!(media::decode_wav_bytes_to_pcm_16k(b"not a wav").is_err());
}

#[test]
fn decode_wav_reader_skips_junk_and_truncates_at_10min_bound() {
    let samples_610s = 16_000 * 610;
    let mut pcm_bytes = Vec::with_capacity(samples_610s * 2);
    for i in 0..samples_610s {
        let sample: i16 = if i % 2 == 0 { 1000 } else { -1000 };
        pcm_bytes.extend_from_slice(&sample.to_le_bytes());
    }
    let wav = build_test_wav_with_junk(1, 1, 16_000, 16, 64, &pcm_bytes);
    let mut cursor = Cursor::new(wav);
    let decoded = media::decode_wav_reader_to_pcm_16k(&mut cursor).expect("stream decode wav");
    assert_eq!(decoded.len(), 16_000 * 600);
}

#[test]
fn tx_inject_reader_drains_and_compacts_queued_audio() {
    let _g = MediaTestGuard::new("tx-reader");

    media::clear_call_audio_queue();
    assert_eq!(media::call_audio_queue_ms(), 0);

    let mut reader = media::register_tx_inject_reader();
    assert_eq!(media::enqueue_call_audio_pcm(&[0.1_f32; 320]), 320);
    assert_eq!(media::call_audio_queue_ms(), 20);

    let chunk = reader.read_frame(160);
    assert_eq!(chunk.len(), 160);
    assert!(chunk.iter().all(|&s| (s - 0.1).abs() < 1e-6));
    drop(reader);
    assert_eq!(media::call_audio_queue_ms(), 10);

    media::clear_call_audio_queue();
    assert_eq!(media::call_audio_queue_ms(), 0);
}

#[test]
fn rx_audio_tap_snapshots_and_stops_into_valid_wav() {
    let g = MediaTestGuard::new("rx-tap");
    let snap_path = g.dir.join("snap.wav");
    let stop_path = g.dir.join("stop.wav");

    media::start_call_audio_recording();
    media::push_rx_audio_tap_samples(&[0.2_f32; 320]);
    assert_eq!(media::call_audio_recording_status(), (true, 20));

    let snap_info = media::snapshot_call_audio_to_wav(&snap_path, false).expect("snapshot wav");
    assert_eq!(snap_info.duration_ms, 20);
    assert!(snap_path.is_file());
    assert!(std::fs::read(&snap_path).unwrap().starts_with(b"RIFF"));

    let stop_info = media::stop_call_audio_recording_to_wav(&stop_path).expect("stop wav");
    assert_eq!(stop_info.duration_ms, 20);
    assert!(!media::call_audio_recording_status().0);
    let decoded = media::decode_wav_bytes_to_pcm_16k(&std::fs::read(&stop_path).unwrap()).unwrap();
    assert_eq!(decoded.len(), 320);
}

#[test]
fn enqueue_call_audio_pcm_for_call_rejects_wrong_owner_and_accepts_current_owner() {
    let _g = MediaTestGuard::new("tx-owner");
    media::set_active_media_call_owner(Some(501), 1);

    let err = media::enqueue_call_audio_pcm_for_call(999, &[0.2_f32; 160]).unwrap_err();
    assert!(err.to_string().contains("999"));
    assert_eq!(media::call_audio_queue_ms(), 0);

    let ok_samples = media::enqueue_call_audio_pcm_for_call(501, &[0.2_f32; 320]).unwrap();
    assert_eq!(ok_samples, 320);
    assert_eq!(media::call_audio_queue_ms(), 20);
}

#[test]
fn reset_call_audio_buffers_if_owner_ignores_stale_generation() {
    let _g = MediaTestGuard::new("gen-fence");
    media::set_active_media_call_owner(Some(601), 1);
    assert_eq!(
        media::enqueue_call_audio_pcm_for_call(601, &[0.3_f32; 160]).unwrap(),
        160
    );

    media::set_active_media_call_owner(Some(601), 2);
    assert_eq!(
        media::enqueue_call_audio_pcm_for_call(601, &[0.4_f32; 320]).unwrap(),
        320
    );

    media::reset_call_audio_buffers_if_owner(601, 1);
    assert_eq!(media::call_audio_queue_ms(), 20);

    media::reset_call_audio_buffers_if_owner(601, 2);
    assert_eq!(media::call_audio_queue_ms(), 0);
}

#[test]
fn rx_failed_export_survives_call_teardown_and_succeeds_on_retry() {
    let g = MediaTestGuard::new("rx-retry");
    let ro_stub = g.dir.join("ro_stub.wav");
    std::fs::write(&ro_stub, b"").unwrap();
    let mut ro_file = std::fs::File::open(&ro_stub).unwrap();

    media::set_active_media_call_owner(Some(701), 10);
    media::start_call_audio_recording();
    media::push_rx_audio_tap_samples(&[0.25_f32; 480]);

    let fail = media::write_call_audio_recording_to_file_for_call(
        Some(701),
        &mut ro_file,
        &ro_stub,
        true,
        true,
    );
    assert!(fail.is_err());

    media::reset_call_audio_buffers_if_owner(701, 10);
    media::set_active_media_call_owner(Some(702), 11);
    media::start_call_audio_recording();
    media::push_rx_audio_tap_samples(&[0.1_f32; 160]);

    let retry_path = g.dir.join("retry_701.wav");
    let mut retry_file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&retry_path)
        .unwrap();
    let retry_info = media::write_call_audio_recording_to_file_for_call(
        Some(701),
        &mut retry_file,
        &retry_path,
        true,
        true,
    )
    .expect("retry export for torn-down call 701");
    assert_eq!(retry_info.duration_ms, 30);

    let decoded_701 =
        media::decode_wav_bytes_to_pcm_16k(&std::fs::read(&retry_path).unwrap()).unwrap();
    assert_eq!(decoded_701.len(), 480);

    let call_702_path = g.dir.join("call_702.wav");
    let mut call_702_file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&call_702_path)
        .unwrap();
    let call_702_info = media::write_call_audio_recording_to_file_for_call(
        Some(702),
        &mut call_702_file,
        &call_702_path,
        true,
        true,
    )
    .expect("call 702 live buffer remained isolated");
    assert_eq!(call_702_info.duration_ms, 10);
}
