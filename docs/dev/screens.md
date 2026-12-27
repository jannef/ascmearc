# Screens, input, and key commands

The rules are `spec/05-interface.md`. A screen's words are UI text under
`assets/lang/en/ui/`, never literals in its code (`localization.md` "UI text"); its keys stay
fixed in its code.

## Chokepoints

- **One screen stack** (`ui/screens.rs`, `ScreenStack`): every modal screen (menus, creation,
  the info pages, item lists, dialogue, death, the end, level-up) is on it. Add a screen there,
  never a second way to open, read keys for, or draw one.
- **A new screen** is a `ScreenName` value, a `Screen` variant with its `dispatch!` line and
  `Screen::new` arm, and its `ModalScreen` impl (most by one `modal!` line in `ui/modal.rs`).
- `Screens::open(ScreenName)` is the one way a screen opens: play keys, sub-screens, the startup
  menu, `--screen`, and the return to the menu. Back pops the top, so a sub-screen returns to the
  screen beneath as it was left; sub-screens read what was chosen below them off the stack.
- `input::route_keys` is the one reader of the frame's key events. A screen reads `press.nav`
  and `press.edit`, never a key code or a character, except list letters and digits and a text
  field's typed text. A held key's repeats only move and type
  (`Press::heeded`): they never open, close, choose, toggle, or act. An open or close applies at
  once; after a menu choice, or an action while an object list stays open, the rest
  of the frame's presses are dropped.
- **A screen that becomes the top again shows the run as it is now, never as it was when it
  opened**: every screen showing what an action can change rebuilds it in its `refresh`,
  keeping its selection. A `Dialog` is never left beneath another, so it needs none.
- **The mouse presses keys** (`input/pointer.rs`), so a screen has no code of its own for it: it
  draws every row that can be selected through `Panel::mark` (`Panel::row` and `PagedList` do),
  its keys through `Panel::footer`, and scrolls by `Scroll::follow`. Rows stand where they stood
  whichever is selected, or they would slip from under the pointer: a panel is as tall as its
  tallest details. A test tries every row of every snapshot case.
- `ui::draw` is the one step that writes the UI console. Footers name keys as bound
  (`ui::menu::Hints`), never a literal key.
- **Every lettered list of stacks is the one `PagedList`** (inventory, pick up, drop, throw,
  eat, read, identify, the equip choice, the abilities menu): never a list or
  scrolling of its own, nor its own reading of the list's keys, `>`, or footer (`press`, `draw`,
  `footer`). Letters restart on every page; screens hold stack positions, never letters, and send
  actions by position. Which stacks a list offers is core's
  (`ascmearc_simulation::item_list::ItemList`).
- **Every other page or list that scrolls uses `ui/scroll.rs`**: its window, arrows, keys, and
  their hint.
- **A new item ability** is an `ItemList` variant with its arm, its `Aim`, a `ScreenName` value,
  and one entry in `ObjectList::spec`.
- `Gameplay::beside` is the one input helper for what acts on a cell beside the player (open,
  close, chat, dig, a direction ability), from the perception only (`ascmearc_simulation::beside`).
  A direction ability with no target is unavailable; Listen and Wedge are left out without one (the
  owner).
- Prompts in the message line (directions, the go menu, look, aiming, `--more--`) are `InputMode`s, not
  screens. `--more--` is presentation only: dumps and replays never see pages, and the rules never
  ask (a `move` steps onto whatever is there).
- **A deed that would hurt someone peaceful asks in one place**, the end of `input::route_keys`,
  whichever key, menu, aim, or click chose it; whom it would hurt is the simulation's answer
  (`PerceptionView::wronged`). A new deed that can hurt is a line there, never a question of its
  own.
- A step asks at most one dialog, the first that applies: deep water, a known trap,
  a journey while hungry, an offer, leaving by an ending. Deep water comes first: it
  always asks, and any other answer would step in unasked.

## The one dialog

`ui/dialog_screen.rs`: **every confirmation is this screen with its own parameters**, never a
screen or prompt of its own. **A new question is a `Dialog` value at its call site**, built with
`Dialog::new(title, text).accept(..).decline(..).cancel(..)` or `Dialog::yes_no`, returned as
`ScreenAction::Dialog`, with no screen, prompt, `InputMode`, or key handling of its own. Fixed
keys: the menu keys and Enter, `y` for Accept, `n` for Decline; Esc picks Cancel (else Decline),
except in a dialog that must be answered (`Dialog::required`: the overworld encounter, the
owner's #796). The safe option is selected first. On wasm, quit saves and reloads the page, and
neither menu has Quit.

## Info pages

The screens about the player (Character, Inventory, Equipment, Skills, Magic, Quests, Talents,
Story) are an ordered group, `PAGES` in `ui/info_tabs.rs`; a page's position is its number.
**A new info screen joins the group**: one entry in `PAGES`, its panel sized with
`info_tabs::panel_width` (so the pages share one frame and the tab line stays put), and one
`info_tabs::draw_tabs` call in its `draw`; never a separate way to switch. The page keys are
fixed: the top-row digits and Tab (Shift reverses); `PrevPage` is the one rebindable back-style
command. Sub-steps of a page (the equip choice, item lists) are not pages and keep their digits;
the dialogue screen's digits ask about topics. The numpad on screens is navigation, never page
switching: it is matched by physical key whatever Num Lock says.

## Fixed and rebindable keys

**Only play-context commands are rebindable; the keys of menus, menu lists, screens, info
pages, prompts, dialogs, text fields, and the targeting mode are fixed** (the owner,
2026-10-26: "do not fucking make menus rebindable"; #1533). New ones are plain keys in
`settings/fixed.rs`, named in the screen's hint line, with no `KeyCommand` or `Context` entry.
The back-style commands (`Back`, `TextBack`, `MoreSkip`, `PrevPage`, `PrevTarget`, unbound)
stay rebindable exactly as they are (the owner, #644). The developer keys F2 to F9 are fixed and
listed by neither Controls nor `?`. How rebinding works: `settings.md` "Key bindings".

## Abilities

**Abilities (racial, class, skill, weapon skill and style, item, talent, birth sign) get no key
of their own**: they go into the one abilities menu (`a`).

- `ascmearc_simulation::ability` is the one registry. **A new ability** is a variant of `Ability`, a
  line in `Ability::every`, who has it (`had_by`), what it
  is good for and why no creature considers it, if none does (`purpose`: its tags and
  `player_only = "why"`, in its data file where it has one), and why it cannot be used now
  (`unavailable`). `Fit` is the one answer to whether it can: ready, blocked with the reason, or no,
  it does not belong here. Presentation reads `PerceptionView::abilities`; the `abilities` dump
  layer and the wiki's table read the same. Alignment never makes an ability unavailable.
- `ScreenAction::UseAbility` is the one way an ability is used: from the menu, its own key, or
  the quick repeat `X`. `Gameplay::use_ability` aims it (`Aim::Direction` through
  `Gameplay::beside`, `Aim::Cell` in the targeting mode, `Aim::Nothing` at once); one that
  cannot be used now is still applied, so the rules say why and take no time.
- The menu (`ui/abilities_screen.rs`) holds no list of abilities (the owner, #4305): each stands once
  under the first section with one of its tags (`content/purpose.rs`, `SECTIONS`), alphabetically.
  What has nothing here to act on is left out (`Fit::No`), what cannot be paid for or is blocked is
  greyed with its reason, and what fires by itself is on the Skills screen. Never an active's time. Its description box is as tall as the longest description on the list, so the
  panel keeps its height as the cursor moves.
- An ability with an action of its own may have a rebindable `KeyCommand`, unbound by default
  (`settings/keys.rs::UNBOUND`); never a default key. They stay (the owner, #644), listed by
  `settings/keys.rs::ABILITY_KEYS`, which Controls and `?` show last.
- Basic commands keep their keys: reading (`r`) is no ability, and a lantern is no ability (`u`
  turns the light ready, else digs).

## The story

`ui/story_screen.rs`, two looks of one screen: the opening (no tab line, the digits do not turn
it) and the Story info page. `screens::on_run_start` opens the opening only when the run is new,
`Game::story_due` is set, no screen is open, and the story is not empty. `Game::story_due` is
set by New run's Start and by a fresh start without `--capture`; never by Continue, a resume, or
a replay. Nothing is saved: a run resumed on turn 0 reads it on the page.

## Leaving by an ending

`<` where `PerceptionView::departure` offers a row asks the one dialog
(`step_dialogs::depart_dialog`): titled by the place, the row's `ask` as text, Leave (`y`, sends
`depart`) and Stay (`n`, Esc, selected first). A step from such a cell onto ground seen to be no
way to walk asks the same (`step_dialogs::going_out_dialog`, last in the step's chain). Staying
takes no time. Once the run has ended so, `screens::on_end` deletes the save, appends the
`[[departed]]` record (`saves.md` "The graveyard"), and opens the end screen
(`ui/ending_screen.rs`) in place of everything open. Enter or Esc leaves the run; **there is no
"keep playing"**. The rows themselves: `campaign.md` "Endings".

## Screen snapshots

`ui/screen_snapshots.rs` (test only) checks the screens as text, in place of golden screenshots:
**new screens get a case here, never a golden** (CLAUDE.md "Golden screenshots"). Each `Case`
starts a run as a golden entry does (scenario, `character`, `kit`, action text, `screen`, `keys`,
`save_dir`, console `size`), runs a `Client` with no host through the frame's own steps, and
snapshots the UI console with `insta`. A case about the map as drawn uses `check_map` (the
grid's glyphs). Map content itself is `cargo dev-cli dump`.

To add one: a case in its group's file under `ui/screen_snapshots/` (`test_name: Case { name:
"test-name", .. }` in its `cases!`, one `#[test]` a case), then `cargo test -p ascmearc
screen_snapshots` and `cargo insta review` (or `INSTA_UPDATE=always`, then read the diff).

- A case fails on text that does not fit where it is drawn: a line past the console's edge or its
  panel's frame, or a container that cuts its text with `…`. A screen places text in the room its
  layout has (widths are the layout's, never the text's). A known overflow waits in `KNOWN` with
  its issue.
- `ui/screen_snapshots/languages.rs` runs every case again in each language under `assets/lang/`.
- The status bar's row is left out where it shows whole, except in cases with `status_bar: true`;
  the game's version is written `[version]`, and the unknown types' labels are pinned
  (`World::pin_labels`), so a release or a new item type rewrites no snapshot.
