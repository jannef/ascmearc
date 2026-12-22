#!/usr/bin/env bash
# Build slots: a fixed set of git worktrees, each with its own Cargo target dir, reused by agent
# after agent (ops/agents/rules.md "Build slots" says how agents use them).
#
#   slot.sh acquire SLUG [BRANCH]       take a free slot; prints its worktree and the env to build with.
#                                       A target over MAX_GB is emptied first, and the acquire is
#                                       refused while the disk has under MIN_FREE_GB free
#                                       When none is free for SLUG it fails and SLUG has a place in
#                                       line (first come, first served): ask again within LAPSE_MIN
#                                       minutes, the same way, to keep it
#   slot.sh release SLUG [--discard]    give SLUG's slot back (refuses unpushed or uncommitted work)
#   slot.sh mine SLUG                   print the worktree of the slot SLUG holds; fail if it holds none
#   slot.sh status                      each slot: lock owner and age, branch, target and incremental size; the line
#   slot.sh trim [N] [--max-gb G] [--force]  delete target/**/incremental; say if a target is still over G GB
#   slot.sh init N                      create slots 1..N (skips those that exist)
#
# A slot is <root>/slot-<n>/ holding wt/ (the worktree), target/ (CARGO_TARGET_DIR), and, while
# taken, .lock/ (made with mkdir, which is atomic; .lock/owner says who). The target sits beside
# the worktree, so cleaning the worktree never touches it. <root>/.line/ holds the line: a file per
# waiting SLUG with the time it first asked, touched each time it asks again.
# Root: $ASCMEARC_SLOTS, else /build/slots on Linux, ~/projects/warlock-slots on macOS.
# Repository (for init): $ASCMEARC_REPO, else /build/ascmearc on Linux, ~/projects/warlock on macOS.
# CARGO_BUILD_JOBS: 4 on macOS, 6 on Linux. Works on macOS's bash 3.2.
set -uo pipefail

# The agents' key, where there is one: the default is refused or hangs while the Mac is locked.
if [ -z "${GIT_SSH_COMMAND:-}" ] && [ -f "$HOME/.ssh/config-agents" ]; then
  export GIT_SSH_COMMAND="ssh -F $HOME/.ssh/config-agents -o BatchMode=yes"
fi

MAX_GB=40
MIN_FREE_GB=100
LAPSE_MIN=5

if [ "$(uname -s)" = Linux ]; then
  ROOT=${ASCMEARC_SLOTS:-/build/slots}
  REPO=${ASCMEARC_REPO:-/build/ascmearc}
  JOBS=6
else
  ROOT=${ASCMEARC_SLOTS:-$HOME/projects/warlock-slots}
  REPO=${ASCMEARC_REPO:-$HOME/projects/warlock}
  JOBS=4
fi

die() { echo "slot.sh: $*" >&2; exit 1; }

usage() {
  sed -n '5,15p' "$0" | sed 's/^# *//' >&2
  exit 2
}

slots() { # the slot directories, in number order
  local d
  for d in "$ROOT"/slot-*; do [ -d "$d/wt" ] && echo "$d"; done | sort -t- -k2 -n
}

owner_field() { # owner_field SLOT KEY
  sed -n "s/^$2=//p" "$1/.lock/owner" 2>/dev/null
}

slot_of() { # the slot SLUG holds, if any
  local d
  for d in $(slots); do
    [ "$(owner_field "$d" slug)" = "$1" ] && { echo "$d"; return 0; }
  done
  return 1
}

kb() { du -sk "$1" 2>/dev/null | cut -f1; }
free_gb() { df -Pk "$ROOT" | awk 'NR == 2 { print int($4 / 1048576) }'; }
gb() { awk -v k="${1:-0}" 'BEGIN { printf "%.1f", k / 1048576 }'; }

incremental_kb() { # the size of every incremental/ dir under a target
  local total=0 d k
  while IFS= read -r d; do
    k=$(kb "$d"); total=$((total + ${k:-0}))
  done <<EOT
$(find "$1" -maxdepth 3 -type d -name incremental 2>/dev/null)
EOT
  echo "$total"
}

unpushed() { # commits on HEAD or the named branches that no origin branch has
  local refs="HEAD" b
  for b in "$@"; do
    git rev-parse -q --verify "refs/heads/$b" >/dev/null && refs="$refs refs/heads/$b"
  done
  # shellcheck disable=SC2086
  git rev-list $refs --not --remotes=origin
}

cmd_init() {
  local n=${1:-}
  case "$n" in '' | *[!0-9]*) usage ;; esac
  mkdir -p "$ROOT" || die "cannot create $ROOT"
  git -C "$REPO" fetch -q origin || die "git fetch failed in $REPO"
  local i=1
  while [ "$i" -le "$n" ]; do
    local d="$ROOT/slot-$i"
    if [ -d "$d/wt" ]; then
      echo "$d exists"
    else
      mkdir -p "$d/target"
      git -C "$REPO" worktree add -q --detach "$d/wt" origin/main || die "worktree add failed for $d"
      echo "$d created"
    fi
    i=$((i + 1))
  done
}

line() { # who waits, first come first: "<asked since> <slug>" each
  local f
  find "$ROOT/.line" -type f -mmin "+$LAPSE_MIN" -exec rm -f {} + 2>/dev/null
  for f in "$ROOT"/.line/*; do [ -f "$f" ] && echo "$(cat "$f") ${f##*/}"; done | sort -k1,1n -k2
}

cmd_acquire() {
  local slug=${1:-} branch=${2:-} d
  case "$slug" in '' | .* | */*) usage ;; esac
  if d=$(slot_of "$slug"); then
    die "$slug already holds $d (one slot per agent); release it first"
  fi
  [ -n "$(slots)" ] || die "no slots under $ROOT (slot.sh init N)"
  local got="" free=0 waiting place mine="$ROOT/.line/$slug"
  mkdir -p "$ROOT/.line"
  waiting=$(line)
  if [ -f "$mine" ]; then
    touch "$mine"
  else
    date +%s > "$ROOT/.line/.$slug" && mv "$ROOT/.line/.$slug" "$mine"
    waiting=$(line)
  fi
  place=$(awk -v s="$slug" '$2 == s { print NR }' <<< "$waiting")
  for d in $(slots); do [ -d "$d/.lock" ] || free=$((free + 1)); done
  # The first in line take the free slots, one each; nobody goes before them.
  if [ "${place:-1}" -le "$free" ]; then
    for d in $(slots); do
      if mkdir "$d/.lock" 2>/dev/null; then got=$d; break; fi
    done
  fi
  [ -n "$got" ] || die "all slots under $ROOT are busy or go to those before you (slot.sh status): $slug is number $place in line; ask again within $LAPSE_MIN minutes to keep the place, or report"
  d=$got
  printf 'slug=%s\nbranch=%s\nstart=%s\nstarted=%s\nhost=%s\n' "$slug" "$branch" \
    "$(date +%s)" "$(date '+%Y-%m-%d %H:%M')" "$(uname -n)" > "$d/.lock/owner"

  # The slot is ours and idle: a target grown past MAX_GB over earlier holders goes now, not when
  # the disk is already full.
  local size
  size=$(kb "$d/target")
  if [ "${size:-0}" -gt $((MAX_GB * 1048576)) ]; then
    echo "slot.sh: ${d##*/}'s target was $(gb "$size")G (over ${MAX_GB}G); emptied it" >&2
    rm -rf "${d:?}/target/"*
  fi
  free=$(free_gb)
  if [ "${free:-0}" -lt "$MIN_FREE_GB" ]; then
    rm -rf "$d/.lock"
    die "the disk has ${free}G free (under ${MIN_FREE_GB}G); no build starts. Report it to the integrator (slot.sh status, trim)"
  fi

  local wt="$d/wt" ok=1
  if ! git -C "$wt" fetch -q origin; then
    ok=0
  elif [ -z "$branch" ]; then
    git -C "$wt" checkout -q --detach origin/main || ok=0
  else
    # A branch deleted on GitHub is gone here too. This name only: pruning every branch would make
    # `release` refuse the slot of an agent whose PR has just merged.
    git -C "$wt" fetch -q --prune origin "+refs/heads/$branch*:refs/remotes/origin/$branch*" || ok=0
    # Its author may have it checked out in another worktree, where git lets nobody else have it: a
    # reviewer gets the pushed commit without the name.
    if git -C "$wt" worktree list --porcelain | grep -qxF "branch refs/heads/$branch" \
      && git -C "$wt" rev-parse -q --verify "refs/remotes/origin/$branch" >/dev/null; then
      echo "slot.sh: $branch is checked out elsewhere: this is origin/$branch, detached; push with HEAD:$branch" >&2
      git -C "$wt" checkout -q --detach "origin/$branch" || ok=0
      sed -i.bak 's/^branch=.*/branch=/' "$d/.lock/owner" && rm -f "$d/.lock/owner.bak"
    elif git -C "$wt" rev-parse -q --verify "refs/heads/$branch" >/dev/null \
      && [ -n "$(git -C "$wt" rev-list "refs/heads/$branch" --not --remotes=origin)" ]; then
      echo "slot.sh: a local branch $branch has commits no origin branch has; push or delete it first" >&2
      ok=0
    elif git -C "$wt" rev-parse -q --verify "refs/remotes/origin/$branch" >/dev/null; then
      git -C "$wt" checkout -q -B "$branch" "origin/$branch" || ok=0
    else
      git -C "$wt" checkout -q --no-track -B "$branch" origin/main || ok=0
    fi
  fi
  if [ "$ok" = 0 ]; then
    # Nor does it keep its place: asking again fails the same way and holds up the line.
    rm -rf "$d/.lock"
    rm -f "$mine"
    die "could not check out ${branch:-origin/main} in $wt; the slot is free again, the place in line gone. Asking again will not help: see the reason above"
  fi
  rm -f "$mine"
  echo "WORKTREE=$wt"
  echo "CARGO_TARGET_DIR=$d/target"
  echo "CARGO_BUILD_JOBS=$JOBS"
}

cmd_release() {
  local slug=${1:-} discard=0 d
  [ -n "$slug" ] || usage
  [ "${2:-}" = --discard ] && discard=1
  d=$(slot_of "$slug") || die "$slug holds no slot under $ROOT"
  local wt="$d/wt" branch current
  branch=$(owner_field "$d" branch)
  current=$(git -C "$wt" symbolic-ref -q --short HEAD)
  git -C "$wt" fetch -q origin || die "git fetch failed in $wt; nothing released"
  local dirty commits
  dirty=$(git -C "$wt" status --porcelain)
  # shellcheck disable=SC2086 # branch names hold no spaces; an empty one drops out
  commits=$(cd "$wt" && unpushed $branch $current)
  if [ "$discard" = 0 ] && [ -n "$dirty$commits" ]; then
    [ -n "$dirty" ] && { echo "uncommitted changes in $wt:"; echo "$dirty" | head -20; }
    # shellcheck disable=SC2086 # one argument per commit
    [ -n "$commits" ] && { echo "commits not pushed to origin:"; git -C "$wt" log --oneline --no-walk $commits | head -20; }
    die "nothing released: push the work, or release with --discard to throw it away"
  fi
  git -C "$wt" checkout -q -f --detach origin/main || die "checkout failed in $wt"
  git -C "$wt" reset -q --hard
  git -C "$wt" clean -q -fdx
  local b
  for b in $branch $current; do
    git -C "$wt" rev-parse -q --verify "refs/heads/$b" >/dev/null && git -C "$wt" branch -q -D "$b"
  done
  rm -rf "$d/.lock"
  echo "released $d"
}

cmd_mine() {
  local slug=${1:-} d
  [ -n "$slug" ] || usage
  if d=$(slot_of "$slug"); then
    echo "$d/wt"
  else
    # A path that does not exist, so `cd "$(slot.sh mine SLUG)"` fails: `cd ""` would succeed
    # and leave the caller where it was.
    echo "/nonexistent/$slug-holds-no-slot"
    die "$slug holds no slot under $ROOT; acquire one, or wait, never borrow another's"
  fi
}

cmd_status() {
  local d now
  now=$(date +%s)
  [ -n "$(slots)" ] || { echo "no slots under $ROOT"; return 0; }
  printf '%-8s %-24s %-8s %-36s %8s %8s\n' slot owner age branch target incr
  for d in $(slots); do
    local owner="-" age="-" start branch
    if [ -d "$d/.lock" ]; then
      owner=$(owner_field "$d" slug); owner=${owner:-"(no owner file)"}
      start=$(owner_field "$d" start)
      [ -n "$start" ] && age="$(((now - start) / 60))m"
      [ "$(owner_field "$d" host)" = "$(uname -n)" ] || owner="$owner@$(owner_field "$d" host)"
    fi
    branch=$(git -C "$d/wt" symbolic-ref -q --short HEAD || echo "(detached)")
    printf '%-8s %-24s %-8s %-36s %7sG %7sG\n' "${d##*/}" "$owner" "$age" "$branch" \
      "$(gb "$(kb "$d/target")")" "$(gb "$(incremental_kb "$d/target")")"
  done
  line | awk -v now="$now" '{ printf "waiting %d: %s, %dm\n", NR, $2, (now - $1) / 60 }'
}

cmd_trim() {
  local only="" max=$MAX_GB force=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --max-gb) max=${2:-}; shift ;;
      --force) force=1 ;;
      *[!0-9]* | '') usage ;;
      *) only=$1 ;;
    esac
    shift
  done
  case "$max" in '' | *[!0-9]*) usage ;; esac
  local d
  for d in $(slots); do
    [ -z "$only" ] || [ "${d##*/}" = "slot-$only" ] || continue
    local took=0
    if mkdir "$d/.lock" 2>/dev/null; then
      took=1
      printf 'slug=trim\nstart=%s\nhost=%s\n' "$(date +%s)" "$(uname -n)" > "$d/.lock/owner"
    elif [ "$force" = 0 ]; then
      echo "${d##*/}: held by $(owner_field "$d" slug); skipped (--force to trim anyway)"
      continue
    fi
    local inc
    inc=$(incremental_kb "$d/target")
    find "$d/target" -maxdepth 3 -type d -name incremental -prune -exec rm -rf {} + 2>/dev/null
    local size
    size=$(kb "$d/target")
    echo "${d##*/}: removed $(gb "$inc")G of incremental data; target now $(gb "$size")G"
    if [ "${size:-0}" -gt $((max * 1048576)) ]; then
      echo "${d##*/}: still over ${max}G: clear it with 'rm -rf $d/target/*' while the slot is free"
    fi
    [ "$took" = 1 ] && rm -rf "$d/.lock"
  done
}

cmd=${1:-}
[ $# -gt 0 ] && shift
case "$cmd" in
  acquire) cmd_acquire "$@" ;;
  release) cmd_release "$@" ;;
  mine) cmd_mine "$@" ;;
  status) cmd_status ;;
  trim) cmd_trim "$@" ;;
  init) cmd_init "$@" ;;
  *) usage ;;
esac
