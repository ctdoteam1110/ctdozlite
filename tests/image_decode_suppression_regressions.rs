use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use zalo_rust::gui::{
    chat_preview_size, compact_failed_sticker_caches, decode_image_with_fallback,
    decode_preview_with_suppression, expire_sticker_fetch_deadlines,
    failed_decode_suppression_deadline, fetch_and_decode_image_preview_with_client,
    handle_sticker_fetch_failure_with_deadline, is_failed_decode_suppressed, is_svg_payload,
    viewer_preview_key, FailedImageDecodeCache, ImageBytesSource, ImagePreviewFetchOutcome,
    ImagePreviewFetchParams, PreviewDecodeOutcome, PreviewDecodeRequest, SAVED_PREVIEW_URL,
};

fn sample_png_bytes() -> Vec<u8> {
    sample_png_bytes_sized(2, 2)
}

fn sample_png_bytes_sized(width: u32, height: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(width, height, image::Rgba([0x12, 0x34, 0x56, 0xff]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
}

/// Inserts a valid PNG `tEXt` chunk before `IEND` containing arbitrary metadata (e.g. inline `<svg `).
fn png_with_text_chunk(keyword: &str, text: &str) -> Vec<u8> {
    let base = sample_png_bytes();
    // Standard PNG ends with 12-byte IEND chunk (length=0, "IEND", crc=AE426082).
    assert!(base.len() > 12 && &base[base.len() - 8..base.len() - 4] == b"IEND");
    let mut data = Vec::new();
    data.extend_from_slice(keyword.as_bytes());
    data.push(0);
    data.extend_from_slice(text.as_bytes());

    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(b"tEXt");
    crc_input.extend_from_slice(&data);
    let crc = png_crc32(&crc_input);

    let mut out = Vec::with_capacity(base.len() + 12 + data.len());
    out.extend_from_slice(&base[..base.len() - 12]);
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(&crc_input);
    out.extend_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(&base[base.len() - 12..]);
    out
}

fn png_crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

fn test_fetch_params(
    url: String,
    key: &str,
    cache_path: std::path::PathBuf,
    failed_decode_cache: Arc<Mutex<FailedImageDecodeCache>>,
) -> ImagePreviewFetchParams {
    ImagePreviewFetchParams {
        client: reqwest::Client::new(),
        cache_path,
        key: key.to_string(),
        url,
        force_retry: false,
        failed_decode_cache,
    }
}

fn test_retry_params(
    url: String,
    key: &str,
    cache_path: std::path::PathBuf,
    failed_decode_cache: Arc<Mutex<FailedImageDecodeCache>>,
) -> ImagePreviewFetchParams {
    ImagePreviewFetchParams {
        client: reqwest::Client::new(),
        cache_path,
        key: key.to_string(),
        url,
        force_retry: true,
        failed_decode_cache,
    }
}

#[test]
fn decode_preview_suppresses_repeated_corrupt_decodes_and_logs_once() {
    let cache = Mutex::new(FailedImageDecodeCache::new(16, Duration::from_secs(1800)));
    let decode_calls = AtomicUsize::new(0);
    let t0 = Instant::now();

    let first = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_corrupt_1",
            bytes: b"not-a-valid-image",
            decode_hint: "https://example.invalid/broken.jpg",
            source: ImageBytesSource::Network,
        },
        t0,
        |_bytes, _hint| {
            decode_calls.fetch_add(1, Ordering::SeqCst);
            None
        },
    );
    let expected_deadline = t0 + Duration::from_secs(1800);
    assert!(matches!(
        first,
        PreviewDecodeOutcome::Failed {
            permanent: true,
            should_log: true,
            retry_after: Some(d),
        } if d == expected_deadline
    ));
    assert_eq!(decode_calls.load(Ordering::SeqCst), 1);

    let second = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_corrupt_1",
            bytes: b"not-a-valid-image",
            decode_hint: "https://example.invalid/broken.jpg",
            source: ImageBytesSource::Network,
        },
        t0 + Duration::from_secs(5),
        |_bytes, _hint| {
            decode_calls.fetch_add(1, Ordering::SeqCst);
            None
        },
    );
    assert!(matches!(
        second,
        PreviewDecodeOutcome::Suppressed {
            retry_after: Some(d),
        } if d == expected_deadline
    ));
    assert_eq!(
        decode_calls.load(Ordering::SeqCst),
        1,
        "suppressed key must not re-invoke decoder"
    );
}

#[test]
fn concurrent_failures_for_same_key_only_log_once_within_cooldown() {
    let mut cache = FailedImageDecodeCache::new(16, Duration::from_secs(1800));
    let t0 = Instant::now();

    assert!(cache.record_failure("thumb_race", t0));
    assert!(!cache.record_failure("thumb_race", t0 + Duration::from_secs(1)));
    assert!(!cache.record_failure("thumb_race", t0 + Duration::from_secs(1799)));
    assert!(cache.record_failure("thumb_race", t0 + Duration::from_secs(1800)));
}

#[test]
fn failed_decode_cache_enforces_lru_cap_and_bounds_order_queue() {
    let mut cache = FailedImageDecodeCache::new(3, Duration::from_secs(1800));
    let t0 = Instant::now();

    assert!(cache.record_failure("k1", t0));
    assert!(cache.record_failure("k2", t0));
    assert!(cache.record_failure("k3", t0));
    assert_eq!(cache.len(), 3);

    assert!(cache.is_suppressed("k1", t0 + Duration::from_secs(1)));
    assert!(cache.record_failure("k4", t0 + Duration::from_secs(2)));
    assert_eq!(cache.len(), 3);
    assert!(cache.contains_key("k1"), "recently touched k1 must stay");
    assert!(
        !cache.contains_key("k2"),
        "least recently used k2 must evict"
    );
    assert!(cache.contains_key("k3"));
    assert!(cache.contains_key("k4"));

    for step in 0..200u64 {
        assert!(cache.is_suppressed("k1", t0 + Duration::from_secs(3 + step)));
    }
    assert!(
        cache.order_len() <= 16,
        "repeated touches must compact stale order entries, got {}",
        cache.order_len()
    );

    let mut bounded = FailedImageDecodeCache::new(16, Duration::from_secs(1800));
    for i in 0..1000 {
        let key = format!("thumb_bulk_{i}");
        let _ = bounded.record_failure(&key, t0);
        assert!(bounded.len() <= 16);
    }
    assert_eq!(bounded.len(), 16);
    assert!(bounded.order_len() <= 64);
}

#[test]
fn cooldown_expiry_allows_retry_and_valid_decode_clears_entry() {
    let cache = Mutex::new(FailedImageDecodeCache::new(8, Duration::from_secs(60)));
    let t0 = Instant::now();

    let fail = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_recover",
            bytes: b"corrupt",
            decode_hint: "https://example.invalid/x.png",
            source: ImageBytesSource::Network,
        },
        t0,
        |_, _| None,
    );
    assert!(matches!(
        fail,
        PreviewDecodeOutcome::Failed {
            permanent: true,
            should_log: true,
            retry_after: Some(d),
        } if d == t0 + Duration::from_secs(60)
    ));
    assert_eq!(
        failed_decode_suppression_deadline(&cache, "thumb_recover", t0 + Duration::from_secs(59)),
        Some(t0 + Duration::from_secs(60))
    );
    assert!(!is_failed_decode_suppressed(
        &cache,
        "thumb_recover",
        t0 + Duration::from_secs(60)
    ));

    let png = sample_png_bytes();
    let recovered = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_recover",
            bytes: &png,
            decode_hint: "https://example.invalid/x.png",
            source: ImageBytesSource::Network,
        },
        t0 + Duration::from_secs(61),
        decode_image_with_fallback,
    );
    assert!(matches!(recovered, PreviewDecodeOutcome::Ready { .. }));
    assert!(cache.lock().unwrap().is_empty());
}

#[test]
fn ui_suppression_deadline_blocks_until_expiry_then_clears_both_markers() {
    let cache = Mutex::new(FailedImageDecodeCache::new(8, Duration::from_secs(1800)));
    let t0 = Instant::now();
    let fail = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_timed",
            bytes: b"corrupt-bytes",
            decode_hint: "https://example.invalid/x.jpg",
            source: ImageBytesSource::Network,
        },
        t0,
        |_, _| None,
    );
    let retry_after = match fail {
        PreviewDecodeOutcome::Failed {
            permanent: true,
            retry_after,
            ..
        } => retry_after,
        _ => panic!("expected timed permanent decode failure"),
    };
    assert_eq!(retry_after, Some(t0 + Duration::from_secs(1800)));

    let mut loading = HashSet::from(["thumb_timed".to_string(), "thumb_404".to_string()]);
    let mut failures = HashMap::new();
    let mut deadlines = HashMap::new();

    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_timed",
        t0,
        true,
        retry_after,
    );
    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_404",
        t0,
        true,
        None,
    );

    // Before the 30-minute cooldown expires, both keys remain blocked.
    assert_eq!(
        expire_sticker_fetch_deadlines(
            &mut loading,
            &mut failures,
            &mut deadlines,
            t0 + Duration::from_secs(1799),
        ),
        0
    );
    assert!(loading.contains("thumb_timed"));
    assert!(failures.contains_key("thumb_timed"));
    assert!(loading.contains("thumb_404"));
    assert!(failures.contains_key("thumb_404"));

    // At cooldown expiry, both the failure count and loading marker expire for thumb_timed,
    // while the true permanent 404 stays blocked.
    assert_eq!(
        expire_sticker_fetch_deadlines(
            &mut loading,
            &mut failures,
            &mut deadlines,
            t0 + Duration::from_secs(1800),
        ),
        1
    );
    assert!(!loading.contains("thumb_timed"));
    assert!(!failures.contains_key("thumb_timed"));
    assert!(!deadlines.contains_key("thumb_timed"));
    assert!(loading.contains("thumb_404"));
    assert!(failures.contains_key("thumb_404"));
}

#[test]
fn svg_detection_ignores_raster_metadata_and_handles_opening_markup() {
    let png_with_svg = png_with_text_chunk(
        "Description",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><rect width=\"1\" height=\"1\"/></svg>",
    );
    assert!(
        !is_svg_payload(&png_with_svg),
        "valid PNG carrying inline <svg > in metadata must not be classified as SVG"
    );
    assert!(
        !is_svg_payload(b"\xFF\xD8\xFF\xE0\x00\x10JFIF\x00<svg xmlns=\"http://www.w3.org/2000/svg\">"),
        "JPEG metadata containing <svg > must not be classified as SVG"
    );
    assert!(
        !is_svg_payload(b"<?xml version=\"1.0\"?><Error><Code>AccessDenied</Code></Error>"),
        "non-SVG XML error body must not be silently classified as SVG"
    );

    assert!(is_svg_payload(b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"));
    assert!(is_svg_payload(b"\xEF\xBB\xBF  \r\n<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- icon -->\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n<svg viewBox=\"0 0 10 10\"/>"));
    assert!(is_svg_payload(b"  \t<SVG></SVG>"));

    let cache = Mutex::new(FailedImageDecodeCache::new(8, Duration::from_secs(1800)));
    let outcome = decode_preview_with_suppression(
        &cache,
        PreviewDecodeRequest {
            key: "thumb_png_meta_svg",
            bytes: &png_with_svg,
            decode_hint: "https://example.invalid/meta.png",
            source: ImageBytesSource::Network,
        },
        Instant::now(),
        decode_image_with_fallback,
    );
    assert!(
        matches!(outcome, PreviewDecodeOutcome::Ready { .. }),
        "valid PNG with <svg > metadata must reach the raster decoder and succeed"
    );
    assert!(cache.lock().unwrap().is_empty());
}

#[tokio::test]
async fn corrupt_network_preview_suppresses_redownload_preserves_cache_and_logs_once() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        hits_srv.fetch_add(1, Ordering::SeqCst);
        let mut req_buf = [0u8; 1024];
        let _ = sock.read(&mut req_buf).await;
        let body = b"corrupted-unsupported-image-bytes";
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        sock.write_all(header.as_bytes()).await.unwrap();
        sock.write_all(body).await.unwrap();
        let _ = sock.shutdown().await;
    });

    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("thumb_bad.png");
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let url = format!("http://{addr}/broken.jpg");
    let log_count = Arc::new(AtomicUsize::new(0));

    let log_1 = log_count.clone();
    let out1 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            url.clone(),
            "thumb_bad",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        move || {
            log_1.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    let d1 = match out1 {
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(d),
        } => d,
        _ => panic!("corrupt decode must return timed permanent failure with retry_after"),
    };
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(log_count.load(Ordering::SeqCst), 1);

    // Even if a file exists at cache_path while suppressed, worker must not delete or refetch it.
    std::fs::write(&cache_path, b"sentinel-untouched").unwrap();

    let log_2 = log_count.clone();
    let out2 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(url, "thumb_bad", cache_path.clone(), failed_cache.clone()),
        move || {
            log_2.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    assert!(matches!(
        out2,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(d2),
        } if d2 == d1
    ));
    assert_eq!(
        hits.load(Ordering::SeqCst),
        1,
        "must not re-download while suppressed"
    );
    assert_eq!(
        log_count.load(Ordering::SeqCst),
        1,
        "must not spam decode failure logs"
    );
    assert_eq!(
        std::fs::read(&cache_path).unwrap(),
        b"sentinel-untouched",
        "must not delete cache file while suppressed"
    );

    server.await.unwrap();
}

#[tokio::test]
async fn svg_network_preview_is_permanently_suppressed_without_decode_error_log() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        hits_srv.fetch_add(1, Ordering::SeqCst);
        let mut req_buf = [0u8; 1024];
        let _ = sock.read(&mut req_buf).await;
        let body = b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        sock.write_all(header.as_bytes()).await.unwrap();
        sock.write_all(body).await.unwrap();
        let _ = sock.shutdown().await;
    });

    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("thumb_svg.png");
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let url = format!("http://{addr}/icon.svg");
    let log_count = Arc::new(AtomicUsize::new(0));

    let l1 = log_count.clone();
    let out1 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            url.clone(),
            "thumb_svg",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        move || {
            l1.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    assert!(matches!(
        out1,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(log_count.load(Ordering::SeqCst), 0);

    let l2 = log_count.clone();
    let out2 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(url, "thumb_svg", cache_path, failed_cache.clone()),
        move || {
            l2.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    assert!(matches!(
        out2,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert_eq!(log_count.load(Ordering::SeqCst), 0);

    server.await.unwrap();
}

#[tokio::test]
async fn valid_png_decodes_caches_and_transient_errors_are_not_blacklisted() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let png = sample_png_bytes();
    let png_srv = png.clone();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        for attempt in 0..3 {
            let (mut sock, _) = listener.accept().await.unwrap();
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let mut req_buf = [0u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            match attempt {
                0 => {
                    let resp = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    sock.write_all(resp.as_bytes()).await.unwrap();
                }
                1 => {
                    let resp = "HTTP/1.1 200 OK\r\nContent-Length: 50000\r\nConnection: close\r\n\r\npartial";
                    sock.write_all(resp.as_bytes()).await.unwrap();
                }
                _ => {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        png_srv.len()
                    );
                    sock.write_all(header.as_bytes()).await.unwrap();
                    sock.write_all(&png_srv).await.unwrap();
                }
            }
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("thumb_valid.png");
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let url = format!("http://{addr}/photo.png");

    let r1 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            url.clone(),
            "thumb_valid",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        r1,
        ImagePreviewFetchOutcome::Failed {
            permanent: false,
            retry_after: None,
        }
    ));
    assert!(failed_cache.lock().unwrap().is_empty());

    let r2 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            url.clone(),
            "thumb_valid",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        r2,
        ImagePreviewFetchOutcome::Failed {
            permanent: false,
            retry_after: None,
        }
    ));
    assert!(failed_cache.lock().unwrap().is_empty());

    let r3 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            url.clone(),
            "thumb_valid",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    match r3 {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [2, 2]),
        ImagePreviewFetchOutcome::Failed { .. } => panic!("valid PNG must decode cleanly"),
    }
    assert!(failed_cache.lock().unwrap().is_empty());
    assert!(
        cache_path.is_file(),
        "valid PNG must be written to disk cache"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 3);

    // Fourth request must serve directly from disk cache without hitting network.
    let r4 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(url, "thumb_valid", cache_path, failed_cache),
        || {},
    )
    .await;
    match r4 {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [2, 2]),
        ImagePreviewFetchOutcome::Failed { .. } => panic!("cached PNG must decode cleanly"),
    }
    assert_eq!(hits.load(Ordering::SeqCst), 3);

    server.await.unwrap();
}

#[tokio::test]
async fn corrupt_disk_cache_heals_from_valid_network_or_suppresses_if_network_corrupt() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let png = sample_png_bytes();
    let png_srv = png.clone();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        for attempt in 0..2 {
            let (mut sock, _) = listener.accept().await.unwrap();
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let mut req_buf = [0u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            let body: &[u8] = if attempt == 0 {
                &png_srv
            } else {
                b"still-corrupt-from-server"
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(header.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));

    // Sub-case A: corrupt disk cache + valid server heals in one pass.
    let heal_cache = dir.path().join("thumb_heal.png");
    std::fs::write(&heal_cache, b"truncated-disk-cache").unwrap();
    let heal_url = format!("http://{addr}/heal.png");
    let healed = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            heal_url,
            "thumb_heal",
            heal_cache.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(healed, ImagePreviewFetchOutcome::Ready(_)));
    assert_eq!(std::fs::read(&heal_cache).unwrap(), png);
    assert!(failed_cache.lock().unwrap().is_empty());

    // Sub-case B: corrupt disk cache + corrupt server removes cache once, logs once, then suppresses.
    let bad_cache = dir.path().join("thumb_both_bad.png");
    std::fs::write(&bad_cache, b"truncated-disk-cache").unwrap();
    let bad_url = format!("http://{addr}/both_bad.png");
    let logs = Arc::new(AtomicUsize::new(0));
    let l1 = logs.clone();
    let out1 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            bad_url.clone(),
            "thumb_both_bad",
            bad_cache.clone(),
            failed_cache.clone(),
        ),
        move || {
            l1.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    assert!(matches!(
        out1,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(logs.load(Ordering::SeqCst), 1);
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    let l2 = logs.clone();
    let out2 = fetch_and_decode_image_preview_with_client(
        test_fetch_params(bad_url, "thumb_both_bad", bad_cache, failed_cache),
        move || {
            l2.fetch_add(1, Ordering::SeqCst);
        },
    )
    .await;
    assert!(matches!(
        out2,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(logs.load(Ordering::SeqCst), 1);
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    server.await.unwrap();
}

#[tokio::test]
async fn small_avatar_below_32px_decodes_without_crop_underflow() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let tiny_png = sample_png_bytes_sized(16, 10);
    let png_srv = tiny_png.clone();

    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        let mut req_buf = [0u8; 1024];
        let _ = sock.read(&mut req_buf).await;
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            png_srv.len()
        );
        sock.write_all(header.as_bytes()).await.unwrap();
        sock.write_all(&png_srv).await.unwrap();
        let _ = sock.shutdown().await;
    });

    let dir = tempfile::tempdir().unwrap();
    let cache_path = dir.path().join("ava_tiny.png");
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let url = format!("http://{addr}/tiny.png");

    let out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(url, "ava_tiny", cache_path, failed_cache.clone()),
        || {},
    )
    .await;
    match out {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [10, 10]),
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("small ava_ image must crop to smaller dimension without underflow")
        }
    }
    assert!(failed_cache.lock().unwrap().is_empty());

    server.await.unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn corrupt_disk_cache_still_recovers_via_http_when_cache_delete_fails() {
    use std::os::unix::fs::PermissionsExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let png = sample_png_bytes();
    let png_srv = png.clone();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        let (mut sock, _) = listener.accept().await.unwrap();
        hits_srv.fetch_add(1, Ordering::SeqCst);
        let mut req_buf = [0u8; 1024];
        let _ = sock.read(&mut req_buf).await;
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            png_srv.len()
        );
        sock.write_all(header.as_bytes()).await.unwrap();
        sock.write_all(&png_srv).await.unwrap();
        let _ = sock.shutdown().await;
    });

    let dir = tempfile::tempdir().unwrap();
    let locked_dir = dir.path().join("readonly_cache");
    std::fs::create_dir(&locked_dir).unwrap();
    let cache_path = locked_dir.join("thumb_locked.png");
    std::fs::write(&cache_path, b"corrupt-locked-cache").unwrap();
    // Make parent directory read+execute only so reading succeeds while remove_file fails.
    std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o555)).unwrap();

    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let url = format!("http://{addr}/recover.png");

    let out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(url, "thumb_locked", cache_path, failed_cache.clone()),
        || {},
    )
    .await;

    // Restore permissions before asserting so TempDir cleanup always succeeds.
    std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    match out {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [2, 2]),
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("HTTP recovery must succeed even when corrupt cache deletion fails")
        }
    }
    assert_eq!(hits.load(Ordering::SeqCst), 1);
    assert!(failed_cache.lock().unwrap().is_empty());

    server.await.unwrap();
}

#[tokio::test]
async fn jxl_fallback_preserves_retryability_on_transient_503_and_permanent_on_both_404() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    let server = tokio::spawn(async move {
        for attempt in 0..8 {
            let (mut sock, _) = listener.accept().await.unwrap();
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let mut req_buf = [0u8; 1024];
            let n = sock.read(&mut req_buf).await.unwrap_or(0);
            let req_line = String::from_utf8_lossy(&req_buf[..n]);
            let resp = match attempt {
                0 => {
                    assert!(
                        req_line.starts_with("GET /jpg/mixed.jpg "),
                        "expected converted jpg request first, got {req_line}"
                    );
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                1 => {
                    assert!(
                        req_line.starts_with("GET /jxl/mixed.jxl "),
                        "expected original jxl fallback request second, got {req_line}"
                    );
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                2 => {
                    assert!(
                        req_line.starts_with("GET /jpg/gone.jpg "),
                        "expected converted jpg request third, got {req_line}"
                    );
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                3 => {
                    assert!(
                        req_line.starts_with("GET /jxl/gone.jxl "),
                        "expected original jxl fallback request fourth, got {req_line}"
                    );
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                4 => {
                    assert!(
                        req_line.starts_with("GET /jpg/empty_retry.jpg "),
                        "expected converted jpg request fifth, got {req_line}"
                    );
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                5 => {
                    assert!(
                        req_line.starts_with("GET /jxl/empty_retry.jxl "),
                        "expected original jxl fallback request sixth, got {req_line}"
                    );
                    "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                6 => {
                    assert!(
                        req_line.starts_with("GET /jpg/empty_perm.jpg "),
                        "expected converted jpg request seventh, got {req_line}"
                    );
                    "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                _ => {
                    assert!(
                        req_line.starts_with("GET /jxl/empty_perm.jxl "),
                        "expected original jxl fallback request eighth, got {req_line}"
                    );
                    "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
            };
            sock.write_all(resp.as_bytes()).await.unwrap();
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));

    // Sub-case A: converted .jpg returns transient 503, original .jxl returns 404 -> retryable.
    let mixed_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/jxl/mixed.jxl"),
            "thumb_jxl_mixed",
            dir.path().join("thumb_jxl_mixed.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        mixed_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: false,
            retry_after: None,
        }
    ));

    // Sub-case B: both converted .jpg and original .jxl return 404 -> permanent.
    let gone_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/jxl/gone.jxl"),
            "thumb_jxl_gone",
            dir.path().join("thumb_jxl_gone.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        gone_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: None,
        }
    ));

    // Sub-case C: converted .jpg returns transient 503, original .jxl returns empty 200 ->
    // retryable without installing key-wide suppression.
    let empty_retry_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/jxl/empty_retry.jxl"),
            "thumb_jxl_empty_retry",
            dir.path().join("thumb_jxl_empty_retry.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        empty_retry_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: false,
            retry_after: None,
        }
    ));
    assert!(
        !failed_cache
            .lock()
            .unwrap()
            .contains_key("thumb_jxl_empty_retry"),
        "transient primary + empty 200 fallback must not install key-wide suppression"
    );

    // Sub-case D: converted .jpg returns permanent 404, original .jxl returns empty 200 ->
    // both candidates permanently failed, so key-wide suppression is installed.
    let empty_perm_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/jxl/empty_perm.jxl"),
            "thumb_jxl_empty_perm",
            dir.path().join("thumb_jxl_empty_perm.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        empty_perm_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert!(
        failed_cache
            .lock()
            .unwrap()
            .contains_key("thumb_jxl_empty_perm"),
        "permanent primary + empty 200 fallback must install decode suppression"
    );
    assert_eq!(hits.load(Ordering::SeqCst), 8);

    server.await.unwrap();
}

#[tokio::test]
async fn transient_fallback_failure_preserves_concurrently_installed_suppression_deadline() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let cache_srv = failed_cache.clone();
    let expected_deadline = Arc::new(Mutex::new(None::<Instant>));
    let deadline_srv = expected_deadline.clone();

    let server = tokio::spawn(async move {
        for attempt in 0..2 {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req_buf = [0u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            let resp = if attempt == 0 {
                "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            } else {
                // Simulate a newer request installing a suppression deadline while this
                // fallback request is in flight.
                let (_, deadline) = cache_srv
                    .lock()
                    .unwrap()
                    .record_failure_with_deadline("thumb_jxl_race", Instant::now());
                *deadline_srv.lock().unwrap() = deadline;
                "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            };
            sock.write_all(resp.as_bytes()).await.unwrap();
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/jxl/race.jxl"),
            "thumb_jxl_race",
            dir.path().join("thumb_jxl_race.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    server.await.unwrap();

    let expected = expected_deadline
        .lock()
        .unwrap()
        .expect("server must have installed suppression deadline");
    assert!(matches!(
        out,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(d),
        } if d == expected
    ));
}

#[test]
fn compact_failed_sticker_caches_clears_loading_marker_for_pruned_timed_failures() {
    let t0 = Instant::now();
    let deadline = t0 + Duration::from_secs(1800);
    let mut loading = HashSet::new();
    let mut failures = HashMap::new();
    let mut deadlines = HashMap::new();

    for i in 0..10 {
        let key = format!("thumb_timed_{i}");
        loading.insert(key.clone());
        handle_sticker_fetch_failure_with_deadline(
            &mut loading,
            &mut failures,
            &mut deadlines,
            &key,
            t0,
            true,
            Some(deadline),
        );
    }
    // An unrelated genuinely in-flight request (not in failures) must stay in loading.
    loading.insert("thumb_inflight".to_string());

    compact_failed_sticker_caches(&mut loading, &mut failures, &mut deadlines, 4);

    assert_eq!(failures.len(), 4);
    assert_eq!(deadlines.len(), 4);
    assert!(
        loading.contains("thumb_inflight"),
        "active in-flight key without a failure entry must not be removed"
    );
    for i in 0..10 {
        let key = format!("thumb_timed_{i}");
        if failures.contains_key(&key) {
            assert!(deadlines.contains_key(&key));
            assert!(loading.contains(&key));
        } else {
            assert!(
                !deadlines.contains_key(&key),
                "pruned failure {key} must not retain a deadline"
            );
            assert!(
                !loading.contains(&key),
                "pruned failure {key} must clear its loading marker so it can retry"
            );
        }
    }
}

#[tokio::test]
async fn explicit_retry_bypasses_decode_suppression_for_thumb_and_hd_keys() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let png = sample_png_bytes();
    let png_srv = png.clone();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_srv = hits.clone();

    // Attempts 0 & 1 return corrupt bytes for thumb and hd keys; attempts 2 & 3 return repaired PNGs.
    let server = tokio::spawn(async move {
        for attempt in 0..4 {
            let (mut sock, _) = listener.accept().await.unwrap();
            hits_srv.fetch_add(1, Ordering::SeqCst);
            let mut req_buf = [0u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            let body: &[u8] = if attempt < 2 {
                b"temporarily-corrupt-payload"
            } else {
                &png_srv
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(header.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let thumb_url = format!("http://{addr}/repaired_thumb.png");
    let hd_url = format!("http://{addr}/repaired_hd.png");
    let thumb_cache = dir.path().join("thumb_repaired.png");
    let hd_cache = dir.path().join("hd_repaired.png");

    // 1. Initial automatic fetches fail decode and populate suppression cache.
    let t_fail = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            thumb_url.clone(),
            "thumb_repaired",
            thumb_cache.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        t_fail,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    let h_fail = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            hd_url.clone(),
            "hd_repaired",
            hd_cache.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        h_fail,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // 2. Subsequent automatic fetches remain suppressed without hitting the server.
    let t_auto = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            thumb_url.clone(),
            "thumb_repaired",
            thumb_cache.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        t_auto,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    let h_auto = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            hd_url.clone(),
            "hd_repaired",
            hd_cache.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    assert!(matches!(
        h_auto,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(
        hits.load(Ordering::SeqCst),
        2,
        "automatic requests must stay suppressed during cooldown"
    );

    // 3. Explicit user retries bypass suppression and load the repaired thumb and HD images.
    let t_retry = fetch_and_decode_image_preview_with_client(
        test_retry_params(
            thumb_url,
            "thumb_repaired",
            thumb_cache,
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    match t_retry {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [2, 2]),
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("explicit thumbnail retry must bypass suppression and decode repaired image")
        }
    }
    let h_retry = fetch_and_decode_image_preview_with_client(
        test_retry_params(hd_url, "hd_repaired", hd_cache, failed_cache.clone()),
        || {},
    )
    .await;
    match h_retry {
        ImagePreviewFetchOutcome::Ready(img) => assert_eq!(img.resolution(), [2, 2]),
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("explicit HD retry must bypass suppression and decode repaired image")
        }
    }
    assert_eq!(hits.load(Ordering::SeqCst), 4);
    assert!(failed_cache.lock().unwrap().is_empty());

    // 4. Verify both UI retry actions wire explicit retries for workspace bubbles and image viewer.
    let workspace_src = include_str!("../src/gui/workspace.rs");
    let retry_action = workspace_src
        .find("BubbleAction::RetryMediaFetch { key, url } => {")
        .expect("RetryMediaFetch arm must exist");
    let retry_block = &workspace_src[retry_action..retry_action + 600];
    assert!(
        retry_block.contains("queue_sticker_retry("),
        "workspace RetryMediaFetch must use queue_sticker_retry to bypass suppression"
    );

    let modals_src = include_str!("../src/gui/modals.rs").replace("\r\n", "\n");
    let viewer_retry = modals_src
        .find("Id::new(\"img_viewer_retry\")")
        .and_then(|pos| modals_src[pos..].find("if retry_resp.clicked() {").map(|off| pos + off))
        .expect("image viewer retry button handler must exist");
    let viewer_end = modals_src[viewer_retry..]
        .find("\n                        }\n")
        .map(|off| viewer_retry + off)
        .expect("image viewer retry block must close");
    let viewer_block = &modals_src[viewer_retry..viewer_end];
    assert!(
        viewer_block.contains("request_sticker_image_retry("),
        "image viewer retry must use request_sticker_image_retry for thumbnail key"
    );
    assert!(
        viewer_block.contains("request_hd_texture_with_retry(&viewer.full_url, true)"),
        "image viewer retry must use request_hd_texture_with_retry(..., true) for HD key"
    );

    server.await.unwrap();
}

#[tokio::test]
async fn no_bytes_fetch_failure_preserves_active_suppression_deadline_and_keeps_transient_without_one()
{
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));
    let cache_srv = failed_cache.clone();
    let expected_deadline = Arc::new(Mutex::new(None::<Instant>));
    let deadline_srv = expected_deadline.clone();

    let server = tokio::spawn(async move {
        for attempt in 0..3 {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut req_buf = [0u8; 1024];
            let _ = sock.read(&mut req_buf).await;
            let resp = match attempt {
                0 => {
                    let (_, deadline) = cache_srv
                        .lock()
                        .unwrap()
                        .record_failure_with_deadline("thumb_no_bytes_race", Instant::now());
                    *deadline_srv.lock().unwrap() = deadline;
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                1 => {
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                }
                _ => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            };
            sock.write_all(resp.as_bytes()).await.unwrap();
            let _ = sock.shutdown().await;
        }
    });

    let dir = tempfile::tempdir().unwrap();
    let race_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/race_503.png"),
            "thumb_no_bytes_race",
            dir.path().join("thumb_no_bytes_race.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    let transient_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/plain_503.png"),
            "thumb_no_bytes_transient",
            dir.path().join("thumb_no_bytes_transient.png"),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    let not_found_out = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            format!("http://{addr}/plain_404.png"),
            "thumb_no_bytes_404",
            dir.path().join("thumb_no_bytes_404.png"),
            failed_cache,
        ),
        || {},
    )
    .await;
    server.await.unwrap();

    let expected = expected_deadline
        .lock()
        .unwrap()
        .expect("server must have installed suppression deadline");
    assert!(matches!(
        race_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(d),
        } if d == expected
    ));
    assert!(matches!(
        transient_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: false,
            retry_after: None,
        }
    ));
    assert!(matches!(
        not_found_out,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: None,
        }
    ));
}

#[test]
fn out_of_order_transient_gui_failure_preserves_active_suppression_deadline() {
    let t0 = Instant::now();
    let deadline = t0 + Duration::from_secs(1800);
    let mut loading = HashSet::from([
        "thumb_ooo".to_string(),
        "thumb_post_expiry".to_string(),
    ]);
    let mut failures = HashMap::new();
    let mut deadlines = HashMap::new();

    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_ooo",
        t0,
        true,
        Some(deadline),
    );
    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_ooo",
        t0 + Duration::from_secs(1),
        false,
        None,
    );

    assert_eq!(deadlines.get("thumb_ooo"), Some(&deadline));
    assert!(failures.contains_key("thumb_ooo"));
    assert!(loading.contains("thumb_ooo"));

    assert_eq!(
        expire_sticker_fetch_deadlines(&mut loading, &mut failures, &mut deadlines, deadline),
        1
    );
    assert!(!failures.contains_key("thumb_ooo"));
    assert!(!deadlines.contains_key("thumb_ooo"));
    assert!(!loading.contains("thumb_ooo"));

    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_post_expiry",
        t0,
        true,
        Some(deadline),
    );
    handle_sticker_fetch_failure_with_deadline(
        &mut loading,
        &mut failures,
        &mut deadlines,
        "thumb_post_expiry",
        deadline + Duration::from_secs(1),
        false,
        None,
    );
    assert!(!deadlines.contains_key("thumb_post_expiry"));
    assert_eq!(
        failures.get("thumb_post_expiry").map(|&(attempts, _)| attempts),
        Some(1)
    );
}

#[tokio::test]
async fn local_photo_preview_resizes_recovers_from_cache_and_suppresses_unrecoverable_corruption() {
    let temp = tempfile::tempdir().expect("tempdir");
    let failed_cache = Arc::new(Mutex::new(FailedImageDecodeCache::new(
        16,
        Duration::from_secs(1800),
    )));

    // 1. Large local photo decodes to chat preview size at 1.0 ppp and saves a <= 720px copy.
    let original_path = temp.path().join("sent_large.png");
    let cache_path = temp.path().join("thumb_local_reconcile.png");
    let large_png = sample_png_bytes_sized(1440, 1080);
    std::fs::write(&original_path, &large_png).expect("write large local photo");

    let local_url = format!("local://{}", original_path.display());
    let first = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            local_url.clone(),
            "thumb_local_reconcile",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    let (expected_w, expected_h) = chat_preview_size(1440, 1080, 1.0);
    match first {
        ImagePreviewFetchOutcome::Ready(img) => {
            assert_eq!(img.resolution(), [expected_w as usize, expected_h as usize]);
        }
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("expected large local photo to decode");
        }
    }
    let (saved_w, saved_h) = image::image_dimensions(&cache_path).expect("saved local copy dims");
    assert!(saved_w <= 720 && saved_h <= 720);
    assert!(
        saved_w > expected_w || saved_h > expected_h,
        "saved copy ({saved_w}x{saved_h}) should keep higher resolution than bubble preview ({expected_w}x{expected_h})"
    );

    // 2. Corrupting the original falls back to the saved copy; view_ key serves it without bubble downscaling.
    std::fs::write(&original_path, b"corrupted-after-send").expect("corrupt local original");
    let recovered = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            local_url,
            "thumb_local_reconcile",
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    match recovered {
        ImagePreviewFetchOutcome::Ready(img) => {
            assert_eq!(img.resolution(), [expected_w as usize, expected_h as usize]);
        }
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("expected corrupted original to recover from saved cache_path copy");
        }
    }

    let viewer_key = viewer_preview_key("thumb_local_reconcile");
    let viewer_img = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            SAVED_PREVIEW_URL.to_string(),
            &viewer_key,
            cache_path.clone(),
            failed_cache.clone(),
        ),
        || {},
    )
    .await;
    match viewer_img {
        ImagePreviewFetchOutcome::Ready(img) => {
            assert_eq!(img.resolution(), [saved_w as usize, saved_h as usize]);
        }
        ImagePreviewFetchOutcome::Failed { .. } => {
            panic!("expected viewer preview key to load saved copy via SAVED_PREVIEW_URL");
        }
    }

    // 3. Corrupted local photo without a valid saved copy suppresses repeated decodes and keeps cache_path.
    let broken_original = temp.path().join("broken_original.png");
    let broken_cache = temp.path().join("thumb_local_broken.png");
    std::fs::write(&broken_original, b"not-a-valid-image").expect("write corrupt local file");
    std::fs::write(&broken_cache, b"also-corrupt").expect("write corrupt cache file");
    let broken_url = format!("local://{}", broken_original.display());
    let logs = Arc::new(AtomicUsize::new(0));

    let logs_first = logs.clone();
    let fail_first = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            broken_url.clone(),
            "thumb_local_broken",
            broken_cache.clone(),
            failed_cache.clone(),
        ),
        move || {
            logs_first.fetch_add(1, Ordering::Relaxed);
        },
    )
    .await;
    assert!(matches!(
        fail_first,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(logs.load(Ordering::Relaxed), 1);
    assert!(broken_cache.exists(), "existing cache_path must not be deleted for local photo");

    let logs_second = logs.clone();
    let fail_second = fetch_and_decode_image_preview_with_client(
        test_fetch_params(
            broken_url,
            "thumb_local_broken",
            broken_cache.clone(),
            failed_cache,
        ),
        move || {
            logs_second.fetch_add(1, Ordering::Relaxed);
        },
    )
    .await;
    assert!(matches!(
        fail_second,
        ImagePreviewFetchOutcome::Failed {
            permanent: true,
            retry_after: Some(_),
        }
    ));
    assert_eq!(logs.load(Ordering::Relaxed), 1);
    assert!(broken_cache.exists());
}
