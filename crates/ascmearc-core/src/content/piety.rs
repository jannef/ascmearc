//! Piety's numbers (`assets/data/piety.toml`, #2181; `docs/dev/piety.md`): the normal range
//! every move stops at, the seven bands that are the seven standings, and the base deed tables
//! of each side; a faith's own deeds live in its file (`[faith.piety]`, `content/faith.rs`) and
//! are merged over its side's base here, once, per faith ([`PietyRules::table`]); so are the
//! offerings each god takes (`offerings`, [`Offerings`]; the sacrifice, `[sacrifice]`,
//! [`SacrificeRules`], `world/faith/sacrifice.rs`).
//!
//! Optional: without the file no god has an opinion and every standing is heard.

use super::{Content, ContentError, FaithDef, FaithId, ItemClassId, ObjectId, StatusId};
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
    #[serde(default)]
    pub tags: BTreeMap<String, i32>,
    #[serde(default, rename = "while")]
    pub while_status: BTreeMap<String, i32>,
}

/// A table of deeds: a side's base (`[side.good]`, `[side.evil]`) or a faith's own
/// (`[faith.piety]`), whose same key replaces the base's worth (`0` cancels it); and the
/// offerings it takes, merged the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeedTable {
    #[serde(default)]
    pub deeds: BTreeMap<Deed, i32>,
    #[serde(default)]
    pub kills: KillTable,
    #[serde(default)]
    pub offerings: Vec<OfferingRow>,
}

/// One row of what a god takes as an offering (`offerings = [{ class = "coins" }, ...]`), by one
/// key: an item class (`class`, never a corpse) or one object (`object`, over its class's row).
/// `worth` is the percent of a thing's worth in gold it counts for (100 if not said); a faith's
/// row replaces its side's of the same key, and 0 cancels it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferingRow {
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub object: Option<String>,
    #[serde(default = "whole")]
    pub worth: u16,
}

fn whole() -> u16 {
    100
}

/// What one god takes, its side's rows and its own merged: the percent of its worth each item
/// class and each object counts for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offerings {
    pub classes: BTreeMap<ItemClassId, u16>,
    pub objects: BTreeMap<ObjectId, u16>,
}

impl Offerings {
    /// The percent of its worth `stack` counts for, if the god takes it: its object's row, else
    /// its class's (a corpse never by its class). Uniques and quest things are the sacrifice's to
    /// leave (`world/faith/sacrifice.rs`).
    pub fn worth(&self, content: &Content, stack: &crate::object::Stack) -> Option<u16> {
        if let Some(&w) = self.objects.get(&stack.object) {
            return Some(w);
        }
        let def = content.object(stack.object);
        if def.corpse.is_some() {
            return None;
        }
        self.classes.get(&def.class).copied()
    }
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
struct PietyFile {
    normal: i32,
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
    #[serde(default)]
    coins: BTreeMap<String, u32>,
}

/// The sacrifice (`[sacrifice]`, `world/faith/sacrifice.rs`; the design
/// `docs/design/sacrifice.md` §2.2): what an offering's worth in gold buys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SacrificeRules {
    /// Gold of worth to a point of piety.
    pub gold: u32,
    /// The strain eased, in percent of the piety gained.
    pub ease: u16,
    /// The piety from which an offering is taken gladly (the `sacrifice_great` line).
    pub great: i32,
    /// Coins that are not gold, by object: how many of them are worth one gold coin. Any other
    /// thing counts its [`crate::object::Stack::value`].
    pub coins: BTreeMap<ObjectId, u32>,
}

impl SacrificeRules {
    /// What `stack` is worth, in hundredths of a gold coin: a coin of [`SacrificeRules::coins`]
    /// at its rate (rounded down), anything else at its value (magic not counted).
    pub fn worth(&self, content: &Content, stack: &crate::object::Stack) -> u64 {
        match self.coins.get(&stack.object) {
            Some(&per) => u64::from(stack.count) * 100 / u64::from(per.max(1)),
            None => stack.value(content) * 100,
        }
    }

    /// The piety an offering buys whose things' worths ([`SacrificeRules::worth`]), each times
    /// its row's percent, sum to `worth`: a point per `gold` gold, rounded down, at most `normal`.
    pub fn piety(&self, worth: u64, normal: i32) -> i32 {
        let points = worth / (u64::from(self.gold.max(1)) * 100 * 100);
        i32::try_from(points).unwrap_or(i32::MAX).min(normal)
    }

    /// The strain `piety` gained eases: `ease` percent of it, rounded down.
    pub fn eased(&self, piety: i32) -> u16 {
        let eased = i64::from(piety.max(0)) * i64::from(self.ease) / 100;
        u16::try_from(eased).unwrap_or(u16::MAX)
    }
}

/// Worship (`[worship]`, `world/faith/worship.rs`; the design `docs/design/sacrifice.md` §2.5):
/// a prayer at a living altar of the player's side with nothing to mend, or to a god that does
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
    /// The normal range, −`normal` to `normal`: every move stops at its ends, though the type
    /// holds more (`piety::LIMIT`, kept for something rare later).
    pub normal: i32,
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

    /// `from` moved by `amount`, whole, but never carried past an end of the normal range; a
    /// score already beyond it (nothing puts one there yet) moves only back toward it.
    pub fn moved(&self, from: Piety, amount: i32) -> Piety {
        let (score, to) = (from.value(), from.moved(amount).value());
        Piety::new(if amount > 0 {
            to.min(score.max(self.normal))
        } else {
            to.max(score.min(-self.normal))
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
/// carries, every status known.
fn check_table(
    content: &Content,
    table: &DeedTable,
    err: &dyn Fn(String) -> ContentError,
) -> Result<(), ContentError> {
    let worths = (table.deeds.values())
        .chain(table.kills.tags.values())
        .chain(table.kills.while_status.values());
    if worths.into_iter().any(|w| w.abs() > LIMIT) {
        return Err(err(format!("every worth is -{LIMIT} to {LIMIT}")));
    }
    for tag in table.kills.tags.keys() {
        if content.tagged(tag).next().is_none() {
            return Err(err(format!("kills: no creature carries the tag `{tag}`")));
        }
    }
    for status in table.kills.while_status.keys() {
        if content.status_id(status).is_none() {
            return Err(err(format!("kills: unknown status `{status}`")));
        }
    }
    for row in &table.offerings {
        offering_key(content, row).map_err(|m| err(format!("offerings: {m}")))?;
        if row.worth > 1000 {
            return Err(err("offerings: every `worth` is 0 to 1000".into()));
        }
    }
    Ok(())
}

/// What an offering row names: its class or its object.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OfferingKey {
    Class(ItemClassId),
    Object(ObjectId),
}

/// The key of `row`: exactly one of `class` and `object`, known.
fn offering_key(content: &Content, row: &OfferingRow) -> Result<OfferingKey, String> {
    match (&row.class, &row.object) {
        (Some(class), None) => (content.item_class_id(class))
            .map(OfferingKey::Class)
            .ok_or_else(|| format!("unknown item class `{class}`")),
        (None, Some(object)) => (content.object_id(object))
            .map(OfferingKey::Object)
            .ok_or_else(|| format!("unknown object `{object}`")),
        _ => Err("a row names one `class` or one `object`".into()),
    }
}

/// The offerings of `rows`, a later row over an earlier one of the same key, 0 cancelling it.
fn offerings(content: &Content, rows: &[OfferingRow]) -> Offerings {
    let mut out = Offerings::default();
    for row in rows {
        match (offering_key(content, row), row.worth) {
            (Ok(OfferingKey::Class(c)), 0) => _ = out.classes.remove(&c),
            (Ok(OfferingKey::Class(c)), w) => _ = out.classes.insert(c, w),
            (Ok(OfferingKey::Object(o)), 0) => _ = out.objects.remove(&o),
            (Ok(OfferingKey::Object(o)), w) => _ = out.objects.insert(o, w),
            (Err(_), _) => {}
        }
    }
    out
}

/// `[sacrifice]` checked: a gold to a point at least, `great` within the range, each coin
/// named a coin, at least one to a gold coin.
fn sacrifice_rules(
    content: &Content,
    spec: SacrificeSpec,
    normal: i32,
) -> Result<SacrificeRules, String> {
    if spec.gold == 0 || spec.ease > 1000 || !(1..=normal).contains(&spec.great) {
        return Err(
            "[sacrifice]: `gold` at least 1, `ease` 0 to 1000, `great` 1 to `normal`".into(),
        );
    }
    let coins_class = content.item_class_id("coins");
    let mut coins = BTreeMap::new();
    for (id, per) in spec.coins {
        let object = (content.object_id(&id))
            .filter(|&o| Some(content.object(o).class) == coins_class)
            .ok_or_else(|| format!("[sacrifice] coins: `{id}` is no coin"))?;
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
    let statuses = (while_status.iter())
        .filter_map(|(s, &w)| Some((content.status_id(s)?, w)))
        .collect();
    let mut rows = base.map(|b| b.offerings.clone()).unwrap_or_default();
    rows.extend(own.offerings);
    Some(FaithTable {
        deeds,
        tags,
        statuses,
        offerings: offerings(content, &rows),
    })
}

impl super::RulesFile for PietyRules {
    const PATH: &'static str = "data/piety.toml";

    fn parse(path: &str, text: &str, content: &Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let p: PietyFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let ids: Vec<&str> = p.band.iter().map(|b| b.id.as_str()).collect();
        if ids != ORDER.map(Standing::id) {
            return Err(err(format!(
                "the bands are {}, in that order",
                ORDER.map(Standing::id).join(", ")
            )));
        }
        if !(1..=LIMIT).contains(&p.normal) {
            return Err(err(format!("`normal` is 1 to {LIMIT}")));
        }
        if !(0..=p.normal).contains(&p.heresy) {
            return Err(err("`heresy` is 0 to `normal`".into()));
        }
        let mut above = i32::MAX;
        for spec in &p.band {
            if spec.from >= above {
                return Err(err(format!(
                    "band `{}`: `from` must be below the band before's",
                    spec.id
                )));
            }
            above = spec.from;
        }
        let heard = ORDER
            .iter()
            .position(|&s| s == Standing::Heard)
            .unwrap_or(0);
        if p.band[heard - 1].from <= 0 || p.band[heard].from > 0 {
            return Err(err(
                "`favoured` starts above 0 and `heard` at or below it (a score of 0 is heard)"
                    .into(),
            ));
        }
        let (first, last) = (&p.band[0], &p.band[ORDER.len() - 1]);
        if (p.band[..ORDER.len() - 1].iter()).any(|b| b.from.abs() > p.normal) {
            return Err(err(format!(
                "every band but the last starts within the normal range, -{0} to {0}",
                p.normal
            )));
        }
        if last.from != -LIMIT {
            return Err(err(format!("the last band is `from = -{LIMIT}`")));
        }
        if first.fall.is_some() || last.rise.is_some() {
            return Err(err(
                "nothing rises into the worst band (`rise`) or falls into the best (`fall`)".into(),
            ));
        }
        if let Some(w) = p.worship
            && (!(1..=p.normal).contains(&w.piety)
                || !(0..=p.normal).contains(&w.cap)
                || w.daily == 0)
        {
            return Err(err(
                "[worship]: `piety` is 1 to `normal`, `cap` 0 to `normal`, `daily` at least 1"
                    .into(),
            ));
        }
        let sacrifice = (p.sacrifice)
            .map(|s| sacrifice_rules(content, s, p.normal))
            .transpose()
            .map_err(err)?;
        check_table(content, &p.side.good, &|m| err(format!("[side.good]: {m}")))?;
        check_table(content, &p.side.evil, &|m| err(format!("[side.evil]: {m}")))?;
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
            normal: p.normal,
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
                let file = format!("data/faiths/ ({})", def.id);
                let err = |m: String| ContentError::new(&file, format!("[faith.piety]: {m}"));
                let table = DeedTable {
                    deeds: own.deeds.clone(),
                    kills: own.kills.clone(),
                    offerings: own.offerings.clone(),
                };
                check_table(content, &table, &err)?;
            }
        }
        rules.tables = (content.faiths().list())
            .map(|(_, def)| merge(content, &rules, def))
            .collect();
        Ok(rules)
    }
}

impl Content {
    /// Piety's rules (`data/piety.toml`); `None` without the file, when no god has an opinion.
    pub fn piety(&self) -> Option<&PietyRules> {
        self.piety.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::RulesFile as _;
    use crate::test_support::builtin as content;

    fn rules() -> PietyRules {
        content().piety().expect("data/piety.toml").clone()
    }

    fn parse(text: &str) -> Result<PietyRules, ContentError> {
        PietyRules::parse("data/piety.toml", text, &content())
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
        assert_eq!(rules.normal, 1000, "the normal range, from the file");
        let worship = rules.worship.expect("[worship]");
        assert_eq!((worship.piety, worship.cap, worship.daily), (10, 100, 1));
        let sacrifice = rules.sacrifice.clone().expect("[sacrifice]");
        assert_eq!(
            (sacrifice.gold, sacrifice.ease, sacrifice.great),
            (10, 100, 50)
        );
        let copper = content().object_id("copper_coin").expect("copper");
        assert_eq!(sacrifice.coins.get(&copper), Some(&10));
        // Each band's edges, from the file.
        let edges = [
            (LIMIT, Standing::Chosen),
            (650, Standing::Chosen),
            (649, Standing::Exalted),
            (350, Standing::Exalted),
            (349, Standing::Blessed),
            (150, Standing::Blessed),
            (149, Standing::Favoured),
            (50, Standing::Favoured),
            (49, Standing::Heard),
            (0, Standing::Heard),
            (-1, Standing::Unheard),
            (-250, Standing::Unheard),
            (-251, Standing::Shunned),
            (-1000, Standing::Shunned),
            (-LIMIT, Standing::Shunned),
        ];
        for (score, standing) in edges {
            assert_eq!(rules.standing(score), standing, "{score}");
        }
        assert!(PietyRules::rises(Standing::Heard, Standing::Favoured));
        assert!(PietyRules::rises(Standing::Exalted, Standing::Chosen));
        assert!(!PietyRules::rises(Standing::Heard, Standing::Shunned));
    }

    #[test]
    fn a_move_stops_at_the_normal_range_while_the_type_holds_more() {
        let rules = rules();
        let n = rules.normal;
        let at = |v: i32, by: i32| rules.moved(Piety::new(v), by).value();
        assert_eq!(at(0, 8), 8, "whole");
        assert_eq!(at(n - 3, 10), n);
        assert_eq!(at(n, 10), n);
        assert_eq!(at(-n + 3, -40), -n);
        assert_eq!(at(-n, -40), -n);
        assert_eq!(at(n, -10), n - 10, "back down from the end");
        assert!(LIMIT > n, "the type holds more");
        // A score beyond it (nothing puts one there yet) only moves back toward it.
        assert_eq!(at(5000, 10), 5000);
        assert_eq!(at(5000, -10), 4990);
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
        // No normal range, one off the type, a band beyond it.
        assert!(parse(&edited("normal = 1000\n", "")).is_err());
        assert!(parse(&edited("normal = 1000", "normal = 100001")).is_err());
        assert!(parse(&edited("from = 650", "from = 1650")).is_err());
        // Heard not at 0.
        assert!(parse(&edited("from = 0\n", "from = 10\n")).is_err());
        // The dawn's waning and the scorn are gone.
        assert!(
            parse(&edited(
                "normal = 1000",
                "normal = 1000\nwane = { favour = 2, anger = 10 }"
            ))
            .is_err()
        );
        assert!(parse(&edited("normal = 1000", "normal = 1000\nscorn = 4")).is_err());
        // Worship that gives nothing, past the range, or never a day.
        assert!(parse(&edited("piety = 10\n", "piety = 0\n")).is_err());
        assert!(parse(&edited("cap = 100\n", "cap = 1001\n")).is_err());
        assert!(parse(&edited("daily = 1\n", "daily = 0\n")).is_err());
        assert!(parse(&edited("daily = 1\n", "daily = 1\nweekly = 2\n")).is_err());
        // A sacrifice that buys at no rate, a coin that is no coin or worth nothing, an
        // offering row of no key, of both, of an unknown class or object, past the scale.
        assert!(parse(&edited("gold = 10\n", "gold = 0\n")).is_err());
        assert!(parse(&edited("great = 50\n", "great = 1001\n")).is_err());
        assert!(parse(&edited("copper_coin = 10", "long_sword = 10")).is_err());
        assert!(parse(&edited("copper_coin = 10", "copper_coin = 0")).is_err());
        let row = "offerings = [{ class = \"coins\" }]\n\n[side.evil]";
        for bad in [
            "{ worth = 100 }",
            "{ class = \"coins\", object = \"gold_coin\" }",
            "{ class = \"unicorns\" }",
            "{ object = \"unicorn\" }",
            "{ class = \"coins\", worth = 1001 }",
        ] {
            let text = edited(row, &format!("offerings = [{bad}]\n\n[side.evil]"));
            assert!(parse(&text).is_err(), "{bad}");
        }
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
        let own = "deeds = { consecrate = 10, dedicated_holy = 10 }";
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

    #[test]
    fn a_faiths_table_is_its_sides_base_with_its_own_over_it() {
        let content = content();
        let rules = content.piety().expect("piety.toml");
        let id = |f: &str| content.faiths().id(f).expect("a faith");
        let mynster = rules.table(id("mynster")).expect("a table");
        assert_eq!(mynster.worth(Deed::Consecrated), 10);
        assert_eq!(mynster.worth(Deed::Theft), -5, "the base's");
        let dark = rules.table(id("dark")).expect("a table");
        assert_eq!(dark.worth(Deed::MadePeace), 0, "cancelled");
        assert_eq!(dark.tags.get("fiend"), Some(&-1));
        let howl = rules.table(id("howl")).expect("a table");
        assert_eq!(howl.statuses.len(), 1);
        assert!(rules.table(id("frogs")).is_none());
        // The Big Ones' empty table: a score with no deeds, that only prayer moves.
        let big = rules.table(id("big_ones")).expect("an empty table");
        assert!(big.deeds.is_empty() && big.tags.is_empty());
    }

    #[test]
    fn a_faiths_offerings_are_its_sides_rows_with_its_own_over_them() {
        let content = content();
        let rules = content.piety().expect("piety.toml");
        let id = |f: &str| content.faiths().id(f).expect("a faith");
        let class = |c: &str| content.item_class_id(c).expect("a class");
        let takes = |f: &str, c: &str| {
            rules
                .table(id(f))?
                .offerings
                .classes
                .get(&class(c))
                .copied()
        };
        // Every side's base takes coin.
        assert_eq!(takes("mynster", "coins"), Some(100));
        assert_eq!(takes("howl", "coins"), Some(100));
        assert_eq!(takes("elder_light", "coins"), Some(100), "the base alone");
        // A faith's own rows beside it, and one over it.
        assert_eq!(takes("mynster", "potions"), Some(100));
        assert_eq!(takes("hearth", "food"), Some(200));
        assert_eq!(takes("glimmering", "gems"), Some(150));
        assert_eq!(takes("reckoner", "coins"), Some(200), "over the base's");
        assert_eq!(takes("mynster", "melee_weapons"), None);
        // No side: its own rows only.
        assert_eq!(takes("big_ones", "coins"), Some(100));
        assert_eq!(takes("big_ones", "food"), Some(100));
        assert_eq!(takes("big_ones", "gems"), None);
        // A row of 0 cancels; an object's row is over its class's; a corpse is never food.
        let rows = [
            OfferingRow {
                class: Some("coins".into()),
                object: None,
                worth: 100,
            },
            OfferingRow {
                class: Some("food".into()),
                object: None,
                worth: 100,
            },
            OfferingRow {
                class: Some("coins".into()),
                object: None,
                worth: 0,
            },
            OfferingRow {
                class: None,
                object: Some("gold_coin".into()),
                worth: 300,
            },
        ];
        let merged = offerings(&content, &rows);
        assert!(!merged.classes.contains_key(&class("coins")));
        let stack = |o: &str, n| crate::object::Stack::new(content.object_id(o).expect(o), n);
        assert_eq!(merged.worth(&content, &stack("gold_coin", 1)), Some(300));
        assert_eq!(merged.worth(&content, &stack("copper_coin", 1)), None);
        assert_eq!(merged.worth(&content, &stack("apple", 1)), Some(100));
        let corpse = content.object_id("kobold_corpse").expect("a corpse");
        assert_eq!(
            content.object(corpse).class,
            class("food"),
            "a corpse is food"
        );
        assert_eq!(
            merged.worth(&content, &crate::object::Stack::new(corpse, 1)),
            None
        );
    }
}
