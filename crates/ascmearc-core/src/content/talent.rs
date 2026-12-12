//! Talents (one file per talent
//! under `assets/data/talents/`, one per tree and system under its `trees/` and `systems/`): what a character may pick as they level up. A talent has a
//! tree, prerequisites ([`Needs`]) that must all hold when it is chosen, and typed effects ([`TalentEffect`]) summed by [`crate::talent::TalentMods`] and
//! read where the rules already read what magic items do. A talent may name the systems it
//! touches from the list in the settings file (the wiki's matrix reads them). The loader checks
//! only that the data is well formed: what it names resolves (#1205). Without the files there
//! are no talents, and no level asks for one.

use super::level::OneOrMany;
use super::{
    ActionKind, Content, ContentError, ItemKind, ResourceId, Role, StatusId, WeaponSkillId,
    duplicate_id,
};
use crate::lang::{Arg, Msg, Phrase};
use crate::skills::SkillId;
use crate::stats::{PerStat, Stat};
use crate::talent::{
    AllyEffect, BeastEffect, CraftEffect, DefenceEffect, DelvingEffect, FaithEffect, FortuneEffect,
    GrowthEffect, HungerEffect, MagicEffect, MartialEffect, MovementEffect, OffenceEffect,
    ResourceEffect, SensesEffect, SignEffect, SlotEffect, SongEffect, StealthEffect, VigourEffect,
};
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// A talent, an index into the book (file order). Saves name talents by id, never by this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TalentId(pub u16);

/// A tree, an index into [`TalentBook::trees`] (display order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TreeId(pub u8);

/// A system of the settings file's list, an index into [`TalentBook::systems`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SystemId(pub u8);

/// A tree of talents (`[[tree]]` in the settings file), in display order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeDef {
    pub id: String,
    pub name: String,
    /// One line: what the tree is about.
    pub description: String,
    /// Its talents are class abilities: given by the class tables
    /// (`data/classes/`), never picked.
    pub class: bool,
}

/// A system of the game that talents may touch (`[[system]]` in the settings file), for the
/// wiki's matrix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemDef {
    pub id: String,
    pub name: String,
}

/// What a talent with a `choice` is chosen for (`talent:weapon_focus:long_blades`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// A weapon skill (an id in `data/weapon_skills.toml` that is no style).
    WeaponSkill,
    /// A fighting style.
    Style,
    /// A skill (an id in `data/skills/`), trained or not.
    Skill,
    /// An element: a damage type (an id in `data/damage_types.toml`).
    Element,
    /// A kind of creature: a creature tag of `data/rules/foes.toml`'s `kinds` (`goblin`), never
    /// any other tag (`sapient`, `tower_wizard`).
    Tag,
    /// A spell tag a talent may focus on (magic design §6): a school (`evocation`), or an
    /// element as [`Choice::Element`] offers them (`fire`).
    School,
}

impl Choice {
    /// What is chosen, in words: "a weapon skill", for the content's errors (developer text;
    /// the player reads [`Choice::message`]).
    pub fn words(self) -> &'static str {
        match self {
            Choice::WeaponSkill => "a weapon skill",
            Choice::Style => "a fighting style",
            Choice::Skill => "a skill you are trained in",
            Choice::Element => "an element",
            Choice::Tag => "a kind of creature",
            Choice::School => "a school of magic or an element",
        }
    }

    /// The form a list of a talent's choices (the level-up screen's) says one in, its phrase
    /// [`Content::choice_phrase`]: a weapon skill and a skill as their data writes them,
    /// `label` ("Long Blades", "Open lock"); an element, a school, and a kind of creature as a
    /// sentence says them, `bare` ("fire", "evocation", "goblin").
    pub const fn listed_form(self) -> &'static str {
        match self {
            Choice::WeaponSkill | Choice::Style | Choice::Skill => crate::lang::LABEL_FORM,
            Choice::Element | Choice::Tag | Choice::School => "bare",
        }
    }

    /// What is chosen, as the player reads it in a refusal (`character.choice_*`): "a weapon
    /// skill". [`Choice::words`] is the same in English, for the content's own errors.
    pub fn message(self) -> crate::lang::MessageId {
        use crate::msg;
        match self {
            Choice::WeaponSkill => msg::character::CHOICE_WEAPON_SKILL,
            Choice::Style => msg::character::CHOICE_STYLE,
            Choice::Skill => msg::character::CHOICE_SKILL,
            Choice::Element => msg::character::CHOICE_ELEMENT,
            Choice::Tag => msg::character::CHOICE_TAG,
            Choice::School => msg::character::CHOICE_SCHOOL,
        }
    }

    /// Whether a weapon skill of `role` may be chosen as a weapon skill: one that attacks (a
    /// style is chosen as a style; an armour skill is no weapon's).
    fn attacks(role: Role) -> bool {
        role.attacks()
    }

    /// Whether it chooses a row of the weapon skill table: a weapon skill or a style.
    pub fn is_weapon_skill(self) -> bool {
        matches!(self, Choice::WeaponSkill | Choice::Style)
    }

    /// Every valid choice of this kind, by id, in file order (kinds of creature sorted).
    pub fn options(self, content: &Content) -> Vec<String> {
        match self {
            Choice::WeaponSkill => (content.weapon_skills().ids())
                .filter(|(_, def)| Choice::attacks(def.role))
                .map(|(_, def)| def.id.clone())
                .collect(),
            Choice::Style => (content.weapon_skills().styles())
                .map(|(_, def, _)| def.id.clone())
                .collect(),
            Choice::Skill => content.skills().iter().map(|s| s.id.clone()).collect(),
            Choice::Element => (content.damage_types().iter())
                .filter(|t| !t.physical)
                .map(|t| t.id.clone())
                .collect(),
            Choice::Tag => {
                let mut kinds = content.foe_kinds().to_vec();
                kinds.sort();
                kinds
            }
            Choice::School => (super::School::ALL.iter().map(|s| s.id().to_string()))
                .chain(Choice::Element.options(content))
                .collect(),
        }
    }

    /// The name of the choice `id`, if it is one of this kind.
    pub fn name<'c>(self, content: &'c Content, id: &str) -> Option<&'c str> {
        match self {
            Choice::WeaponSkill | Choice::Style => {
                let skill = content.weapon_skills().id(id)?;
                let def = content.weapon_skills().skill(skill);
                let fits = match self {
                    Choice::Style => def.role == Role::Style,
                    _ => Choice::attacks(def.role),
                };
                fits.then_some(def.name.as_str())
            }
            Choice::Skill => {
                let skill = content.skill_id(id)?;
                Some(content.skill(skill).name.as_str())
            }
            Choice::Element => {
                let kind = content.damage_type_id(id)?;
                let def = content.damage_type(kind);
                (!def.physical).then_some(def.name.as_str())
            }
            Choice::Tag => (content.foe_kinds().iter())
                .find(|t| *t == id)
                .map(String::as_str),
            Choice::School => (super::School::ALL.iter())
                .map(|s| s.id())
                .find(|s| *s == id)
                .or_else(|| Choice::Element.name(content, id)),
        }
    }
}

/// What a talent does, one typed effect, of one area (#1495): each area's enum is in its own
/// module under `talent/` with its sum ([`crate::talent::TalentMods`]'s field of the area) and
/// its one read per kind. A new kind is a variant of its area's enum, its field and its arm in
/// the area's sum, its wiki words in `xtask/src/wiki/talents/<area>.rs`, and its one read.
///
/// The data is flat (`kind = "companion"` as `kind = "dodge"`): the deserializer hands each kind
/// to the enum of its area (the areas' `KINDS`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TalentEffect {
    /// What the holder's companion, familiar, and beasts get ([`BeastEffect`],
    /// `talent/beast.rs`).
    Beast(BeastEffect),
    /// What the holder's attacks get ([`OffenceEffect`], `talent/offence.rs`).
    Offence(OffenceEffect),
    /// What the holder's defences get ([`DefenceEffect`], `talent/defence.rs`).
    Defence(DefenceEffect),
    /// What the holder's body gets: hit points, healing, statuses, diseases ([`VigourEffect`],
    /// `talent/vigour.rs`).
    Vigour(VigourEffect),
    /// What the holder's hunger and meals get ([`HungerEffect`], `talent/hunger.rs`).
    Hunger(HungerEffect),
    /// What the holder's mana and spells get ([`MagicEffect`], `talent/magic.rs`).
    Magic(MagicEffect),
    /// What the holder's senses get ([`SensesEffect`], `talent/senses.rs`).
    Senses(SensesEffect),
    /// What the holder's stealth and sneak attacks get ([`StealthEffect`],
    /// `talent/stealth.rs`).
    Stealth(StealthEffect),
    /// What the holder's movement and burden get ([`MovementEffect`], `talent/movement.rs`).
    Movement(MovementEffect),
    /// The equipment slots the holder's body bars or opens ([`SlotEffect`], `talent/slots.rs`).
    Slots(SlotEffect),
    /// What the holder gets in the dungeon: searching, traps, chests, rooms, doors, digging
    /// ([`DelvingEffect`], `talent/delving.rs`).
    Delving(DelvingEffect),
    /// What the holder's wealth, loot, and standing get ([`FortuneEffect`], `talent/fortune.rs`).
    Fortune(FortuneEffect),
    /// What the holder's growth gets: experience, picks, ranks, skills ([`GrowthEffect`],
    /// `talent/growth.rs`).
    Growth(GrowthEffect),
    /// What the holder's crafts get ([`CraftEffect`], `talent/craft.rs`).
    Craft(CraftEffect),
    /// A birth sign's actives and what makes them stronger ([`SignEffect`], `talent/sign.rs`).
    Sign(SignEffect),
    /// What the holy and the unholy get: smites, rites ([`FaithEffect`],
    /// `talent/faith.rs`).
    Faith(FaithEffect),
    /// The warrior's, berserker's, ascetic's, and hunter's class actives ([`MartialEffect`],
    /// `talent/martial.rs`).
    Martial(MartialEffect),
    /// What the holder's alternative resources get ([`ResourceEffect`], `talent/resource.rs`).
    Resource(ResourceEffect),
    /// What makes the songs, Music's uses, better ([`SongEffect`], `talent/song.rs`).
    Song(SongEffect),
    /// What the holder's allies get ([`AllyEffect`], `talent/ally.rs`).
    Ally(AllyEffect),
}

/// A talent's own active (the abilities menu's Talents group), used as
/// [`crate::action::Action::UseTalent`] with the one verb every ability use has
/// (`use:vigour`, `use:blood_magic`; #644).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TalentActive {
    /// Vigour: hit points back at once, then Winded for a while.
    Vigour,
    /// Blood magic: some hit points (never the last) for some mana.
    BloodMagic,
    /// Invisibility, the duergar's racial active: it fades from sight as the duergar monsters do
    /// (the `fade` effect; the abilities menu's Racial group).
    Fade,
}

impl TalentActive {
    /// Every one, in menu order.
    pub const ALL: &[TalentActive] = &[
        TalentActive::Vigour,
        TalentActive::BloodMagic,
        TalentActive::Fade,
    ];

    /// Its id: its effect's kind, and its replay text (`use:vigour`).
    pub const fn id(self) -> &'static str {
        match self {
            TalentActive::Vigour => "vigour",
            TalentActive::BloodMagic => "blood_magic",
            TalentActive::Fade => "fade",
        }
    }

    /// The one with id `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }
}

/// The free blows a talent may switch on ([`crate::world::FreeBlows`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreeBlowTrigger {
    Cleave,
    GreatCleave,
    Riposte,
    Opportunist,
    /// A melee attack with nothing in hand strikes twice, the second blow at −2 (Flurry).
    Flurry,
    /// A hostile that steps up beside it is struck as it comes (Gatekeeper).
    Gatekeeper,
}

/// Whom a song is sung on ([`super::SongDef::on`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SongOn {
    /// The singer suffers its status (Inspire).
    #[serde(rename = "self")]
    Singer,
    /// Every hostile creature that hears it checks against it (the Lullaby, #873).
    Hearers,
}

impl<'de> Deserialize<'de> for TalentEffect {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let value = toml::Value::deserialize(d)?;
        let Some(kind) = value.get("kind").and_then(toml::Value::as_str) else {
            // No kind, or one that is no string: the derived enum's own words for it.
            return BeastEffect::deserialize(value)
                .map(TalentEffect::Beast)
                .map_err(D::Error::custom);
        };
        let effect = if BeastEffect::KINDS.contains(&kind) {
            BeastEffect::deserialize(value).map(TalentEffect::Beast)
        } else if OffenceEffect::KINDS.contains(&kind) {
            OffenceEffect::deserialize(value).map(TalentEffect::Offence)
        } else if DefenceEffect::KINDS.contains(&kind) {
            DefenceEffect::deserialize(value).map(TalentEffect::Defence)
        } else if VigourEffect::KINDS.contains(&kind) {
            VigourEffect::deserialize(value).map(TalentEffect::Vigour)
        } else if HungerEffect::KINDS.contains(&kind) {
            HungerEffect::deserialize(value).map(TalentEffect::Hunger)
        } else if MagicEffect::KINDS.contains(&kind) {
            MagicEffect::deserialize(value).map(TalentEffect::Magic)
        } else if SensesEffect::KINDS.contains(&kind) {
            SensesEffect::deserialize(value).map(TalentEffect::Senses)
        } else if StealthEffect::KINDS.contains(&kind) {
            StealthEffect::deserialize(value).map(TalentEffect::Stealth)
        } else if MovementEffect::KINDS.contains(&kind) {
            MovementEffect::deserialize(value).map(TalentEffect::Movement)
        } else if SlotEffect::KINDS.contains(&kind) {
            SlotEffect::deserialize(value).map(TalentEffect::Slots)
        } else if DelvingEffect::KINDS.contains(&kind) {
            DelvingEffect::deserialize(value).map(TalentEffect::Delving)
        } else if FortuneEffect::KINDS.contains(&kind) {
            FortuneEffect::deserialize(value).map(TalentEffect::Fortune)
        } else if GrowthEffect::KINDS.contains(&kind) {
            GrowthEffect::deserialize(value).map(TalentEffect::Growth)
        } else if CraftEffect::KINDS.contains(&kind) {
            CraftEffect::deserialize(value).map(TalentEffect::Craft)
        } else if SignEffect::KINDS.contains(&kind) {
            SignEffect::deserialize(value).map(TalentEffect::Sign)
        } else if FaithEffect::KINDS.contains(&kind) {
            FaithEffect::deserialize(value).map(TalentEffect::Faith)
        } else if MartialEffect::KINDS.contains(&kind) {
            MartialEffect::deserialize(value).map(TalentEffect::Martial)
        } else if ResourceEffect::KINDS.contains(&kind) {
            ResourceEffect::deserialize(value).map(TalentEffect::Resource)
        } else if SongEffect::KINDS.contains(&kind) {
            SongEffect::deserialize(value).map(TalentEffect::Song)
        } else if AllyEffect::KINDS.contains(&kind) {
            AllyEffect::deserialize(value).map(TalentEffect::Ally)
        } else {
            // The derived enum's words, every area's kinds listed, under the key as toml says it.
            let unknown = serde::de::value::Error::unknown_variant(kind, TalentEffect::kinds());
            return Err(D::Error::custom(format!("{unknown}\nin `kind`")));
        };
        effect.map_err(D::Error::custom)
    }
}

impl TalentEffect {
    /// Whether it needs a body with equipment slots by default (`TalentDef::needs_slots`): the
    /// slot effects, which bar and open slots.
    pub fn needs_slots(&self) -> bool {
        matches!(self, TalentEffect::Slots(_))
    }

    /// Every `kind` of the data, of every area, in alphabetical order.
    pub fn kinds() -> &'static [&'static str] {
        static KINDS: std::sync::LazyLock<Vec<&'static str>> = std::sync::LazyLock::new(|| {
            let mut kinds: Vec<&'static str> = (BeastEffect::KINDS.iter())
                .chain(OffenceEffect::KINDS.iter())
                .chain(DefenceEffect::KINDS.iter())
                .chain(VigourEffect::KINDS.iter())
                .chain(HungerEffect::KINDS.iter())
                .chain(MagicEffect::KINDS.iter())
                .chain(SensesEffect::KINDS.iter())
                .chain(StealthEffect::KINDS.iter())
                .chain(MovementEffect::KINDS.iter())
                .chain(SlotEffect::KINDS.iter())
                .chain(DelvingEffect::KINDS.iter())
                .chain(FortuneEffect::KINDS.iter())
                .chain(GrowthEffect::KINDS.iter())
                .chain(CraftEffect::KINDS.iter())
                .chain(SignEffect::KINDS.iter())
                .chain(FaithEffect::KINDS.iter())
                .chain(MartialEffect::KINDS.iter())
                .chain(ResourceEffect::KINDS.iter())
                .chain(SongEffect::KINDS.iter())
                .chain(AllyEffect::KINDS.iter())
                .copied()
                .collect();
            kinds.sort_unstable();
            kinds
        });
        &KINDS
    }
}

impl TalentEffect {
    /// The birth sign's active it is, if it is one.
    pub fn sign_active(&self) -> Option<super::SignActive> {
        use super::SignActive as A;
        Some(match self {
            TalentEffect::Sign(SignEffect::HornsGrace { .. }) => A::HornsGrace,
            TalentEffect::Sign(SignEffect::Stare { .. }) => A::TransfixingStare,
            TalentEffect::Sign(SignEffect::Blaze { .. }) => A::Blaze,
            TalentEffect::Sign(SignEffect::FireBreath { damage_type, .. }) => {
                return A::breath_of(damage_type);
            }
            TalentEffect::Sign(SignEffect::HoundsBay { .. }) => A::HoundsBay,
            _ => return None,
        })
    }

    /// The class active it is, if it is one.
    pub fn active(&self) -> Option<super::ClassActive> {
        use super::ClassActive as A;
        Some(match self {
            TalentEffect::Martial(MartialEffect::Rage { .. }) => A::Rage,
            TalentEffect::Martial(MartialEffect::WarCry { .. }) => A::WarCry,
            TalentEffect::Magic(MagicEffect::Cackle { .. }) => A::Cackle,
            TalentEffect::Martial(MartialEffect::Charge { .. }) => A::Charge,
            TalentEffect::Faith(FaithEffect::LayOnHands { .. }) => A::LayOnHands,
            TalentEffect::Faith(FaithEffect::Smite { .. }) => A::Smite,
            TalentEffect::Faith(FaithEffect::HolyWrath { .. }) => A::HolyWrath,
            TalentEffect::Martial(MartialEffect::Roundhouse) => A::Roundhouse,
            TalentEffect::Martial(MartialEffect::StunningStrike { .. }) => A::StunningStrike,
            TalentEffect::Martial(MartialEffect::QuiveringPalm { .. }) => A::QuiveringPalm,
            TalentEffect::Martial(MartialEffect::WindStep { .. }) => A::StepOfTheWind,
            TalentEffect::Martial(MartialEffect::Stillness { .. }) => A::Stillness,
            TalentEffect::Ally(AllyEffect::Sic { .. }) => A::Sic,
            _ => return None,
        })
    }

    /// The name of the active it is, where that is not its talent's (Stillness, on Still mind; a
    /// profane gift's breath, Frost breath on Frost-breathed).
    pub fn active_name(&self) -> Option<&str> {
        match self {
            TalentEffect::Martial(MartialEffect::Stillness { name, .. }) => Some(name),
            TalentEffect::Sign(SignEffect::FireBreath {
                name: Some(name), ..
            }) => Some(name),
            _ => None,
        }
    }

    /// Whether it is handed down once as it is taken (`world/character/heirloom.rs`): Family wealth's gold
    /// and gems, Father's sword's heirloom, a trade's skill and tools.
    pub fn is_handed_down(&self) -> bool {
        matches!(
            self,
            TalentEffect::Fortune(FortuneEffect::StartingGold { .. })
                | TalentEffect::Fortune(FortuneEffect::StartingGems { .. })
                | TalentEffect::Fortune(FortuneEffect::Heirloom { .. })
                | TalentEffect::Craft(CraftEffect::Trade { .. })
        )
    }

    /// Whether it may carry a `while` condition: only a kind the one sum reads
    /// ([`crate::talent::Talents::mods`]), never one read off the talent's effects directly (an
    /// active, a spell given, what is rolled or handed down once when it is taken).
    pub(super) fn may_be_conditional(&self) -> bool {
        self.active().is_none()
            && !matches!(
                self,
                TalentEffect::Vigour(VigourEffect::Vigour { .. })
                    | TalentEffect::Magic(MagicEffect::BloodMagic { .. })
                    | TalentEffect::Stealth(StealthEffect::Fade { .. })
                    | TalentEffect::Magic(MagicEffect::Spell { .. })
                    | TalentEffect::Magic(MagicEffect::SpellMod(_))
                    | TalentEffect::Magic(MagicEffect::SpellType { .. })
                    | TalentEffect::Offence(OffenceEffect::WeaponStamina { .. })
                    | TalentEffect::Growth(GrowthEffect::WeaponValues { .. })
                    | TalentEffect::Growth(GrowthEffect::TakeUpSkills { .. })
                    | TalentEffect::Growth(GrowthEffect::Trains { .. })
                    | TalentEffect::Growth(GrowthEffect::ExtraPick { .. })
                    | TalentEffect::Growth(GrowthEffect::FreePick { .. })
                    | TalentEffect::Fortune(FortuneEffect::StartingGold { .. })
                    | TalentEffect::Fortune(FortuneEffect::StartingGems { .. })
                    | TalentEffect::Fortune(FortuneEffect::Heirloom { .. })
                    | TalentEffect::Craft(CraftEffect::Trade { .. })
                    | TalentEffect::Movement(MovementEffect::TerrainAs { .. })
                    | TalentEffect::Senses(SensesEffect::Scent { .. })
                    | TalentEffect::Senses(SensesEffect::NightSight { .. })
            )
    }

    /// Whether what it names resolves in `content` (statuses, resources, damage types, skills,
    /// weapon skills, races, lights, spells, effects), its times parse, and its choice-keyed
    /// forms have the choice they read; content without a table has nothing to check those ids
    /// by: they stay, and do nothing. Numbers are the data author's (#1205): only a die's sides
    /// and a divisor are kept from 0.
    pub(super) fn check(&self, content: &Content, choice: Option<Choice>) -> Result<(), String> {
        let status = |id: &str| {
            (content.status_ids().next().is_none() || content.status_id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown status `{id}`"))
        };
        let resource = |id: &str| {
            (content.resources().is_empty() || content.resource_id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown resource `{id}`"))
        };
        let damage_type = |id: &str| {
            (content.damage_types().is_empty() || content.damage_type_id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown damage type `{id}`"))
        };
        let light = |id: &str| {
            (content.light_presets().is_empty() || content.light_id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown light preset `{id}`"))
        };
        let weapon_skill = |id: &str| {
            let table = content.weapon_skills();
            (table.skills().is_empty() || table.id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown weapon skill `{id}`"))
        };
        let skill = |id: &str| {
            (content.skills().is_empty() || content.skill_id(id).is_some())
                .then_some(())
                .ok_or_else(|| format!("names an unknown skill `{id}`"))
        };
        // A die's sides and a divisor: 0 would roll an empty range or divide by zero.
        let nonzero = |kind: &str, field: &str, v: u32| {
            (v != 0)
                .then_some(())
                .ok_or_else(|| format!("`{kind}`: {field} is at least 1"))
        };
        match self {
            TalentEffect::Martial(MartialEffect::Rage { stages: 0, .. }) => {
                Err("`rage`: `stages` is at least 1".into())
            }
            TalentEffect::Martial(MartialEffect::RageUnbidden {
                big_share,
                difficulty,
            }) => (*big_share >= 1 && *difficulty >= 0)
                .then_some(())
                .ok_or_else(|| {
                    "`rage_unbidden`: `big_share` is at least 1, `difficulty` at least 0".into()
                }),
            TalentEffect::Martial(MartialEffect::Trample { chance, steps }) => {
                ((1..=100).contains(chance) && (1..=10).contains(steps))
                    .then_some(())
                    .ok_or_else(|| "`trample`: `chance` is 1 to 100, `steps` 1 to 10".into())
            }
            TalentEffect::Resource(ResourceEffect::GrantsResource { resource: id })
            | TalentEffect::Martial(MartialEffect::FlurryCost { resource: id, .. })
            | TalentEffect::Martial(MartialEffect::CatchMissiles { resource: id, .. })
            | TalentEffect::Martial(MartialEffect::Rage { resource: id, .. })
            | TalentEffect::Resource(ResourceEffect::ResourceBuild { resource: id, .. })
            | TalentEffect::Resource(ResourceEffect::ResourceMax { resource: id, .. })
            | TalentEffect::Resource(ResourceEffect::ResourceStart { resource: id, .. })
            | TalentEffect::Resource(ResourceEffect::ResourceRate { resource: id, .. }) => {
                resource(id)
            }
            TalentEffect::Ally(AllyEffect::Sic { status: id, .. })
            | TalentEffect::Song(SongEffect::Virtuoso { status: id })
            | TalentEffect::Delving(DelvingEffect::RoomStatusImmune { status: id })
            | TalentEffect::Vigour(VigourEffect::Vigour { cooldown: id, .. })
            | TalentEffect::Stealth(StealthEffect::SneakKillStatus { status: id })
            | TalentEffect::Martial(MartialEffect::WindStep { status: id })
            | TalentEffect::Martial(MartialEffect::QuiveringPalm { status: id, .. })
            | TalentEffect::Martial(MartialEffect::StunningStrike { status: id, .. })
            | TalentEffect::Martial(MartialEffect::WarCry { status: id, .. })
            | TalentEffect::Offence(OffenceEffect::StatusDamage { status: id, .. })
            | TalentEffect::Senses(SensesEffect::Scent { status: id, .. })
            | TalentEffect::Vigour(VigourEffect::StatusEases { status: id, .. })
            | TalentEffect::Vigour(VigourEffect::StatusLasts { status: id, .. })
            | TalentEffect::Offence(OffenceEffect::Brace { status: id, .. })
            | TalentEffect::Vigour(VigourEffect::NoPenalty { status: id })
            | TalentEffect::Offence(OffenceEffect::CriticalStatus { status: id })
            | TalentEffect::Offence(OffenceEffect::Grip { status: id })
            | TalentEffect::Vigour(VigourEffect::Reprieve { status: id, .. })
            | TalentEffect::Faith(FaithEffect::HolyWrath { status: id, .. }) => status(id),
            // A song a talent cheapens is checked as the songs load (`content/song.rs`).
            TalentEffect::Song(SongEffect::CheaperSong { by, .. }) => match by {
                1..=100 => Ok(()),
                _ => Err("`cheaper_song`: `by` is 1 to 100".into()),
            },
            // A status or a damage type, as a creature's `immune` list (`creature::immunities`).
            TalentEffect::Vigour(VigourEffect::Immune { to }) => {
                if content.status_ids().next().is_none() && content.damage_types().is_empty() {
                    return Ok(());
                }
                match (content.status_id(to), content.damage_type_id(to)) {
                    (Some(_), Some(_)) => Err(format!(
                        "`immune`: `{to}` is both a status and a damage type"
                    )),
                    (None, None) => Err(format!("`immune`: unknown status or damage type `{to}`")),
                    _ => Ok(()),
                }
            }
            // `ally_mod` gives its allies something (talents/README.toml).
            TalentEffect::Ally(AllyEffect::AllyMod {
                to_hit: 0,
                protection: 0,
            }) => Err("`ally_mod`: `to_hit` or `protection` is not 0".into()),
            TalentEffect::Craft(CraftEffect::MakersMark { worth_percent: 0 }) => {
                Err("`makers_mark`: `worth_percent` is 0".into())
            }
            TalentEffect::Craft(CraftEffect::CraftTimePercent { value: 0 }) => {
                Err("`craft_time_percent`: `value` is 0".into())
            }
            TalentEffect::Faith(FaithEffect::PrayerPrice { percent })
                if !(1..=100).contains(percent) =>
            {
                Err(format!(
                    "`prayer_price`: `percent` must be 1 to 100, not {percent}"
                ))
            }
            TalentEffect::Faith(FaithEffect::PietyGain { percent }) if *percent > 1000 => Err(
                format!("`piety_gain`: `percent` must be 0 to 1000, not {percent}"),
            ),
            TalentEffect::Growth(GrowthEffect::Skill { skill: name, .. }) => match (name, choice) {
                (Some(name), _) => skill(name),
                (None, Some(Choice::Skill)) => Ok(()),
                (None, _) => Err(
                    "`skill` names a skill, or is for the chosen one: `choice = \"skill\"`".into(),
                ),
            },
            TalentEffect::Fortune(FortuneEffect::Heirloom { weapons, .. }) => {
                for race in weapons.keys() {
                    if !content.races().list.is_empty() && content.race(race).is_none() {
                        return Err(format!("`heirloom`: names an unknown race `{race}`"));
                    }
                }
                // Its weapons are checked once the objects load (`check_heirlooms`).
                Ok(())
            }
            // Its tools are checked once the objects load (`check_trades`).
            TalentEffect::Craft(CraftEffect::Trade { skill: name, .. }) => skill(name),
            TalentEffect::Growth(GrowthEffect::WeaponValues { skills, .. }) => {
                skills.iter().try_for_each(|id| weapon_skill(id))
            }
            TalentEffect::Growth(GrowthEffect::TakeUpSkills { except, .. }) => {
                except.iter().try_for_each(|id| skill(id))
            }
            TalentEffect::Growth(GrowthEffect::Trains { skill: name, .. }) => skill(name),
            TalentEffect::Growth(GrowthEffect::SchoolMarks {
                skill: Some(name), ..
            }) => skill(name),
            TalentEffect::Offence(OffenceEffect::UnarmedDie { sides }) => {
                nonzero("unarmed_die", "sides", u32::from(*sides))
            }
            TalentEffect::Offence(OffenceEffect::KickDie { sides, .. }) => {
                nonzero("kick_die", "sides", u32::from(*sides))
            }
            // The same rule as a creature's `[creature.invisible]`: its statuses and a cooldown
            // the spent status holds.
            TalentEffect::Stealth(StealthEffect::Fade { cooldown }) => {
                if content.status_ids().next().is_none() {
                    return Ok(());
                }
                super::fading(content, *cooldown).map(|_| ())
            }
            TalentEffect::Faith(FaithEffect::Smite {
                mana_percent,
                per_mana,
                sides,
                ..
            }) => {
                if *mana_percent > 100 {
                    return Err(format!(
                        "`smite`: `mana_percent` must be 0 to 100, not {mana_percent}"
                    ));
                }
                nonzero("smite", "per_mana", u32::from(*per_mana))?;
                nonzero("smite", "sides", u32::from(*sides))
            }
            TalentEffect::Vigour(VigourEffect::MaxHpPerLevels { per_levels, .. }) => {
                nonzero("max_hp_per_levels", "per_levels", u32::from(*per_levels))
            }
            TalentEffect::Magic(MagicEffect::MaxManaPerLevels { per_levels, .. }) => {
                nonzero("max_mana_per_levels", "per_levels", u32::from(*per_levels))
            }
            TalentEffect::Offence(OffenceEffect::FreeBlow {
                one_in: Some(n), ..
            }) => nonzero("free_blow", "one_in", *n),
            TalentEffect::Martial(MartialEffect::Stillness { statuses, .. })
            | TalentEffect::Martial(MartialEffect::Unstoppable { statuses, .. }) => {
                statuses.iter().try_for_each(|id| status(id))
            }
            TalentEffect::Sign(SignEffect::Blaze {
                damage_type: kind,
                fire,
                cooldown,
                ..
            }) => {
                damage_type(kind)?;
                light(fire)?;
                status(cooldown)
            }
            TalentEffect::Senses(SensesEffect::InnerLight { light: l })
            | TalentEffect::Senses(SensesEffect::LanternLight { light: l }) => light(l),
            TalentEffect::Defence(DefenceEffect::Resist {
                damage: Some(kind), ..
            })
            | TalentEffect::Offence(OffenceEffect::Penetration { damage: kind, .. }) => {
                damage_type(kind)
            }
            TalentEffect::Defence(DefenceEffect::Stance { stance }) => {
                match content.stances().find(stance) {
                    Some(super::CombatStance::Martial(_)) => Ok(()),
                    _ => Err(format!("names no martial stance `{stance}`")),
                }
            }
            TalentEffect::Defence(DefenceEffect::Resist { damage: None, .. }) => match choice {
                Some(Choice::Element) => Ok(()),
                _ => Err(
                    "`resist` without a `damage` is for the chosen element: it needs \
                     `choice = \"element\"`"
                        .into(),
                ),
            },
            TalentEffect::Sign(SignEffect::HornsGrace {
                cures, cooldown, ..
            }) => {
                cures.iter().try_for_each(|id| status(id))?;
                status(cooldown)
            }
            TalentEffect::Sign(SignEffect::Stare { range, .. })
            | TalentEffect::Sign(SignEffect::FireBreath { range, .. })
                if !(1..=40).contains(range) =>
            {
                Err(format!("`range` must be 1 to 40, not {range}"))
            }
            TalentEffect::Sign(SignEffect::Stare {
                status: id,
                cooldown,
                ..
            })
            | TalentEffect::Sign(SignEffect::HoundsBay {
                status: id,
                cooldown,
                ..
            }) => {
                status(id)?;
                status(cooldown)
            }
            TalentEffect::Sign(SignEffect::FireBreath {
                damage_type: kind,
                spell,
                cooldown,
                ..
            }) => {
                damage_type(kind)?;
                if super::SignActive::breath_of(kind).is_none() {
                    return Err(format!("no breath does `{kind}` damage"));
                }
                super::spell::check_effect(content, spell, super::effect::EffectShape::Bolt)?;
                status(cooldown)
            }
            TalentEffect::Vigour(VigourEffect::RiseFromAshes {
                status: id,
                spell,
                damage_type: kind,
                ..
            }) => {
                damage_type(kind)?;
                super::spell::check_effect(content, spell, super::effect::EffectShape::Burst)?;
                status(id)
            }
            TalentEffect::Offence(OffenceEffect::Weapon { role, skill, .. }) => match skill {
                Some(id) => weapon_skill(id),
                None if role.is_some() || choice.is_some_and(Choice::is_weapon_skill) => Ok(()),
                None => Err(
                    "`weapon` without a `role` or a `skill` is for the chosen weapon skill \
                     or style: it needs that `choice`"
                        .into(),
                ),
            },
            TalentEffect::Offence(OffenceEffect::Way {
                skills, objects, ..
            }) => {
                if skills.is_empty() && objects.is_empty() {
                    return Err("`way` names no weapon skill, style, or weapon".into());
                }
                // Its weapons are checked once the objects load (`check_heirlooms`).
                skills.iter().try_for_each(|id| weapon_skill(id))
            }
            TalentEffect::Magic(MagicEffect::SpellMod(spec)) => spec.check(content),
            TalentEffect::Magic(MagicEffect::SpellType { when, .. }) => {
                when.iter().try_for_each(|id| damage_type(id))
            }
            TalentEffect::Magic(MagicEffect::SpellHandWeapon { skill }) => match skill {
                Some(id) => weapon_skill(id),
                None if choice == Some(Choice::WeaponSkill) => Ok(()),
                None => Err(
                    "`spell_hand_weapon` without a `skill` is for the chosen weapon \
                             skill: it needs `choice = \"weapon_skill\"`"
                        .into(),
                ),
            },
            TalentEffect::Offence(OffenceEffect::LauncherRange {
                skill: Some(id), ..
            }) => weapon_skill(id),
            // A spell ability names a spell of data/spells/ of its id (content without spells
            // has nothing to check it by).
            TalentEffect::Magic(MagicEffect::Spell { spell }) => {
                if content.spells().is_empty() || content.spell_id(spell).is_some() {
                    Ok(())
                } else {
                    Err(format!("`spell`: no spell `{spell}` in data/spells/"))
                }
            }
            TalentEffect::Offence(OffenceEffect::UnarmedOnHit {
                status: id, chance, ..
            }) => {
                if !(1..=100).contains(chance) {
                    return Err(format!("`unarmed_on_hit`: chance {chance} is not 1 to 100"));
                }
                status(id)
            }
            TalentEffect::Senses(SensesEffect::Vision { profile }) => content
                .vision(profile)
                .map(|_| ())
                .ok_or_else(|| format!("`vision`: names an unknown vision profile `{profile}`")),
            TalentEffect::Beast(BeastEffect::KinTo { tag }) => {
                super::tag::check(tag).map_err(|m| format!("`kin_to`: {m}"))
            }
            TalentEffect::Movement(MovementEffect::TemperatureSpeed { bands }) => {
                crate::talent::WarmthBand::check(bands)
            }
            // Slots are checked once the objects load ([`check_slots`]), the creatures' tags
            // `kin_to` names once the creatures do ([`check_kin`]).
            // Terrain is checked once it has loaded ([`TalentBook::check_terrain`]); the weapon
            // abilities `weapon_stamina` names once they have (`content/weapon_ability.rs`).
            _ => Ok(()),
        }
    }
}

/// One prerequisite of a talent, as it is checked and as it is shown ("Toughness 14").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    /// Another talent.
    Talent(TalentId),
    /// A stat score (the stored score, never the effective one) at least this.
    Stat(Stat, u8),
    /// A skill trained, at this value at least.
    Skill(SkillId, u16),
    /// A weapon skill or style at this value at least.
    WeaponSkill(WeaponSkillId, u16),
    /// Any one of several weapon skills at a value at least ("a melee weapon skill 30").
    AnyWeaponSkill(AnyWeaponSkill),
    /// The chosen weapon skill or style at this value at least (talents with a `choice`).
    Chosen(u16),
    /// A character level.
    Level(u8),
    /// A race, by id: any one of these (`race = ["elf", "half_elf"]`).
    Race(Vec<String>),
    /// Not of this race, by id (`not_race`: Surrender to hunger is not for a ratfolk, who craves
    /// already).
    NotRace(String),
    /// Not of a race whose people all have this skill (`skills` in `races.toml`: a dwarf's
    /// Metalcraft): a Crafts trade is never one the race teaches everyone.
    RaceLacks(SkillId),
    /// Eyes: the race's vision profile, any one of these ids.
    Eyes(Vec<String>),
    /// A class, by id.
    Class(String),
    /// A class ability held, from any source (`active = "rage"`: the berserker's table or a
    /// profane gift alike, [`crate::talent::TalentMods::has_active`]).
    Active(super::ClassActive),
    /// A birth sign's animal, by id.
    Animal(String),
    /// A birth sign's element, by id.
    Element(String),
    /// Born on a lucky day.
    Lucky,
    /// A new character: taken only at character creation (level 1's creation picks).
    Creation,
    /// At least this many corpses of those who think eaten (`eaten`, the eat law's count,
    /// `Progress::laws.eaten`; `world/character/laws.rs`).
    Eaten(u32),
    /// Any one of these ("Intelligence 12 or Appraise 20").
    Either(Vec<Need>),
}

impl Need {
    /// The prerequisite as an item of a refusal's `needs` ([`Need::message`]).
    pub fn arg(&self, content: &Content) -> crate::lang::Arg {
        self.message(content).into()
    }

    /// The prerequisite in words, as a refusal and the Talents page say it, a
    /// `character.talent_needs_*` message: "Toughness 14", "Hardy", "Stealth 25", "to be a
    /// dwarf". A weapon skill is said as its label (#2000); an `any_weapon_skill`'s words are the
    /// data's text inside it.
    pub fn message(&self, content: &Content) -> Msg {
        use crate::msg;
        let number = |n: u32| Arg::Number(i64::from(n));
        // Each one of a list ("a dwarf or an elf"), said with its article.
        let each = |phrase: Phrase| {
            Arg::from(Msg::new(msg::character::TALENT_NEEDS_ONE).role("who", phrase))
        };
        match self {
            Need::Talent(id) => Msg::new(msg::character::TALENT_NEEDS_TALENT)
                .role("talent", content.talent_phrase(*id)),
            Need::Stat(stat, score) => Msg::new(msg::character::TALENT_NEEDS_STAT)
                .role("stat", stat.name())
                .role("score", number(u32::from(*score))),
            Need::Skill(id, value) => Msg::new(msg::character::TALENT_NEEDS_SKILL)
                .role("skill", content.skill_phrase(*id))
                .role("value", number(u32::from(*value))),
            // The weapon skill as a label, as the data writes it ("Twin Blades", #2000).
            Need::WeaponSkill(id, rank) => Msg::new(msg::character::TALENT_NEEDS_WEAPON_SKILL)
                .role("skill", content.weapon_skill_phrase(*id))
                .role("rank", number(u32::from(*rank))),
            Need::AnyWeaponSkill(any) => Msg::new(msg::character::TALENT_NEEDS_ANY_WEAPON_SKILL)
                .role("skill", any.words(content))
                .role("rank", number(u32::from(any.value))),
            Need::Chosen(rank) => Msg::new(msg::character::TALENT_NEEDS_CHOSEN_RANK)
                .role("rank", number(u32::from(*rank))),
            Need::Level(level) => Msg::new(msg::character::TALENT_NEEDS_LEVEL)
                .role("level", number(u32::from(*level))),
            Need::Race(ids) => {
                let races = ids.iter().map(|id| each(content.race_phrase(id))).collect();
                Msg::new(msg::character::TALENT_NEEDS_RACE).role("races", Arg::List(races))
            }
            Need::NotRace(id) => {
                let races = vec![each(content.race_phrase(id))];
                Msg::new(msg::character::TALENT_NEEDS_NOT_RACE).role("races", Arg::List(races))
            }
            Need::Class(id) => {
                Msg::new(msg::character::TALENT_NEEDS_CLASS).role("class", content.class_phrase(id))
            }
            Need::Active(active) => Msg::new(msg::character::TALENT_NEEDS_ACTIVE).role(
                "ability",
                content.ability_phrase(crate::ability::Ability::Class(*active)),
            ),
            Need::RaceLacks(skill) => {
                let races = (content.races().teaching(*skill))
                    .map(|r| each(content.race_phrase(&r.id)))
                    .collect();
                Msg::new(msg::character::TALENT_NEEDS_NOT_RACE).role("races", Arg::List(races))
            }
            Need::Eyes(ids) => {
                let names = (ids.iter())
                    .map(|id| match content.vision(id) {
                        Some(_) => content.vision_phrase(id).into(),
                        None => Arg::id(id.to_lowercase()),
                    })
                    .collect();
                Msg::new(msg::character::TALENT_NEEDS_EYES).role("eyes", Arg::List(names))
            }
            Need::Animal(id) => Msg::new(msg::character::TALENT_NEEDS_ANIMAL)
                .role("animal", content.sign_animal_arg(id)),
            Need::Element(id) => Msg::new(msg::character::TALENT_NEEDS_ELEMENT)
                .role("element", content.sign_element_arg(id)),
            Need::Lucky => msg::character::TALENT_NEEDS_LUCKY.into(),
            Need::Creation => msg::character::TALENT_NEEDS_CREATION.into(),
            Need::Eaten(n) => Msg::new(msg::character::TALENT_NEEDS_EATEN).role("n", number(*n)),
            // "Intelligence 12 or Appraise 20": each joined to the rest by `talent_needs_either`.
            Need::Either(needs) => {
                let mut items: Vec<Msg> = needs.iter().map(|n| n.message(content)).collect();
                let last = items
                    .pop()
                    .expect("an `either` is never empty (its parsing)");
                (items.into_iter().rev()).fold(last, |rest, first| {
                    Msg::new(msg::character::TALENT_NEEDS_EITHER)
                        .role("first", first)
                        .role("rest", rest)
                })
            }
        }
    }

    /// The prerequisite in English ([`Need::message`]): the wiki's and the tests'.
    pub fn words(&self, content: &Content) -> String {
        crate::messages::english_msg(content, &self.message(content))
    }
}

/// A prerequisite met by any one of several weapon skills at a value (`any_weapon_skill`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnyWeaponSkill {
    /// The skills, in file order.
    pub skills: Vec<WeaponSkillId>,
    pub value: u16,
    /// The roles it names, as written, and the skills it names, in the file's order.
    roles: Vec<super::Role>,
    named: Vec<WeaponSkillId>,
}

impl AnyWeaponSkill {
    /// How it is said: "a melee or unarmed weapon skill", "Maces and clubs or Unarmed": the
    /// roles (each `weapon_role:<role>`) in `character.any_weapon_skill_roles`, then each skill
    /// named as its label, all said with "or" (`character.any_weapon_skill_or`).
    pub fn words(&self, content: &Content) -> Arg {
        let or = |items: Vec<Arg>| {
            let mut items = items.into_iter().rev();
            let last = items.next().unwrap_or_else(Arg::empty);
            items.fold(last, |rest, first| {
                Msg::new(crate::msg::character::ANY_WEAPON_SKILL_OR)
                    .role("first", first)
                    .role("rest", rest)
                    .into()
            })
        };
        let mut parts = Vec::new();
        if !self.roles.is_empty() {
            let roles = (self.roles.iter())
                .map(|r| Phrase::id(format!("weapon_role:{}", r.id())).into())
                .collect();
            parts.push(
                Msg::new(crate::msg::character::ANY_WEAPON_SKILL_ROLES)
                    .role("roles", or(roles))
                    .into(),
            );
        }
        parts.extend(self.named.iter().map(|&id| {
            let skill = content.weapon_skill_phrase(id);
            Arg::from(Msg::new(crate::msg::character::ANY_WEAPON_SKILL_NAMED).role("skill", skill))
        }));
        or(parts)
    }
}

/// The prerequisites of a talent: all must hold
/// when it is chosen; none is checked again later.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needs {
    pub talents: Vec<TalentId>,
    /// Scores by stat; 0 asks nothing.
    pub stats: PerStat<u8>,
    pub skills: Vec<(SkillId, u16)>,
    pub weapon_skills: Vec<(WeaponSkillId, u16)>,
    pub any_weapon_skill: Option<AnyWeaponSkill>,
    pub chosen: Option<u16>,
    /// 0 asks nothing.
    pub level: u8,
    pub race: Vec<String>,
    /// A race the character must not be (`not_race`).
    pub not_race: Option<String>,
    /// A skill the race must not teach everyone (`race_lacks`); left out when no race does.
    pub race_lacks: Option<SkillId>,
    /// The race's vision profiles, any one of which will do; empty asks nothing.
    pub eyes: Vec<String>,
    pub class: Option<String>,
    /// A class ability held, from any source (`active`).
    pub active: Option<super::ClassActive>,
    /// The birth sign's animal and element asked, by id, and a lucky day.
    pub animal: Option<String>,
    pub element: Option<String>,
    pub lucky: bool,
    /// Only at character creation (`creation = true`).
    pub creation: bool,
    /// Sapient corpses eaten (`eaten`); 0 asks nothing.
    pub eaten: u32,
    /// Any one of these, if set (`either`): at least two.
    pub either: Vec<Need>,
}

impl Needs {
    /// Whether nothing is asked.
    pub fn is_empty(&self) -> bool {
        *self == Needs::default()
    }

    /// Every prerequisite, in the order they are shown: talents, the class ability (as a
    /// talent is), stats, skills, weapon skills,
    /// the choice, the level, the race (and the one not to be), the eyes, the class, the sign,
    /// creation, the sapients eaten, then any one of the
    /// alternatives.
    pub fn iter(&self) -> impl Iterator<Item = Need> + '_ {
        let talents = self.talents.iter().map(|&t| Need::Talent(t));
        let stats = (self.stats.iter())
            .filter(|&(_, score)| score > 0)
            .map(|(stat, score)| Need::Stat(stat, score));
        let skills = self.skills.iter().map(|&(s, v)| Need::Skill(s, v));
        let weapons = (self.weapon_skills.iter()).map(|&(w, r)| Need::WeaponSkill(w, r));
        let any = self.any_weapon_skill.clone().map(Need::AnyWeaponSkill);
        let chosen = self.chosen.map(Need::Chosen);
        let level = (self.level > 0).then_some(Need::Level(self.level));
        let race = (!self.race.is_empty()).then(|| Need::Race(self.race.clone()));
        let not_race = self.not_race.clone().map(Need::NotRace);
        let race_lacks = self.race_lacks.map(Need::RaceLacks);
        let eyes = (!self.eyes.is_empty()).then(|| Need::Eyes(self.eyes.clone()));
        let class = self.class.clone().map(Need::Class);
        let active = self.active.map(Need::Active);
        let animal = self.animal.clone().map(Need::Animal);
        let element = self.element.clone().map(Need::Element);
        let lucky = self.lucky.then_some(Need::Lucky);
        let creation = self.creation.then_some(Need::Creation);
        let eaten = (self.eaten > 0).then_some(Need::Eaten(self.eaten));
        let either = (!self.either.is_empty()).then(|| Need::Either(self.either.clone()));
        talents
            .chain(active)
            .chain(stats)
            .chain(skills)
            .chain(weapons)
            .chain(any)
            .chain(chosen)
            .chain(level)
            .chain(race)
            .chain(not_race)
            .chain(race_lacks)
            .chain(eyes)
            .chain(class)
            .chain(animal)
            .chain(element)
            .chain(lucky)
            .chain(creation)
            .chain(eaten)
            .chain(either)
    }
}

/// A talent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalentDef {
    pub id: String,
    pub name: String,
    pub tree: TreeId,
    /// What it is chosen for, if it takes a choice.
    pub choice: Option<Choice>,
    /// What it does, in the game's words (the wiki has the rule).
    pub description: String,
    /// What it asks.
    pub needs: Needs,
    /// What it adds.
    pub effects: Vec<TalentEffect>,
    /// What it adds only while the holder suffers a status (`while = "raging"`:
    /// Wild guard's Protection), apart from the plain effects: only the one sum reads them.
    pub effects_while: Vec<(StatusId, TalentEffect)>,
    /// The places in `effects` of those that need a body with equipment slots (a gift's `needs =
    /// "slots"`, the default for the slot effects): dormant in a body without (a beast's,
    /// `world/health/form.rs`), never let go of.
    pub needs_slots: Vec<usize>,
    /// The systems it touches (the coverage list).
    pub systems: Vec<SystemId>,
    /// Given, never picked (a race's, a birth sign's): off every pick list.
    pub granted: bool,
    /// A birth sign's flaw: granted, shown with "but" and dimmed, never a prerequisite.
    pub flaw: bool,
    /// What using its class active costs of an alternative resource:
    /// `resource = { id = "stamina", cost = 6 }` (0 asks only that it is held), if anything.
    pub resource: Option<ResourceCost>,
    /// The side it is held for (`side = "good"`: the paladin's holy powers and Consecrate;
    /// `side = "evil"`: Defile): held only while its holder leans to this side, by the sign of
    /// their alignment ([`TalentDef::held_for`]); taken, it stays taken, so turning back to the
    /// side hands it back. `None`: held whatever the alignment.
    pub side: Option<crate::alignment::Alignment>,
}

/// An ability's cost in an alternative resource: unavailable while the
/// user holds less, and spent as it is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceCost {
    pub resource: ResourceId,
    /// 0 asks only that it is held.
    pub amount: u16,
}

impl TalentDef {
    /// Whether `holder` holds it: always without a `side` of its own, else while they lean to
    /// that side ([`crate::world::Actor::leans`]: the sign of their alignment, never their faith).
    pub fn held_for(&self, holder: &crate::world::Actor) -> bool {
        self.side.is_none_or(|side| holder.leans(side))
    }

    /// Whether anyone may take it: no prerequisites at all.
    pub fn is_free(&self) -> bool {
        !self.granted && self.needs.is_empty()
    }

    /// Its name with the choice it was taken for: "Weapon focus (long blades)".
    pub fn name_for(&self, content: &Content, choice: Option<&str>) -> String {
        match (self.choice, choice) {
            (Some(kind), Some(id)) => {
                let name = kind.name(content, id).unwrap_or(id);
                format!("{} ({})", self.name, name.to_lowercase())
            }
            _ => self.name.clone(),
        }
    }
}

/// Every talent, the trees, the systems, and the settings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TalentBook {
    pub trees: Vec<TreeDef>,
    pub systems: Vec<SystemDef>,
    list: Vec<TalentDef>,
    ids: BTreeMap<String, TalentId>,
    /// What a maker's mark adds to an item's worth, in percent (the most a `makers_mark` effect
    /// says; 0 with none).
    mark_percent: u32,
}

impl TalentBook {
    /// What a marked item is worth more, in percent (Maker's mark's `worth_percent`, the most
    /// any talent says; `Worked::value`).
    pub fn mark_percent(&self) -> u32 {
        self.mark_percent
    }

    pub fn get(&self, id: TalentId) -> &TalentDef {
        &self.list[usize::from(id.0)]
    }

    /// The talent with data id `name`.
    pub fn id(&self, name: &str) -> Option<TalentId> {
        self.ids.get(name).copied()
    }

    /// Every talent with its id, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (TalentId, &TalentDef)> {
        (0u16..).zip(&self.list).map(|(i, t)| (TalentId(i), t))
    }

    /// Every talent of `tree`, in file order.
    pub fn of_tree(&self, tree: TreeId) -> impl Iterator<Item = (TalentId, &TalentDef)> {
        self.iter().filter(move |(_, t)| t.tree == tree)
    }

    /// Adds a talent defined outside `data/talents/` (a profane gift, `content/profane.rs`),
    /// after every other; its id is checked unique by the caller.
    pub(super) fn add(&mut self, def: TalentDef) -> TalentId {
        let id = TalentId(self.list.len() as u16);
        self.ids.insert(def.id.clone(), id);
        self.list.push(def);
        id
    }

    /// Whether the terrain the effects name (`terrain_as`) is in `content`, once its terrain has
    /// loaded (after the talents; content without terrain has nothing to check them by).
    pub(super) fn check_terrain(&self, content: &Content) -> Result<(), ContentError> {
        if content.terrain_defs().is_empty() {
            return Ok(());
        }
        for (_, def) in self.iter() {
            for effect in &def.effects {
                let TalentEffect::Movement(MovementEffect::TerrainAs { terrains, like, .. }) =
                    effect
                else {
                    continue;
                };
                if let Some(id) =
                    (terrains.iter().chain([like])).find(|id| content.terrain_id(id).is_none())
                {
                    return Err(ContentError::new(
                        &format!("data/talents/{}.toml", def.id),
                        format!("talent `{}` names an unknown terrain `{id}`", def.id),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Whether every free pick (`free_pick`) names a talent of the book that may be picked:
    /// not a granted one, so a pick list can offer it.
    pub(super) fn check_free_picks(&self) -> Result<(), ContentError> {
        for (_, def) in self.iter() {
            for effect in &def.effects {
                let TalentEffect::Growth(GrowthEffect::FreePick { talent, .. }) = effect else {
                    continue;
                };
                if self.id(talent).is_none_or(|t| self.get(t).granted) {
                    return Err(ContentError::new(
                        &format!("data/talents/{}.toml", def.id),
                        format!(
                            "talent `{}`: `free_pick` names `{talent}`, no talent that may be \
                             picked",
                            def.id
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Every talent with its id, tree by tree in display order, each tree in file order: the
    /// order pick lists and the Talents page use.
    pub fn by_tree(&self) -> impl Iterator<Item = (TalentId, &TalentDef)> {
        (0u8..)
            .zip(&self.trees)
            .flat_map(|(i, _)| self.of_tree(TreeId(i)))
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn tree(&self, id: TreeId) -> &TreeDef {
        &self.trees[usize::from(id.0)]
    }

    /// Whether it has a class tree: whether the classes' level tables give anything.
    pub fn has_class_tree(&self) -> bool {
        self.trees.iter().any(|t| t.class)
    }

    pub fn tree_id(&self, name: &str) -> Option<TreeId> {
        (self.trees.iter().position(|t| t.id == name)).map(|i| TreeId(i as u8))
    }

    pub fn system(&self, id: SystemId) -> &SystemDef {
        &self.systems[usize::from(id.0)]
    }

    pub fn system_id(&self, name: &str) -> Option<SystemId> {
        (self.systems.iter().position(|s| s.id == name)).map(|i| SystemId(i as u8))
    }

    /// The talents that name `system`, in file order.
    pub fn of_system(&self, system: SystemId) -> impl Iterator<Item = (TalentId, &TalentDef)> {
        self.iter()
            .filter(move |(_, t)| t.systems.contains(&system))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TalentFile {
    #[serde(default)]
    tree: Vec<TreeSpec>,
    #[serde(default)]
    system: Vec<SystemSpec>,
    #[serde(default)]
    talent: Vec<TalentSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TreeSpec {
    id: String,
    name: String,
    description: String,
    #[serde(default)]
    class: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemSpec {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TalentSpec {
    id: String,
    name: String,
    tree: String,
    choice: Option<Choice>,
    description: String,
    #[serde(default)]
    needs: NeedsSpec,
    #[serde(default)]
    effects: Vec<EffectSpec>,
    #[serde(default)]
    systems: Vec<String>,
    #[serde(default)]
    granted: bool,
    #[serde(default)]
    flaw: bool,
    resource: Option<CostSpec>,
    side: Option<crate::alignment::Alignment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CostSpec {
    id: String,
    #[serde(default)]
    cost: u16,
}

/// One effect as written: its kind and fields, and the status it counts only under, if any
/// (`while = "raging"`; the effect's own fields are checked by [`TalentEffect`]).
#[derive(Deserialize)]
struct EffectSpec {
    #[serde(rename = "while", default)]
    under: Option<String>,
    #[serde(flatten)]
    effect: TalentEffect,
}

/// `effects` split into the plain ones and those under a status, each checked; a `while` on
/// content without statuses has nothing to check it by, and its effect does nothing.
#[allow(clippy::type_complexity)]
fn split_effects(
    specs: Vec<EffectSpec>,
    content: &Content,
    choice: Option<Choice>,
) -> Result<(Vec<TalentEffect>, Vec<(StatusId, TalentEffect)>), String> {
    let (mut plain, mut under) = (Vec::new(), Vec::new());
    for spec in specs {
        spec.effect.check(content, choice)?;
        let Some(name) = spec.under else {
            plain.push(spec.effect);
            continue;
        };
        if !spec.effect.may_be_conditional() {
            return Err(format!(
                "`while = \"{name}\"` is only for an effect the talents' sum reads, not {:?}",
                spec.effect
            ));
        }
        match content.status_id(&name) {
            Some(status) => under.push((status, spec.effect)),
            None if content.status_ids().next().is_none() => {}
            None => return Err(format!("`while` names an unknown status `{name}`")),
        }
    }
    Ok((plain, under))
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct NeedsSpec {
    talents: Vec<String>,
    stats: BTreeMap<String, u8>,
    skills: BTreeMap<String, u16>,
    weapon_skills: BTreeMap<String, u16>,
    any_weapon_skill: Option<AnySpec>,
    chosen: Option<u16>,
    level: u8,
    race: Option<OneOrMany>,
    /// A race the character must not be.
    not_race: Option<String>,
    /// A skill the race must not teach everyone (a Crafts trade's own).
    race_lacks: Option<String>,
    /// One vision profile or several, any one of which will do.
    eyes: Option<OneOrMany>,
    class: Option<String>,
    /// A class ability held, by its id (`active = "rage"`), from whatever gives it.
    active: Option<String>,
    animal: Option<String>,
    element: Option<String>,
    lucky: bool,
    /// Only at character creation: never a level's pick.
    creation: bool,
    /// Sapient corpses eaten, at least.
    eaten: u32,
    /// Alternatives: any one of what it asks will do (`either = { stats = { intelligence = 12
    /// }, skills = { appraise = 20 } }`).
    either: Option<Box<NeedsSpec>>,
}

/// `any_weapon_skill = { roles = ["melee"], of = ["unarmed"], value = 30 }`: any skill of
/// those roles, or any named, at that value.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AnySpec {
    #[serde(default)]
    roles: Vec<super::Role>,
    #[serde(default)]
    of: Vec<String>,
    value: u16,
}

/// Resolves `any_weapon_skill` against `content`'s weapon skills; `None` without them.
fn resolve_any(spec: AnySpec, content: &Content) -> Result<Option<AnyWeaponSkill>, String> {
    let table = content.weapon_skills();
    if table.skills().is_empty() {
        return Ok(None);
    }
    let mut named = Vec::new();
    for name in &spec.of {
        let id =
            (table.id(name)).ok_or_else(|| format!("needs an unknown weapon skill `{name}`"))?;
        named.push(id);
    }
    let skills: Vec<WeaponSkillId> = (table.ids())
        .filter(|(id, def)| spec.roles.contains(&def.role) || named.contains(id))
        .map(|(id, _)| id)
        .collect();
    Ok(Some(AnyWeaponSkill {
        skills,
        value: spec.value,
        roles: spec.roles,
        named,
    }))
}

/// A talent as read, before the talents it needs are known.
struct Pending<'a> {
    file: &'a str,
    spec: TalentSpec,
}

/// Resolves `spec`'s prerequisites against `content` and the talent `ids`.
fn resolve_needs(
    spec: NeedsSpec,
    ids: &BTreeMap<String, TalentId>,
    content: &Content,
) -> Result<Needs, String> {
    let mut talents = Vec::new();
    for name in spec.talents {
        let id = *ids
            .get(&name)
            .ok_or_else(|| format!("needs an unknown talent `{name}`"))?;
        talents.push(id);
    }
    let mut stats = PerStat::splat(0u8);
    for (name, score) in spec.stats {
        let stat = Stat::from_id(&name).ok_or_else(|| format!("needs an unknown stat `{name}`"))?;
        stats[stat] = score;
    }
    // Content without skills (no `data/skills/`) has nothing to measure a skill need by:
    // it is left out, as skill affixes are; weapon skills likewise.
    let mut skills = Vec::new();
    for (name, value) in spec.skills {
        if content.skills().is_empty() {
            break;
        }
        let id =
            (content.skill_id(&name)).ok_or_else(|| format!("needs an unknown skill `{name}`"))?;
        skills.push((id, value));
    }
    let mut weapon_skills = Vec::new();
    for (name, value) in spec.weapon_skills {
        if content.weapon_skills().skills().is_empty() {
            break;
        }
        let id = (content.weapon_skills().id(&name))
            .ok_or_else(|| format!("needs an unknown weapon skill `{name}`"))?;
        weapon_skills.push((id, value));
    }
    let any_weapon_skill = match spec.any_weapon_skill {
        Some(any) => resolve_any(any, content)?,
        None => None,
    };
    // A race, class, or eyes is checked against its table when the content has one; without
    // (a fixture), the need stays and is simply never met.
    let race = spec.race.as_ref().map_or(&[][..], OneOrMany::ids).to_vec();
    for race in race.iter().chain(&spec.not_race) {
        if !content.races().list.is_empty() && content.race(race).is_none() {
            return Err(format!("needs an unknown race `{race}`"));
        }
    }
    if let Some(class) = &spec.class
        && !content.classes().is_empty()
        && content.class(class).is_none()
    {
        return Err(format!("needs an unknown class `{class}`"));
    }
    let active = match &spec.active {
        Some(id) => Some(
            super::ClassActive::from_id(id)
                .ok_or_else(|| format!("needs an unknown class ability `{id}`"))?,
        ),
        None => None,
    };
    // A skill no race teaches everyone asks nothing: the need is left out, and so are its words.
    let race_lacks = match &spec.race_lacks {
        Some(_) if content.skills().is_empty() => None,
        Some(name) => {
            let id = (content.skill_id(name))
                .ok_or_else(|| format!("`race_lacks`: unknown skill `{name}`"))?;
            content.races().teaching(id).next().map(|_| id)
        }
        None => None,
    };
    let eyes = spec.eyes.as_ref().map_or(&[][..], OneOrMany::ids).to_vec();
    if let Some(unknown) = eyes.iter().find(|e| content.vision(e).is_none()) {
        return Err(format!("needs unknown eyes `{unknown}` (a vision profile)"));
    }
    let either = match spec.either {
        Some(alternatives) => {
            // Content without skills (a fixture) leaves a skill alternative out, as above.
            let alternatives = resolve_needs(*alternatives, ids, content)?;
            alternatives.iter().collect()
        }
        None => Vec::new(),
    };
    Ok(Needs {
        talents,
        stats,
        skills,
        weapon_skills,
        any_weapon_skill,
        chosen: spec.chosen,
        level: spec.level,
        race,
        not_race: spec.not_race,
        race_lacks,
        eyes,
        class: spec.class,
        active,
        animal: spec.animal,
        element: spec.element,
        lucky: spec.lucky,
        creation: spec.creation,
        eaten: spec.eaten,
        either,
    })
}

/// Every `heirloom` and `way` effect names weapons (objects load after the talents): the first
/// that names something else, in words.
pub(super) fn check_heirlooms(content: &Content) -> Result<(), String> {
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            let (kind, named): (&str, Vec<&String>) = match effect {
                TalentEffect::Fortune(FortuneEffect::Heirloom {
                    weapons, fallback, ..
                }) => ("heirloom", weapons.values().chain([fallback]).collect()),
                TalentEffect::Offence(OffenceEffect::Way { objects, .. }) => {
                    ("way", objects.iter().collect())
                }
                _ => continue,
            };
            for object in named {
                let weapon = (content.object_id(object)).and_then(|o| content.object(o).kind);
                if !matches!(weapon, Some(ItemKind::Weapon | ItemKind::Launcher)) {
                    return Err(format!(
                        "talent `{}`: `{kind}`: `{object}` is not a weapon",
                        def.id
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Every `bars_slot` and `opens_slot` names a slot (the slots load with the objects, after the
/// talents): a bar never a grip's (a hand, or a `ready` slot: a body changes, a grip does not),
/// an opening a slot gated to a class or grown. The first that does not, in words.
pub(super) fn check_slots(content: &Content) -> Result<(), String> {
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            let TalentEffect::Slots(effect) = effect else {
                continue;
            };
            let id = effect.slot();
            let bad = |m: &str| format!("talent `{}`: `{id}`: {m}", def.id);
            if content.slots().is_empty() {
                continue;
            }
            let Some(slot) = content.slot_id(id) else {
                return Err(bad("no such slot in data/slots.toml"));
            };
            let slot = content.slot(slot);
            match effect {
                SlotEffect::BarsSlot { .. } if slot.hand || slot.action == ActionKind::Ready => {
                    return Err(bad("`bars_slot` never bars a hand or a `ready` slot"));
                }
                SlotEffect::OpensSlot { .. } if slot.class.is_none() && !slot.grown => {
                    return Err(bad(
                        "`opens_slot` opens only a slot gated to a class, or a grown one",
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Every `kin_to` names a tag some creature carries (creatures load after the talents): the
/// first that does not, in words.
pub(super) fn check_kin(content: &Content) -> Result<(), String> {
    if content.creature_defs().is_empty() {
        return Ok(());
    }
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            if let TalentEffect::Beast(BeastEffect::KinTo { tag }) = effect
                && content.tagged(tag).next().is_none()
            {
                return Err(format!(
                    "talent `{}`: `kin_to`: no creature carries tag `{tag}`",
                    def.id
                ));
            }
        }
    }
    Ok(())
}

/// Every `trade` effect's tools are kit lines that resolve (objects load after the talents):
/// the first that does not, in words.
pub(super) fn check_trades(content: &Content) -> Result<(), String> {
    for (_, def) in content.talents().iter() {
        for effect in &def.effects {
            if let TalentEffect::Craft(CraftEffect::Trade { tools, .. }) = effect {
                (content.kit_lines(tools))
                    .map_err(|m| format!("talent `{}`: `trade`: {m}", def.id))?;
            }
        }
    }
    Ok(())
}

/// Parses the talent table: the settings (`[[tree]]`, `[[system]]`) and the talents, resolved
/// against `content`, which must have its skills, weapon skills, races, classes, vision profiles,
/// and damage types already.
pub(super) fn parse<'a>(
    files: impl IntoIterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<TalentBook, ContentError> {
    let mut first_file = None;
    let mut trees: Vec<(&str, TreeSpec)> = Vec::new();
    let mut systems: Vec<(&str, SystemSpec)> = Vec::new();
    let mut pending: Vec<Pending<'a>> = Vec::new();
    for (file, text) in files {
        first_file.get_or_insert(file);
        let parsed: TalentFile =
            toml::from_str(text).map_err(|e| ContentError::new(file, e.to_string()))?;
        trees.extend(parsed.tree.into_iter().map(|t| (file, t)));
        systems.extend(parsed.system.into_iter().map(|s| (file, s)));
        pending.extend(parsed.talent.into_iter().map(|spec| Pending { file, spec }));
    }
    let first_file = first_file.unwrap_or("data/talents/");
    let mut book = TalentBook {
        trees: Vec::new(),
        systems: Vec::new(),
        list: Vec::new(),
        ids: BTreeMap::new(),
        mark_percent: 0,
    };
    let mut tree_files: BTreeMap<String, &str> = BTreeMap::new();
    for (file, t) in trees {
        if let Some(first) = tree_files.insert(t.id.clone(), file) {
            return Err(duplicate_id("tree", &t.id, file, first));
        }
        book.trees.push(TreeDef {
            id: t.id,
            name: t.name,
            description: t.description,
            class: t.class,
        });
    }
    let mut system_files: BTreeMap<String, &str> = BTreeMap::new();
    for (file, s) in systems {
        if let Some(first) = system_files.insert(s.id.clone(), file) {
            return Err(duplicate_id("system", &s.id, file, first));
        }
        book.systems.push(SystemDef {
            id: s.id,
            name: s.name,
        });
    }
    if book.trees.len() > usize::from(u8::MAX) || book.systems.len() > usize::from(u8::MAX) {
        return Err(ContentError::new(
            first_file,
            "too many trees or systems (at most 255)",
        ));
    }
    if pending.len() > usize::from(u16::MAX) {
        return Err(ContentError::new(first_file, "too many talents"));
    }
    // Every id first, so a talent may need one defined after it.
    let mut files: BTreeMap<String, &str> = BTreeMap::new();
    for (i, p) in pending.iter().enumerate() {
        let spec = &p.spec;
        if spec.id.is_empty() || spec.id.contains(':') || spec.id.contains(char::is_whitespace) {
            return Err(ContentError::new(
                p.file,
                format!("`{}` is no talent id", spec.id),
            ));
        }
        if let Some(first) = files.insert(spec.id.clone(), p.file) {
            return Err(duplicate_id("talent", &spec.id, p.file, first));
        }
        book.ids.insert(spec.id.clone(), TalentId(i as u16));
    }
    for p in pending {
        let spec = p.spec;
        let err = |m: String| ContentError::new(p.file, format!("talent `{}`: {m}", spec.id));
        let tree = (book.tree_id(&spec.tree))
            .ok_or_else(|| err(format!("unknown tree `{}`", spec.tree)))?;
        let mut systems = Vec::new();
        for name in &spec.systems {
            let id = (book.system_id(name)).ok_or_else(|| {
                err(format!(
                    "names a system `{name}` that is not in the list (data/talents/systems/)"
                ))
            })?;
            systems.push(id);
        }
        let needs = resolve_needs(spec.needs, &book.ids, content).map_err(err)?;
        let (effects, effects_while) =
            split_effects(spec.effects, content, spec.choice).map_err(err)?;
        let resource = match &spec.resource {
            None => None,
            Some(cost) => {
                let resource = content.resource_id(&cost.id).ok_or_else(|| {
                    err(format!(
                        "costs a resource `{}` that is not in data/resources.toml",
                        cost.id
                    ))
                })?;
                Some(ResourceCost {
                    resource,
                    amount: cost.cost,
                })
            }
        };
        book.list.push(TalentDef {
            id: spec.id,
            name: spec.name,
            tree,
            choice: spec.choice,
            description: spec.description,
            needs,
            needs_slots: (effects.iter().enumerate())
                .filter(|(_, e)| e.needs_slots())
                .map(|(i, _)| i)
                .collect(),
            effects,
            effects_while,
            systems,
            granted: spec.granted,
            flaw: spec.flaw,
            resource,
            side: spec.side,
        });
    }
    book.mark_percent = (book.list.iter())
        .flat_map(|t| &t.effects)
        .filter_map(|e| match e {
            TalentEffect::Craft(CraftEffect::MakersMark { worth_percent }) => Some(*worth_percent),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    Ok(book)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentFiles;

    /// The built-in content with the talent table replaced by `settings` and `talents`.
    fn load(settings: &str, talents: &[(&str, &str)]) -> Result<Content, ContentError> {
        let mut files = ContentFiles::builtin();
        files.remove("data/talents.toml");
        files.remove("data/talents/");
        // The profane gifts are talents of a tree these settings lack.
        files.remove("data/profane/");
        files.remove("campaigns/ascmearc/data/profane/");
        // So are the templates.
        files.remove("data/templates/");
        // Background stories name talents of the built-in set.
        files.remove("data/background.toml");
        // And the familiar's top-rung templates.
        files.remove("data/familiars.toml");
        files.insert("data/talents.toml", settings);
        for (name, text) in talents {
            files.insert(&format!("data/talents/{name}.toml"), text);
        }
        Content::load(&files)
    }

    const SETTINGS: &str = r#"
[[tree]]
id = "vigour"
name = "Vigour"
description = "Hit points."
[[tree]]
id = "shadow"
name = "Shadow"
description = "Stealth."
[[system]]
id = "hit_points"
name = "Hit points"
[[system]]
id = "stealth"
name = "Stealth"
"#;

    const HEALTHY: &str = r#"
[[talent]]
id = "healthy"
name = "Healthy"
tree = "vigour"
description = "Faster healing."
effects = [{ kind = "healing_percent", value = 25 }]
systems = ["hit_points"]
"#;

    const HARDY: &str = r#"
[[talent]]
id = "hardy"
name = "Hardy"
tree = "vigour"
description = "More hit points."
needs = { stats = { toughness = 17 }, talents = ["healthy"] }
effects = [{ kind = "max_hp_per_levels", per_levels = 4, at_least = 3 }]
systems = ["hit_points"]
"#;

    fn err(result: Result<Content, ContentError>) -> String {
        match result {
            Ok(_) => panic!("loaded"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn talents_load_with_needs_and_effects() {
        let content = load(SETTINGS, &[("healthy", HEALTHY), ("hardy", HARDY)]).expect("loads");
        let book = content.talents();
        assert_eq!(book.len(), 2);
        let hardy = book.get(book.id("hardy").expect("hardy"));
        assert_eq!(hardy.tree, book.tree_id("vigour").expect("tree"));
        let needs: Vec<String> = hardy.needs.iter().map(|n| n.words(&content)).collect();
        assert_eq!(
            needs,
            ["Healthy", "Toughness 17"],
            "talents first, then scores"
        );
        assert_eq!(hardy.effects.len(), 1);
        assert!(!hardy.is_free());
        assert!(book.get(book.id("healthy").expect("healthy")).is_free());
        assert_eq!(book.by_tree().count(), 2);
    }

    /// A talent that gives the Rage ability, and one that needs that ability (`active`).
    const FURY: &str = r#"
[[talent]]
id = "fury"
name = "Fury"
tree = "vigour"
description = "Rage."
effects = [{ kind = "rage", resource = "rage", stages = 1 }]
systems = ["hit_points"]
"#;

    const WILD: &str = r#"
[[talent]]
id = "wild"
name = "Wild"
tree = "vigour"
description = "Raging, heal faster."
needs = { active = "rage" }
effects = [{ kind = "healing_percent", value = 5 }]
systems = ["hit_points"]
"#;

    /// Whether whoever holds `held` may take Wild.
    fn may_take_wild(held: &[&str]) -> Result<(), crate::talent::Refusal> {
        let content = load(SETTINGS, &[("fury", FURY), ("wild", WILD)]).expect("loads");
        let mut talents = crate::talent::Talents::default();
        for id in held {
            talents.take(&content, true, id, None);
        }
        let (stats, skills, weapons) = Default::default();
        let who = crate::talent::Candidate {
            talents: &talents,
            stats: &stats,
            skills: &skills,
            weapon_skills: &weapons,
            level: 1,
            race: None,
            class: None,
            eyes: None,
            sign: None,
            lucky: false,
            stripped: &std::collections::BTreeSet::new(),
            eaten: 0,
        };
        let book = content.talents();
        crate::talent::may_take(
            &content,
            &who,
            book.get(book.id("wild").expect("wild")),
            None,
        )
    }

    #[test]
    fn needs_active_is_met_by_the_class_active() {
        assert_eq!(may_take_wild(&["fury"]), Ok(()));
    }

    #[test]
    fn needs_active_unmet_without_it() {
        let content = load(SETTINGS, &[("fury", FURY), ("wild", WILD)]).expect("loads");
        let Err(crate::talent::Refusal::Unmet(needs)) = may_take_wild(&[]) else {
            panic!("taken without Rage");
        };
        // Said as the abilities menu names the ability: its talent's name here.
        let words: Vec<String> = needs.iter().map(|n| n.words(&content)).collect();
        assert_eq!(words, ["Fury"]);
    }

    #[test]
    fn a_consecrate_talent_effect_is_unknown() {
        // The rite is a spell now (`data/spells/consecrate.toml`), never a talent's effect.
        let rite = HEALTHY.replace(
            r#"{ kind = "healing_percent", value = 25 }"#,
            r#"{ kind = "consecrate", mana = 15, time = "1m" }"#,
        );
        let e = err(load(SETTINGS, &[("healthy", &rite)]));
        assert!(e.contains("consecrate"), "{e}");
    }

    #[test]
    fn a_duplicate_id_names_both_files() {
        let e = err(load(
            SETTINGS,
            &[("healthy", HEALTHY), ("hardy", HARDY), ("twin", HEALTHY)],
        ));
        assert!(e.contains("duplicate talent id `healthy`"), "{e}");
        assert!(e.contains("data/talents/healthy.toml"), "{e}");
    }

    #[test]
    fn an_effect_under_a_status_is_kept_apart_and_checked() {
        let with = |effects: &str| {
            let text = format!(
                "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                 systems = [\"hit_points\"]\neffects = [{effects}]\n"
            );
            load(
                SETTINGS,
                &[("healthy", HEALTHY), ("hardy", HARDY), ("x", &text)],
            )
        };
        let content = with(
            "{ kind = \"dodge\", value = 1 }, { kind = \"dodge\", value = 2, while = \"raging\" }",
        )
        .expect("loads");
        let book = content.talents();
        let x = book.get(book.id("x").expect("x"));
        let raging = content.status_id("raging").expect("raging");
        assert_eq!(
            x.effects,
            vec![TalentEffect::Defence(DefenceEffect::Dodge { value: 1 })]
        );
        assert_eq!(
            x.effects_while,
            vec![(
                raging,
                TalentEffect::Defence(DefenceEffect::Dodge { value: 2 })
            )]
        );
        // Alone, it is something to do.
        with("{ kind = \"dodge\", value = 2, while = \"raging\" }").expect("loads");
        assert!(
            err(with("{ kind = \"dodge\", value = 2, while = \"sulking\" }"))
                .contains("unknown status `sulking`")
        );
        assert!(
            err(with("{ kind = \"dodge\", value = 2, whilst = \"raging\" }"))
                .contains("unknown field")
        );
        // An active is used, not summed: no condition on it.
        assert!(
            err(with(
                "{ kind = \"rage\", resource = \"rage\", stages = 1, while = \"raging\" }"
            ))
            .contains("only for an effect the talents' sum reads")
        );
    }

    /// `ally_mod` that gives its allies nothing is refused (#3020).
    #[test]
    fn an_ally_mod_of_nothing_is_refused() {
        let text = "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                    systems = [\"hit_points\"]\neffects = [{ kind = \"ally_mod\" }]\n";
        let e = err(load(SETTINGS, &[("x", text)]));
        assert!(
            e.contains("`ally_mod`: `to_hit` or `protection` is not 0"),
            "{e}"
        );
    }

    /// A stamina discount names the weapon actives it cheapens: none for every one is gone with
    /// Drillmaster (#3009).
    #[test]
    fn a_weapon_stamina_naming_no_abilities_is_refused() {
        let text = "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                    systems = [\"hit_points\"]\neffects = [{ kind = \"weapon_stamina\", value = 1 }]\n";
        let e = err(load(
            SETTINGS,
            &[("healthy", HEALTHY), ("hardy", HARDY), ("x", text)],
        ));
        assert!(e.contains("missing field `abilities`"), "{e}");
    }

    /// No talent raises its own casts' rungs any more (#3112: Empower and Archmage are gone): a
    /// `spell_mod` with `rungs` is refused at load.
    #[test]
    fn spell_mod_refuses_rungs() {
        let text = "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                    systems = [\"hit_points\"]\neffects = [{ kind = \"spell_mod\", rungs = 1 }]\n";
        let e = err(load(
            SETTINGS,
            &[("healthy", HEALTHY), ("hardy", HARDY), ("x", text)],
        ));
        assert!(e.contains("unknown field `rungs`"), "{e}");
    }

    /// Hallowed ground is gone with Sanctuary (#3118): a `sanctuary` effect is refused at load.
    #[test]
    fn a_sanctuary_effect_is_unknown() {
        let text = "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                    systems = [\"hit_points\"]\neffects = [{ kind = \"sanctuary\", mana = 30, \
                    time = \"1m\", radius = 2, lasts = \"1h\", regen = 300 }]\n";
        let e = err(load(
            SETTINGS,
            &[("healthy", HEALTHY), ("hardy", HARDY), ("x", text)],
        ));
        assert!(e.contains("unknown variant `sanctuary`"), "{e}");
    }

    #[test]
    fn bad_prerequisites_and_effects_are_refused() {
        let bad = |body: &str| {
            let text = format!(
                "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                 systems = [\"hit_points\"]\n{body}\n"
            );
            err(load(
                SETTINGS,
                &[("healthy", HEALTHY), ("hardy", HARDY), ("x", &text)],
            ))
        };
        // Alignment bars nothing: it is no prerequisite.
        assert!(
            bad("effects = [{ kind = \"dodge\", value = 1 }]\n\
                 needs = { requires_alignment = { min = \"good\" } }")
            .contains("unknown field")
        );
        // The spell hooks (the spell scaling design §7.1) filter by known tags.
        assert!(
            bad("effects = [{ kind = \"spell_mod\", sides = 1, when = [\"sneezing\"] }]")
                .contains("no school, kind, shape, damage type, or spell")
        );
        assert!(
            bad("effects = [{ kind = \"spell_mod\", sides = 1, lift = 10 }]")
                .contains("unknown field")
        );
        assert!(
            bad("effects = [{ kind = \"dodge\", value = 1 }]\nneeds = { race = \"orc\" }")
                .contains("unknown race")
        );
        assert!(
            bad("effects = [{ kind = \"dodge\", value = 1 }]\nneeds = { eyes = \"xray\" }")
                .contains("unknown eyes")
        );
        assert!(
            bad("effects = [{ kind = \"weapon_values\", to = 10, skills = [\"x\"] }]")
                .contains("unknown weapon skill `x`")
        );
        assert!(
            bad("effects = [{ kind = \"skill\", value = 25 }]").contains("`choice = \"skill\"`")
        );
        // The Shadow and Wayfarer effects name what exists (#239).
        assert!(
            bad("effects = [{ kind = \"terrain_as\", terrains = [\"lava\", \"bog\"], like = \"floor\" }]")
                .contains("unknown terrain `bog`")
        );
        assert!(
            bad("effects = [{ kind = \"lantern_light\", light = \"sun\" }]")
                .contains("unknown light preset")
        );
        // The element gifts' (#268): Blaze names what exists.
        let blaze = |fields: &str| bad(&format!("effects = [{{ kind = \"blaze\", {fields} }}]"));
        let ok = "damage = \"2d6\", damage_type = \"fire\", spell = \"blaze\", \
                  fire = \"arrow_fire\", burns = 60, cooldown = \"burnt_out\"";
        let fields = ok.replace("\"arrow_fire\"", "\"sun\"");
        assert!(blaze(&format!("radius = 1, {fields}")).contains("unknown light preset"));
        let fields = ok.replace("\"burnt_out\"", "\"smouldering\"");
        assert!(blaze(&format!("radius = 1, {fields}")).contains("unknown status"));
        let fields = ok.replace("\"fire\",", "\"plasma\",");
        assert!(blaze(&format!("radius = 1, {fields}")).contains("unknown damage type"));
        assert!(
            bad("effects = [{ kind = \"scent\", status = \"sniffles\", radius = 4 }]")
                .contains("unknown status")
        );
        assert!(bad("effects = [{ kind = \"kick_die\", sides = 0 }]").contains("at least 1"));
        let no_system = "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                         effects = [{ kind = \"dodge\", value = 1 }]\nsystems = [\"nope\"]\n";
        assert!(
            err(load(
                SETTINGS,
                &[("healthy", HEALTHY), ("hardy", HARDY), ("x", no_system)]
            ))
            .contains("not in the list")
        );
    }

    #[test]
    fn a_trade_names_its_skill_and_tools_and_the_races_it_is_closed_to() {
        let trade = |needs: &str, effect: &str| {
            let text = format!(
                "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
                 systems = [\"hit_points\"]\nneeds = {{ {needs} }}\neffects = [{effect}]\n"
            );
            load(
                SETTINGS,
                &[("healthy", HEALTHY), ("hardy", HARDY), ("x", &text)],
            )
        };
        let smith = r#"{ kind = "trade", skill = "metalcraft", dice = "3d6", tools = ["piece*3", { wield = "pick_axe" }, "gem:garnet:uncut|gem:zircon:uncut"] }"#;
        let content = trade(r#"creation = true, race_lacks = "metalcraft""#, smith).expect("loads");
        let book = content.talents();
        let def = book.get(book.id("x").expect("x"));
        let metalcraft = content.skill_id("metalcraft").expect("metalcraft");
        assert!(def.needs.iter().any(|n| n == Need::RaceLacks(metalcraft)));
        assert!(def.effects[0].is_handed_down());
        // Its words name every race whose people all have the skill, in file order.
        assert_eq!(
            Need::RaceLacks(metalcraft).words(&content),
            "not to be a dwarf or a duergar"
        );
        // A skill no race teaches everyone asks nothing: the need is left out.
        let content = trade(r#"race_lacks = "woodcraft""#, smith).expect("loads");
        let book = content.talents();
        assert!(book.get(book.id("x").expect("x")).needs.is_empty());
        for (needs, effect, why) in [
            (
                r#"race_lacks = "smithing""#,
                smith,
                "unknown skill `smithing`",
            ),
            (
                "",
                r#"{ kind = "trade", skill = "smithing", dice = "3d6" }"#,
                "unknown skill",
            ),
            (
                "",
                r#"{ kind = "trade", skill = "mining", dice = "3d6", tools = ["spork"] }"#,
                "unknown object `spork`",
            ),
            (
                "",
                r#"{ kind = "trade", skill = "mining", dice = "3d6", tools = ["gem:garnet:shiny"] }"#,
                "no cut",
            ),
            (
                "",
                r#"{ kind = "trade", skill = "mining", dice = "3d6", while = "raging" }"#,
                "while",
            ),
        ] {
            let e = err(trade(needs, effect));
            assert!(e.contains(why), "{effect}: {e}");
        }
    }

    #[test]
    fn choices_list_their_options() {
        let focus = r#"
[[talent]]
id = "weapon_focus"
name = "Weapon focus"
tree = "vigour"
choice = "weapon_skill"
description = "d"
needs = { chosen = 20 }
effects = [{ kind = "melee_damage", value = 1 }]
systems = ["hit_points"]
"#;
        let content = load(SETTINGS, &[("healthy", HEALTHY), ("focus", focus)]).expect("loads");
        let options = Choice::WeaponSkill.options(&content);
        assert!(options.iter().any(|o| o == "long_blades"), "{options:?}");
        assert!(
            !options.iter().any(|o| o == "duelist"),
            "styles are no weapon skills"
        );
        assert!(
            Choice::Style
                .options(&content)
                .iter()
                .any(|o| o == "duelist")
        );
        assert_eq!(Choice::Element.name(&content, "fire"), Some("fire"));
        assert_eq!(Choice::Skill.name(&content, "stealth"), Some("Stealth"));
        assert!(
            Choice::Skill
                .options(&content)
                .iter()
                .any(|o| o == "appraise")
        );
        assert_eq!(Choice::Element.name(&content, "slashing"), None);
    }

    /// The load error of a talent whose one effect is `effect`.
    fn with_effect(effect: &str) -> String {
        let text = format!(
            "[[talent]]\nid = \"x\"\nname = \"X\"\ntree = \"vigour\"\ndescription = \"d\"\n\
             systems = [\"hit_points\"]\neffects = [{effect}]\n"
        );
        err(load(SETTINGS, &[("x", &text)]))
    }

    #[test]
    fn a_smite_mode_effect_is_unknown() {
        let e = with_effect("{ kind = \"smite_mode\", mode = \"banish\" }");
        assert!(e.contains("unknown variant `smite_mode`"), "{e}");
    }

    #[test]
    fn a_retribution_effect_is_unknown() {
        let e = with_effect("{ kind = \"retribution\", resource = \"rage\", cost = 4 }");
        assert!(e.contains("unknown variant `retribution`"), "{e}");
    }

    #[test]
    fn an_avatar_effect_is_unknown() {
        let e = with_effect("{ kind = \"avatar\", hands_cost_percent = 50 }");
        assert!(e.contains("unknown variant `avatar`"), "{e}");
    }

    #[test]
    fn the_built_in_talents_load() {
        let content = crate::test_support::builtin();
        assert!(
            content.talents().len() >= 12,
            "{} talents",
            content.talents().len()
        );
    }

    /// Every effect kind of [`TalentEffect`] is documented in `data/talents/README.toml`, the
    /// content's schema notes (#1535): a comment line `#   kind ...` names it. The kinds are
    /// read from the sources, each area's enum's variants in snake case as serde names them
    /// (#1495), and each area's `KINDS` are checked against them; together they are
    /// [`TalentEffect::kinds`], every kind once.
    #[test]
    fn readme_documents_every_effect_kind() {
        let readme = include_str!("../../../../assets/data/talents/README.toml");
        let variants = |source: &str, head: &str| -> Vec<String> {
            let start = source.find(head).expect("the enum");
            let body = &source[start..];
            let body = &body[..body.find("\n}\n").expect("the enum's end")];
            (body.lines())
                .filter_map(|l| l.strip_prefix("    "))
                .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()))
                .map(|l| {
                    let name = l.split(|c: char| !c.is_ascii_alphanumeric()).next();
                    let mut snake = String::new();
                    for (i, c) in name.unwrap_or_default().chars().enumerate() {
                        if c.is_ascii_uppercase() && i > 0 {
                            snake.push('_');
                        }
                        snake.push(c.to_ascii_lowercase());
                    }
                    snake
                })
                .collect()
        };
        let areas: [(&str, &str, &[&str]); 20] = [
            (
                "ally",
                include_str!("../talent/ally.rs"),
                &AllyEffect::KINDS,
            ),
            (
                "beast",
                include_str!("../talent/beast.rs"),
                &BeastEffect::KINDS,
            ),
            (
                "craft",
                include_str!("../talent/craft.rs"),
                &CraftEffect::KINDS,
            ),
            (
                "defence",
                include_str!("../talent/defence.rs"),
                &DefenceEffect::KINDS,
            ),
            (
                "delving",
                include_str!("../talent/delving.rs"),
                &DelvingEffect::KINDS,
            ),
            (
                "faith",
                include_str!("../talent/faith.rs"),
                &FaithEffect::KINDS,
            ),
            (
                "fortune",
                include_str!("../talent/fortune.rs"),
                &FortuneEffect::KINDS,
            ),
            (
                "growth",
                include_str!("../talent/growth.rs"),
                &GrowthEffect::KINDS,
            ),
            (
                "hunger",
                include_str!("../talent/hunger.rs"),
                &HungerEffect::KINDS,
            ),
            (
                "magic",
                include_str!("../talent/magic.rs"),
                &MagicEffect::KINDS,
            ),
            (
                "martial",
                include_str!("../talent/martial.rs"),
                &MartialEffect::KINDS,
            ),
            (
                "movement",
                include_str!("../talent/movement.rs"),
                &MovementEffect::KINDS,
            ),
            (
                "offence",
                include_str!("../talent/offence.rs"),
                &OffenceEffect::KINDS,
            ),
            (
                "resource",
                include_str!("../talent/resource.rs"),
                &ResourceEffect::KINDS,
            ),
            (
                "senses",
                include_str!("../talent/senses.rs"),
                &SensesEffect::KINDS,
            ),
            (
                "sign",
                include_str!("../talent/sign.rs"),
                &SignEffect::KINDS,
            ),
            (
                "slot",
                include_str!("../talent/slots.rs"),
                &SlotEffect::KINDS,
            ),
            (
                "song",
                include_str!("../talent/song.rs"),
                &SongEffect::KINDS,
            ),
            (
                "stealth",
                include_str!("../talent/stealth.rs"),
                &StealthEffect::KINDS,
            ),
            (
                "vigour",
                include_str!("../talent/vigour.rs"),
                &VigourEffect::KINDS,
            ),
        ];
        let mut kinds: Vec<String> = Vec::new();
        for (area, source, listed) in areas {
            let head = format!(
                "pub enum {}{}Effect {{",
                area[..1].to_uppercase(),
                &area[1..]
            );
            let mut read = variants(source, &head);
            read.sort();
            assert_eq!(read, listed, "{area}: KINDS are its variants, sorted");
            kinds.extend(read);
        }
        let mut every: Vec<&str> = kinds.iter().map(String::as_str).collect();
        every.sort_unstable();
        assert_eq!(every, TalentEffect::kinds(), "every kind of one area");
        assert!(every.windows(2).all(|w| w[0] != w[1]), "every kind once");
        assert!(kinds.len() > 200, "{} kinds read", kinds.len());
        // An entry's head runs to the first double space: `kind { fields }`, or several kinds
        // that share their words, `pick_lock, steal`.
        let named = |kind: &str| {
            (readme.lines())
                .filter_map(|l| l.strip_prefix("#   "))
                .filter_map(|rest| rest.split("  ").next())
                .flat_map(|head| head.split(", "))
                .any(|head| head.split(' ').next() == Some(kind))
        };
        let missing: Vec<&String> = kinds.iter().filter(|k| !named(k)).collect();
        assert!(missing.is_empty(), "undocumented effect kinds: {missing:?}");
    }
}
