//! The martial talents (#1495): the warrior's, berserker's, and ascetic's class actives
//! and what changes them: Rage, War cry, Charge, and the ascetic's strikes and steps. [`MartialEffect`] is the data (a talent's
//! `[[effect]]` of one of [`MartialEffect::KINDS`]), [`MartialMods`] the sum every rule reads
//! (`TalentMods::martial`). A new effect of the area is a variant here, its field and its arm in
//! [`MartialMods::add`] here, its wiki text in `xtask/src/wiki/talents/martial.rs`, and its one
//! read.

use crate::content::{Content, ResourceCost, ResourceId, StatusId};
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MartialEffect {
    /// The class active Rage: the player is granted `resource` (Rage) and
    /// suffers its status (Raging) while it lasts; no rage while that or the status it `follows`
    /// into lasts. It gives `stages` stages of the rage: Raging begins at as many degrees as its
    /// holder has stages from every source (`Actor::rage_stages`, `world/classes/rage.rs`).
    Rage { resource: String, stages: u16 },
    /// The fury unbidden (Kinbane's, the stages design §4.2): involuntary rage comes from a
    /// harm of a `big_share`th of the maximum hit points (when that is less than the rules'
    /// share), and its Willpower check is `difficulty` harder (`World::rage_provoked`).
    RageUnbidden { big_share: i32, difficulty: i32 },
    /// Blind fury (Kinbane's, the stages design §4.1; written `while = "raging"`): no action of
    /// its holder spares a friend, a neutral, or an ally (`World::may_strike`,
    /// `PerceptionView::may_strike`: every guard on whom an action may strike reads it).
    BlindFury,
    /// Trample (Kinbane's, the stages design §4.3–§4.6; written `while = "raging"`): when a melee
    /// blow of its holder kills the creature beside it, or drives it back, it steps into the cell
    /// left, `chance` percent a step (1 to 100), at most `steps` steps an attack (1 to 10); a
    /// cleave then turns from the step's way (`world/combat/trample.rs`).
    Trample { chance: u32, steps: u16 },
    /// The class active War cry: a roar as loud as a howl; every hostile that hears it, sees the
    /// player, and has vitals rolls Willpower against `difficulty` + the player's Strength
    /// modifier + their Intimidate; failed, it suffers `severity` degrees of `status` (one that
    /// `flees`; `world/classes/war_cry.rs`).
    WarCry {
        status: String,
        severity: u16,
        difficulty: i32,
    },
    /// While raging: the statuses named tick nothing, and a blow that would take the last hit
    /// point leaves it for `cost` of the rage, when that much is held (Unstoppable).
    Unstoppable { statuses: Vec<String>, cost: u16 },
    /// The class active Charge (the warrior's, `world/classes/charge.rs`): a rush along the line to a
    /// hostile the player sees, ending beside it with a blow, provoking no free blows on the
    /// way: it costs the talent's `resource` (Stamina) and `per_cell` times 1 for the first
    /// cell moved, 2 for the second, 3 for the third, and so on (#2108).
    Charge { per_cell: u16 },
    /// Charge also strikes every hostile beside a cell it passes, each once, a free blow (the
    /// warrior's Whirling charge, `world/classes/charge.rs`); the one charged at gets only its own.
    WhirlingCharge,
    /// The class active Quivering palm: an unarmed blow in a direction; a hit that wounds
    /// leaves the target `severity` degrees of `status` (what it costs is the talent's
    /// `resource`: stamina).
    QuiveringPalm { status: String, severity: u16 },
    /// The class active Roundhouse (the ascetic's, #1733): a kick at every hostile beside the
    /// player, clockwise from the north, for the time of one kick (what it costs is the
    /// talent's `resource`: stamina; `world/classes/ascetic.rs`).
    Roundhouse,
    /// The class active Stunning strike (the ascetic's, #848): an unarmed blow in a direction;
    /// a hit that wounds leaves the target `severity` degrees of `status` (Stunned; what it
    /// costs is the talent's `resource`: stamina). Quivering palm's blow with another status.
    StunningStrike { status: String, severity: u16 },
    /// The class active Step of the wind: a degree of `status` (Light-footed) on the player,
    /// taking no time (what it costs is the talent's `resource`: stamina; `world/classes/ascetic.rs`).
    WindStep { status: String },
    /// The class active Stillness (the ascetic's, on Still mind, #850): every status of
    /// `statuses` the player suffers ends at once, taking no time (what it costs is the talent's
    /// `resource`: stamina; `world/classes/ascetic.rs`). `name` is the abilities menu's, as the talent that
    /// carries it has a passive name of its own.
    Stillness { name: String, statuses: Vec<String> },
    /// Each second blow of its flurry spends `cost` of `resource`; holding less, it strikes
    /// none (Flurry, on stamina).
    FlurryCost { resource: String, cost: u16 },
    /// A missile (a shot, a throw, a trap's) that would hit it while its hands hold no weapon
    /// and no shield spends `cost` of `resource` by itself and misses; holding less, it hits
    /// (Diamond soul's catch, on stamina; `world/classes/ascetic.rs`).
    CatchMissiles { resource: String, cost: u16 },
}

impl MartialEffect {
    /// The `kind`s of the data that are effects of the area, one a variant (`TalentEffect`'s
    /// deserializer hands these to [`MartialEffect`]).
    pub const KINDS: [&'static str; 15] = [
        "blind_fury",
        "catch_missiles",
        "charge",
        "flurry_cost",
        "quivering_palm",
        "rage",
        "rage_unbidden",
        "roundhouse",
        "stillness",
        "stunning_strike",
        "trample",
        "unstoppable",
        "war_cry",
        "whirling_charge",
        "wind_step",
    ];
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MartialMods {
    /// The active Rage: the resource it grants (Rage, which brings the Raging status), if it
    /// has it.
    pub rage: Option<ResourceId>,
    /// The stages of the rage its talents give, summed (a worn Wakes power adds its own:
    /// `Actor::rage_stages`).
    pub rage_stages: u16,
    /// The fury unbidden, if held: involuntary rage's share and the check's added difficulty.
    pub rage_unbidden: Option<RageUnbidden>,
    /// Blind fury: every guard on whom an action may strike lets anyone through
    /// (`World::may_strike`).
    pub blind_fury: bool,
    /// Trample, if held: the chance of each step and the most steps an attack
    /// (`world/combat/trample.rs`).
    pub trample: Option<Trample>,
    /// The active War cry, if it has it.
    pub war_cry: Option<WarCry>,
    /// While raging, the statuses that tick nothing, and what of the rage holding on to the
    /// last hit point costs; `None` without Unstoppable.
    pub unstoppable: Option<Unstoppable>,
    /// The active Charge (`world/classes/charge.rs`): what the first cell moved costs on top of
    /// its talent's `resource` (the second twice that, the third three times, #2108), if it has
    /// it.
    pub charge: Option<u16>,
    /// Whirling charge: Charge strikes the hostiles beside its way (`world/classes/charge.rs`).
    pub whirling_charge: bool,
    /// The active Roundhouse, if it has it.
    pub roundhouse: bool,
    /// The active Stunning strike, if it has it.
    pub stunning_strike: Option<PalmBlow>,
    /// The active Quivering palm, if it has it.
    pub quivering_palm: Option<PalmBlow>,
    /// The active Step of the wind, if it has it: the status it gives (Light-footed).
    pub wind_step: Option<StatusId>,
    /// The active Stillness, if it has it: the statuses it ends.
    pub stillness: Option<Vec<StatusId>>,
    /// What each second blow of its flurry costs, if anything (Flurry, on stamina).
    pub flurry_cost: Option<ResourceCost>,
    /// What a missile caught costs, if it catches them (Diamond soul, on stamina; `world/classes/ascetic.rs`).
    pub catch_missiles: Option<ResourceCost>,
}

impl MartialMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: MartialEffect) {
        match effect {
            MartialEffect::Rage { resource, stages } => {
                self.rage = content.resource_id(&resource).or(self.rage);
                self.rage_stages += stages;
            }
            MartialEffect::RageUnbidden {
                big_share,
                difficulty,
            } => {
                let held = self.rage_unbidden.get_or_insert_with(RageUnbidden::default);
                held.big_share = held.big_share.max(big_share);
                held.difficulty += difficulty;
            }
            MartialEffect::BlindFury => self.blind_fury = true,
            MartialEffect::Trample { chance, steps } => {
                let held = self.trample.get_or_insert(Trample { chance, steps });
                held.chance = held.chance.max(chance);
                held.steps = held.steps.max(steps);
            }
            MartialEffect::WarCry {
                status,
                severity,
                difficulty,
            } => {
                if let Some(status) = content.status_id(&status) {
                    self.war_cry = Some(WarCry {
                        status,
                        severity,
                        difficulty,
                    });
                }
            }
            MartialEffect::Unstoppable { statuses, cost } => {
                let ids = statuses.iter().filter_map(|s| content.status_id(s));
                let held = self.unstoppable.get_or_insert_with(Unstoppable::default);
                held.numb.extend(ids);
                held.cost = held.cost.max(cost);
            }
            MartialEffect::WhirlingCharge => self.whirling_charge = true,
            MartialEffect::Charge { per_cell } => self.charge = Some(per_cell),
            MartialEffect::QuiveringPalm { status, severity } => {
                if let Some(status) = content.status_id(&status) {
                    self.quivering_palm = Some(PalmBlow { status, severity });
                }
            }
            MartialEffect::StunningStrike { status, severity } => {
                if let Some(status) = content.status_id(&status) {
                    self.stunning_strike = Some(PalmBlow { status, severity });
                }
            }
            MartialEffect::WindStep { status } => {
                self.wind_step = self.wind_step.or(content.status_id(&status));
            }
            MartialEffect::Stillness { statuses, .. } => {
                let ends = self.stillness.get_or_insert_with(Vec::new);
                for id in statuses.iter().filter_map(|s| content.status_id(s)) {
                    if !ends.contains(&id) {
                        ends.push(id);
                    }
                }
            }
            MartialEffect::Roundhouse => self.roundhouse = true,
            MartialEffect::FlurryCost { resource, cost } => {
                if let Some(resource) = content.resource_id(&resource) {
                    self.flurry_cost = Some(ResourceCost {
                        resource,
                        amount: cost,
                    });
                }
            }
            MartialEffect::CatchMissiles { resource, cost } => {
                if let Some(resource) = content.resource_id(&resource) {
                    self.catch_missiles = Some(ResourceCost {
                        resource,
                        amount: cost,
                    });
                }
            }
        }
    }

    /// The status the active Rage brings (Raging: its resource's `status`), if it has Rage.
    pub fn rage_status(&self, content: &Content) -> Option<StatusId> {
        content.resource(self.rage?).status
    }
}

/// The fury unbidden: involuntary rage comes from a harm of a `big_share`th of the maximum hit
/// points (the largest share held; the rules' own when that is larger), and its check is
/// `difficulty` harder (summed over the holders).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RageUnbidden {
    pub big_share: i32,
    pub difficulty: i32,
}

/// Trample: the chance, in percent, of each step, and the most steps one attack takes (the
/// largest held of each).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trample {
    pub chance: u32,
    pub steps: u16,
}

/// The active War cry: the status a roar leaves on the hostiles who
/// hear and see its holder and fail their check, its degrees, and the check's base difficulty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WarCry {
    pub status: StatusId,
    pub severity: u16,
    pub difficulty: i32,
}

/// A bare-handed blow that leaves a wounded foe `severity` degrees of `status`: the actives
/// Stunning strike and Quivering palm (`World::palm_blow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PalmBlow {
    pub status: StatusId,
    pub severity: u16,
}

/// Unstoppable: while raging, the statuses in `numb` tick nothing,
/// and a blow that would take the last hit point leaves it for `cost` of the rage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unstoppable {
    pub numb: Vec<StatusId>,
    pub cost: u16,
}
