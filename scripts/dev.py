#!/usr/bin/env python3
"""Small cross-platform command wrapper for the project."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def _run(args: list[str], env: dict[str, str] | None = None) -> int:
    proc = subprocess.run(args, cwd=ROOT, env=env)
    return proc.returncode


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1] not in {"run", "build", "test", "web", "test-web", "package", "check"}:
        print("usage: python scripts/dev.py run|build|test|web|test-web|package [TARGET...]|check", file=sys.stderr)
        return 2
    cmd = argv[1]
    py = sys.executable
    if cmd == "run":
        return _run([py, "main.py"])
    if cmd == "build":
        return _run([py, "-m", "compileall", "-q", "main.py", "src", "scripts", "tests"])
    if cmd == "test":
        env = dict(os.environ)
        env.setdefault("SDL_VIDEODRIVER", "dummy")
        env.setdefault("SDL_AUDIODRIVER", "dummy")
        return _run([py, "-m", "unittest", "discover", "-s", "tests", "-v"], env=env)
    if cmd == "web":
        return _run([py, "scripts/build_web.py"])
    if cmd == "test-web":
        return _run([py, "scripts/test_web.py"])
    if cmd == "package":
        return _run([py, "scripts/package.py", *argv[2:]])
    if cmd == "check":
        checker = ROOT / "scripts" / "vendor" / "check-project.py"
        if not checker.exists():
            print("The vendored checker is missing: scripts/vendor/check-project.py", file=sys.stderr)
            return 2
        return _run([py, str(checker), str(ROOT)])
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
