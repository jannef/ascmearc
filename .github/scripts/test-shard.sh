#!/usr/bin/env bash
# One shard of CI's tests (`.github/workflows/ci.yml`, the `Linux test` matrix; docs/dev/merging.md
# "CI on a pull request"). Every shard runs the same `cargo test $PACKAGES --locked`, so each
# builds exactly what one whole run builds (the same packages, so the same features: running one
# crate alone would resolve its dependencies' features differently), and runs a part of the tests
# by name: a filtered shard the tests whose names contain one of its patterns, and `rest` every
# test that matches no pattern of a filtered shard that ran. Every test runs at least once, by
# construction: a test that matches no pattern runs in `rest`.
#
# Usage: test-shard.sh SHARD, with PACKAGES set as the `What changed` job gives it (`--workspace`,
# or `-p NAME ` per crate). Extra arguments go to `cargo test` after `--`.
set -euo pipefail

shard=${1:?usage: test-shard.sh SHARD}
packages=${PACKAGES:---workspace}

# The filtered shards: their patterns (libtest filters, substrings of a test's path), and the
# crate whose tests they split (a shard is left out when that crate is not among PACKAGES). Split
# by how long the tests ran on CI (`docs/dev/merging.md`); rebalance by moving a pattern.
patterns() {
  case $1 in
    core-1) echo "mapgen world::allies world::campaigns world::character world::classes world::combat world::crafting" ;;
    core-2) echo "world::creatures world::faith world::fixtures world::health world::items world::levels world::magic world::people world::skills world::turn" ;;
    engine) echo "renderer::" ;;
  esac
}
crate() {
  case $1 in
    core-1 | core-2) echo ascmearc-core ;;
    engine) echo ascmearc-engine ;;
  esac
}
filtered=(core-1 core-2 engine)

selected() {
  [ "$packages" = --workspace ] || grep -q -- "-p $1 " <<< "$packages "
}

# shellcheck disable=SC2086 # PACKAGES is a list of words.
case $shard in
  rest)
    skips=()
    for s in "${filtered[@]}"; do
      if selected "$(crate "$s")"; then
        for p in $(patterns "$s"); do skips+=(--skip "$p"); done
      fi
    done
    exec cargo test $packages --locked -- ${skips[@]+"${skips[@]}"} "${@:2}"
    ;;
  *)
    if [ -z "$(patterns "$shard")" ]; then
      echo "unknown shard: $shard" >&2
      exit 2
    fi
    if ! selected "$(crate "$shard")"; then
      echo "$(crate "$shard") is not among the crates tested: nothing to run."
      exit 0
    fi
    exec cargo test $packages --locked -- $(patterns "$shard") "${@:2}"
    ;;
esac
