//! Piety's numbers (`assets/data/piety.toml`; `docs/dev/character.md`): the play range
//! every move stops at, the seven bands that are the seven standings, and the base deed tables
//! of each side; a faith's own deeds live in its file (`[faith.piety]`, `content/faith.rs`) and
//! are merged over its side's base here, once, per faith ([`PietyRules::table`]); so are the
//! offerings each god takes and the offences it will not bear (`offerings`, `offences`,
//! `content/offering.rs`; the sacrifice, `[sacrifice]`, [`SacrificeRules`],
//! `world/faith/sacrifice.rs`).

use super::offering::{self, OffenceRow, Offences, OfferingRow, Offerings};
use super::{Content, CreatureId, FaithDef, FaithId, ObjectId, StatusId};
use crate::alignment::Alignment;
use crate::content::Standing;
use crate::piety::{Deed, LIMIT, Piety};
use serde::Deserialize;
use std::collections::BTreeMap;

/// What a kill is worth beyond its kind: each tag the victim carries, and each status the
/// player is under while the victim was hostile (`while`, by status id: the Howl's `raging`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KillTable {
    #[serde(default, deserialize_with = "super::Ref::<super::TraitDef>::keys")]
    pub tags: BTreeMap<String, i32>,
    #[serde(default, rename = "while")]
    pub while_status: BTreeMap<super::Ref<super::StatusDef>, i32>,
}

/// A table of deeds: a side's base (`[side.good]`, `[side.evil]`) or a faith's own
/// (`[faith.piety]`), whose same key replaces the base's worth (`0` cancels it); and the
/// offerings it takes and the offences it will not bear, merged the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeedTable {
    #[serde(default)]
    pub deeds: BTreeMap<Deed, i32>,
    #[serde(default)]
    pub kills: KillTable,
    #[serde(default)]
    pub offerings: Vec<OfferingRow>,
    #[serde(default)]
    pub offences: Vec<OffenceRow>,
}

/// A faith's own words for its standings (`[faith.piety.words]`), each optional: said when its
/// band is crossed into, and as Pray's clause while it is not heard; the band's lines otherwise.
/// Lines of data, `faith:<id>.piety.<standing>`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PietyWords {
    #[serde(default)]
    pub chosen: Option<String>,
    #[serde(default)]
    pub exalted: Option<String>,
    #[serde(default)]
    pub blessed: Option<String>,
    #[serde(default)]
    pub favoured: Option<String>,
    #[serde(default)]
    pub heard: Option<String>,
    #[serde(default)]
    pub unheard: Option<String>,
    #[serde(default)]
    pub shunned: Option<String>,
}

impl PietyWords {
    /// Its line for `standing`, if it says one.
    pub fn get(&self, standing: Standing) -> Option<&str> {
        match standing {
            Standing::Chosen => self.chosen.as_deref(),
            Standing::Exalted => self.exalted.as_deref(),
            Standing::Blessed => self.blessed.as_deref(),
            Standing::Favoured => self.favoured.as_deref(),
            Standing::Heard => self.heard.as_deref(),
            Standing::Unheard => self.unheard.as_deref(),
            Standing::Shunned => self.shunned.as_deref(),
        }
    }
}

/// A faith's `[faith.piety]` as written: its own deeds and kills over its side's base, its words.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaithPiety {
    #[serde(default)]
    pub deeds: BTreeMap<Deed, i32>,
    #[serde(default)]
    pub kills: KillTable,
    #[serde(default)]
    pub offerings: Vec<OfferingRow>,
    #[serde(default)]
    pub offences: Vec<OffenceRow>,
    #[serde(default)]
    pub words: PietyWords,
}

/// One faith's table, its side's base and its own merged: what each deed, tag, and status is
/// worth to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaithTable {
    pub deeds: BTreeMap<Deed, i32>,
    pub tags: BTreeMap<String, i32>,
    pub statuses: BTreeMap<StatusId, i32>,
    /// What it takes as an offering.
    pub offerings: Offerings,
    /// What offends it on its altar.
    pub offences: Offences,
}

impl FaithTable {
    /// What `deed` is worth (0 if no table names it).
    pub fn worth(&self, deed: Deed) -> i32 {
        self.deeds.get(&deed).copied().unwrap_or(0)
    }
}

/// One band: the standing it is, the least score in it, and its lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PietyBand {
    pub standing: Standing,
    pub from: i32,
    /// What the god does, in a line (the wiki).
    pub description: String,
    /// Pray's clause while in this band, where the faith says none (`piety:band.<id>.words`).
    pub words: String,
    /// Said when the score rises into it (none for the worst band).
    pub rise: Option<String>,
    /// Said when the score falls into it (none for the best).
    pub fall: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PietyFile {
    least: i32,
    most: i32,
    heresy: i32,
    band: Vec<BandSpec>,
    #[serde(default)]
    side: Sides,
    #[serde(default)]
    worship: Option<WorshipRules>,
    #[serde(default)]
    sacrifice: Option<SacrificeSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SacrificeSpec {
    gold: u32,
    ease: u16,
    great: i32,
    corpse: u32,
    living: u32,
    #[serde(default)]
    coins: super::table::Keyed<super::ObjectDef, u32>,
}

/// The sacrifice (`[sacrifice]`, `world/faith/sacrifice.rs`): what an offering's worth in gold
/// buys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SacrificeRules {
    /// Gold of worth to a point of piety.
    pub gold: u32,
    /// The strain eased, in percent of the piety gained.
    pub ease: u16,
    /// The piety from which an offering is taken gladly (the `sacrifice_great` line).
    pub great: i32,
    /// A corpse's worth, in gold for each level of its creature.
    pub corpse: u32,
    /// A living creature's worth, in gold for each level of its type.
    pub living: u32,
    /// Coins that are not gold, by object: how many of them are worth one gold coin. Any other
    /// thing counts its [`crate::object::Stack::value`].
    pub coins: BTreeMap<ObjectId, u32>,
}

impl SacrificeRules {
    /// What `stack` is worth, in hundredths of a gold coin: a coin of [`SacrificeRules::coins`]
    /// at its rate (rounded down), a corpse at [`SacrificeRules::corpse`] gold a level of its
    /// creature, anything else at its value (magic not counted).
    pub fn worth(&self, content: &Content, stack: &crate::object::Stack) -> u64 {
        if let Some(creature) = content.object(stack.object).corpse {
            let level = u64::from(content.creature(creature).level);
            return u64::from(stack.count) * u64::from(self.corpse) * level * 100;
        }
        match self.coins.get(&stack.object) {
            Some(&per) => u64::from(stack.count) * 100 / u64::from(per.max(1)),
            None => stack.value(content) * 100,
        }
    }

    /// What a living creature of type `creature` is worth, in hundredths of a gold coin:
    /// [`SacrificeRules::living`] gold a level of its type.
    pub fn living_worth(&self, content: &Content, creature: CreatureId) -> u64 {
        u64::from(self.living) * u64::from(content.creature(creature).level) * 100
    }

    /// The piety an offering buys whose things' worths ([`SacrificeRules::worth`]), each times
    /// its row's percent, sum to `worth`: a point per `gold` gold, rounded down, at most `most`.
    pub fn piety(&self, worth: u64, most: i32) -> i32 {
        let points = worth / (u64::from(self.gold.max(1)) * 100 * 100);
        i32::try_from(points).unwrap_or(i32::MAX).min(most)
    }

    /// The strain `piety` gained eases: `ease` percent of it, rounded down.
    pub fn eased(&self, piety: i32) -> u16 {
        let eased = i64::from(piety.max(0)) * i64::from(self.ease) / 100;
        u16::try_from(eased).unwrap_or(u16::MAX)
    }
}

/// Worship (`[worship]`, `world/faith/worship.rs`):
/// a prayer at a living altar of the player's own faith with nothing to mend, or to a god that does
/// not hear them, adds `piety` to their score with their god, never past `cap`, for the first
/// `daily` worships since the last dawn; it costs nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorshipRules {
    pub piety: i32,
    pub cap: i32,
    pub daily: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BandSpec {
    id: String,
    from: i32,
    description: String,
    words: String,
    rise: Option<String>,
    fall: Option<String>,
}

/// The base tables by side: only `good` and `evil` (a faith with no side has no base).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sides {
    #[serde(default)]
    good: DeedTable,
    #[serde(default)]
    evil: DeedTable,
}

/// The bands best first: exactly the seven standings.
const ORDER: [Standing; 7] = Standing::ALL;

/// The piety rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PietyRules {
    /// The play range's floor, `least` (−200): every move stops at it and at `most`, though the
    /// type holds more (`piety::LIMIT`, kept for something rare later).
    pub least: i32,
    /// The play range's ceiling, `most` (5000).
    pub most: i32,
    /// What a heretic prayer tears from the score with the player's god, never below 0
    /// (`world/faith/heresy.rs`).
    pub heresy: i32,
    bands: Vec<PietyBand>,
    /// The goodly side's base table.
    pub good: DeedTable,
    /// The wicked side's base table.
    pub evil: DeedTable,
    /// Each faith's merged table, by its index: `None` for a faith with no side and no
    /// `[faith.piety]` (nothing it notices).
    tables: Vec<Option<FaithTable>>,
    /// Worship's numbers; `None` without the table: no worship, a prayer with nothing to mend is
    /// refused and a god that does not hear is silent, at an altar as anywhere.
    pub worship: Option<WorshipRules>,
    /// The sacrifice's numbers; `None` without the table: nothing on an altar is taken.
    pub sacrifice: Option<SacrificeRules>,
}

impl PietyRules {
    /// The bands, best first.
    pub fn bands(&self) -> &[PietyBand] {
        &self.bands
    }

    /// The band of `standing`.
    pub fn band(&self, standing: Standing) -> &PietyBand {
        let i = ORDER.iter().position(|&s| s == standing).unwrap_or(1);
        &self.bands[i]
    }

    /// The standing a score of `value` is in.
    pub fn standing(&self, value: i32) -> Standing {
        (self.bands.iter())
            .find(|b| value >= b.from)
            .map_or(Standing::Shunned, |b| b.standing)
    }

    /// Whether `to` is a better standing than `from`.
    pub fn rises(from: Standing, to: Standing) -> bool {
        let at = |s: Standing| ORDER.iter().position(|&o| o == s);
        at(to) < at(from)
    }

    /// `from` moved by `amount`, whole, but never carried past an end of the play range; a
    /// score already beyond it (nothing puts one there yet) moves only back toward it.
    pub fn moved(&self, from: Piety, amount: i32) -> Piety {
        let (score, to) = (from.value(), from.moved(amount).value());
        Piety::new(if amount > 0 {
            to.min(score.max(self.most))
        } else {
            to.max(score.min(self.least))
        })
    }

    /// Faith `faith`'s table; `None` for one that notices nothing.
    pub fn table(&self, faith: FaithId) -> Option<&FaithTable> {
        self.tables.get(usize::from(faith.0))?.as_ref()
    }

    /// The base table of `side` (`None`: no side, no base).
    pub fn base(&self, side: Option<Alignment>) -> Option<&DeedTable> {
        match side? {
            Alignment::Good => Some(&self.good),
            Alignment::Evil => Some(&self.evil),
            Alignment::Neutral => None,
        }
    }
}

/// Checks a table's numbers and names: every worth on the scale, every tag one some creature
/// carries, every status known; its offerings and offences (`content/offering.rs`), the living
/// taken only on `side` evil.
fn check_table(
    content: &Content,
    table: &DeedTable,
    side: Option<Alignment>,
    err: &dyn Fn(String) -> String,
) -> Result<(), String> {
    let worths = (table.deeds.values())
        .chain(table.kills.tags.values())
        .chain(table.kills.while_status.values());
    if worths.into_iter().any(|w| w.abs() > LIMIT) {
        return Err(err(format!("every worth is -{LIMIT} to {LIMIT}")));
    }
    let living = side == Some(Alignment::Evil);
    offering::check(content, &table.offerings, &table.offences, living).map_err(err)?;
    Ok(())
}

/// `[sacrifice]` checked: a gold to a point at least, `great` within the range, each coin
/// named a coin, at least one to a gold coin.
fn sacrifice_rules(
    content: &Content,
    spec: SacrificeSpec,
    most: i32,
) -> Result<SacrificeRules, String> {
    if spec.gold == 0 || spec.ease > 1000 || !(1..=most).contains(&spec.great) {
        return Err("[sacrifice]: `gold` at least 1, `ease` 0 to 1000, `great` 1 to `most`".into());
    }
    let coins_class = content.item_class_id("coins");
    let mut coins = BTreeMap::new();
    for (object, per) in spec.coins.0 {
        let id = &content.object(object).id;
        if Some(content.object(object).class) != coins_class {
            return Err(format!("[sacrifice] coins: `{id}` is no coin"));
        }
        if per == 0 {
            return Err(format!(
                "[sacrifice] coins: at least one `{id}` to a gold coin"
            ));
        }
        coins.insert(object, per);
    }
    Ok(SacrificeRules {
        gold: spec.gold,
        ease: spec.ease,
        great: spec.great,
        corpse: spec.corpse,
        living: spec.living,
        coins,
    })
}

/// Faith `def`'s table: its side's base with its own keys over it; `None` with neither.
fn merge(content: &Content, rules: &PietyRules, def: &FaithDef) -> Option<FaithTable> {
    let base = rules.base(def.side);
    if base.is_none() && def.piety.is_none() {
        return None;
    }
    let own = def.piety.clone().unwrap_or_default();
    let mut deeds = base.map(|b| b.deeds.clone()).unwrap_or_default();
    deeds.extend(own.deeds);
    let mut tags = base.map(|b| b.kills.tags.clone()).unwrap_or_default();
    tags.extend(own.kills.tags);
    let mut while_status = base
        .map(|b| b.kills.while_status.clone())
        .unwrap_or_default();
    while_status.extend(own.kills.while_status);
    let statuses = (while_status.iter()).map(|(s, &w)| (s.id(), w)).collect();
    let mut rows = base.map(|b| b.offerings.clone()).unwrap_or_default();
    rows.extend(own.offerings);
    let mut offences = base.map(|b| b.offences.clone()).unwrap_or_default();
    offences.extend(own.offences);
    Some(FaithTable {
        deeds,
        tags,
        statuses,
        offerings: offering::offerings(content, &rows),
        offences: offering::offences(content, &offences),
    })
}

impl super::table::Rules for PietyRules {
    const PATH: &'static str = "data/piety.toml";
    type File = PietyFile;

    fn resolve(p: PietyFile, content: &super::Content) -> Result<Self, String> {
        let ids: Vec<&str> = p.band.iter().map(|b| b.id.as_str()).collect();
        if ids != ORDER.map(Standing::id) {
            return Err(format!(
                "the bands are {}, in that order",
                ORDER.map(Standing::id).join(", ")
            ));
        }
        if !(-LIMIT..=-1).contains(&p.least) || !(1..=LIMIT).contains(&p.most) {
            return Err(format!("`least` is -{LIMIT} to -1 and `most` 1 to {LIMIT}"));
        }
        if !(0..=p.most).contains(&p.heresy) {
            return Err("`heresy` is 0 to `most`".into());
        }
        let mut above = i32::MAX;
        for spec in &p.band {
            if spec.from >= above {
                return Err(format!(
                    "band `{}`: `from` must be below the band before's",
                    spec.id
                ));
            }
            above = spec.from;
        }
        let heard = ORDER
            .iter()
            .position(|&s| s == Standing::Heard)
            .unwrap_or(0);
        if p.band[heard - 1].from <= 0 || p.band[heard].from > 0 {
            return Err(
                "`favoured` starts above 0 and `heard` at or below it (a score of 0 is heard)"
                    .into(),
            );
        }
        let (first, last) = (&p.band[0], &p.band[ORDER.len() - 1]);
        if (p.band[..ORDER.len() - 1].iter()).any(|b| !(p.least..=p.most).contains(&b.from)) {
            return Err(format!(
                "every band but the last starts within the play range, {} to {}",
                p.least, p.most
            ));
        }
        if last.from != -LIMIT {
            return Err(format!("the last band is `from = -{LIMIT}`"));
        }
        if first.fall.is_some() || last.rise.is_some() {
            return Err(
                "nothing rises into the worst band (`rise`) or falls into the best (`fall`)".into(),
            );
        }
        if let Some(w) = p.worship
            && (!(1..=p.most).contains(&w.piety) || !(0..=p.most).contains(&w.cap) || w.daily == 0)
        {
            return Err(
                "[worship]: `piety` is 1 to `most`, `cap` 0 to `most`, `daily` at least 1".into(),
            );
        }
        let sacrifice = (p.sacrifice)
            .map(|s| sacrifice_rules(content, s, p.most))
            .transpose()?;
        check_table(content, &p.side.good, Some(Alignment::Good), &|m| {
            format!("[side.good]: {m}")
        })?;
        check_table(content, &p.side.evil, Some(Alignment::Evil), &|m| {
            format!("[side.evil]: {m}")
        })?;
        let bands = (p.band.into_iter().zip(ORDER))
            .map(|(b, standing)| PietyBand {
                standing,
                from: b.from,
                description: b.description,
                words: b.words,
                rise: b.rise,
                fall: b.fall,
            })
            .collect();
        let mut rules = PietyRules {
            least: p.least,
            most: p.most,
            heresy: p.heresy,
            bands,
            good: p.side.good,
            evil: p.side.evil,
            tables: Vec::new(),
            worship: p.worship,
            sacrifice,
        };
        for (_, def) in content.faiths().list() {
            if let Some(own) = &def.piety {
                let err = |m: String| format!("faith `{}`'s [faith.piety]: {m}", def.id);
                let table = DeedTable {
                    deeds: own.deeds.clone(),
                    kills: own.kills.clone(),
                    offerings: own.offerings.clone(),
                    offences: own.offences.clone(),
                };
                check_table(content, &table, def.side, &err)?;
            }
        }
        rules.tables = (content.faiths().list())
            .map(|(_, def)| merge(content, &rules, def))
            .collect();
        Ok(rules)
    }
}

impl Content {
    /// Piety's rules (`data/piety.toml`).
    pub fn piety(&self) -> &PietyRules {
        &self.piety
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::Rules as _;
    use crate::test_support::builtin as content;

    fn rules() -> PietyRules {
        content().piety().clone()
    }

    fn parse(text: &str) -> Result<PietyRules, String> {
        super::super::table::tests::in_builtin(|| PietyRules::read(text, &content()))
    }

    /// The shipped file with `from` replaced by `to`.
    fn edited(from: &str, to: &str) -> String {
        let text = include_str!("../../../../assets/data/piety.toml");
        assert!(text.contains(from), "{from}");
        text.replacen(from, to, 1)
    }

    #[test]
    fn the_file_loads_with_the_seven_bands_in_order() {
        let rules = rules();
        let standings: Vec<_> = rules.bands().iter().map(|b| b.standing).collect();
        assert_eq!(standings, ORDER);
        // Each band holds its own edge; the score below the edge is the band below.
        for pair in rules.bands().windows(2) {
            let (band, below) = (&pair[0], &pair[1]);
            assert_eq!(rules.standing(band.from), band.standing, "{}", band.from);
            assert_eq!(
                rules.standing(band.from - 1),
                below.standing,
                "{}",
                band.from
            );
        }
        assert_eq!(rules.standing(LIMIT), Standing::Chosen);
        assert_eq!(rules.standing(-LIMIT), Standing::Shunned);
        assert!(PietyRules::rises(Standing::Heard, Standing::Favoured));
        assert!(PietyRules::rises(Standing::Exalted, Standing::Chosen));
        assert!(!PietyRules::rises(Standing::Heard, Standing::Shunned));
    }

    #[test]
    fn a_move_stops_at_the_play_range_while_the_type_holds_more() {
        let rules = rules();
        let (least, most) = (rules.least, rules.most);
        let at = |v: i32, by: i32| rules.moved(Piety::new(v), by).value();
        assert_eq!(at(0, 8), 8, "whole");
        assert_eq!(at(most - 3, 10), most);
        assert_eq!(at(most, 10), most);
        assert_eq!(at(least + 3, -40), least);
        assert_eq!(at(least, -40), least);
        assert_eq!(at(most, -10), most - 10, "back down from the end");
        assert_eq!(at(least, 10), least + 10, "back up from the floor");
        assert!(LIMIT > most && -LIMIT < least, "the type holds more");
        // A score beyond it (nothing puts one there yet) only moves back toward it.
        assert_eq!(at(9000, 10), 9000);
        assert_eq!(at(9000, -10), 8990);
        assert_eq!(at(-5000, -10), -5000);
        assert_eq!(at(-5000, 10), -4990);
    }

    #[test]
    fn bad_files_are_refused() {
        // A fifth band.
        let fifth = edited(
            "[[band]]\nid = \"shunned\"",
            "[[band]]\nid = \"lost\"\nfrom = -150\ndescription = \"x\"\nwords = \"x\"\n\n[[band]]\nid = \"shunned\"",
        );
        assert!(parse(&fifth).is_err());
        // No play range, an end off the type or on the wrong side of 0, a band beyond it.
        assert!(parse(&edited("least = -200\n", "")).is_err());
        assert!(parse(&edited("most = 5000\n", "")).is_err());
        assert!(parse(&edited("most = 5000", "most = 100001")).is_err());
        assert!(parse(&edited("least = -200", "least = -100001")).is_err());
        assert!(parse(&edited("least = -200", "least = 0")).is_err());
        assert!(parse(&edited("from = 3250", "from = 5250")).is_err());
        assert!(parse(&edited("from = -50", "from = -250")).is_err());
        // Heard not at 0.
        assert!(parse(&edited("from = 0\n", "from = 10\n")).is_err());
        // The dawn's waning and the scorn are gone.
        assert!(
            parse(&edited(
                "most = 5000",
                "most = 5000\nwane = { favour = 2, anger = 10 }"
            ))
            .is_err()
        );
        assert!(parse(&edited("most = 5000", "most = 5000\nscorn = 4")).is_err());
        // Worship that gives nothing, past the range, or never a day.
        assert!(parse(&edited("piety = 10\n", "piety = 0\n")).is_err());
        assert!(parse(&edited("cap = 100\n", "cap = 5001\n")).is_err());
        assert!(parse(&edited("daily = 1\n", "daily = 0\n")).is_err());
        assert!(parse(&edited("daily = 1\n", "daily = 1\nweekly = 2\n")).is_err());
        // A sacrifice that buys at no rate, a coin that is no coin or worth nothing, an
        // offering row of no key, of both, of an unknown class or object, past the scale.
        assert!(parse(&edited("gold = 10\n", "gold = 0\n")).is_err());
        assert!(parse(&edited("great = 50\n", "great = 5001\n")).is_err());
        assert!(parse(&edited("copper_coin = 10", "long_sword = 10")).is_err());
        assert!(parse(&edited("copper_coin = 10", "copper_coin = 0")).is_err());
        // ... and the living taken on the goodly side, an offence of no strain scale.
        let row = "offerings = [{ class = \"coins\" }]\noffences";
        for bad in [
            "{ worth = 100 }",
            "{ class = \"coins\", object = \"gold_coin\" }",
            "{ class = \"unicorns\" }",
            "{ object = \"unicorn\" }",
            "{ class = \"coins\", worth = 1001 }",
            "{ corpse = \"unicorn\" }",
            "{ living = \"any\" }",
        ] {
            let text = edited(row, &format!("offerings = [{bad}]\noffences"));
            assert!(parse(&text).is_err(), "{bad}");
        }
        let good = "offences = [{ corpse = \"sapient\", strain = 200 }]";
        assert!(
            parse(&edited(
                good,
                "offences = [{ corpse = \"sapient\", strain = 1001 }]"
            ))
            .is_err()
        );
        assert!(parse(&edited(good, "offences = [{ corpse = \"sapient\" }]")).is_err());
        // An unaligned base.
        assert!(
            parse(&edited(
                "[side.evil]",
                "[side.unaligned]\ndeeds = {}\n\n[side.evil]"
            ))
            .is_err()
        );
        // An unknown deed, an unknown tag, an unknown status.
        assert!(parse(&edited("consecrate = 8", "blessed = 8")).is_err());
        assert!(parse(&edited("undead = 1", "unicorn-ghost = 1")).is_err());
        assert!(
            parse(&edited(
                "tags = {",
                "while = { not_a_status = 1 }, tags = {"
            ))
            .is_err()
        );
        // The shipped file loads.
        assert!(parse(include_str!("../../../../assets/data/piety.toml")).is_ok());
    }

    #[test]
    fn a_faith_files_bad_table_is_refused() {
        let own = "deeds = { consecrate = 10 }";
        for bad in [
            "deeds = { blessed = 10 }",
            "deeds = { consecrate = 10 }\nwane = { favour = 2, anger = 10 }",
            "deeds = { consecrate = 10 }\nkills = { tags = { unicorn-ghost = 1 } }",
            "deeds = { consecrate = 10 }\nkills = { while = { not_a_status = 1 } }",
        ] {
            let mut files = super::super::ContentFiles::builtin();
            files.replace_in_table("faiths", own, bad);
            assert!(Content::load(&files).is_err(), "{bad}");
        }
    }

    /// Sacrifice rules of numbers no two alike.
    fn sacrifice(content: &Content) -> SacrificeRules {
        SacrificeRules {
            gold: 10,
            ease: 50,
            great: 1,
            corpse: 3,
            living: 7,
            coins: BTreeMap::from([(content.object_id("copper_coin").expect("copper"), 4)]),
        }
    }

    #[test]
    fn an_offering_is_worth_its_level_its_rate_or_its_value() {
        use crate::object::Stack;
        let content = content();
        let rules = sacrifice(&content);
        let kobold = content.creature_id("kobold").expect("a kobold");
        let level = u64::from(content.creature(kobold).level);
        assert!(level > 1);
        assert_eq!(rules.living_worth(&content, kobold), 7 * level * 100);
        let corpses = Stack::new(content.corpse_of(kobold).expect("a corpse"), 2);
        assert_eq!(rules.worth(&content, &corpses), 2 * 3 * level * 100);
        let copper = Stack::new(content.object_id("copper_coin").expect("copper"), 6);
        assert_eq!(rules.worth(&content, &copper), 150, "6 at 4 to a gold coin");
        let sword = Stack::one(content.object_id("long_sword").expect("a sword"));
        assert_eq!(rules.worth(&content, &sword), sword.value(&content) * 100);
    }

    #[test]
    fn an_offering_buys_whole_points_and_eases_its_percent_of_them() {
        let rules = sacrifice(&content());
        // Hundredths of a gold coin times a row's percent: a point is 10 gold at 100.
        let point = 10 * 100 * 100;
        let bought = [point - 1, point, 11 * point - 1, 60 * point].map(|w| rules.piety(w, 50));
        assert_eq!(bought, [0, 1, 10, 50], "rounded down, never past the most");
        assert_eq!([-5, 0, 5, 10].map(|p| rules.eased(p)), [0, 0, 2, 5]);
    }

    /// A fixture faith on `side` with `own` as its `[faith.piety]` (the first faith's other
    /// fields, which the merge never reads).
    fn faith(content: &Content, side: Option<Alignment>, own: Option<FaithPiety>) -> FaithDef {
        let mut def = content.faiths().get(FaithId(0)).clone();
        def.side = side;
        def.piety = own;
        def
    }

    /// The shipped rules with a fixture goodly base: theft −7, a paid debt 3, a hostile killed
    /// 4; a `zz_beast` killed −2; any kill while under the first status 6; coin and food taken
    /// whole and at half.
    fn fixture_rules(content: &Content) -> (PietyRules, String) {
        let status = content.status_ids().next().expect("a status").1.id.clone();
        let mut rules = rules();
        rules.good = DeedTable {
            deeds: BTreeMap::from([
                (Deed::Theft, -7),
                (Deed::PaidDebt, 3),
                (Deed::KilledHostile, 4),
            ]),
            kills: KillTable {
                tags: BTreeMap::from([("zz_beast".to_string(), -2)]),
                while_status: BTreeMap::from([(
                    crate::content::Ref::of(content.status_id(&status).unwrap()),
                    6,
                )]),
            },
            offerings: vec![class("coins", 100), class("food", 50)],
            offences: Vec::new(),
        };
        (rules, status)
    }

    fn class(c: &str, worth: u16) -> OfferingRow {
        OfferingRow {
            class: Some(c.into()),
            worth,
            ..OfferingRow::default()
        }
    }

    #[test]
    fn a_faiths_table_is_its_sides_base_with_its_own_over_it() {
        let content = content();
        let (rules, status) = fixture_rules(&content);
        let own = FaithPiety {
            deeds: BTreeMap::from([(Deed::PaidDebt, 9), (Deed::KilledHostile, 0)]),
            kills: KillTable {
                tags: BTreeMap::from([("zz_beast".to_string(), 5), ("zz_dead".to_string(), 1)]),
                while_status: BTreeMap::new(),
            },
            ..FaithPiety::default()
        };
        let def = faith(&content, Some(Alignment::Good), Some(own));
        let table = merge(&content, &rules, &def).expect("a table");
        let worths = [Deed::Theft, Deed::PaidDebt, Deed::KilledHostile].map(|d| table.worth(d));
        assert_eq!(worths, [-7, 9, 0], "the base's, its own over it, cancelled");
        let tags: Vec<(&str, i32)> = table.tags.iter().map(|(t, &w)| (t.as_str(), w)).collect();
        assert_eq!(tags, [("zz_beast", 5), ("zz_dead", 1)]);
        let status = content.status_id(&status).expect("the status");
        assert_eq!(table.statuses, BTreeMap::from([(status, 6)]), "the base's");
    }

    #[test]
    fn a_faith_without_a_side_has_its_own_table_alone() {
        let content = content();
        let (rules, _) = fixture_rules(&content);
        let own = FaithPiety {
            deeds: BTreeMap::from([(Deed::PaidDebt, 9)]),
            offerings: vec![class("gems", 150)],
            ..FaithPiety::default()
        };
        let def = faith(&content, None, Some(own));
        let table = merge(&content, &rules, &def).expect("a table");
        assert_eq!(table.deeds, BTreeMap::from([(Deed::PaidDebt, 9)]));
        assert!(table.tags.is_empty() && table.statuses.is_empty());
        let gems = content.item_class_id("gems").expect("a class");
        assert_eq!(table.offerings.classes, BTreeMap::from([(gems, 150)]));
    }

    #[test]
    fn a_faith_with_neither_a_side_nor_its_own_table_has_none() {
        let content = content();
        let (rules, _) = fixture_rules(&content);
        assert!(merge(&content, &rules, &faith(&content, None, None)).is_none());
    }

    #[test]
    fn a_faiths_offerings_are_its_sides_rows_with_its_own_over_them() {
        let content = content();
        let (rules, _) = fixture_rules(&content);
        let own = FaithPiety {
            offerings: vec![class("food", 200), class("gems", 150)],
            ..FaithPiety::default()
        };
        let def = faith(&content, Some(Alignment::Good), Some(own));
        let table = merge(&content, &rules, &def).expect("a table");
        let id = |c: &str| content.item_class_id(c).expect("a class");
        assert_eq!(
            table.offerings.classes,
            BTreeMap::from([(id("coins"), 100), (id("food"), 200), (id("gems"), 150)]),
            "the base's coin, its own food over the base's, its own gems beside"
        );
    }
}
