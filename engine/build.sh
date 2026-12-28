#!/bin/sh
# Builds the engine and writes it as a flat binary for `jobo build`:
# target/thumbv7em-none-eabihf/release/jobo-engine.bin. Arguments go to
# `cargo build`, such as `--features panic-on-reset` at bring-up.
set -eu
cd "$(dirname "$0")"
cargo build --release "$@"
sysroot=$(rustc --print sysroot)
host=$(rustc -vV | sed -n 's/^host: //p')
objcopy="$sysroot/lib/rustlib/$host/bin/llvm-objcopy"
out=target/thumbv7em-none-eabihf/release
"$objcopy" -O binary "$out/jobo-engine" "$out/jobo-engine.bin"
echo "$out/jobo-engine.bin: $(wc -c < "$out/jobo-engine.bin") bytes"
