#!/usr/bin/env bash
# The pre-merge check: ops/agents/merge-check.sh [--no-wait] [--merge] [--allow-merge-only <PATH> <REASON>]... <PR>
#                  or: ops/agents/merge-check.sh --local <REF> [--onto <MAIN>] [--allow-merge-only <PATH> <REASON>]...
#
# Waits for the PR's required CI, then checks what the squash merge would do to main:
#   - every check's state (a failing required check fails);
#   - the merge with origin/main has no conflicts (`git merge-tree`);
#   - the squash's file list equals the PR's file list (GitHub's pulls/N/files);
#   - every file the squash changes was changed by the branch's own (non-merge) commits, not
#     only by a merge commit's resolution;
#   - what each merge commit on the branch changed by hand, over git's own merge of its parents, is
#     printed for the integrator to read: a warning, never a failure;
#   - the squash reverts nothing main changed in a file after the branch last changed that file
#     itself: the file does not go back to an older version of main's, and no hunk of such a main
#     commit is undone (a deleted file is a warning). A merge git made alone (--merge's update) is no change of
#     the branch's, so the update hides nothing. When main changed none of the files, it says so;
#   - a code PR (crates/, xtask/src/) has a `Review` comment (ops/agents/rules.md
#     "Reviewing a PR");
#   - GitHub's mergeable state.
# Exits 1 with the reasons on any failure. --merge squash-merges when everything passes (pinned
# to the checked head commit) and pulls main. main requires up-to-date branches (no merge queue):
# with --merge, a PR behind main is first brought up to date (`gh pr update-branch`, a merge
# commit, never a rebase) and the whole check runs again on the new head; if that update would
# conflict, it exits 1 ("behind main and conflicts: resolve by merging main"). A PR that main
# overtakes during the CI wait, and that passes every other check, is updated the same way at the
# end; after MERGE_CHECK_MAX_ROUNDS updates (default 5) it exits 1 instead. --no-wait reads CI
# as it is instead of waiting for every required check to be reported and done. MERGE_CHECK_APPEAR_TIMEOUT (seconds, default 300) limits
# each wait for GitHub to catch up: the checks, the new head after an update, its commit.
# Each update costs a whole CI run and each merge puts every other PR behind, so --merge jobs stand
# in a line, oldest first, shared by every worktree of this clone (`merge-line` in its .git;
# MERGE_LINE names another): a job updates its branch only as one of the first two. It leaves the
# line when it ends, when a required check fails, or, killed, when the next job looks.
# --allow-merge-only lets one file through the scope check that a merge resolution alone changed
# (a reviewed compile fix the merge required, #2288); the reason is printed with it. Repeatable.
# --local checks a local commit's squash onto origin/main without GitHub: the merge-tree, scope,
# merge-commit, and revert checks only (a branch before it is pushed, or a constructed test case); --onto
# replaces origin/main (to replay an old merge: the squash commit's parent).
# Run it from any checkout of the repository; it creates no branches and no files there.
{ # Read whole before it runs: a job waits for an hour, and this file may change meanwhile.
set -uo pipefail

usage() {
  echo "usage: $0 [--no-wait] [--merge] [--allow-merge-only <PATH> <REASON>]... <PR>" >&2
  echo "   or: $0 --local <REF> [--onto <MAIN>] [--allow-merge-only <PATH> <REASON>]..." >&2
  exit 2
}
ARGS=("$@")
WAIT=1 MERGE=0 PR='' LOCAL='' ONTO=''
ALLOW_PATHS=() ALLOW_REASONS=()
while [ $# -gt 0 ]; do
  case $1 in
    --no-wait) WAIT=0 ;;
    --merge) MERGE=1 ;;
    --allow-merge-only)
      [ $# -ge 3 ] && [ -n "$2" ] && [ -n "$3" ] || usage
      ALLOW_PATHS+=("$2"); ALLOW_REASONS+=("$3"); shift 2 ;;
    --local) [ $# -ge 2 ] || usage; LOCAL=$2; shift ;;
    --onto) [ $# -ge 2 ] || usage; ONTO=$2; shift ;;
    *[!0-9]*|'') usage ;;
    *) PR=$1 ;;
  esac
  shift
done
if [ -n "$LOCAL" ]; then [ -z "$PR" ] && [ "$MERGE" = 0 ] || usage; else [ -n "$PR" ] && [ -z "$ONTO" ] || usage; fi

FAILS=()
fail() { echo "FAIL  $*"; FAILS+=("$*"); }
warn() { echo "warn  $*"; }
ok() { echo "ok    $*"; }

TMP=$(mktemp -d) || exit 1
PLACE=
trap 'rm -rf "$TMP"; leave_line' EXIT
leave_line() { [ -z "$PLACE" ] || rm -f "$LINE/$PLACE"; PLACE=; }

# --- CI -------------------------------------------------------------------------------------
if [ -z "$LOCAL" ]; then
APPEAR_TIMEOUT=${MERGE_CHECK_APPEAR_TIMEOUT:-300}
REPO=$(gh repo view --json nameWithOwner -q .nameWithOwner) || exit 1
echo "== PR #$PR: $(gh pr view "$PR" --json title -q .title)"
gh api "repos/$REPO/branches/main" -q .protection.required_status_checks.contexts > "$TMP/required.json" || exit 1
read_checks() {
  gh pr checks "$PR" --json name,bucket > "$TMP/checks.json" 2>/dev/null
  [ -s "$TMP/checks.json" ] || echo '[]' > "$TMP/checks.json"
}
# GitHub moves refs/pull/N/head a little after the PR's head: fetch until the commit is here.
fetch_head() { # <the PR's head commit>, and main
  local waited=0
  while :; do
    git fetch -q origin main "refs/pull/$PR/head" || { echo "git fetch failed" >&2; exit 1; }
    git cat-file -e "$1^{commit}" 2>/dev/null && return
    if [ "$waited" -ge "$APPEAR_TIMEOUT" ]; then
      echo "NOT READY: #$PR's head ${1:0:9} could not be fetched in ${waited}s (refs/pull/$PR/head lags): run it again"
      exit 1
    fi
    sleep 5
    waited=$((waited + 5))
  done
}
# The merge line: a file per job, named <when it joined>-<PR>-<pid> and holding when that process
# started (its pid may be another's later). `exec` keeps both, so an updated job keeps its place.
LINE=${MERGE_LINE:-$(git rev-parse --path-format=absolute --git-common-dir)/merge-line}
started() { LC_ALL=C TZ=UTC ps -o lstart= -p "$1" 2>/dev/null; }
take_place() { # sets $place, this job's in the line, joining it if need be; says it when it changed
  local name before=${place:-}
  mkdir -p "$LINE" || exit 1
  while :; do
    place=0 PLACE=
    for name in $(ls "$LINE" | sort -n); do
      if [ "$(started "${name##*-}" || echo gone)" != "$(cat "$LINE/$name" 2>/dev/null)" ]; then
        rm -f "$LINE/$name"
        continue
      fi
      place=$((place + 1))
      [ "${name##*-}" = $$ ] && PLACE=$name && break
    done
    [ -n "$PLACE" ] && break
    name=$(date +%s)-$PR-$$
    started $$ > "$LINE/.$name" && mv "$LINE/.$name" "$LINE/$name" || exit 1
  done
  [ "$place" = "$before" ] || echo "   #$PR is number $place in the merge line"
}
wait_for_turn() { # until this job is among the first two; fails if it had to wait
  local waited=0
  while take_place; [ "$place" -gt 2 ]; do
    waited=1
    sleep 15
  done
  return "$waited"
}
# main requires up-to-date branches: bring a PR that is behind up to date, then check again (the
# whole script, exec'd; MERGE_CHECK_ROUND counts the updates across the execs). Returns when the
# PR is not behind main.
update_if_behind() {
  local pre_head round=${MERGE_CHECK_ROUND:-0} max=${MERGE_CHECK_MAX_ROUNDS:-5}
  while :; do
    pre_head=$(gh pr view "$PR" --json headRefOid -q .headRefOid) || exit 1
    fetch_head "$pre_head"
    git merge-base --is-ancestor origin/main "$pre_head" && return
    git merge-tree --write-tree --no-messages origin/main "$pre_head" >/dev/null 2>&1
    case $? in
      0) ;;
      1) echo "NOT READY: #$PR behind main and conflicts: resolve by merging main"; exit 1 ;;
      *) echo "git merge-tree failed" >&2; exit 1 ;;
    esac
    # Main may have moved during a wait: look again after one.
    wait_for_turn && break
  done
  if [ "$round" -ge "$max" ]; then
    echo "NOT READY: #$PR still behind main after $round update(s) (MERGE_CHECK_MAX_ROUNDS=$max): run it again"
    exit 1
  fi
  echo "   behind main: updating the branch (a merge commit, update $((round + 1)) of at most $max)"
  gh pr update-branch "$PR" || { echo "NOT READY: #$PR behind main, and gh pr update-branch failed"; exit 1; }
  local waited=0
  while [ "$(gh pr view "$PR" --json headRefOid -q .headRefOid)" = "$pre_head" ]; do
    if [ "$waited" -ge "$APPEAR_TIMEOUT" ]; then
      echo "NOT READY: #$PR still has its old head ${waited}s after the update: run it again"
      exit 1
    fi
    sleep 5
    waited=$((waited + 5))
  done
  rm -rf "$TMP"
  export MERGE_CHECK_ROUND=$((round + 1))
  exec bash "$0" "${ARGS[@]}"
}
[ "$MERGE" = 1 ] && take_place && update_if_behind
if [ "$WAIT" = 1 ]; then
  # GitHub reports a check only once its job is created: a little after the push, and for a job
  # that joins others (`Linux (fmt, clippy, test)`) only when they are done. So wait for every
  # required check by name, and give up when nothing runs that could still bring a missing one.
  echo "   waiting for the required checks..."
  idle=0
  until read_checks; state=$(jq -r --slurpfile required "$TMP/required.json" '
      map(select(.bucket == "pending").name) as $pending
      | if ($required[0] - (map(.name) - $pending)) == [] then "done"
        elif $pending != [] then "running" else "idle" end' "$TMP/checks.json")
    [ "$state" = done ]; do
    if [ "$state" = running ]; then idle=0; else idle=$((idle + 30)); fi
    [ "$idle" -le "$APPEAR_TIMEOUT" ] || break
    if [ -n "$PLACE" ] && jq -e --slurpfile required "$TMP/required.json" \
      'any(.[]; (.bucket == "fail" or .bucket == "cancel") and (.name | IN($required[0][])))' "$TMP/checks.json" >/dev/null; then
      echo "   a required check failed: #$PR leaves the merge line"
      leave_line
    fi
    sleep 30
  done
fi
echo "== CI"
read_checks
while IFS= read -r name; do
  fail "required check '$name' is not reported yet"
done < <(jq -r --slurpfile required "$TMP/required.json" '$required[0] - map(.name) | .[]' "$TMP/checks.json")
while IFS=$'\t' read -r bucket name; do
  if jq -e --arg n "$name" 'index($n)' "$TMP/required.json" >/dev/null; then
    case $bucket in
      pass|skipping) ok "$name: $bucket" ;;
      *) fail "required check '$name': $bucket" ;;
    esac
  else
    case $bucket in
      pass|skipping) ok "$name: $bucket (not required)" ;;
      *) warn "$name: $bucket (not required)" ;;
    esac
  fi
done < <(jq -r '.[] | [.bucket, .name] | @tsv' "$TMP/checks.json")

gh pr view "$PR" --json headRefName,headRefOid,comments,commits > "$TMP/pr.json"
HEAD_SHA=$(jq -r .headRefOid "$TMP/pr.json")
BRANCH=$(jq -r .headRefName "$TMP/pr.json")
fetch_head "$HEAD_SHA"
else
  HEAD_SHA=$(git rev-parse --verify "$LOCAL^{commit}") || exit 1
  BRANCH=$LOCAL
fi

# --- The squash, computed locally -------------------------------------------------------------
MAIN=$(git rev-parse --verify "${ONTO:-origin/main}^{commit}") || exit 1
BASE=$(git merge-base "$MAIN" "$HEAD_SHA")
echo "== Squash of $BRANCH (${HEAD_SHA:0:9}) onto main (${MAIN:0:9}), merge base ${BASE:0:9}"

git merge-tree --write-tree --name-only --no-messages "$MAIN" "$HEAD_SHA" > "$TMP/mt" 2>&1
MT_STATUS=$?
TREE=$(head -n 1 "$TMP/mt")
CONFLICTS=$(tail -n +2 "$TMP/mt" | sed '/^$/d' | wc -l | tr -d ' ')
if [ "$MT_STATUS" = 0 ]; then
  ok "merge-tree: 0 conflicts"
elif [ "$MT_STATUS" = 1 ]; then
  fail "merge-tree: $CONFLICTS conflicting file(s): $(tail -n +2 "$TMP/mt" | sed '/^$/d' | tr '\n' ' ')"
else
  echo "git merge-tree failed: $(cat "$TMP/mt")" >&2
  exit 1
fi

# The squash's file list (renames split into a delete and an add) against GitHub's.
git diff --no-renames --name-status "$MAIN" "$TREE" > "$TMP/squash"
cut -f2 "$TMP/squash" | sort -u > "$TMP/squash.names"
if [ -z "$LOCAL" ]; then
gh api --paginate "repos/$REPO/pulls/$PR/files" \
  --jq '.[] | .filename, (.previous_filename // empty)' | sort -u > "$TMP/pr.names"
SQUASH_N=$(wc -l < "$TMP/squash.names" | tr -d ' ')
PR_N=$(wc -l < "$TMP/pr.names" | tr -d ' ')
# A file only in the PR's list whose content at the head already equals main's is no
# loss: main made the same change (a regenerated snapshot both sides fixed). Drop those.
comm -13 "$TMP/squash.names" "$TMP/pr.names" > "$TMP/pr.only"
: > "$TMP/same"
while IFS= read -r f; do
  [ -n "$f" ] || continue
  if [ "$(git rev-parse -q --verify "$MAIN:$f" 2>/dev/null)" = "$(git rev-parse -q --verify "$HEAD_SHA:$f" 2>/dev/null)" ]; then
    echo "$f" >> "$TMP/same"
  fi
done < "$TMP/pr.only"
if [ -s "$TMP/same" ]; then
  sed 's/^/already as on main: /' "$TMP/same" | while IFS= read -r l; do warn "file list: $l"; done
  grep -vxF -f "$TMP/same" "$TMP/pr.names" > "$TMP/pr.names2" || true
  mv "$TMP/pr.names2" "$TMP/pr.names"
  PR_N=$(wc -l < "$TMP/pr.names" | tr -d ' ')
fi
if [ "$SQUASH_N" = "$PR_N" ] && cmp -s "$TMP/squash.names" "$TMP/pr.names"; then
  ok "file list: the squash changes $SQUASH_N file(s), as the PR lists"
else
  fail "file list: the squash changes $SQUASH_N file(s), the PR lists $PR_N"
  comm -23 "$TMP/squash.names" "$TMP/pr.names" | sed 's/^/        only in the squash: /'
  comm -13 "$TMP/squash.names" "$TMP/pr.names" | sed 's/^/        only in the PR list: /'
fi
fi

# Files the squash changes that no commit of the branch's own touched: a merge commit's
# resolution brought them in (the stale-merge shape of #1799; #1904).
git log --no-merges --no-renames --format= --name-only "$MAIN..$HEAD_SHA" | sed '/^$/d' \
  | sort -u > "$TMP/own.names"
OUTSIDE=$(comm -23 "$TMP/squash.names" "$TMP/own.names")
# --allow-merge-only: reviewed exceptions, each printed with its reason.
ALLOWED_USED=()
if [ -n "$OUTSIDE" ] && [ "${#ALLOW_PATHS[@]}" != 0 ]; then
  KEPT=''
  while read -r f; do
    allowed=
    for i in "${!ALLOW_PATHS[@]}"; do
      if [ "${ALLOW_PATHS[$i]}" = "$f" ]; then allowed=$i; break; fi
    done
    if [ -n "$allowed" ]; then
      ok "scope: $f changed only by a merge commit, allowed: ${ALLOW_REASONS[$allowed]}"
      ALLOWED_USED+=("$f")
    else
      KEPT+="$f"$'\n'
    fi
  done <<<"$OUTSIDE"
  OUTSIDE=$(printf '%s' "$KEPT" | sed '/^$/d')
fi
for p in ${ALLOW_PATHS[@]+"${ALLOW_PATHS[@]}"}; do
  used=0
  for u in ${ALLOWED_USED[@]+"${ALLOWED_USED[@]}"}; do [ "$u" = "$p" ] && used=1; done
  [ "$used" = 1 ] || warn "--allow-merge-only $p: not a file changed only by a merge (unused)"
done
if [ ! -s "$TMP/squash.names" ]; then
  echo "none  scope: the squash changes no file"
elif [ -z "$OUTSIDE" ]; then
  if [ "${#ALLOWED_USED[@]}" = 0 ]; then
    ok "scope: every changed file was changed by the branch's own commits"
  else
    ok "scope: every other changed file was changed by the branch's own commits"
  fi
else
  fail "scope: changed only by a merge commit, by no commit of the branch's own:"
  while read -r f; do echo "        $f"; done <<<"$OUTSIDE"
fi

# --- The branch's merge commits ----------------------------------------------------------------
# --remerge-diff merges the parents again, in a temporary object store, and compares the commit
# with that: what is left was done by hand.
echo "== Merge commits"
MERGES=$(git rev-list --merges "$MAIN..$HEAD_SHA") || exit 1
[ -n "$MERGES" ] || echo "none  the branch has no merge commits"
for m in $MERGES; do
  git show --remerge-diff --irreversible-delete --no-color --no-ext-diff --format= "$m" > "$TMP/by-hand" 2>&1 \
    || { cat "$TMP/by-hand" >&2; exit 1; }
  if [ ! -s "$TMP/by-hand" ]; then
    ok "$(git log -1 --format='%h %s' "$m"): as git merges it"
    continue
  fi
  warn "$(git log -1 --format='%h %s' "$m"): changed by hand, read it:"
  head -n 200 "$TMP/by-hand" | sed 's/^/        /'
  LINES_N=$(wc -l < "$TMP/by-hand" | tr -d ' ')
  [ "$LINES_N" -le 200 ] || echo "        ... $((LINES_N - 200)) more lines: git show --remerge-diff ${m:0:9}"
done

# --- Revert audit ------------------------------------------------------------------------------
# The rule: a file is reverted only when the squash undoes a change main made after the branch last
# changed the file itself, by a commit or by hand in a merge; what the branch already had of main
# then, it may change like any of its own work (#3681).
# A hunk of main commit C is undone when the squash's file looks like the file before C there
# (C's hunk applies forward) and no longer like after it (it does not apply in reverse), while
# main itself still has C's change (it applies in reverse to main's file).
applies() { # <dir> <patch> [-R]: does the patch apply to the file in <dir>?
  (cd "$1" && GIT_CEILING_DIRECTORIES="$TMP" git apply --check "${@:3}" "$2" >/dev/null 2>&1)
}
put() { # <dir> <path> <blob>: write the blob as <dir>/<path>
  mkdir -p "$1/$(dirname "$2")" && git cat-file blob "$3" > "$1/$2"
}
split_hunks() { # <patch> <prefix>: one file per hunk, each with the patch's header
  awk -v pre="$2" '
    /^@@/ { if (f != "") close(f); n++; f = pre n; printf "%s", hdr > f }
    n == 0 { hdr = hdr $0 "\n"; next }
    { print > f }
  ' "$1"
}

echo "== Revert audit"
REVERTS=0 JUDGED=0
# Each commit of the branch, newest first, with the files it changed; a merge's, those by hand.
git log --topo-order --remerge-diff --no-renames --name-only --format='commit %H' \
  "$MAIN..$HEAD_SHA" > "$TMP/touched" || { echo "git log --remerge-diff failed" >&2; exit 1; }
while IFS=$'\t' read -r status path; do
  last=$(P=$path awk '/^commit / { c = $2; next } $0 == ENVIRON["P"] { print c; exit }' "$TMP/touched")
  base=$(git merge-base "$MAIN" "${last:-$HEAD_SHA}") || { echo "git merge-base failed" >&2; exit 1; }
  main_changed=$(git rev-list -n 1 "$base..$MAIN" -- "$path")
  # Deleting what main changed since is a conflict, unless the branch moved the file and git carried
  # main's change along (#3704): never a revert here.
  if [ "$status" = D ]; then
    warn "deletes $path${main_changed:+, which main changed since ($(git log -1 --format='%h %s' "$main_changed")): moved?}"
    continue
  fi
  [ -n "$main_changed" ] || continue
  JUDGED=$((JUDGED + 1))
  new=$(git rev-parse "$TREE:$path")
  # Whole file: the squash's version equals an older version of main's.
  hit=
  first=1
  for c in $(git rev-list -n 200 "$MAIN" -- "$path"); do
    if [ "$first" = 1 ]; then first=0; [ "$status" = A ] || continue; fi
    if [ "$(git rev-parse -q --verify "$c:$path" 2>/dev/null)" = "$new" ]; then hit=$c; break; fi
  done
  if [ -n "$hit" ]; then
    fail "reverts $path to main's version at $(git log -1 --format='%h %s' "$hit")"
    REVERTS=$((REVERTS + 1))
    continue
  fi
  # Hunks: of each such main commit that touched the file.
  [ "$status" = M ] || continue
  rm -rf "$TMP/new" "$TMP/main" "$TMP"/hunk.*
  put "$TMP/new" "$path" "$new"
  put "$TMP/main" "$path" "$(git rev-parse "$MAIN:$path")"
  for c in $(git rev-list --no-merges "$base..$MAIN" -- "$path"); do
    git diff --no-color --no-ext-diff --no-renames "$c^" "$c" -- "$path" > "$TMP/c.patch"
    rm -f "$TMP"/hunk.*
    split_hunks "$TMP/c.patch" "$TMP/hunk."
    for h in "$TMP"/hunk.*; do
      [ -e "$h" ] || continue
      if applies "$TMP/main" "$h" -R && applies "$TMP/new" "$h" && ! applies "$TMP/new" "$h" -R; then
        fail "reverts the hunk $(grep -m1 '^@@' "$h" | cut -d' ' -f2-3) of $(git log -1 --format='%h %s' "$c") in $path"
        REVERTS=$((REVERTS + 1))
      fi
    done
  done
done < "$TMP/squash"
if [ "$JUDGED" = 0 ]; then
  echo "none  nothing to judge: main changed no file the squash keeps after the branch last did"
elif [ "$REVERTS" = 0 ]; then
  ok "no reverts of main's work, in the $JUDGED file(s) main changed after the branch last did"
fi

# --- Review ------------------------------------------------------------------------------------
if [ -z "$LOCAL" ]; then
echo "== Review"
if grep -qE '^(crates/|xtask/src/)' "$TMP/pr.names"; then
  REVIEW_AT=$(jq -r '[.comments[] | select(.body | split("\n")[0] | test("^[#* ]*Review[* ]*$"))
    | .createdAt] | max // empty' "$TMP/pr.json")
  LAST_COMMIT_AT=$(jq -r '[.commits[].committedDate] | max // empty' "$TMP/pr.json")
  if [ -z "$REVIEW_AT" ]; then
    fail "a code PR (crates/ or xtask/src/) without a 'Review' comment"
  elif [[ "$LAST_COMMIT_AT" > "$REVIEW_AT" ]]; then
    ok "'Review' comment of $REVIEW_AT"
    warn "commits since the review (last $LAST_COMMIT_AT): check its findings were addressed"
  else
    ok "'Review' comment of $REVIEW_AT"
  fi
else
  ok "no code under crates/ or xtask/src/: no review needed"
fi

# --- GitHub's state ------------------------------------------------------------------------------
echo "== Mergeable"
for _ in 1 2 3 4 5 6; do
  gh pr view "$PR" --json mergeable,mergeStateStatus,isDraft,state,headRefOid > "$TMP/state.json"
  [ "$(jq -r .mergeable "$TMP/state.json")" != UNKNOWN ] && break
  sleep 5
done
read -r STATE DRAFT MERGEABLE MSS NOW_HEAD < <(jq -r '[.state, .isDraft, .mergeable,
  .mergeStateStatus, .headRefOid] | @tsv' "$TMP/state.json")
[ "$STATE" = OPEN ] || fail "the PR is $STATE"
[ "$DRAFT" = false ] || fail "the PR is a draft"
[ "$NOW_HEAD" = "$HEAD_SHA" ] || fail "the branch moved during the check (now ${NOW_HEAD:0:9}): run it again"
case "$MERGEABLE/$MSS" in
  MERGEABLE/CLEAN|MERGEABLE/UNSTABLE|MERGEABLE/HAS_HOOKS) ok "$MERGEABLE/$MSS" ;;
  MERGEABLE/BEHIND)
    if [ "$MERGE" = 0 ]; then
      warn "$MERGEABLE/$MSS: --merge updates the branch"
    else
      # Main moved during the CI wait: update and check again, unless something else failed.
      [ "${#FAILS[@]}" = 0 ] && update_if_behind
      fail "behind main: run it again"
    fi ;;
  *) fail "mergeable state $MERGEABLE/$MSS" ;;
esac
fi

# --- Verdict ---------------------------------------------------------------------------------------
echo
if [ "${#FAILS[@]}" != 0 ]; then
  echo "NOT READY: ${PR:+#$PR}${LOCAL}, ${#FAILS[@]} failure(s):"
  printf '  - %s\n' "${FAILS[@]}"
  exit 1
fi
echo "READY: ${PR:+#$PR}${LOCAL}"
for f in ${ALLOWED_USED[@]+"${ALLOWED_USED[@]}"}; do
  for i in "${!ALLOW_PATHS[@]}"; do
    [ "${ALLOW_PATHS[$i]}" = "$f" ] && echo "  allowed merge-only change: $f (${ALLOW_REASONS[$i]})" && break
  done
done
if [ "$MERGE" = 1 ]; then
  gh pr merge "$PR" --squash --match-head-commit "$HEAD_SHA" || exit 1
  if [ "$(git rev-parse --abbrev-ref HEAD)" = main ]; then git pull -q --ff-only; else git fetch -q origin; fi
  echo "merged #$PR; main is now $(git rev-parse --short origin/main). Check main's CI next."
fi
exit
}
