//! High-ratio Zstd memory compression and bounded caches for long-running sessions.
//!
//! Keeps idle RAM flat over multi-day uptime by compressing cold text/JSON payloads with a
//! pre-seeded Zstd dictionary, capping in-memory cache entry/byte budgets, and trimming
//! inactive thread message windows back to SQLite-backed paging.

use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::io::Read;
use std::sync::LazyLock;

/// Default Zstd compression level for cold in-memory text and JSON blobs.
pub const DEFAULT_ZSTD_LEVEL: i32 = 9;

/// Default maximum decompressed payload size (8 MiB) to guard against compression bombs.
pub const MAX_DECOMPRESSED_BYTES: usize = 8 * 1024 * 1024;

/// Minimum raw byte length before attempting Zstd compression.
const MIN_COMPRESS_LEN: usize = 64;

/// Static raw-content Zstd dictionary seeded with frequent Zalo protocol JSON keys,
/// CDN URL fragments, and Vietnamese document/chat terms to boost short-payload ratios.
const ZALO_TEXT_DICT: &[u8] = concat!(
    r#"{"msgId":"","cliMsgId":"","uidFrom":"","idTo":"","msgType":"webchat","ts":"",""#,
    r#""content":"","params":"","dName":"","status":0,"actionId":"","globalMsgId":"","#,
    r#""link_url":"https://","link_title":"","link_desc":"","link_thumb":"https://","#,
    r#""link_src":"","photo_original_url":"https://","oa_card":{"title":"","desc":"","#,
    r#""reply_to_id":"","reply_to_sender":"","reply_to_text":"","vanished":true,"#,
    r#""is_starred":true,"is_pinned":true,"sendBubbleMessage","chat.photo","chat.sticker","#,
    r#""chat.recommended","chat.voice","chat.video.msg","chat.ecard","chat.undo","#,
    r#""share.file","https://f",".zdn.vn/","https://s120-ava-talk.zadn.vn/","https://b-f"#,
    r#"","width":,"height":,"fileSize":,"duration":,"checksum":"","href":"","thumb":"","#,
    "Người dùng Zalo Tin nhắn đã thu hồi Hình ảnh Tệp đính kèm Đường dẫn ",
    "không được trong của các với cho này như một người thời gian tài liệu "
)
.as_bytes();
static ENCODER_DICT: LazyLock<zstd::dict::EncoderDictionary<'static>> =
    LazyLock::new(|| zstd::dict::EncoderDictionary::copy(ZALO_TEXT_DICT, DEFAULT_ZSTD_LEVEL));

static DECODER_DICT: LazyLock<zstd::dict::DecoderDictionary<'static>> =
    LazyLock::new(|| zstd::dict::DecoderDictionary::copy(ZALO_TEXT_DICT));

/// Compress `data` using the pre-seeded Zstd dictionary at [`DEFAULT_ZSTD_LEVEL`].
pub fn compress_zstd_dict(data: &[u8]) -> Option<Vec<u8>> {
    let mut enc =
        zstd::stream::Encoder::with_prepared_dictionary(Vec::new(), &ENCODER_DICT).ok()?;
    std::io::Write::write_all(&mut enc, data).ok()?;
    enc.finish().ok()
}

/// Decompress dictionary-encoded Zstd bytes, failing closed if output exceeds `max_out`.
pub fn decompress_zstd_dict(data: &[u8], max_out: usize) -> Option<Vec<u8>> {
    let dec = zstd::stream::Decoder::with_prepared_dictionary(data, &DECODER_DICT).ok()?;
    let limit = (max_out as u64).saturating_add(1);
    let mut out = Vec::new();
    dec.take(limit).read_to_end(&mut out).ok()?;
    if out.len() > max_out {
        return None;
    }
    Some(out)
}

/// Compress `data` with standard Zstd (no external dictionary) at `level`.
pub fn compress_zstd(data: &[u8], level: i32) -> Option<Vec<u8>> {
    zstd::stream::encode_all(data, level).ok()
}

/// Decompress standard Zstd bytes, failing closed if output exceeds `max_out`.
pub fn decompress_zstd(data: &[u8], max_out: usize) -> Option<Vec<u8>> {
    let dec = zstd::stream::Decoder::new(data).ok()?;
    let limit = (max_out as u64).saturating_add(1);
    let mut out = Vec::new();
    dec.take(limit).read_to_end(&mut out).ok()?;
    if out.len() > max_out {
        return None;
    }
    Some(out)
}

/// Compact UTF-8 string storage that transparently Zstd-compresses payloads `>= 64` bytes
/// whenever compression reduces heap footprint.
#[derive(Clone, Debug)]
pub enum CompactText {
    Plain(Box<[u8]>),
    ZstdDict { raw_len: usize, bytes: Box<[u8]> },
}

impl CompactText {
    /// Store `text` in its most compact heap representation.
    pub fn from_str(text: &str) -> Self {
        let raw = text.as_bytes();
        if raw.len() >= MIN_COMPRESS_LEN {
            if let Some(compressed) = compress_zstd_dict(raw) {
                if compressed.len() < raw.len() {
                    return Self::ZstdDict {
                        raw_len: raw.len(),
                        bytes: compressed.into_boxed_slice(),
                    };
                }
            }
        }
        Self::Plain(raw.to_vec().into_boxed_slice())
    }

    /// Reconstruct the original UTF-8 text on demand.
    pub fn decompress(&self) -> Option<String> {
        match self {
            Self::Plain(bytes) => String::from_utf8(bytes.to_vec()).ok(),
            Self::ZstdDict { raw_len, bytes } => {
                let cap = (*raw_len).min(MAX_DECOMPRESSED_BYTES);
                let out = decompress_zstd_dict(bytes, cap)?;
                String::from_utf8(out).ok()
            }
        }
    }

    /// Bytes currently occupied on the heap by this entry.
    pub fn heap_bytes(&self) -> usize {
        match self {
            Self::Plain(bytes) => bytes.len(),
            Self::ZstdDict { bytes, .. } => bytes.len(),
        }
    }

    /// Uncompressed UTF-8 byte length of the stored text.
    pub fn raw_len(&self) -> usize {
        match self {
            Self::Plain(bytes) => bytes.len(),
            Self::ZstdDict { raw_len, .. } => *raw_len,
        }
    }

    /// Returns `true` when this entry is stored in Zstd-compressed form.
    pub fn is_compressed(&self) -> bool {
        matches!(self, Self::ZstdDict { .. })
    }
}

/// Insertion-ordered bounded key-value cache enforcing both entry count and byte limits.
#[derive(Debug)]
pub struct BoundedCache<K, V> {
    max_entries: usize,
    max_bytes: usize,
    used_bytes: usize,
    entries: HashMap<K, (V, usize)>,
    order: VecDeque<K>,
}

impl<K: Eq + Hash + Clone, V> BoundedCache<K, V> {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            max_bytes: max_bytes.max(1),
            used_bytes: 0,
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    /// Insert or replace `key`, evicting oldest entries until entry and byte budgets hold.
    /// Returns the number of evicted entries.
    pub fn insert(&mut self, key: K, value: V, bytes: usize) -> usize {
        self.insert_returning_evicted(key, value, bytes).len()
    }

    /// Insert or replace `key`, evicting oldest entries until entry and byte budgets hold,
    /// and return the evicted keys so callers can invalidate dependent caches.
    pub fn insert_returning_evicted(&mut self, key: K, value: V, bytes: usize) -> Vec<K> {
        self.remove(&key);
        self.used_bytes = self.used_bytes.saturating_add(bytes);
        self.entries.insert(key.clone(), (value, bytes));
        self.order.push_back(key);

        let mut evicted = Vec::new();
        while self.entries.len() > self.max_entries
            || (self.used_bytes > self.max_bytes && self.entries.len() > 1)
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, sz)) = self.entries.remove(&oldest) {
                self.used_bytes = self.used_bytes.saturating_sub(sz);
                evicted.push(oldest);
            }
        }
        self.maybe_shrink();
        evicted
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(v, _)| v)
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.keys()
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.entries.contains_key(key)
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (val, sz) = self.entries.remove(key)?;
        self.used_bytes = self.used_bytes.saturating_sub(sz);
        self.order.retain(|k| k != key);
        Some(val)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.entries.shrink_to_fit();
        self.order.clear();
        self.order.shrink_to_fit();
        self.used_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    fn maybe_shrink(&mut self) {
        if self.entries.capacity() > 64 && self.entries.capacity() > self.entries.len() * 4 {
            self.entries.shrink_to_fit();
            self.order.shrink_to_fit();
        }
    }
}

/// Zstd-compressed bounded text cache for document previews and cold text blobs in GUI RAM.
#[derive(Debug)]
pub struct CompressedTextCache {
    inner: BoundedCache<String, CompactText>,
}

impl CompressedTextCache {
    pub fn new(max_entries: usize, max_compressed_bytes: usize) -> Self {
        Self {
            inner: BoundedCache::new(max_entries, max_compressed_bytes),
        }
    }

    pub fn insert(&mut self, key: String, text: &str) {
        let compact = CompactText::from_str(text);
        let bytes = key.len().saturating_add(compact.heap_bytes());
        self.inner.insert(key, compact, bytes);
    }

    pub fn get_text(&self, key: &str) -> Option<String> {
        self.inner
            .entries
            .get(key)
            .and_then(|(blob, _)| blob.decompress())
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.inner.entries.contains_key(key)
    }

    pub fn remove(&mut self, key: &str) -> bool {
        if let Some((_, sz)) = self.inner.entries.remove(key) {
            self.inner.used_bytes = self.inner.used_bytes.saturating_sub(sz);
            self.inner.order.retain(|k| k != key);
            true
        } else {
            false
        }
    }

    pub fn clear(&mut self) {
        self.inner.clear();
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    pub fn used_bytes(&self) -> usize {
        self.inner.used_bytes()
    }
}

/// Trim inactive threads to at most `max_inactive_msgs` newest messages in RAM and shrink
/// their backing vectors. Returns the IDs of trimmed threads so callers can clear
/// `history_reached_start` and reload older pages from SQLite on demand.
pub fn trim_inactive_threads(
    threads: &mut [crate::chat::Thread],
    active_thread_id: Option<&str>,
    max_inactive_msgs: usize,
) -> Vec<String> {
    let mut trimmed_ids = Vec::new();
    for thread in threads.iter_mut() {
        if active_thread_id == Some(thread.id.as_str()) {
            continue;
        }
        if thread.messages.len() > max_inactive_msgs {
            let drop_count = thread.messages.len() - max_inactive_msgs;
            thread.messages.drain(..drop_count);
            thread.messages.shrink_to_fit();
            trimmed_ids.push(thread.id.clone());
        } else if thread.messages.capacity() > max_inactive_msgs.saturating_mul(2).max(64) {
            thread.messages.shrink_to_fit();
        }
    }
    trimmed_ids
}

/// Cap an arbitrary `HashMap` to `max_entries` (keeping `keep_key` when present) and release
/// excess bucket capacity back to the allocator.
pub fn cap_hash_map<K: Eq + Hash + Clone, V>(
    map: &mut HashMap<K, V>,
    max_entries: usize,
    keep_key: Option<&K>,
) -> usize {
    if map.len() <= max_entries {
        return 0;
    }
    let to_remove = map.len() - max_entries;
    let victims: Vec<K> = map
        .keys()
        .filter(|k| keep_key != Some(*k))
        .take(to_remove)
        .cloned()
        .collect();
    let removed = victims.len();
    for k in victims {
        map.remove(&k);
    }
    map.shrink_to_fit();
    removed
}

/// Cap a `HashSet` to `max_entries` by clearing half when above budget and shrinking capacity.
pub fn cap_hash_set<K: Eq + Hash + Clone>(set: &mut HashSet<K>, max_entries: usize) -> usize {
    if set.len() <= max_entries {
        return 0;
    }
    let to_remove = set.len() - (max_entries / 2).max(1);
    let victims: Vec<K> = set.iter().take(to_remove).cloned().collect();
    let removed = victims.len();
    for k in victims {
        set.remove(&k);
    }
    set.shrink_to_fit();
    removed
}

/// Deterministic FIFO-bounded set of string IDs (`VecDeque` + `HashSet`) so memory compaction
/// and steady-state inserts evict only the oldest entries instead of random hash buckets or
/// wiping the entire set (#433).
#[derive(Debug, Clone)]
pub struct BoundedIdSet {
    max_entries: usize,
    set: HashSet<String>,
    order: VecDeque<String>,
}

impl BoundedIdSet {
    /// Create a bounded ID set holding at most `max_entries.max(1)` entries.
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            set: HashSet::new(),
            order: VecDeque::new(),
        }
    }

    /// Insert `id`. Returns `true` if `id` was not already present, evicting the oldest entry
    /// when inserting would exceed `max_entries`.
    pub fn insert(&mut self, id: String) -> bool {
        if !self.set.insert(id.clone()) {
            return false;
        }
        self.order.push_back(id);
        while self.set.len() > self.max_entries {
            if let Some(oldest) = self.order.pop_front() {
                self.set.remove(&oldest);
            } else {
                break;
            }
        }
        true
    }

    /// Returns `true` if `id` is currently tracked.
    pub fn contains(&self, id: &str) -> bool {
        self.set.contains(id)
    }

    /// Number of tracked IDs.
    pub fn len(&self) -> usize {
        self.set.len()
    }

    /// Returns `true` when no IDs are tracked.
    pub fn is_empty(&self) -> bool {
        self.set.is_empty()
    }

    /// Deterministically evict oldest entries until at most `max_entries` newest IDs remain.
    /// Returns the number of evicted entries.
    pub fn trim_to(&mut self, max_entries: usize) -> usize {
        let mut removed = 0usize;
        while self.set.len() > max_entries {
            if let Some(oldest) = self.order.pop_front() {
                if self.set.remove(&oldest) {
                    removed += 1;
                }
            } else {
                break;
            }
        }
        if self.set.capacity() > 64 && self.set.capacity() > self.set.len() * 4 {
            self.set.shrink_to_fit();
            self.order.shrink_to_fit();
        }
        removed
    }

    /// Clear all tracked IDs (intended only for account switch / logout / local wipe).
    pub fn clear(&mut self) {
        self.set.clear();
        self.set.shrink_to_fit();
        self.order.clear();
        self.order.shrink_to_fit();
    }
}

/// Decide whether `msg_id` should trigger a new notification, suppressing any message at or
/// behind `last_read_msg_id` and deduplicating via `notified` (#433).
pub fn should_notify_message_id(
    msg_id: &str,
    last_read_msg_id: Option<&str>,
    notified: &mut BoundedIdSet,
) -> bool {
    if msg_id.is_empty() {
        return false;
    }
    if let Some(seen) = last_read_msg_id.filter(|s| !s.is_empty()) {
        if matches!(
            crate::unread::compare_ids(msg_id, seen),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) {
            return false;
        }
    }
    notified.insert(msg_id.to_string())
}

/// Make the allocator return freed worker-thread buffers to the OS. Call once at startup,
/// before any thread is spawned.
///
/// By default glibc creates up to eight arenas per core and raises its `mmap`/trim thresholds
/// after large frees, so decoded images stay resident at the top of idle arenas, which
/// `malloc_trim` never releases. Setting the thresholds explicitly keeps them fixed.
pub fn configure_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        const MAX_ARENAS: libc::c_int = 2;
        const RELEASE_THRESHOLD_BYTES: libc::c_int = 128 * 1024;
        // SAFETY: `mallopt` only updates allocator tunables and takes no pointers.
        unsafe {
            libc::mallopt(libc::M_ARENA_MAX, MAX_ARENAS);
            libc::mallopt(libc::M_MMAP_THRESHOLD, RELEASE_THRESHOLD_BYTES);
            libc::mallopt(libc::M_TRIM_THRESHOLD, RELEASE_THRESHOLD_BYTES);
        }
    }
}

/// Default abnormal `PrivateUsage` growth threshold while parked in tray (64 MiB).
pub const DEFAULT_PARKED_GROWTH_THRESHOLD_BYTES: u64 = 64 * 1024 * 1024;

/// Default minimum interval between parked memory samples (30 seconds).
pub const DEFAULT_PARKED_SAMPLE_INTERVAL_SECS: u64 = 30;

/// Default cooldown between abnormal parked-growth warnings and fallback trims (5 minutes).
pub const DEFAULT_PARKED_ALERT_COOLDOWN_SECS: u64 = 300;

/// Optional environment override for [`ParkedMemoryConfig::growth_threshold_bytes`] in MiB.
pub const ENV_PARKED_GROWTH_MB: &str = "CTDOZLITE_PARKED_MEM_GROWTH_MB";

/// Optional environment override for [`ParkedMemoryConfig::sample_interval_secs`] in seconds.
pub const ENV_PARKED_SAMPLE_SECS: &str = "CTDOZLITE_PARKED_MEM_SAMPLE_SECS";

/// Optional environment override for [`ParkedMemoryConfig::alert_cooldown_secs`] in seconds.
pub const ENV_PARKED_COOLDOWN_SECS: &str = "CTDOZLITE_PARKED_MEM_COOLDOWN_SECS";

/// Configuration for detecting abnormal private memory growth while parked in the system tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParkedMemoryConfig {
    pub growth_threshold_bytes: u64,
    pub sample_interval_secs: u64,
    pub alert_cooldown_secs: u64,
}

impl Default for ParkedMemoryConfig {
    fn default() -> Self {
        Self {
            growth_threshold_bytes: DEFAULT_PARKED_GROWTH_THRESHOLD_BYTES,
            sample_interval_secs: DEFAULT_PARKED_SAMPLE_INTERVAL_SECS,
            alert_cooldown_secs: DEFAULT_PARKED_ALERT_COOLDOWN_SECS,
        }
    }
}

impl ParkedMemoryConfig {
    /// Load configuration from process environment variables, falling back to defaults on
    /// missing, non-numeric, or zero values.
    pub fn from_env() -> Self {
        Self::from_env_lookup(|key| std::env::var(key).ok())
    }

    /// Pure parser for environment overrides so tests can exercise config parsing without
    /// mutating process-global environment variables.
    pub fn from_env_lookup<F>(lookup: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let mut cfg = Self::default();
        if let Some(mb) = parse_positive_u64(lookup(ENV_PARKED_GROWTH_MB)) {
            cfg.growth_threshold_bytes = mb.saturating_mul(1024 * 1024);
        }
        if let Some(secs) = parse_positive_u64(lookup(ENV_PARKED_SAMPLE_SECS)) {
            cfg.sample_interval_secs = secs;
        }
        if let Some(secs) = parse_positive_u64(lookup(ENV_PARKED_COOLDOWN_SECS)) {
            cfg.alert_cooldown_secs = secs;
        }
        cfg
    }
}

fn parse_positive_u64(raw: Option<String>) -> Option<u64> {
    raw.and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
}

/// Diagnostic payload emitted when private memory exceeds the parked growth budget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParkedMemoryAlert {
    pub baseline_bytes: u64,
    pub current_bytes: u64,
    pub growth_bytes: u64,
    pub threshold_bytes: u64,
    pub alert_count: u32,
}

/// Result of evaluating a parked process memory sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParkedMemoryCheck {
    /// Monitor is not parked, sampling interval has not elapsed, or the OS counter is unavailable.
    Skipped,
    /// Sampled memory is within budget (or an abnormal-growth alert is currently in cooldown).
    Normal {
        baseline_bytes: u64,
        current_bytes: u64,
        growth_bytes: u64,
    },
    /// Private memory grew at or above the threshold while parked; warning logged and caller
    /// should run fallback cache/texture cleanup followed by `trim_process_memory(true)`.
    AbnormalGrowth(ParkedMemoryAlert),
}

impl ParkedMemoryCheck {
    /// Returns `true` when callers should run fallback cache/texture cleanup and process trim.
    pub fn needs_fallback(&self) -> bool {
        matches!(self, Self::AbnormalGrowth(_))
    }
}

/// Format an English diagnostic warning line for an abnormal parked-memory alert.
pub fn format_parked_growth_warning(alert: ParkedMemoryAlert) -> String {
    let to_mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
    format!(
        "[mem_compact] abnormal parked PrivateUsage growth detected (#{}): baseline={:.1} MiB current={:.1} MiB delta=+{:.1} MiB (threshold={:.1} MiB); triggering fallback trim",
        alert.alert_count,
        to_mib(alert.baseline_bytes),
        to_mib(alert.current_bytes),
        to_mib(alert.growth_bytes),
        to_mib(alert.threshold_bytes),
    )
}

/// Tracks process private memory baseline while parked in the tray, detects abnormal growth,
/// emits rate-limited diagnostic warnings, and signals callers to run fallback cleanup and trim.
#[derive(Clone, Debug)]
pub struct ParkedMemoryMonitor {
    config: ParkedMemoryConfig,
    parked: bool,
    origin: std::time::Instant,
    baseline_bytes: Option<u64>,
    last_sample_secs: Option<u64>,
    last_alert_secs: Option<u64>,
    alert_count: u32,
}

impl Default for ParkedMemoryMonitor {
    fn default() -> Self {
        Self::new(ParkedMemoryConfig::default())
    }
}

impl ParkedMemoryMonitor {
    /// Create a monitor with an explicit [`ParkedMemoryConfig`].
    pub fn new(mut config: ParkedMemoryConfig) -> Self {
        config.growth_threshold_bytes = config.growth_threshold_bytes.max(1);
        Self {
            config,
            parked: false,
            origin: crate::clock::monotonic_now(),
            baseline_bytes: None,
            last_sample_secs: None,
            last_alert_secs: None,
            alert_count: 0,
        }
    }

    /// Create a monitor configured from environment variables with safe defaults.
    pub fn from_env() -> Self {
        Self::new(ParkedMemoryConfig::from_env())
    }

    pub fn is_parked(&self) -> bool {
        self.parked
    }

    pub fn baseline_bytes(&self) -> Option<u64> {
        self.baseline_bytes
    }

    pub fn alert_count(&self) -> u32 {
        self.alert_count
    }

    pub fn config(&self) -> ParkedMemoryConfig {
        self.config
    }

    /// Mark the window as parked in the tray and capture the initial `PrivateUsage` baseline.
    /// Idempotent while already parked so repeated calls do not erase the baseline.
    pub fn on_park(&mut self) {
        if self.parked {
            return;
        }
        let now_secs = self.elapsed_secs();
        self.record_park(query_process_private_bytes(), now_secs);
    }

    /// Clear parked-tracking state when the window is restored from the tray.
    pub fn on_unpark(&mut self) {
        self.record_unpark();
    }

    /// Poll process private memory while parked (rate-limited by `sample_interval_secs`).
    /// On abnormal growth, logs a diagnostic warning and returns
    /// [`ParkedMemoryCheck::AbnormalGrowth`] so the caller can free caches/textures and run a
    /// single `trim_process_memory(true)` afterwards.
    pub fn check_while_parked(&mut self) -> ParkedMemoryCheck {
        let now_secs = self.elapsed_secs();
        if !self.should_sample_at(now_secs) {
            return ParkedMemoryCheck::Skipped;
        }
        let outcome = self.evaluate_sample(query_process_private_bytes(), now_secs);
        if let ParkedMemoryCheck::AbnormalGrowth(alert) = outcome {
            let msg = format_parked_growth_warning(alert);
            crate::logger::log_sync(&msg);
            crate::logger::log_error("mem_compact::parked_growth", &msg);
            eprintln!("{msg}");
        }
        outcome
    }

    /// Convenience entrypoint for tick loops: syncs parked state and polls when `is_parked`.
    pub fn tick_parked(&mut self, is_parked: bool) -> ParkedMemoryCheck {
        if is_parked {
            self.on_park();
            self.check_while_parked()
        } else {
            self.on_unpark();
            ParkedMemoryCheck::Skipped
        }
    }

    /// Pure state transition for entering the parked state with an explicit baseline and clock.
    pub fn record_park(&mut self, baseline_bytes: Option<u64>, now_secs: u64) {
        if self.parked {
            return;
        }
        self.parked = true;
        self.baseline_bytes = baseline_bytes;
        self.last_sample_secs = Some(now_secs);
        self.last_alert_secs = None;
        self.alert_count = 0;
    }

    /// Pure state transition for leaving the parked state.
    pub fn record_unpark(&mut self) {
        self.parked = false;
        self.baseline_bytes = None;
        self.last_sample_secs = None;
        self.last_alert_secs = None;
        self.alert_count = 0;
    }

    /// Returns `true` when parked and enough monotonic time has elapsed for the next OS query.
    pub fn should_sample_at(&self, now_secs: u64) -> bool {
        if !self.parked {
            return false;
        }
        self.last_sample_secs
            .is_none_or(|prev| now_secs.saturating_sub(prev) >= self.config.sample_interval_secs)
    }

    /// Pure evaluation step for a sampled `PrivateUsage` value at monotonic second `now_secs`.
    pub fn evaluate_sample(
        &mut self,
        sample_bytes: Option<u64>,
        now_secs: u64,
    ) -> ParkedMemoryCheck {
        if !self.should_sample_at(now_secs) {
            return ParkedMemoryCheck::Skipped;
        }
        self.last_sample_secs = Some(now_secs);
        let Some(current_bytes) = sample_bytes else {
            return ParkedMemoryCheck::Skipped;
        };

        let baseline_bytes = match self.baseline_bytes {
            Some(base) => {
                if current_bytes < base {
                    self.baseline_bytes = Some(current_bytes);
                    current_bytes
                } else {
                    base
                }
            }
            None => {
                self.baseline_bytes = Some(current_bytes);
                return ParkedMemoryCheck::Normal {
                    baseline_bytes: current_bytes,
                    current_bytes,
                    growth_bytes: 0,
                };
            }
        };

        let growth_bytes = current_bytes.saturating_sub(baseline_bytes);
        if growth_bytes >= self.config.growth_threshold_bytes {
            let cooldown_active = self.last_alert_secs.is_some_and(|last| {
                now_secs.saturating_sub(last) < self.config.alert_cooldown_secs
            });
            if !cooldown_active {
                self.last_alert_secs = Some(now_secs);
                self.alert_count = self.alert_count.saturating_add(1);
                return ParkedMemoryCheck::AbnormalGrowth(ParkedMemoryAlert {
                    baseline_bytes,
                    current_bytes,
                    growth_bytes,
                    threshold_bytes: self.config.growth_threshold_bytes,
                    alert_count: self.alert_count,
                });
            }
        }

        ParkedMemoryCheck::Normal {
            baseline_bytes,
            current_bytes,
            growth_bytes,
        }
    }

    fn elapsed_secs(&self) -> u64 {
        self.origin.elapsed().as_secs()
    }
}

/// Query current process private memory usage in bytes.
///
/// On Windows, queries `PROCESS_MEMORY_COUNTERS_EX::PrivateUsage` via `K32GetProcessMemoryInfo`.
/// On Linux, reads `RssAnon` (falling back to `VmRSS`) from `/proc/self/status`.
pub fn query_process_private_bytes() -> Option<u64> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
        };
        use windows_sys::Win32::System::Threading::GetCurrentProcess;

        let mut counters: PROCESS_MEMORY_COUNTERS_EX = Default::default();
        let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        counters.cb = cb;
        // SAFETY: `PROCESS_MEMORY_COUNTERS_EX` is `#[repr(C)]` with an identical prefix layout
        // to `PROCESS_MEMORY_COUNTERS`; `K32GetProcessMemoryInfo` checks `cb` before writing
        // `PrivateUsage`.
        let ok = unsafe {
            K32GetProcessMemoryInfo(
                GetCurrentProcess(),
                std::ptr::from_mut(&mut counters).cast::<PROCESS_MEMORY_COUNTERS>(),
                cb,
            )
        };
        (ok != 0).then_some(counters.PrivateUsage as u64)
    }

    #[cfg(target_os = "linux")]
    {
        let content = std::fs::read_to_string("/proc/self/status").ok()?;
        parse_proc_status_private_bytes(&content)
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Parse private anonymous memory (preferring `RssAnon:`, falling back to `VmRSS:`) from Linux
/// `/proc/self/status` text in bytes.
#[doc(hidden)]
pub fn parse_proc_status_private_bytes(content: &str) -> Option<u64> {
    parse_proc_status_kb(content, "RssAnon:")
        .or_else(|| parse_proc_status_kb(content, "VmRSS:"))
        .map(|kb| kb.saturating_mul(1024))
}

fn parse_proc_status_kb(content: &str, prefix: &str) -> Option<u64> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix(prefix) {
            if let Some(token) = rest.split_whitespace().next() {
                if let Ok(kb) = token.parse::<u64>() {
                    return Some(kb);
                }
            }
        }
    }
    None
}

/// Compact the default Windows process heap, returning the largest committed free block size
/// (or `0` if the heap handle is unavailable or nothing was compacted).
///
/// Both Rust's `std::alloc::System` allocator and Windows Universal CRT allocate from the
/// serialized default process heap returned by `GetProcessHeap()`. Private third-party DLL
/// heaps from `GetProcessHeaps` are intentionally not touched because they may be created with
/// `HEAP_NO_SERIALIZE` or destroyed concurrently on another thread.
#[cfg(target_os = "windows")]
#[doc(hidden)]
pub fn compact_windows_process_heap() -> usize {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};

    // SAFETY: `GetProcessHeap()` returns the serialized default process heap for the lifetime
    // of the process, and we reject null/invalid handles before calling `HeapCompact(heap, 0)`.
    unsafe {
        let heap = GetProcessHeap();
        if heap.is_null() || heap == INVALID_HANDLE_VALUE {
            return 0;
        }
        HeapCompact(heap, 0)
    }
}

/// Ask the OS allocator / virtual memory manager to reclaim freed heap pages and cold
/// working-set pages without losing data.
/// Rate-limited to at most once every 15 seconds unless `force` is `true`.
pub fn trim_process_memory(force: bool) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST_TRIM_SECS: AtomicU64 = AtomicU64::new(0);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if !force {
        let prev = LAST_TRIM_SECS.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < 15 {
            return;
        }
    }
    LAST_TRIM_SECS.store(now, Ordering::Relaxed);

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        let _ = compact_windows_process_heap();
        // SAFETY: Passing `usize::MAX` for both min and max asks Windows to trim cold pages
        // from the current process working set into the standby/compressed memory pool.
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    #[cfg(target_os = "linux")]
    {
        // SAFETY: `malloc_trim(0)` releases free top-of-heap arenas back to the OS on glibc.
        #[cfg(target_env = "gnu")]
        unsafe {
            extern "C" {
                fn malloc_trim(pad: usize) -> i32;
            }
            let _ = malloc_trim(0);
        }
    }
}
