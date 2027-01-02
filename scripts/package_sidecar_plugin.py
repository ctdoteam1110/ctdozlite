#!/usr/bin/env python3
"""Package a Tier-2 sidecar plugin directory into a deterministic .zip archive and print SHA-256."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import subprocess
import sys
import zipfile
from pathlib import Path


def detect_platform_key() -> str:
    sys_name = platform.system().lower()
    arch = platform.machine().lower()
    if arch in ("amd64", "x86_64"):
        arch_norm = "x86_64"
    elif arch in ("arm64", "aarch64"):
        arch_norm = "arm64"
    else:
        arch_norm = arch
    if sys_name.startswith("win"):
        return f"windows-{arch_norm}"
    if sys_name == "darwin":
        return f"macos-{arch_norm}"
    return f"linux-{arch_norm}"


def main() -> int:
    parser = argparse.ArgumentParser(description="Build & package a Tier-2 sidecar plugin .zip")
    parser.add_argument("--plugin-dir", default="plugins/board-games", help="Plugin crate directory")
    parser.add_argument("--out-dir", default="dist/plugins", help="Output directory for .zip")
    parser.add_argument("--platform", default=detect_platform_key(), help="Target platform key")
    parser.add_argument("--binary", default="", help="Prebuilt binary path (skips cargo build)")
    parser.add_argument("--install-to", default="", help="Optional local folder to unpack directly")
    args = parser.parse_args()

    plugin_dir = Path(args.plugin_dir).resolve()
    manifest_path = plugin_dir / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    plugin_id = manifest["id"]
    version = manifest["version"]
    bin_rel = manifest["runtime"]["command"].lstrip("./")
    is_win = args.platform.startswith("windows-")
    bin_name = Path(bin_rel).name + (".exe" if is_win and not bin_rel.endswith(".exe") else "")

    if args.binary:
        built_bin = Path(args.binary).resolve()
    else:
        manifest_toml = str(plugin_dir / "Cargo.toml")
        cmd = ["cargo", "build", "--release", "--manifest-path", manifest_toml, "-j", "1"]
        subprocess.run(cmd, check=True)
        meta_raw = subprocess.check_output(
            ["cargo", "metadata", "--no-deps", "--format-version", "1", "--manifest-path", manifest_toml],
            text=True,
        )
        target_dir = Path(json.loads(meta_raw)["target_directory"])
        built_bin = target_dir / "release" / bin_name

    if not built_bin.is_file():
        print(f"ERROR: built binary not found: {built_bin}", file=sys.stderr)
        return 1

    out_dir = Path(args.out_dir).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)
    zip_path = out_dir / f"{plugin_id}-{version}-{args.platform}.zip"

    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        zf.write(manifest_path, "manifest.json")
        info = zipfile.ZipInfo(f"bin/{bin_name}")
        info.compress_type = zipfile.ZIP_DEFLATED
        info.external_attr = (0o755 << 16)
        zf.writestr(info, built_bin.read_bytes())

    digest = hashlib.sha256(zip_path.read_bytes()).hexdigest()
    size_kb = zip_path.stat().st_size / 1024.0
    print(f"Packaged: {zip_path} ({size_kb:.1f} KiB)")
    print(f"Platform: {args.platform}")
    print(f"SHA-256:  {digest}")

    if args.install_to:
        install_dir = Path(args.install_to).resolve()
        install_dir.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(zip_path, "r") as zf:
            zf.extractall(install_dir)
        installed_bin = install_dir / "bin" / bin_name
        if not is_win and installed_bin.exists():
            os.chmod(installed_bin, 0o755)
        print(f"Installed locally to: {install_dir}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
