#!/usr/bin/env bash
# The integrator's queue view: ops/agents/queue.sh
#
# One line per open PR: number, branch, mergeable state, the CI of each job on the head commit
# (short names; + pass, x fail, ~ running or queued, - skipped or cancelled), the Review
# (yes, old: commits since it, no: a code PR without one, n/a: no code), whether captures were
# posted from a pr-assets/ branch, and age. A conflicting PR is flagged loudly below the table.
# Read-only: one `gh pr list` call (the 40 newest open PRs; GitHub caps the query's size).
set -euo pipefail
[ $# = 0 ] || { echo "usage: $0" >&2; exit 2; }

JSON=$(mktemp); trap 'rm -f "$JSON"' EXIT
gh pr list --state open --limit 40 \
  --json number,headRefName,isDraft,mergeable,mergeStateStatus,createdAt,statusCheckRollup,comments,commits,files,body \
  > "$JSON"

jq -r '
  def short:
    { "Linux (fmt, clippy, test)": "test", "Linux (wiki, smoke, golden)": "golden",
      "wasm32 check": "wasm", "Release configuration (no test world)": "release",
      "cargo-deny": "deny" }[.] // empty;
  def mark:
    if . == "SUCCESS" or . == "NEUTRAL" then "+"
    elif . == "SKIPPED" or . == "CANCELLED" or . == "STALE" then "-"
    elif . == null or . == "" or . == "PENDING" or . == "EXPECTED" then "~"
    else "x" end;
  def age:
    (now - (.createdAt | fromdateiso8601)) as $s
    | if $s < 3600 then "\($s / 60 | floor)m"
      elif $s < 172800 then "\($s / 3600 | floor)h"
      else "\($s / 86400 | floor)d" end;
  def is_review: .body | split("\n")[0] | test("^[#* ]*Review[* ]*$");
  def review:
    if any(.files[]?; .path | test("^(crates/|xtask/src/)")) | not then "n/a"
    else ([.comments[] | select(is_review) | .createdAt] | max) as $r
      | if $r == null then "NO"
        elif ([.commits[].committedDate] | max) > $r then "old"
        else "yes" end
    end;
  def ci:
    [ .statusCheckRollup[]?
      | { name: (.name // .context), at: (.startedAt // .createdAt // ""),
          state: (if .status == "COMPLETED" then .conclusion
                  elif .status != null then null else .state end) }
      | select(.name | short) ]
    | group_by(.name) | map(max_by(.at))
    | map("\(.name | short)\(.state | mark)")
    # Reported only when the test jobs it joins are done.
    | if . != [] and all(startswith("test") | not) then . + ["test~"] else . end
    | sort | join(" ");
  .[] | [
    "#\(.number)",
    .headRefName,
    (if .isDraft then "DRAFT " else "" end) + "\(.mergeable)/\(.mergeStateStatus)",
    (ci | if . == "" then "no CI" else . end),
    "review:\(review)",
    "assets:\(if ([.body, .comments[].body] | any(test("pr-assets/"))) then "yes" else "no" end)",
    age
  ] | @tsv
' "$JSON" | column -t -s $'\t'

CONFLICTING=$(jq -r '.[] | select(.mergeable == "CONFLICTING") | "#\(.number) \(.headRefName)"' \
  "$JSON")
if [ -n "$CONFLICTING" ]; then
  echo
  echo "!!! CONFLICTING with main (no CI runs until resolved):"
  while read -r line; do echo "!!!   $line"; done <<<"$CONFLICTING"
fi
