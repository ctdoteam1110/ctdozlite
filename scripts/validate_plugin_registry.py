#!/usr/bin/env python3
"""Validate registry/extensions.json and enforce zero new binary bloat in git."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
from pathlib import Path, PurePosixPath
import re
import stat
import sys
import urllib.error
import urllib.parse
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parent.parent
REGISTRY_PATH = ROOT / "registry" / "extensions.json"
LEGACY_PACKAGES_DIR = ROOT / "registry" / "packages"
LEGACY_ZIP_ALLOWLIST = {
    "cyberpunk-neon.zip",
    "halloween-night.zip",
    "quick-replies-vi.zip",
}

ALLOWED_HOSTS = {
    "raw.githubusercontent.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
}
ALLOWED_TIERS = {"declarative", "sidecar"}
ALLOWED_PERMISSIONS = {
    "ui.tab",
    "ui.toast",
    "storage.local",
    "network",
    "chat.read_current",
    "chat.send_draft",
}
ALLOWED_PLATFORMS = {
    "windows-x86_64",
    "windows-aarch64",
    "linux-x86_64",
    "linux-aarch64",
    "macos-aarch64",
    "macos-x86_64",
}

PLUGIN_ID_RE = re.compile(r"^[a-z0-9][a-z0-9_-]{0,47}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
SEMVER_RE = re.compile(r"^[vV]?\d+\.\d+(?:\.\d+)?(?:[-+][0-9A-Za-z.-]+)?$")

MAX_ARCHIVE_BYTES = 5 * 1024 * 1024
MAX_UNPACKED_BYTES = 16 * 1024 * 1024
MAX_REDIRECTS = 5


def is_allowed_url(url: str) -> bool:
    try:
        parsed = urllib.parse.urlparse(url.strip())
    except ValueError:
        return False
    return parsed.scheme == "https" and (parsed.hostname or "").lower() in ALLOWED_HOSTS


class AllowlistedRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not is_allowed_url(newurl):
            raise urllib.error.URLError(f"redirect to untrusted host blocked: {newurl}")
        hops = getattr(req, "_redirect_hops", 0) + 1
        if hops > MAX_REDIRECTS:
            raise urllib.error.URLError("too many redirects")
        next_req = super().redirect_request(req, fp, code, msg, headers, newurl)
        if next_req is not None:
            next_req._redirect_hops = hops
        return next_req


def fetch_bounded_bytes(url: str) -> bytes:
    if not is_allowed_url(url):
        raise ValueError(f"URL not on allowlisted HTTPS GitHub hosts: {url}")
    opener = urllib.request.build_opener(AllowlistedRedirectHandler())
    req = urllib.request.Request(url, headers={"User-Agent": "ctdozlite-registry-validator/1.0"})
    with opener.open(req, timeout=20) as resp:
        if resp.status < 200 or resp.status >= 300:
            raise ValueError(f"HTTP {resp.status} for {url}")
        content_len = resp.headers.get("Content-Length")
        if content_len and content_len.isdigit() and int(content_len) > MAX_ARCHIVE_BYTES:
            raise ValueError(f"Archive exceeds 5 MiB Content-Length cap: {url}")
        chunks: list[bytes] = []
        total = 0
        while True:
            chunk = resp.read(65536)
            if not chunk:
                break
            total += len(chunk)
            if total > MAX_ARCHIVE_BYTES:
                raise ValueError(f"Archive exceeds 5 MiB cap: {url}")
            chunks.append(chunk)
        return b"".join(chunks)


def inspect_archive(entry: dict, expected_sha: str, data: bytes, label: str) -> list[str]:
    errors: list[str] = []
    if not data or len(data) > MAX_ARCHIVE_BYTES:
        return [f"{label}: archive empty or > 5 MiB ({len(data)} bytes)"]
    actual_sha = hashlib.sha256(data).hexdigest()
    if actual_sha != expected_sha.lower():
        return [f"{label}: sha256 mismatch (expected {expected_sha}, got {actual_sha})"]
    try:
        zf = zipfile.ZipFile(io.BytesIO(data))
    except zipfile.BadZipFile as exc:
        return [f"{label}: invalid zip archive ({exc})"]

    total_unpacked = 0
    manifest_bytes: bytes | None = None
    with zf:
        for info in zf.infolist():
            name = info.filename
            mode = (info.external_attr >> 16) & 0xFFFF
            if stat.S_ISLNK(mode):
                errors.append(f"{label}: symlink forbidden in archive ({name})")
                continue
            p = PurePosixPath(name.replace("\\", "/"))
            if p.is_absolute() or ".." in p.parts or re.match(r"^[A-Za-z]:", name):
                errors.append(f"{label}: zip-slip path forbidden ({name})")
                continue
            if info.is_dir():
                continue
            total_unpacked += info.file_size
            if total_unpacked > MAX_UNPACKED_BYTES:
                errors.append(f"{label}: unpacked size exceeds 16 MiB cap")
                break
            raw = zf.read(info)
            if name in ("manifest.json", "./manifest.json"):
                manifest_bytes = raw

    if manifest_bytes is None:
        errors.append(f"{label}: missing root manifest.json")
        return errors

    try:
        manifest = json.loads(manifest_bytes.decode("utf-8"))
    except (UnicodeDecodeError, json.JSONDecodeError) as exc:
        errors.append(f"{label}: invalid manifest.json ({exc})")
        return errors

    if not isinstance(manifest, dict):
        errors.append(f"{label}: manifest.json must be an object")
        return errors
    if manifest.get("manifest_version") != 1:
        errors.append(f"{label}: manifest_version must be 1")
    if manifest.get("id") != entry["id"]:
        errors.append(f"{label}: manifest.id {manifest.get('id')!r} != entry.id {entry['id']!r}")
    manifest_tier = manifest.get("tier", "declarative")
    if manifest_tier != entry.get("tier", "declarative"):
        errors.append(f"{label}: manifest.tier {manifest_tier!r} != entry.tier {entry.get('tier')!r}")
    manifest_perms = set(manifest.get("permissions", []))
    entry_perms = set(entry.get("permissions", []))
    if not manifest_perms.issubset(entry_perms):
        extra = sorted(manifest_perms - entry_perms)
        errors.append(f"{label}: manifest declares undeclared permissions {extra}")
    return errors


def check_no_new_repo_zips() -> list[str]:
    if not LEGACY_PACKAGES_DIR.exists():
        return []
    errors: list[str] = []
    for path in sorted(LEGACY_PACKAGES_DIR.iterdir()):
        if path.is_file() and path.suffix.lower() == ".zip" and path.name not in LEGACY_ZIP_ALLOWLIST:
            errors.append(
                f"registry/packages/{path.name}: do not commit new plugin .zip binaries to git; "
                "host them on GitHub Releases and reference download_url + sha256 in registry/extensions.json"
            )
    return errors


def validate_schema(doc: object) -> tuple[list[dict], list[str]]:
    errors: list[str] = []
    if not isinstance(doc, dict):
        return [], ["registry root must be a JSON object"]
    if doc.get("schema_version") != 1:
        errors.append(f"schema_version must be 1 (got {doc.get('schema_version')!r})")
    exts = doc.get("extensions")
    if not isinstance(exts, list) or not exts:
        return [], errors + ["extensions must be a non-empty list"]

    seen_ids: set[str] = set()
    valid_entries: list[dict] = []
    for idx, entry in enumerate(exts):
        if not isinstance(entry, dict):
            errors.append(f"extensions[{idx}] must be an object")
            continue
        eid = entry.get("id", "")
        if not isinstance(eid, str) or not PLUGIN_ID_RE.match(eid):
            errors.append(f"extensions[{idx}]: invalid id {eid!r}")
            continue
        if eid in seen_ids:
            errors.append(f"duplicate plugin id {eid!r}")
            continue
        seen_ids.add(eid)
        for field in ("name", "version", "author"):
            val = entry.get(field)
            if not isinstance(val, str) or not val.strip():
                errors.append(f"{eid}: missing or empty '{field}'")
        if isinstance(entry.get("version"), str) and not SEMVER_RE.match(entry["version"].strip()):
            errors.append(f"{eid}: invalid semver version {entry['version']!r}")
        min_ver = entry.get("min_app_version", "")
        if min_ver and (not isinstance(min_ver, str) or not SEMVER_RE.match(min_ver.strip())):
            errors.append(f"{eid}: invalid min_app_version {min_ver!r}")
        tier = entry.get("tier", "declarative")
        if tier not in ALLOWED_TIERS:
            errors.append(f"{eid}: invalid tier {tier!r}")
        perms = entry.get("permissions", [])
        if not isinstance(perms, list) or any(p not in ALLOWED_PERMISSIONS for p in perms):
            errors.append(f"{eid}: invalid permissions {perms!r}")
        homepage = entry.get("homepage", "")
        if homepage and (not isinstance(homepage, str) or not is_allowed_url(homepage)):
            errors.append(f"{eid}: homepage must be an allowlisted HTTPS GitHub URL ({homepage!r})")

        top_url = str(entry.get("download_url", "")).strip()
        top_sha = str(entry.get("sha256", "")).strip().lower()
        plat = entry.get("platform_packages", {})
        if not isinstance(plat, dict):
            errors.append(f"{eid}: platform_packages must be an object")
            plat = {}
        if not top_url and not plat:
            errors.append(f"{eid}: must specify download_url+sha256 or platform_packages")
        if top_url or top_sha:
            if not is_allowed_url(top_url):
                errors.append(f"{eid}: download_url must be an allowlisted HTTPS GitHub URL ({top_url!r})")
            if not SHA256_RE.match(top_sha):
                errors.append(f"{eid}: sha256 must be 64 lowercase hex chars ({top_sha!r})")
        for key, pkg in plat.items():
            if key not in ALLOWED_PLATFORMS:
                errors.append(f"{eid}: unsupported platform_packages key {key!r}")
                continue
            if not isinstance(pkg, dict):
                errors.append(f"{eid}.platform_packages[{key}]: must be an object")
                continue
            purl = str(pkg.get("download_url", "")).strip()
            psha = str(pkg.get("sha256", "")).strip().lower()
            if not is_allowed_url(purl):
                errors.append(f"{eid}.platform_packages[{key}]: untrusted download_url {purl!r}")
            if not SHA256_RE.match(psha):
                errors.append(f"{eid}.platform_packages[{key}]: invalid sha256 {psha!r}")
        valid_entries.append(entry)
    return valid_entries, errors


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate ctdozlite plugin registry.")
    parser.add_argument("--offline", action="store_true", help="Verify local legacy zips in registry/packages/.")
    parser.add_argument("--verify-downloads", action="store_true", help="Download and verify all HTTPS archive URLs.")
    args = parser.parse_args()

    errors = check_no_new_repo_zips()
    try:
        doc = json.loads(REGISTRY_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        print(f"[FAIL] Cannot read {REGISTRY_PATH}: {exc}", file=sys.stderr)
        return 1

    entries, schema_errors = validate_schema(doc)
    errors.extend(schema_errors)

    if args.offline:
        for entry in entries:
            url = str(entry.get("download_url", "")).strip()
            prefix = "https://raw.githubusercontent.com/ctdoteam1110/ctdozlite/main/registry/packages/"
            if url.startswith(prefix):
                filename = url[len(prefix):]
                local_zip = LEGACY_PACKAGES_DIR / filename
                if not local_zip.is_file():
                    errors.append(f"{entry['id']}: missing local legacy archive {local_zip}")
                else:
                    errors.extend(
                        inspect_archive(
                            entry,
                            str(entry.get("sha256", "")).strip().lower(),
                            local_zip.read_bytes(),
                            f"offline:{entry['id']}",
                        )
                    )

    if args.verify_downloads:
        for entry in entries:
            top_url = str(entry.get("download_url", "")).strip()
            top_sha = str(entry.get("sha256", "")).strip().lower()
            if top_url and top_sha:
                try:
                    data = fetch_bounded_bytes(top_url)
                    errors.extend(inspect_archive(entry, top_sha, data, f"download:{entry['id']}"))
                except Exception as exc:
                    errors.append(f"download:{entry['id']}: {exc}")
            plat = entry.get("platform_packages", {})
            if isinstance(plat, dict):
                for key, pkg in plat.items():
                    if not isinstance(pkg, dict):
                        continue
                    purl = str(pkg.get("download_url", "")).strip()
                    psha = str(pkg.get("sha256", "")).strip().lower()
                    if purl and psha:
                        try:
                            data = fetch_bounded_bytes(purl)
                            errors.extend(
                                inspect_archive(entry, psha, data, f"download:{entry['id']}[{key}]")
                            )
                        except Exception as exc:
                            errors.append(f"download:{entry['id']}[{key}]: {exc}")

    if errors:
        for err in errors:
            print(f"[FAIL] {err}", file=sys.stderr)
        return 1

    print(
        f"[PASS] Plugin registry valid ({len(entries)} entries, "
        f"offline={args.offline}, verify_downloads={args.verify_downloads})."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
