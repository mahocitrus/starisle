#!/usr/bin/env python3
"""Build the browser-playable web package source tree in dist/web.

The game code is the same Python source that runs on Gizlet OS.  Pyodide
(CPython 3.13 for wasm) and its pygame-ce wheel are pinned here and cached in
build/web-vendor so CI and offline rebuilds use identical bytes.  The built
page fetches only its own files plus gizlet-input from /sdk/input/.
"""

from __future__ import annotations

import hashlib
import json
import os
import shutil
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist" / "web"
CACHE = ROOT / "build" / "web-vendor"

PYODIDE_VERSION = "0.29.3"
PYODIDE_BASE = f"https://cdn.jsdelivr.net/pyodide/v{PYODIDE_VERSION}/full/"
PYODIDE_FILES = {
    "pyodide.mjs": "23213d27e9dacbda6f25f955fb38dabfc40ada082c04ee253047ea5dddcaa3b5",
    "pyodide.asm.js": "1263f02b5b26099b96112378156f242dd98b39a8201ba7765e5fe3d455c5ce91",
    "pyodide.asm.wasm": "e2f4ee75b325e35eb31bfb8c613d4dd5098f5502c156a97847686875b5025480",
    "python_stdlib.zip": "4298b6ee445cb724c3973437da47789752b9e6ff4e26619026b283ec801fc46b",
    "pyodide-lock.json": "3256ffc76388de0e37f4b34d42ab484268d1afc675179ff97b2a5bb14f84ccac",
    "pygame_ce-2.5.6.dev2-cp313-cp313-pyodide_2025_0_wasm32.whl": "d7c52caf092288b6f813d8cf4c07edd98b47cc67385bc377147a8e5e12310872",
}
PYGAME_WHEEL = "pygame_ce-2.5.6.dev2-cp313-cp313-pyodide_2025_0_wasm32.whl"

SDK_VERSION = "2.1.0"
SDK_FILES = {
    "1.js": ("https://gizlet.io/sdk/input/1.js", "525c1786613179e1f5f4bd0c6c9cb4cd74a642b9eca726b03037550a85f5eb54"),
    "2.1.0/index.js": ("https://gizlet.io/sdk/input/2.1.0/index.js", "4a2c7b3d9c44cc955cd9587bf9309d883471d56869fc90df54fe48d1550a390f"),
    "2.1.0/guest.js": ("https://gizlet.io/sdk/input/2.1.0/guest.js", "d167ae24b07c0d2f1b7f2bd3200bb7ae2dbb80836dd5c3cf73d15dfc329b91be"),
    "2.1.0/host.js": ("https://gizlet.io/sdk/input/2.1.0/host.js", "18f79decb8c5e73b26bdb6076cdf8f2711dd473234b2a061884a3560aa05a697"),
    "2.1.0/rules.js": ("https://gizlet.io/sdk/input/2.1.0/rules.js", "5d3a852aad759e185dc66c5c4a700bbbed6cb3cf073532d4be333e4d28c013ca"),
    "2.1.0/spec.js": ("https://gizlet.io/sdk/input/2.1.0/spec.js", "1d552f30a236aa25990a29eab796b9f0c871eee0baf6939735cd2e71ddb9b2a9"),
}
SDK_CACHE = CACHE / "gizlet-input"
SDK_SERVE = CACHE / "gizlet-input-served"

SKIP_NAMES = {"__pycache__", ".DS_Store", "Thumbs.db", ".pytest_cache"}


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def fetch_pinned(path: Path, url: str, expected_sha: str) -> None:
    """Cache an immutable third-party file, verifying its SHA-256 first."""
    if path.is_file():
        data = path.read_bytes()
        if sha256_bytes(data) == expected_sha:
            return
        print(f"cached {path.relative_to(ROOT)} has wrong hash; downloading again", file=sys.stderr)
    path.parent.mkdir(parents=True, exist_ok=True)
    print(f"fetching {url}")
    request = urllib.request.Request(url, headers={"User-Agent": "xianting-web-build/1"})
    with urllib.request.urlopen(request, timeout=180) as response:
        data = response.read()
    got = sha256_bytes(data)
    if got != expected_sha:
        raise RuntimeError(f"SHA-256 mismatch for {url}: got {got}, expected {expected_sha}")
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_bytes(data)
    os.replace(temporary, path)


def prepare_vendor() -> tuple[Path, Path]:
    pyodide = CACHE / "pyodide" / PYODIDE_VERSION
    for name, expected in PYODIDE_FILES.items():
        fetch_pinned(pyodide / name, PYODIDE_BASE + name, expected)
    for relative, (url, expected) in SDK_FILES.items():
        fetch_pinned(SDK_CACHE / relative, url, expected)
    # Files the test server exposes under /sdk/input/.  These are copied,
    # not fetched again, and the page's import map still names /sdk/input/1.js.
    for relative, (_, expected) in SDK_FILES.items():
        source = SDK_CACHE / relative
        target = SDK_SERVE / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        data = source.read_bytes()
        if sha256_bytes(data) != expected:
            raise RuntimeError(f"SDK cache changed unexpectedly: {relative}")
        target.write_bytes(data)
    return pyodide, SDK_SERVE


def copy_game_tree(destination: Path) -> list[str]:
    """Copy src/ and assets/ below game/, returning their archive-like names."""
    files: list[str] = []
    for tree in ("src", "assets"):
        source_tree = ROOT / tree
        for dirpath, dirnames, filenames in os.walk(source_tree):
            dirnames[:] = sorted(name for name in dirnames if name not in SKIP_NAMES)
            for filename in sorted(filenames):
                if filename in SKIP_NAMES or filename.endswith((".pyc", ".pyo")):
                    continue
                source = Path(dirpath) / filename
                relative = source.relative_to(ROOT).as_posix()
                target = destination / relative
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source, target)
                files.append("game/" + relative)
    return sorted(files)


def build() -> Path:
    pyodide, _sdk = prepare_vendor()
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)

    # Static shell (index.html, handheld.css/js, game.js) and its licenses.
    shutil.copytree(ROOT / "web", OUT, dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns("README.md", "__pycache__", "*.pyc", ".DS_Store"))
    # Pinned Pyodide runtime and the pygame-ce wasm wheel.
    target_pyodide = OUT / "vendor" / "pyodide"
    target_pyodide.mkdir(parents=True)
    for name in PYODIDE_FILES:
        shutil.copyfile(pyodide / name, target_pyodide / name)

    game_files = copy_game_tree(OUT / "game")
    (OUT / "game_files.json").write_text(
        json.dumps({"files": game_files}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    (OUT / "build-info.json").write_text(
        json.dumps({
            "pyodide": PYODIDE_VERSION,
            "pygame_ce": "2.5.6.dev2",
            "gizlet_input": SDK_VERSION,
        }, indent=2) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    # License/attribution notices travel with the standalone dist/web tree.
    for notice in ("LICENSE", "ASSETS.md"):
        shutil.copyfile(ROOT / notice, OUT / notice)

    total = sum(path.stat().st_size for path in OUT.rglob("*") if path.is_file())
    print(f"wrote {OUT / 'index.html'}")
    print(f"game files: {len(game_files)}; web tree: {total / (1024 * 1024):.1f} MiB")
    return OUT


def main() -> int:
    try:
        build()
    except (OSError, RuntimeError, urllib.error.URLError) as error:
        print(f"error: could not build the web game: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
