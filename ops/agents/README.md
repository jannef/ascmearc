# Managed Agents: cloud agents for Ascmearc

Claude Managed Agents run in a cloud sandbox and are billed to the API usage credits, not the
subscription. Each one does a job that a local subagent would otherwise do, with the same brief and
the same stopping point, so choosing the cloud never adds a step: it only moves where the work
runs and which quota pays for it.

| Agent | Model | Replaces | Launcher |
|---|---|---|---|
| `finisher/agent.md` | Opus 5.5 (`finish.sh` overrides the agent's Sonnet; `MODEL=` to change) | the local Sonnet finisher (`local/finisher.md`): CI fixes, the merge of main, golden references made in the sandbox, an early push once conflicts are fixed, then verification | `finish.sh <PR> <BRANCH> [GOLDEN_RUN] [NOTES]` |
| `engineer/agent.md` | Opus 5.5 (Fable 5.2 with `MODEL=claude-fable-5-2`) | the local Opus feature agent (`local/feature.md`), the integrator's escalation helper, a design-doc agent, issue filing | `engineer.sh build\|fix\|design\|issues ...` |

Both stop at a pushed branch or an open PR and never merge; the integrator merges as usual.

**`rules.md` is the one copy of what every brief shares**, local and cloud: the house
rules, golden screenshots, the steps of building and of finishing a PR, and the local agents'
disk and background-shell rules. Each brief keeps only its role, its spawn fields, and its
environment, and tells the agent to read `rules.md` from the repository. Change a shared rule
there, once. The cloud agents read it from the checkout at run time, so a change to `rules.md`
needs no `ant apply`; a change to an `agent.md` still does (below).

## Choosing local or cloud (the integrator decides)

For each job, pick **one** place to run it; never both, and never a cloud run "to double-check"
a local one.

- **Subscription quota comfortable, API credits low:** local subagents, as before.
- **Subscription quota tight** (near the weekly limit, the quota-hold pattern): send new jobs to
  the cloud instead of pausing them. Jobs already running locally stay local.
- **Otherwise** prefer the cloud for jobs that run long without needing the integrator's context:
  finishers, `build` from well-specified issues, `fix`, `design`, `issues`.
- **Stay local** when the job needs macOS (a platform bug, the app bundle), the owner's machine,
  or an agent's existing worktree (the cloud starts from what is pushed).
- Fable (`MODEL=claude-fable-5-2`) costs 2.5x Opus at list price: only for what the local rules
  would give Fable (foundations, design docs, a `fix` Opus already failed).

## Jobs

    ops/agents/finish.sh 224 wp-218-names "" "merge main now; #260 and #258 landed"
    ops/agents/engineer.sh build  wp-237-h1 "#237" "after #236 merged"
    ops/agents/engineer.sh fix    wp-237-h1 284 "clippy: ... (error text)" "finisher re-ran tests"
    MODEL=claude-fable-5-2 ops/agents/engineer.sh design design-resources resources "issue #225"
    ops/agents/engineer.sh issues docs/design/resources.md M9

- `build`: issues → an open PR, verified on Linux (fmt, clippy, tests, wiki, replays, captures,
  and `cargo xtask golden`, which is meaningful here: the sandbox has the same lavapipe as CI). It
  names the golden entries its change alters; the finisher makes the references (below).
- `fix`: the escalation path (memory: integrator-escalates-automatically). Pass the error and what
  was tried. Opus first; `MODEL=claude-fable-5-2` if Opus fails.
- `design`: a draft PR adding only `docs/design/<topic>.md` (or a revision of one after review).
- `issues`: splits a merged design into issues.

Each launcher prints the session id. Check on it with `ant beta:sessions retrieve --session-id <id>`
(status `idle` with `stop_reason` `end_turn` = done; read the last agent message with `ant
beta:sessions:events list --session-id <id>`). Don't stream or poll in a loop; look when the
PR or branch should be there.

## Budgets

`ops/agents/spend.sh [YYYY-MM-DD]` lists every session since that date (default: the 1st of the
month) with its list-price cost and the total; check it before choosing the cloud for a big job.
The monthly credit allowance itself is not visible through the API: ask the owner if unsure.

Per-session caps at list price (`BUDGET_CENTS` overrides): finisher $5, build $20, fix $10,
design $10, issues $3. At the cap the session pauses (`stop_reason: budget_reached`); raise it
with a session update to resume, or let a fresh job pick up the pushed branch. Session time costs
$0.08/hour on top of tokens.

## Credentials

- **Golden references** are made in the sandbox, not by a CI update run: the finisher runs
  `WGPU_BACKEND=vulkan cargo xtask golden`, views every difference, runs `--update`, keeps the
  images the PR explains, and commits them with its merge of main (CLAUDE.md "Golden
  screenshots"; the sandbox's lavapipe has matched CI's every time so far). So a PR whose
  captures change gets a cloud finisher. The cloud token gets HTTP 403 on `gh workflow run`
  (seen 2026-10-24): if the fallback CI update run is ever needed, the integrator dispatches it.

- `git push` goes through Anthropic's git proxy, which uses only the session's
  `github_repository` resource token: `session.sh` reads the PAT from the Keychain (`security
  find-generic-password -a jannef -s warlock-github-pat -w`) and sends it on stdin, never on a
  command line or in a file. The repo is mounted at `/workspace/ascmearc` with the branch checked
  out.
- The vault token is for `gh` (API, `gh run download`) only. It lives in vault
  `vlt_011CgLo82BAUBMmoHUVRfyRA` (`GH_TOKEN`, a fine-grained PAT on this repo only), managed
  outside these files. The PAT's permissions on this repo: contents, pull requests, actions,
  and issues, read/write.

## Environment

`finisher/environment.yaml` is the one environment for both agents: the Linux CI job's packages
plus Mesa lavapipe (`mesa-vulkan-drivers`, `libvulkan1`), so captures and `cargo xtask golden`
run with `WGPU_BACKEND=vulkan`; limited networking (GitHub, crates.io, Rust hosts).

## Apply

From the repo root (this writes and reads `claude-lock.json`, commit it):

    ant apply --dry-run -v ops/agents/finisher/agent.md ops/agents/finisher/environment.yaml ops/agents/engineer/agent.md
    ant apply ops/agents/finisher/agent.md ops/agents/finisher/environment.yaml ops/agents/engineer/agent.md

Name the files; do not pass `.`. A changed prompt makes a new agent version; sessions already
running keep theirs.
