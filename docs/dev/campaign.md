# Campaigns

The rules are `spec/02-worlds.md` (campaigns, the showcase, the Ascmearc) and `spec/06-content.md`
(scenarios, saves). A campaign's places and people are its data; their comments say what each
is.

## What a campaign owns

A campaign is a directory `assets/campaigns/<id>/` holding one world: `campaign.toml`
(`content/campaign.rs::CampaignDef`), `levels/` (its overworld and every hand-made level),
`scenarios/`, optional `vaults/`, and its own rows of any table under `data/` (its people and
bosses in `creatures/`). Everything else under `assets/` is shared engine data. There are two: the Ascmearc
(`kind = "campaign"`, the world to play) and the showcase (`kind = "test"`, the test world). The
release build, New run, and the wiki describe only campaigns of kind `campaign`.

- Ids are global slugs, unique across every campaign (`Table`, `content/table.rs`); namespacing, if
  ever wanted, is a prefix in the slug.
- `ContentFiles::campaign_order`: kind `campaign` in path order, then the test ones. Every table
  reads in this order, shared entries first, so a build without the test world numbers a real
  campaign's creature types exactly as a build with it does.
- Each entry remembers its campaign (`campaign::of_path`).
- The shared background chapters name none of the march's places: Old English names stay in a
  campaign's own chapters.

## The checks

`Content::check_campaigns` and `Content::validate`:

- A campaign's file names its own campaign's or shared levels, creature types, branches, and
  vaults, never another campaign's (stairs, scenarios, quests, legends, populations, dialogue).
- Shared data names shared creature types only. Any creature may have any trait; a trait quest's
  text lists only the types its campaign's runs can meet (`Content::kinds_in`).
- A campaign's vaults stamp only on its own branches (`Vault::stamps_on`); a branch's pinned
  vaults are shared or its own campaign's.
- Hellegeat is the one shared branch: no campaign's level or quest may name it, and its fiends
  join no other population.
- No quest names an endless branch's level.
- A campaign's `data/plurals.toml` may add words but never give one another plural.
- At most one `overworld` level a campaign; `start` is one of its own scenarios;
  `lost_and_found` names a place of its own level.
- Top-level `levels/`, `scenarios/`, or `data/quests.toml` belong to no campaign and are not
  checked: test fixtures insert them.

## A run's campaign

`WorldState::campaign` (saved, hashed, and checked against the scenario by
`World::from_state`) is the scenario's campaign, `""` for a fixture outside every campaign.
Local areas belong to the campaign's overworld (`cargo dev-cli gen --campaign`). The fingerprint
is `Content::fingerprint_for(campaign)`: the shared groups, that campaign's levels and branches,
and the creature types, factions, and faiths up to the last the run may meet. **A save of a real
campaign therefore loads in a developer build that also holds the test world.**

## New run

A release build lists the start of every campaign of kind `campaign`; a developer build (debug or
`--dev`) every scenario under its campaign's name. **One row skips the step**: a release build
has one scenario, so `NewRunScreen::skips` opens the race step at once over the unseen New run
screen, and Esc on the race goes back to the main menu. The Characters screen names a save's
campaign only when more than one is installed.

## The test world in release builds

**Test content never appears in a release.** The cargo feature `showcase` holds it, off by
default: a plain build, `cargo install` included, is a release build, and dev commands opt in.

- `ascmearc-assets` has the feature; `ascmearc`, `ascmearc-app`, and `ascmearc-cli` forward it
  with an empty default, and the workspace takes `ascmearc-assets` with `default-features =
  false`. `xtask` asks for it (the wiki, goldens, and benchmarks read the test world).
  `ascmearc-simulation` has no feature: it embeds nothing, and its tests read all of `assets/`.
- The client's and the CLI's tests take `ascmearc-assets` as a dev-dependency with `showcase`, so
  `cargo test --workspace` has the test world and `cargo build -p ascmearc` has none.
- Without the feature the build script and `ascmearc_assets::from_dir` leave out every file under
  `campaigns/showcase/`, so `--content-dir assets` on a release build has no test world either.
- `cargo dev` and `cargo dev-cli` (`.cargo/config.toml`) turn it on; the xtask commands that run
  the game pass it; `cargo xtask web` and the `Release` workflow build the plain default.
- Without a scenario named, the game starts `Content::default_scenario`: the showcase where it is
  built in, else the first campaign's start.
- **Guards**: `crates/ascmearc-assets/tests/release_content.rs` checks the release content holds
  one campaign and nothing of kind `test`; CI's `release-config` job (on `main`, and on a PR that
  touches what it alone checks) builds the release configuration, runs it, and expects `ascmearc-cli dump --scenario showcase` to fail; the
  `Release` workflow and `cargo xtask web` check the binaries hold no
  `campaigns/showcase/campaign.toml`.

## Endings

A run ends by death or by an **ending**: a row of a campaign's `data/endings/` (field reference
`assets/data/endings.toml`), with a `rank`, an `outcome` (`victory`, `loss`), its place (a level
and a named place there), its words (lines of data), and its conditions (`carries`, `slain`,
`lives`). **No Rust names an ending.**

- **The load checks**: the level is the campaign's and holds exactly one place of that name; the
  conditions name uniques; every text is there; **at every place the lowest-ranked rows have no
  condition, so leaving there always ends the run**.
- `World::ending_here()` gives the rows that hold at the player's cell, highest rank first;
  `PerceptionView::departure` is the first, the row the client offers.
- `Action::Depart` (`depart`) sets `WorldState::ending` where a row holds, else is refused with no
  time; no time passes and no creature acts once it is set.
- **`World::run_over()` (death or ending) is the one test of whether the run goes on**; what
  means the death itself reads `death()`. The client's side: `screens.md` "Leaving by an ending".
- A file of the table may hold the campaign's one `[errand]`, the quest log's first entry
  (`creatures.md`).

## Decisions

- The Ascmearc's place is Beorggeat: the road home (a loss, always met), the ring in exile, and
  over Beorggeat; the exile ranks below the duke slain (the owner).
- Dēopgang's way in is an ordinary location with no quest gate (the owner).
- No ending row needs an NPC: nobody must be met to find a place of leaving or to leave by it
  (the owner).
