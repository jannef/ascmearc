# Agents for Ascmearc: the roles, their briefs, and the cloud launchers

Every job the integrator hands out goes to one of the roles below, as a local subagent (its brief
in `local/`; it builds in a build slot, `rules.md` "Build slots") or as a Claude Managed Agent in
a cloud sandbox (billed to the API usage credits, not the subscription; `engineer/` and
`finisher/`, started by the scripts here). A cloud job does what the local one does, with the same rules and the same stopping
point, so choosing the cloud never adds a step: it only moves where the work runs and which quota
pays for it.

**`rules.md` is the one copy of what every brief shares**, local and cloud: how a change lands,
the house rules, tests, each shared role's steps, performance and the measurement lock, and the
local agents' setup, build slots, and the Linux build box. A role only the local side has (the
FX evaluator, the researcher) keeps its steps in its brief. Each brief keeps only its role, its
spawn fields, and its environment, and tells the agent to read `rules.md` from `main` (`git fetch origin && git
show origin/main:ops/agents/rules.md`), never from the PR's branch it works on, which may hold an
older copy. Change a shared rule there, once. Every agent, local or cloud, reads it at run time,
so a merged change to `rules.md` reaches every job at once and needs no `ant apply`; a change to
an `agent.md` still does (below).

## Roles

**Models**: Opus 5.5 at least for any work on code, docs, data, reviews, or finishing (never
Sonnet; the owner, 2026-11-20). Sonnet only for GitHub bookkeeping (labels, issue checklists,
listing), which needs no brief. Fable 5.2 (`model: "fable"` locally, `MODEL=claude-fable-5-2` in
the cloud) for foundations and large cross-cutting refactors, design documents, escalations a
job Opus already failed; it costs 2.5x Opus at list price. The owner, 2026-12-01: "be
considerate of fable usage. only when you think it's beneficial": Opus is the default
everywhere; Fable only where it clearly pays.

| Role | Model | When | Local brief | Cloud launcher |
|---|---|---|---|---|
| Feature agent | Opus (Fable for the cases above) | issues to one open PR; stops there | `local/feature.md` | `engineer.sh build` |
| Reviewer | Opus | every code PR before it merges: one `## Review` comment | `local/reviewer.md` | `engineer.sh review` |
| Design reviewer | Opus (Fable for a foundation) | a draft design PR, read cold and checked against the code before approval | `local/design-reviewer.md` | `engineer.sh review` (a `docs/design/`-only PR) |
| Finisher | Opus | a PR that is next: CI, accepted review findings, the merge of main; merges when told (local only) | `local/finisher.md` | `finish.sh` (never merges) |
| Conflict resolver | Opus | a conflict the integrator judged simple: resolve, push, no checks | `local/conflict-resolver.md` | none (fast locally) |
| Clip recorder | Opus | captures, clips, and variants of a visible change, posted on its PR | `local/clips.md` | none |
| FX friction evaluator | Opus (Fable when the change is foundational) | the FX team's friction reports: which engine change, if any | `local/fx-evaluator.md` | none |
| Researcher | Opus | web research with quoted sources and verified licences | `local/researcher.md` | none (the sandbox has no web) |
| Escalation | Opus, then Fable | a PR a finisher or the integrator could not fix | a feature or finisher brief with the problem in NOTES | `engineer.sh fix` |
| Designer | Opus (Fable for a foundation) | a draft `docs/design/` PR | `local/design.md` | `engineer.sh design` |
| Issue splitter | Opus | a merged design into issues | none | `engineer.sh issues` |

Local spawn fields common to the briefs: SLUG (the prefix for temp files and the build slot's lock),
SCRATCHPAD (the integrator's, shared), NOTES; each brief names the rest. No agent merges except a
local finisher whose NOTES say MERGE, through `merge-check.sh` only (on a failure it reports); the
integrator merges the rest, and only the integrator ever merges by hand (`docs/dev/merging.md`
"The integrator's merge").

## Briefing (the integrator)

A spawn message points the agent at its `local/<role>.md` and gives the fields; the brief and
`rules.md` carry everything else, so the message restates no rule. In NOTES:

- name the existing mechanism with the same goal, or say none exists after searching, and whether
  the work extends, replaces, or removes it (the owner, 2026-12-02);
- in a design or pitch brief, describe the quality wanted, never an existing feature as the model
  or the counter-example (the owner, 2026-11-19);
- never brief an issue labelled `deferred` unless the owner asks for it.

## Choosing local or cloud (the integrator decides)

For each job, pick **one** place to run it; never both, and never a cloud run "to double-check"
a local one.

- **Subscription quota comfortable, API credits low:** local subagents, as before.
- **Subscription quota tight** (near the weekly limit, the quota-hold pattern): send new jobs to
  the cloud instead of pausing them. Jobs already running locally stay local.
- **Otherwise** prefer the cloud for jobs that run long without needing the integrator's context:
  finishers, `build` from well-specified issues, `fix`, `design`, `review`, `issues`.
- **Stay local** when the job needs macOS (a platform bug, the app bundle), the owner's machine,
  or work an agent left unpushed in its build slot (the cloud starts from what is pushed).

A local job sends its heavy builds, tests, goldens, smoke tests, and GPU measurements to the Linux
build box `caccy` when it is up, and runs them on the Mac when it isn't (`rules.md` "The Linux
build box"). Balance the two rather than sending everything to one: check `uptime` on both
before a brief and move agents when one side saturates.

## Watching running agents (the integrator)

The owner should never be the one to notice a stuck agent (owner, 2026-12-03). At every PR sweep,
and whenever an agent runs unusually long (past about 45 minutes for a feature, 20 for a review),
the integrator:

- lists the agents, every sweep without exception: one whose report has been acted on is stopped
  (TaskStop), even when it shows as completed but still holds a shell;
- looks at the background loops (`ps -eo pid,ppid,etime,command`, the parents of `sleep`): a loop
  that can never end (a `pgrep -f` that matches itself, a wait on a file nothing writes or a PID
  long gone) is killed, only that one, and its agent is told how to wait (`rules.md`, "Background
  shells") and to wrap up;
- asks an agent stuck on one step for long to report what it has, and stops and restarts the job
  fresh if it doesn't answer.

What was unstuck goes in the sweep's report. The build slots get their daily check too (`rules.md`
"Build slots": `slot.sh status` and `trim` on each machine, stale locks cleared).

## Jobs

    ops/agents/finish.sh 224 wp-218-names "merge main now; #260 and #258 landed"
    ops/agents/engineer.sh build  wp-237-h1 "#237" "after #236 merged"
    ops/agents/engineer.sh fix    wp-237-h1 284 "clippy: ... (error text)" "finisher re-ran tests"
    MODEL=claude-fable-5-2 ops/agents/engineer.sh design design-resources resources "issue #225"
    ops/agents/engineer.sh issues docs/design/resources.md "<MILESTONE>"
    ops/agents/engineer.sh review 2302 "check the DSP against its definitions"

- `build`: issues → an open PR, verified on Linux (fmt, clippy, tests, wiki, replays, captures;
  `cargo xtask golden` is authoritative there: the sandbox has lavapipe).
- `fix`: the escalation path (memory: integrator-escalates-automatically). Pass the error and what
  was tried. Opus first; `MODEL=claude-fable-5-2` if Opus fails.
- `design`: a draft PR adding only `docs/design/<topic>.md` (or a revision of one after review).
- `issues`: splits a merged design into issues.
- `review`: a `## Review` comment on a code PR (simple findings fixed and pushed), or a `## Design review`
  on a design PR; the PR's branch is looked up with `gh`.

Each launcher prints the session id. Check on it with `ant beta:sessions retrieve --session-id <id>`
(status `idle` with `stop_reason` `end_turn` = done; read the last agent message with `ant
beta:sessions:events list --session-id <id>`). A cloud session never notifies the integrator:
while one runs, keep one background watcher that polls `retrieve` every few minutes and exits
when a session goes idle, and re-arm it after each.

## Budgets

`ops/agents/spend.sh [YYYY-MM-DD]` lists every session since that date (default: the 1st of the
month) with its list-price cost and the total; check it before choosing the cloud for a big job.
The monthly credit allowance itself is not visible through the API: ask the owner if unsure.

Per-session caps at list price (`BUDGET_CENTS` overrides): finisher $5, build $20, fix $10,
design $10, review $20, issues $3; a Fable review of a large PR may need `BUDGET_CENTS=3000`. At
the cap the session pauses (`stop_reason: budget_reached`); raise it with a session update to resume, or let a fresh job pick up the pushed
branch. Session time costs $0.08/hour on top of tokens.

## Credentials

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

`finisher/environment.yaml` is the one environment for both cloud agents: the Linux CI job's
packages plus Mesa lavapipe (`mesa-vulkan-drivers`, `libvulkan1`), so captures and `cargo xtask golden`
run with `WGPU_BACKEND=vulkan`; limited networking (GitHub, crates.io, Rust hosts).

## Apply

From the repo root (this writes and reads `claude-lock.json`, commit it):

    ant apply --dry-run -v ops/agents/finisher/agent.md ops/agents/finisher/environment.yaml ops/agents/engineer/agent.md
    ant apply ops/agents/finisher/agent.md ops/agents/finisher/environment.yaml ops/agents/engineer/agent.md

Name the files; do not pass `.`. A changed prompt makes a new agent version; sessions already
running keep theirs.

After an apply, smoke-test a changed agent cheaply: `KICKOFF` replaces any launcher's job message
(`session.sh`), so a one-line question on `main` with a small cap costs cents, for example

    KICKOFF="Say which model you run on and the first heading of ops/agents/rules.md, then stop." \
      CHECKOUT=main BUDGET_CENTS=50 ops/agents/finish.sh 0 main
