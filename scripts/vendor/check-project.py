#!/usr/bin/env python3
"""Run the unmodified, pinned Gizlet ``check-project.py`` vendored below.

The upstream checker loads ``../references/subcategories.toml`` relative to its
own file, so the pinned skill layout is kept intact under ``gizlet-dev/`` and
this launcher only forwards the command line and exit status. ``scripts/dev.py
check`` calls this file.
"""

from __future__ import annotations

import subprocess
import sys
from pathlib import Path

CHECKER = Path(__file__).resolve().parent / "gizlet-dev" / "scripts" / "check-project.py"


def main() -> int:
    if not CHECKER.is_file():
        print(f"error: vendored checker is missing: {CHECKER}", file=sys.stderr)
        return 2
    return subprocess.call([sys.executable, str(CHECKER), *sys.argv[1:]])


if __name__ == "__main__":
    raise SystemExit(main())
