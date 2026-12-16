#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"/..
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME/.cargo=/cargo --remap-path-prefix=$HOME/.rustup=/rustup --remap-path-prefix=$PWD=/takt --remap-path-prefix=$HOME=/builder"
cargo build --release --locked
