#!/usr/bin/env bash
# Start a finisher session for a PR: ops/agents/finish.sh <PR> <BRANCH> [NOTES]
# Run from the repo root. Overrides for a smoke test: KICKOFF="message" (replaces the finisher job,
# session.sh), CHECKOUT=main. BUDGET_CENTS (default 500) caps the session at list price. MODEL
# (e.g. claude-fable-5-2) overrides the agent's Opus for this session.
set -euo pipefail
set +x
[ $# -ge 2 ] || { echo "usage: $0 <PR> <BRANCH> [NOTES]" >&2; exit 2; }
. "$(dirname "$0")/session.sh"
PR=$1 BRANCH=$2 NOTES=${3:-"do not merge main"}
MSG="PR: $PR
BRANCH: $BRANCH
NOTES: $NOTES"
start_session ./ops/agents/finisher/agent.md "finish PR $PR" "${CHECKOUT:-$BRANCH}" \
  "${BUDGET_CENTS:-500}" "$MSG" "${MODEL:-}"
