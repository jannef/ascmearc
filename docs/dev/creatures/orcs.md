# Orc roster

General conventions: `docs/dev/creatures.md`.

The orc tribe (#455): shared types, one file each in `assets/data/creatures/` (`orc_*`, `warg`,
`dire_warg`), faction `orcs` (inserted after `goblins`; listed in the four fixture factions files
too), trait `orc` on every orc (the wargs carry none, as the ogre carries no `goblin`), `archer` and
`caster` on the bowmen and shamans. Glyph `o`, the wargs `C`. The faction is hostile to the
player, the vermin, the kobolds, the undead, and the duergar, and neutral to the goblins.

## Roster

The orc runt 3 (small, a knife), the orc warrior 5 (racial scimitar, a jerkin, a cap, a shield now
and then), the orc archer 6 (a short bow and arrows, a scimitar in reserve), the warg 7 (quick, a
bite that may bleed), the orc raider 9 (quick, a battle axe), the orc shaman 10 (a caster with a
staff and a bone amulet, sometimes magic), the orc berserker 12 (quick for its bulk, unarmoured, a
great axe), the orc veteran 15 (scimitar, scale mail, helm, and shield), the orc bowman 17 (a
composite bow, studded leather), the orc war chief 20 (scimitar, mail and helm often magic, a
shield, coins), the dire warg 22 (very quick, thick hide, a deep-tearing bite), the orc high
shaman 24 (a caster, its amulet often magic), and the orc warlord 28 (very rare: banded mail, great
helm, large shield, a battle axe, gold).

## Tests

The orcs are written to the formulas (#455's issue): each `orcs` type has a role, is on the XP guideline, its St/Dx/To within 1 of `12 + 0.4L`, `10 + 0.25L`, `12 + 0.4L`
plus the role's adjustment, its max HP within ±35 % of the undead roster's shape, its racial
weapon at value `10 × (1 + L/7)` (rounded down inside) at least (raised to aim at `L/4`, #1169, `docs/dev/creatures.md`), and the wargs' bites on #383's dice; two types or more in each band of
3–7, 8–14, 15–21, and 22–30. `content/orc_roster_tests.rs` checks the stances and the gear
(shared and wielded weapons).

## Populations

Cealdhlāw: the runt, warrior, archer, and warg. Fyrdelf: the warg, raider, shaman, berserker,
veteran, and bowman (level 17: only out of depth, at the bottom). The war chief (20) left Fyrdelf
when its danger was squished to 5–16 (#534); it, the dire warg, high shaman, and warlord are in
none. Riders on `on_hit` fire only on natural attacks, so the armed orcs have
none; the wargs' bites carry `bleeding` (the mana tests' status fixture lists it for them).

Spells (#1102, docs/dev/creatures.md "Casters"; in the order each prefers them): the orc shaman `mend`, `burning_hands`, `spark` (mana 7); the orc high shaman `cure_wounds`, `blessing`, `fireball` (mana 90).

Cries (#1128, `world/creatures/aura.rs`): the warg and the dire warg howl now and then (loudness 120, every 180 s): a pack heard before it is seen.

## Variance

The variance pass (#1134, `docs/dev/creatures.md` "Variance by role") sets the roles' to-hit (striker `L/4 + L/8`, brute and caster `L/4 − L/8`, the armed `L/4`), threat and crit (striker 19, brute 24 at ×3), and hit-point factors (quick and caster 0.5, brute 2.0). **Speed**: the orcs press on at 1000 (the rank-and-file within 950 to 1050), the raider at 1100, the berserker at 1200, the wargs lope at 1250.

Gear condition (#1193, `data/gear_condition.toml`'s `orc` row): damaged 45 %, Fine 2.5 %, Marvellous 0.4 %, Masterwork 0.1 % (docs/dev/creatures.md, "Gear condition").

Gear materials (#1191): the faction's `gear` in `data/factions/`: orcs favour bone (55 %) and iron (15 %): crude weapons, a spear mostly bone-headed, each its share of the draws for an item whose construction list holds it, the usual draw the rest (`docs/dev/objects.md` "Materials and variants").

**Material drops** (#1341; `data/drops/`, docs/dev/objects.md "Material drops"): `orc.toml`: iron 1 (40 %), leather 1 (30 %). The wargs carry `beast` now (they were untagged) and roll its rows.
