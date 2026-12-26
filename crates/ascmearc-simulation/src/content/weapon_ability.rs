//! Weapon abilities (the combat progression design
//! §4): what a value in a weapon skill or a fighting style teaches. One `[[weapon_ability]]` a
//! file in `data/weapon_abilities/` (a campaign's may add more), read in path order:
//! [`WeaponAbilityId`] is an index in that order, in the content fingerprint, and never saved.
//!
//! ```toml
//! [[weapon_ability]]
//! id = "rend"
//! name = "Rend"
//! description = "When both your blades bite in one attack, ..."
//! skills = ["twin_blades"]   # one or more weapon skills or styles
//! value = 40
//! kind = "triggered"
//! tags = ["melee"]            # what it is good for ([`crate::content::Tag`]), for the menus and the AI
//! systems = ["weapon_abilities", "styles"]
//! [weapon_ability.power]
//! when = "both_hands_hit"
//! effect = { kind = "extra_damage", dice = "main_hand" }
//! ```
//!
//! An ability names its skills; a skill does not list its abilities. A **triggered** ability
//! is a power (`power.rs`) or a switch ([`WeaponDoes::FreeBlow`], [`WeaponDoes::ParryMissiles`]: an
//! `effect`, read where its event already is), instant and for free, so it has no `stamina`,
//! `energy`, or `cooldown`. An **active** ability (W3) is used from the abilities menu, aimed as its
//! `aim` says, and paid in two things after its own refusals ([`Active`]): its `stamina` points
//! and its `energy`, a percent (50 to 300) of the price of the action it is, so none is instant.
//!
//! ```toml
//! [[weapon_ability]]
//! id = "lunge"
//! ...
//! kind = "active"
//! aim = "direction"            # nothing | direction | cell
//! stamina = 3
//! energy = { action = "melee", percent = 100 }
//! [weapon_ability.effect]
//! kind = "reach_blow"
//! reach = 2
//! ```

use super::power::{PowerDef, PowerSpec};
use super::purpose::{Purpose, Tags};
use super::table::{Ref, Table};
use super::{
    ActionKind, Content, ContentError, DamageTypeDef, StatusDef, StatusId, WeaponSkillDef,
    WeaponSkillId,
};
use crate::action::Action;
use crate::combat::Category;
use crate::dice::Dice;
use serde::{Deserialize, Serialize};

/// The resource (`data/resources.toml`) active abilities are paid from.
pub const STAMINA: &str = "stamina";

/// A weapon ability: an index in [`Content::weapon_abilities`], in path order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct WeaponAbilityId(pub u16);

/// The free blow a `free_blow` effect switches on (`FreeBlows` in `world/combat/free_blow.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreeBlowKind {
    Riposte,
    Cleave,
    GreatCleave,
    Opportunist,
    Gatekeeper,
    /// A second blow of bare hands (`World::flurry`), as the Flurry talent's.
    Flurry,
}

impl FreeBlowKind {
    const ALL: [FreeBlowKind; 6] = [
        FreeBlowKind::Riposte,
        FreeBlowKind::Cleave,
        FreeBlowKind::GreatCleave,
        FreeBlowKind::Opportunist,
        FreeBlowKind::Gatekeeper,
        FreeBlowKind::Flurry,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            FreeBlowKind::Riposte => "riposte",
            FreeBlowKind::Cleave => "cleave",
            FreeBlowKind::GreatCleave => "great_cleave",
            FreeBlowKind::Opportunist => "opportunist",
            FreeBlowKind::Gatekeeper => "gatekeeper",
            FreeBlowKind::Flurry => "flurry",
        }
    }
}

/// A set of Defence categories: what an `ignore_defence` effect rolls without.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Categories(u16);

impl Categories {
    /// These and `category`.
    pub const fn with(self, category: Category) -> Self {
        Self(self.0 | 1 << category as u16)
    }

    pub const fn contains(self, category: Category) -> bool {
        self.0 & 1 << category as u16 != 0
    }

    /// Each, in category order.
    pub fn iter(self) -> impl Iterator<Item = Category> {
        Category::ALL.into_iter().filter(move |&c| self.contains(c))
    }
}

/// What an active ability asks for before it is used (the menu's aim).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveAim {
    Nothing,
    Direction,
    Cell,
}

/// How an active ability is used and paid for (the design §4.5): its aim, its stamina, and its
/// energy, a percent of the price of the action it is (a blow's `attack_price`, a shot's
/// `shot_price`, a wait's for a stance-like buff).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub aim: ActiveAim,
    /// Points of the stamina pool it costs.
    pub stamina: u16,
    /// The action it is priced as.
    pub action: ActionKind,
    /// The percent of that action's price it takes (50 to 300).
    pub percent: u32,
    /// A status with `eases` and no tick given as it is used, while which it is unavailable:
    /// the optional per-ability limiter (none in the catalogue).
    pub cooldown: Option<StatusId>,
}

/// What a weapon ability does (the design §4.4): a closed list, each on one existing mechanism.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponDoes {
    /// Fires by itself.
    Power(PowerDef),
    /// Switches a free blow on for the holder (read by `World::free_blows_of`).
    FreeBlow(FreeBlowKind),
    /// Switches on Parry against shots and throws for the holder.
    ParryMissiles,
    /// (Active) a blow at the first hostile along the direction within `reach` cells, the cells
    /// between empty of actors and passable: Lunge.
    ReachBlow { reach: u8 },
    /// (Active) a blow that is a critical if it hits, with no confirmation: Vital strike.
    SureCritical,
    /// (Active) a blow rolled against the target's Defence without `categories`: Feint.
    IgnoreDefence { categories: Categories },
    /// (Active) a blow, or a shot, that the target's Protection does not soak: Sunder, Gap shot.
    IgnoreProtection,
    /// (Active) one blow at each hostile beside the actor, clockwise from the direction aimed
    /// (or the north), each at `to_hit`; with a weapon in each hand the blades take turns: Whirl,
    /// Staff sweep.
    Sweep { to_hit: i32 },
    /// (Active) a shot that flies on past the first it hits, to the next on its line: Piercing
    /// shot.
    PierceShot,
    /// (Active) `shots` shots at the cell, one after another, for the time of one: Volley.
    Volley { shots: u8 },
    /// (Active) a blow (a shield bash with `bash`) that drives a foe it hits back `cells` (1 to
    /// 10), cell by cell while the next is free; stopped short by a wall or a body, it takes
    /// `slam` once for every cell left (doubled on a critical), of `kind` (else the blow's),
    /// resisted but never soaked; moved or slammed, it suffers `status` (one degree): Shield
    /// rush, Hip throw (`world/combat/weapon_active.rs::knock_back`).
    Knockback {
        cells: u8,
        bash: bool,
        status: Option<StatusId>,
        slam: Option<Dice>,
        kind: Option<super::DamageTypeId>,
    },
    /// (Active) `status`, `severity` degrees, on the actor: Shield wall.
    Buff { status: StatusId, severity: u16 },
    /// (Active) a blow whose damage dice are rolled twice (its bonus and riders once; no
    /// critical), at `to_hit`: Mighty swing.
    DoubleDice { to_hit: i32 },
}

impl WeaponDoes {
    /// Its kind's id, as data writes it.
    pub const fn kind(&self) -> &'static str {
        match self {
            WeaponDoes::Power(_) => "power",
            WeaponDoes::FreeBlow(_) => "free_blow",
            WeaponDoes::ParryMissiles => "parry_missiles",
            WeaponDoes::ReachBlow { .. } => "reach_blow",
            WeaponDoes::SureCritical => "sure_critical",
            WeaponDoes::IgnoreDefence { .. } => "ignore_defence",
            WeaponDoes::IgnoreProtection => "ignore_protection",
            WeaponDoes::Sweep { .. } => "sweep",
            WeaponDoes::PierceShot => "pierce_shot",
            WeaponDoes::Volley { .. } => "volley",
            WeaponDoes::Knockback { .. } => "knockback",
            WeaponDoes::Buff { .. } => "buff",
            WeaponDoes::DoubleDice { .. } => "double_dice",
        }
    }

    /// Whether it is an active's effect (used, not fired).
    pub const fn is_active(&self) -> bool {
        matches!(
            self,
            WeaponDoes::ReachBlow { .. }
                | WeaponDoes::SureCritical
                | WeaponDoes::IgnoreDefence { .. }
                | WeaponDoes::IgnoreProtection
                | WeaponDoes::Sweep { .. }
                | WeaponDoes::PierceShot
                | WeaponDoes::Volley { .. }
                | WeaponDoes::Knockback { .. }
                | WeaponDoes::Buff { .. }
                | WeaponDoes::DoubleDice { .. }
        )
    }
}

/// A weapon ability (`data/weapon_abilities/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeaponAbility {
    pub id: String,
    pub name: String,
    /// What it does, in the game's words (the abilities menu's line): no number.
    pub description: String,
    /// The weapon skills, or the fighting styles, whose value teaches it, in skill order.
    pub skills: Vec<WeaponSkillId>,
    /// The value in one of them that teaches it (a step's, 10 to 100).
    pub value: u16,
    /// The systems it touches (the wiki's): ids of the talent table's systems (the shipped
    /// abilities' are checked against it by a test; a test's own talent table may have others).
    pub systems: Vec<String>,
    pub effect: WeaponDoes,
    /// What it is good for.
    pub purpose: Purpose,
    /// How it is used and paid for, for an active (`kind = "active"`); `None`: triggered.
    pub active: Option<Active>,
}

super::table::record!(WeaponAbility: WeaponAbilityId = "weapon ability");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponAbilityFile {
    #[serde(default)]
    weapon_ability: Vec<WeaponAbilitySpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponAbilitySpec {
    id: String,
    name: String,
    description: String,
    skills: Vec<Ref<WeaponSkillDef>>,
    value: u16,
    kind: String,
    // An active's: refused on a triggered ability.
    aim: Option<String>,
    stamina: Option<u16>,
    energy: Option<EnergySpec>,
    cooldown: Option<Ref<StatusDef>>,
    #[serde(default, deserialize_with = "Ref::<super::SystemDef>::names")]
    systems: Vec<String>,
    #[serde(default)]
    tags: Tags,
    player_only: Option<String>,
    power: Option<PowerSpec>,
    effect: Option<EffectSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnergySpec {
    action: String,
    percent: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectSpec {
    kind: String,
    reach: Option<u8>,
    categories: Option<Vec<String>>,
    to_hit: Option<i32>,
    cells: Option<u8>,
    bash: Option<bool>,
    trigger: Option<String>,
    status: Option<Ref<StatusDef>>,
    severity: Option<u16>,
    #[serde(rename = "damage")]
    damage_kind: Option<Ref<DamageTypeDef>>,
    slam: Option<Dice>,
    shots: Option<u8>,
}

/// Parses the weapon ability files, in path order; weapon skills, statuses, damage types, and
/// the talent table's systems must be loaded.
pub(super) fn parse<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Table<WeaponAbility>, ContentError> {
    let mut all: Table<WeaponAbility> = Table::default();
    for (path, text) in files {
        let file: WeaponAbilityFile =
            toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
        for spec in file.weapon_ability {
            let id = spec.id.clone();
            let ability = resolve(spec, content)
                .map_err(|m| ContentError::new(path, format!("weapon ability `{id}`: {m}")))?;
            all.push(path, ability)?;
        }
    }
    if all.iter().any(|a| a.active.is_some()) && content.resource_id(STAMINA).is_none() {
        return Err(ContentError::new(
            "data/resources.toml",
            format!("active weapon abilities are paid in `{STAMINA}`, which is no resource"),
        ));
    }
    Ok(all)
}

fn resolve(spec: WeaponAbilitySpec, content: &Content) -> Result<WeaponAbility, String> {
    let mut skills: Vec<WeaponSkillId> = spec.skills.iter().map(|s| s.id()).collect();
    skills.sort();
    skills.dedup();
    let costs = [
        ("aim", spec.aim.is_some()),
        ("stamina", spec.stamina.is_some()),
        ("energy", spec.energy.is_some()),
        ("cooldown", spec.cooldown.is_some()),
    ];
    let effect = match (spec.power, spec.effect) {
        (Some(power), None) => WeaponDoes::Power(power.resolve(&spec.id)?),
        (None, Some(does)) => effect(does)?,
        _ => return Err("an ability has a `power` or an `effect`".into()),
    };
    let active = match spec.kind.as_str() {
        "triggered" => {
            if let Some((name, _)) = costs.iter().find(|(_, set)| *set) {
                return Err(format!(
                    "a triggered ability is free and instant: it has no `{name}`"
                ));
            }
            if effect.is_active() {
                return Err(format!(
                    "a `{}` effect is an active's: `kind = \"active\"`",
                    effect.kind()
                ));
            }
            None
        }
        "active" => {
            let cooldown = spec.cooldown.map(Ref::id);
            Some(active(
                (spec.aim.as_deref(), spec.stamina, spec.energy, cooldown),
                &effect,
            )?)
        }
        other => return Err(format!("unknown kind `{other}` (triggered, active)")),
    };
    // `use:ID` names an active: never a spell's id, nor one the action text reads as another
    // ability's (one it knows not is a [`Action::Cast`]).
    let free = |id: &str| {
        content.spell_id(id).is_none()
            && matches!(format!("use:{id}").parse(), Ok(Action::Cast(..)))
    };
    if active.is_some() && !free(&spec.id) {
        return Err("an active's id is no spell's nor another ability's".into());
    }
    Ok(WeaponAbility {
        id: spec.id,
        name: spec.name,
        description: spec.description,
        skills,
        value: spec.value,
        systems: spec.systems,
        purpose: Purpose::new(spec.tags, spec.player_only)?,
        effect,
        active,
    })
}

/// Resolves an active's aim, stamina, energy, and cooldown, for `effect`.
fn active(
    (aim, stamina, energy, cooldown): (
        Option<&str>,
        Option<u16>,
        Option<EnergySpec>,
        Option<StatusId>,
    ),
    effect: &WeaponDoes,
) -> Result<Active, String> {
    if !effect.is_active() {
        return Err(format!(
            "a `{}` effect is a triggered ability's: `kind = \"triggered\"`",
            effect.kind()
        ));
    }
    let aim = match aim {
        Some("nothing") => ActiveAim::Nothing,
        Some("direction") => ActiveAim::Direction,
        Some("cell") => ActiveAim::Cell,
        Some(other) => {
            return Err(format!(
                "unknown `aim` `{other}` (nothing, direction, cell)"
            ));
        }
        None => return Err("an active needs an `aim` (nothing, direction, cell)".into()),
    };
    let stamina = stamina.ok_or("an active needs `stamina`")?;
    let energy = energy.ok_or("an active needs `energy`: no active is free of time")?;
    let action = (ActionKind::ALL.iter().copied())
        .find(|k| k.id() == energy.action)
        .ok_or_else(|| format!("unknown action `{}` in `energy`", energy.action))?;
    // What each effect is: a blow aimed in a direction, a sweep or a buff aimed at nothing, a
    // shot aimed at a cell.
    let (aims, actions): (&[ActiveAim], &[ActionKind]) = match effect {
        WeaponDoes::ReachBlow { .. }
        | WeaponDoes::SureCritical
        | WeaponDoes::IgnoreDefence { .. }
        | WeaponDoes::Knockback { .. }
        | WeaponDoes::DoubleDice { .. } => (&[ActiveAim::Direction], &[ActionKind::Melee]),
        WeaponDoes::IgnoreProtection => (
            &[ActiveAim::Direction, ActiveAim::Cell],
            &[ActionKind::Melee, ActionKind::Shoot],
        ),
        WeaponDoes::Sweep { .. } => (&[ActiveAim::Nothing], &[ActionKind::Melee]),
        WeaponDoes::PierceShot | WeaponDoes::Volley { .. } => {
            (&[ActiveAim::Cell], &[ActionKind::Shoot])
        }
        // A buff is for one's own sake: holding back (Raging refuses it).
        WeaponDoes::Buff { .. } => (&[ActiveAim::Nothing], &[ActionKind::HoldBack]),
        _ => (&[], &[]),
    };
    if !aims.contains(&aim) || !actions.contains(&action) {
        let aims: Vec<String> = aims
            .iter()
            .map(|a| format!("{a:?}").to_lowercase())
            .collect();
        let actions: Vec<&str> = actions.iter().map(|a| a.id()).collect();
        return Err(format!(
            "a `{}` effect aims at {} and is priced as {}",
            effect.kind(),
            aims.join(" or "),
            actions.join(" or ")
        ));
    }
    // A shot aims at a cell, a blow in a direction.
    if (action == ActionKind::Shoot) != (aim == ActiveAim::Cell) {
        return Err("a shot aims at a `cell`, and only a shot does".into());
    }
    Ok(Active {
        aim,
        stamina,
        action,
        percent: energy.percent,
        cooldown,
    })
}

/// Resolves an effect: its kind, with only its own fields.
fn effect(spec: EffectSpec) -> Result<WeaponDoes, String> {
    let fields = [
        ("reach", spec.reach.is_some()),
        ("categories", spec.categories.is_some()),
        ("to_hit", spec.to_hit.is_some()),
        ("cells", spec.cells.is_some()),
        ("bash", spec.bash.is_some()),
        ("trigger", spec.trigger.is_some()),
        ("status", spec.status.is_some()),
        ("severity", spec.severity.is_some()),
        ("damage", spec.damage_kind.is_some()),
        ("slam", spec.slam.is_some()),
        ("shots", spec.shots.is_some()),
    ];
    let reads: &[&str] = match spec.kind.as_str() {
        "free_blow" => &["trigger"],
        "parry_missiles" | "sure_critical" | "ignore_protection" | "pierce_shot" => &[],
        "reach_blow" => &["reach"],
        "ignore_defence" => &["categories"],
        "sweep" | "double_dice" => &["to_hit"],
        "knockback" => &["cells", "bash", "status", "slam", "damage"],
        "volley" => &["shots"],
        "buff" => &["status", "severity"],
        other => {
            return Err(format!(
                "unknown effect kind `{other}` (free_blow, parry_missiles, reach_blow, \
                 sure_critical, ignore_defence, ignore_protection, sweep, pierce_shot, volley, knockback, buff, double_dice)"
            ));
        }
    };
    if let Some((name, _)) = fields.iter().find(|(n, set)| *set && !reads.contains(n)) {
        return Err(format!("a `{}` effect has no `{name}`", spec.kind));
    }
    Ok(match spec.kind.as_str() {
        "free_blow" => {
            let name = spec
                .trigger
                .ok_or("a `free_blow` effect needs a `trigger`")?;
            let kind = (FreeBlowKind::ALL.into_iter())
                .find(|k| k.id() == name)
                .ok_or_else(|| {
                    format!(
                        "unknown free blow `{name}` (riposte, cleave, great_cleave, \
                         opportunist, gatekeeper, flurry)"
                    )
                })?;
            WeaponDoes::FreeBlow(kind)
        }
        "parry_missiles" => WeaponDoes::ParryMissiles,
        "sure_critical" => WeaponDoes::SureCritical,
        "ignore_protection" => WeaponDoes::IgnoreProtection,
        "pierce_shot" => WeaponDoes::PierceShot,
        "volley" => {
            let shots = spec.shots.ok_or("a `volley` effect needs `shots`")?;
            if shots < 2 {
                return Err("a volley's `shots` is 2 or more".into());
            }
            WeaponDoes::Volley { shots }
        }
        "reach_blow" => {
            let reach = spec.reach.ok_or("a `reach_blow` effect needs a `reach`")?;
            WeaponDoes::ReachBlow { reach }
        }
        "ignore_defence" => {
            let names =
                (spec.categories).ok_or("an `ignore_defence` effect names its `categories`")?;
            let mut categories = Categories::default();
            for name in &names {
                let category = (Category::ALL.into_iter())
                    .find(|c| c.id() == name)
                    .ok_or_else(|| format!("unknown Defence category `{name}`"))?;
                categories = categories.with(category);
            }
            WeaponDoes::IgnoreDefence { categories }
        }
        "sweep" | "double_dice" => {
            let to_hit = spec.to_hit.unwrap_or(0);
            if spec.kind == "sweep" {
                WeaponDoes::Sweep { to_hit }
            } else {
                WeaponDoes::DoubleDice { to_hit }
            }
        }
        "knockback" => {
            let cells = spec.cells.unwrap_or(1);
            if !(1..=10).contains(&cells) {
                return Err("`cells` is 1 to 10".into());
            }
            if spec.damage_kind.is_some() && spec.slam.is_none() {
                return Err("a knockback's `damage` is its `slam`'s: it needs a `slam`".into());
            }
            let (status, kind) = (spec.status.map(Ref::id), spec.damage_kind.map(Ref::id));
            WeaponDoes::Knockback {
                cells,
                bash: spec.bash.unwrap_or(false),
                status,
                slam: spec.slam,
                kind,
            }
        }
        _ => {
            let status = spec.status.ok_or("a `buff` effect needs a `status`")?.id();
            let severity = spec.severity.unwrap_or(1);
            WeaponDoes::Buff { status, severity }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::tests::read_table;
    use crate::test_support::refused_by;

    fn read(file: &str) -> Result<Table<WeaponAbility>, ContentError> {
        read_table(file, |files, content| parse(files, content))
    }

    #[test]
    fn a_shipped_ability_names_known_systems_and_is_no_aimed_shot() {
        let content = crate::test_support::builtin();
        // Every system named is one of the talent table's.
        let book = content.talents();
        for a in content.weapon_abilities() {
            for s in &a.systems {
                assert!(book.system_id(s).is_some(), "{}: system `{s}`", a.id);
            }
        }
        // No ability is called an aimed shot: every shot is aimed.
        assert!(
            (content.weapon_abilities().iter()).all(|a| !a.name.to_lowercase().contains("aimed"))
        );
    }

    #[test]
    fn malformed_abilities_are_refused() {
        let bare = "[[weapon_ability]]\nid = \"x\"\nname = \"X\"\ndescription = \"x\"\n";
        let base = format!("{bare}tags = [\"melee\"]\n");
        // A triggered ability of duelists with this power, and one that is all right.
        let power = |power: &str| {
            format!(
                "skills = [\"duelist\"]\nvalue = 40\nkind = \"triggered\"\n\
                 [weapon_ability.power]\n{power}"
            )
        };
        let stagger = "effect = { kind = \"status\", status = \"staggered\" }";
        read(&format!(
            "{base}{}",
            power(&format!("when = \"hit\"\n{stagger}"))
        ))
        .expect("read");
        let cases = [
            (
                "skills = [\"nunchaku\"]\nvalue = 40\nkind = \"triggered\"\n\
                 [weapon_ability.effect]\nkind = \"parry_missiles\""
                    .to_owned(),
                "unknown weapon skill",
            ),
            (
                "skills = [\"conjuration\"]\nvalue = 100\nkind = \"triggered\"\n\
                 [weapon_ability.effect]\nkind = \"parry_missiles\""
                    .to_owned(),
                "unknown weapon skill `conjuration`",
            ),
            (
                format!(
                    "skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"direction\"\n\
                     [weapon_ability.power]\nwhen = \"hit\"\n{stagger}"
                ),
                "a triggered ability's",
            ),
            (
                "skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"direction\"\n\
                 stamina = 3\nenergy = { action = \"melee\", percent = 100 }\n\
                 [weapon_ability.effect]\nkind = \"parry_missiles\""
                    .to_owned(),
                "a triggered ability's",
            ),
            (
                "skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"direction\"\n\
                 stamina = 3\n[weapon_ability.effect]\nkind = \"reach_blow\"\nreach = 2"
                    .to_owned(),
                "an active needs `energy`",
            ),
            (
                "skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"cell\"\n\
                 stamina = 3\nenergy = { action = \"melee\", percent = 100 }\n\
                 [weapon_ability.effect]\nkind = \"reach_blow\"\nreach = 2"
                    .to_owned(),
                "aims at direction",
            ),
            (
                "skills = [\"spears\"]\nvalue = 90\nkind = \"triggered\"\n\
                 [weapon_ability.effect]\nkind = \"sure_critical\""
                    .to_owned(),
                "an active's",
            ),
            (
                "skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"nothing\"\n\
                 stamina = 3\nenergy = { action = \"hold_back\", percent = 100 }\n\
                 [weapon_ability.effect]\nkind = \"buff\"\nstatus = \"blessed\"\nreach = 2"
                    .to_owned(),
                "a `buff` effect has no `reach`",
            ),
            (
                "skills = [\"duelist\"]\nvalue = 40\nkind = \"triggered\"\n\
                 [weapon_ability.effect]\nkind = \"status\"\nstatus = \"staggered\""
                    .to_owned(),
                "unknown effect kind `status`",
            ),
            (
                "skills = [\"unarmed\"]\nvalue = 40\nkind = \"active\"\naim = \"direction\"\n\
                 stamina = 3\nenergy = { action = \"melee\", percent = 100 }\n\
                 [weapon_ability.effect]\nkind = \"knockback\"\ncells = 11"
                    .to_owned(),
                "`cells` is 1 to 10",
            ),
            (
                format!(
                    "stamina = 3\n{}",
                    power(&format!("when = \"hit\"\n{stagger}"))
                ),
                "has no `stamina`",
            ),
            (
                power(&format!(
                    "when = \"hit\"\n{stagger}\n[weapon_ability.energy]\n\
                                action = \"melee\"\npercent = 100"
                )),
                "has no `energy`",
            ),
            (
                power(&format!("when = \"wink\"\n{stagger}")),
                "unknown variant `wink`",
            ),
            (power(stagger), "missing field `when`"),
            (power(&format!("when = []\n{stagger}")), "names no moment"),
            (
                power(&format!(
                    "when = [\"hit\", \"parried\"]\nhow = \"ranged\"\n{stagger}"
                )),
                "no attack of its `how`",
            ),
            (
                power(&format!("when = \"kill\"\n{stagger}")),
                "leaves no one",
            ),
            (
                power(&format!("when = \"hit\"\nchance = 0\n{stagger}")),
                "a `chance` is 1 to 100",
            ),
            (
                power(&format!("when = \"hit\"\nchance = 101\n{stagger}")),
                "a `chance` is 1 to 100",
            ),
            (
                power(
                    "when = \"hit\"\neffect = { kind = \"status\", status = \"staggered\", dice = \"1d6\" }",
                ),
                "unknown field `dice`",
            ),
            (
                power(
                    "when = \"hit\"\neffect = { kind = \"status\", status = \"staggered\", severity = 2, turns = \"1d3\" }",
                ),
                "not both",
            ),
            (
                power(
                    "when = \"hit\"\neffect = { kind = \"status\", status = \"staggered\", severity = 0 }",
                ),
                "a `severity` of 0",
            ),
            (
                power(
                    "when = \"spell_blocked\"\neffect = { kind = \"reflect_spell\", per_turn = 0 }",
                ),
                "a `per_turn` of 0",
            ),
            (
                power("when = \"hit\"\neffect = { kind = \"free_blow\", trigger = \"riposte\" }"),
                "unknown variant `free_blow`",
            ),
            (
                power("when = \"hit\"\neffect = { kind = \"free_shot\" }"),
                "fires on `approaches`",
            ),
            (
                power("when = \"blocked\"\neffect = { kind = \"reflect_spell\", per_turn = 1 }"),
                "fires on `spell_blocked`",
            ),
        ];
        for (body, want) in cases {
            let err = read(&format!("{base}{body}\n"))
                .expect_err(&body)
                .to_string();
            assert!(err.contains(want), "{body}: {err}");
        }
        // It says what it is good for, and why if no creature ever considers it.
        let fine = power(&format!("when = \"hit\"\n{stagger}"));
        for (says, want) in [
            ("", "`tags` say what it is good for"),
            ("tags = []\n", "`tags` say what it is good for"),
            ("tags = [\"cunning\"]\n", "unknown variant `cunning`"),
            (
                "tags = [\"melee\"]\nplayer_only = \"\"\n",
                "`player_only` says why",
            ),
        ] {
            refused_by(read, &[(format!("{bare}{says}{fine}\n"), want)]);
        }
        // `use:ID` reads a spell or another ability first: an active never takes its id.
        for id in ["blessing", "rage", "blaze", "vigour", "rig", "field_forge"] {
            let err = read(&format!(
                "[[weapon_ability]]\nid = \"{id}\"\nname = \"X\"\ndescription = \"x\"\n\
                 tags = [\"guard\"]\n\
                 skills = [\"spears\"]\nvalue = 90\nkind = \"active\"\naim = \"nothing\"\n\
                 stamina = 3\nenergy = {{ action = \"hold_back\", percent = 100 }}\n\
                 [weapon_ability.effect]\nkind = \"buff\"\nstatus = \"blessed\"\n"
            ))
            .expect_err(id)
            .to_string();
            assert!(err.contains("no spell's"), "{id}: {err}");
        }
    }
}
