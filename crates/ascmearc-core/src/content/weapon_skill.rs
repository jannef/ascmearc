//! Weapon skills (`assets/data/weapon_skills.toml`): the categories of
//! weapons an actor trains with, ADOM-like;
//! and the fighting styles, after AD&D 2e's *Complete Fighter's
//! Handbook*: skills of how weapons are held and used.
//!
//! - **Skills** come in file order, each with an `id`, a `name` for the Skills screen, a
//!   `phrase` for the message of a value gained ("You feel more skilled *with long blades*."),
//!   a [`Role`] (what uses it), the `curve` of its `auto_at`, and its benefits ([`Benefit`]),
//!   each a curve over value (#2839): 11 numbers are the points at value 0, 10, ..., 100, or
//!   `[value, amount]` pairs; straight between points, rounded down, level after the last (the
//!   regular skills' [`Growth::Curve`]). Value 0 is untrained: no benefits (the bare-hand `die`
//!   aside, which reads 1d3 there: what bare hands roll, not a bonus; #3011).
//! - **Fighting styles** are skills of role [`Role::Style`]: the same values, marks, curve, and
//!   benefits, and a [`Style`]: the [`Grip`] they are fought in (what the hands hold for a blow,
//!   or the kind of attack), or the martial stance (a **stance style**, #3014), and the weapon
//!   skills they are fought with. Fighting with two weapons has its penalties here too
//!   ([`TwoWeapons`]), and so has fighting with two shields ([`TwoShields`]).
//! - **Marks** ([`MarkRules`]): every attempt earns some, a success more, scaled by how the
//!   opponent's level compares with the value (`level_value` of it a level). They gather as the
//!   regular skills' do (#2840): a skill rolls by itself when they reach its **`auto_at`**, a
//!   curve over value per `curve` name (`[auto_at] melee`: 45, 135, 570, ...), and a level-up
//!   roll may be spent on it; a roll adds its result divided by [`WeaponSkillTable::gain`]'s
//!   divisor (`[rolls] gain`).
//!
//! The numbers are rules, never shown in the game: the player sees values, and a marks bar.

use super::{ContentError, SpellMods};
use crate::dice::Dice;
use crate::skills::{Gain, Growth};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The value of one step of the 11-number shorthand of the benefits and `auto_at` (what was a
/// rank, #2828): its numbers are the points at value 0, `STEP`, ..., 100.
pub const STEP: u16 = 10;
/// The last step (value 100, a master's).
const LAST_STEP: usize = 10;
/// How many numbers a benefit's shorthand has, one per step 0 to [`LAST_STEP`].
pub const STEPS: usize = LAST_STEP + 1;

/// The most a two-weapon style's `pair` may make both hands' prices, in percent: four times.
const PAIR_MOST: i32 = 400;

/// Index of a skill in [`WeaponSkillTable::skills`], in file order.
///
/// Ids are assigned in file order when content loads; saves record the content fingerprint to
/// catch a reordering.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WeaponSkillId(pub u8);

/// What uses a skill: a weapon that names it (`melee`, `launcher`, `thrown`), an attack or a
/// a defence that implies it (`unarmed`, `thrown`, `shield_bash`; at most one skill each), a way
/// of fighting (`style`), or the armour worn (`armour`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Weapons wielded in a hand name it (`category`): their blows train it, and its Parry
    /// bonus defends while one is wielded.
    Melee,
    /// Missile weapons name it: their shots train it.
    Launcher,
    /// Every throw trains it, whatever is thrown; things that are only thrown (a rock) name it.
    Thrown,
    /// Bare hands and natural attacks.
    Unarmed,
    /// Bashing with a held shield (the bash attack).
    ShieldBash,
    /// A fighting style: every attack made in its configuration
    /// ([`Style`]) trains it, and its benefits add to the weapon skill's.
    Style,
    /// An armour skill (the spell components design §7): pieces of armour name it
    /// (`armour_skill`); the attacks aimed at its wearer and the wearer's gestured casts train it
    /// (`world/combat/armour_skill.rs`), and it gives only `max_dex`, `protection`, and `hinder`.
    Armour,
}

impl Role {
    pub const ALL: [Role; 7] = [
        Role::Melee,
        Role::Launcher,
        Role::Thrown,
        Role::Unarmed,
        Role::ShieldBash,
        Role::Style,
        Role::Armour,
    ];

    /// Its id in the data file: `shield_bash`.
    pub const fn id(self) -> &'static str {
        match self {
            Role::Melee => "melee",
            Role::Launcher => "launcher",
            Role::Thrown => "thrown",
            Role::Unarmed => "unarmed",
            Role::ShieldBash => "shield_bash",
            Role::Style => "style",
            Role::Armour => "armour",
        }
    }

    /// The role of id `id` in the data file.
    fn from_id(id: &str) -> Result<Role, String> {
        (Role::ALL.into_iter().find(|r| r.id() == id)).ok_or_else(|| format!("unknown role `{id}`"))
    }

    /// Whether no weapon names it and it is used by an attack or a defence of its own, so there
    /// is at most one skill of it.
    pub const fn is_implicit(self) -> bool {
        !matches!(
            self,
            Role::Melee | Role::Launcher | Role::Style | Role::Armour
        )
    }

    /// Whether it is a weapon's skill: one an attack draws on (no style, no armour skill).
    pub const fn attacks(self) -> bool {
        !matches!(self, Role::Style | Role::Armour)
    }

    /// The section of the Skills screen it is listed in (#2841).
    pub const fn section(self) -> Section {
        match self {
            Role::Melee | Role::Unarmed | Role::Launcher | Role::Thrown | Role::ShieldBash => {
                Section::Weapons
            }
            Role::Armour => Section::Armour,
            Role::Style => Section::Styles,
        }
    }
}

/// The sections of the Skills screen a weapon skill or style is listed in, in order, after the
/// regular skills' (the skill scale design §11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// The weapon skills: melee, missile and thrown, shield bashing.
    Weapons,
    /// The armour skills (#2821).
    Armour,
    /// The fighting styles, the caster styles among them.
    Styles,
}

/// How a fighting style is fought: for blows, what the hands hold
/// (which holds for Defence too); else the kind of attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grip {
    /// One one-handed weapon in a hand, every other hand empty (a duelist).
    OneWeapon,
    /// A weapon in each of two hands: both strike (two-weapon fighting).
    TwoWeapons,
    /// A two-handed weapon.
    TwoHanded,
    /// A one-handed weapon and a shield.
    WeaponAndShield,
    /// A shield in each of two hands: every blow is a shield bash (two-shield fighting, #611).
    TwoShields,
    /// Nothing in the hands.
    Unarmed,
    /// Shooting a missile weapon.
    Launcher,
    /// Throwing.
    Thrown,
    /// A spell that rolls to hit at range: a ray or a bolt.
    RangedSpell,
    /// A touch spell that rolls to hit.
    TouchSpell,
    /// A spell that rolls to hit, ray, bolt, or touch, cast in armour that hinders casting
    /// (armour hindering past `[somatic] grip_at`): it comes before the other two.
    ArmouredSpell,
}

impl Grip {
    pub const ALL: &[Grip] = &[
        Grip::OneWeapon,
        Grip::TwoWeapons,
        Grip::TwoHanded,
        Grip::WeaponAndShield,
        Grip::TwoShields,
        Grip::Unarmed,
        Grip::Launcher,
        Grip::Thrown,
        Grip::RangedSpell,
        Grip::TouchSpell,
        Grip::ArmouredSpell,
    ];

    /// Its id in the data file: `weapon_and_shield`.
    pub const fn id(self) -> &'static str {
        match self {
            Grip::OneWeapon => "one_weapon",
            Grip::TwoWeapons => "two_weapons",
            Grip::TwoHanded => "two_handed",
            Grip::WeaponAndShield => "weapon_and_shield",
            Grip::TwoShields => "two_shields",
            Grip::Unarmed => "unarmed",
            Grip::Launcher => "launcher",
            Grip::Thrown => "thrown",
            Grip::RangedSpell => "ranged_spell",
            Grip::TouchSpell => "touch_spell",
            Grip::ArmouredSpell => "armoured_spell",
        }
    }

    /// Whether it is where a spell is cast from (a caster's style; the spell scaling design
    /// §10.2): from afar, up close, or in armour that hinders casting.
    pub const fn casts(self) -> bool {
        matches!(
            self,
            Grip::RangedSpell | Grip::TouchSpell | Grip::ArmouredSpell
        )
    }

    /// Whether a weapon is wielded in it (a Parry benefit adds to the wielded weapon's).
    pub const fn wields(self) -> bool {
        matches!(
            self,
            Grip::OneWeapon | Grip::TwoWeapons | Grip::TwoHanded | Grip::WeaponAndShield
        )
    }

    /// The roles of the weapon skills a style of it may be fought with (`weapons`): none for
    /// bare hands.
    const fn weapon_roles(self) -> &'static [Role] {
        match self {
            Grip::Unarmed
            | Grip::TwoShields
            | Grip::RangedSpell
            | Grip::TouchSpell
            | Grip::ArmouredSpell => &[],
            Grip::Launcher => &[Role::Launcher],
            Grip::Thrown => &[Role::Melee, Role::Thrown],
            _ => &[Role::Melee],
        }
    }
}

/// The roles of the weapon skills a stance style may be fought with: those of blows.
const STANCE_WEAPON_ROLES: &[Role] = &[Role::Unarmed, Role::Melee];

/// A fighting style's configuration: the grip it is fought in, or the martial stance, and the
/// weapon skills it is fought with. Empty `weapons`: any weapon of its grip that no other style
/// of the grip names (a stance style names at least one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    /// The grip it is fought in; `None` for a stance style.
    pub grip: Option<Grip>,
    /// A stance style's martial stance, by id (#3014): it counts for an attack of one of its
    /// `weapons` made in that stance, ahead of any grip's style, and the stance's trade counts
    /// only with them (`world/combat/stance_style.rs`). The one home of a martial stance's
    /// weapons.
    pub stance: Option<String>,
    pub weapons: Vec<WeaponSkillId>,
    /// A style of grip [`Grip::TwoWeapons`] only: the percent of both hands' prices together that
    /// one attack with a weapon in each hand costs, by value (#2834 §9); none: 100.
    pub pair: Option<Growth>,
}

impl Style {
    /// Whether it is a caster style: of a grip a spell is cast from ([`Grip::casts`]).
    pub fn casts(&self) -> bool {
        self.grip.is_some_and(Grip::casts)
    }

    /// The percent of both hands' prices that an attack in it costs at `value` ([`Style::pair`]).
    pub fn pair_percent(&self, value: u16) -> u32 {
        (self.pair.as_ref()).map_or(100, |g| u32::try_from(g.at(value)).unwrap_or(100))
    }
}

/// Fighting with a weapon in each hand: both hands strike each
/// melee attack, the main hand's blow with `main` to hit and the off hand's with `off`. A style
/// eases them (`ease_main`, `ease_off`), never past 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoWeapons {
    pub main: i32,
    pub off: i32,
}

impl TwoWeapons {
    /// D&D's: −4 for the main hand, −8 for a light weapon in the off hand.
    pub const DEFAULT: TwoWeapons = TwoWeapons { main: -4, off: -8 };

    /// `penalty` (`main` or `off`) eased by `ease`, never past 0.
    pub fn eased(penalty: i32, ease: u8) -> i32 {
        (penalty + i32::from(ease)).min(0)
    }
}

impl Default for TwoWeapons {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Fighting with a shield in each hand (#611): every blow is a
/// shield bash, at `to_hit` (a penalty), and each attack `slow` percent dearer. The style eases
/// each (`ease_bash`, `ease_slow`), never past nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TwoShields {
    pub to_hit: i32,
    pub slow: u8,
}

impl TwoShields {
    pub const DEFAULT: TwoShields = TwoShields {
        to_hit: -6,
        slow: 50,
    };

    /// A percent bane (`slow`) eased by `ease` points, never below 0.
    pub fn eased(bane: u8, ease: u32) -> u32 {
        u32::from(bane).saturating_sub(ease)
    }
}

impl Default for TwoShields {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Spells that roll to hit (Sniper): how far is far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellAttacks {
    /// From this many cells away (the larger of the two distances) a ranged spell's far
    /// benefits (`far_to_hit`, `far_threat`) apply.
    pub far: u8,
}

impl SpellAttacks {
    pub const DEFAULT: SpellAttacks = SpellAttacks { far: 5 };
}

impl Default for SpellAttacks {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What a value in a skill gives (rules only, never shown). Benefits of several skills add up
/// ([`Benefit::plus`]): a fighting style's stack on a weapon's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Benefit {
    /// Added to the to-hit of attacks with it.
    pub to_hit: i32,
    /// Added to every roll of their damage.
    pub damage: i32,
    /// Added to the wielded weapon's Parry bonus (the Parry category of Defence).
    pub parry: i32,
    /// Added to a held shield's Shield bonus (the Shield category).
    pub shield: i32,
    /// How many natural rolls lower a critical threatens from.
    pub threat: u8,
    /// Added to a confirmed critical's damage multiplier (never past ×5).
    pub crit: u8,
    /// Percent off the attack's cost (`melee`, `shoot`, `throw`).
    pub speed: u8,
    /// Percent off the cost of reloading (`reload`).
    pub reload: u8,
    /// Points off the main hand's penalty for fighting with two weapons ([`TwoWeapons`]).
    pub ease_main: u8,
    /// Points off the off hand's penalty for fighting with two weapons.
    pub ease_off: u8,
    /// The chance in percent of a shield bash after a blow that hits (weapon and shield; with
    /// two shields, the other shield's).
    pub bash: u8,
    /// Points off the to-hit penalty of fighting with two shields ([`TwoShields`]).
    pub ease_bash: u8,
    /// Percent points off the slowness of fighting with two shields.
    pub ease_slow: u8,
    /// Percent of a shield's slowness ([`crate::content::Shields`]) taken off the blows and
    /// throws beside it (Sword and Board).
    pub ease_shield: u8,
    /// Added to the to-hit of a ranged spell at a target [`SpellAttacks::far`] or more away.
    pub far_to_hit: i32,
    /// Added to the threat widening of a ranged spell at such a target.
    pub far_threat: u8,
    /// An armour skill's: percent off the hindrance of each worn piece that names it
    /// (`world/magic/hindrance.rs`).
    pub hinder: u8,
    /// A Toucher's spells (a touch that rolls to hit): added to every roll (the dice hook).
    pub bonus: i32,
    /// A Sniper's spells (a ray or a bolt that rolls to hit): cells farther (the reach hook).
    pub cells: i32,
    /// Added to the sneak multiplier of attacks with it (a weapon skill's, never a style's;
    /// `World::sneak_multiplier`).
    pub sneak: u8,
    /// An armour skill's: added to the Dexterity cap of each worn piece that names it.
    pub max_dex: u8,
    /// An armour skill's: Protection while the body armour worn names it.
    pub protection: i32,
    /// The skill of bare hands': the sides of the one die bare hands and kicks roll (0: not
    /// given, bare hands' own 1d3; `Actor::fist_sides`, #3011).
    pub die: u8,
}

impl Benefit {
    /// Both benefits together.
    pub fn plus(self, other: Benefit) -> Benefit {
        Benefit {
            to_hit: self.to_hit + other.to_hit,
            damage: self.damage + other.damage,
            parry: self.parry + other.parry,
            shield: self.shield + other.shield,
            threat: self.threat.saturating_add(other.threat),
            crit: self.crit.saturating_add(other.crit),
            speed: self.speed.saturating_add(other.speed),
            reload: self.reload.saturating_add(other.reload),
            ease_main: self.ease_main.saturating_add(other.ease_main),
            ease_off: self.ease_off.saturating_add(other.ease_off),
            bash: self.bash.saturating_add(other.bash).min(100),
            ease_bash: self.ease_bash.saturating_add(other.ease_bash),
            ease_slow: self.ease_slow.saturating_add(other.ease_slow),
            ease_shield: self.ease_shield.saturating_add(other.ease_shield).min(100),
            far_to_hit: self.far_to_hit + other.far_to_hit,
            far_threat: self.far_threat.saturating_add(other.far_threat),
            hinder: self.hinder.saturating_add(other.hinder).min(100),
            bonus: self.bonus + other.bonus,
            cells: self.cells + other.cells,
            sneak: self.sneak.saturating_add(other.sneak),
            max_dex: self.max_dex.saturating_add(other.max_dex),
            protection: self.protection + other.protection,
            die: self.die.max(other.die),
        }
    }

    /// What it does to a spell through the spell hooks (`content/spell_mod.rs`; a caster
    /// style's rank): `bonus` and `cells` one to one. Its `to_hit` and `threat` are the attack
    /// roll's.
    pub fn spell_mods(&self) -> SpellMods {
        SpellMods {
            bonus: self.bonus,
            cells: self.cells,
            ..SpellMods::default()
        }
    }

    /// This benefit for a spell at a target `distance` cells away: the far benefits added at
    /// [`SpellAttacks::far`] or more.
    pub fn at_distance(self, distance: i32, spells: SpellAttacks) -> Benefit {
        if distance < i32::from(spells.far) {
            return self;
        }
        Benefit {
            to_hit: self.to_hit + self.far_to_hit,
            threat: self.threat.saturating_add(self.far_threat),
            ..self
        }
    }

    /// `cost` with `percent` taken off, rounded down (never below 1).
    pub fn saving(cost: u32, percent: u8) -> u32 {
        let percent = u32::from(percent.min(100));
        (cost * (100 - percent) / 100).max(1)
    }
}

/// How marks are earned (ADOM-like): `attempt` for every use, `hit` more for a success (a hit, a
/// blow blocked), scaled by `100 + per_level × (opponent's level − value ÷ level_value)` percent
/// (the division rounded down), kept within 0 and 100 ([`MOST_PERCENT`]), rounded to the nearest
/// mark (halves up): fewer against weak opponents and as the value rises, never more than the
/// full marks against strong ones (#1095).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkRules {
    pub attempt: u32,
    pub hit: u32,
    pub per_level: u32,
    /// The value that weighs as one level against the opponent's (10: what was a rank).
    pub level_value: u16,
    /// An armour skill's marks from a gestured cast weigh the spell's difficulty less this as
    /// the opponent's level (never below 0; the spell components design §7.2).
    pub spell_from: u8,
}

/// The most percent of its base marks a use earns, however strong the opponent (#1095).
pub const MOST_PERCENT: u32 = 100;

impl MarkRules {
    /// The percent of the base marks a use earns against an opponent of `level` at `value`.
    pub fn percent(&self, level: u32, value: u16) -> u32 {
        let difference = i64::from(level) - i64::from(value / self.level_value.max(1));
        let percent = 100 + i64::from(self.per_level) * difference;
        percent.clamp(0, i64::from(MOST_PERCENT)) as u32
    }

    /// The opponent's level a cast of a spell of `difficulty` weighs as, for an armour skill's
    /// marks: the difficulty less `spell_from`, never below 0.
    pub fn spell_level(&self, difficulty: u8) -> u32 {
        u32::from(difficulty.saturating_sub(self.spell_from))
    }

    /// Marks for one use at `value` against an opponent of `level`: a `success` (a hit, a blow
    /// blocked) or not.
    pub fn earned(&self, success: bool, level: u32, value: u16) -> u32 {
        let base = self.attempt + if success { self.hit } else { 0 };
        (base * self.percent(level, value) + 50) / 100
    }
}

/// A skill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponSkillDef {
    pub id: String,
    /// As the Skills screen lists it: `Long blades`.
    pub name: String,
    /// What "You feel more skilled ..." says of it: `with long blades`.
    pub phrase: String,
    pub role: Role,
    /// A fighting style's configuration (`Some` exactly for [`Role::Style`]).
    pub style: Option<Style>,
    /// The name of its `auto_at` curve (a key of the file's `[auto_at]`).
    pub curve: String,
    /// The marks at which it rolls by itself, a curve over value (`[auto_at]`, by `curve`).
    pub auto_at: Growth,
    /// Its benefits: each a field of [`Benefit`] (an index in [`FIELDS`]) and its curve over
    /// value; a field left out gives 0.
    benefits: Vec<(u8, Growth)>,
    /// No choice for a talent (Stylist) until its owner holds it (`hidden = true`: Two Shields,
    /// #611; `talent::may_take`). Every unheld skill is unlisted (#2840).
    pub hidden: bool,
    /// What an attack of its role costs instead of the action's (an implicit role's only, #2834):
    /// a blow with bare hands (unarmed), a throw of a throwing weapon (thrown), a shield bash.
    pub attack_cost: Option<u32>,
}

impl WeaponSkillDef {
    /// Whether it is a fighting style.
    pub fn is_style(&self) -> bool {
        self.role == Role::Style
    }

    /// Whether it is an armour skill.
    pub fn is_armour(&self) -> bool {
        self.role == Role::Armour
    }

    /// The values its benefits' curves have a point at, ascending, each once: 0, 10, ..., 100
    /// for the shorthand, and any pair's value (what the wiki's tables have a row for).
    pub fn points(&self) -> Vec<u16> {
        let mut points: Vec<u16> = (self.benefits.iter())
            .flat_map(|(_, growth)| match growth {
                Growth::Curve(points) => points.iter().map(|&(x, _)| x).collect(),
                Growth::Steps { at, .. } => at.clone(),
            })
            .collect();
        points.sort_unstable();
        points.dedup();
        points
    }

    /// What value `value` gives: each benefit's curve read there.
    pub fn benefit(&self, value: u16) -> Benefit {
        let mut benefit = Benefit::default();
        for (field, growth) in &self.benefits {
            (FIELDS[usize::from(*field)].set)(&mut benefit, growth.at(value));
        }
        benefit
    }
}

/// Which skills starting values may name: weapon skills (races, classes), fighting styles
/// (classes' `styles`), or either (creatures).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ranked {
    Weapons,
    Styles,
    Any,
}

/// Every skill, and how marks are earned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WeaponSkillTable {
    skills: Vec<WeaponSkillDef>,
    marks: Option<MarkRules>,
    /// The `auto_at` curves by name, as the file gives them.
    auto_at: BTreeMap<String, Growth>,
    /// What a roll adds by the value (`[rolls] gain`).
    gain: Gain,
    two_weapons: TwoWeapons,
    two_shields: TwoShields,
    spell_attacks: SpellAttacks,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillFile {
    marks: MarkRules,
    auto_at: BTreeMap<String, ListSpec>,
    #[serde(default)]
    rolls: Rolls,
    #[serde(default)]
    two_weapons: TwoWeapons,
    #[serde(default)]
    two_shields: TwoShields,
    #[serde(default)]
    spell_attacks: SpellAttacks,
    skill: Vec<SkillSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillSpec {
    id: String,
    name: String,
    phrase: String,
    role: String,
    grip: Option<Grip>,
    stance: Option<String>,
    weapons: Option<Vec<String>>,
    pair: Option<ListSpec>,
    curve: String,
    to_hit: Option<ListSpec>,
    damage: Option<ListSpec>,
    parry: Option<ListSpec>,
    shield: Option<ListSpec>,
    threat: Option<ListSpec>,
    crit: Option<ListSpec>,
    speed: Option<ListSpec>,
    reload: Option<ListSpec>,
    ease_main: Option<ListSpec>,
    ease_off: Option<ListSpec>,
    bash: Option<ListSpec>,
    ease_bash: Option<ListSpec>,
    ease_slow: Option<ListSpec>,
    ease_shield: Option<ListSpec>,
    far_to_hit: Option<ListSpec>,
    far_threat: Option<ListSpec>,
    hinder: Option<ListSpec>,
    bonus: Option<ListSpec>,
    cells: Option<ListSpec>,
    sneak: Option<ListSpec>,
    max_dex: Option<ListSpec>,
    protection: Option<ListSpec>,
    die: Option<ListSpec>,
    #[serde(default)]
    hidden: bool,
    attack_cost: Option<u32>,
}

/// `[rolls]`: what a roll on a weapon skill or style adds by its value (the level-up and the
/// automatic rolls are otherwise the regular skills', `data/skills.toml`).
#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rolls {
    gain: Gain,
}

/// One benefit as the file gives it: the 11-number shorthand, the points at value 0, 10, ...,
/// 100, or `[value, amount]` pairs, the first at 0 (#2839).
#[derive(Deserialize)]
#[serde(untagged)]
enum ListSpec {
    Shorthand(Vec<i32>),
    Pairs(Vec<(u16, i32)>),
}

impl ListSpec {
    /// Its curve over value, checked: a shorthand of [`STEPS`] numbers; pairs as
    /// [`Growth::curve`] asks; each amount 0 to 255 where the field is `small`.
    fn growth(&self, field: &str, small: bool) -> Result<Growth, String> {
        let points: Vec<(u16, i32)> = match self {
            ListSpec::Shorthand(numbers) => {
                if numbers.len() != STEPS {
                    return Err(format!(
                        "`{field}` needs {STEPS} numbers, one per value 0, 10, ..., 100, or \
                         `[value, amount]` pairs, not {}",
                        numbers.len()
                    ));
                }
                (0..)
                    .step_by(usize::from(STEP))
                    .zip(numbers.iter().copied())
                    .collect()
            }
            ListSpec::Pairs(pairs) => pairs.clone(),
        };
        // Read straight between points, so within the points' amounts.
        if small && points.iter().any(|&(_, a)| u8::try_from(a).is_err()) {
            return Err(format!("`{field}`: each step's number is 0 to 255"));
        }
        Growth::curve(points).map_err(|e| format!("`{field}`: a list of pairs {e}"))
    }
}

/// A field of [`Benefit`]: its name in the file, whether it is held in a `u8` (a percent, a
/// roll, points: 0 to 255), its list in a [`SkillSpec`], and how an amount is written into it.
struct Field {
    id: &'static str,
    small: bool,
    given: fn(&SkillSpec) -> &Option<ListSpec>,
    set: fn(&mut Benefit, i32),
}

/// A `small` field's amount, which the loader keeps within 0 to 255.
fn small(amount: i32) -> u8 {
    u8::try_from(amount).unwrap_or_default()
}

/// Every field of [`Benefit`], in the order a skill's benefits are kept.
const FIELDS: [Field; 23] = [
    Field {
        id: "to_hit",
        small: false,
        given: |s| &s.to_hit,
        set: |b, a| b.to_hit = a,
    },
    Field {
        id: "damage",
        small: false,
        given: |s| &s.damage,
        set: |b, a| b.damage = a,
    },
    Field {
        id: "parry",
        small: false,
        given: |s| &s.parry,
        set: |b, a| b.parry = a,
    },
    Field {
        id: "shield",
        small: false,
        given: |s| &s.shield,
        set: |b, a| b.shield = a,
    },
    Field {
        id: "threat",
        small: true,
        given: |s| &s.threat,
        set: |b, a| b.threat = small(a),
    },
    Field {
        id: "crit",
        small: true,
        given: |s| &s.crit,
        set: |b, a| b.crit = small(a),
    },
    Field {
        id: "speed",
        small: true,
        given: |s| &s.speed,
        set: |b, a| b.speed = small(a),
    },
    Field {
        id: "reload",
        small: true,
        given: |s| &s.reload,
        set: |b, a| b.reload = small(a),
    },
    Field {
        id: "ease_main",
        small: true,
        given: |s| &s.ease_main,
        set: |b, a| b.ease_main = small(a),
    },
    Field {
        id: "ease_off",
        small: true,
        given: |s| &s.ease_off,
        set: |b, a| b.ease_off = small(a),
    },
    Field {
        id: "bash",
        small: true,
        given: |s| &s.bash,
        set: |b, a| b.bash = small(a),
    },
    Field {
        id: "ease_bash",
        small: true,
        given: |s| &s.ease_bash,
        set: |b, a| b.ease_bash = small(a),
    },
    Field {
        id: "ease_slow",
        small: true,
        given: |s| &s.ease_slow,
        set: |b, a| b.ease_slow = small(a),
    },
    Field {
        id: "ease_shield",
        small: true,
        given: |s| &s.ease_shield,
        set: |b, a| b.ease_shield = small(a),
    },
    Field {
        id: "far_to_hit",
        small: false,
        given: |s| &s.far_to_hit,
        set: |b, a| b.far_to_hit = a,
    },
    Field {
        id: "far_threat",
        small: true,
        given: |s| &s.far_threat,
        set: |b, a| b.far_threat = small(a),
    },
    Field {
        id: "hinder",
        small: true,
        given: |s| &s.hinder,
        set: |b, a| b.hinder = small(a),
    },
    Field {
        id: "bonus",
        small: false,
        given: |s| &s.bonus,
        set: |b, a| b.bonus = a,
    },
    Field {
        id: "cells",
        small: false,
        given: |s| &s.cells,
        set: |b, a| b.cells = a,
    },
    Field {
        id: "sneak",
        small: true,
        given: |s| &s.sneak,
        set: |b, a| b.sneak = small(a),
    },
    Field {
        id: "max_dex",
        small: true,
        given: |s| &s.max_dex,
        set: |b, a| b.max_dex = small(a),
    },
    Field {
        id: "protection",
        small: false,
        given: |s| &s.protection,
        set: |b, a| b.protection = a,
    },
    Field {
        id: "die",
        small: true,
        given: |s| &s.die,
        set: |b, a| b.die = small(a),
    },
];

impl SkillSpec {
    /// Its `pair` curve, checked: only on a style of grip `two_weapons`, every point a percent
    /// of 1 to [`PAIR_MOST`].
    fn pair<E>(&self, err: impl Fn(String) -> E) -> Result<Option<Growth>, E> {
        let Some(list) = &self.pair else {
            return Ok(None);
        };
        if self.grip != Some(Grip::TwoWeapons) {
            return Err(err("`pair` is for a style of grip `two_weapons`".into()));
        }
        let growth = list.growth("pair", false).map_err(&err)?;
        let points = match &growth {
            Growth::Curve(points) => points.clone(),
            Growth::Steps { .. } => Vec::new(),
        };
        if points.iter().any(|&(_, p)| !(1..=PAIR_MOST).contains(&p)) {
            return Err(err(format!(
                "`pair`: each point is a percent of 1 to {PAIR_MOST}"
            )));
        }
        Ok(Some(growth))
    }

    /// The benefits of a skill of `role`, each given field's index in [`FIELDS`] and its curve;
    /// a benefit the role (a style: its grip) does not use is refused.
    fn benefits(&self, role: Role) -> Result<Vec<(u8, Growth)>, String> {
        let grip = self.grip;
        let is = |g: Grip| grip == Some(g);
        // A caster style never quickens a cast (a caster grip).
        let casts = grip.is_some_and(Grip::casts);
        let armour = role == Role::Armour;
        let used = |field: &str| match field {
            // An armour skill gives what armour does, and nothing else does.
            "max_dex" | "protection" | "hinder" => armour,
            _ if armour => false,
            "speed" => !casts,
            // A stance style may be fought with a staff.
            "parry" => {
                role == Role::Melee || grip.is_some_and(Grip::wields) || self.stance.is_some()
            }
            "shield" | "bash" => is(Grip::WeaponAndShield) || is(Grip::TwoShields),
            "reload" => role == Role::Launcher || is(Grip::Launcher),
            "ease_main" | "ease_off" => is(Grip::TwoWeapons),
            "ease_bash" | "ease_slow" => is(Grip::TwoShields),
            "ease_shield" => is(Grip::WeaponAndShield),
            "far_to_hit" | "far_threat" => is(Grip::RangedSpell),
            // The caster styles: a ray's or a bolt's reach (Sniper), a touch's roll (Toucher).
            "bonus" => is(Grip::TouchSpell),
            "cells" => is(Grip::RangedSpell),
            // The attack's weapon skill steps the sneak multiplier, never its style.
            "sneak" => role != Role::Style,
            // Bare hands' die grows with the skill of bare hands alone (#3011).
            "die" => role == Role::Unarmed,
            _ => true,
        };
        let mut benefits = Vec::new();
        for (i, field) in FIELDS.iter().enumerate() {
            let Some(list) = (field.given)(self) else {
                continue;
            };
            let growth = list.growth(field.id, field.small)?;
            // Straight between points of 1 side or more reads 1 or more: a die always has sides.
            if field.id == "die"
                && let Growth::Curve(points) = &growth
                && points.iter().any(|&(_, sides)| sides < 1)
            {
                return Err("`die`: each point is 1 side or more".into());
            }
            if !used(field.id) {
                return Err(match grip {
                    Some(grip) => format!(
                        "`{}` does nothing for a style of grip `{}`",
                        field.id,
                        grip.id()
                    ),
                    None => format!(
                        "`{}` does nothing for a skill of role `{}`",
                        field.id,
                        role.id()
                    ),
                });
            }
            benefits.push((i as u8, growth));
        }
        Ok(benefits)
    }
}

impl WeaponSkillTable {
    /// Parses `data/weapon_skills.toml`.
    pub(super) fn parse(file: &str, text: &str) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let parsed: SkillFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let marks = parsed.marks;
        // `MarkRules::earned` multiplies a use's marks by a percent (at most 100) in a `u32`.
        let most = (u32::MAX - 50) / MOST_PERCENT;
        if marks
            .attempt
            .checked_add(marks.hit)
            .is_none_or(|m| m > most)
        {
            return Err(err(format!(
                "marks: `attempt` and `hit` together must be at most {most}"
            )));
        }
        if marks.level_value == 0 {
            return Err(err("marks: `level_value` must be 1 or more".into()));
        }
        let two = parsed.two_weapons;
        let shields = parsed.two_shields;
        let mut auto_at = BTreeMap::new();
        for (name, list) in parsed.auto_at {
            let field = format!("auto_at.{name}");
            let growth = list.growth(&field, false).map_err(&err)?;
            // Straight between points of 1 or more reads 1 or more: no skill rolls on nothing.
            if let Growth::Curve(points) = &growth
                && points.iter().any(|&(_, marks)| marks < 1)
            {
                return Err(err(format!("`{field}`: each point is 1 mark or more")));
            }
            auto_at.insert(name, growth);
        }
        parsed.rolls.gain.check().map_err(&err)?;
        if parsed.skill.len() > usize::from(u8::MAX) {
            return Err(err("too many skills".into()));
        }
        let mut skills: Vec<WeaponSkillDef> = Vec::new();
        // Each style's weapons by name, resolved once every skill is known.
        let mut weapons: Vec<Vec<String>> = Vec::new();
        for spec in parsed.skill {
            let id = &spec.id;
            let skill_err = |m: String| err(format!("skill `{id}`: {m}"));
            if skills.iter().any(|s| &s.id == id) {
                return Err(err(format!("duplicate skill id `{id}`")));
            }
            let role = Role::from_id(&spec.role).map_err(skill_err)?;
            if role.is_implicit() && skills.iter().any(|s| s.role == role) {
                return Err(skill_err(format!(
                    "there is already a skill of role `{}`, and it can only have one",
                    role.id()
                )));
            }
            let pair = spec.pair(skill_err)?;
            let style = match (role, spec.grip, &spec.stance) {
                (Role::Style, Some(_), Some(_)) => {
                    return Err(skill_err(
                        "a style is fought in a `grip` or a `stance`: one of them".into(),
                    ));
                }
                (Role::Style, None, None) => {
                    return Err(skill_err(
                        "a fighting style needs its `grip` (or a `stance`)".into(),
                    ));
                }
                (Role::Style, grip, stance) => Some(Style {
                    grip,
                    stance: stance.clone(),
                    weapons: Vec::new(),
                    pair,
                }),
                (_, Some(_), _) => {
                    return Err(skill_err(
                        "`grip` is for fighting styles (`role = \"style\"`)".into(),
                    ));
                }
                (_, None, Some(_)) => {
                    return Err(skill_err(
                        "`stance` is for fighting styles (`role = \"style\"`)".into(),
                    ));
                }
                (_, None, None) if spec.weapons.is_some() => {
                    return Err(skill_err(
                        "`weapons` is for fighting styles (`role = \"style\"`)".into(),
                    ));
                }
                (_, None, None) => None,
            };
            let curve = (auto_at.get(&spec.curve).cloned())
                .ok_or_else(|| skill_err(format!("unknown curve `{}`", spec.curve)))?;
            let benefits = spec.benefits(role).map_err(skill_err)?;
            if let Some(cost) = spec.attack_cost {
                if !role.is_implicit() {
                    return Err(skill_err(
                        "`attack_cost` is for the skills of bare hands, throws, and shield bashes \
                         (`unarmed`, `thrown`, `shield_bash`)"
                            .into(),
                    ));
                }
                if !super::COSTS.contains(&cost) {
                    return Err(skill_err(format!(
                        "`attack_cost = {cost}` must be within {} and {}",
                        super::COSTS.start(),
                        super::COSTS.end()
                    )));
                }
            }
            let (hidden, attack_cost) = (spec.hidden, spec.attack_cost);
            weapons.push(spec.weapons.unwrap_or_default());
            skills.push(WeaponSkillDef {
                id: spec.id,
                name: spec.name,
                phrase: spec.phrase,
                role,
                style,
                curve: spec.curve,
                auto_at: curve,
                benefits,
                hidden,
                attack_cost,
            });
        }
        let mut table = Self {
            skills,
            marks: Some(marks),
            auto_at,
            gain: parsed.rolls.gain,
            two_weapons: two,
            two_shields: shields,
            spell_attacks: parsed.spell_attacks,
        };
        table.resolve_styles(&weapons).map_err(err)?;
        Ok(table)
    }

    /// Resolves each style's `weapons` (by name, one list per skill in file order): weapon
    /// skills of the roles its grip fights with (a stance style's: blows', at least one), each
    /// once. Within a grip, at most one style names none (it takes the rest), and no weapon skill
    /// is named by two; a martial stance has at most one style.
    fn resolve_styles(&mut self, weapons: &[Vec<String>]) -> Result<(), String> {
        for (i, names) in weapons.iter().enumerate() {
            let Some(fought) = self.skills[i].style.as_ref() else {
                continue;
            };
            let (grip, stance) = (fought.grip, fought.stance.clone());
            let roles = grip.map_or(STANCE_WEAPON_ROLES, Grip::weapon_roles);
            let style = self.skills[i].id.clone();
            let mut ids = Vec::new();
            for name in names {
                let id = (self.id(name)).ok_or_else(|| {
                    format!("style `{style}`: `weapons`: unknown weapon skill `{name}`")
                })?;
                if !roles.contains(&self.skill(id).role) {
                    return Err(match grip {
                        Some(grip) => format!(
                            "style `{style}`: `weapons`: `{name}` is no weapon skill a style of \
                             grip `{}` is fought with",
                            grip.id()
                        ),
                        None => format!(
                            "style `{style}`: `weapons`: `{name}` is no weapon skill of blows"
                        ),
                    });
                }
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if let Some(stance) = stance {
                if ids.is_empty() {
                    return Err(format!(
                        "style `{style}`: a stance style names the `weapons` it is fought with"
                    ));
                }
                let twice = (self.skills[..i].iter()).find(|o| {
                    o.style
                        .as_ref()
                        .is_some_and(|s| s.stance.as_ref() == Some(&stance))
                });
                if let Some(other) = twice {
                    return Err(format!(
                        "styles `{}` and `{style}` are both fought in stance `{stance}`: one \
                         stance, one style",
                        other.id
                    ));
                }
            }
            let Some(grip) = grip else {
                if let Some(s) = self.skills[i].style.as_mut() {
                    s.weapons = ids;
                }
                continue;
            };
            for other in &self.skills[..i] {
                let Some(theirs) = other.style.as_ref().filter(|s| s.grip == Some(grip)) else {
                    continue;
                };
                let clash = if ids.is_empty() {
                    theirs.weapons.is_empty()
                } else {
                    ids.iter().any(|id| theirs.weapons.contains(id))
                };
                if clash {
                    return Err(format!(
                        "styles `{}` and `{style}` are both fought with the same weapons in \
                         grip `{}`: one configuration, one style",
                        other.id,
                        grip.id()
                    ));
                }
            }
            if let Some(s) = self.skills[i].style.as_mut() {
                s.weapons = ids;
            }
        }
        Ok(())
    }

    /// Whether there are no skills (content without the file).
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Every skill, in file order.
    pub fn skills(&self) -> &[WeaponSkillDef] {
        &self.skills
    }

    /// Every skill with its id, in file order.
    pub fn ids(&self) -> impl Iterator<Item = (WeaponSkillId, &WeaponSkillDef)> {
        (self.skills.iter().enumerate()).map(|(i, s)| (WeaponSkillId(i as u8), s))
    }

    /// Every fighting style with its id and configuration, in file order.
    pub fn styles(&self) -> impl Iterator<Item = (WeaponSkillId, &WeaponSkillDef, &Style)> {
        self.ids()
            .filter_map(|(id, s)| s.style.as_ref().map(|style| (id, s, style)))
    }

    pub fn skill(&self, id: WeaponSkillId) -> &WeaponSkillDef {
        &self.skills[usize::from(id.0)]
    }

    /// The skill with data id `name`.
    pub fn id(&self, name: &str) -> Option<WeaponSkillId> {
        self.ids().find(|(_, s)| s.id == name).map(|(id, _)| id)
    }

    /// The skill of an implicit role ([`Role::is_implicit`]): bare hands, throws, shields.
    pub fn of_role(&self, role: Role) -> Option<WeaponSkillId> {
        self.ids().find(|(_, s)| s.role == role).map(|(id, _)| id)
    }

    /// The fighting style of `grip` fought with weapons of skills `weapons` (those in the hands,
    /// the launcher's, what is thrown): the style of the grip that names every one of them,
    /// else the one that names none.
    pub fn style_for(&self, grip: Grip, weapons: &[WeaponSkillId]) -> Option<WeaponSkillId> {
        let of_grip = || self.styles().filter(move |(_, _, s)| s.grip == Some(grip));
        let named = of_grip().find(|(_, _, s)| {
            !weapons.is_empty()
                && !s.weapons.is_empty()
                && weapons.iter().all(|w| s.weapons.contains(w))
        });
        (named.or_else(|| of_grip().find(|(_, _, s)| s.weapons.is_empty()))).map(|(id, ..)| id)
    }

    /// The stance style of the martial stance of id `stance`, if one names it (#3014).
    pub fn stance_style(&self, stance: &str) -> Option<(WeaponSkillId, &Style)> {
        (self.styles())
            .find(|(_, _, s)| s.stance.as_deref() == Some(stance))
            .map(|(id, _, s)| (id, s))
    }

    /// The penalties for fighting with two weapons.
    pub fn two_weapons(&self) -> TwoWeapons {
        self.two_weapons
    }

    /// The banes of fighting with two shields (`[two_shields]`, else [`TwoShields::DEFAULT`]).
    pub fn two_shields(&self) -> TwoShields {
        self.two_shields
    }

    /// How far is far for a ranged spell's far benefits.
    pub fn spell_attacks(&self) -> SpellAttacks {
        self.spell_attacks
    }

    /// How marks are earned; `None` without skills.
    pub fn marks(&self) -> Option<&MarkRules> {
        self.marks.as_ref()
    }

    /// The `auto_at` curves by name.
    pub fn auto_at_curves(&self) -> &BTreeMap<String, Growth> {
        &self.auto_at
    }

    /// What a roll on a weapon skill or style adds by its value (`[rolls] gain`).
    pub fn gain(&self) -> &Gain {
        &self.gain
    }

    /// What value `value` of skill `id` gives: each benefit's curve read there
    /// ([`WeaponSkillDef::benefit`]).
    pub fn benefit(&self, id: WeaponSkillId, value: u16) -> Benefit {
        self.skills
            .get(usize::from(id.0))
            .map_or_else(Benefit::default, |s| s.benefit(value))
    }

    /// The marks at which skill `id` at `value` rolls by itself (its `auto_at` curve read
    /// there; at least 1).
    pub fn auto_at(&self, id: WeaponSkillId, value: u16) -> u32 {
        (self.skills.get(usize::from(id.0))).map_or(1, |s| {
            u32::try_from(s.auto_at.at(value)).unwrap_or(1).max(1)
        })
    }

    /// Starting values as a race, a class, or a creature gives them (`{ long_blades = 20,
    /// shield_bash = "1d11+9" }`), in skill order: every skill known and of the kind `ranked`
    /// allows (a roll is kept within 0 to [`MAX_VALUE`](crate::skills::MAX_VALUE) where it is
    /// used).
    pub(super) fn starting_values(
        &self,
        data: &BTreeMap<String, Dice>,
        ranked: Ranked,
    ) -> Result<Vec<(WeaponSkillId, Dice)>, String> {
        let mut ranks = Vec::new();
        for (name, &dice) in data {
            let id = self.id(name).ok_or_else(|| {
                format!("unknown weapon skill `{name}` (data/weapon_skills.toml)")
            })?;
            match (ranked, self.skill(id).is_style()) {
                (Ranked::Weapons, true) => {
                    return Err(format!(
                        "`{name}` is a fighting style: classes give styles in `styles`"
                    ));
                }
                (Ranked::Styles, false) => {
                    return Err(format!(
                        "`{name}` is a weapon skill, not a fighting style: give it in \
                         `weapon_skills`"
                    ));
                }
                _ => {}
            }
            ranks.push((id, dice));
        }
        ranks.sort_by_key(|&(id, _)| id);
        Ok(ranks)
    }
}

impl super::RulesFile for WeaponSkillTable {
    const PATH: &'static str = "data/weapon_skills.toml";

    fn parse(path: &str, text: &str, _content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKS: &str = "[marks]\nattempt = 1\nhit = 2\nper_level = 20\nlevel_value = 10\n\
                         spell_from = 8\n\
                         [auto_at]\nmelee = [15, 30, 60, 120, 240, 480, 960, 1920, 3840, 7680, 9000]\n";

    fn skill(id: &str, role: &str, extra: &str) -> String {
        format!(
            "[[skill]]\nid = \"{id}\"\nname = \"{id}\"\nphrase = \"with {id}\"\nrole = \
             \"{role}\"\ncurve = \"melee\"\n{extra}\n"
        )
    }

    fn parse(text: &str) -> Result<WeaponSkillTable, String> {
        WeaponSkillTable::parse("w", text).map_err(|e| e.message)
    }

    /// `auto_at` (#2840): a skill's curve read at its value, straight between the points at
    /// each ten, level after 100.
    #[test]
    fn auto_at_reads_the_skills_curve_straight_between_its_points() {
        let table = parse(&format!("{MARKS}{}", skill("staves", "melee", ""))).expect("valid");
        let staves = table.id("staves").expect("staves");
        // MARKS's melee curve: 15 at 0, ..., 7680 at 90, 9000 at 100.
        assert_eq!(
            [0, 5, 90, 95, 100, 999].map(|v| table.auto_at(staves, v)),
            [15, 22, 7680, 8340, 9000, 9000]
        );
    }

    #[test]
    fn the_builtin_table_loads() {
        let text = include_str!("../../../../assets/data/weapon_skills.toml");
        let table = parse(text).expect("valid");
        let id = |name: &str| table.id(name).expect(name);
        for role in Role::ALL.into_iter().filter(|r| r.is_implicit()) {
            assert!(table.of_role(role).is_some(), "{role:?}");
        }
        let long = id("long_blades");
        assert!(table.auto_at(id("bows"), 0) < table.auto_at(long, 0));
        // `gain`: whole below 50, then a half, a quarter, a fifth, a tenth.
        let gain = table.gain();
        assert_eq!(
            [0, 49, 50, 69, 70, 89, 90, 99, 100, 500].map(|v| gain.divisor(v)),
            [1, 1, 2, 2, 4, 4, 5, 5, 10, 10]
        );
        // Untrained gives nothing; the bare-hand die is what bare hands roll, not a bonus: it
        // reads 1d3 at 0 (#3011).
        for (skill, _) in table.ids() {
            let untrained = Benefit {
                die: 0,
                ..table.benefit(skill, 0)
            };
            assert_eq!(untrained, Benefit::default());
        }
        // Every configuration is one style: the staff its own, any other two-handed weapon a
        // great weapon, every launcher a marksman's.
        let style = |grip, weapons: &[&str]| {
            let weapons: Vec<WeaponSkillId> = weapons.iter().map(|w| id(w)).collect();
            table
                .style_for(grip, &weapons)
                .map(|s| table.skill(s).id.as_str())
        };
        assert_eq!(style(Grip::OneWeapon, &["daggers"]), Some("duelist"));
        assert_eq!(
            style(Grip::TwoWeapons, &["spears", "daggers"]),
            Some("twin_blades")
        );
        assert_eq!(style(Grip::TwoHanded, &["staves"]), Some("staff_fighter"));
        assert_eq!(
            style(Grip::TwoHanded, &["great_blades"]),
            Some("great_weapon")
        );
        assert_eq!(
            style(Grip::WeaponAndShield, &["maces"]),
            Some("sword_and_board")
        );
        assert_eq!(style(Grip::Unarmed, &[]), None, "only a martial stance's");
        for launcher in ["bows", "crossbows", "slings"] {
            assert_eq!(style(Grip::Launcher, &[launcher]), Some("marksman"));
        }
        assert_eq!(style(Grip::Thrown, &["thrown"]), Some("skirmisher"));
        assert_eq!(style(Grip::Thrown, &["daggers"]), Some("skirmisher"));
        // Twin Blades 10 eases both penalties away: a full attack with each hand.
        let twin = table.benefit(id("twin_blades"), 100);
        assert_eq!(TwoWeapons::eased(-4, twin.ease_main), 0);
        assert_eq!(TwoWeapons::eased(-8, twin.ease_off), 0);
    }

    /// Twin Blades and Two Shields shed their banes at rank 9, a rank before mastery; Two
    /// Shields' slowness eases evenly to 100 instead (#2834 §6).
    #[test]
    fn twin_blades_and_two_shields_ease_their_banes_at_rank_nine() {
        let text = include_str!("../../../../assets/data/weapon_skills.toml");
        let table = parse(text).expect("valid");
        let twin9 = table.benefit(table.id("twin_blades").unwrap(), 90);
        let two = table.two_weapons();
        assert_eq!(TwoWeapons::eased(two.main, twin9.ease_main), 0);
        assert_eq!(TwoWeapons::eased(two.off, twin9.ease_off), 0);
        let nine = table.benefit(table.id("two_shields").unwrap(), 90);
        let banes = table.two_shields();
        assert_eq!(banes.to_hit + i32::from(nine.ease_bash), 0);
    }

    /// A two-weapon style's `pair` (#2834 §9) is its own: refused on any other grip.
    #[test]
    fn pair_is_only_for_a_two_weapon_style() {
        let style = |grip: &str| {
            format!(
                "{MARKS}[[skill]]\nid = \"a\"\nname = \"a\"\nphrase = \"at a\"\nrole = \
                 \"style\"\ngrip = \"{grip}\"\ncurve = \"melee\"\npair = [[0, 120], [100, 50]]\n"
            )
        };
        assert!(parse(&style("two_weapons")).is_ok());
        let e = parse(&style("one_weapon")).unwrap_err();
        assert!(
            e.contains("`pair` is for a style of grip `two_weapons`"),
            "{e}"
        );
    }

    #[test]
    fn styles_are_checked() {
        let style = |id: &str, grip: &str, extra: &str| {
            format!(
                "[[skill]]\nid = \"{id}\"\nname = \"{id}\"\nphrase = \"at {id}\"\nrole = \
                 \"style\"\ngrip = \"{grip}\"\ncurve = \"melee\"\n{extra}\n"
            )
        };
        let eleven = "[0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]";
        let staves = skill("staves", "melee", "");
        let bows = skill("bows", "launcher", "");
        // A style of a grip that names no weapons takes every weapon the others do not.
        let text = format!(
            "{MARKS}{staves}{}{}{}",
            skill("great_blades", "melee", ""),
            style("great", "two_handed", ""),
            style("staff", "two_handed", "weapons = [\"staves\"]")
        );
        let table = parse(&text).expect("valid");
        let (staves_id, great_id) = (WeaponSkillId(0), WeaponSkillId(1));
        assert_eq!(
            table.style_for(Grip::TwoHanded, &[staves_id]),
            Some(WeaponSkillId(3))
        );
        assert_eq!(
            table.style_for(Grip::TwoHanded, &[great_id]),
            Some(WeaponSkillId(2))
        );
        assert_eq!(table.style_for(Grip::OneWeapon, &[great_id]), None);
        assert_eq!(table.two_weapons(), TwoWeapons::DEFAULT, "the default");
        for (text, why) in [
            (
                format!(
                    "{MARKS}{}",
                    style("a", "one_weapon", "").replace("grip = \"one_weapon\"\n", "")
                ),
                "a fighting style needs its `grip`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "one_weapon", &format!("sneak = {eleven}"))
                ),
                "`sneak` does nothing for a style of grip `one_weapon`",
            ),
            (
                format!("{MARKS}{}", skill("a", "melee", "grip = \"one_weapon\"")),
                "`grip` is for fighting styles",
            ),
            (
                format!("{MARKS}{}", skill("a", "melee", "weapons = []")),
                "`weapons` is for fighting styles",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "one_weapon", "weapons = [\"spears\"]")
                ),
                "unknown weapon skill `spears`",
            ),
            (
                format!(
                    "{MARKS}{bows}{}",
                    style("a", "one_weapon", "weapons = [\"bows\"]")
                ),
                "`bows` is no weapon skill a style of grip `one_weapon` is fought with",
            ),
            (
                format!(
                    "{MARKS}{staves}{}",
                    style("a", "unarmed", "weapons = [\"staves\"]")
                ),
                "is no weapon skill a style of grip `unarmed`",
            ),
            (
                format!(
                    "{MARKS}{}{}",
                    style("a", "one_weapon", ""),
                    style("b", "one_weapon", "")
                ),
                "styles `a` and `b` are both fought with the same weapons",
            ),
            (
                format!(
                    "{MARKS}{staves}{}{}",
                    style("a", "two_handed", "weapons = [\"staves\"]"),
                    style("b", "two_handed", "weapons = [\"staves\"]")
                ),
                "one configuration, one style",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "unarmed", &format!("parry = {eleven}"))
                ),
                "`parry` does nothing for a style of grip `unarmed`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "one_weapon", &format!("shield = {eleven}"))
                ),
                "`shield` does nothing for a style of grip `one_weapon`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "one_weapon", &format!("ease_off = {eleven}"))
                ),
                "`ease_off` does nothing",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "two_handed", &format!("bash = {eleven}"))
                ),
                "`bash` does nothing",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "thrown", &format!("reload = {eleven}"))
                ),
                "`reload` does nothing",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", &format!("ease_main = {eleven}"))
                ),
                "`ease_main` does nothing for a skill of role `melee`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "weapon_and_shield", &format!("ease_slow = {eleven}"))
                ),
                "`ease_slow` does nothing for a style of grip `weapon_and_shield`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    style("a", "two_shields", &format!("ease_shield = {eleven}"))
                ),
                "`ease_shield` does nothing for a style of grip `two_shields`",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    /// The loader's refusals of a stance style (#3014) beyond those of a grip's: the martial
    /// stance itself is `content/stance.rs::check_styles`'s.
    #[test]
    fn stance_styles_are_checked() {
        let style = |id: &str, extra: &str| {
            format!(
                "[[skill]]\nid = \"{id}\"\nname = \"{id}\"\nphrase = \"at {id}\"\nrole = \
                 \"style\"\nstance = \"wind\"\ncurve = \"melee\"\n{extra}\n"
            )
        };
        let staves = skill("staves", "melee", "");
        let bows = skill("bows", "launcher", "");
        for (text, why) in [
            (
                format!("{MARKS}{}", style("a", "")),
                "a stance style names the `weapons` it is fought with",
            ),
            (
                format!("{MARKS}{bows}{}", style("a", "weapons = [\"bows\"]")),
                "`bows` is no weapon skill of blows",
            ),
            (
                format!(
                    "{MARKS}{staves}{}{}",
                    style("a", "weapons = [\"staves\"]"),
                    style("b", "weapons = [\"staves\"]")
                ),
                "styles `a` and `b` are both fought in stance `wind`",
            ),
            (
                format!("{MARKS}{}", skill("a", "melee", "stance = \"wind\"")),
                "`stance` is for fighting styles",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn marks_scale_with_the_opponent_against_the_value() {
        let rules = MarkRules {
            attempt: 1,
            hit: 2,
            per_level: 20,
            level_value: 10,
            spell_from: 8,
        };
        assert_eq!(rules.percent(3, 30), 100);
        assert_eq!(rules.percent(2, 30), 80);
        // A stronger opponent never speeds training (#1095): the full marks at most.
        assert_eq!(rules.percent(5, 30), 100);
        assert_eq!(rules.percent(50, 0), 100);
        assert_eq!(rules.percent(70, 100), 100);
        assert_eq!(rules.percent(1, 60), 0, "nothing to learn from the weak");
        assert_eq!(rules.percent(1, 100), 0);
        // A miss earns `attempt`, a hit `attempt + hit`, scaled and rounded halves up.
        assert_eq!(rules.earned(false, 1, 10), 1);
        assert_eq!(rules.earned(true, 1, 10), 3);
        assert_eq!(rules.earned(true, 1, 0), 3, "3 × 100 %, not 120 %");
        assert_eq!(rules.earned(true, 1, 30), 2, "3 × 60 % = 1.8");
        assert_eq!(rules.earned(false, 1, 30), 1, "1 × 60 % = 0.6");
        assert_eq!(rules.earned(false, 1, 40), 0, "1 × 40 % = 0.4");
        assert_eq!(rules.earned(true, 1, 60), 0);
        assert_eq!(rules.earned(true, 9, 20), 3, "3 × 100 %, the most");
        // Never above the base marks, whatever the levels.
        for level in 0..=80 {
            for value in (0..=100).step_by(10) {
                assert!(rules.percent(level, value) <= MOST_PERCENT);
                assert!(rules.earned(true, level, value) <= rules.attempt + rules.hit);
            }
        }
    }

    #[test]
    fn benefits_add_up_and_savings_round_down() {
        let a = Benefit {
            to_hit: 1,
            threat: 1,
            speed: 10,
            ..Benefit::default()
        };
        let b = Benefit {
            to_hit: 2,
            damage: 1,
            speed: 5,
            ..Benefit::default()
        };
        assert_eq!(
            a.plus(b),
            Benefit {
                to_hit: 3,
                damage: 1,
                threat: 1,
                speed: 15,
                ..Benefit::default()
            }
        );
        assert_eq!(Benefit::saving(1000, 10), 900);
        assert_eq!(Benefit::saving(1000, 0), 1000);
        assert_eq!(Benefit::saving(1001, 15), 850);
        assert_eq!(Benefit::saving(1, 50), 1, "never free");
    }

    /// Skill scale slice 2 (#2839): a benefit list is a curve over value, straight between its
    /// points and rounded down, so a list that jumps by more than 1 between the tens spreads
    /// finer: great blades' damage 9 at 90 and 12 at 100 gives 10 at 94.
    #[test]
    fn great_blades_at_value_94_lies_straight_between_its_points() {
        let text = include_str!("../../../../assets/data/weapon_skills.toml");
        let table = parse(text).expect("valid");
        let great = table.id("great_blades").expect("great_blades");
        let (at90, at100) = (table.benefit(great, 90), table.benefit(great, 100));
        let straight = |a: i32, b: i32| a + (b - a) * 4 / 10;
        assert!(at100.damage - at90.damage > 2, "a jump that spreads");
        assert_eq!(
            table.benefit(great, 94).damage,
            straight(at90.damage, at100.damage)
        );
        // A list that rises by 1 keeps its step at the ten.
        assert_eq!(
            table.benefit(great, 94).to_hit,
            straight(at90.to_hit, at100.to_hit)
        );
        // Level after the last point.
        assert_eq!(table.benefit(great, 400), table.benefit(great, 100));
    }

    /// Skill scale slice 2 (#2839): the pair form `[[value, amount], ...]` puts a step off the
    /// tens: a `sneak` step at 25.
    #[test]
    fn a_pair_form_sneak_step_at_25() {
        let text = format!(
            "{MARKS}{}",
            skill("a", "melee", "sneak = [[0, 0], [24, 0], [25, 1], [80, 2]]")
        );
        let table = parse(&text).expect("valid");
        let a = table.id("a").expect("a");
        let sneak = |v| table.benefit(a, v).sneak;
        assert_eq!([sneak(0), sneak(24), sneak(25), sneak(79)], [0, 0, 1, 1]);
        assert_eq!([sneak(80), sneak(999)], [2, 2]);
        // Every other benefit is 0.
        let b = table.benefit(a, 80);
        assert_eq!(Benefit { sneak: 0, ..b }, Benefit::default());
        assert_eq!(table.skill(a).points(), [0, 24, 25, 80]);
    }

    /// A curve that falls, or goes below 0, still rounds down between its points (#2839): a
    /// `to_hit` of 0 at 0 and -3 at 10 gives -2 at 5, not -1.
    #[test]
    fn a_falling_curve_rounds_down() {
        let text = format!(
            "{MARKS}{}",
            skill("a", "melee", "to_hit = [[0, 0], [10, -3], [20, 1]]")
        );
        let table = parse(&text).expect("valid");
        let a = table.id("a").expect("a");
        let to_hit = |v| table.benefit(a, v).to_hit;
        assert_eq!(
            [to_hit(5), to_hit(9), to_hit(10), to_hit(15)],
            [-2, -3, -3, -1]
        );
    }

    #[test]
    fn bad_tables_are_refused() {
        let ok = skill("a", "melee", "");
        let eleven = "[0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]";
        for (text, why) in [
            (MARKS.to_string(), "missing field `skill`"),
            (
                format!("{MARKS}{}", skill("a", "melee", "to_hit = [0, 1]")),
                "`to_hit` needs 11 numbers",
            ),
            (
                format!("{MARKS}{}", skill("a", "melee", "sneak = [0, 0, 1]")),
                "`sneak` needs 11 numbers",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", &format!("shield = {eleven}"))
                ),
                "`shield` does nothing for a skill of role `melee`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", &format!("max_dex = {eleven}"))
                ),
                "`max_dex` does nothing for a skill of role `melee`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "armour", &format!("to_hit = {eleven}"))
                ),
                "`to_hit` does nothing for a skill of role `armour`",
            ),
            (
                format!(
                    "{MARKS}{}{}",
                    skill("a", "unarmed", ""),
                    skill("b", "unarmed", "")
                ),
                "already a skill of role `unarmed`",
            ),
            (format!("{MARKS}{ok}{ok}"), "duplicate skill id `a`"),
            (
                format!(
                    "{MARKS}{}",
                    ok.replace("curve = \"melee\"", "curve = \"great\"")
                ),
                "unknown curve `great`",
            ),
            (
                format!("{MARKS}{ok}[[default]]\nbetween = [\"a\", \"b\"]\npenalty = 2\n"),
                "unknown field `default`",
            ),
            (
                MARKS.replace("15, 30", "0, 30") + &ok,
                "`auto_at.melee`: each point is 1 mark or more",
            ),
            (
                MARKS.replace(", 9000]", "]") + &ok,
                "`auto_at.melee` needs 11 numbers",
            ),
            (
                format!("{MARKS}[rolls]\ngain = [[50, 2], [50, 4]]\n{ok}"),
                "`gain`: the values must rise from point to point",
            ),
            (
                format!("{MARKS}[rolls]\ngain = [[50, 0]]\n{ok}"),
                "`gain`: each divisor is 1 or more",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill(
                        "a",
                        "launcher",
                        "reload = [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 256]"
                    )
                ),
                "`reload`: each step's number is 0 to 255",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "launcher", "reload = [[0, 0], [50, 300]]")
                ),
                "`reload`: each step's number is 0 to 255",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", "to_hit = [[10, 1], [20, 2]]")
                ),
                "`to_hit`: a list of pairs needs at least two points, the first at value 0",
            ),
            (
                format!("{MARKS}{}", skill("a", "melee", "to_hit = [[0, 1]]")),
                "`to_hit`: a list of pairs needs at least two points, the first at value 0",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", "to_hit = [[0, 0], [30, 1], [30, 2]]")
                ),
                "`to_hit`: a list of pairs has values that must rise from point to point",
            ),
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", "to_hit = [[0, 0], [30, 1, 2]]")
                ),
                "did not match any variant",
            ),
            (
                MARKS.replace("attempt = 1", "attempt = 4294967295") + &ok,
                "`attempt` and `hit` together must be at most",
            ),
            (
                MARKS.replace("per_level = 20", "per_level = 20\nmost = 200") + &ok,
                "unknown field `most`",
            ),
            (
                MARKS.replace("level_value = 10", "level_value = 0") + &ok,
                "`level_value` must be 1 or more",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    #[test]
    fn the_caster_ladder_loads_and_is_checked() {
        let text = include_str!("../../../../assets/data/weapon_skills.toml");
        let table = parse(text).expect("valid");
        let id = |name: &str| table.id(name).expect(name);
        // One configuration, one caster style.
        let style = |grip| {
            table
                .style_for(grip, &[])
                .map(|s| table.skill(s).id.as_str())
        };
        assert_eq!(style(Grip::RangedSpell), Some("sniper"));
        assert_eq!(style(Grip::TouchSpell), Some("toucher"));
        assert_eq!(style(Grip::ArmouredSpell), Some("battle_caster"));
        // Sniper's far benefits join at `far` cells and more.
        let sniper = table.benefit(id("sniper"), 100);
        let far = table.spell_attacks();
        let far_off = i32::from(far.far);
        assert_eq!(sniper.at_distance(far_off - 1, far), sniper);
        let away = sniper.at_distance(far_off, far);
        assert_ne!(away, sniper);
        assert_eq!(
            (away.to_hit, away.threat),
            (
                sniper.to_hit + sniper.far_to_hit,
                sniper.threat + sniper.far_threat
            )
        );
        let caster = |id: &str, grip: &str, extra: &str| {
            format!(
                "[[skill]]\nid = \"{id}\"\nname = \"{id}\"\nphrase = \"at {id}\"\nrole = \
                 \"style\"\ngrip = \"{grip}\"\ncurve = \"melee\"\n{extra}\n"
            )
        };
        let eleven = "[0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]";
        let three = "[0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3]";
        // A caster style's spell fields are its grip's; a weapon skill takes none of them.
        for (text, why) in [
            (
                format!(
                    "{MARKS}{}",
                    skill("a", "melee", &format!("bonus = {three}"))
                ),
                "`bonus` does nothing for a skill of role `melee`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "ranged_spell", &format!("mana = {three}"))
                ),
                "unknown field `mana`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "touch_spell", &format!("speed = {eleven}"))
                ),
                "`speed` does nothing",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "touch_spell", &format!("far_to_hit = {eleven}"))
                ),
                "`far_to_hit` does nothing for a style of grip `touch_spell`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "armoured_spell", &format!("hinder = {eleven}"))
                ),
                "`hinder` does nothing for a style of grip `armoured_spell`",
            ),
            // A style's reach and roll (the spell scaling design §10.2): from afar and up close
            // only, never another grip's.
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "touch_spell", &format!("cells = {three}"))
                ),
                "`cells` does nothing for a style of grip `touch_spell`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "ranged_spell", &format!("bonus = {three}"))
                ),
                "`bonus` does nothing for a style of grip `ranged_spell`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "armoured_spell", &format!("cells = {three}"))
                ),
                "`cells` does nothing for a style of grip `armoured_spell`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "one_weapon", &format!("bonus = {three}"))
                ),
                "`bonus` does nothing for a style of grip `one_weapon`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "launcher", &format!("cells = {three}"))
                ),
                "`cells` does nothing for a style of grip `launcher`",
            ),
            (
                format!(
                    "{MARKS}{}",
                    caster("s", "touch_spell", &format!("parry = {eleven}"))
                ),
                "`parry` does nothing",
            ),
            (
                format!(
                    "{MARKS}{}{}",
                    skill("a", "melee", ""),
                    caster("s", "ranged_spell", "weapons = [\"a\"]")
                ),
                "is no weapon skill a style of grip `ranged_spell` is fought with",
            ),
        ] {
            let e = parse(&text).unwrap_err();
            assert!(e.contains(why), "{why}: {e}");
        }
    }

    /// The bare-hand die (#3011) grows on the skill of bare hands alone.
    #[test]
    fn a_die_is_for_the_unarmed_skill_only() {
        let die = "die = [[0, 3], [90, 12]]";
        let e = parse(&format!("{MARKS}{}", skill("a", "melee", die))).unwrap_err();
        assert!(
            e.contains("`die` does nothing for a skill of role `melee`"),
            "{e}"
        );
    }

    /// A die has a side at every value: a point of 0 sides is refused.
    #[test]
    fn a_die_of_no_sides_is_refused() {
        let die = "die = [[0, 0], [90, 12]]";
        let e = parse(&format!("{MARKS}{}", skill("u", "unarmed", die))).unwrap_err();
        assert!(e.contains("`die`: each point is 1 side or more"), "{e}");
    }
}
