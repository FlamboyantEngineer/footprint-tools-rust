#!/usr/bin/env sh
# Builds the web previewer into dist/web (index.html, footprint_viewer.js, footprint_viewer_bg.wasm).
# Needs `rustup target add wasm32-unknown-unknown` and
# `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock>`.
set -eu
cd "$(dirname "$0")/.."
RUSTFLAGS='--cfg getrandom_backend="wasm_js"' cargo build --profile web --target wasm32-unknown-unknown -p footprint-viewer --lib
mkdir -p dist/web
wasm-bindgen --target web --no-typescript --out-dir dist/web --out-name footprint_viewer \
  target/wasm32-unknown-unknown/web/footprint_viewer.wasm
cp crates/footprint-viewer/web/index.html dist/web/
echo "dist/web ready: serve it, e.g. python3 -m http.server -d dist/web"
