#!/usr/bin/env sh
# Builds the web previewer into dist/web (index.html, footprint_viewer.js, footprint_viewer_bg.wasm).
# Needs `rustup target add wasm32-unknown-unknown` and
# `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock>`.
set -eu
cd "$(dirname "$0")/.."
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) python=python ;;
  *) python=python3 ;;
esac
exec "$python" -B scripts/package.py "$@"
