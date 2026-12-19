//! Creature definitions (`assets/data/creatures/`, one file per creature; docs/dev/content.md).

use super::DamageTypeId;
use super::anim::GlyphAnim;
use super::animated::AnimatedDef;
use super::aura::{Aura, AuraSpec, Cry, CrySpec};
use super::breath::{Breath, BreathSpec};
use super::burst::{BurstSpec, CreatureBurst};
use super::disease::DiseaseId;
use super::faction::FactionId;
use super::gaze::{Gaze, GazeSpec};
use super::gear::{Gear, GearLineSpec, GearSpec};
use super::level::OneOrMany;
use super::light::LightId;
use super::particles::Placement;
use super::spin::{Spins, SpinsSpec};
use super::split::{DiesInto, DiesIntoSpec, Splits, SplitsSpec};
use super::status::{OnHit, OnHitSpec, StatusId};
use super::summon::{Summon, SummonSpec};
use super::theft::{Blinks, BlinksSpec, Steals, StealsSpec};
use super::throw::{Throw, ThrowSpec};
use crate::alignment::Alignment;
use crate::color::Rgb;
use crate::combat::{Attack, DEFAULT_CRIT, DEFAULT_THREAT};
use crate::damage::Kinds;
use crate::dice::Dice;
use crate::skills::Skills;
use crate::stats::{Stat, Stats};
use crate::weapon_skills::WeaponSkills;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The speed of a normal creature, and of the player.
pub const NORMAL_SPEED: u32 = 1000;

/// The English of a creature's name as the player hears it (`is_proper`, `the`, `possessive`)
/// lives in `ascmearc_lang::en` (`docs/dev/localization.md`); re-exported here so every caller
/// keeps its path.
pub use ascmearc_lang::en::{is_proper, possessive, the};

/// [`the`] at the start of a sentence: "The kobold", "Black Wystan".
pub fn the_start(name: &str) -> String {
    if is_proper(name) {
        name.to_string()
    } else {
        format!("The {name}")
    }
}

/// How far a creature sees unless its type says otherwise, in cells.
pub const DEFAULT_SIGHT: i32 = 10;

fn normal_speed() -> u32 {
    NORMAL_SPEED
}

fn full_percent() -> u32 {
    100
}

fn full_regen() -> u16 {
    100
}

/// A creature's harm to gear (`corrodes = { chance = 25, what = "armour", kind = "acid" }`,
/// `world/combat/corrode.rs`): the chance in percent (1 to 100) that a blow damages gear, whose,
/// and by what kind of item damage (acid, rust, or fire; the material's `resists` of that kind
/// withstands it, `world/combat/item_damage.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corrodes {
    pub chance: u8,
    pub what: CorrodesWhat,
    pub kind: super::ItemHarm,
}

/// A creature's disarming blow (`disarms = { chance = 15, difficulty = 18 }`; #1166,
/// `world/combat/knock_away.rs`): the chance in percent (1 to 100) that a melee hit of its on the player
/// tries to knock the weapon from their main hand, and the difficulty of the Dexterity check
/// that keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disarms {
    pub chance: u8,
    pub difficulty: i32,
}

/// Whose gear a creature's acid eats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorrodesWhat {
    /// A hit of its that lands eats at a piece the target wears (its filth, the hezrou's).
    Armour,
    /// A blow that strikes it eats at the weapon that struck (its acid blood, the ember
    /// beetle's).
    Weapon,
    /// Both ways, each at the chance (the rust monster's feelers, #1138).
    Both,
}

impl CorrodesWhat {
    /// Whether acid of this kind eats at gear of kind `what` (`Armour` or `Weapon`).
    pub fn eats(self, what: CorrodesWhat) -> bool {
        self == what || self == CorrodesWhat::Both
    }
}

fn first_level() -> u8 {
    1
}

fn default_sight() -> i32 {
    DEFAULT_SIGHT
}

fn normal_vision() -> String {
    "normal".into()
}

fn yes() -> bool {
    true
}

/// Index of a creature definition in [`super::Content::creatures`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CreatureId(pub u16);

/// How a creature fights: up close, shooting with the missile
/// weapon it has ready, casting the spells of its list (`world/creatures/creature_cast.rs`), or
/// breathing its element when its breath is ready and fighting up close while it is not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Combat {
    /// Closes in and attacks from an adjacent cell.
    #[default]
    Melee,
    /// Shoots from up to its `range` away, with a clear line of fire.
    Ranged,
    /// Casts the spells of its `spells` list from up to its `range` away, with a clear line of
    /// fire, while it has the mana; else fights as a melee creature.
    Caster,
    /// Breathes its `[creature.breath]` at a hostile within the cone's reach whenever it is
    /// ready (`world/creatures/breath.rs`), else closes in and attacks from an adjacent cell.
    Dragon,
}

/// Whether the player may swap places with a creature of a type that is not hostile to them
/// (#147): moving into it swaps places unless it refuses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Budge {
    /// It gives way.
    #[default]
    Always,
    /// It keeps its post: while it goes about its routine (its mind is calm) it does not give
    /// way, as a shopkeeper keeps to the door of its shop; once it has left its post it does.
    OffPost,
    /// It never gives way: rooted to the spot.
    Never,
}

/// A creature type as written in content files.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreatureSpec {
    pub id: String,
    pub name: String,
    /// Its name for more than one ("giant rats"); none: the name plus "s".
    pub plural: Option<String>,
    pub glyph: char,
    pub fg: Rgb,
    #[serde(default = "normal_speed")]
    pub speed: u32,
    /// Base weight in grams, without anything carried.
    pub weight: u32,
    /// Its size (`data/sizes.toml`); none: medium.
    pub size: Option<String>,
    /// The faction it belongs to (`data/factions/`).
    pub faction: Option<String>,
    /// Instead of `faction`: the factions one of its creatures may join, by weight
    /// (`{ seelie = 50, unseelie = 50 }`), each creature drawing its own when it is made (the fey
    /// courts).
    #[serde(default)]
    pub factions: BTreeMap<String, u32>,
    /// Its tags: plain singular words a quest or a rule may ask for
    /// (`["goblin", "archer"]`); nothing declares them.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Where it stands between good and evil; neutral by default.
    #[serde(default)]
    pub alignment: Alignment,
    /// The race it is one of (`data/races.toml`), if any.
    pub race: Option<String>,
    /// Its eyes: a vision profile in `data/vision.toml`.
    #[serde(default = "normal_vision")]
    pub vision: String,
    /// How far it sees, in cells.
    #[serde(default = "default_sight")]
    pub sight: i32,
    #[serde(default)]
    pub combat: Combat,
    /// How far a `ranged` or `caster` creature reaches, in cells.
    pub range: Option<i32>,
    /// A `caster`'s spells, ids in `data/spells/`, in
    /// the order it prefers them.
    #[serde(default)]
    pub spells: Vec<String>,
    /// A caster's cooldown on its harmful area spells, in seconds (`creature_spells.rs`;
    /// default [`super::creature_spells::DEFAULT_AREA_COOLDOWN`]).
    pub area_cooldown: Option<u32>,
    /// Whether it opens closed doors in its way.
    #[serde(default)]
    pub opens_doors: bool,
    /// Whether it swims: it goes into deep water, and always makes its Swim checks.
    #[serde(default)]
    pub swims: bool,
    /// Whether it lurks: waits where it stands for a hostile it sees to come beside it.
    #[serde(default)]
    pub lurks: bool,
    /// Whether it hunts the player by scent: with no hostile in sight, it goes to where the
    /// player is (the invisible stalker; docs/dev/creatures.md "The unseen").
    #[serde(default)]
    pub hunts: bool,
    /// Whether it is shadowy: unseen by the player on a dim cell (docs/dev/creatures.md "The
    /// unseen").
    #[serde(default)]
    pub shadowy: bool,
    /// Whether it is invisible: `invisible = true`, never seen, or `[creature.invisible]`, it
    /// fades on a cooldown (docs/dev/creatures.md "The unseen").
    pub invisible: Option<super::unseen::InvisibleSpec>,
    /// Whether it lets the player swap places with it.
    #[serde(default)]
    pub budge: Budge,
    /// Whether it is rooted: it never moves (docs/dev/creatures.md "Rooted").
    #[serde(default)]
    pub rooted: bool,
    /// Whether it flies, floats, or drifts above the ground: no rule that needs a foot on the
    /// ground or the water reaches it (ice, traps, deep water, webs, snow, fire on the ground;
    /// `world/creatures/flight.rs`).
    #[serde(default)]
    pub flies: bool,
    /// What its attacks cost, in energy; none: the attack's cost in `data/actions.toml`.
    pub attack_cost: Option<u32>,
    /// Light preset the creature carries.
    pub light: Option<String>,
    /// How loud its steps are; none: it moves silently.
    #[serde(default)]
    pub footsteps: u16,
    /// What its ears add to its Listen in the hearing check; none: it is deaf.
    pub ears: Option<i32>,
    /// Its scores by stat; a missing one is average.
    #[serde(default)]
    pub stats: BTreeMap<Stat, u8>,
    /// Its potentials by stat; a missing one equals the score.
    #[serde(default)]
    pub potential: BTreeMap<Stat, u8>,
    /// Hit points beyond its Toughness.
    #[serde(default)]
    pub base_hp: u16,
    /// How fast its wounds close, in percent of the normal pace (a status's `regen`): 400 for a
    /// troll's; default 100. Burning and Corroded stop it.
    #[serde(default = "full_regen")]
    pub regen: u16,
    /// Mana beyond its mental stats' modifiers; casters, later.
    #[serde(default)]
    pub mana: u16,
    /// Its level, 1 unless it says otherwise.
    #[serde(default = "first_level")]
    pub level: u8,
    /// The experience a kill of it is worth at its own level; none: nothing.
    #[serde(default)]
    pub xp: u32,
    /// A hand-set modifier of `xp`, in percent (owner 2026-10-27): any whole number from 0 up;
    /// none: 100.
    #[serde(default = "full_percent")]
    pub xp_percent: u32,
    /// Whether at most one of it comes in a run: a branch's
    /// population draws it once, never again.
    #[serde(default)]
    pub unique: bool,
    /// Whether it may come as a stray to a branch whose population does not name it; `false` for a
    /// type only ever placed by hand or by its own rules.
    #[serde(default = "yes")]
    pub stray: bool,
    /// How often a population or a spawn draws it (`data/creature_rarities.toml`); none: common.
    pub rarity: Option<String>,
    /// Whether it is dread (docs/design/monster-dread.md §8): a random draw brings it only in
    /// the one draw in `dread_one_in` made among the dread types; default false.
    #[serde(default)]
    pub dread: bool,
    /// What it leaves about it (docs/design/monster-dread.md §9; `content/leaving.rs`): the
    /// dressings the generator lays near it, `["statue"]`; default none.
    #[serde(default)]
    pub leavings: Vec<super::Leaving>,
    /// The line said the first time in a run one is seen (docs/design/monster-dread.md §9): a
    /// dread type's, "A basilisk. Do not meet its eyes."; default none.
    pub first_sight: Option<String>,
    /// Its trained skills by skill id, with their values; the rest untrained.
    #[serde(default)]
    pub skills: BTreeMap<String, u16>,
    /// The chance in percent that it drops a magic or rare item where it dies; default 0.
    #[serde(default)]
    pub loot: u8,
    /// Its own material drop rows, added to its tags' (`content/drops.rs`).
    #[serde(default)]
    pub drops: Vec<super::drops::DropSpec>,
    /// Whether its tags' drop rows apply to it (default true).
    #[serde(default = "yes")]
    pub drops_from_tags: bool,
    /// Its natural attack, used when it wields no weapon: one (`[creature.attack]`), or several
    /// each struck in turn (`[[creature.attack]]`, a dragon's claws and bite).
    pub attack: Option<NaturalAttacks>,
    /// Its breath: a `combat = "dragon"` type's.
    pub breath: Option<BreathSpec>,
    /// Its gaze: a rider at sight, not at touch.
    pub gaze: Option<GazeSpec>,
    /// Its burst (the dread design §5.3): a vortex's on touch, an elemental's death throes.
    pub burst: Option<BurstSpec>,
    /// Its throw: a giant's boulders.
    pub throw: Option<ThrowSpec>,
    /// Its summoning: the creatures it calls forth.
    pub summon: Option<SummonSpec>,
    /// Its aura (`content/aura.rs`): a status it gives every hostile near it now and then.
    pub aura: Option<AuraSpec>,
    /// The statuses it is made with and keeps (`content/aura.rs`): Fire-cloaked.
    #[serde(default)]
    pub innate: Vec<String>,
    /// Its idle cry (`content/aura.rs`): a hiss, a wail, a howl.
    pub cry: Option<CrySpec>,
    /// Its splitting (docs/design/monster-dread.md §5.5 G5a): blows of these kinds cut it in two.
    pub splits: Option<SplitsSpec>,
    /// What crawls out of its corpse (docs/design/monster-dread.md §5.5 G5b).
    pub dies_into: Option<DiesIntoSpec>,
    /// Its theft (docs/design/monster-dread.md §5.6): a hit that snatches from the player's pack.
    pub steals: Option<StealsSpec>,
    /// Its blink (docs/design/monster-dread.md §5.6): to the target's side when its path is
    /// blocked.
    pub blinks: Option<BlinksSpec>,
    /// Its spinning (#1746): a web now and then on a cell beside it.
    pub spins: Option<SpinsSpec>,
    /// Its natural armour: hide, shell, or scales.
    pub natural: Option<Hide>,
    /// Whether it passes through solid terrain, and its Defence inside it.
    pub incorporeal: Option<Incorporeal>,
    /// Whether it has vitals to find; `vitals = false`: the critical and sneak multipliers
    /// against it are less, as against the incorporeal, the animated, and the types
    /// `surprise.toml`'s `no_vitals` tags name by rule.
    #[serde(default = "yes")]
    pub vitals: bool,
    /// Added to its sneak multiplier (`sneak = 1`; default 0; thief design §8.4).
    #[serde(default)]
    pub sneak: u32,
    /// Whether it has a mind (fear, feints, charms), whatever its tags say; left out, the rules
    /// decide (`data/rules/mind_and_eyes.toml`, [`super::Content::has_mind`]).
    #[serde(default)]
    pub mind: Option<bool>,
    /// Whether it has eyes (gazes, flashes, invisibility), whatever its tags say; left out, the
    /// rules decide ([`super::Content::has_eyes`]).
    #[serde(default)]
    pub eyes: Option<bool>,
    /// What it resists, in percent per damage type: `resist = { acid
    /// = 50 }`, negative a vulnerability; any amount, of which at most 75 counts (an immunity is
    /// `immune`, #1620). Never its number; Knowledge tells it in words (#1030).
    #[serde(default)]
    pub resist: BTreeMap<String, i32>,
    /// Its acid (`world/combat/corrode.rs`): what of a foe's gear it eats.
    pub corrodes: Option<Corrodes>,
    /// Its disarming blow (#1166; `world/combat/knock_away.rs`): a hit that may knock the player's
    /// weapon from their hand.
    pub disarms: Option<Disarms>,
    /// Whether it leaves a corpse when it dies (with `data/hunger.toml`).
    #[serde(default = "yes")]
    pub corpse: bool,
    /// Whether its corpse never rots (docs/design/profane-gifts.md §3): a unique's alone, and
    /// only one that leaves a corpse; it always leaves it, never glass or a statue.
    #[serde(default)]
    pub everlasting: bool,
    /// What eating its corpse does, beyond feeding the eater.
    pub on_eat: Option<OnEat>,
    /// The colour of its blood (`"#rrggbb"`), or `"none"` for a bloodless creature; none:
    /// dark red ([`crate::blood::RED`]).
    pub blood: Option<String>,
    /// The status effects it never suffers and the damage types that never hurt it, by id
    /// (`immune = ["poison", "poisoned", "bleeding"]`; `diseased` is every disease). Each id
    /// names a damage type or a status, never both.
    #[serde(default)]
    pub immune: Vec<String>,
    /// The verb of its death line ("The animated chair splinters."); none: "dies".
    pub dies: Option<String>,
    /// The words of its departure, an ally whose time has run out ("The wolf slips back into
    /// the dark."; `docs/dev/allies.md`); none: "fades away".
    pub depart: Option<String>,
    /// Whether it may be tamed and kept as a companion (`docs/dev/companion.md`).
    #[serde(default)]
    pub tameable: bool,
    /// What it teaches as a target dummy, which
    /// makes it one: it never acts, never dies, and earns no one anything (`world/combat/dummy.rs`).
    pub training: Option<super::DummyTraining>,
    /// Its nose: it smells a hostile within this many cells, however dark and through a closed
    /// door (a companion's and a familiar's read it).
    pub nose: Option<i32>,
    /// Whether one of it may come greater or lesser than its kind ([`crate::grade`]); `grades =
    /// false` for a type that has none. Never a unique or a mimic, whatever the file says; an
    /// animated type only where its tier names grade words (`content/animated.rs`: the blades).
    #[serde(default = "yes")]
    pub grades: bool,
    /// The words for its lesser and its greater grade, in that order (`["scrawny", "big"]`);
    /// none: its tags' ([`crate::grade::TAG_WORDS`]), else "small" and "big".
    pub grade_words: Option<[String; 2]>,
    /// Its values in weapon skills, by skill id.
    #[serde(default)]
    pub weapon_skills: BTreeMap<String, u16>,
    /// The weapon its kind favours: it carries one by a high chance.
    pub racial_weapon: Option<String>,
    /// The burning object its torch falls as where it dies (`world/combat/torch.rs`).
    pub torch: Option<String>,
    /// What it may spawn with, line by line.
    #[serde(default)]
    pub gear: Vec<GearLineSpec>,
    pub anim: Option<GlyphAnim>,
    #[serde(default)]
    pub glow: f32,
    #[serde(default)]
    pub shine: f32,
    #[serde(default = "super::material::smooth")]
    pub facets: u8,
    #[serde(default)]
    pub particles: Vec<Placement>,
    /// What makes a generated type an animated one (`content/animated.rs`); never written.
    #[serde(skip)]
    pub animated: Option<AnimatedDef>,
    /// What makes a generated type a mimic (`content/mimic.rs`); never written.
    #[serde(skip)]
    pub mimic: Option<super::mimic::MimicDef>,
}

/// A creature file that gives nothing but what it must (#1552): each field as serde fills it in
/// when the file leaves it out, so a type built in code (`content/animated.rs`,
/// `content/mimic.rs`) sets what it means and takes the rest with `..CreatureSpec::default()`.
/// `id`, `name`, `glyph`, `fg`, and `weight`, which a file must give, are empty.
/// `creature_spec_defaults_are_serdes` holds the two to each other.
impl Default for CreatureSpec {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            plural: None,
            glyph: char::default(),
            fg: Rgb::default(),
            speed: normal_speed(),
            weight: 0,
            size: None,
            faction: None,
            factions: BTreeMap::new(),
            tags: Vec::new(),
            alignment: Alignment::default(),
            race: None,
            vision: normal_vision(),
            sight: default_sight(),
            combat: Combat::default(),
            range: None,
            spells: Vec::new(),
            area_cooldown: None,
            opens_doors: false,
            swims: false,
            lurks: false,
            hunts: false,
            shadowy: false,
            invisible: None,
            budge: Budge::default(),
            rooted: false,
            flies: false,
            attack_cost: None,
            light: None,
            footsteps: 0,
            ears: None,
            stats: BTreeMap::new(),
            potential: BTreeMap::new(),
            base_hp: 0,
            regen: full_regen(),
            mana: 0,
            level: first_level(),
            xp: 0,
            xp_percent: full_percent(),
            unique: false,
            stray: true,
            rarity: None,
            dread: false,
            leavings: Vec::new(),
            first_sight: None,
            skills: BTreeMap::new(),
            loot: 0,
            drops: Vec::new(),
            drops_from_tags: true,
            attack: None,
            breath: None,
            gaze: None,
            burst: None,
            throw: None,
            summon: None,
            aura: None,
            innate: Vec::new(),
            cry: None,
            splits: None,
            dies_into: None,
            steals: None,
            blinks: None,
            spins: None,
            natural: None,
            incorporeal: None,
            vitals: true,
            sneak: 0,
            mind: None,
            eyes: None,
            resist: BTreeMap::new(),
            corrodes: None,
            disarms: None,
            corpse: true,
            everlasting: false,
            on_eat: None,
            blood: None,
            immune: Vec::new(),
            dies: None,
            depart: None,
            tameable: false,
            training: None,
            nose: None,
            grades: true,
            grade_words: None,
            weapon_skills: BTreeMap::new(),
            racial_weapon: None,
            torch: None,
            gear: Vec::new(),
            anim: None,
            glow: 0.0,
            shine: 0.0,
            facets: 1,
            particles: Vec::new(),
            animated: None,
            mimic: None,
        }
    }
}

/// What eating a creature's fresh corpse does, beyond feeding the eater by
/// its size: `on_eat = { message = "...", train = { toughness = 30 }, widen = { toughness = 5 },
/// heal = "1d4", harm = "1d2", satiation = 500, vomit = 25 }`. None of it is shown before the
/// player tries; a rotten corpse does none of it. Once content has loaded, `train` and `widen`
/// are the resolved gifts (`Content::load_hunger`): per stat the largest its tags give
/// (`[corpses.by_tag]`, `data/hunger.toml`), then its own over them (0 switches a tag's gift
/// off), zeros left out. `skills` teaches skills (`skills = { decipher_script = { gives = 5,
/// up_to = 30 } }`, [`SkillGift`]); its skill ids are checked when content loads
/// (`Content::resolve_corpse_gifts`). A **profane corpse** (a layer boss's) has `gives` and
/// `profane` too, both or neither, and is `everlasting`, and never comes back up (no `vomit`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OnEat {
    /// Said once it is eaten ("This kobold meat tastes terrible.").
    pub message: Option<String>,
    /// Sure stat training marks it gives, per stat.
    #[serde(default)]
    pub train: BTreeMap<Stat, u16>,
    /// The chance in percent, per stat, that the potential rises by 1 (never past the scores'
    /// range): potential points are rare.
    #[serde(default)]
    pub widen: BTreeMap<Stat, u8>,
    /// Hit points it gives back.
    pub heal: Option<Dice>,
    /// Hit points it costs.
    pub harm: Option<Dice>,
    /// Nutrition beyond what its size gives (less, if negative).
    #[serde(default)]
    pub satiation: i32,
    /// The chance in percent that it comes back up: the eater vomits, and it feeds nothing.
    #[serde(default)]
    pub vomit: u8,
    /// What it teaches, per skill id in `data/skills/` (a caster's corpse, Decipher script).
    #[serde(default)]
    pub skills: BTreeMap<String, SkillGift>,
    /// A profane corpse's signature gift, sure: a gift id in `data/profane/` whose `only` is
    /// this creature (docs/design/profane-gifts.md §5; `docs/dev/profane-gifts.md`).
    pub gives: Option<String>,
    /// A profane corpse's draws on the gift table (§7.1).
    pub profane: Option<super::ProfaneRolls>,
}

/// What a corpse teaches of one skill: an eater untrained in it learns it at `gives`; a
/// trained one's value rises by `gives`, never past `up_to` from this source (nothing once
/// there).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillGift {
    /// The points it gives, 1 to `up_to`.
    pub gives: u16,
    /// The value it raises a skill to at most, up to [`crate::skills::MAX_VALUE`].
    pub up_to: u16,
}

impl SkillGift {
    /// A skill of `value` (`None`: untrained) after the gift; `None` when it gives nothing.
    pub fn apply(self, value: Option<u16>) -> Option<u16> {
        match value {
            None => Some(self.gives.min(self.up_to)),
            Some(v) if v >= self.up_to => None,
            Some(v) => Some(v.saturating_add(self.gives).min(self.up_to)),
        }
    }
}

impl OnEat {
    /// Lays its own gifts over `tags`' (the largest per stat of its tags' entries): its own
    /// per stat win, and zeros are left out.
    pub(super) fn resolve(&mut self, tags: &CorpseGifts) {
        let mut train = tags.train.clone();
        train.extend(&self.train);
        train.retain(|_, m| *m > 0);
        let mut widen = tags.widen.clone();
        widen.extend(&self.widen);
        widen.retain(|_, c| *c > 0);
        (self.train, self.widen) = (train, widen);
    }

    /// Whether it does nothing beyond feeding.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a corpse gives the stats by default, per creature tag (`[corpses.by_tag]`,
/// `data/hunger.toml`): `giant = { train = { strength = 60 }, widen = { strength = 5 } }`. A
/// creature's corpse takes the largest of its tags' per stat ([`CorpseGifts::merge`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpseGifts {
    /// Sure marks per stat.
    #[serde(default)]
    pub train: BTreeMap<Stat, u16>,
    /// The chance in percent per stat that the potential widens by 1.
    #[serde(default)]
    pub widen: BTreeMap<Stat, u8>,
}

impl CorpseGifts {
    /// Takes the larger of its and `other`'s per stat.
    pub fn merge(&mut self, other: &CorpseGifts) {
        for (&stat, &m) in &other.train {
            let e = self.train.entry(stat).or_insert(0);
            *e = (*e).max(m);
        }
        for (&stat, &c) in &other.widen {
            let e = self.widen.entry(stat).or_insert(0);
            *e = (*e).max(c);
        }
    }
}

/// A natural attack as written in content files: `attack = { damage = "1d4", name = "bite",
/// verb = "bites" }`, with an optional `threat`, `crit`, and `to_hit` like a weapon's, and the
/// status effects and diseases a hit may cause (`on_hit`, `data/status/`,
/// `data/diseases.toml`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NaturalAttackSpec {
    pub damage: Dice,
    /// The kind of damage it does: a bite piercing, a claw slashing,
    /// a slam bludgeoning.
    pub damage_type: Option<OneOrMany>,
    pub name: String,
    pub verb: String,
    pub threat: Option<u8>,
    pub crit: Option<u8>,
    #[serde(default)]
    pub to_hit: i32,
    #[serde(default)]
    pub on_hit: Vec<OnHitSpec>,
}

/// A creature type's natural attacks as written: one table (`[creature.attack]`, `attack = {
/// ... }`) or a list of them (`[[creature.attack]]`), each struck in turn.
#[derive(Clone, Debug)]
pub(super) struct NaturalAttacks(pub Vec<NaturalAttackSpec>);

impl<'de> Deserialize<'de> for NaturalAttacks {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
        struct OneOrMany;
        impl<'de> serde::de::Visitor<'de> for OneOrMany {
            type Value = NaturalAttacks;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a natural attack, or a list of them")
            }
            fn visit_map<A>(self, map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let one = NaturalAttackSpec::deserialize(MapAccessDeserializer::new(map))?;
                Ok(NaturalAttacks(vec![one]))
            }
            fn visit_seq<A>(self, seq: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::SeqAccess<'de>,
            {
                Vec::deserialize(SeqAccessDeserializer::new(seq)).map(NaturalAttacks)
            }
        }
        deserializer.deserialize_any(OneOrMany)
    }
}

/// A creature's natural attack: what it does, and the words for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NaturalAttack {
    pub attack: Attack,
    /// What it is called: "bite" ("You dodge the giant rat's bite.").
    pub name: String,
    /// What it does to its target: "bites" ("The giant rat bites you.").
    pub verb: String,
    /// The status effects and diseases a hit with it may cause, in data order: a giant rat's bite
    /// may poison, and give filth fever.
    pub on_hit: Vec<OnHit>,
}

/// A creature's natural armour: `natural = { defence = 1, protection = 3, name = "shell" }`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hide {
    /// Its bonus to Defence (the Natural category).
    #[serde(default)]
    pub defence: i32,
    /// The damage it soaks off every hit (Protection, adding up with what the creature wears).
    #[serde(default)]
    pub protection: i32,
    /// What it is called: "shell" ("Your sword glances off the cave beetle's shell.").
    pub name: String,
    /// The body under it, which sets the Protection a companion's grade gives it
    /// (`data/rules/tuning.toml` `[body]`); a hide when the file says none.
    #[serde(default)]
    pub body: BodyKind,
}

/// The body a creature's natural armour belongs to (#563, #2584): `body = "bony"` in its
/// `natural` table. Its Protection by level is [`super::BodyRules`]'s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyKind {
    /// No body to armour: wind, flame, a spirit's form. No Protection.
    None,
    /// Skin or hide, the default.
    #[default]
    Hide,
    /// Bones, scales, chitin, a shell.
    Bony,
    /// Stone, ice, slag, iron-hard skin.
    Armoured,
}

/// An incorporeal creature's nature: `incorporeal = {
/// wall_defence = 4 }`. It passes through solid terrain (neither walkable nor transparent: walls,
/// rock, closed doors) off the level's edge, and may stand inside it, where it is harder to hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incorporeal {
    /// Its bonus to Defence while inside solid terrain (the Wall category).
    #[serde(default)]
    pub wall_defence: i32,
}

/// What a creature type's `blood` says: its colour, or `None` for `"none"` (bloodless); dark
/// red when it says nothing.
pub(super) fn blood(spec: Option<&str>) -> Result<Option<Rgb>, String> {
    match spec {
        None => Ok(Some(crate::blood::RED)),
        Some("none") => Ok(None),
        Some(color) => color.parse().map(Some).map_err(|_| {
            format!("blood: expected a color like \"#rrggbb\" or \"none\", got `{color}`")
        }),
    }
}

impl NaturalAttackSpec {
    /// Resolves the attack's defaults; `status` resolves a status
    /// id to the status and its `max`, `disease` a disease id.
    pub(super) fn resolve(
        self,
        status: impl Fn(&str) -> Option<(StatusId, u16, bool)>,
        disease: impl Fn(&str) -> Option<DiseaseId>,
        kinds: Kinds,
    ) -> Result<NaturalAttack, String> {
        let threat = self.threat.unwrap_or(DEFAULT_THREAT);
        let crit = self.crit.unwrap_or(DEFAULT_CRIT);
        let on_hit = (self.on_hit.iter())
            .map(|o| {
                o.resolve(&status, &disease)
                    .map_err(|m| format!("attack: {m}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(NaturalAttack {
            attack: Attack {
                damage: self.damage.into(),
                to_hit: self.to_hit,
                threat,
                crit,
                strength: None,
                finesse: false,
                kinds,
            },
            name: self.name,
            verb: self.verb,
            on_hit,
        })
    }
}

/// What a creature type's names resolve to when content loads.
pub(super) struct Resolved {
    pub blood: Option<Rgb>,
    pub rarity: usize,
    pub light: Option<LightId>,
    pub faction: Option<FactionId>,
    pub factions: Vec<(FactionId, u32)>,
    pub vision: usize,
    pub size: usize,
    pub stats: Stats,
    pub skills: Skills,
    pub attack: Option<NaturalAttack>,
    pub more_attacks: Vec<NaturalAttack>,
    pub breath: Option<Breath>,
    pub gaze: Option<Gaze>,
    pub burst: Option<CreatureBurst>,
    pub throw: Option<Throw>,
    pub presence: super::aura::Presence,
    pub steals: Option<Steals>,
    pub blinks: Option<Blinks>,
    pub spins: Option<Spins>,
    pub invisible: Option<super::Invisible>,
    pub weapon_skills: WeaponSkills,
    pub resist: Vec<(DamageTypeId, i32)>,
    pub immune: Vec<StatusId>,
    pub immune_kinds: Vec<DamageTypeId>,
    pub spells: Vec<super::SpellId>,
    pub area_cooldown: Option<(u32, StatusId, u16)>,
}

/// A creature's `immune` ids, split: the statuses it never suffers and the damage types that never
/// hurt it. Each id names one or the other; an id that names both, or neither, is refused.
pub(super) fn immunities(
    content: &super::Content,
    ids: &[String],
) -> Result<(Vec<StatusId>, Vec<DamageTypeId>), String> {
    let (mut statuses, mut kinds) = (Vec::new(), Vec::new());
    for id in ids {
        match (content.status_id(id), content.damage_type_id(id)) {
            (Some(status), None) => statuses.push(status),
            (None, Some(kind)) => kinds.push(kind),
            (Some(_), Some(_)) => {
                return Err(format!("immune: `{id}` is both a status and a damage type"));
            }
            (None, None) => return Err(format!("immune: unknown status or damage type `{id}`")),
        }
    }
    Ok((statuses, kinds))
}

impl CreatureSpec {
    pub(super) fn resolve(self, r: Resolved) -> CreatureDef {
        let grade_words = crate::grade::words(self.grade_words.clone(), &self.tags);
        CreatureDef {
            // The loader fills it from the plural dictionary when content gives none.
            plural: self.plural.unwrap_or_else(|| format!("{}s", self.name)),
            id: self.id,
            name: self.name,
            glyph: self.glyph,
            fg: self.fg,
            speed: self.speed,
            weight: self.weight,
            size: r.size,
            faction: r.faction,
            factions: r.factions,
            tags: self.tags,
            alignment: self.alignment,
            race: self.race,
            vision: r.vision,
            sight: self.sight,
            combat: self.combat,
            range: self.range.unwrap_or(1),
            spells: r.spells,
            area_cooldown: r.area_cooldown,
            opens_doors: self.opens_doors,
            swims: self.swims,
            lurks: self.lurks,
            hunts: self.hunts,
            shadowy: self.shadowy,
            invisible: r.invisible,
            budge: self.budge,
            rooted: self.rooted,
            flies: self.flies,
            attack_cost: self.attack_cost,
            light: r.light,
            footsteps: self.footsteps,
            ears: self.ears,
            stats: r.stats,
            skills: r.skills,
            base_hp: i32::from(self.base_hp),
            regen: self.regen,
            base_mana: i32::from(self.mana),
            level: self.level,
            xp: self.xp,
            xp_percent: self.xp_percent,
            unique: self.unique,
            stray: self.stray,
            rarity: r.rarity,
            dread: self.dread,
            leavings: self.leavings,
            first_sight: self.first_sight,
            loot: self.loot,
            drops: Vec::new(),
            drop_spec: super::drops::OwnDrops {
                rows: self.drops,
                from_tags: self.drops_from_tags,
            },
            attack: r.attack,
            more_attacks: r.more_attacks,
            breath: r.breath,
            gaze: r.gaze,
            burst: r.burst,
            throw: r.throw,
            summon: None,
            summon_spec: self.summon,
            aura: r.presence.aura,
            innate: r.presence.innate,
            cry: r.presence.cry,
            splits: None,
            dies_into: None,
            split_spec: (self.splits, self.dies_into),
            steals: r.steals,
            blinks: r.blinks,
            spins: r.spins,
            natural: self.natural,
            incorporeal: self.incorporeal,
            vitals: self.vitals,
            sneak: self.sneak,
            mind: self.mind,
            eyes: self.eyes,
            resist: r.resist,
            immune_kinds: r.immune_kinds,
            corrodes: self.corrodes,
            disarms: self.disarms,
            corpse: self.corpse,
            everlasting: self.everlasting,
            on_eat: self.on_eat,
            blood: r.blood,
            immune: r.immune,
            dies: self.dies,
            depart: self.depart,
            tameable: self.tameable,
            training: self.training,
            nose: self.nose,
            grades: self.grades && !self.unique && self.mimic.is_none(),
            grade_words,
            animated: self.animated,
            mimic: self.mimic,
            weapon_skills: r.weapon_skills,
            gear: Gear::default(),
            gear_spec: GearSpec {
                racial_weapon: self.racial_weapon,
                torch: self.torch,
                lines: self.gear,
            },
            anim: self.anim,
            glow: self.glow,
            shine: self.shine,
            facets: self.facets,
            particles: self.particles,
            campaign: None,
        }
    }
}

impl CreatureDef {
    /// Its natural attacks in the order it strikes them: the first ([`CreatureDef::attack`]),
    /// then the rest.
    pub fn natural_attacks(&self) -> impl Iterator<Item = &NaturalAttack> {
        self.attack.iter().chain(&self.more_attacks)
    }

    /// The verb of its death line: its type's `dies`, else "dies".
    pub fn death_verb(&self) -> &str {
        self.dies.as_deref().unwrap_or("dies")
    }

    /// The experience a kill of it is worth at its own level: `xp` times its hand-set
    /// `xp_percent`, rounded (halves up). The one place the modifier is read: the level scaling
    /// and the first-kill bonus start from it.
    pub fn kill_xp(&self) -> u32 {
        let scaled = (u64::from(self.xp) * u64::from(self.xp_percent) + 50) / 100;
        u32::try_from(scaled).unwrap_or(u32::MAX)
    }
}

/// A creature type. The player is the creature with id `"player"`.
#[derive(Clone, Debug)]
pub struct CreatureDef {
    pub id: String,
    pub name: String,
    /// Its name for more than one ("giant rats", "deer"): quest messages count them.
    pub plural: String,
    pub glyph: char,
    pub fg: Rgb,
    /// How quickly it acts ([`NORMAL_SPEED`] is normal; twice that, twice as many actions in the
    /// same game time). Rules only: never shown to the player, nor put in the perception snapshot.
    pub speed: u32,
    /// Gameplay: the creature's own weight in grams, without what it carries (see
    /// [`crate::object::Weight`]). At least 1.
    pub weight: u32,
    /// Gameplay: its size, an index into [`super::Content::sizes`]: how much
    /// it can carry before it is burdened. The player's comes from their race, if the run has a
    /// character.
    pub size: usize,
    /// The faction it belongs to; `None` when the content defines no factions. The player's
    /// creature belongs to [`super::PLAYER_FACTION`]. For a type with [`CreatureDef::factions`],
    /// the heaviest of them (ties: the first by id), which type-level answers read (the wiki,
    /// [`super::Content::stance`]); its creatures each carry their own.
    pub faction: Option<FactionId>,
    /// The factions each of its creatures draws one of when it is made, by weight, in id order
    /// (`world/creatures/court.rs`); empty for a type of one faction.
    pub factions: Vec<(FactionId, u32)>,
    /// Its tags, as written: a kill quest's `tag:goblin` counts every type
    /// that carries `goblin`. Rules only; the player never sees them.
    pub tags: Vec<String>,
    /// Gameplay: where it stands between good and evil, unless a level
    /// placed it elsewhere ([`crate::world::Actor::nature`]). Never shown to the player.
    pub alignment: Alignment,
    /// Gameplay: the race it is one of (an id in `data/races.toml`), if any: its corpse is kin
    /// to a character of that race.
    pub race: Option<String>,
    /// Its eyes: an index into [`super::Content::vision_profiles`]. The player's eyes come from
    /// the scenario (and the dev vision switch) instead.
    pub vision: usize,
    /// How far it sees, in cells (a Euclidean radius, like every radius).
    pub sight: i32,
    /// How it fights. Rules only, like the rest of its behavior.
    pub combat: Combat,
    /// How far its attacks reach, in cells: 1 for melee.
    pub range: i32,
    /// Gameplay: a `caster`'s spells, in the order it prefers them
    /// (`world/creatures/creature_cast.rs`); empty for every other type. Rules only (the wiki
    /// states them).
    pub spells: Vec<super::SpellId>,
    /// Gameplay: a caster's cooldown on its harmful area spells: its seconds, the status, and the
    /// degrees of it a cast gives (`content/creature_spells.rs`); `None` without spells. Rules
    /// only.
    pub area_cooldown: Option<(u32, StatusId, u16)>,
    /// Whether it opens closed doors in its way.
    pub opens_doors: bool,
    /// Gameplay: whether it swims: deep water is open to its steps and paths, as ground is
    /// (`world/levels/swim.rs`). Rules only.
    pub swims: bool,
    /// Whether it lurks (`ai.rs::fight`): a hostile it sees, it
    /// waits for where it stands until the hostile is beside it or it has been harmed. Rules only.
    pub lurks: bool,
    /// Gameplay: whether it hunts the player by scent: with no hostile in sight it goes to the
    /// player's cell, wherever they are on its level, and never idles (`world/creatures/unseen.rs`).
    /// Rules only.
    pub hunts: bool,
    /// Gameplay: whether it is shadowy (docs/dev/creatures.md "The unseen"): on a cell dim to
    /// the player's eyes it is not in their perception, unless beside them. Rules only (the wiki
    /// states it).
    pub shadowy: bool,
    /// Gameplay: whether it is invisible, innately or by a fading on a cooldown
    /// (docs/dev/creatures.md "The unseen"). Rules only (the wiki states it).
    pub invisible: Option<super::Invisible>,
    /// Gameplay: whether the player may swap places with it when it is not hostile.
    pub budge: Budge,
    /// Gameplay: whether it is rooted (docs/dev/creatures.md "Rooted", `world/creatures/rooted.rs`): it
    /// never steps, never gives way, is never driven or swapped, and never follows on stairs (a
    /// teleport moves it all the same); it still strikes, shoots, casts, and summons from where it stands.
    pub rooted: bool,
    /// Gameplay: whether it flies, floats, or drifts above the ground: no rule that needs a foot
    /// on the ground or the water reaches it (`world/creatures/flight.rs`).
    pub flies: bool,
    /// What its attacks (melee, shooting, or casting) cost in energy, if its type says
    /// ([`super::Content::action_cost`]); `None`: the cost of the attack in `data/actions.toml`.
    /// Rules only.
    pub attack_cost: Option<u32>,
    /// Light the creature carries with it (e.g. a torch), if any.
    pub light: Option<LightId>,
    /// Gameplay: the loudness of its steps on terrain with a `step_noise` of 100
    /// ([`crate::noise::noise`]); 0 moves silently. At most [`crate::noise::MAX_LOUDNESS`].
    pub footsteps: u16,
    /// Gameplay: what its ears add to its Listen in the hearing check (`world/turn/hearing.rs`);
    /// `None` is deaf.
    pub ears: Option<i32>,
    /// Gameplay: the scores and potentials a creature of this type starts with. Rules only: a
    /// creature's stats are never shown to the player. The player's come from the scenario instead
    /// ([`super::ScenarioDef::player_stats`]); theirs are average.
    pub stats: Stats,
    /// Gameplay: the skills a creature of this type is trained in; every
    /// other skill is untrained. Rules only: a creature's skills are never shown to the player.
    /// The player's come from their race and class.
    pub skills: Skills,
    /// Gameplay: hit points beyond its Toughness; the player's come from the
    /// scenario instead.
    pub base_hp: i32,
    /// Gameplay: how fast its wounds close, in percent of the normal pace (100; a troll's 400),
    /// read with its statuses' paces ([`crate::status::Effects::regen`]).
    pub regen: u16,
    /// Gameplay: mana beyond its mental stats' modifiers; the player's come
    /// from their race and class (the scenario's without a character). Never shown.
    pub base_mana: i32,
    /// Gameplay: its level; the player's own is their experience's.
    pub level: u8,
    /// Gameplay: the experience a kill of it is worth at its own level, before `xp_percent`.
    pub xp: u32,
    /// Gameplay: the hand-set modifier of `xp` in percent (100: none); [`Self::kill_xp`] applies
    /// it.
    pub xp_percent: u32,
    /// Gameplay: whether at most one of it is drawn in a run by a population
    /// ([`crate::world::Progress`] remembers those drawn).
    pub unique: bool,
    /// Gameplay: whether a branch may draw it as a stray without naming it in its population
    /// (`Content::fill_generic`); `stray = false` in its file for a
    /// type only ever placed by hand or by its own rules.
    pub stray: bool,
    /// Gameplay: how often a population or a spawn draws it, an index into
    /// [`super::Content::creature_rarities`]. Never shown.
    pub rarity: usize,
    /// Gameplay: whether it is dread (docs/design/monster-dread.md §8): a population or a
    /// spawn draws it only in the one draw in `dread_one_in` made among the dread types
    /// ([`super::danger::draw`]). Never shown in the game; the wiki tells it.
    pub dread: bool,
    /// Gameplay: what it leaves about it (`content/leaving.rs`, `mapgen/leavings.rs`): the
    /// dressings the generator lays near one it places. The player sees them, not what they mean.
    pub leavings: Vec<super::Leaving>,
    /// Presentation: the line said the first time in a run the player sees one
    /// (`world/creatures/first_sight.rs`); `None`: none.
    pub first_sight: Option<String>,
    /// Gameplay: the chance in percent that it drops a magic or rare item where it dies.
    pub loot: u8,
    /// Gameplay: the crafting stock its body leaves where it dies, its rows resolved
    /// (`content/drops.rs`: its tags' and its own, its size applied); rolled by
    /// `world/items/material_drops.rs`. Rules only (the wiki states them).
    pub drops: Vec<super::Drop>,
    /// Its own drop rows as written, resolved with its tags' by `content::drops::resolve`.
    pub(super) drop_spec: super::drops::OwnDrops,
    /// Gameplay: its natural attack, used when it wields no weapon; `None`: bare hands (1d3).
    /// With several (`[[creature.attack]]`), the first of them.
    pub attack: Option<NaturalAttack>,
    /// Gameplay: its natural attacks after the first, each struck in turn after it in the same
    /// melee attack while it wields no weapon (a dragon's claws and bite;
    /// [`CreatureDef::natural_attacks`] is them all). Rules only (the wiki states them).
    pub more_attacks: Vec<NaturalAttack>,
    /// Gameplay: its breath, a `combat = "dragon"`
    /// type's: the cone of its element it breathes when the cooldown is off. Rules only (the
    /// wiki states it).
    pub breath: Option<Breath>,
    /// Gameplay: its gaze: the riders a look gives a
    /// hostile within its range that sees it, when the cooldown is off (`world/creatures/gaze.rs`).
    /// Rules only (the wiki states it).
    pub gaze: Option<Gaze>,
    /// Gameplay: its burst (the dread design §5.3, `world/creatures/creature_burst.rs`): the burst of its
    /// element it goes off in beside its target instead of attacking (a vortex), or where it
    /// dies (death throes). Rules only (the wiki states it).
    pub burst: Option<CreatureBurst>,
    /// Gameplay: its throw, a natural ranged attack with no ammunition; `None`: it throws nothing.
    /// Rules only (the wiki states it).
    pub throw: Option<Throw>,
    /// Gameplay: its summoning, the creatures of its side it calls forth; `None`: it summons
    /// nothing. Resolved once every creature type is known. Rules only (the wiki states it).
    pub summon: Option<Summon>,
    /// Its summoning as written, resolved by `Content::load_summons`.
    pub(super) summon_spec: Option<SummonSpec>,
    /// Gameplay: its aura (`world/creatures/aura.rs`), the status it gives the hostiles near it; `None`:
    /// none. Rules only (the wiki states it).
    pub aura: Option<Aura>,
    /// Gameplay: the statuses it is made with and that are refreshed each turn it takes
    /// (`world/creatures/aura.rs`); never shown in the look line.
    pub innate: Vec<StatusId>,
    /// Gameplay: its idle cry (`world/creatures/aura.rs`), a sound now and then; `None`: none.
    pub cry: Option<Cry>,
    /// Gameplay: its splitting (`content/split.rs`, `world/creatures/split.rs`): a blow of a listed kind
    /// that leaves it with at least twice `least` hit points cuts it in two; `None`: never.
    pub splits: Option<Splits>,
    /// Gameplay: what crawls out of its corpse when it dies (`content/split.rs`); `None`:
    /// nothing.
    pub dies_into: Option<DiesInto>,
    /// Its `splits` and `dies_into` as written, resolved by `Content::load_splits`.
    pub(super) split_spec: (Option<SplitsSpec>, Option<DiesIntoSpec>),
    /// Gameplay: its theft (docs/design/monster-dread.md §5.6, `world/creatures/snatch.rs`): a melee hit
    /// on the player, with the cooldown off, may take a stack from their pack; `None`: it
    /// steals nothing. Rules only (the wiki states it).
    pub steals: Option<Steals>,
    /// Gameplay: its blink (docs/design/monster-dread.md §5.6, `world/creatures/blink.rs`): with its path
    /// to its target blocked, it moves to a free cell beside the target in its line of sight;
    /// `None`: it walks. Rules only (the wiki states it).
    pub blinks: Option<Blinks>,
    /// Gameplay: its spinning (#1746, `world/creatures/spin.rs`): on an idle turn, with the
    /// cooldown off, it may spin a web on a cell beside it; `None`: it spins none. Rules only
    /// (the wiki states it).
    pub spins: Option<Spins>,
    /// Gameplay: its natural armour, if any.
    pub natural: Option<Hide>,
    /// Gameplay: whether it passes through solid terrain and stands inside it, and its Defence
    /// there; `None`: it does not. Rules only (the wiki
    /// states it).
    pub incorporeal: Option<Incorporeal>,
    /// Gameplay: whether its type says it has vitals (`vitals = false` says not); whether it
    /// has them is [`super::Content::has_vitals`], which adds the rules' kinds. Rules only (the
    /// wiki states it).
    pub vitals: bool,
    /// Gameplay: what it adds to its sneak multiplier (`sneak`; `world/combat/ambush.rs`).
    /// Rules only (the wiki states it).
    pub sneak: u32,
    /// Gameplay: whether its type says it has a mind (`mind`), else `None`; whether it has one
    /// is [`super::Content::has_mind`], which adds the rules' tags. Rules only (the wiki states
    /// it).
    pub mind: Option<bool>,
    /// Gameplay: whether its type says it has eyes (`eyes`), else `None`; whether it has them is
    /// [`super::Content::has_eyes`]. Rules only (the wiki states it).
    pub eyes: Option<bool>,
    /// Gameplay: what it resists, in percent per damage type, negative
    /// a vulnerability; added to every other source, of which at most 75 counts
    /// (`damage::effective`). The player learns it by play, or in words by Knowledge
    /// (`world/skills/knowledge.rs`).
    pub resist: Vec<(DamageTypeId, i32)>,
    /// Gameplay: the damage types it is immune to (its `immune` ids that name one, and the
    /// spell types' `immune_tags`, `spell_type::lay_immunities`): nothing of them hurts it,
    /// whatever its resistances add up to (#1620). Known to the player as resistances are.
    pub immune_kinds: Vec<DamageTypeId>,
    /// Gameplay: its acid, eating at a foe's gear (`world/combat/corrode.rs`).
    pub corrodes: Option<Corrodes>,
    /// Gameplay: its disarming blow (`world/combat/knock_away.rs`): a melee hit on the player may
    /// knock their main-hand weapon onto a cell beside them. Rules only (the wiki states it).
    pub disarms: Option<Disarms>,
    /// Gameplay: whether it leaves a corpse when it dies (only with
    /// `data/hunger.toml`, which says how corpses rot and feed).
    pub corpse: bool,
    /// Gameplay: whether its corpse never rots (its `Food` keeps and lasts for ever) and its
    /// death always lays it: no crystal spell turns it to glass, no petrifying death to stone.
    /// A unique's alone, with `corpse` (the loader's check).
    pub everlasting: bool,
    /// Gameplay: what eating its fresh corpse does, beyond feeding the eater. Hidden from the
    /// player until they try.
    pub on_eat: Option<OnEat>,
    /// The colour of its blood, presentation's; `None`: it does not bleed, and
    /// the one rule that reads it: a wound's status (Bleeding) never takes on it
    /// (`World::afflict_one`).
    pub blood: Option<Rgb>,
    /// Gameplay: the status effects it never suffers: refused where
    /// they are given (`World::afflict`), and the diseases' status for every disease
    /// (`World::expose`). Rules only (the wiki states it).
    pub immune: Vec<StatusId>,
    /// Presentation-only: the verb of its death line ("splinters"); `None`: "dies".
    pub dies: Option<String>,
    /// Gameplay: whether it may be tamed and kept as a companion (the ranger's
    /// starting beast is drawn from the `tameable` types; `world/allies/companion.rs`).
    pub tameable: bool,
    /// Gameplay: what it teaches as a target dummy, which makes it one (`world/combat/dummy.rs`).
    pub training: Option<super::DummyTraining>,
    /// Gameplay: whether one of it may be made greater or lesser than its kind ([`crate::grade`]):
    /// false for a unique, a mimic, an animated type whose tier names no grade words (all but the
    /// blades), or one whose file says `grades = false` (the people).
    pub grades: bool,
    /// Presentation-only: the words of its lesser and greater grade in look mode ("scrawny",
    /// "big"): its file's, else its tags' default, else "small" and "big".
    pub grade_words: [String; 2],
    /// Gameplay: its nose, in cells: a companion of this type smells a hostile of its master's
    /// within so many cells (Chebyshev), however dark and through a closed door (`docs/dev/companion.md`);
    /// `None`: it hunts by eye alone. Rules only (the wiki states it).
    pub nose: Option<i32>,
    /// Presentation-only: the words of its departure as an ally whose time ran out ("slips back
    /// into the dark"); `None`: "fades away".
    pub depart: Option<String>,
    /// Gameplay: what makes it an animated object, for a type
    /// generated from `data/animated/`; `None` for every other.
    pub animated: Option<AnimatedDef>,
    /// Gameplay: what makes it a mimic, for a type generated from
    /// `data/mimics.toml`; `None` for every other.
    pub mimic: Option<super::mimic::MimicDef>,
    /// Gameplay: the values in weapon skills a creature of this type has. Rules only: never shown.
    /// The player's come from their race and class.
    pub weapon_skills: WeaponSkills,
    /// Gameplay: what a creature of this type may spawn carrying, wielding, and wearing, unless a
    /// level gives it a fixed kit. Rules only (the wiki states it).
    pub gear: Gear,
    /// Its gear as written, resolved once objects are known.
    pub(super) gear_spec: GearSpec,
    /// Presentation-only.
    pub anim: Option<GlyphAnim>,
    /// Presentation-only: how much the glyph glows (bloom), 0 to 1.
    pub glow: f32,
    /// Presentation-only: how shiny its body is (scales, chitin, a wet skin), 0 (fur, cloth,
    /// the default) to 1: the painted highlights on its glyph (#3419).
    pub shine: f32,
    /// Presentation-only: how many separate surfaces of its body catch the light, each a
    /// highlight of its own: 1 smooth, more for scales or mail.
    pub facets: u8,
    /// Presentation-only: its particle placements (`data/particles/`).
    pub particles: Vec<Placement>,
    /// The campaign whose own type it is (`campaigns/<id>/data/creatures/`); `None`
    /// for a shared one. Only that campaign's files may name it.
    pub campaign: Option<String>,
}

#[cfg(test)]
mod immunity_tests {
    use super::*;

    #[test]
    fn immune_ids_split_into_statuses_and_damage_types() {
        let content = super::super::Content::builtin().expect("built-in content");
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (statuses, kinds) =
            immunities(&content, &ids(&["poison", "poisoned", "fire"])).expect("both kinds");
        assert_eq!(statuses, [content.status_id("poisoned").expect("status")]);
        let (poison, fire) = (
            content.damage_type_id("poison"),
            content.damage_type_id("fire"),
        );
        assert_eq!(kinds, [poison.expect("poison"), fire.expect("fire")]);
        let err = immunities(&content, &ids(&["nothing"])).expect_err("unknown");
        assert!(
            err.contains("unknown status or damage type `nothing`"),
            "{err}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::CreatureSpec;

    #[test]
    fn creature_spec_defaults_are_serdes() {
        // The required fields at their empty values; everything else left to serde.
        let text = "id = \"\"\nname = \"\"\nglyph = \"\\u0000\"\nfg = \"#000000\"\nweight = 0\n";
        let parsed: CreatureSpec = toml::from_str(text).expect("a bare creature parses");
        let built = CreatureSpec::default();
        assert_eq!(format!("{parsed:?}"), format!("{built:?}"));
    }
}
