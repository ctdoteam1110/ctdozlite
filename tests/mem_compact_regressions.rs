use std::collections::HashSet;

use zalo_rust::media_resources::ResourceLru;
use zalo_rust::mem_compact::{
    decompress_zstd, decompress_zstd_dict, CompactText, CompressedTextCache,
};
use zalo_rust::store::MessageStore;

fn synthetic_payload() -> String {
    let messages = (0..48)
        .map(|i| {
            format!(
                r#"{{"msg_id":"synthetic-{i}","thread_id":"thread-synthetic","sender_name":"Synthetic Sender","text":"Xin chào, đây là nội dung tin nhắn tổng hợp để kiểm tra nén dữ liệu hội thoại Zalo.","msg_type":"chat.text","ts":1700000000,"is_outgoing":false,"raw_json":{{"mentions":[],"reactions":[],"status":"sent"}}}}"#
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{{\"messages\":[{messages}]}}")
}

#[test]
fn compact_text_compresses_synthetic_zalo_json_and_round_trips() {
    let payload = synthetic_payload();
    let compact = CompactText::from_str(&payload);
    assert!(compact.is_compressed());
    assert!(compact.heap_bytes() * 2 < payload.len());
    assert_eq!(compact.decompress().as_deref(), Some(payload.as_str()));

    let short = CompactText::from_str("short synthetic text");
    assert!(!short.is_compressed());
    assert_eq!(short.decompress().as_deref(), Some("short synthetic text"));
}

#[test]
fn zstd_decompression_respects_output_limits() {
    let payload = synthetic_payload();
    let plain = payload.as_bytes();
    let standard = zalo_rust::mem_compact::compress_zstd(plain, 3).expect("synthetic data compresses");
    let dictionary = zalo_rust::mem_compact::compress_zstd_dict(plain).expect("synthetic data compresses");
    assert!(decompress_zstd(&standard, plain.len() - 1).is_none());
    assert!(decompress_zstd_dict(&dictionary, plain.len() - 1).is_none());
    assert_eq!(decompress_zstd(&standard, plain.len()).as_deref(), Some(plain));
    assert_eq!(decompress_zstd_dict(&dictionary, plain.len()).as_deref(), Some(plain));
}

#[test]
fn compressed_text_cache_enforces_entry_and_byte_budgets() {
    let text = synthetic_payload();
    let mut cache = CompressedTextCache::new(2, usize::MAX);
    cache.insert("oldest".into(), &text);
    cache.insert("middle".into(), &text);
    cache.insert("newest".into(), &text);
    assert_eq!(cache.len(), 2);
    assert!(!cache.contains_key("oldest"));
    assert_eq!(cache.get_text("middle").as_deref(), Some(text.as_str()));

    let per_entry = CompactText::from_str(&text).heap_bytes();
    let byte_budget = per_entry + "second".len();
    let mut byte_bounded = CompressedTextCache::new(10, byte_budget);
    byte_bounded.insert("first".into(), &text);
    byte_bounded.insert("second".into(), &text);
    assert_eq!(byte_bounded.len(), 1);
    assert!(!byte_bounded.contains_key("first"));
    assert!(byte_bounded.contains_key("second"));
    assert!(byte_bounded.used_bytes() <= byte_budget);
}

#[test]
fn inactive_thread_trim_preserves_active_and_keeps_newest_inactive_messages() {
    let mut threads = vec![
        zalo_rust::chat::Thread {
            id: "active".into(),
            messages: (0..5).map(|i| zalo_rust::chat::ChatMessage { id: i.to_string(), ..Default::default() }).collect(),
            ..Default::default()
        },
        zalo_rust::chat::Thread {
            id: "inactive".into(),
            messages: (0..6).map(|i| zalo_rust::chat::ChatMessage { id: i.to_string(), ..Default::default() }).collect(),
            ..Default::default()
        },
    ];
    let trimmed = zalo_rust::mem_compact::trim_inactive_threads(&mut threads, Some("active"), 2);
    assert_eq!(trimmed, vec!["inactive"]);
    assert_eq!(threads[0].messages.len(), 5);
    assert_eq!(threads[1].messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["4", "5"]);
}

#[test]
fn message_store_bounds_cache_and_compact_maintenance_succeeds_in_memory() {
    let store = MessageStore::open(":memory:").expect("in-memory store opens");
    let cache_size: i64 = store.conn.query_row("PRAGMA cache_size", [], |row| row.get(0)).expect("cache size is readable");
    assert_eq!(cache_size, -2000);
    store.maintenance_compact().expect("maintenance succeeds for in-memory SQLite");
}

#[test]
fn resource_lru_shrinks_without_evicting_protected_entries() {
    let mut lru = ResourceLru::new(100);
    lru.insert("oldest".into(), 40);
    lru.insert("protected".into(), 40);
    lru.insert("newest".into(), 20);
    let protected = HashSet::from(["protected".to_owned()]);
    let evicted = lru.shrink_to_budget(50, &protected);
    assert_eq!(evicted, vec!["oldest", "newest"]);
    assert_eq!(lru.used(), 40);
}

const MIB: u64 = 1024 * 1024;

#[test]
fn trim_process_memory_succeeds_safely_forced_and_rate_limited() {
    zalo_rust::mem_compact::trim_process_memory(true);
    zalo_rust::mem_compact::trim_process_memory(false);
}

#[cfg(target_os = "windows")]
#[test]
fn windows_trim_and_private_usage_query_succeed_safely() {
    let _ = zalo_rust::mem_compact::compact_windows_process_heap();
    zalo_rust::mem_compact::trim_process_memory(true);
    let usage = zalo_rust::mem_compact::query_process_private_bytes();
    assert!(usage.is_some_and(|bytes| bytes > 0));
}

#[cfg(target_os = "linux")]
#[test]
fn linux_private_usage_query_reads_proc_self_status() {
    let usage = zalo_rust::mem_compact::query_process_private_bytes();
    assert!(usage.is_some_and(|bytes| bytes > 0));
}

#[test]
fn proc_status_parser_prefers_rss_anon_and_falls_back_to_vm_rss() {
    let with_anon = "Name:\tctdozlite\nVmRSS:\t2048 kB\nRssAnon:\t512 kB\n";
    assert_eq!(
        zalo_rust::mem_compact::parse_proc_status_private_bytes(with_anon),
        Some(512 * 1024)
    );

    let without_anon = "Name:\tctdozlite\nVmRSS:\t1024 kB\n";
    assert_eq!(
        zalo_rust::mem_compact::parse_proc_status_private_bytes(without_anon),
        Some(1024 * 1024)
    );

    assert_eq!(
        zalo_rust::mem_compact::parse_proc_status_private_bytes("Name:\tctdozlite\n"),
        None
    );
}

#[test]
fn parked_memory_config_from_env_parses_overrides_and_ignores_invalid() {
    use zalo_rust::mem_compact::{
        ParkedMemoryConfig, ENV_PARKED_COOLDOWN_SECS, ENV_PARKED_GROWTH_MB, ENV_PARKED_SAMPLE_SECS,
    };

    let cfg = ParkedMemoryConfig::from_env_lookup(|key| match key {
        ENV_PARKED_GROWTH_MB => Some("96".to_string()),
        ENV_PARKED_SAMPLE_SECS => Some("45".to_string()),
        ENV_PARKED_COOLDOWN_SECS => Some("120".to_string()),
        _ => None,
    });
    assert_eq!(cfg.growth_threshold_bytes, 96 * MIB);
    assert_eq!(cfg.sample_interval_secs, 45);
    assert_eq!(cfg.alert_cooldown_secs, 120);

    let fallback = ParkedMemoryConfig::from_env_lookup(|key| match key {
        ENV_PARKED_GROWTH_MB => Some("0".to_string()),
        ENV_PARKED_SAMPLE_SECS => Some("not-a-number".to_string()),
        ENV_PARKED_COOLDOWN_SECS => Some("-5".to_string()),
        _ => None,
    });
    assert_eq!(fallback, ParkedMemoryConfig::default());
}

#[test]
fn parked_monitor_skips_when_unparked_or_within_sample_interval() {
    use zalo_rust::mem_compact::{ParkedMemoryCheck, ParkedMemoryConfig, ParkedMemoryMonitor};

    let mut mon = ParkedMemoryMonitor::new(ParkedMemoryConfig {
        growth_threshold_bytes: 32 * MIB,
        sample_interval_secs: 30,
        alert_cooldown_secs: 300,
    });

    assert_eq!(
        mon.evaluate_sample(Some(500 * MIB), 100),
        ParkedMemoryCheck::Skipped
    );

    mon.record_park(Some(100 * MIB), 100);
    assert!(mon.is_parked());
    assert_eq!(mon.baseline_bytes(), Some(100 * MIB));

    assert_eq!(
        mon.evaluate_sample(Some(200 * MIB), 129),
        ParkedMemoryCheck::Skipped
    );
    assert_eq!(mon.alert_count(), 0);
}

#[test]
fn parked_monitor_tracks_low_water_baseline_and_triggers_alert_on_growth() {
    use zalo_rust::mem_compact::{
        ParkedMemoryAlert, ParkedMemoryCheck, ParkedMemoryConfig, ParkedMemoryMonitor,
    };

    let mut mon = ParkedMemoryMonitor::new(ParkedMemoryConfig {
        growth_threshold_bytes: 64 * MIB,
        sample_interval_secs: 30,
        alert_cooldown_secs: 300,
    });

    mon.record_park(Some(150 * MIB), 0);
    let lowered = mon.evaluate_sample(Some(90 * MIB), 30);
    assert_eq!(
        lowered,
        ParkedMemoryCheck::Normal {
            baseline_bytes: 90 * MIB,
            current_bytes: 90 * MIB,
            growth_bytes: 0,
        }
    );
    assert_eq!(mon.baseline_bytes(), Some(90 * MIB));

    let normal = mon.evaluate_sample(Some(153 * MIB), 60);
    assert!(!normal.needs_fallback());
    assert_eq!(
        normal,
        ParkedMemoryCheck::Normal {
            baseline_bytes: 90 * MIB,
            current_bytes: 153 * MIB,
            growth_bytes: 63 * MIB,
        }
    );

    let alert = mon.evaluate_sample(Some(154 * MIB), 90);
    assert!(alert.needs_fallback());
    assert_eq!(
        alert,
        ParkedMemoryCheck::AbnormalGrowth(ParkedMemoryAlert {
            baseline_bytes: 90 * MIB,
            current_bytes: 154 * MIB,
            growth_bytes: 64 * MIB,
            threshold_bytes: 64 * MIB,
            alert_count: 1,
        })
    );
}

#[test]
fn parked_monitor_enforces_alert_cooldown_and_rearms_after_cooldown() {
    use zalo_rust::mem_compact::{
        ParkedMemoryAlert, ParkedMemoryCheck, ParkedMemoryConfig, ParkedMemoryMonitor,
    };

    let mut mon = ParkedMemoryMonitor::new(ParkedMemoryConfig {
        growth_threshold_bytes: 32 * MIB,
        sample_interval_secs: 30,
        alert_cooldown_secs: 180,
    });

    mon.record_park(Some(100 * MIB), 0);
    let first = mon.evaluate_sample(Some(140 * MIB), 30);
    assert!(first.needs_fallback());
    assert_eq!(mon.alert_count(), 1);

    let suppressed = mon.evaluate_sample(Some(160 * MIB), 180);
    assert!(!suppressed.needs_fallback());
    assert_eq!(
        suppressed,
        ParkedMemoryCheck::Normal {
            baseline_bytes: 100 * MIB,
            current_bytes: 160 * MIB,
            growth_bytes: 60 * MIB,
        }
    );
    assert_eq!(mon.alert_count(), 1);

    let second = mon.evaluate_sample(Some(170 * MIB), 210);
    assert_eq!(
        second,
        ParkedMemoryCheck::AbnormalGrowth(ParkedMemoryAlert {
            baseline_bytes: 100 * MIB,
            current_bytes: 170 * MIB,
            growth_bytes: 70 * MIB,
            threshold_bytes: 32 * MIB,
            alert_count: 2,
        })
    );
}

#[test]
fn parked_monitor_handles_delayed_baseline_idempotent_park_and_unpark_reset() {
    use zalo_rust::mem_compact::{ParkedMemoryCheck, ParkedMemoryConfig, ParkedMemoryMonitor};

    let mut mon = ParkedMemoryMonitor::new(ParkedMemoryConfig {
        growth_threshold_bytes: 16 * MIB,
        sample_interval_secs: 10,
        alert_cooldown_secs: 60,
    });

    mon.record_park(None, 0);
    mon.record_park(Some(500 * MIB), 5);
    assert_eq!(mon.baseline_bytes(), None);

    assert_eq!(mon.evaluate_sample(None, 10), ParkedMemoryCheck::Skipped);

    assert_eq!(
        mon.evaluate_sample(Some(80 * MIB), 20),
        ParkedMemoryCheck::Normal {
            baseline_bytes: 80 * MIB,
            current_bytes: 80 * MIB,
            growth_bytes: 0,
        }
    );

    let triggered = mon.evaluate_sample(Some(100 * MIB), 30);
    assert!(triggered.needs_fallback());
    assert_eq!(mon.alert_count(), 1);

    mon.record_unpark();
    assert!(!mon.is_parked());
    assert_eq!(mon.baseline_bytes(), None);
    assert_eq!(mon.alert_count(), 0);
    assert_eq!(
        mon.evaluate_sample(Some(500 * MIB), 40),
        ParkedMemoryCheck::Skipped
    );

    mon.record_park(Some(120 * MIB), 50);
    assert_eq!(mon.baseline_bytes(), Some(120 * MIB));
    assert_eq!(mon.alert_count(), 0);
}

#[test]
fn format_parked_growth_warning_includes_english_diagnostics() {
    use zalo_rust::mem_compact::{format_parked_growth_warning, ParkedMemoryAlert};

    let msg = format_parked_growth_warning(ParkedMemoryAlert {
        baseline_bytes: 100 * MIB,
        current_bytes: 180 * MIB,
        growth_bytes: 80 * MIB,
        threshold_bytes: 64 * MIB,
        alert_count: 2,
    });
    assert!(msg.contains("abnormal parked PrivateUsage growth"));
    assert!(msg.contains("#2"));
    assert!(msg.contains("baseline=100.0 MiB"));
    assert!(msg.contains("current=180.0 MiB"));
    assert!(msg.contains("delta=+80.0 MiB"));
    assert!(msg.contains("threshold=64.0 MiB"));
}

#[test]
fn check_while_parked_defers_trim_process_memory_to_caller_after_cache_cleanup() {
    const MEM_COMPACT_SRC: &str = include_str!("../src/mem_compact.rs");
    let src = MEM_COMPACT_SRC.replace("\r\n", "\n");
    let start = src
        .find("    pub fn check_while_parked(")
        .expect("check_while_parked must exist");
    let end = src[start..]
        .find("\n    }\n")
        .expect("check_while_parked must end");
    let body = &src[start..start + end];
    assert!(
        !body.contains("trim_process_memory("),
        "check_while_parked must not call trim_process_memory before callers free caches and textures"
    );
}
