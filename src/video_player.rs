//! Pure-Rust in-app MP4 (H.264 + AAC) video playback engine.
//!
//! Demuxes MP4 via `mp4`, decodes H.264 frames via `ctdozlite-native-video-codec`
//! (`openh264`), decodes AAC audio via `symphonia`, and outputs PCM via `cpal`.
//! Runs completely off the UI thread so `egui` stays responsive.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ctdozlite_native_video_codec::VideoDecoder;
use mp4::{MediaType, Mp4Reader, TrackType};
use std::collections::VecDeque;
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, Decoder as AudioDecoder, DecoderOptions, CODEC_TYPE_AAC};
use symphonia::core::formats::Packet;

/// One decoded RGBA video frame ready for GPU texture upload.
pub struct VideoFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub pts_secs: f64,
    pub seq: u64,
}

/// High-level playback lifecycle state for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerState {
    Loading,
    Playing,
    Paused,
    Ended,
    Unsupported(String),
}

/// Cheap UI-facing snapshot of the player's current state.
#[derive(Debug, Clone)]
pub struct PlaybackSnapshot {
    pub state: PlayerState,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub width: usize,
    pub height: usize,
    pub has_audio: bool,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub looping: bool,
    pub frame_seq: u64,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            state: PlayerState::Loading,
            position_secs: 0.0,
            duration_secs: 0.0,
            width: 0,
            height: 0,
            has_audio: false,
            volume: 1.0,
            muted: false,
            speed: 1.0,
            looping: false,
            frame_seq: 0,
        }
    }
}

enum PlayerCmd {
    Play,
    Pause,
    TogglePlay,
    Seek(f64),
    SetSpeed(f32),
    SetLooping(bool),
    Stop,
}

struct SharedState {
    snapshot: Mutex<PlaybackSnapshot>,
    latest_frame: Mutex<Option<Arc<VideoFrame>>>,
    cmds: Mutex<VecDeque<PlayerCmd>>,
    wake: Condvar,
    volume_bits: AtomicU32,
    muted: AtomicBool,
    audio_playing: AtomicBool,
    stop_flag: AtomicBool,
}

impl SharedState {
    fn new(volume: f32, muted: bool) -> Self {
        Self {
            snapshot: Mutex::new(PlaybackSnapshot {
                volume: volume.clamp(0.0, 1.0),
                muted,
                ..PlaybackSnapshot::default()
            }),
            latest_frame: Mutex::new(None),
            cmds: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
            volume_bits: AtomicU32::new(volume.clamp(0.0, 1.0).to_bits()),
            muted: AtomicBool::new(muted),
            audio_playing: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
        }
    }

    fn push_cmd(&self, cmd: PlayerCmd) {
        if let Ok(mut q) = self.cmds.lock() {
            q.push_back(cmd);
        }
        self.wake.notify_all();
    }
}

/// Handle to a background in-app video playback session. Dropping stops playback cleanly.
pub struct NativeVideoPlayer {
    shared: Arc<SharedState>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl NativeVideoPlayer {
    /// Open `path` and begin decoding + playing on a background worker thread.
    pub fn open(path: PathBuf, initial_volume: f32, initial_muted: bool) -> Self {
        let shared = Arc::new(SharedState::new(initial_volume, initial_muted));
        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("ctdozlite-video-player".to_string())
            .spawn(move || run_player_worker(path, worker_shared))
            .ok();
        Self {
            shared,
            worker: Mutex::new(handle),
        }
    }

    /// Return a cheap copy of current playback state for UI rendering.
    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    /// Return the latest decoded frame if its sequence number is newer than `last_seq`.
    pub fn latest_frame_if_newer(&self, last_seq: u64) -> Option<Arc<VideoFrame>> {
        let guard = self.shared.latest_frame.lock().ok()?;
        let frame = guard.as_ref()?;
        if frame.seq > last_seq {
            Some(Arc::clone(frame))
        } else {
            None
        }
    }

    pub fn play(&self) {
        self.shared.push_cmd(PlayerCmd::Play);
    }

    pub fn pause(&self) {
        self.shared.push_cmd(PlayerCmd::Pause);
    }

    pub fn toggle_play(&self) {
        self.shared.push_cmd(PlayerCmd::TogglePlay);
    }

    pub fn seek(&self, target_secs: f64) {
        self.shared.push_cmd(PlayerCmd::Seek(target_secs.max(0.0)));
    }

    pub fn set_volume(&self, vol: f32) {
        let v = vol.clamp(0.0, 1.0);
        self.shared.volume_bits.store(v.to_bits(), Ordering::Relaxed);
        if let Ok(mut s) = self.shared.snapshot.lock() {
            s.volume = v;
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
        if let Ok(mut s) = self.shared.snapshot.lock() {
            s.muted = muted;
        }
    }

    pub fn set_speed(&self, speed: f32) {
        let clamped = speed.clamp(0.25, 4.0);
        if let Ok(mut s) = self.shared.snapshot.lock() {
            s.speed = clamped;
        }
        self.shared.push_cmd(PlayerCmd::SetSpeed(clamped));
    }

    pub fn set_looping(&self, looping: bool) {
        if let Ok(mut s) = self.shared.snapshot.lock() {
            s.looping = looping;
        }
        self.shared.push_cmd(PlayerCmd::SetLooping(looping));
    }

    pub fn stop(&self) {
        self.shared.stop_flag.store(true, Ordering::Relaxed);
        self.shared.audio_playing.store(false, Ordering::Relaxed);
        self.shared.push_cmd(PlayerCmd::Stop);
        if let Ok(mut w) = self.worker.lock() {
            if let Some(h) = w.take() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for NativeVideoPlayer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Convert MP4 AVCC length-prefixed H.264 NALUs into Annex-B (`00 00 00 01`) bytes.
/// Optionally prepends cached SPS/PPS parameter sets before the first slice.
pub fn avcc_sample_to_annexb(
    sample: &[u8],
    nal_length_size: usize,
    param_sets_annexb: Option<&[u8]>,
) -> Vec<u8> {
    let len_sz = nal_length_size.clamp(1, 4);
    let mut out = Vec::with_capacity(
        sample.len() + param_sets_annexb.map_or(0, |p| p.len()) + 32,
    );
    if let Some(ps) = param_sets_annexb {
        out.extend_from_slice(ps);
    }
    let mut offset = 0usize;
    while offset + len_sz <= sample.len() {
        let mut nal_len = 0usize;
        for b in &sample[offset..offset + len_sz] {
            nal_len = (nal_len << 8) | (*b as usize);
        }
        offset += len_sz;
        if nal_len == 0 || offset + nal_len > sample.len() {
            break;
        }
        let nal = &sample[offset..offset + nal_len];
        offset += nal_len;
        let nal_type = nal[0] & 0x1f;
        if matches!(nal_type, 1 | 5..=12) {
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(nal);
        }
    }
    out
}

/// Build an Annex-B byte buffer from raw SPS and PPS payloads extracted from `avcC`.
pub fn build_param_sets_annexb(sps: &[u8], pps: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(sps.len() + pps.len() + 8);
    if !sps.is_empty() {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(sps);
    }
    if !pps.is_empty() {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(pps);
    }
    out
}

/// Synthesize a 2-byte MPEG-4 AudioSpecificConfig for AAC-LC when `esds` lacks one.
pub fn build_aac_lc_asc(sample_rate: u32, channels: u8) -> [u8; 2] {
    let freq_idx: u8 = match sample_rate {
        96000 => 0,
        88200 => 1,
        64000 => 2,
        48000 => 3,
        44100 => 4,
        32000 => 5,
        24000 => 6,
        22050 => 7,
        16000 => 8,
        12000 => 9,
        11025 => 10,
        8000 => 11,
        7350 => 12,
        _ => 4,
    };
    let audio_obj_type: u8 = 2;
    let ch = channels.clamp(1, 7);
    let b0 = (audio_obj_type << 3) | (freq_idx >> 1);
    let b1 = ((freq_idx & 1) << 7) | (ch << 3);
    [b0, b1]
}

struct AudioOutput {
    _stream: cpal::Stream,
    ring: Arc<Mutex<VecDeque<f32>>>,
    out_rate: u32,
    out_channels: usize,
}

impl AudioOutput {
    fn try_open(shared: &Arc<SharedState>) -> Option<Self> {
        let host = cpal::default_host();
        let device = host.default_output_device()?;
        let default_cfg = device.default_output_config().ok()?;
        let out_rate = default_cfg.sample_rate().0;
        let out_channels = default_cfg.channels() as usize;
        let ring: Arc<Mutex<VecDeque<f32>>> =
            Arc::new(Mutex::new(VecDeque::with_capacity(out_rate as usize * out_channels * 2)));
        let ring_cb = Arc::clone(&ring);
        let shared_cb = Arc::clone(shared);
        let config: cpal::StreamConfig = default_cfg.clone().into();

        let stream = match default_cfg.sample_format() {
            cpal::SampleFormat::F32 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        fill_audio_f32(data, &ring_cb, &shared_cb);
                    },
                    |_| {},
                    None,
                )
                .ok()?,
            cpal::SampleFormat::I16 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        let mut tmp = vec![0.0_f32; data.len()];
                        fill_audio_f32(&mut tmp, &ring_cb, &shared_cb);
                        for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                            *dst = (src.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()?,
            cpal::SampleFormat::U16 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        let mut tmp = vec![0.0_f32; data.len()];
                        fill_audio_f32(&mut tmp, &ring_cb, &shared_cb);
                        for (dst, src) in data.iter_mut().zip(tmp.iter()) {
                            let norm = (src.clamp(-1.0, 1.0) * 0.5 + 0.5) * u16::MAX as f32;
                            *dst = norm as u16;
                        }
                    },
                    |_| {},
                    None,
                )
                .ok()?,
            _ => return None,
        };
        let _ = stream.play();
        Some(Self {
            _stream: stream,
            ring,
            out_rate,
            out_channels,
        })
    }

    fn clear(&self) {
        if let Ok(mut q) = self.ring.lock() {
            q.clear();
        }
    }

    fn buffered_secs(&self) -> f64 {
        let len = self.ring.lock().map(|q| q.len()).unwrap_or(0);
        let denom = (self.out_rate as usize * self.out_channels).max(1) as f64;
        len as f64 / denom
    }

    fn push_interleaved(&self, src: &[f32], src_rate: u32, src_ch: usize, speed: f32) {
        if src.is_empty() || src_ch == 0 || src_rate == 0 {
            return;
        }
        let src_frames = src.len() / src_ch;
        if src_frames == 0 {
            return;
        }
        let step = (src_rate as f64 * f64::from(speed.clamp(0.25, 4.0))) / self.out_rate as f64;
        let out_frames = ((src_frames as f64) / step).ceil().max(1.0) as usize;
        let max_ring_samples = self.out_rate as usize * self.out_channels * 2;
        let Ok(mut q) = self.ring.lock() else {
            return;
        };
        for f in 0..out_frames {
            if q.len() >= max_ring_samples {
                break;
            }
            let pos = f as f64 * step;
            let idx0 = (pos.floor() as usize).min(src_frames - 1);
            let idx1 = (idx0 + 1).min(src_frames - 1);
            let frac = (pos - idx0 as f64) as f32;
            for ch in 0..self.out_channels {
                let s_ch = ch.min(src_ch - 1);
                let v0 = src[idx0 * src_ch + s_ch];
                let v1 = src[idx1 * src_ch + s_ch];
                q.push_back(v0 + (v1 - v0) * frac);
            }
        }
    }
}

fn fill_audio_f32(data: &mut [f32], ring: &Mutex<VecDeque<f32>>, shared: &SharedState) {
    if !shared.audio_playing.load(Ordering::Relaxed) {
        data.fill(0.0);
        return;
    }
    let muted = shared.muted.load(Ordering::Relaxed);
    let vol = if muted {
        0.0
    } else {
        f32::from_bits(shared.volume_bits.load(Ordering::Relaxed)).clamp(0.0, 1.0)
    };
    let Ok(mut q) = ring.lock() else {
        data.fill(0.0);
        return;
    };
    for dst in data.iter_mut() {
        let sample = q.pop_front().unwrap_or(0.0);
        *dst = sample * vol;
    }
}

struct AudioTrackState {
    track_id: u32,
    sample_count: u32,
    timescale: u32,
    next_sample: u32,
    src_rate: u32,
    src_channels: usize,
    decoder: Box<dyn AudioDecoder>,
    output: AudioOutput,
}

impl AudioTrackState {
    fn pump_until(
        &mut self,
        mp4: &mut Mp4Reader<BufReader<File>>,
        target_pts: f64,
        speed: f32,
    ) {
        let lead_secs = 0.25 * f64::from(speed.max(1.0));
        while self.next_sample <= self.sample_count && self.output.buffered_secs() < lead_secs {
            let Ok(Some(sample)) = mp4.read_sample(self.track_id, self.next_sample) else {
                break;
            };
            let pts = sample.start_time as f64 / self.timescale.max(1) as f64;
            self.next_sample += 1;
            if pts + 0.10 < target_pts {
                continue;
            }
            let pkt = Packet::new_from_slice(self.track_id, sample.start_time, sample.duration as u64, &sample.bytes);
            if let Ok(decoded) = self.decoder.decode(&pkt) {
                let spec = *decoded.spec();
                let ch = spec.channels.count().max(1);
                let rate = spec.rate.max(1);
                self.src_rate = rate;
                self.src_channels = ch;
                let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                buf.copy_interleaved_ref(decoded);
                self.output.push_interleaved(buf.samples(), rate, ch, speed);
            }
            if pts > target_pts + lead_secs {
                break;
            }
        }
    }

    fn seek_to(&mut self, mp4: &mut Mp4Reader<BufReader<File>>, target_secs: f64) {
        self.output.clear();
        self.decoder.reset();
        let target_ts = (target_secs.max(0.0) * self.timescale.max(1) as f64) as u64;
        let mut lo = 1u32;
        let mut hi = self.sample_count.max(1);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let ts = mp4
                .read_sample(self.track_id, mid)
                .ok()
                .flatten()
                .map(|s| s.start_time)
                .unwrap_or(u64::MAX);
            if ts < target_ts {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        self.next_sample = lo.saturating_sub(1).max(1);
    }
}

fn try_init_audio(
    mp4: &Mp4Reader<BufReader<File>>,
    shared: &Arc<SharedState>,
) -> Option<AudioTrackState> {
    let audio_track = mp4.tracks().values().find(|t| {
        t.track_type().ok() == Some(TrackType::Audio)
            && t.media_type().ok() == Some(MediaType::AAC)
    })?;
    let track_id = audio_track.track_id();
    let sample_count = audio_track.sample_count();
    let timescale = audio_track.timescale().max(1);
    let src_rate = audio_track
        .sample_freq_index()
        .ok()
        .map(|f| f.freq())
        .unwrap_or(44100);
    let src_channels = audio_track
        .channel_config()
        .ok()
        .map(|c| c as usize)
        .unwrap_or(2)
        .max(1);
    let asc = build_aac_lc_asc(src_rate, src_channels as u8);
    let mut params = CodecParameters::new();
    params
        .for_codec(CODEC_TYPE_AAC)
        .with_sample_rate(src_rate)
        .with_extra_data(asc.to_vec().into_boxed_slice());
    let decoder = symphonia::default::get_codecs()
        .make(&params, &DecoderOptions::default())
        .ok()?;
    let output = AudioOutput::try_open(shared)?;
    Some(AudioTrackState {
        track_id,
        sample_count,
        timescale,
        next_sample: 1,
        src_rate,
        src_channels,
        decoder,
        output,
    })
}

fn find_keyframe_at_or_before(
    mp4: &mut Mp4Reader<BufReader<File>>,
    track_id: u32,
    sample_count: u32,
    timescale: u32,
    target_secs: f64,
) -> u32 {
    if sample_count <= 1 || target_secs <= 0.0 {
        return 1;
    }
    let target_ts = (target_secs * timescale.max(1) as f64) as u64;
    let mut lo = 1u32;
    let mut hi = sample_count;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let ts = mp4
            .read_sample(track_id, mid)
            .ok()
            .flatten()
            .map(|s| s.start_time)
            .unwrap_or(u64::MAX);
        if ts < target_ts {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    let mut cur = lo.min(sample_count);
    while cur > 1 {
        if let Ok(Some(s)) = mp4.read_sample(track_id, cur) {
            if s.is_sync {
                return cur;
            }
        }
        cur -= 1;
    }
    1
}

fn set_unsupported(shared: &SharedState, reason: impl Into<String>) {
    shared.audio_playing.store(false, Ordering::Relaxed);
    if let Ok(mut s) = shared.snapshot.lock() {
        s.state = PlayerState::Unsupported(reason.into());
    }
}

fn run_player_worker(path: PathBuf, shared: Arc<SharedState>) {
    let file = match File::open(&path) {
        Ok(f) => f,
        Err(e) => {
            set_unsupported(&shared, format!("Không mở được tệp video: {e}"));
            return;
        }
    };
    let size = match file.metadata() {
        Ok(m) => m.len(),
        Err(e) => {
            set_unsupported(&shared, format!("Không đọc được kích thước video: {e}"));
            return;
        }
    };
    let mut mp4 = match Mp4Reader::read_header(BufReader::new(file), size) {
        Ok(m) => m,
        Err(e) => {
            set_unsupported(&shared, format!("Định dạng container không hỗ trợ: {e}"));
            return;
        }
    };

    let (video_track_id, video_sample_count, video_timescale, param_sets, nal_len_size, duration_secs) = {
        let Some(vt) = mp4.tracks().values().find(|t| {
            t.track_type().ok() == Some(TrackType::Video)
                && t.media_type().ok() == Some(MediaType::H264)
        }) else {
            set_unsupported(&shared, "Video không dùng chuẩn H.264 — hãy dùng trình phát hệ thống.");
            return;
        };
        let sps = vt.sequence_parameter_set().ok().unwrap_or(&[]);
        let pps = vt.picture_parameter_set().ok().unwrap_or(&[]);
        let ps = build_param_sets_annexb(sps, pps);
        let len_sz = vt
            .trak
            .mdia
            .minf
            .stbl
            .stsd
            .avc1
            .as_ref()
            .map(|a| (a.avcc.length_size_minus_one as usize & 0x03) + 1)
            .unwrap_or(4);
        let dur = mp4.duration().as_secs_f64().max(vt.duration().as_secs_f64());
        (
            vt.track_id(),
            vt.sample_count(),
            vt.timescale().max(1),
            ps,
            len_sz,
            dur,
        )
    };

    if video_sample_count == 0 {
        set_unsupported(&shared, "Video không có khung hình nào.");
        return;
    }

    let mut vdec = match VideoDecoder::new() {
        Ok(d) => d,
        Err(e) => {
            set_unsupported(&shared, format!("Không khởi tạo được bộ giải mã H.264: {e}"));
            return;
        }
    };

    let mut audio = try_init_audio(&mp4, &shared);
    let has_audio = audio.is_some();

    if let Ok(mut s) = shared.snapshot.lock() {
        s.duration_secs = duration_secs;
        s.has_audio = has_audio;
        s.state = PlayerState::Playing;
    }

    let mut is_playing = true;
    let mut is_ended = false;
    let mut speed = 1.0_f32;
    let mut looping = false;
    let mut next_video_sample = 1u32;
    let mut need_param_sets = true;
    let mut frame_seq = 0u64;
    let mut anchor_pts = 0.0_f64;
    let mut anchor_instant = Instant::now();
    let mut current_pos = 0.0_f64;

    shared.audio_playing.store(true, Ordering::Relaxed);

    while !shared.stop_flag.load(Ordering::Relaxed) {
        let mut seek_req: Option<f64> = None;
        if let Ok(mut q) = shared.cmds.lock() {
            while let Some(cmd) = q.pop_front() {
                match cmd {
                    PlayerCmd::Stop => {
                        shared.audio_playing.store(false, Ordering::Relaxed);
                        return;
                    }
                    PlayerCmd::Play => {
                        if is_ended {
                            seek_req = Some(0.0);
                            is_ended = false;
                        }
                        if !is_playing {
                            is_playing = true;
                            anchor_pts = current_pos;
                            anchor_instant = Instant::now();
                            shared.audio_playing.store(true, Ordering::Relaxed);
                            if let Ok(mut s) = shared.snapshot.lock() {
                                s.state = PlayerState::Playing;
                            }
                        }
                    }
                    PlayerCmd::Pause => {
                        if is_playing {
                            current_pos = anchor_pts
                                + anchor_instant.elapsed().as_secs_f64() * f64::from(speed);
                            is_playing = false;
                            shared.audio_playing.store(false, Ordering::Relaxed);
                            if let Ok(mut s) = shared.snapshot.lock() {
                                s.position_secs = current_pos.min(duration_secs);
                                s.state = PlayerState::Paused;
                            }
                        }
                    }
                    PlayerCmd::TogglePlay => {
                        if is_ended {
                            seek_req = Some(0.0);
                            is_ended = false;
                            is_playing = true;
                            shared.audio_playing.store(true, Ordering::Relaxed);
                            if let Ok(mut s) = shared.snapshot.lock() {
                                s.state = PlayerState::Playing;
                            }
                        } else if is_playing {
                            current_pos = anchor_pts
                                + anchor_instant.elapsed().as_secs_f64() * f64::from(speed);
                            is_playing = false;
                            shared.audio_playing.store(false, Ordering::Relaxed);
                            if let Ok(mut s) = shared.snapshot.lock() {
                                s.position_secs = current_pos.min(duration_secs);
                                s.state = PlayerState::Paused;
                            }
                        } else {
                            is_playing = true;
                            anchor_pts = current_pos;
                            anchor_instant = Instant::now();
                            shared.audio_playing.store(true, Ordering::Relaxed);
                            if let Ok(mut s) = shared.snapshot.lock() {
                                s.state = PlayerState::Playing;
                            }
                        }
                    }
                    PlayerCmd::Seek(t) => {
                        seek_req = Some(t.clamp(0.0, duration_secs.max(0.0)));
                    }
                    PlayerCmd::SetSpeed(sp) => {
                        if is_playing {
                            anchor_pts +=
                                anchor_instant.elapsed().as_secs_f64() * f64::from(speed);
                            anchor_instant = Instant::now();
                        }
                        speed = sp;
                        if let Some(ref mut a) = audio {
                            a.output.clear();
                        }
                    }
                    PlayerCmd::SetLooping(lp) => {
                        looping = lp;
                    }
                }
            }
        }

        if let Some(target_secs) = seek_req {
            is_ended = false;
            let key_id = find_keyframe_at_or_before(
                &mut mp4,
                video_track_id,
                video_sample_count,
                video_timescale,
                target_secs,
            );
            let _ = vdec.reset();
            need_param_sets = true;
            next_video_sample = key_id;
            let mut last_decoded: Option<(ctdozlite_native_video_codec::DecodedFrame, f64)> = None;
            while next_video_sample <= video_sample_count {
                let Ok(Some(sample)) = mp4.read_sample(video_track_id, next_video_sample) else {
                    break;
                };
                let pts = (sample.start_time as i64 + i64::from(sample.rendering_offset))
                    .max(0) as f64
                    / video_timescale as f64;
                let ps = if need_param_sets || sample.is_sync {
                    need_param_sets = false;
                    Some(param_sets.as_slice())
                } else {
                    None
                };
                let annexb = avcc_sample_to_annexb(&sample.bytes, nal_len_size, ps);
                next_video_sample += 1;
                if let Ok(Some(df)) = vdec.decode(&annexb) {
                    last_decoded = Some((df, pts));
                }
                if pts >= target_secs && last_decoded.is_some() {
                    break;
                }
            }
            if let Some((df, pts)) = last_decoded {
                frame_seq += 1;
                let w = df.width;
                let h = df.height;
                let vf = Arc::new(VideoFrame {
                    width: w,
                    height: h,
                    rgba: df.rgba,
                    pts_secs: pts,
                    seq: frame_seq,
                });
                if let Ok(mut lf) = shared.latest_frame.lock() {
                    *lf = Some(vf);
                }
                current_pos = pts;
                anchor_pts = pts;
                anchor_instant = Instant::now();
                if let Ok(mut s) = shared.snapshot.lock() {
                    s.width = w;
                    s.height = h;
                    s.position_secs = pts.min(duration_secs);
                    s.frame_seq = frame_seq;
                    s.state = if is_playing {
                        PlayerState::Playing
                    } else {
                        PlayerState::Paused
                    };
                }
            } else {
                current_pos = target_secs;
                anchor_pts = target_secs;
                anchor_instant = Instant::now();
            }
            if let Some(ref mut a) = audio {
                a.seek_to(&mut mp4, current_pos);
            }
            continue;
        }

        if !is_playing {
            if let Ok(q) = shared.cmds.lock() {
                if q.is_empty() && !shared.stop_flag.load(Ordering::Relaxed) {
                    let _ = shared.wake.wait_timeout(q, Duration::from_millis(50));
                }
            }
            continue;
        }

        if next_video_sample > video_sample_count {
            if looping {
                shared.push_cmd(PlayerCmd::Seek(0.0));
                continue;
            }
            is_playing = false;
            is_ended = true;
            current_pos = duration_secs;
            shared.audio_playing.store(false, Ordering::Relaxed);
            if let Ok(mut s) = shared.snapshot.lock() {
                s.position_secs = duration_secs;
                s.state = PlayerState::Ended;
            }
            continue;
        }

        let clock_now = anchor_pts + anchor_instant.elapsed().as_secs_f64() * f64::from(speed);
        if let Some(ref mut a) = audio {
            a.pump_until(&mut mp4, clock_now, speed);
        }

        let sample = match mp4.read_sample(video_track_id, next_video_sample) {
            Ok(Some(s)) => s,
            _ => {
                next_video_sample = video_sample_count + 1;
                continue;
            }
        };
        let pts = (sample.start_time as i64 + i64::from(sample.rendering_offset)).max(0) as f64
            / video_timescale as f64;
        let ps = if need_param_sets || sample.is_sync {
            need_param_sets = false;
            Some(param_sets.as_slice())
        } else {
            None
        };
        let annexb = avcc_sample_to_annexb(&sample.bytes, nal_len_size, ps);
        next_video_sample += 1;

        let decoded = match vdec.decode(&annexb) {
            Ok(Some(df)) => df,
            Ok(None) => continue,
            Err(_) => continue,
        };

        loop {
            if shared.stop_flag.load(Ordering::Relaxed) {
                return;
            }
            if shared.cmds.lock().map(|q| !q.is_empty()).unwrap_or(false) {
                break;
            }
            let now_pts = anchor_pts + anchor_instant.elapsed().as_secs_f64() * f64::from(speed);
            if let Some(ref mut a) = audio {
                a.pump_until(&mut mp4, now_pts, speed);
            }
            let remaining = (pts - now_pts) / f64::from(speed.max(0.25));
            if remaining <= 0.004 {
                break;
            }
            let wait_ms = (remaining * 1000.0).clamp(1.0, 15.0) as u64;
            if let Ok(q) = shared.cmds.lock() {
                if q.is_empty() {
                    let _ = shared.wake.wait_timeout(q, Duration::from_millis(wait_ms));
                }
            }
        }

        frame_seq += 1;
        current_pos = pts;
        let w = decoded.width;
        let h = decoded.height;
        let vf = Arc::new(VideoFrame {
            width: w,
            height: h,
            rgba: decoded.rgba,
            pts_secs: pts,
            seq: frame_seq,
        });
        if let Ok(mut lf) = shared.latest_frame.lock() {
            *lf = Some(vf);
        }
        if let Ok(mut s) = shared.snapshot.lock() {
            s.width = w;
            s.height = h;
            s.position_secs = pts.min(duration_secs);
            s.frame_seq = frame_seq;
        }
    }
    shared.audio_playing.store(false, Ordering::Relaxed);
}
