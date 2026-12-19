//! Combat stances (`assets/data/stances.toml`): how the player holds
//! themselves in a fight, as in ADOM. A stance trades to-hit and damage against Defence, and the
//! coward's trades speed for flight. Every number is data, tuned by playtesting, and none is
//! shown to the player: only the stance's name is.
//!
//! The file has at most one entry for each of the five fixed stances; a fixed stance it leaves
//! out (and every one without the file) is plain (no effect at all). The frenzy is never chosen:
//! only one's own rage (the Rage ability) puts them in it, and its end puts them in the aggressive
//! stance (`world/combat/frenzy.rs`). Every other row is a **martial stance**
//! ([`CombatStance::Martial`], #3012), its id and name the row's: a talent's `stance` effect makes
//! it known (`world/combat/martial_stance.rs`).

use super::ContentError;
use crate::combat::{Category, Profile};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A combat stance. The player chooses one of [`CombatStance::CHOSEN`] (`+` and `-`) or a
/// martial stance they know; one raging with their own Rage is [`CombatStance::Frenzy`], which
/// nothing else gives; creatures stay [`CombatStance::Neutral`].
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CombatStance {
    Aggressive,
    #[default]
    Neutral,
    Defensive,
    Coward,
    /// One's own rage's, and only that (`world/combat/frenzy.rs`).
    Frenzy,
    /// A martial stance: the `n`th row of `data/stances.toml` beyond the five fixed ids, in file
    /// order. Its id and name are the content's ([`Stances::id`]).
    Martial(u16),
}

impl CombatStance {
    /// Every stance, from the most defensive to the most aggressive.
    pub const ALL: [CombatStance; 5] = [
        CombatStance::Coward,
        CombatStance::Defensive,
        CombatStance::Neutral,
        CombatStance::Aggressive,
        CombatStance::Frenzy,
    ];

    /// The stances the player may choose (`+` and `-` step through them), from the most
    /// defensive to the most aggressive: every one but the frenzy.
    pub const CHOSEN: [CombatStance; 4] = [
        CombatStance::Coward,
        CombatStance::Defensive,
        CombatStance::Neutral,
        CombatStance::Aggressive,
    ];

    /// The id of a fixed stance (`aggressive`); a martial stance's is its row's ([`Stances::id`]).
    const fn fixed_id(self) -> Option<&'static str> {
        match self {
            CombatStance::Aggressive => Some("aggressive"),
            CombatStance::Neutral => Some("neutral"),
            CombatStance::Defensive => Some("defensive"),
            CombatStance::Coward => Some("coward"),
            CombatStance::Frenzy => Some("frenzy"),
            CombatStance::Martial(_) => None,
        }
    }

    /// Its place in [`Stances`]: the fixed ones in [`CombatStance::ALL`] order, then the martial.
    fn index(self) -> usize {
        match self {
            CombatStance::Martial(n) => Self::ALL.len() + usize::from(n),
            fixed => Self::ALL.iter().position(|&s| s == fixed).unwrap_or(2),
        }
    }

    /// One step more aggressive among the chosen stances (Coward, Defensive, Neutral,
    /// Aggressive), from a martial stance as from Neutral; Aggressive stays, and so does Frenzy
    /// (rage holds it there).
    pub fn more_aggressive(self) -> Self {
        match Self::CHOSEN.iter().position(|&s| s == self.stepped()) {
            Some(i) => Self::CHOSEN[(i + 1).min(Self::CHOSEN.len() - 1)],
            None => self,
        }
    }

    /// One step more defensive, from a martial stance as from Neutral; Coward stays, and so does
    /// Frenzy.
    pub fn more_defensive(self) -> Self {
        match Self::CHOSEN.iter().position(|&s| s == self.stepped()) {
            Some(i) => Self::CHOSEN[i.saturating_sub(1)],
            None => self,
        }
    }

    /// The chosen stance `+` and `-` step from, and the craving's floor ranks it as: Neutral for
    /// a martial stance.
    pub(crate) fn stepped(self) -> Self {
        match self {
            CombatStance::Martial(_) => CombatStance::Neutral,
            other => other,
        }
    }

    /// The line said as the player takes it: "You take an aggressive stance.", and for a
    /// martial stance "You take the wind stance."
    pub fn taken(self, content: &super::Content) -> crate::lang::Msg {
        use crate::lang::Msg;
        use crate::msg;
        match self {
            CombatStance::Aggressive => msg::world::TAKE_STANCE_AGGRESSIVE.into(),
            CombatStance::Neutral => msg::world::TAKE_STANCE_NEUTRAL.into(),
            CombatStance::Defensive => msg::world::TAKE_STANCE_DEFENSIVE.into(),
            CombatStance::Coward => msg::world::TAKE_STANCE_COWARD.into(),
            CombatStance::Frenzy => msg::world::TAKE_STANCE_FRENZY.into(),
            CombatStance::Martial(_) => Msg::new(msg::world::TAKE_STANCE_MARTIAL)
                .role("stance", content.stance_phrase(self)),
        }
    }

    pub fn is_neutral(&self) -> bool {
        *self == CombatStance::Neutral
    }
}

/// A fixed stance by its id; a martial stance, which has none without the content, as
/// `martial#<n>` (developer text: the content's is [`Stances::id`]).
impl fmt::Display for CombatStance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.fixed_id(), self) {
            (Some(id), _) => f.write_str(id),
            (None, CombatStance::Martial(n)) => write!(f, "martial#{n}"),
            (None, _) => Ok(()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StanceFile {
    stance: Vec<StanceDef>,
}

/// What a stance does, in the file's own fields.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StanceDef {
    /// One of the five fixed ids, or a martial stance's own.
    pub id: String,
    /// Its name, as the status bar and the wiki show it ("Aggressive").
    pub name: String,
    /// Added to the to-hit of the stanced actor's attacks.
    #[serde(default)]
    pub to_hit: i32,
    /// Added to every roll of the damage of its attacks.
    #[serde(default)]
    pub damage: i32,
    /// Added to its Defence in the Dodge category (bonuses stack there; may be negative).
    #[serde(default)]
    pub dodge: i32,
    /// Added to its Defence in the Parry category (only the highest bonus of the category counts,
    /// so it matters when it beats the weapon's own parry).
    #[serde(default)]
    pub parry: i32,
    /// What its attacks (melee, shots, throws) cost, in percent.
    #[serde(default = "super::de::n_u32::<100>")]
    pub attack_cost: u32,
    /// What a step costs while fleeing (stepping away from adjacent hostiles), in percent.
    #[serde(default = "super::de::n_u32::<100>")]
    pub flee_cost: u32,
    /// How loud a step is while fleeing, in percent.
    #[serde(default = "super::de::n_u32::<100>")]
    pub flee_noise: u32,
    /// Weapon skill marks count this much (percent; `World::practise_at`).
    #[serde(default = "super::de::n_u32::<100>")]
    pub weapon_mark: u32,
    /// The chance of a gatekeeper's blow by chance (the Gatekeeper gift) counts this much
    /// (percent), at most always (`world/combat/free_blow.rs::gatekeeper_odds`).
    #[serde(default = "super::de::n_u32::<100>")]
    pub gatekeeper: u32,
    /// Taken off a miscast's total on the miscast table (`world/magic/miscast.rs`): a calm stance
    /// softens a miscast, a wild one worsens it.
    #[serde(default)]
    pub miscast: i32,
    /// Protection each turn in place adds while it is held, planted as by a Plant power
    /// (`world/combat/plant.rs`): standing fast once planted. 0: none.
    #[serde(default)]
    pub plant: u8,
}

impl StanceDef {
    /// A stance with no effect.
    pub fn plain(stance: CombatStance) -> Self {
        let id = stance.to_string();
        let mut name = id.clone();
        name[..1].make_ascii_uppercase();
        Self {
            id,
            name,
            to_hit: 0,
            damage: 0,
            dodge: 0,
            parry: 0,
            attack_cost: 100,
            flee_cost: 100,
            flee_noise: 100,
            weapon_mark: 100,
            gatekeeper: 100,
            miscast: 0,
            plant: 0,
        }
    }

    /// `profile` with the stance's to-hit and damage.
    pub fn apply(&self, profile: Profile) -> Profile {
        Profile {
            to_hit: profile.to_hit + self.to_hit,
            bonus: profile.bonus + self.damage,
            ..profile
        }
    }

    /// The Defence bonuses it adds (none that are zero).
    pub fn defence(&self) -> impl Iterator<Item = (Category, i32)> {
        [(Category::Dodge, self.dodge), (Category::Parry, self.parry)]
            .into_iter()
            .filter(|&(_, bonus)| bonus != 0)
    }

    /// `marks` weapon skill marks as this stance counts them, rounded to the nearest (a hit's 3
    /// marks are 4 at ×1.25; truncated, the few marks a blow earns would never move).
    pub fn marks(&self, marks: u32) -> u32 {
        let scaled = (u64::from(marks) * u64::from(self.weapon_mark) + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }
}

/// `value` scaled by `percent`, at least 1.
pub fn percent_of(value: i64, percent: u32) -> i64 {
    (value * i64::from(percent) / 100).max(1)
}

/// The stances, indexed by [`CombatStance`]: the five fixed ones in [`CombatStance::ALL`]
/// order, then the martial stances in file order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stances(Vec<StanceDef>);

impl Default for Stances {
    fn default() -> Self {
        Self(CombatStance::ALL.map(StanceDef::plain).to_vec())
    }
}

impl Stances {
    /// The definition of `stance` (Neutral's for a martial stance the content has not: a save
    /// of other content, which its fingerprint refuses).
    pub fn get(&self, stance: CombatStance) -> &StanceDef {
        let neutral = CombatStance::Neutral.index();
        (self.0.get(stance.index())).unwrap_or(&self.0[neutral])
    }

    /// The id of `stance`: `aggressive`, or a martial stance's row's.
    pub fn id(&self, stance: CombatStance) -> &str {
        &self.get(stance).id
    }

    /// The stance with id `id`, fixed or martial.
    pub fn find(&self, id: &str) -> Option<CombatStance> {
        let at = self.0.iter().position(|s| s.id == id)?;
        Some(match CombatStance::ALL.get(at) {
            Some(&fixed) => fixed,
            None => CombatStance::Martial(u16::try_from(at - CombatStance::ALL.len()).ok()?),
        })
    }

    /// Every stance, in [`CombatStance::ALL`] order, then the martial ones.
    pub fn all(&self) -> &[StanceDef] {
        &self.0
    }

    /// Parses `data/stances.toml`: at most one entry for each id; a fixed one left out is plain,
    /// and a row of any other id is a martial stance.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: StanceFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mut stances = Self::default();
        let mut seen: Vec<String> = Vec::new();
        for def in parsed.stance {
            let id = def.id.clone();
            if seen.contains(&id) {
                return Err(err(format!("duplicate stance `{id}`")));
            }
            let plain = !id.is_empty()
                && (id.chars()).all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if !plain {
                return Err(err(format!(
                    "stance id `{id}` is not lower case letters, digits, and `_`"
                )));
            }
            seen.push(id.clone());
            match CombatStance::ALL
                .iter()
                .find(|s| s.fixed_id() == Some(id.as_str()))
            {
                Some(fixed) => stances.0[fixed.index()] = def,
                None => stances.0.push(def),
            }
        }
        Ok(stances)
    }
}

impl super::RulesFile for Stances {
    const PATH: &'static str = "data/stances.toml";

    fn parse(path: &str, text: &str, _: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

/// Refuses a stance style (`data/weapon_skills.toml`, #3014) whose `stance` names no martial
/// stance of `stances`: the stance a style is fought in is one a talent teaches.
pub(super) fn check_styles(
    stances: &Stances,
    skills: &super::WeaponSkillTable,
) -> Result<(), ContentError> {
    for (_, def, style) in skills.styles() {
        let Some(stance) = &style.stance else {
            continue;
        };
        if !matches!(stances.find(stance), Some(CombatStance::Martial(_))) {
            return Err(ContentError::new(
                "data/weapon_skills.toml",
                format!("style `{}`: no martial stance `{stance}`", def.id),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEUTRAL: &str = "[[stance]]\nid = \"neutral\"\nname = \"Neutral\"\n";

    fn all() -> String {
        let rest = ["aggressive", "defensive", "coward", "frenzy"]
            .map(|id| format!("[[stance]]\nid = \"{id}\"\nname = \"{id}\"\nto_hit = 1\n"));
        format!("{NEUTRAL}{}", rest.join(""))
    }

    #[test]
    fn stances_parse_with_defaults() {
        let stances = Stances::parse("stances.toml", &all()).expect("valid");
        let neutral = stances.get(CombatStance::Neutral);
        assert_eq!(neutral, &StanceDef::plain(CombatStance::Neutral));
        let aggressive = stances.get(CombatStance::Aggressive);
        assert_eq!((aggressive.to_hit, aggressive.attack_cost), (1, 100));
    }

    #[test]
    fn bad_stances_are_refused() {
        for (text, why) in [
            (format!("{}{NEUTRAL}", all()), "duplicate stance `neutral`"),
            (
                all().replace("to_hit = 1", "speed = 3"),
                "unknown field `speed`",
            ),
            (
                all().replace("\"coward\"", "\"Sneak\""),
                "stance id `Sneak` is not lower case",
            ),
        ] {
            let e = Stances::parse("stances.toml", &text).unwrap_err();
            assert!(e.message.contains(why), "{why}: {}", e.message);
        }
    }

    #[test]
    fn stances_cycle_and_parse() {
        use CombatStance::*;
        let mut stance = Coward;
        let mut up = vec![stance];
        for _ in 0..4 {
            stance = stance.more_aggressive();
            up.push(stance);
        }
        assert_eq!(up, [Coward, Defensive, Neutral, Aggressive, Aggressive]);
        let mut down = vec![stance];
        for _ in 0..4 {
            stance = stance.more_defensive();
            down.push(stance);
        }
        assert_eq!(down, [Aggressive, Neutral, Defensive, Coward, Coward]);
        assert_eq!(Frenzy.more_aggressive(), Frenzy, "rage holds it");
        assert_eq!(Frenzy.more_defensive(), Frenzy);
        let stances = Stances::parse("stances.toml", &all()).expect("valid");
        assert_eq!(
            stances.find("frenzy"),
            Some(Frenzy),
            "found, for the world to refuse"
        );
        assert_eq!(stances.find("coward"), Some(Coward));
        assert_eq!(stances.find("brave"), None);
    }

    #[test]
    fn a_row_of_no_fixed_id_is_a_martial_stance() {
        let text = format!(
            "{}[[stance]]\nid = \"wind\"\nname = \"Wind stance\"\n",
            all()
        );
        let stances = Stances::parse("stances.toml", &text).expect("valid");
        let wind = stances.find("wind").expect("wind");
        assert_eq!(wind, CombatStance::Martial(0));
        assert_eq!(stances.id(wind), "wind");
        assert_eq!(stances.get(wind).name, "Wind stance");
    }
}
