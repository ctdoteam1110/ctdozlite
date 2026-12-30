use std::collections::BTreeMap;
use std::io::Write;
use zalo_rust::extension_manifest::{ExtensionPermission, ExtensionTier};
use zalo_rust::extension_store::{
    app_version_satisfies_min, install_extension_archive, is_allowed_store_url, sha256_hex,
    uninstall_extension, version_is_newer, PlatformPackage, StoreEntry, StoreIndex,
};

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut zw = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opt = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zw.start_file(*name, opt).unwrap();
            zw.write_all(data).unwrap();
        }
        zw.finish().unwrap();
    }
    buf
}

fn sample_entry(id: &str, archive: &[u8]) -> StoreEntry {
    StoreEntry {
        id: id.into(),
        name: "Demo".into(),
        version: "1.0.0".into(),
        author: "Dev".into(),
        description: "Test".into(),
        tier: ExtensionTier::Declarative,
        permissions: vec![],
        download_url: "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/demo.zip"
            .into(),
        sha256: sha256_hex(archive),
        preview_colors: vec![],
        ..Default::default()
    }
}

#[test]
fn store_url_allowlist_blocks_non_github_and_plain_http() {
    assert!(is_allowed_store_url(
        "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/extensions.json"
    ));
    assert!(is_allowed_store_url(
        "https://objects.githubusercontent.com/pkg.zip"
    ));
    assert!(!is_allowed_store_url(
        "http://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/extensions.json"
    ));
    assert!(!is_allowed_store_url("https://evil.example.com/pkg.zip"));
}

#[test]
fn store_install_rejects_zip_slip_and_bad_sha256() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");

    let good_zip = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo"}"#,
    )]);
    let mut bad_sha = sample_entry("demo", &good_zip);
    bad_sha.sha256 = "0".repeat(64);
    assert!(install_extension_archive(&ext_dir, &bad_sha, &good_zip).is_err());

    let slip_zip = build_zip(&[
        (
            "manifest.json",
            br#"{"manifest_version":1,"id":"slip","name":"Slip"}"#,
        ),
        ("../escape.txt", b"pwn"),
    ]);
    let slip_entry = sample_entry("slip", &slip_zip);
    let err = install_extension_archive(&ext_dir, &slip_entry, &slip_zip).unwrap_err();
    assert!(err.contains("zip-slip"), "{err}");
    assert!(!ext_dir.join("escape.txt").exists());
}

#[test]
fn store_update_preserves_existing_storage_json() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");

    let v1 = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"1.0.0"}"#,
    )]);
    let installed = install_extension_archive(&ext_dir, &sample_entry("demo", &v1), &v1).unwrap();
    std::fs::write(installed.join("storage.json"), r#"{"token":"kept"}"#).unwrap();

    let v2 = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"2.0.0"}"#,
    )]);
    install_extension_archive(&ext_dir, &sample_entry("demo", &v2), &v2).unwrap();
    let kept = std::fs::read_to_string(installed.join("storage.json")).unwrap();
    assert!(kept.contains("kept"));

    uninstall_extension(&ext_dir, "demo").unwrap();
    assert!(!installed.exists());
}

#[test]
fn store_install_rejects_manifest_id_mismatch_tier_and_permission_escalation_with_rollback() {
    let tmp = tempfile::tempdir().unwrap();
    let ext_dir = tmp.path().join("extensions");

    let v1 = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"1.0.0","tier":"declarative","permissions":[]}"#,
    )]);
    let installed = install_extension_archive(&ext_dir, &sample_entry("demo", &v1), &v1).unwrap();
    std::fs::write(installed.join("storage.json"), r#"{"token":"kept"}"#).unwrap();

    let wrong_id = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"evil","name":"Evil","version":"2.0.0"}"#,
    )]);
    assert!(install_extension_archive(&ext_dir, &sample_entry("demo", &wrong_id), &wrong_id).is_err());

    let tier_bump = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"2.0.0","tier":"sidecar","runtime":{"command":"python"}}"#,
    )]);
    assert!(install_extension_archive(&ext_dir, &sample_entry("demo", &tier_bump), &tier_bump).is_err());

    let perm_bump = build_zip(&[(
        "manifest.json",
        br#"{"manifest_version":1,"id":"demo","name":"Demo","version":"2.0.0","tier":"declarative","permissions":["network"]}"#,
    )]);
    let mut entry_no_net = sample_entry("demo", &perm_bump);
    entry_no_net.permissions = vec![ExtensionPermission::UiToast];
    assert!(install_extension_archive(&ext_dir, &entry_no_net, &perm_bump).is_err());

    let bad_json = build_zip(&[("manifest.json", b"{not valid json")]);
    assert!(install_extension_archive(&ext_dir, &sample_entry("demo", &bad_json), &bad_json).is_err());

    let kept_manifest = std::fs::read_to_string(installed.join("manifest.json")).unwrap();
    assert!(kept_manifest.contains("\"version\":\"1.0.0\""));
    let kept_storage = std::fs::read_to_string(installed.join("storage.json")).unwrap();
    assert!(kept_storage.contains("kept"));
}

#[test]
fn store_platform_packages_selects_matching_os_and_falls_back_cleanly() {
    let mut platform_packages = BTreeMap::new();
    platform_packages.insert(
        "windows-x86_64".to_string(),
        PlatformPackage {
            download_url: "https://github.com/owner/repo/releases/download/v1.0.0/win.zip".into(),
            sha256: "a".repeat(64),
        },
    );
    platform_packages.insert(
        "linux-x86_64".to_string(),
        PlatformPackage {
            download_url: "https://github.com/owner/repo/releases/download/v1.0.0/linux.zip".into(),
            sha256: "b".repeat(64),
        },
    );
    let sidecar_entry = StoreEntry {
        id: "native-tool".into(),
        name: "Native Tool".into(),
        version: "1.0.0".into(),
        tier: ExtensionTier::Sidecar,
        platform_packages,
        ..Default::default()
    };
    assert!(sidecar_entry.has_valid_sources());
    assert_eq!(
        sidecar_entry.resolve_package_for("windows-x86_64").map(|(u, _)| u),
        Some("https://github.com/owner/repo/releases/download/v1.0.0/win.zip")
    );
    assert_eq!(
        sidecar_entry.resolve_package_for("linux-x86_64").map(|(u, _)| u),
        Some("https://github.com/owner/repo/releases/download/v1.0.0/linux.zip")
    );
    assert!(sidecar_entry.resolve_package_for("macos-aarch64").is_none());

    let cross = sample_entry("demo", b"zip");
    assert_eq!(
        cross.resolve_package_for("macos-aarch64").map(|(u, _)| u),
        Some("https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/demo.zip")
    );
}

#[test]
fn store_semver_comparison_and_min_app_version_checks() {
    assert!(version_is_newer("1.1.0", "1.0.0"));
    assert!(version_is_newer("v2.0", "1.9.9"));
    assert!(!version_is_newer("1.0.0", "1.0.0"));
    assert!(!version_is_newer("0.9.9", "1.0.0"));
    assert!(app_version_satisfies_min("0.2.1-beta3", "0.2.1"));
    assert!(app_version_satisfies_min("0.2.1", ""));
    assert!(!app_version_satisfies_min("0.2.0", "0.2.1"));
}

#[test]
fn committed_registry_extensions_json_parses_cleanly() {
    let raw = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/registry/extensions.json"
    ))
    .expect("read registry/extensions.json");
    let idx: StoreIndex = serde_json::from_str(&raw).expect("parse registry/extensions.json");
    assert_eq!(idx.schema_version, 1);
    assert!(!idx.extensions.is_empty());
    for entry in &idx.extensions {
        assert!(zalo_rust::theme_plugin::is_valid_plugin_id(&entry.id));
        assert!(entry.has_valid_sources(), "invalid source for {}", entry.id);
    }
}
