#!/usr/bin/env python3
"""Package a built Starisle (星屿战纪) binary or web bundle into a Gizlet OS Schema-1 .gzl archive."""

import argparse
import hashlib
import json
import os
import stat
import sys
import zipfile
from pathlib import Path


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--id", default="io.gizlet.xianting")
    parser.add_argument("--name", default="星屿战纪")
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--tier", default="lite", choices=["lite", "full"])
    parser.add_argument("--entry", required=True)
    parser.add_argument("--binary", help="Single executable binary to pack at --entry")
    parser.add_argument("--dir", help="Directory bundle (e.g. dist/web) to pack recursively")
    parser.add_argument("--out-dir", default="dist")
    args = parser.parse_args()

    if bool(args.binary) == bool(args.dir):
        sys.exit("error: specify exactly one of --binary or --dir")

    version = args.version.lstrip("v")
    entry = args.entry.replace("\\", "/").lstrip("/")
    os.makedirs(args.out_dir, exist_ok=True)
    out_name = f"{args.id}-{version}-{args.target}-{args.tier}.gzl"
    out_path = os.path.join(args.out_dir, out_name)

    manifest = {
        "schema": 1,
        "id": args.id,
        "name": args.name,
        "version": version,
        "category": "game",
        "description": "面向低性能掌机的 16-bit 像素风 3v3 浮空岛 MOBA：纯十字键+ABXY零瞄准走位博弈、最大生命值仇恨与 2×2×2 技能质变。",
        "color": "#2d7ff9",
        "runtime": 1,
        "target": args.target,
        "tier": args.tier,
        "entry": entry,
    }
    manifest_bytes = (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8")

    files: dict[str, tuple[bytes, int]] = {
        "manifest.json": (manifest_bytes, 0o644),
    }

    if args.dir:
        root = Path(args.dir)
        if not root.is_dir():
            sys.exit(f"error: directory not found: {root}")
        if not (root / entry).is_file():
            sys.exit(f"error: entry file not found in {root}: {entry}")
        for p in sorted(root.rglob("*")):
            if p.is_symlink():
                sys.exit(f"error: symlinks are forbidden in .gzl archives: {p}")
            if p.is_file():
                rel = p.relative_to(root).as_posix()
                if rel in ("manifest.json", "CHECKSUMS"):
                    continue
                files[rel] = (p.read_bytes(), 0o644)
    else:
        bpath = Path(args.binary)
        if not bpath.is_file():
            sys.exit(f"error: binary not found: {bpath}")
        if bpath.is_symlink():
            sys.exit(f"error: symlinks are forbidden in .gzl archives: {bpath}")
        mode = 0o644 if entry.endswith(".exe") else 0o755
        files[entry] = (bpath.read_bytes(), mode)

    checksum_lines = [
        f"{sha256_bytes(data)}  {path}"
        for path, (data, _) in sorted(files.items())
    ]
    checksums_bytes = ("\n".join(checksum_lines) + "\n").encode("utf-8")

    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, allowZip64=False) as zf:
        for path, (data, mode) in sorted(files.items()):
            info = zipfile.ZipInfo(path)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | mode) << 16
            zf.writestr(info, data)
        cs_info = zipfile.ZipInfo("CHECKSUMS")
        cs_info.compress_type = zipfile.ZIP_DEFLATED
        cs_info.create_system = 3
        cs_info.external_attr = (stat.S_IFREG | 0o644) << 16
        zf.writestr(cs_info, checksums_bytes)

    print(f"Packed {out_path} ({os.path.getsize(out_path)} bytes, {len(files) + 1} files)")


if __name__ == "__main__":
    main()
