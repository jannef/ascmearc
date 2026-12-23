//! The prayer (`assets/data/prayer.toml`; `docs/dev/magic.md`, the design):
//! the price an answered prayer takes of the
//! player's piety and the place's share of it, the strain a prayer adds, how fast it passes, and
//! the patience a god has before its wrath falls, the wrath's tiers by the strain, the statuses
//! the release use ends, the bands of favour (what a prayer can mend at each standing, its
//! answers, its name, and its description: [`Favour`], the design §2.3), each face's words, and
//! the uses in their priority order with their words.
//!
//! The rule itself lives in `world/faith/pray.rs`, the wrath in `world/faith/wrath.rs` (its
//! table, `data/outcomes/divine_wrath.toml`, is checked here: [`check_wrath`]). Who answers is
//! the player's faith's face (`content/faith.rs`). The uses are a closed list in code
//! ([`PrayerUse`]): the file gives each one's place in the order and its words, once each.

use super::table::Ref;
use super::{
    Content, ContentError, OutcomeKind, OutcomeTable, OutcomeTier, RoomEffectDef, RoomEffectId,
    StatusDef, StatusId,
};
use crate::time::Duration;
use serde::{Deserialize, Serialize};

/// The outcome table of divine wrath (`data/outcomes/divine_wrath.toml`): the one source of
/// divine punishment.
pub const DIVINE_WRATH: &str = "divine_wrath";

/// What a prayer can answer: each a problem the priest may have and its one fix
/// (`world/faith/pray.rs`). The order here is the code's; the priority is the file's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrayerUse {
    /// A disease showing: every disease goes, the brewing ones too.
    Disease,
    /// Poisoned: it ends.
    Poison,
    /// Bleeding or hurt: the bleeding stops and the hit points fill.
    Wounds,
    /// A status of the release list (hexes, holds, webs): every one ends.
    Release,
    /// Mana short of its maximum: it fills.
    Mana,
    /// Hungry or worse: fed to Satiated.
    Hunger,
    /// Stat damage or drained points: all mended and given back.
    Restoration,
    /// A cursed thing worn or wielded: the temple's decursing (`World::decurse`), every bound
    /// thing off and at the player's feet, still cursed; the pack untouched.
    Curse,
    /// Anything carried not fully known: the temple's identify, every such stack named.
    Identify,
}

impl PrayerUse {
    /// Every use, in the code's order.
    pub const ALL: [PrayerUse; 9] = [
        PrayerUse::Disease,
        PrayerUse::Poison,
        PrayerUse::Wounds,
        PrayerUse::Release,
        PrayerUse::Mana,
        PrayerUse::Hunger,
        PrayerUse::Restoration,
        PrayerUse::Curse,
        PrayerUse::Identify,
    ];

    /// Its id in data and dumps.
    pub const fn id(self) -> &'static str {
        match self {
            PrayerUse::Disease => "disease",
            PrayerUse::Poison => "poison",
            PrayerUse::Wounds => "wounds",
            PrayerUse::Release => "release",
            PrayerUse::Mana => "mana",
            PrayerUse::Hunger => "hunger",
            PrayerUse::Restoration => "restoration",
            PrayerUse::Curse => "curse",
            PrayerUse::Identify => "identify",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|u| u.id() == id)
    }
}

/// Who answers a prayer: the holy powers, the dark ones, or the alien thing that hums at a crude
/// altar, by the faith's `face` (or the altar kind's, `data/altars.toml`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Holy,
    Dark,
    /// Neither holy nor dark: the crude altars' (the Big Ones'), with no twist of its own.
    Alien,
}

impl Face {
    /// Its id in dumps.
    pub const fn id(self) -> &'static str {
        match self {
            Face::Holy => "holy",
            Face::Dark => "dark",
            Face::Alien => "alien",
        }
    }

    /// Every face, in the code's order.
    pub const ALL: [Face; 3] = [Face::Holy, Face::Dark, Face::Alien];
}

/// A line for each face: a line of data (`content/data_line.rs::prayer_use`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Faced {
    pub holy: String,
    pub dark: String,
    pub alien: String,
}

impl Faced {
    /// The line of `face`.
    pub fn of(&self, face: Face) -> &str {
        match face {
            Face::Holy => &self.holy,
            Face::Dark => &self.dark,
            Face::Alien => &self.alien,
        }
    }
}

/// A face's own lines: a prayer begun and answered, one refused with nothing to answer, one a
/// god that does not hear the player meets with silence, the god's wrath at a prayer that asked
/// too much, and the clause on Pray while the god is tired of being asked: lines of data
/// (`content/data_line.rs::prayer_words`). A faith's file may say any of them its own way
/// (`content/faith.rs`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceWords {
    pub pray: String,
    pub nothing: String,
    pub unheard: String,
    /// What an altar of this face says to a heretic it does not take in
    /// (`world/faith/heresy.rs`).
    pub stranger: String,
    /// Said before the wrath a prayer that asked too much brings (`world/faith/wrath.rs`).
    pub weary: String,
    /// Said before the wrath a heretic prayer brings, by the god forsaken.
    pub heresy: String,
    /// Said when a heretic is taken in, by the new god.
    pub taken: String,
    /// Pray's clause beside a living altar of the player's own faith.
    pub near: String,
    /// Pray's clause beside a living altar of the other side: the warning.
    pub forsake: String,
    /// Pray's description ends with it while the strain is above the patience.
    pub tired: String,
    /// Said for every worship (`world/faith/worship.rs`).
    pub worship: String,
    /// Said after `worship` when it gives nothing more: the score is at the cap.
    pub worship_full: String,
    /// Said after `worship` when the day's worships are done.
    pub worship_today: String,
    /// Pray's clause beside a living altar of the player's own faith, in place of `near`, while
    /// their god does not hear them: a prayer there is worship.
    pub worship_here: String,
    /// Said for an offering taken (`world/faith/sacrifice.rs`).
    pub sacrifice: String,
    /// Said in place of `sacrifice` for one that buys `[sacrifice] great` piety or more.
    pub sacrifice_great: String,
    /// Said after it while things the god does not want are left lying.
    pub spurned: String,
    /// Said for an offering that offends the god, before its wrath's own line.
    pub offended: String,
    /// Pray's clause beside a living altar of the player's own faith, in place of `near` and
    /// `worship_here`, while something their god takes lies on it: a prayer there is a sacrifice.
    pub offerings_here: String,
}

/// What an answered prayer costs (`price`): `least`, or `percent` of the piety the prayer finds,
/// whichever is more (rounded down).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub least: u16,
    pub percent: u16,
}

impl Price {
    /// The price of a prayer that finds `piety` (a prayer is answered only at 0 or more).
    pub fn at(&self, piety: i32) -> i32 {
        let share = i64::from(piety.max(0)) * i64::from(self.percent) / 100;
        i32::try_from(share)
            .unwrap_or(i32::MAX)
            .max(i32::from(self.least))
    }
}

/// The place's share of the price (`[place]`), in percent: `own` at a living altar of the
/// player's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrayerPlace {
    pub own: u16,
}

/// How angry a god is by the strain after the prayer (`[wrath]`): from `moderate` the wrath is
/// moderate, from `great` great, below both minor (`world/faith/wrath.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WrathTiers {
    pub moderate: u16,
    pub great: u16,
}

impl WrathTiers {
    /// The tier of the wrath at `strain`.
    pub fn tier(&self, strain: u16) -> OutcomeTier {
        match strain {
            s if s >= self.great => OutcomeTier::Great,
            s if s >= self.moderate => OutcomeTier::Moderate,
            _ => OutcomeTier::Minor,
        }
    }
}

/// A band of favour (`[[favour]]`, one per answered standing, the design §2.3): what a prayer
/// that finds the player at `standing` can mend, the same for everyone. `uses` are added to
/// those of every band below it; `answers` is how many problems one prayer answers, `all` every
/// problem and every resource pool at once; `title` the prayer's name for each face, and
/// `description` what the abilities menu says it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favour {
    pub standing: Standing,
    pub uses: Vec<PrayerUse>,
    pub answers: u8,
    pub all: bool,
    pub title: Faced,
    pub description: String,
}

/// The prayer held at a standing ([`PrayerRules::held`]): the uses of its band and every band
/// below (a set), the answers a prayer gives, every problem at once, and the band it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prayer {
    pub uses: std::collections::BTreeSet<PrayerUse>,
    pub answers: u8,
    pub all: bool,
    /// The standing of its band (`heard`'s for a standing that is not answered).
    pub band: Standing,
}

impl Prayer {
    /// Whether it may answer `id`: a use held, or every use with `all`.
    pub fn answers_to(&self, id: PrayerUse) -> bool {
        self.all || self.uses.contains(&id)
    }
}

/// How a god stands toward the player now (`World::standing`): a closed set, each a band of
/// piety (`data/piety.toml`). A prayer is answered at `Heard` or better
/// ([`Standing::answers`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Piety's best standing.
    Chosen,
    Exalted,
    Blessed,
    /// Piety's good standing.
    Favoured,
    /// The plain case.
    Heard,
    /// The god is silent toward the player.
    Unheard,
    /// The same silence, a long way down.
    Shunned,
}

impl Standing {
    /// Every standing, best first.
    pub const ALL: [Standing; 7] = [
        Standing::Chosen,
        Standing::Exalted,
        Standing::Blessed,
        Standing::Favoured,
        Standing::Heard,
        Standing::Unheard,
        Standing::Shunned,
    ];

    /// Its id in data and dumps.
    pub const fn id(self) -> &'static str {
        match self {
            Standing::Chosen => "chosen",
            Standing::Exalted => "exalted",
            Standing::Blessed => "blessed",
            Standing::Favoured => "favoured",
            Standing::Heard => "heard",
            Standing::Unheard => "unheard",
            Standing::Shunned => "shunned",
        }
    }

    /// Whether it is `least` or better.
    pub fn at_least(self, least: Standing) -> bool {
        let at = |s| Self::ALL.iter().position(|&a| a == s);
        at(self) <= at(least)
    }

    /// Whether its god answers a prayer: `Heard` or better (a piety of 0 or more).
    pub const fn answers(self) -> bool {
        !matches!(self, Standing::Unheard | Standing::Shunned)
    }
}

/// The rite's ground (`[rite]`; Defile, `world/classes/defile_ground.rs`): the room effect it
/// lays (`ground`, an unholy one that can cover a level) over the cells within `reach` steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RiteRules {
    pub ground: RoomEffectId,
    pub reach: u8,
}

/// `[rite]` as the file gives it: the ground by its id.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RiteFile {
    ground: Ref<RoomEffectDef>,
    reach: u8,
}

impl RiteFile {
    /// Resolves the ground: a known room effect, unholy (Consecrate lifts it) and one that can
    /// cover a whole level; the reach at least 1.
    fn resolve(self, content: &Content) -> Result<RiteRules, String> {
        let ground = self.ground.id();
        let def = content.room_effect(ground);
        if !def.unholy || !def.can_pervade() {
            return Err(format!(
                "rite: `{}` is not unholy or cannot cover a level",
                def.id
            ));
        }
        if self.reach == 0 {
            return Err("`rite.reach` is at least 1".into());
        }
        Ok(RiteRules {
            ground,
            reach: self.reach,
        })
    }
}

/// A use in the priority order, with its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UseDef {
    pub id: PrayerUse,
    pub words: Faced,
}

/// The rules of the prayer that live in data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrayerRules {
    /// The strain an answered prayer adds.
    pub strain: u16,
    /// A point of strain passes every this long.
    pub decay: Duration,
    /// A prayer that finds more strain than this asks too much: answered, then the god's wrath.
    pub patience: u16,
    /// The strain a heretic prayer adds (`world/faith/heresy.rs`).
    pub heresy_strain: u16,
    /// What an answered prayer takes of the player's piety with their god.
    pub price: Price,
    /// The place's share of the price.
    pub place: PrayerPlace,
    /// The wrath's tiers by the strain.
    pub wrath: WrathTiers,
    /// What the release use ends.
    pub release: Vec<StatusId>,
    /// Each face's own lines.
    pub holy_words: FaceWords,
    pub dark_words: FaceWords,
    pub alien_words: FaceWords,
    /// The bands of favour, from `heard` up: one per answered standing.
    pub favour: Vec<Favour>,
    /// The rite's numbers.
    pub rite: RiteRules,
    /// The uses, the first the most pressing.
    pub uses: Vec<UseDef>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PrayerFile {
    strain: u16,
    decay: String,
    patience: u16,
    heresy_strain: u16,
    price: Price,
    release: Vec<Ref<StatusDef>>,
    favour: Vec<FavourFile>,
    place: PrayerPlace,
    wrath: WrathTiers,
    rite: RiteFile,
    words: WordsFile,
    #[serde(rename = "use")]
    uses: Vec<UseFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WordsFile {
    holy: FaceWords,
    dark: FaceWords,
    alien: FaceWords,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FavourFile {
    standing: String,
    #[serde(default)]
    uses: Vec<PrayerUse>,
    #[serde(default = "super::de::n_u8::<1>")]
    answers: u8,
    #[serde(default)]
    all: bool,
    title: Faced,
    description: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UseFile {
    id: String,
    holy: String,
    dark: String,
    alien: String,
}

impl PrayerRules {
    /// The lines of `face`.
    pub fn words(&self, face: Face) -> &FaceWords {
        match face {
            Face::Holy => &self.holy_words,
            Face::Dark => &self.dark_words,
            Face::Alien => &self.alien_words,
        }
    }

    /// The use `id`'s words.
    pub fn use_words(&self, id: PrayerUse) -> Option<&Faced> {
        self.uses.iter().find(|d| d.id == id).map(|d| &d.words)
    }

    /// The band of favour of a prayer that finds the player at `standing`: its own, and for a
    /// standing that is not answered the lowest (`heard`'s), which names Pray and judges what
    /// ails the player while their god is silent.
    pub fn band(&self, standing: Standing) -> Option<&Favour> {
        (self.favour.iter())
            .find(|f| f.standing == standing)
            .or_else(|| self.favour.first())
    }

    /// The prayer held at `standing` (the design §2.3): the uses of its band and of every band
    /// below it, and its band's answers.
    pub fn held(&self, standing: Standing) -> Option<Prayer> {
        let band = self.band(standing)?;
        let upto = (self.favour.iter()).position(|f| f.standing == band.standing)?;
        Some(Prayer {
            uses: (self.favour[..=upto].iter())
                .flat_map(|f| f.uses.iter().copied())
                .collect(),
            answers: band.answers,
            all: band.all,
            band: band.standing,
        })
    }

    /// Whether a prayer that finds `strain` asks too much: more than the patience.
    pub fn asks_too_much(&self, strain: u16) -> bool {
        strain > self.patience
    }
}

/// The bands of favour as the file gives them: exactly the answered standings, worst first.
fn parse_favour(rows: Vec<FavourFile>) -> Result<Vec<Favour>, String> {
    let answered: Vec<Standing> = (Standing::ALL.into_iter().rev())
        .filter(|s| s.answers())
        .collect();
    let given: Vec<&str> = rows.iter().map(|r| r.standing.as_str()).collect();
    let wanted: Vec<&str> = answered.iter().map(|s| s.id()).collect();
    if given != wanted {
        return Err(format!(
            "favour: one band per answered standing, in the order {}",
            wanted.join(", ")
        ));
    }
    (answered.into_iter().zip(rows))
        .map(|(standing, r)| {
            if r.answers == 0 && !r.all {
                return Err(format!("favour `{}`: `answers` is 1 or more", r.standing));
            }
            Ok(Favour {
                standing,
                uses: r.uses,
                answers: r.answers,
                all: r.all,
                title: r.title,
                description: r.description,
            })
        })
        .collect()
}

impl super::table::Rules for PrayerRules {
    const PATH: &'static str = "data/prayer.toml";
    type File = PrayerFile;

    fn resolve(parsed: PrayerFile, content: &super::Content) -> Result<Self, String> {
        let decay: Duration = parsed.decay.parse()?;
        if parsed.price.percent > 100 {
            return Err("`price.percent` is 0 to 100".into());
        }
        if !(1..=100).contains(&parsed.place.own) {
            return Err("`place.own` is a percent of the price, 1 to 100".into());
        }
        if parsed.wrath.moderate >= parsed.wrath.great {
            return Err("`wrath.moderate` is below `wrath.great`".into());
        }
        let rite = parsed.rite.resolve(content)?;
        let mut release = Vec::new();
        for status in parsed.release.iter().map(|s| s.id()) {
            let id = &content.status(status).id;
            let held = content.disease_status() == Some(status)
                || (content.resources().iter()).any(|r| r.status == Some(status));
            if held {
                return Err(format!(
                    "release: `{id}` lasts while a disease or a resource does"
                ));
            }
            release.push(status);
        }
        let mut uses: Vec<UseDef> = Vec::new();
        for u in parsed.uses {
            let id = (PrayerUse::from_id(&u.id))
                .ok_or_else(|| format!("use: unknown use `{}`", u.id))?;
            if uses.iter().any(|d| d.id == id) {
                return Err(format!("use: `{}` twice", u.id));
            }
            uses.push(UseDef {
                id,
                words: Faced {
                    holy: u.holy,
                    dark: u.dark,
                    alien: u.alien,
                },
            });
        }
        let favour = parse_favour(parsed.favour)?;
        Ok(Self {
            strain: parsed.strain,
            decay,
            patience: parsed.patience,
            heresy_strain: parsed.heresy_strain,
            price: parsed.price,
            place: parsed.place,
            wrath: parsed.wrath,
            release,
            holy_words: parsed.words.holy,
            dark_words: parsed.words.dark,
            alien_words: parsed.words.alien,
            favour,
            rite,
            uses,
        })
    }
}

/// Checks the divine wrath table (after the outcome tables): it is there, and it
/// is banes alone, every tier with one, none that touches a place (no `explode`, no `becomes`:
/// it lands where the player stands, altar or not) and never spent (`exhaust = 0`).
pub(super) fn check_wrath(content: &Content) -> Result<(), ContentError> {
    let path = format!("data/outcomes/{DIVINE_WRATH}.toml");
    let err = |m: &str| ContentError::new(&path, m.to_string());
    let table =
        (content.divine_wrath()).ok_or_else(|| err("the prayer's wrath needs this table"))?;
    check_wrath_table(table).map_err(|m| err(&m))
}

fn check_wrath_table(table: &OutcomeTable) -> Result<(), String> {
    if table.exhaust != 0 {
        return Err("`exhaust` is 0: wrath spends nothing".into());
    }
    if let Some(o) = table.outcomes.iter().find(|o| o.kind != OutcomeKind::Bane) {
        return Err(format!("outcome `{}`: wrath is banes alone", o.id));
    }
    let touches = |o: &&super::OutcomeDef| o.effect.explode.is_some() || o.effect.becomes.is_some();
    if let Some(o) = table.outcomes.iter().find(touches) {
        return Err(format!(
            "outcome `{}`: wrath touches no place (no `explode`, no `becomes`)",
            o.id
        ));
    }
    for tier in OutcomeTier::ALL {
        if !table
            .outcomes
            .iter()
            .any(|o| o.tier == tier && o.weight > 0)
        {
            return Err(format!("tier `{}` has no outcome", tier.id()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::TerrainId;
    use crate::content::table::tests::refused_rules;
    use crate::test_support::{builtin, refused, scene};

    #[test]
    fn a_standing_holds_its_bands_uses_and_every_lower_bands() {
        use PrayerUse::{Curse, Hunger, Mana, Poison, Wounds};
        let mut rules = builtin().prayer().clone();
        let bands = [
            vec![Wounds],
            vec![Hunger, Poison],
            vec![Curse],
            vec![Mana],
            vec![],
        ];
        for (band, uses) in rules.favour.iter_mut().zip(bands) {
            band.uses = uses;
        }
        let held = |standing| {
            let held = rules.held(standing).expect("held");
            (held.band, held.uses.into_iter().collect::<Vec<_>>())
        };
        assert_eq!(held(Standing::Heard), (Standing::Heard, vec![Wounds]));
        // In the order of `PrayerUse`, the first the most pressing, not of the bands.
        let favoured = vec![Poison, Wounds, Hunger];
        assert_eq!(held(Standing::Favoured), (Standing::Favoured, favoured));
        let blessed = vec![Poison, Wounds, Hunger, Curse];
        assert_eq!(held(Standing::Blessed), (Standing::Blessed, blessed));
        // The silent standings are judged and named as the lowest band.
        assert_eq!(held(Standing::Shunned), (Standing::Heard, vec![Wounds]));
    }

    #[test]
    fn the_price_is_the_least_or_the_percent_whichever_is_more() {
        let price = Price {
            least: 50,
            percent: 5,
        };
        assert_eq!(
            [0, 999, 1000, 1019, 1020, 5000].map(|p| price.at(p)),
            [50, 50, 50, 50, 51, 250]
        );
    }

    #[test]
    fn the_strain_after_the_prayer_picks_the_tier() {
        use OutcomeTier::{Great, Minor, Moderate};
        let tiers = WrathTiers {
            moderate: 401,
            great: 601,
        };
        assert_eq!(
            [0, 400, 401, 600, 601, 2000].map(|s| tiers.tier(s)),
            [Minor, Minor, Moderate, Moderate, Great, Great]
        );
    }

    #[test]
    fn a_bad_file_is_refused() {
        let order = "one band per answered standing, in the order";
        let ground = "is not unholy or cannot cover a level";
        refused_rules::<PrayerRules>(&[
            ("decay = \"5m\"", "decay = \"soon\"", "bad duration `soon`"),
            ("\"ill_wished\",", "\"raging\",", "`raging` lasts while"),
            ("\"ill_wished\",", "\"no_such_status\",", "unknown status"),
            ("id = \"mana\"", "id = \"wounds\"", "use: `wounds` twice"),
            ("id = \"mana\"", "id = \"glory\"", "unknown use `glory`"),
            (
                "uses = [\"wounds\"]",
                "uses = [\"glory\"]",
                "unknown variant `glory`",
            ),
            ("standing = \"favoured\"", "standing = \"heard\"", order),
            ("standing = \"chosen\"", "standing = \"unheard\"", order),
            ("answers = 2", "answers = 0", "favour `exalted`: `answers`"),
            ("percent = 5", "percent = 101", "`price.percent`"),
            ("own = 50", "own = 0", "`place.own`"),
            ("moderate = 401", "moderate = 601", "`wrath.moderate`"),
            (
                "ground = \"cursed\"",
                "ground = \"nowhere\"",
                "unknown effect `nowhere`",
            ),
            ("ground = \"cursed\"", "ground = \"sanctuary\"", ground),
            ("ground = \"cursed\"", "ground = \"teeming\"", ground),
            ("reach = 4", "reach = 0", "`rite.reach`"),
        ]);
    }

    #[test]
    fn a_wrath_table_that_spends_or_touches_a_place_is_refused() {
        let content = builtin();
        let shipped = content.divine_wrath().expect("the wrath table");
        assert_eq!(check_wrath_table(shipped), Ok(()));
        let explode = (content.outcomes().iter())
            .flat_map(|t| t.outcomes.iter())
            .find_map(|o| o.effect.explode.clone());
        let refuses = |edit: &dyn Fn(&mut OutcomeTable), message: &str| {
            let mut table = shipped.clone();
            edit(&mut table);
            let said = check_wrath_table(&table).expect_err(message);
            assert!(said.contains(message), "{said}");
        };
        refuses(&|t| t.exhaust = 50, "wrath spends nothing");
        refuses(
            &|t| t.outcomes[0].kind = OutcomeKind::Boon,
            "wrath is banes alone",
        );
        let place = "wrath touches no place";
        refuses(
            &|t| t.outcomes[0].effect.becomes = Some(TerrainId(0)),
            place,
        );
        refuses(&|t| t.outcomes[0].effect.explode = explode.clone(), place);
        let great = |t: &mut OutcomeTable| {
            let of_tier = (t.outcomes.iter_mut()).filter(|o| o.tier == OutcomeTier::Great);
            of_tier.for_each(|o| o.weight = 0);
        };
        refuses(&great, "tier `great` has no outcome");
    }

    #[test]
    fn the_load_checks_the_wrath_table_and_needs_it() {
        let path = format!("data/outcomes/{DIVINE_WRATH}.toml");
        refused(&[(
            &path,
            "exhaust = 0",
            "exhaust = 50\nspent = \"floor\"",
            "wrath spends nothing",
        )]);
        let said = scene("").without(&path).refusal();
        assert!(
            said.contains("the prayer's wrath needs this table"),
            "{said}"
        );
    }
}
