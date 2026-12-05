# Martial arts: an Unarmed die curve and stance styles

Design (2026-12-05) for #3001, **not yet approved**, against `origin/main` 141a51e32. It
supersedes #2977. The Ascetic is not the subject: its ki tricks (`docs/design/ki-tricks.md`)
stay as they are, and the Ascetic's own design decides them. Nothing here is built.

## 1. Summary

- **Bare hands roll a die that grows with Unarmed**: a curve `die = [[0, 3], [90, 12]]` on the
  `unarmed` skill (1d3 untrained as today, 1d12 from 90). Martial arts loses its d6; Hardened,
  Iron and Adamant hands are deleted.
- **Brawler is deleted** (last slice). Its bonuses and its two abilities move into the styles.
- **A stance talent** (Wind stance, ...) adds a stance to the abilities menu and its **style**
  (Wind style) at value 1. With nothing in hand, the stance's trade and the style count. With
  anything in hand, the stance counts as Neutral and the style does nothing. The style grows by
  the usual marks and teaches abilities at 40, 70 and 100.
- **Four styles** (placeholder names): Wind (quick, extra blows), Stone (heavy, staggering), River
  (parry and counter), Serpent (precision, criticals).
- **Five new pieces** (§3). Everything else is reused: stance rows, style rows and curves, marks,
  `weapon_abilities/` kinds, stamina, `weapon_values`, `needs.weapon_skills`.
- **Owner's choice** (§5): what pays style abilities. Recommended: **stamina**, as every weapon
  ability does.
- **Who**: anyone. Each stance talent is a pick at Unarmed 20.

## 2. The die and Brawler

The die is fixed at 1d3 in `combat.rs:73-76`. Today only `unarmed_die` changes it (Martial arts d6,
then Hardened, Iron and Adamant hands at d8, d10 and d12, from the Ascetic's table at
`05-ascetic.toml:25-34`), read at `actor.rs:1572-1578` and `:1827-1834`.

| Unarmed value | 0 | 20 | 40 | 60 | 80 | 90+ |
|---|---|---|---|---|---|---|
| die | 1d3 | 1d5 | 1d7 | 1d9 | 1d11 | 1d12 |

- `die` is valid only on the `unarmed` role; left out, the die is 1d3. Creatures hold no Unarmed
  in data, so they keep 1d3.
- `unarmed_die` stays for Clawed (`profane/clawed.toml:11`) as a floor: the bigger die counts.
- Kicks roll the curve's die. `kick_die` (Mighty kick, Hoofed) rolls the bigger of its die and
  the curve's, adding its bonus when the curve's die is at least as big (today's "trained hands"
  rule, `actor.rs:1829-1833`).
- The Ascetic's table loses the three hands lines (slice 1). Martial arts keeps its Ki grant.

| Brawler today (`weapon_skills.toml:478-487`) | Goes to |
|---|---|
| to-hit 0→5, damage 0→10, speed 10 | each style's curves (the damage to Stone) and the die |
| Staggering fist 40, Hip throw 70 | Stone 40, River 70 (their files' `skills`) |
| Commoner `styles = { brawler = 10 }` (`13-commoner.toml:12`) | `weapon_skills = { maces = 10, unarmed = 10 }` |
| Ascetic `style_choice`, gloves `trained` (`05-ascetic.toml:10,14`) | `styles = { staff_fighter = 10 }`, gloves always given |

## 3. Stance styles: reused and new

You take a stance from the abilities menu (`a`); using it again returns you to Neutral. `+` and
`-` step from it as from Neutral. While you are in the stance with empty hands, every blow is
fought in its style, which trains, gives its curve, and holds its abilities. That gating comes
for free from `Actor::style` (`world/turn/actor.rs:1279`) and `holds_for`
(`weapon_active.rs:67-78`).

| # | New piece | Where |
|---|---|---|
| N1 | `die` curve on Unarmed | `content/weapon_skill.rs`; `Actor::melee_with`, `Actor::kick` |
| N2 | Martial stances: `stances.toml` rows beyond the five fixed ids, held as `CombatStance::Martial(index)`. This needs a content-resolved name and id (status bar, `stance:`, saves, dumps); a templated "You take the {stance}." in en+fi, in place of the fixed `taken()` messages (`content/stance.rs:85-94`); the trade counting as Neutral with anything in hand, in `Actor::fought_as` (`world/character/craving.rs:42`, the one reader); and rage's end giving Aggressive as now (`frenzy.rs:22-26`), so the stance is taken again from the menu | `content/stance.rs` |
| N3 | A style's `stance` field: an unarmed style counts only in its stance; one configuration is grip plus stance (`weapon_skills.toml:365-366`) | `style_for` (`content/weapon_skill.rs:1106`) |
| N4 | Talent effect `stance { stance }`: an `Ability::Stance` applying `Action::SetStance` | `ability.rs`, `content/talent.rs` |
| N5 | `free_blow` trigger `flurry` for a weapon ability, with `stamina` paid per second blow through Flurry's existing spend (`free_blow.rs:451-456`) | `FreeBlowKind` (`content/weapon_ability.rs:165-171`), one arm at `weapon_ability.rs:128-138` |

Reused: the stance's `parry` already counts with bare hands (`StanceDef::defence`,
`content/stance.rs:203-207`), so River needs no new parry. The style is added at 1 by
`weapon_values { to = 1, skills = [...] }` (`world/classes/class.rs:38-40`). Styles are
`hidden = true`, so they stay off lists and out of Travelled hands until held.

## 4. The four styles

Stamina actives (option A). Each row ends with average damage per 1000 ticks at value 100,
before to-hit. For comparison: a great sword with Great Weapon does about 31, a long sword with
Duelist about 17. The Unarmed base is 1d12 + 8, at 700 ticks less Unarmed's 20 % speed.

| Style | Stance (bare hands only) | Curve 0→100 | 40 | 70 | 100 | Dmg/1000 |
|---|---|---|---|---|---|---|
| **Wind** | Dodge +2, damage −1 | to-hit 0→5, speed `[[0,0],[100,10]]` | *Step of the wind*: `buff` light_footed, 2 sta | *Flurry*: second blow at −2, 1 sta each (N5) | *Roundhouse*: `sweep` every foe beside, 5 sta | 28; 55 while stamina lasts |
| **Stone** | to-hit −1, damage +2, Dodge −1 | to-hit 0→4, damage 0→10 | *Staggering fist*: on a critical, staggered (moved) | *Hammer fist*: `double_dice`, 125 %, 4 sta | *Quivering palm*: on a big hit, bleeding 3 | 47 |
| **River** | Parry +2, to-hit −1 | to-hit 0→5, threat 0→1 | *Riposte* (the file gains `river_style`) | *Hip throw*: `knockback`, staggered (moved) | *Deflecting hand*: `parry_missiles`, its own file | 26 |
| **Serpent** | to-hit +2, damage −1 | to-hit 0→6, threat 0→3 | *Through the guard*: `ignore_defence` dodge and parry, 3 sta | *Vital point*: `sure_critical`, 4 sta | *Fang*: on a critical, weakened | 24, more in criticals |

Stone is strong (1.5× a great sword, the die's +4.5 over today's Brawler fist, about 41) and is
the first to tune by `cargo xtask balance`. The Ascetic's own Flurry (Ki) and Wind's Flurry set
the same flag (`free_blow.rs:76`). How they relate is an open item for the Ascetic's design, as
are Roundhouse, Stunning strike and Quivering palm against the styles.

## 5. What pays style abilities (owner's choice)

- **A. Stamina, as every weapon active (recommended).** No new code. The pool comes with the first
  active (`resources.toml:94-97`) and is the actives' limiter (`weapon_abilities/README.toml:24`).
- **B. Ki from every stance talent.** This needs a `resource` cost on weapon actives and a second
  path in `pay_active` (`weapon_active.rs:165`), and gives two pools for two kinds of feat.
- **C. No cost.** A sure critical on every blow is too strong.

## 6. Who gets the stance talents

Four pickable talents, each needing **Unarmed 20** only: Wind in `finesse`, Stone in `might`,
River in `guard`, Serpent in `weaponcraft`. Unarmed is held from its first mark at value 1
(`weapon_skills.rs:120`), so anyone who fights bare-handed can reach the gate. The Ascetic will
later start with a stance talent and enhance the shared styles, not own a mechanic of its own.

## 7. Slices (test-first, one behaviour per test; "saves change")

1. **Die curve** (N1). The three hands talents are deleted, along with their lines in
   `05-ascetic.toml` and Martial arts' die. Docs: `weapon_skills.toml`, `docs/dev/weapon-skills.md`,
   `docs/dev/progression.md:166,180`. Wiki: the Unarmed table's die column
   (`xtask/src/wiki/weapon_skills.rs`), `class-ascetic.md`. Lang en+fi: Martial arts reworded,
   three talents removed.
2. **Martial stances** (N2, N4), on a fixture stance. The tests include bare hands only, the
   message, rage's end, and `+`/`-`. A screen snapshot shows the status bar. Docs: `spec/10-combat.md`
   "Stances", `docs/dev/combat.md`, `docs/dev/cli.md` (`stance:`). Lang en+fi: the templated
   message.
3. **Stance styles** (N3), on a fixture style beside Brawler, which stays.
   Docs: `spec/12-character.md` "Fighting styles", `docs/dev/weapon-skills.md`.
4. **Flurry for styles** (N5). Docs: `weapon_abilities/README.toml`.
5. **The four styles, with Brawler deleted.** This slice adds the talents, stances, styles and
   ability files. It moves Staggering fist and Hip throw, edits Commoner and the Ascetic's
   `style_choice` and gloves (§2), and updates the Brawler tests (`dump/mod.rs:411-452`,
   `style_tests.rs`, `weapon_ability_tests.rs`, `weapon_active_tests.rs`, `dummy_tests.rs`,
   `content/class.rs:858`). Wiki: `stances.md`, `fighting-styles.md`, `talents-fighting.md`,
   `class-ascetic.md`, `TERMS.md`. Lang en+fi: 4 talents, 4 stances, 4 styles and phrases, 9 new
   abilities.
