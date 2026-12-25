#!/usr/bin/env sh
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$ROOT"

if [ -n "${PYTHON:-}" ]; then
  PY="$PYTHON"
elif [ -x .venv/bin/python ]; then
  PY=.venv/bin/python
elif [ -x .venv/Scripts/python.exe ]; then
  PY=.venv/Scripts/python.exe
elif command -v python3 >/dev/null 2>&1; then
  PY=python3
else
  PY=python
fi

case "${1:-}" in
  run)
    shift
    exec "$PY" main.py "$@"
    ;;
  build)
    shift
    exec "$PY" scripts/dev.py build "$@"
    ;;
  test)
    shift
    exec "$PY" scripts/dev.py test "$@"
    ;;
  web)
    shift
    exec "$PY" scripts/build_web.py "$@"
    ;;
  test-web)
    shift
    exec "$PY" scripts/test_web.py "$@"
    ;;
  package)
    shift
    exec "$PY" scripts/package.py "$@"
    ;;
  check)
    shift
    exec "$PY" scripts/dev.py check "$@"
    ;;
  *)
    echo "usage: ./scripts/dev.sh run|build|test|web|test-web|package [TARGET...]|check" >&2
    exit 2
    ;;
esac
