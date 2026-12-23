#!/usr/bin/env bash
# The workspace crates a pull request's changes can affect: the crates whose files changed, and
# every workspace crate that depends on them (normal, dev, or build dependency), from `cargo
# metadata`. CI's clippy and tests run on these alone for a pull request (docs/dev/merging.md
# "CI on a pull request"). Changed paths on stdin, one per line; run from the repository root.
# Prints `NAME DIR` per affected crate (the directory relative to the root, with a trailing `/`),
# or `ALL` when the change can reach every crate, or nothing when no crate reads what changed.
set -euo pipefail

# What every crate builds with: the workspace manifest, the lock file, the toolchain, cargo's
# and clippy's configuration, CI itself, and the crate that pins every member's features.
everything='^(Cargo\.lock|Cargo\.toml|rust-toolchain\.toml|clippy\.toml|\.cargo/|\.github/|crates/workspace-hack/)'
# Files a crate's code or tests read from outside itself and its dependencies, and that crate: it
# (and its dependents) counts as changed besides the crate that holds the file.
read_by=(
  "docs/dev/cli.md ascmearc-simulation"
  "wiki/ xtask"
  "crates/ascmearc-render/src/ ascmearc"
)
# Prose no crate reads (docs-check and the wiki's links are checked by another job).
prose='^(docs/|spec/|ops/)|^[^/]+\.md$'

meta=$(cargo metadata --no-deps --format-version 1 --offline)
root=$(jq -r '.workspace_root' <<< "$meta")
# "name dir" per workspace crate, the directory relative to the root.
dirs=$(jq -r --arg root "$root/" \
  '.packages[] | "\(.name) \(.manifest_path | ltrimstr($root) | rtrimstr("Cargo.toml"))"' <<< "$meta")
# "dependent dependency" per path dependency between workspace crates.
edges=$(jq -r '[.packages[].name] as $ws | .packages[] | .name as $n
  | .dependencies[] | select(.path != null) | select(.name as $d | $ws | index($d)) | "\($n) \(.name)"' <<< "$meta")

changed=()
while IFS= read -r file; do
  [ -n "$file" ] || continue
  if grep -Eq "$everything" <<< "$file"; then echo ALL; exit 0; fi
  owner=""
  while read -r name dir; do
    case "$file" in "$dir"*) owner=$name ;; esac
  done <<< "$dirs"
  for entry in "${read_by[@]}"; do
    case "$file" in "${entry% *}"*) owner+=$'\n'${entry#* } ;; esac
  done
  if [ -n "$owner" ]; then
    changed+=("$owner")
  elif ! grep -Eq "$prose" <<< "$file"; then
    # Anything else outside the crates (assets, mods, tests, web, ...): every crate.
    echo ALL
    exit 0
  fi
done

# Close over the dependents.
affected=$(printf '%s\n' "${changed[@]+"${changed[@]}"}" | sed '/^$/d' | sort -u)
while :; do
  more=$(while read -r dependent dependency; do
    if grep -qx "$dependency" <<< "$affected"; then echo "$dependent"; fi
  done <<< "$edges")
  next=$(printf '%s\n%s\n' "$affected" "$more" | sed '/^$/d' | sort -u)
  [ "$next" = "$affected" ] && break
  affected=$next
done
while read -r name dir; do
  if grep -qx "$name" <<< "$affected"; then echo "$name $dir"; fi
done <<< "$dirs"
