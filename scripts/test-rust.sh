#!/usr/bin/env bash
# Keep real-time QUIC measurements away from the other tests' CPU load.
# Apply complementary filters to exactly the same packages and features.
set -euo pipefail
cd "$(dirname "$0")/.."
timing='::audio_timing_'
status=0
cargo test --locked "$@" -- --skip "$timing" || status=$?
if [[ $status -ne 0 && " $* " != *" --no-fail-fast "* ]]; then
  exit "$status"
fi
cargo test --locked "$@" "$timing" -- --test-threads=1
exit "$status"
