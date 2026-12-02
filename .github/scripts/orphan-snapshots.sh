#!/usr/bin/env bash
# Fails on a committed insta snapshot file that no test read (#1537): what
# `cargo insta test --unreferenced=reject` checks, without cargo-insta. The test run lists every
# snapshot file it reads in the file named by INSTA_SNAPSHOT_REFERENCES_FILE (insta does that
# itself); pass that file. Run from the repository root, after `cargo test --workspace`. After a
# test run of some crates only (a pull request's, `affected-crates.sh`), pass their directories
# too: only the snapshot files under them are checked.
set -euo pipefail

refs=${1:?usage: orphan-snapshots.sh REFERENCES_FILE [CRATE_DIR...]}
shift
committed=$(git ls-files '*.snap' | sort)
if [ $# -gt 0 ]; then
  committed=$(for dir in "$@"; do awk -v d="$dir" 'index($0, d) == 1' <<< "$committed"; done | sort)
  if [ -z "$committed" ]; then
    echo "No snapshot files in the crates tested."
    exit 0
  fi
fi
if [ ! -s "$refs" ]; then
  echo "::error::No snapshot references were recorded in $refs: was INSTA_SNAPSHOT_REFERENCES_FILE set for the test run?"
  exit 1
fi

root=$(pwd -P)
# insta records absolute paths; make them relative to the repository like git's.
referenced=$(while IFS= read -r path; do
  dir=$(cd "$(dirname "$path")" && pwd -P)
  echo "${dir#"$root"/}/$(basename "$path")"
done < "$refs" | sort -u)

orphans=$(comm -23 <(echo "$committed") <(echo "$referenced"))
if [ -n "$orphans" ]; then
  echo "::error::Snapshot files that no test reads (a renamed or removed test left them behind; delete them):"
  echo "$orphans"
  exit 1
fi
echo "Every one of the $(echo "$committed" | wc -l | tr -d ' ') snapshot files is read by a test."
