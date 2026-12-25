#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

cmd="${1:-test}"
shift || true

case "$cmd" in
  test)
    cargo test -p xianting-sim
    ;;
  web)
    bash scripts/web.sh
    ;;
  package)
    target="${1:-wasm32-unknown-emscripten}"
    version="${GIZLET_RELEASE_VERSION:-$(python3 -c 'import tomllib; print(tomllib.load(open("gizlet.toml","rb"))["version"])')}"
    case "$target" in
      wasm32-unknown-emscripten)
        bash scripts/web.sh
        python3 scripts/pack_gzl.py \
          --version "$version" \
          --target "$target" --tier full \
          --entry index.html --dir dist/web \
          --out-dir dist
        ;;
      aarch64-unknown-linux-gnu)
        cargo build --release --target "$target" -p xianting-client
        python3 scripts/pack_gzl.py \
          --version "$version" \
          --target "$target" --tier lite \
          --entry bin/xianting-client \
          --binary "target/${target}/release/xianting-client" \
          --out-dir dist
        ;;
      *)
        echo "usage: $0 package [wasm32-unknown-emscripten|aarch64-unknown-linux-gnu]" >&2
        exit 1
        ;;
    esac
    ;;
  *)
    echo "usage: $0 {test|web|package <target>}" >&2
    exit 1
    ;;
esac
