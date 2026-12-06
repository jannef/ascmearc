# Martial arts: an Unarmed die curve, stance styles, universal stamina

**Built; this file is history.** Current behaviour is in spec §10 "Stances" and §12 "Fighting styles", and `docs/dev/combat.md`, `docs/dev/weapon-skills.md`, and `docs/dev/weapon-abilities.md`. Some ability ids differ from the names below: Wind's are `wind_step`, `wind_flurry`, and `wind_roundhouse`, apart from the ascetic's talents of those names.

Design (2026-12-05) for #3001, **approved** by the owner on #3002, against `origin/main`
141a51e32. It supersedes #2977. Nothing here is built; §7 lists the slices.

## 1. Summary

- **Stamina is universal and Ki is removed.** Every character holds stamina from creation. The
  ascetic's ki tricks (`docs/design/ki-tricks.md`) keep their prices, paid in stamina (§2).
- **Bare hands roll a die that grows with Unarmed**: `die = [[0, 3], [90, 12]]` on the `unarmed`
  skill. Martial arts and Hardened, Iron and Adamant hands are deleted.
- **A stance menu** (`=`) lists every stance known, greying out each one that cannot be taken
  now, with the reason.
- **A stance talent** (Wind stance, ...) adds a stance to the stance menu and its **style**
  (Wind style) at value 1. Each style lists the weapon skills it works with: most only Unarmed,
  River and Wind also Staves. In the stance, with an attack of a listed skill, the stance's trade
  and the style count. With anything else they count as Neutral and nothing.
- **Four styles** (placeholder names): Wind, Stone, River, Serpent. Stone holds its ground and
  drives others back; its top ability throws a foe up to 10 cells, into a wall.
- **Brawler is deleted** (last slice). Unarmed may outclass weapons (§5).
- **Nine new pieces** (§4). Everything else is reused.
- **Who**: anyone. Each stance talent is a pick at Unarmed 20.

## 2. Universal stamina; Ki removed

**Decided (the owner): Ki goes, and stamina is universal.** **New (N0):** a resource field `everyone = true`, meaning every character holds it from
creation (creatures still hold none). Only stamina sets it. Its size stays as now (first
version): max 10, plus the Toughness modifier, plus a point per 10 levels, at least 5; a point
back every 12 s (`resources.toml:95-108`).

Stamina is granted today in three places: the class tables (Charge's `grants_resource`), a
restored run, and the first active a value teaches (`fight.rs:1289-1320` with its "You learn to
pace your breath.", `messages/combat.toml:105`). All three go. Deep lungs and Steady breathing
are unchanged and now matter to everyone. Drillmaster goes with the Warrior design (#2974).

Every Ki site, and where it goes:

| Site | After |
|---|---|
| `resources.toml:71-82` Ki pool | deleted |
| Flurry 1, Stunning strike 1, Step of the wind 1, Roundhouse 2, Still mind 2, Diamond soul's catch 1, Quivering palm 5 (`talents/*.toml`) | the same numbers in stamina |
| Martial arts (d6 + Ki grant) | deleted (§3), along with its line in `05-ascetic.toml:25` |
| Inner calm, Perfect self (Ki max and rate) | the same, on stamina |
| `affixes/of_stillness.toml` (Ki max), `crystals.toml:65,228` (the ki family) | resource `stamina`; the ki family is deleted |
| Hæsceorp (pain gathers as ki, +4 ki), Lēohtfōt ("a flurry's blow costs no ki") | stamina |
| Code: `world/classes/ascetic.rs`, `class_ability.rs`, `gather.rs`, `struck.rs`, `content/resource.rs`, `content/class.rs`, `content/unique.rs`; tests `ki_tests.rs`, `ascetic_tests.rs`, `resource_tests.rs`, `resource_talent_tests.rs`, `gather_tests.rs`, `struck_tests.rs`, `stunning_strike_tests.rs`, `magic/tests.rs` | read stamina |
| Docs: `docs/dev/resources.md`, `progression.md`, `magic-items.md`; `spec/11-magic.md` | reworded |
| Wiki: `ki.md` (deleted), `SUMMARY.md`, `resources.md`, `class-ascetic.md`, `classes.md`, `affixes.md`, `magic-items.md`, `prayer.md`; `xtask/src/wiki/class_guide.rs`, `magic.rs`, `uniques.rs` | reworded |
| Lang en+fi: `messages/classes.toml`, `fi/data/{resources,talent,unique}.toml`, `fi/lexicon/{resource,seal_family}.toml` | reworded or removed |

## 3. The die, and Brawler

Today 1d3 is fixed in code (`combat.rs:73-76`) and changed only by `unarmed_die`, read at
`actor.rs:1572-1578` and `:1827-1834`.

| Unarmed value | 0 | 20 | 40 | 60 | 80 | 90+ |
|---|---|---|---|---|---|---|
| die | 1d3 | 1d5 | 1d7 | 1d9 | 1d11 | 1d12 |

- The die curve is valid on `unarmed` only; left out, the die is 1d3. Creatures keep 1d3.
- `unarmed_die` stays for Clawed (`profane/clawed.toml:11`) as a floor.
- Kicks roll the curve's die. `kick_die` (Mighty kick, Hoofed) rolls the bigger of the two, adding
  its bonus when the curve's die is at least as big (`actor.rs:1829-1833`).
- Brawler's curves (`weapon_skills.toml:478-487`) go into the styles. Staggering fist and Hip
  throw move to Stone and River. Commoner gets `weapon_skills = { maces = 10, unarmed = 10 }`
  (`13-commoner.toml:11-12`). The Ascetic gets `styles = { staff_fighter = 10 }`, and its gloves
  are always given (`05-ascetic.toml:10,14`).

## 4. Stance styles: reused and new

**The stance menu** (`=`, a new play command `KeyCommand::Stances`, rebindable) lists every
stance the character knows: the four chosen ones and each martial stance from a talent. Frenzy
is listed only while raging. A stance that cannot be taken now is greyed out, with its reason,
as the abilities menu greys an active (`Unavailable`, `ability.rs:312`;
`ui/abilities_screen.rs`). The reasons come from today's refusals (`World::stance_refused`,
`frenzy.rs:50-61`: rage holds you, frenzy needs rage, the craving's floor), made a pure check that
also refuses a martial stance whose weapons you are not holding. The menu's keys are fixed:
letters pick, `Esc` closes, as in every menu list. `+`/`-` stay as quick steps through the four
chosen stances, and from a martial stance they step as from Neutral.

| # | New piece | Where |
|---|---|---|
| N0 | `everyone` on a resource (§2) | `content/resource.rs`, character creation |
| N1 | `die` curve on Unarmed | `content/weapon_skill.rs`; `Actor::melee_with`, `Actor::kick` |
| N2 | Martial stances. These are `stances.toml` rows beyond the five fixed ids, held as `CombatStance::Martial(index)`. They need a content-resolved name and id (status bar, `stance:`, saves, dumps) and a templated "You take the {stance}." in en+fi in place of `taken()`'s fixed messages (`content/stance.rs:85-94`). Rage's end still gives Aggressive (`frenzy.rs:22-26`) | `content/stance.rs` |
| N3 | A stance style: `stance = "wind"` and `weapons = ["unarmed", "staves"]`, with no `grip`. It counts for an attack whose weapon skill it lists, made in its stance, ahead of the grip styles (so a staff in River stance is River's, not Staff Fighter's). Outside it, `Actor::fought_as` (`world/character/craving.rs:42`, the one reader) counts the stance as Neutral | `style_for` (`content/weapon_skill.rs:1106`), `Actor::style` (`actor.rs:1279`) |
| N4 | Talent effect `stance { stance }`: the stance is known (listed in the menu), taken by `Action::SetStance` | `content/talent.rs` |
| N5 | `free_blow` trigger `flurry` for a weapon ability (bare hands only, as now: `free_blow.rs:447`) | `FreeBlowKind` (`content/weapon_ability.rs:165-171`), one arm at `weapon_ability.rs:128-138` |
| N6 | Long knockback and the slam (§5) | `knockback` (`content/weapon_ability.rs:796-810`), `knock_back` (`weapon_active.rs:362-384`) |
| N7 | A stance's `plant = N`: in the stance you are planted, as by the Eorðfæst's Plant power. Each turn ending in the same cell adds N Protection, and while planted you stand fast, never driven from your cell (`world/combat/plant.rs:1-15`) | `Actor::plant_power` reads the stance too |
| N8 | The stance menu (above): `PerceptionView::stances` with a reason for each, and the screen | `content/stance.rs`, `frenzy.rs`; `crates/ascmearc/src/ui/` |

Reused: stance rows and `StanceDef::defence`, which already gives River its Parry with bare
hands (`content/stance.rs:203-207`); style curves, marks and rolls; the abilities' gate by style
(`holds_for`, `weapon_active.rs:67-78`); `hidden = true`; and `weapon_values { to = 1 }` to add
the style at value 1 (`world/classes/class.rs:38-40`).

## 5. The four styles

| Style | Weapons | Stance | Curve 0→100 | 40 | 70 | 100 |
|---|---|---|---|---|---|---|
| **Wind**: quick | Unarmed, Staves | Dodge +2, damage −1 | to-hit 0→5, speed `[[0,0],[100,20]]` | *Step of the wind*: `buff` light_footed | *Flurry* (N5) | *Roundhouse*: `sweep` |
| **Stone**: holds ground, drives back | Unarmed | damage +2, Dodge −2, `plant = 1` (N7) | to-hit 0→4, damage 0→10 | *Shove*: `knockback` 1 cell | *Driving palm*: `knockback` 3 cells, staggered | *Mountain breaker*: 10 cells and the slam |
| **River**: yield and turn | Unarmed, Staves | Parry +2, to-hit −1 | to-hit 0→5, threat 0→1 | *Riposte* (the file gains `river_style`) | *Hip throw* (moved) | *Deflecting hand*: `parry_missiles`, its own file |
| **Serpent**: precise | Unarmed | to-hit +2, damage −1 | to-hit 0→6, threat 0→3 | *Staggering fist* (moved: on a critical, staggered) | *Vital point*: `sure_critical` | *Fang*: on a critical, weakened |

Actives cost stamina, priced like the weapon actives (2 to 6). **Stone's pushes** build on Hip
throw's `knockback`, which today drives a foe one free cell and then afflicts it (`drive_back`,
`weapon_active.rs:389-427`; `cells` must be 1, `content/weapon_ability.rs:796-800`). N6 adds two
things: `cells` up to 10, with the foe driven cell by cell until it is stopped; and `slam` dice,
rolled once for every cell it did not travel when a wall or a body stops it, doubled on a
critical. Shove is 1 cell, Driving palm 3, and Mountain breaker 10 with `slam = "1d6"`, then
staggered. A foe that stands fast (planted) is not moved.

Damage per 1000 ticks at value 100, average, before to-hit, for information only. Unarmed may
outclass weapons: it has no magic item to wear and gains nothing from a broken weapon.

| | Stone | Wind (with Flurry) | River | Serpent | great sword + Great Weapon | long sword + Duelist |
|---|---|---|---|---|---|---|
| dmg/1000 | 47 | 32 (64) | 26 | 24 + criticals | 31 | 17 |

## 6. Who gets the stance talents

Four pickable talents, each needing **Unarmed 20** only: Wind in `finesse`, Stone in `might`,
River in `guard`, Serpent in `weaponcraft`. Unarmed is held from its first mark at value 1
(`weapon_skills.rs:120`). The Ascetic will later start with a stance talent and enhance the
shared styles.

## 7. Slices (test-first, one behaviour per test; "saves change")

1. **Universal stamina** (N0). The three grants and the "pace your breath" line go. Docs
   `docs/dev/resources.md`; wiki `resources.md`; lang en+fi.
2. **Ki removed** (§2's table): the tricks repriced in stamina.
3. **Die curve** (N1). Martial arts and the three hands talents are deleted, with their
   `05-ascetic.toml` lines. Docs `weapon-skills.md`, `progression.md:166,180`; wiki: the Unarmed
   die column (`xtask/src/wiki/weapon_skills.rs`), `class-ascetic.md`.
4. **Martial stances** (N2, N4), on a fixture stance. The tests cover the message, rage's end,
   `+`/`-`, and the trade off its weapons. A screen snapshot shows the status bar. Docs
   `spec/10-combat.md` "Stances", `docs/dev/combat.md`, `docs/dev/cli.md`.
5. **The stance menu** (N8). Core tests cover each reason. A screen snapshot case in
   `ui/screen_snapshots.rs` shows the menu with a greyed row. Docs `docs/dev/screens.md`, the
   `=` key in `spec/05-interface.md`; wiki `stances.md`; lang en+fi: the command, the title, the
   hint and the reasons.
6. **Stance styles** (N3), on a fixture style beside Brawler. Docs `spec/12-character.md`
   "Fighting styles", `docs/dev/weapon-skills.md`.
7. **Flurry, long knockback and the slam, the planted stance** (N5, N6, N7). Docs
   `weapon_abilities/README.toml`, `stances.toml`, `docs/dev/magic-items.md` (Plant).
8. **The four styles, with Brawler deleted.** This slice moves Staggering fist and Hip throw and
   edits Commoner and the Ascetic (§3). It updates the Brawler tests (`dump/mod.rs:411-452`,
   `style_tests.rs`, `weapon_ability_tests.rs`, `weapon_active_tests.rs`, `dummy_tests.rs`,
   `content/class.rs:858`). Wiki `stances.md`, `fighting-styles.md`, `talents-fighting.md`,
   `TERMS.md`. Lang en+fi: 4 talents, 4 stances, 4 styles, 9 new abilities.
