# Agents for Ascmearc: the roles, their briefs, and the cloud launchers

Every job the integrator hands out goes to one of the roles below, as a local subagent (its brief
in `local/`; it builds in a build slot, `rules.md` "Build slots"). The cloud launchers are kept but
unused ("Cloud agents").

**`rules.md` is the one copy of what every brief shares**, local and cloud: how a change lands,
the house rules, tests, each shared role's steps, performance and the measurement lock, and the
local agents' setup, build slots, and the Linux build box. A role only the local side has (the
researcher) keeps its steps in its brief. Each brief keeps only its role, its
spawn fields, and its environment, and tells the agent to read `rules.md` from `main` (`git fetch origin && git
show origin/main:ops/agents/rules.md`), never from the PR's branch it works on, which may hold an
older copy. Change a shared rule there, once. Every agent, local or cloud, reads it at run time,
so a merged change to `rules.md` reaches every job at once.

## Roles

**Models** (the owner, 2026-12-22): Opus 5.6 for everything, and it does every review: of 17 known
findings in twelve PRs Sonnet found 4, a fresh Opus 7. Sonnet 5.6 is on trial for mechanical work a
test, a script, or a diff can check (comments, docs, renames, test moves, bookkeeping), never for
rules, shaders, performance, designs, player text, or the merge and CI tooling. No Fable.

| Role | When | Local brief | Cloud launcher |
|---|---|---|---|
| Feature agent | issues to one open PR; stops there | `local/feature.md` | `engineer.sh build` |
| Reviewer | every code PR before it merges: one `## Review` comment; merges when NOTES say MERGE (local only) | `local/reviewer.md` | `engineer.sh review` |
| Design reviewer | a draft design PR, read cold and checked against the code before approval | `local/design-reviewer.md` | `engineer.sh review` (a `docs/design/`-only PR) |
| Finisher | a PR that is next: CI, accepted review findings, the merge of main; merges when told (local only) | `local/finisher.md` | `finish.sh` (never merges) |
| Conflict resolver | a conflict the integrator judged simple: resolve, push, no checks | `local/conflict-resolver.md` | none (fast locally) |
| Clip recorder | captures, clips, and variants of a visible change, posted on its PR | `local/clips.md` | none |
| Researcher | web research with quoted sources and verified licences | `local/researcher.md` | none (the sandbox has no web) |
| Escalation | a PR a finisher or the integrator could not fix | a feature or finisher brief with the problem in NOTES | `engineer.sh fix` |
| Designer | a draft `docs/design/` PR | `local/design.md` | `engineer.sh design` |
| Issue splitter | a merged design into issues | none | `engineer.sh issues` |

Local spawn fields common to the briefs: SLUG (the prefix for temp files and the build slot's lock),
SCRATCHPAD (the integrator's, shared), NOTES; each brief names the rest. No agent merges except a
local reviewer or finisher whose NOTES say MERGE (a reviewer only after its `## Review` is posted),
through `merge-check.sh` only (on a failure it reports); the integrator merges the rest, and only the integrator ever merges by hand (`docs/dev/merging.md`
"The integrator's merge").

## Briefing (the integrator)

A spawn message points the agent at its `local/<role>.md` and gives the fields; the brief and
`rules.md` carry everything else, so the message restates no rule. In NOTES:

- name the existing mechanism with the same goal, or say none exists after searching, and whether
  the work extends, replaces, or removes it (the owner, 2026-12-02);
- in a design or pitch brief, describe the quality wanted, never an existing feature as the model
  or the counter-example (the owner, 2026-11-19);
- never brief an issue labelled `deferred` unless the owner asks for it, nor one with something
  under **Open** ("Issues" in `rules.md`): settle that first.

Sound findings of a review or an audit become issues at once, grouped as the integrator sees fit,
with no list for the owner to approve (the owner, 2026-12-22); only gameplay, looks, and taste go to
the owner.

## Where local jobs build

A job sends its builds, tests, smoke tests, and GPU measurements to the Linux build box `caccy`
when it is up, and runs them on the Mac when it isn't (`rules.md` "The Linux build box"). The Mac
gets too hot (the owner, 2026-12-24): use it beside the box only when all four slots there are held
or its load is over about 24.

## Watching running agents (the integrator)

The owner should never be the one to notice a stuck agent (owner, 2026-12-03). At every PR sweep
(every two hours while agents run, none while nothing does), and whenever an agent runs unusually long (past about 45 minutes for a feature),
the integrator:

- lists the agents: one whose report has been acted on is stopped
  (TaskStop), even when it shows as completed but still holds a shell;
- looks at the background loops (`ps -eo pid,ppid,etime,command`, the parents of `sleep`): a loop
  that can never end (a `pgrep -f` that matches itself, a wait on a file nothing writes or a PID
  long gone) is killed, only that one, and its agent is told how to wait (`rules.md`, "Background
  shells") and to wrap up;
- asks the reviewer of a PR that has been green for 15 minutes what it waits for: reading takes
  minutes, and a queue for a build slot is no reason (`rules.md` "Reviewing a PR");
- keeps at most two open PRs per agent while CI has a queue;
- asks an agent stuck on one step for long to report what it has, and stops and restarts the job
  fresh if it doesn't answer.

What was unstuck goes in the sweep's report. The build slots get their daily check too (`rules.md`
"Build slots": `slot.sh status` and `trim` on each machine, stale locks cleared).

## What coordinating costs (the integrator)

Coordinating 0.30.0's sound was the largest single part of its tokens (22 %, some of it for other
work): about 2,900 reports in four days, each answered with the whole conversation read again,
243,000 tokens a step (the owner, 2026-12-29: "a little excessive"). So:

- an agent gets one whole job and reports once (`rules.md` "Always"); say so in the brief when a
  resumed agent has the old habit;
- CI, the merge check, and the merge are one background command that ends once, not three to look at;
- what doesn't depend on each other goes into one step, and nothing is polled;
- what the next conversation needs is written down when it is decided, so that the owner can shorten
  this one between jobs: `/clear` between kinds of work, after a short handover file; `/compact`
  within one, at about 200,000 tokens.

## Weekly review (the integrator, every Monday)

The owner, 2026-12-20: "every monday, review PRs of the last week and lessons learned, and
automatically refine our ways of working even if I do not remember to ask for it". The integrator
(or a scheduled agent):

- reads the last week's merged and closed PRs, their reviews, finishers' fixes, reverts, and the
  bugs filed;
- reads the last `Ignored tests` run (`gh run list --workflow ignored-tests.yml --limit 1`), whose
  failure nothing else reports, and fixes or files a red one;
- finds the repeated failures: the same kind of finding in several reviews, fixes that needed a
  finisher, band-aids, size overruns, docs growth;
- opens one PR to `rules.md` and the briefs that changes the rules behind them, sized by "Every
  line is a cost" and deleting more than it adds where it can; each change cites its PRs;
- puts the week's size report in it: Rust lines by tests, logic, client, and tools; `docs/dev/`
  lines; the week's net; against the baseline of 2026-12-19 at 27efb1be5 (703k Rust, 254k of it
  in test files);
- merges it after a fresh review, unless it changes CLAUDE.md or an owner decision: the owner
  merges those.

## Cloud agents

Unused since the API credits ran out (2026-12-01); the launchers stay. `engineer/agent.md` and
`finisher/agent.md` are Claude Managed Agents in a Linux sandbox with lavapipe
(`finisher/environment.yaml`), applied with `ant apply` on those three files (`claude-lock.json`
is committed). `engineer.sh build|fix|design|review|issues` and `finish.sh` start a job
(`session.sh` reads the GitHub token from the Keychain and caps the session's spend,
`BUDGET_CENTS`); `spend.sh` lists what sessions cost. Check on a session with `ant
beta:sessions retrieve --session-id <id>`: a cloud session never notifies the integrator. Ask the
owner before using them again.
