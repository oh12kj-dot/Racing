#!/bin/sh
# Phase 6D-3 (docs/phase-6d-viewer-wiring.md section 8): the threaded WASM package for the
# Engineering View, in view-engineering/pkg-mt. Shared memory and atomics need std rebuilt with
# them, so this uses the nightly toolchain (rustup toolchain install nightly --component rust-src)
# with -Z build-std; the stable toolchain and every other build are unchanged. Own target dir so
# the stable builds are not invalidated. Run from the repository root.
set -e
export CARGO_TARGET_DIR="$(pwd)/target/wasm-mt"
export RUSTFLAGS='-C target-feature=+atomics,+bulk-memory,+mutable-globals -C link-arg=--shared-memory -C link-arg=--max-memory=1073741824 -C link-arg=--import-memory -C link-arg=--export=__wasm_init_tls -C link-arg=--export=__tls_size -C link-arg=--export=__tls_align -C link-arg=--export=__tls_base'
rustup run nightly wasm-pack build crates/sim-wasm --target web --out-dir ../../view-engineering/pkg-mt --release -- -Z build-std=panic_abort,std
