# The Merchant enhances shared systems (#2806)

Part of #2791. The thief is the model (`docs/design/thief.md`). The method is the one the
Berserker (#2973), Warrior (#2974), Ascetic (#2977), Witch (#2979), Wizard (#2980), Ranger (#2983)
and Bard (#2984) designs use: a class thing that the code already keys to a talent, not to the
class, becomes a pickable talent in data, and the class table still grants it. Written against
`origin/main` at 1fdeb8260. Nothing here is built. Paths are under `assets/data/` and
`crates/ascmearc-core/src/` unless given in full.

**Machinery added: 1 line**, a picked talent places its town helper as a granted one does
(§2.2), with `place_given` widened from `pub(super)` to `pub(in crate::world)`. The rest is one
talent file's `tree`, `granted` and `needs`, with docs, wiki and tests. **Removed:** nothing.
**No menu arm and no `class_holders` line**: no active moves (unless Q1 takes A).

## 1. What the merchant has today

The table is `classes/15-merchant.toml:12-18`: five rows. None is read through the class:
`git grep '"merchant"' crates/*/src` finds only tests, the creation tests in `character.rs:1623-1663`
and a kit joke (`kit.rs:702`).

| Row (level) | Today | Verdict |
|---|---|---|
| **Haggler** (1) | `tree = "class"`, `granted`; `favour_percent` 15 (`talents/haggler.toml:5-8`). The kind is shared: Diplomat (`talents/diplomat.toml:7`), Dragon hoard (`dragon_hoard.toml:9`); Negotiation's bargain is anyone's (`skills/negotiation.toml:9`, read at `world/people/shop.rs:258`) | **stays the merchant's**: an enhancer, and an owner ruling (§3) |
| **Invest** (1) | `tree = "class"`, `granted` (`talents/invest.toml:6-10`): the only way to deal with a business partner | **becomes a Delver pick** (§2) |
| **Deep pockets** (6) | `tree = "class"`, `granted`; `weightless_coins` (`talents/deep_pockets.toml:5-7`), read at `burden.rs:244-251` | **stays the merchant's**: an enhancer of shared burden (§3) |
| **Pack mule** (6) | already a Grit pick (`talents/pack_mule.toml:6-8`) | shared, no change |
| **Merchant's eye** (12) | `tree = "class"`, `granted`; an identify active (`talents/merchants_eye.toml:4-7`, `world/classes/merchants_eye.rs:39-58`). Identifying is shared: Appraise's hourly chance (`skills/appraise.toml:6-8,14`), the scroll, the Identify spell | **stays the merchant's** (Q1) |

So Invest is the one mechanic only the merchant reaches. Nothing in it checks the class:
- the deals ask `FortuneMods::invest` (`world/classes/invest.rs:126-134`, `invests`);
- the partner is a town helper keyed by the talent id (`campaigns/ascmearc/data/towns/ceaptun.toml:58-65`,
  `talent = "invest"`), placed only if the player holds that talent
  (`world/classes/stipend.rs:150`).

## 2. The change

### 2.1 Invest: a Delver pick at Negotiation 20

| Field | Now | After | Why |
|---|---|---|---|
| `tree` | class | delver | Delver is "Traps, searching, doors, digging, shops, and talk" (`talents/trees/140-delver.toml:4`); Invest's `systems` are `shops`, `talk` (`invest.toml:11`) |
| `granted` | true | dropped | a granted talent is refused as a pick (`talent.rs:671-673`, `Refusal::Granted`) |
| `needs` | none | `{ skills = { negotiation = 20 } }` | no level: the merchant's row is level 1. Negotiation 20 is the gate Haggler had as a Delver pick before #787 (#776's table, row 15) and the value of Treasure hunter's Appraise gate (`talents/treasure_hunter.toml:6`) |

Negotiation is trained-only. Who really has it: the bard and the thief (`2d4+4`,
`classes/02-bard.toml:6`, `08-thief.toml:10`), the craftsperson (`14-craftsperson.toml:8`), the
merchant (`2d6+10`), and backgrounds (`background/01-parents.toml:160`, `04-youth.toml:119,137`,
`05-trial.toml:73`). A granted talent skips `needs` (`world/classes/class.rs:64-84`, `grant`), so
the merchant keeps Invest at level 1 at any Negotiation.

No chain is needed: Invest is one talent and needs nothing to work but its partner's town.

### 2.2 The one line: a picked Invest places its partner

A town helper is placed when its level is made (`stipend.rs:123`, from
`world/levels/travel.rs:718`), or, for a talent the class just granted, at once if the town is made
already (`stipend.rs:132`, `place_given`, called only from `class.rs:118`). A pick goes through
`World::learn` (`world/character/talent.rs:324`; creation's picks too, `world/character/creation.rs:153,239,287,312`),
which never calls it. So a bard who picks Invest after Cēaptūn has been made (visited once) would
never meet their partner.

The line, after `class::hand_out` in `learn` (`talent.rs:375`):
`crate::world::classes::stipend::place_given(&mut self.state, &content, &[talent]);`.
It also serves any later pickable helper talent (the craftsperson's Patron, #2805, if its design
opens it).

**Not taken.** Invest as a Negotiation benefit with no talent (anyone trained may invest): the
merchant would lose the row and get nothing in its place, and the helper's `talent` key
(`content/town.rs::TownServant`) would need a skill form. More machinery for a worse result.

## 3. What stays the merchant's, and why

The merchant keeps its top enhancers, as the thief keeps Improved sneak attack and Master thief
(`classes/08-thief.toml:40,43`):
- **Haggler**: shop favour is shared (Negotiation's bargain, Diplomat, Dragon hoard); Haggler is the
  merchant's stronger share. #787 quotes the owner (2026-11-01): *"purge most of shop
  favour class abilities, leave one for merchant (and that's all)"*, and made Haggler "a class
  ability only" (#776's recorded verdict says the same). Opening it would reverse that, so it is not offered.
- **Deep pockets**: an enhancer of the shared carrying-weight system, as the thief keeps Improved
  sneak attack. Anyone takes the burden line (Pack mule, Porter, Beast of burden; Grit picks), and
  `burden.rs:244-251` reads Deep pockets beside their `carry_percent`. Coins weigh 10 g each for
  everyone (`objects/gold_coin.toml:8`, `objects/README.toml:48`); the merchant's weigh nothing.
  Decided: it stays, the smallest change.
- **Merchant's eye**: Q1.
- **Invest** at level 1, free and without the gate.

## 4. What each player gains

- **Any bard, thief, craftsperson, or anyone a background trained in haggling**, at Negotiation 20:
  a business partner in Cēaptūn and the weekly fund, and the better Cēaptūn stock a stake brings
  (`docs/dev/shops.md` "`[town.restock]`", `invest = { share, after }`).
- **The merchant**: unchanged.

Not a reversal: the owner's line on #1407 (2026-11-13) is *"re-enable the merchant class, with a
business partner in Cēaptūn and the Invest ability"*. The merchant keeps both. The wiki's "Only a
merchant's run has them" (`wiki/src/class-merchant.md:22-23`) is the build's wording, not a ruling.

## 5. Owner choice

**Q1. Merchant's eye.** The owner, on #816 (2026-11-02): *"get rid of identification talents. give
item identification as an ability to merchant class"*. #827 carried it out.
- **C. Keep it the merchant's own (recommended).** No change. Identifying is already shared
  (Appraise, the scroll, the Identify spell); Merchant's eye is the merchant's stronger version, an
  enhancer like Fletcher. It is the class's level-12 row and its feel.
- B. An Appraise active (the issue's idea): anyone trained in Appraise at a value uses it from the
  menu's Skill group. Machinery: a new `Ability` skill variant, its availability check and source
  arm (`ability.rs:940-968`), one wiki row. This **reverses the owner's "give item identification
  as an ability to merchant class"**.
- A. A Scholar pick at Appraise 20 (the method's form: data, one `Source::Talent` arm, one
  `class_holders` line, `xtask/src/wiki/abilities.rs`). This **reverses the owner's "get rid of
  identification talents"** too, so it is listed only for completeness.

## 6. Slice (test-first)

**Invest pickable; the placing line** (§2). Red today, each one thing:
- `invest_is_a_delver_pick_at_negotiation_20` (`world/classes/invest_tests.rs`): `may_take` on a
  rigged `Candidate` (a bard with Negotiation 20 may, at 19 `Err(Refusal::Unmet(_))`), as
  `world/allies/handle_animal_tests.rs:93-126` does. Red: `Granted`.
- `a_picked_invest_places_the_partner_in_a_made_town` (`invest_tests.rs`): a bard in a Cēaptūn
  run (`run`, `:18-22`), Negotiation raised to 20, a pick due (`xp:`), `talent:invest`; `partner(&w)`
  (`:31`) is at the desk. Red: no partner.

**Tests that stay green:** `a_merchant_has_invest_and_a_partner_of_their_race_and_no_one_else`
(`invest_tests.rs:80-102`; the warrior and aristocrat there pick nothing),
`level_one_abilities_come_with_the_character_and_others_with_their_levels` (`class_tests.rs:73-76`),
`a_restore_gives_what_a_grown_table_gives_and_nothing_else_changes` (`class_tests.rs:237-258`), the
balance probes `invest_year_*` (`xtask/src/balance/classes.rs`).

**May move:** runs that spend picks with `levelup:auto` (first takeable talent, tree by tree, in
file order, `world/character/talent.rs:392`) for a character at Negotiation 20; Delver is the 14th
tree (`trees/140-delver.toml`), so only after every earlier tree refuses. Regenerate and read the
diff. No screen snapshot shows Invest: `abilities_menu_merchants_eye`
(`crates/ascmearc/src/ui/screen_snapshots/abilities.rs:88`) stays. No golden.

**Data**: `talents/invest.toml` (and its comment, lines 1-3). Comments only, no behaviour:
`rules/invest.toml:1-3`, `campaigns/ascmearc/data/dialogue/partners.toml:1-2`,
`campaigns/ascmearc/data/towns/ceaptun.toml:53`, `assets/lang/en/ui/dialogue_screen.toml:37,107`
(comments, so no fi line moves). The only partner town is Cēaptūn's helper
(`campaigns/ascmearc/data/towns/ceaptun.toml:59`), so in the showcase world Invest does nothing,
for the merchant as for a pick.

**Code**: `world/character/talent.rs` (the line), `world/classes/stipend.rs` (`place_given`'s
visibility and its doc, `:15-20,130-131`), the comment at `class.rs:117`, `invest.rs:1-4`, `content/town.rs:6-11,54,64` ("class
ability"), the module doc of `world/classes/invest_tests.rs:1-3`.

**Language**: Invest's description names no class (`talents/invest.toml:9`); no en or fi line
moves. `cargo xtask lang --check --strict fi`.

**Wiki**: generated, the merchant's level table keeps its Invest row, now as a link
(`xtask/src/wiki/talents.rs:388-404`, `level_table`), and the `talent-invest` anchor moves to
`talents-exploring.md` (`xtask/src/wiki/talents.rs:56`). By hand: `class-merchant.md:11,20-23` (anyone with Invest; the
link `#talent-invest` repoints to `talents-exploring.md#talent-invest`), `shops.md:167-168`
("a merchant" → "anyone with Invest"). `TERMS.md:410` stays. `--check-links`. No
`> **Example:**` box names Invest.

**Docs**: `docs/dev/progression.md:406-408` (a Delver pick, the merchant's from 1),
`docs/dev/npcs.md:135-137` (placed on a pick too), `:151` ("the merchant's Invest": anyone's). **Spec**: `spec/12-character.md:173`
stays true ("the merchant's Invest"); add "(anyone may pick it)".

Saves are pinned per version: no shim. A saved merchant keeps Invest by id.

**With the siblings.** No shared file but `talent.rs`'s one line, which the Craftsperson (#2805)
would reuse for Patron. No arm and no generator line to widen.
