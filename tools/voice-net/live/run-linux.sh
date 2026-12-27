# On the Linux machine: both builds, and the same runs with each. DATA holds what export.py wrote.
set -e
cd "$(dirname "$0")"
for cpu in x86-64 x86-64-v3; do RUSTFLAGS="-C target-cpu=$cpu" CARGO_TARGET_DIR=target/$cpu cargo build --release 2>&1 | tail -1; done
RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR=target/fused cargo build --release --features fused 2>&1 | tail -1
