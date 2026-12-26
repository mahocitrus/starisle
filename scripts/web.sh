#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

target="wasm32-unknown-emscripten"

if [ -n "${EMSDK:-}" ]; then
  em_root="$EMSDK/upstream/emscripten"
elif [ -d "/usr/share/emscripten" ]; then
  em_root="/usr/share/emscripten"
else
  echo "error: Emscripten not found. Activate emsdk (EMSDK) or install emscripten." >&2
  exit 1
fi

sysroot="$em_root/cache/sysroot"
toolchain="$em_root/cmake/Modules/Platform/Emscripten.cmake"

export CMAKE_TOOLCHAIN_FILE_wasm32_unknown_emscripten="$toolchain"
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$sysroot"
export EMCC_CFLAGS="-sUSE_GLFW=3"

emcc_ver="$(emcc --version | head -n 1 | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -n 1 || echo "4.0.0")"
extra_link_args=(
  -C "link-arg=--js-library" -C "link-arg=$ROOT_DIR/web/bridge.js"
  -C "link-arg=-sALLOW_MEMORY_GROWTH=1"
  -C "link-arg=-sUSE_GLFW=3"
  -C "link-arg=-sEXIT_RUNTIME=0"
)
if [ "$(printf '%s\n' "3.1.27" "$emcc_ver" | sort -V | head -n 1)" = "3.1.27" ]; then
  extra_link_args+=(-C "link-arg=-sSTACK_SIZE=4194304")
else
  extra_link_args+=(-C "link-arg=-sTOTAL_STACK=4194304")
fi
if [ "$(printf '%s\n' "3.1.40" "$emcc_ver" | sort -V | head -n 1)" = "3.1.40" ]; then
  extra_link_args+=(-C "link-arg=-sGL_ENABLE_GET_PROC_ADDRESS=1")
fi

mkdir -p dist/web

cargo rustc --release --target "$target" -p xianting-client --bin xianting-client -- "${extra_link_args[@]}"

cp "target/$target/release/xianting-client.js" dist/web/xianting-client.js
wasm_file="$(find "target/$target/release" -maxdepth 1 -name '*.wasm' -print -quit)"
if [ -z "$wasm_file" ]; then
  wasm_file="$(find "target/$target/release/deps" -maxdepth 1 -name 'xianting_client*.wasm' -print -quit)"
fi
if [ -z "$wasm_file" ]; then
  echo "error: could not find compiled .wasm file" >&2
  ls -la "target/$target/release/"
  exit 1
fi
cp "$wasm_file" "dist/web/$(basename "$wasm_file")"

cp web/player.js web/handheld.js web/handheld.css dist/web/
sed "s|\"/sdk/input/1.js\"|\"${GIZLET_INPUT_URL:-/sdk/input/1.js}\"|" web/index.html > dist/web/index.html

echo "Built web bundle in dist/web/:"
ls -lh dist/web/
