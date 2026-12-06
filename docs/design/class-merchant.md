# The Merchant enhances shared systems (#2806)

**Approved by the owner, 2026-12-06.**

**Amended by the owner, 2026-12-06 (#3101): "investing -> revert to merchant only".** Investing
is the merchant's own again: Factor Wulfrun keeps the desk (one partner, in Cēaptūn), but she
deals only with a holder of the merchant's **Invest** (id `invest`, effect `invest`), as before
#3051, and Shrewd investor's +10 basis points are gone with the shared system they enhanced.
Where this file says "anyone" or "Shrewd investor" below, read "a merchant" and "Invest".

Part of #2791. The final design, merged from round 1 (a Delver pick for Invest) and round 2
(investing for everyone). Written against `origin/main` 3ce4b3787. Nothing here is built. Paths are
under `assets/data/` and `crates/ascmearc-core/src/` unless given in full; `ceaptun.toml` is
`assets/campaigns/ascmearc/data/towns/ceaptun.toml`.

## Summary

- **The common system: investing in Cēaptūn, open to everyone** (reverted to the merchant's own,
  #3101). Today only a merchant can put
  gold to work, through a business partner placed only in a merchant's run. Instead **Factor
  Wulfrun**, who already "keeps the ledgers" and sells appraisals, takes anyone's stake. The fund,
  its weekly random return, the quest bonus, the stake lost if she dies, and Cēaptūn's better
  restocking all stay as built. Only the gate and the desk change. Every player gains a gold sink
  with a reason, a place to leave coin, and better shops the more they put in.
- **It needs no design issue of its own.** Unlike rage or martial arts, the system is already
  built and generic (`invest.rs`, `restock.rs`); this design opens it. It is specified in full below.
- **The merchant enhances it with one talent:** Invest becomes **Shrewd investor** (same id):
  +10 basis points on every week's return. With the base at 10 (`rules/invest.toml`, `week`),
  that is about 5 % a year for anyone, about 11 % for a merchant.
- **Haggler and Merchant's eye stay**, unchanged: they already enhance shared systems (shop favour,
  identification), and both are owner rulings.
- **Deep pockets is removed** (decision 2). Pack mule stays.
- **Machinery: negative.** Gone: the invest `[[town.servant]]`, `business_partner.toml`,
  `partners.toml` en and fi (127 + 122 lines), the talent check in `invests()`, the
  `weightless_coins` effect. Added: Wulfrun's `[dialogue.partner]` words (en, fi) and a value on
  the talent's effect.

## What the merchant has today (verified)

| Row (level) | Where | Verdict |
|---|---|---|
| Haggler (1) | `talents/haggler.toml:5-8`; favour is everyone's (Negotiation's bargain, `world/people/shop.rs:254-258`; Diplomat) | **stays**, an enhancer; owner #787 |
| Invest (1) | `talents/invest.toml`; gate `invests()` `world/classes/invest.rs:126-134`; town found by the talent `:138-149` | **becomes Shrewd investor**; investing opens to all |
| Deep pockets (6) | `talents/deep_pockets.toml`; `burden.rs:244-251` | **removed** (decision 2) |
| Pack mule (6) | a Grit pick already (`talents/pack_mule.toml`) | stays |
| Merchant's eye (12) | `world/classes/merchants_eye.rs`; Appraise, the scroll, the spell and Wulfrun's paid appraisal (`dialogue/ceaptun.toml:252-268`) identify for everyone | **stays**, an enhancer; owner #816 |

Already generic: the partner's death keys on any dialogue with `[dialogue.partner]` words
(`invest.rs:345-353`), and Cēaptūn's restock reads `state.fund` whoever holds it
(`ceaptun.toml:25` `invest = { share = 100 }`, `world/people/restock.rs:50-54`). The class table is
`classes/15-merchant.toml:12-18`; nothing in code reads the class (round 1, `git grep '"merchant"'`).

## The shared system: investing with Factor Wulfrun

| Rule | Now | After |
|---|---|---|
| Who | holders of `invest` (`invests()`) | ~~anyone~~ holders of `invest` again (#3101, the owner: "investing -> revert to merchant only") |
| With whom | a partner of the merchant's race, `[[town.servant]] talent = "invest"` (`ceaptun.toml:53-64`) | Wulfrun: her dialogue gets `[dialogue.partner]` words (posh register, en and fi) |
| Which town | the first servant whose talent invests (`invest.rs:138`) | the town of the dialogue with partner words (`content/town.rs:228`, `town_of`) |
| Quest bonus | `bonus.quest` per Cēaptūn quest; `fire_deep = 6` on the servant entry (`ceaptun.toml:64`) | unchanged; `fire_deep = 6` moves to Wulfrun's partner entry |
| Fees, dice, steps | `rules/invest.toml` (fees 2 %, `week = { base = 10, dice = "4d201-404" }`) | unchanged |
| Death | the partner's death zeroes the stake | Wulfrun's does; no code change. A town outrage is the player's own doing (softlock guidance) |
| Restock | the merchant's stake raises Cēaptūn's stock | anyone's does |

**Not taken.** Round 1's Delver pick at Negotiation 20: it keeps the class-only partner and adds
a placing line in `World::learn`, a data-flag shuffle of the kind the owner rejected on #2973.
Coins stay 10 g each; the fund is not a bank (it can shrink, and withdrawing costs 2 %).

## What is left of the merchant

| Level | Now | After |
|---|---|---|
| 1 | Haggler | Haggler |
| 1 | Invest | Invest, unchanged (#3101; Shrewd investor, built by #3051, reverted) |
| 6 | Deep pockets | — |
| 6 | Pack mule | Pack mule |
| 12 | Merchant's eye | Merchant's eye |

Kit and skills unchanged (Appraise and Negotiation `2d6+10`, `classes/15-merchant.toml:6`): the
starting package is to start rich and trained in the two economic skills.

## Owner rulings relied on (verbatim)

- #787, quoting the owner (2026-11-01): "purge most of shop favour class abilities, leave one for
  merchant (and that's all)". Haggler stays; no haggling system is added.
- #816 (2026-11-02): "get rid of identification talents. give item identification as an ability to
  merchant class". Merchant's eye stays.
- #1407 (2026-11-13): "re-enable the merchant class, with a business partner in Cēaptūn and the
  Invest ability". Moving the partner to Wulfrun changes this: decision 3.

## Slices (test first)

1. **Investing for everyone** (core, data, en and fi, wiki).
   - Red: `invest_tests`: a character with no talents is offered the invest step by Wulfrun (red:
     no topics). `week_return` with an `invest_return` holder equals base + 10 + bonus + the same
     week's roll (the formula; red: no such effect).
   - Code: drop the talent check in `invests()`; `partner_town()` via `town_of`; `FortuneEffect::Invest`
     takes a value, added to `week_return`'s `bonus` (`invest.rs:114`).
   - Data: Wulfrun's partner words and bonus; delete the invest servant entry, `business_partner.toml`,
     `partners.toml` (en, fi); `talents/invest.toml` renamed and reworded (en, fi).
   - Tests that change: `a_merchant_has_invest_and_a_partner_of_their_race_and_no_one_else`
     (`invest_tests.rs:80-102`) is replaced; balance probes `invest_year_*` re-measured.
   - Docs: `spec/12-character.md:173` (Invest → Shrewd investor; investing in `shops`), `docs/dev/npcs.md`,
     `docs/dev/progression.md`, `talents/README.toml`. Wiki: "Investing" moves from
     `class-merchant.md` to `shops.md`; the class page keeps one line. Saves pinned, no shim.
2. **Remove Deep pockets** (data, `burden.rs:244-251` and the effect kind, wiki, lang). A removal:
   the existing burden tests stay green.

## Decisions (the owner, 2026-12-06)

1. **The merchant's enhancer is a better return**: +10 basis points on every week's return, not
   waived fees.
2. **Deep pockets is removed.**
3. **The partner of the player's race (#1407) becomes Wulfrun for everyone**: one desk, one place;
   the merchant keeps no partner of their own.
