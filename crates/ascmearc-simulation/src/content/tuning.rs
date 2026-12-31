//! The tuning numbers of rules that have no data file of their own
//! (`assets/data/rules/tuning.toml`):
//! check difficulties, ranges, reaches, to-hit penalties, chances, and floors a designer
//! would tune, one table per rule. The rules themselves live in `world/`, each reading its table
//! here; a rule with a data file of its own keeps its numbers there (`data/rules/swim.toml`,
//! `data/traps.toml`, ...).
//!
//! One table names a skill (`[merchants_eye]`): without it, no one has that use; and one a status
//! (`[teleport]`): without it, no one is anchored and a landing on someone harms neither.

use super::table::Ref;
use super::{BodyKind, SkillDef, StatusDef, StatusId};
use crate::skills::SkillId;
use serde::Deserialize;

/// The tuning numbers, one field per table of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    /// Wriggling past a creature in the way (`world/levels/wriggle.rs`).
    pub wriggle: Difficulty,
    /// A step onto slick ground (`world/magic/zone.rs`).
    pub slick: Difficulty,
    /// Keeping afloat after a plunge through the ice (`world/levels/ice.rs`).
    pub plunge: Difficulty,
    /// Throwing one's voice (`world/turn/voice.rs`).
    pub throw_voice: Range,
    /// The on-kill affixes (`world/items/siphon.rs`).
    pub siphon: Range,
    /// A Pit's mouth (`world/levels/pit.rs`).
    pub pit: PitRules,
    /// The quick leave (`world/levels/quick_leave.rs`).
    pub quick_leave: QuickLeave,
    /// A map step's time (`content/terrain.rs` `map_step`).
    pub map: MapRules,
    /// What stops a long action (`world/turn/rest.rs`).
    pub long_action: LongAction,
    /// Where a creature that comes may appear (`world/creatures/spawn.rs`).
    pub spawn: SpawnRules,
    /// The unseen (`world/creatures/unseen.rs`).
    pub unseen: UnseenRules,
    /// Natural Protection by body and level (`world/allies/companion.rs`).
    pub body: BodyRules,
    /// Averted eyes (`world/creatures/avert.rs`).
    pub averted: ToHit,
    /// A flurry's second blow (`world/combat/free_blow.rs`).
    pub flurry: ToHit,
    /// Holding on to a weapon a blow would knock away (`world/combat/knock_away.rs`).
    pub knock_away: KnockAway,
    /// A read's price under talents (`world/magic/read.rs`).
    pub read: ReadRules,
    /// A weapon active's time under talents (`world/combat/weapon_active.rs`).
    pub weapon_active: Floor,
    /// How often a creature uses an ability in place of an attack
    /// (`world/creatures/technique.rs`).
    pub creature_ability: Chance,
    /// How soon a creature chooses an area spell again (`world/creatures/creature_cast.rs`).
    pub creature_area_spell: Pace,
    /// A listen at a door (`world/skills/listen.rs`).
    pub listen: ListenRules,
    /// The chance a potion drunk is kept (`world/health/potion.rs`).
    pub potion_kept: PotionKept,
    /// The identification look, Merchant's eye (`world/classes/merchants_eye.rs`): read
    /// from the file's `[merchants_eye]` apart, its skill named; none without the table.
    #[serde(skip)]
    pub merchants_eye: Option<SkillBar>,
    /// Teleports (`world/magic/teleport.rs`): read from the file's `[teleport]` apart, its
    /// anchor status named; none without the table.
    #[serde(skip)]
    pub teleport: Option<TeleportRules>,
}

/// Teleports' rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TeleportRules {
    /// The status that holds its bearer where it stands: no teleport moves it.
    pub anchor: StatusId,
    /// What a landing on someone costs each of the two, in percent of its own maximum hit points,
    /// rounded up.
    pub collision_percent: u16,
}

/// [`TeleportRules`] as the file writes them, the status by id.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TeleportFile {
    anchor: Ref<StatusDef>,
    collision_percent: u16,
}

/// A skill's use had from a value of it on (the identification look).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkillBar {
    /// The skill whose use it is (Appraise).
    pub skill: SkillId,
    /// The least value of it, what lifts it counted.
    pub from: u16,
}

/// A [`SkillBar`] as the file writes it, the skill by id.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillBarFile {
    skill: Ref<SkillDef>,
    from: u16,
}

/// A check's difficulty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difficulty {
    /// What the check is against (a creature's in the way adds its Willpower modifier).
    pub difficulty: i32,
}

/// How far an aimed thing reaches, in cells (a disc, as ranges are: Euclidean).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub range: i32,
}

/// A Pit's mouth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PitRules {
    /// How far from the caster the mouth may open, in cells (Chebyshev).
    pub mouth_reach: i32,
}

/// The quick leave.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuickLeave {
    /// How near (Chebyshev) an unseen hostile creature stops it.
    pub reach: i32,
}

/// A map step's time against the walk's (docs/design/continuous-world.md §9.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapRules {
    /// A map step takes walking its square on the walk times this percent: never quicker.
    pub percent: u16,
}

/// What stops a long action (a rest, a run, a dig).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LongAction {
    /// How near (Chebyshev) a hostile creature in view must come.
    pub stop_within: i32,
    /// The share of the player's hit points, in percent, under which exploring stops.
    pub hurt: i32,
    /// The most mutters one rest logs.
    pub mutters: u32,
}

/// Where a creature that comes may appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnRules {
    /// The fewest cells (Chebyshev) between it and the player.
    pub away: i32,
}

/// The unseen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnseenRules {
    /// What a blow at a creature the player does not see adds to its to-hit.
    pub to_hit: i32,
    /// How near (Chebyshev) an unseen shadowy creature comes before the player feels a draught.
    pub draught: i32,
}

/// Natural Protection by body and level: a body of each kind at level L has
/// (L − `from`) ÷ `every` + `plus`, at least 0; a body of none has none ([`BodyKind`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRules {
    pub hide: BodyRule,
    pub bony: BodyRule,
    pub armoured: BodyRule,
}

/// One body's Protection by level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyRule {
    /// The level it is counted from.
    pub from: i32,
    /// Levels a point of Protection.
    pub every: i32,
    /// What it adds besides.
    pub plus: i32,
}

impl BodyRules {
    /// The Protection of a body of `kind` at `level`.
    pub fn protection(&self, kind: BodyKind, level: u8) -> i32 {
        let rule = match kind {
            BodyKind::None => return 0,
            BodyKind::Hide => self.hide,
            BodyKind::Bony => self.bony,
            BodyKind::Armoured => self.armoured,
        };
        ((i32::from(level) - rule.from).div_euclid(rule.every) + rule.plus).max(0)
    }
}

/// A to-hit penalty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToHit {
    pub to_hit: i32,
}

/// What a grip adds to holding on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnockAway {
    /// Both hands on the hilt.
    pub two_handed: i32,
    /// A shield on the other arm to turn the blow.
    pub shield: i32,
    /// The value in the weapon's skill (and the one-weapon style's) that adds one to the hold.
    pub skill_per: i32,
}

/// Reading a scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadRules {
    /// The least talents may cut a read's price to, in percent.
    pub least_percent: i32,
    /// The results a scroll that rolls an item's magic shows (`world/magic/rework.rs`).
    pub reworks_shown: u8,
}

/// The least a price may be cut to, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Floor {
    pub least_percent: i32,
}

/// A chance, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chance {
    pub percent: u32,
}

/// How long until something is chosen again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pace {
    pub seconds: u32,
}

/// A listen at a door.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListenRules {
    /// What it adds to the hearing check for a sound that comes by the door.
    pub keener: u16,
}

/// The chance a potion drunk is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PotionKept {
    /// The most the worn items raise it to with a talent's, in percent (a talent's own chance
    /// above it stands).
    pub most: u8,
}

/// The widest a range, reach, or distance of the file may be, in cells.
const MOST_CELLS: i32 = 40;

impl super::table::Rules for Tuning {
    const PATH: &'static str = "data/rules/tuning.toml";
    type File = toml::Table;

    fn resolve(mut table: toml::Table, _: &super::Content) -> Result<Self, String> {
        let look: Option<SkillBarFile> = (table.remove("merchants_eye"))
            .map(|look| look.try_into())
            .transpose()
            .map_err(|e| format!("`merchants_eye`: {e}"))?;
        let teleport: Option<TeleportFile> = (table.remove("teleport"))
            .map(|t| t.try_into())
            .transpose()
            .map_err(|e| format!("`teleport`: {e}"))?;
        let mut t: Tuning = table.try_into().map_err(|e| e.to_string())?;
        let within = |name: &str, v: i32, lo: i32, hi: i32| {
            if (lo..=hi).contains(&v) {
                Ok(())
            } else {
                Err(format!("`{name}` must be {lo} to {hi}, not {v}"))
            }
        };
        if let Some(look) = &look {
            let skill = look.skill.id();
            within("merchants_eye.from", i32::from(look.from), 1, 200)?;
            t.merchants_eye = Some(SkillBar {
                skill,
                from: look.from,
            });
        }
        if let Some(f) = &teleport {
            let anchor = f.anchor.id();
            within(
                "teleport.collision_percent",
                i32::from(f.collision_percent),
                0,
                100,
            )?;
            t.teleport = Some(TeleportRules {
                anchor,
                collision_percent: f.collision_percent,
            });
        }
        for (name, d) in [
            ("wriggle.difficulty", t.wriggle),
            ("slick.difficulty", t.slick),
            ("plunge.difficulty", t.plunge),
        ] {
            within(name, d.difficulty, 0, 40)?;
        }
        within("throw_voice.range", t.throw_voice.range, 1, MOST_CELLS)?;
        within("siphon.range", t.siphon.range, 1, MOST_CELLS)?;
        within("pit.mouth_reach", t.pit.mouth_reach, 1, MOST_CELLS)?;
        within("quick_leave.reach", t.quick_leave.reach, 0, MOST_CELLS)?;
        within("map.percent", i32::from(t.map.percent), 100, 1000)?;
        within(
            "long_action.stop_within",
            t.long_action.stop_within,
            0,
            MOST_CELLS,
        )?;
        within("long_action.hurt", t.long_action.hurt, 0, 100)?;
        within("long_action.mutters", t.long_action.mutters as i32, 0, 20)?;
        within("spawn.away", t.spawn.away, 0, MOST_CELLS)?;
        within("unseen.draught", t.unseen.draught, 0, MOST_CELLS)?;
        for (name, b) in [
            ("body.hide", t.body.hide),
            ("body.bony", t.body.bony),
            ("body.armoured", t.body.armoured),
        ] {
            within(&format!("{name}.from"), b.from, 0, 100)?;
            within(&format!("{name}.every"), b.every, 1, 100)?;
            within(&format!("{name}.plus"), b.plus, 0, 20)?;
        }
        for (name, v) in [
            ("unseen.to_hit", t.unseen.to_hit),
            ("averted.to_hit", t.averted.to_hit),
            ("flurry.to_hit", t.flurry.to_hit),
        ] {
            within(name, v, -20, 0)?;
        }
        within("knock_away.two_handed", t.knock_away.two_handed, 0, 20)?;
        within("knock_away.shield", t.knock_away.shield, 0, 20)?;
        within("knock_away.skill_per", t.knock_away.skill_per, 1, 100)?;
        within("read.least_percent", t.read.least_percent, 1, 100)?;
        within("read.reworks_shown", i32::from(t.read.reworks_shown), 1, 9)?;
        let floor = t.weapon_active.least_percent;
        within("weapon_active.least_percent", floor, 1, 100)?;
        let chance = t.creature_ability.percent;
        within("creature_ability.percent", chance as i32, 0, 100)?;
        let pace = t.creature_area_spell.seconds;
        within("creature_area_spell.seconds", pace as i32, 0, 600)?;
        within("listen.keener", i32::from(t.listen.keener), 0, 20)?;
        within("potion_kept.most", i32::from(t.potion_kept.most), 0, 100)?;
        Ok(t)
    }
}

#[cfg(test)]
mod tests {
    use super::Tuning;
    use crate::content::table::tests::refused_rules;

    #[test]
    fn a_number_out_of_bounds_is_refused() {
        refused_rules::<Tuning>(&[
            ("range = 6", "range = 0", "throw_voice.range"),
            ("to_hit = -2", "to_hit = 3", "flurry.to_hit"),
            ("from = 50", "from = 0", "merchants_eye.from"),
            (
                "anchor = \"anchored\"",
                "anchor = \"nowhere\"",
                "unknown status `nowhere`",
            ),
            (
                "skill = \"appraise\"",
                "skill = \"haggling\"",
                "unknown skill `haggling`",
            ),
            (
                "least_percent = 25",
                "least_percent = 0",
                "read.least_percent",
            ),
            (
                "reworks_shown = 3",
                "reworks_shown = 0",
                "read.reworks_shown",
            ),
            (
                "reworks_shown = 3",
                "reworks_shown = 10",
                "read.reworks_shown",
            ),
        ]);
    }
}
