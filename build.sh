#!/bin/sh
# Builds the WebAssembly and the panel page; Squadron reloads the extension after each build.
set -e
cd "$(dirname "$0")"
cargo build --release --target wasm32-wasip2
cd web && corepack pnpm install --silent && corepack pnpm build
