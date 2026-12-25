#!/usr/bin/env python3
"""Package a built Xianting binary into a Gizlet OS Schema-1 .gzl archive."""

import argparse
import hashlib
import json
import os
import stat
import zipfile


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--id", default="io.gizlet.xianting")
    parser.add_argument("--name", default="弦庭")
    parser.add_argument("--version", required=True)
    parser.add_argument("--target", required=True)
    parser.add_argument("--tier", default="lite")
    parser.add_argument("--entry", required=True)
    parser.add_argument("--binary", required=True)
    parser.add_argument("--out-dir", default="dist")
    args = parser.parse_args()

    version = args.version.lstrip("v")
    os.makedirs(args.out_dir, exist_ok=True)
    out_name = f"{args.id}-{version}-{args.target}-{args.tier}.gzl"
    out_path = os.path.join(args.out_dir, out_name)

    with open(args.binary, "rb") as f:
        bin_bytes = f.read()

    manifest = {
        "schema": 1,
        "id": args.id,
        "name": args.name,
        "version": version,
        "category": "game",
        "description": "面向低性能掌机的原生 3v3 MOBA：纯十字键+ABXY零瞄准走位博弈、最大生命值仇恨与2×2×2技能质变。",
        "color": "#2d7ff9",
        "runtime": 1,
        "target": args.target,
        "tier": args.tier,
        "entry": args.entry,
    }
    manifest_bytes = (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8")

    files = {
        "manifest.json": manifest_bytes,
        args.entry: bin_bytes,
    }
    checksum_lines = [
        f"{sha256_bytes(data)}  {path}"
        for path, data in sorted(files.items())
    ]
    checksums_bytes = ("\n".join(checksum_lines) + "\n").encode("utf-8")

    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, allowZip64=False) as zf:
        for path, data in sorted(files.items()):
            info = zipfile.ZipInfo(path)
            info.compress_type = zipfile.ZIP_DEFLATED
            if path == args.entry and not path.endswith(".exe"):
                info.external_attr = (stat.S_IFREG | 0o755) << 16
            else:
                info.external_attr = (stat.S_IFREG | 0o644) << 16
            zf.writestr(info, data)
        cs_info = zipfile.ZipInfo("CHECKSUMS")
        cs_info.compress_type = zipfile.ZIP_DEFLATED
        cs_info.external_attr = (stat.S_IFREG | 0o644) << 16
        zf.writestr(cs_info, checksums_bytes)

    print(f"Packed {out_path} ({os.path.getsize(out_path)} bytes)")


if __name__ == "__main__":
    main()
