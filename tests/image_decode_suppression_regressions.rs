use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use zalo_rust::gui::{
    decode_image_with_fallback, decode_preview_with_suppression,
    fetch_and_decode_image_preview_with_client, is_failed_decode_suppressed,
    FailedImageDecodeCache, ImageBytesSource, ImagePreviewFetchOutcome, ImagePreviewFetchParams,
    PreviewDecodeOutcome, PreviewDecodeRequest,
};

fn sample_png_bytes() -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba([0x12, 0x34, 0x56, 0xff]));
    let mut cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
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
    assert!(matches!(
        first,
        PreviewDecodeOutcome::Failed {
            permanent: true,
            should_log: true,
        }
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
    assert!(matches!(second, PreviewDecodeOutcome::Suppressed));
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
        }
    ));
    assert!(is_failed_decode_suppressed(
        &cache,
        "thumb_recover",
        t0 + Duration::from_secs(59)
    ));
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
    assert!(matches!(
        out1,
        ImagePreviewFetchOutcome::Failed { permanent: true }
    ));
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
        ImagePreviewFetchOutcome::Failed { permanent: true }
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
        ImagePreviewFetchOutcome::Failed { permanent: true }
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
        ImagePreviewFetchOutcome::Failed { permanent: true }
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
        ImagePreviewFetchOutcome::Failed { permanent: false }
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
        ImagePreviewFetchOutcome::Failed { permanent: false }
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
        ImagePreviewFetchOutcome::Failed { permanent: true }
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
        ImagePreviewFetchOutcome::Failed { permanent: true }
    ));
    assert_eq!(logs.load(Ordering::SeqCst), 1);
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    server.await.unwrap();
}
