#!/bin/bash -eu
cd "$SRC/pcpiper"
cargo fuzz build -O
for t in packet capture; do cp "fuzz/target/x86_64-unknown-linux-gnu/release/$t" "$OUT/"; done
