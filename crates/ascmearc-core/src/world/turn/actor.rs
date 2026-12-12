//! Actors: the player and creatures.

pub use super::actor_key::{ActorKey, Noticed, PLAYER_KEY};
use crate::action::AttackKind;
use crate::alignment::{Alignment, Band, Score};
use crate::burden::Burden;
use crate::combat::{self, Attack, Category, Defence, Health, Profile, Target};
use crate::content::Effect as ItemEffect;
use crate::content::{
    ActionKind, Benefit, CombatStance, Content, CreatureId, DamageTypeId, FactionId, Grip, Hide,
    MAX_SPEED, ObjectDef, ObjectId, RaceDef, Role, SpellId, StatusId, TwoWeapons, VisionProfile,
    WeaponSkillId,
};
use crate::damage::{Protection, Resistances};
use crate::disease::Diseases;
use crate::door::{Key, Lock};
use crate::equipment::Equipment;
use crate::geom::{Dir, Pos};
use crate::hunger::{Hunger, Satiation};
use crate::ident::Ident;
use crate::magic::Mods;
use crate::noise::Heard;
use crate::object::{Stack, Weight, weight_of};
use crate::resource::Pools;
use crate::skills::{Effect, SkillId, Skills};
use crate::stats::{PerStat, Stat, StatDamage, Stats};
use crate::status::Effects;
use crate::talent::{SharedMods, TalentMods, Talents};
use crate::time::GameTime;
use crate::weapon_skills::WeaponSkills;
use crate::world::{Ally, FreeBlows, Talk};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::LazyLock;

/// Stable actor identity. Ids are never reused within a run; actors ready at the same moment act
/// in ascending id order, after the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ActorId(pub u32);

impl fmt::Display for ActorId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Player,
    Creature,
}

/// A fixed, looping patrol route: what a creature does while no hostile is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patrol {
    pub route: Vec<Dir>,
    /// Index of the next step to take.
    pub step: usize,
}

/// What a creature remembers between its actions; all `None` while
/// it goes about its routine. The player has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mind {
    /// Where it last saw a hostile it has since lost sight of: it goes there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<Pos>,
    /// Where it heard a noise whose source it could not see: it goes to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noise: Option<Pos>,
    /// Where it left its routine (its patrol route, or the cell it waited on) to fight or look:
    /// it walks back there once nothing is about, then carries on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<Pos>,
    /// The turn a blow of the player's found it while it was unseen (`world/creatures/unseen.rs`): the
    /// player sees it for that turn. Not part of its routine: [`Mind::is_calm`] ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glimpsed: Option<u64>,
    /// It quailed at a roaring weapon's kill (`world/combat/roar.rs`): it is not checked again
    /// until it goes back to its routine, the fight over for it. Not part of its routine:
    /// [`Mind::is_calm`] ignores it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heard_roar: bool,
}

impl Mind {
    /// Whether it is going about its routine (what the player knows of it aside).
    pub fn is_calm(&self) -> bool {
        self.last_seen.is_none() && self.noise.is_none() && self.post.is_none()
    }

    /// Whether it holds nothing at all (left out of saves).
    pub fn is_empty(&self) -> bool {
        *self == Mind::default()
    }
}

/// What an attack draws on and trains: a weapon
/// skill and a fighting style, each if any ([`Actor::attack_skills`]). A kick draws on unarmed
/// fighting alone: it is made whatever the hands hold, so it is fought in no style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttackSkills {
    pub skill: Option<WeaponSkillId>,
    pub style: Option<WeaponSkillId>,
}

impl AttackSkills {
    /// A weapon skill alone, in no style.
    pub fn only(skill: Option<WeaponSkillId>) -> Self {
        Self { skill, style: None }
    }

    /// Both, in the order they train (and their news is said): the weapon skill, then the style.
    pub fn trained(self) -> impl Iterator<Item = WeaponSkillId> {
        [self.skill, self.style].into_iter().flatten()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub id: ActorId,
    /// The actor's key for keyed draws (`rng.rs`, "Actor keys"): [`PLAYER_KEY`] for the player,
    /// else the level, cell, and second it was made at and a counter of those made there then
    /// (`depths:1/12,5@3600#0`; `Draws::actor_key`). Unique in the run and stable: unlike `id`,
    /// never moved by how many actors were made before it.
    pub key: ActorKey,
    pub kind: ActorKind,
    /// Its body's type: its own, or a form's while one shapes it ([`Actor::underneath`]). Its
    /// faction and side read [`Actor::true_type`].
    pub creature: CreatureId,
    /// Its own self under a form (`world/health/form.rs`): its true type, the form status, and
    /// what the form adds to its scores. `None` in its own body, and left out of saves then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underneath: Option<crate::world::Underneath>,
    pub level: Ident,
    pub pos: Pos,
    pub patrol: Option<Patrol>,
    /// Scheduler energy (`world/turn/schedule.rs`): the actor may act while this is
    /// at least 0. It gains the creature type's speed per second of game time while the actor is
    /// on the current level; an action costs 1000 per second it takes.
    pub energy: i64,
    /// Noises the actor heard since it last acted, in the order heard (see
    /// [`crate::noise`]): where each was made, its kind, and how loud it was here. A creature's
    /// list is what it may react to in its next action ([`crate::World`]'s `creature_turn`, where
    /// the AI reads it) and is cleared as it acts; the player's covers the turn that last passed
    /// and becomes the perceived sounds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heard: Vec<Heard>,
    /// What a creature has in mind (`world/creatures/ai.rs`).
    #[serde(default, skip_serializing_if = "Mind::is_empty")]
    pub mind: Mind,
    /// The actors it has noticed (`world/combat/notice.rs`), by [`Actor::key`], each with the
    /// turn it last saw it (`WorldState::turn`): it sees a hostile only once noticed. Forgotten
    /// `[notice] memory_turns` after it last saw it, at its next look. Left out of saves while
    /// empty; a `BTreeMap`, so no hash order.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "super::actor_key::save_noticed"
    )]
    pub noticed: Noticed,
    /// Whether its last action was a wait (the player's `s`, each turn of `S` and `b`; a
    /// creature's AI wait): it is still, and harder to notice (`[notice] still`). Set by each
    /// action it takes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waited: bool,
    /// What it carries, lettered `a` on (see [`crate::object`]).
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "crate::exact::vec"
    )]
    pub inventory: Vec<Stack>,
    /// What of its inventory it wears and wields, by slot ([`crate::equipment`]). Others see
    /// what a creature wears and wields; never what else it carries.
    #[serde(default, skip_serializing_if = "Equipment::is_empty")]
    pub equipment: Equipment,
    /// Its scores and potentials ([`crate::stats`]): from its creature type,
    /// the player's from the scenario. Known to the rules (and dev tools) for every actor; the
    /// player is shown only their own scores. Rules read them through
    /// [`Actor::effective_stats`], which magic items raise and status effects and stat damage
    /// may lower.
    pub stats: Stats,
    /// Hit points left; at 0 or below it is dead.
    pub hp: i32,
    /// What its maximum hit points add to its Toughness: the creature type's `base_hp`, the
    /// player's race and class (the scenario's `hp`).
    pub hp_base: i32,
    /// Progress toward its next hit point back, while it is hurt, in hundredths of a second of
    /// game time at the normal pace: each second adds its healing rate in
    /// percent (100 normally, 200 resting, less or none while a status slows it), and every
    /// [`combat::regen_seconds`] × 100 of it is a hit point.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub regen: u32,
    /// Mana left: the second pool beside hit points, which magic spends
    /// (`World::spend_mana`, the one way).
    #[serde(default, skip_serializing_if = "is_nought")]
    pub mana: i32,
    /// What its maximum mana adds to its mental stats' modifiers: the creature type's `mana`, the
    /// player's race and class (the scenario's `mana`) and what their levels added.
    #[serde(default, skip_serializing_if = "is_nought")]
    pub mana_base: i32,
    /// Progress toward its next point of mana back, like [`Actor::regen`] toward a hit point:
    /// each second adds its mana rate in percent, and every [`crate::mana::regen_seconds`] × 100
    /// of it is a point.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub mana_regen: u32,
    /// The alternative resources it holds ([`crate::resource`]): pools
    /// beside hit points and mana that something granted it (Rage, Inspiration), in resource order.
    /// None for most actors (creatures get none); changed only through `World::grant_resource`,
    /// `gain_resource`, `spend_resource`, `end_resource`, and time passing (`World::live`).
    #[serde(default, skip_serializing_if = "Pools::is_empty")]
    pub resources: Pools,
    /// Its trained skills, with their values and training marks ([`crate::skills`]): its creature
    /// type's, the player's from their race and class. Every other skill is untrained: it gives
    /// nothing. Known to the rules (and dev tools) for every actor; the player is shown only their
    /// own trained skills' values.
    #[serde(default, skip_serializing_if = "Skills::is_empty")]
    pub skills: Skills,
    /// Its stat training marks, a signed pile per stat (`World::train_stat`):
    /// the player's, paid out by the checks (`World::settle`); creatures earn none. Never shown.
    #[serde(default, skip_serializing_if = "unmarked")]
    pub stat_marks: PerStat<i32>,
    /// The status effects it suffers ([`crate::status`]).
    #[serde(default, skip_serializing_if = "Effects::is_empty")]
    pub effects: Effects,
    /// The diseases it carries, incubating or showing ([`crate::disease`]).
    #[serde(default, skip_serializing_if = "Diseases::is_empty")]
    pub diseases: Diseases,
    /// The points its diseases took off its scores, mending once none shows ([`StatDamage`]).
    #[serde(default, skip_serializing_if = "StatDamage::is_none")]
    pub damage: StatDamage,
    /// The points drains took off its scores for good, by stat (`World::drain`): already off
    /// [`Actor::stats`], counted so a temple's mending can give them back.
    #[serde(default, skip_serializing_if = "undrained")]
    pub drained: PerStat<u8>,
    /// Its rank and marks in every weapon skill ([`crate::weapon_skills`]): a creature's from its
    /// type, the player's from their race and class. Only the player trains. The player is shown
    /// their own ranks; what a rank gives stays hidden.
    #[serde(default, skip_serializing_if = "WeaponSkills::is_empty")]
    pub weapon_skills: WeaponSkills,
    /// The faction its level placed it in, if not its type's (`faction` in a level legend entry:
    /// peaceful creatures in the showcase). Read the one that counts with [`Actor::faction`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faction_override: Option<FactionId>,
    /// Its grade ([`crate::grade`]): −1 lesser, +1 greater, 0
    /// neither, drawn as it is made. Read through [`Actor::graded`]. Left out of saves at 0.
    #[serde(default, skip_serializing_if = "is_ungraded")]
    pub grade: i8,
    /// The creature that summoned it (`world/creatures/summon.rs`), if one did: it
    /// counts toward that summoner's live summons. Left out of saves while `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summoner: Option<ActorId>,
    /// What it was made of, a half cut off one of its type or what crawled out of a corpse
    /// (docs/design/monster-dread.md §5.5, `world/creatures/split.rs`): its kill pays less and counts for
    /// no quest. Left out of saves while `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_from: Option<crate::world::creatures::split::Split>,
    /// Whose ally it is, and what it was told (`world/allies/ally.rs`): a summon or a
    /// companion on the player's side. `None` for every other actor, and left out of saves
    /// then, so runs without allies save and hash as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ally: Option<Ally>,
    /// When a risen creature that serves no one departs (`world/magic/corpse_spell.rs`: Rouse the
    /// dead's berserk), or a summoned one the player struck (its ally's `until`,
    /// `world/people/provoke.rs`): it leaves nothing when it falls again. `None` for every other actor, and
    /// left out of saves and hashes then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub risen: Option<GameTime>,
    /// Its alignment score ([`crate::alignment`]): the player's, when the
    /// content has alignment rules; creatures have none, and stand where [`Actor::nature`]
    /// says. Moved only by `World::shift_alignment`; never shown as a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<Score>,
    /// Where its level placed it between good and evil, if not where its type stands (an
    /// `alignment` in a level legend entry). Read the one that counts with [`Actor::nature`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment_override: Option<Alignment>,
    /// The faith it professes (`content/faith.rs`): the player's, their people's from creation
    /// (changed only by heresy); `None` professes nothing (every creature, and a character of
    /// content without faiths). Left out of saves and hashes while `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faith: Option<crate::content::FaithId>,
    /// How fed it is: the player's, when the content has hunger; creatures
    /// do not hunger (`None`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub satiation: Option<Satiation>,
    /// Its combat stance: the player chooses theirs; creatures stay neutral.
    #[serde(default, skip_serializing_if = "CombatStance::is_neutral")]
    pub stance: CombatStance,
    /// The free blows it is given: none until talents and class
    /// abilities give them. Read through `World::free_blows_of`.
    #[serde(default, skip_serializing_if = "FreeBlows::is_none")]
    pub free_blows: FreeBlows,
    /// The talents it holds ([`crate::talent`]), by id: the player's picks;
    /// a creature's empty until data gives it some. What they do is read through
    /// [`Actor::talent_mods`].
    #[serde(default, skip_serializing_if = "Talents::is_empty")]
    pub talents: Talents,
    /// The talents an old altar gave it for life (Chosen, a
    /// talent; Forsaken, a flaw), each also held in [`Actor::talents`]: never a
    /// level's pick, put back with a race's and a birth sign's gifts whenever those are
    /// (`world/character/stars.rs`), and marked as the altar's where talents are shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boons: Vec<crate::talent::Taken>,
    /// The spells it has learned for good (`world/magic/learn.rs`), each with the
    /// rank it knows it at (1 to `MAX_SPELL_RANK`; `world/magic/spell_rank.rs`): learned from
    /// grimoires, and a class ability's spell once its grimoire has deepened it (at rank 1 a
    /// class's spell is not here: its talents give it); both are what [`Actor::knows_spell`]
    /// asks, and [`Actor::spell_rank`] reads the rank. Rank 0 is a class's spell forgotten by a
    /// miscast (`world/magic/forget.rs`): not known.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spells: BTreeMap<SpellId, u8>,
    /// Its streak of melee blows at one creature (Relentless): `None`
    /// for an actor without the talent, or before its first blow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub streak: Option<crate::world::Streak>,
    /// The unique character its level made it (`npc` in a level legend entry), whose dialogue it
    /// speaks rather than its type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub npc: Option<Ident>,
    /// How far its talk has got: which line comes next, which mutter, and
    /// whether the player has met it.
    #[serde(default, skip_serializing_if = "Talk::is_new")]
    pub talk: Talk,
    /// The level it first left following the player down or up a staircase
    /// (`world/levels/stair_followers.rs`), where its kill counts for a quest; `None` for one that
    /// never followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<Ident>,
    /// Until when the rage of a unique's Wakes power it wears sleeps, once it woke in it
    /// (Beornhama's, `world/health/wakes.rs`); `None` before it ever woke.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rage_sleeps: Option<GameTime>,
    /// What its unique weapons keep of the blows it took: a Tally's debt, a Grudge's grudges
    /// (`world/combat/tally.rs`). Left out of saves and hashes while empty.
    #[serde(
        default,
        skip_serializing_if = "crate::world::combat::tally::Tallies::is_empty"
    )]
    pub tallies: crate::world::combat::tally::Tallies,
    /// Where it stood as its last turn ended and how many turns in a row ended there, while it
    /// bears a unique shield with the Plant power (the Eorðfæst, `world/combat/plant.rs`); `None`
    /// for everyone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planted: Option<crate::world::Planted>,
    /// What its unique boots have gathered (Lēohtfōt's momentum, Fǣgerfōt's Dodge,
    /// `world/combat/gather.rs`); `None` for everyone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gathered: Option<crate::world::Gathered>,
    /// Whether it has checked against a unique's Parley, and whether it holds its hand
    /// (the Friþwebbe's, `world/creatures/parley.rs`); `None` for one that never checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truce: Option<crate::world::Truce>,
    /// Its shield: temporary hit points that damage takes first, until a moment
    /// (`world/health/shield.rs`). Read through [`Actor::shield_at`]; `None` for one that holds
    /// none, and left out of saves then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<crate::world::Shield>,
    /// When it froze, while it stands in a chunk of a world out of focus
    /// (`docs/design/continuous-world.md` §5.3, `world/turn/freeze.rs`): its own moment, for it
    /// may have come there after the chunk froze. `None` while it runs, and left out of saves
    /// then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frozen_at: Option<GameTime>,
}

fn is_ungraded(n: &i8) -> bool {
    *n == 0
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn is_nought(n: &i32) -> bool {
    *n == 0
}

fn unmarked(marks: &PerStat<i32>) -> bool {
    marks.iter().all(|(_, n)| n == 0)
}

/// Whether no drain took anything ([`Actor::drained`]).
pub(crate) fn undrained(drained: &PerStat<u8>) -> bool {
    drained.iter().all(|(_, n)| n == 0)
}

impl Actor {
    /// Its own creature type, under any form ([`Actor::underneath`]).
    pub fn true_type(&self) -> CreatureId {
        self.underneath
            .as_ref()
            .map_or(self.creature, |u| u.creature)
    }

    /// The faction it fights for: the one its level placed it in, else its true type's (a form
    /// never changes it).
    pub fn faction(&self, content: &Content) -> Option<FactionId> {
        self.faction_override
            .or(content.creature(self.true_type()).faction)
    }

    /// Which side of good and evil it is on: an actor with a score by its
    /// band's side, else the one its level placed it on, else its true type's.
    pub fn nature(&self, content: &Content) -> Alignment {
        match (self.alignment, content.alignment()) {
            (Some(score), Some(rules)) => rules.band(score).side(),
            _ => (self.alignment_override).unwrap_or(content.creature(self.true_type()).alignment),
        }
    }

    /// Whether it leans to `side` (`docs/design/faithless-priest-paladin.md`): a score of 1 or
    /// more is good, −1 or less evil, exactly 0 neither. Without a score (no alignment rules)
    /// it leans every way: a sided power is held then ([`crate::content::TalentDef::held_for`]).
    pub fn leans(&self, side: Alignment) -> bool {
        self.alignment.is_none_or(|score| match side {
            Alignment::Good => score.value() >= 1,
            Alignment::Evil => score.value() <= -1,
            Alignment::Neutral => score.value() == 0,
        })
    }

    /// Its alignment band: its score's, or for a creature, which has
    /// none, the band its nature counts as ([`Alignment::band`]). Neutral without alignment
    /// rules.
    pub fn band(&self, content: &Content) -> Band {
        match (self.alignment, content.alignment()) {
            (Some(score), Some(rules)) => rules.band(score),
            (_, None) => Band::Neutral,
            (None, Some(_)) => self.nature(content).band(),
        }
    }

    /// What everything it wears and wields does to it (their global
    /// effects, [`Mods::worn`]).
    pub fn mods(&self, content: &Content) -> Mods {
        Mods::worn(&self.inventory, &self.equipment, content)
    }

    /// The vision profile (an index into [`Content::vision_profiles`]) a unique item it wears
    /// lets it see with (Vision), if any: the first.
    pub fn worn_vision(&self, content: &Content) -> Option<usize> {
        crate::magic::worn_powers(&self.inventory, &self.equipment, content).find_map(|p| match p {
            crate::content::Power::Vision(index) => Some(*index),
            _ => None,
        })
    }

    /// The key of what it is told when a unique item it wears wards off `status` (Ward), if one
    /// does: the item's `power.message`, a line of data (`content::data_line::ward`).
    pub fn ward(&self, content: &Content, status: StatusId) -> Option<String> {
        self.equipment.items().find_map(|(_, item)| {
            let id = self.inventory.get(item)?.magic()?.unique.as_deref()?;
            match content.unique(id)?.power.as_ref()? {
                crate::content::Power::Ward { status: s, .. } if *s == status => {
                    Some(crate::content::data_line::ward(id))
                }
                _ => None,
            }
        })
    }

    /// The eyes it sees with: `base` (its type's profile, or the player's),
    /// with what a unique item it wears gives (Vision), what its status effects lend (a
    /// potion's Owl-eyed), and a `vision` talent's (a template's: a celestial familiar's
    /// darkvision; the player's base already is it), each where it is better: the lower
    /// threshold, the farther darkvision, ultraviolet if any sees it. Its id and name stay the
    /// base's.
    pub fn eyes<'c>(
        &self,
        content: &'c Content,
        base: &'c VisionProfile,
    ) -> Cow<'c, VisionProfile> {
        let lent = (self.effects.iter()).filter_map(|e| content.status(e.status).vision);
        let talent = (!self.talents.is_empty())
            .then(|| self.talent_mods(content).senses.vision)
            .flatten();
        let mut eyes = (self.worn_vision(content).into_iter())
            .chain(lent)
            .chain(talent)
            .peekable();
        if eyes.peek().is_none() {
            return Cow::Borrowed(base);
        }
        let mut eye = base.clone();
        for index in eyes {
            let power = &content.vision_profiles()[index];
            eye.threshold = eye.threshold.min(power.threshold);
            eye.darkvision = eye.darkvision.max(power.darkvision);
            eye.sees_uv |= power.sees_uv;
        }
        Cow::Owned(eye)
    }

    /// What its talents do to it ([`Talents::mods`]), the one aggregation
    /// the rules read, beside [`Actor::mods`]. Without talents (most creatures), nothing; with
    /// them, the sum its talents keep until they change ([`Talents::mods_cached`]): the rules
    /// read it many times a turn, so it is summed once, not on every read. In a body without
    /// equipment slots (a type not `sapient`: a beast's form), the effects that need them lie
    /// dormant.
    pub fn talent_mods(&self, content: &Content) -> SharedMods {
        static NONE: LazyLock<SharedMods> = LazyLock::new(SharedMods::default);
        if self.talents.is_empty() {
            NONE.clone()
        } else {
            let slotted = content.has_tag(self.creature, crate::content::SAPIENT);
            self.talents.mods_cached(content, &self.effects, slotted)
        }
    }

    /// Its speed: its creature type's, scaled by its talents' percent (a birth
    /// sign's Fleet, Ponderous) plus its skills' (Athletics, [`Effect::Speed`]), the two added
    /// together; the skills never take the sum past [`MAX_SPEED`] percent. At least 1. Hidden
    /// from the player.
    pub fn speed(&self, content: &Content) -> u32 {
        let base = content.creature(self.creature).speed;
        let talents = self.talent_mods(content).movement.speed_percent;
        let percent = match self.skill_effect(content, Effect::Speed) {
            0 => talents,
            skills => (talents + skills).min(MAX_SPEED.max(talents)),
        } + crate::grade::speed_percent(self.graded());
        if percent == 0 {
            return base;
        }
        let scaled = TalentMods::scaled(u64::from(base), percent);
        u32::try_from(scaled).unwrap_or(u32::MAX).max(1)
    }

    /// How hungry it is; `None` for an actor that does not hunger.
    pub fn hunger(&self, content: &Content) -> Option<Hunger> {
        let def = content.hunger()?;
        self.satiation.map(|s| def.state(s.nutrition))
    }

    /// Its stats as the rules read them: its own scores, each raised by what it wears and
    /// wields, then less what its status effects take from them (strong poison lowers Strength and
    /// Dexterity), what hunger takes while it is Weak or worse (`[weak]` in `data/hunger.toml`,
    /// Strength and Dexterity), and its stat damage. The penalties add up; no score goes
    /// below 1. Every rule that reads a score reads these.
    pub fn effective_stats(&self, content: &Content) -> Stats {
        self.stats_with(content, &self.mods(content))
    }

    /// What it adds to a check of `stat` (#1551): the modifier of its effective score and
    /// what its talents add to every check of the stat (Iron will). Each check adds its own
    /// terms (a skill, a resistance) to this.
    pub fn check_modifier(&self, content: &Content, stat: Stat) -> i32 {
        (self.effective_stats(content).modifier(stat))
            .saturating_add(self.talent_mods(content).vigour.check(stat))
    }

    /// What it adds to a crafting check of `stat` made with the profession `skill` (#1670):
    /// [`Actor::check_modifier`] and that skill's own [`Effect::Craft`]
    /// ([`Actor::skill_effect_of`]). Every crafting check reads this (docs/dev/crafting.md).
    pub fn craft_modifier(&self, content: &Content, stat: Stat, skill: SkillId) -> i32 {
        self.check_modifier(content, stat) + self.skill_effect_of(content, skill, Effect::Craft)
    }

    /// Its own scores raised by what it wears and wields, before what its status effects,
    /// hunger, and stat damage take (the character screen marks the scores those lower).
    pub fn raised_stats(&self, content: &Content) -> Stats {
        self.raised_with(&self.mods(content))
    }

    fn raised_with(&self, mods: &Mods) -> Stats {
        self.stats.raised(|stat| mods.stat(stat))
    }

    fn stats_with(&self, content: &Content, mods: &Mods) -> Stats {
        // A companion's grade raises its Strength, Dexterity, and Toughness (`companion.rs`).
        let raised = (self.raised_with(mods)).raised(|stat| self.growth_stat(content, stat));
        // A form's table in place of its own (`world/health/form.rs`).
        let raised = match &self.underneath {
            Some(u) => raised.raised(|stat| u.shift[stat]),
            None => raised,
        };
        match self.penalty(content) {
            Some(by) => raised.adjusted_by(&by),
            None => raised,
        }
    }

    /// What its status effects, hunger (Weak or worse, unless Long fast), and stat damage take
    /// off its scores, if anything.
    fn penalty(&self, content: &Content) -> Option<PerStat<i32>> {
        let mods = self.talent_mods(content);
        let mut by = (self.effects).penalty_for(content, &mods);
        if let (Some(def), Some(hunger)) = (content.hunger(), self.hunger(content))
            && hunger.is_weak()
            && !mods.hunger.no_hunger_weakness
        {
            let by = by.get_or_insert_with(|| PerStat::splat(0));
            // Hunger's harm (the ratfolk craving's doubled).
            for stat in Stat::ALL {
                by[stat] += mods.hunger.harm(def.weak[stat]);
            }
        }
        if self.damage.is_damaged() {
            let sum = by.get_or_insert_with(|| PerStat::splat(0));
            for (stat, points) in self.damage.by().iter() {
                sum[stat] += points;
            }
        }
        by
    }

    /// What its skills give of `effect`, with what the skill affixes of what
    /// it wears and wields add to their values. Every rule that reads a
    /// skill's benefit reads this.
    pub fn skill_effect(&self, content: &Content, effect: Effect) -> i32 {
        self.skill_effect_above(content, effect, 0)
    }

    /// What the one skill `skill` gives of `effect`, with what affixes and talents add to that
    /// skill's value (as [`Actor::skill_effect`] counts them), never what other skills giving the
    /// same effect add: a profession's [`Effect::Craft`] on a check of its own material
    /// (docs/design/professions.md §4). An untrained skill reads from 0 plus its bonus.
    pub fn skill_effect_of(&self, content: &Content, skill: SkillId, effect: Effect) -> i32 {
        let value = self.skill_value_of(content, skill);
        (content.skill(skill).benefits.iter())
            .filter(|b| b.effect == effect)
            .map(|b| b.at(value))
            .sum()
    }

    /// The value skill `skill` counts at: its trained value (0 untrained) with what affixes and
    /// talents add to it, 0 to the most a skill may be ([`Actor::skill_effect_of`] reads its
    /// benefits there; Fletching's count its share, `world/crafting/fletch.rs`).
    pub fn skill_value_of(&self, content: &Content, skill: SkillId) -> u16 {
        let base = self.skills.value(skill).map_or(0, i32::from);
        let more: i32 = (self.skill_bonus(content).iter())
            .filter(|&&(id, _)| id == skill)
            .map(|&(_, v)| v)
            .sum();
        (base + more).clamp(0, i32::from(crate::skills::MAX_VALUE)) as u16
    }

    /// What its skills give of `effect`, as [`Actor::skill_effect`], each read at how far its
    /// value stands above `floor` (Knowledge against a creature of level `floor`,
    /// [`Effect::Resist`]).
    pub fn skill_effect_above(&self, content: &Content, effect: Effect, floor: u16) -> i32 {
        (self.skills).effect_above(content, effect, &self.skill_bonus(content), floor)
    }

    /// Whether a skill of its giving `effect` stands above `floor`, counting what
    /// [`Actor::skill_effect_above`] counts ([`Skills::stands_above`]).
    pub(crate) fn skill_stands_above(&self, content: &Content, effect: Effect, floor: u16) -> bool {
        (self.skills).stands_above(content, effect, &self.skill_bonus(content), floor)
    }

    /// What its talents and what it wears and wields add to its skills' values.
    fn skill_bonus(&self, content: &Content) -> Vec<(SkillId, i32)> {
        // Talents (Commanding) raise skills as magic items do.
        let talents = match self.talents.is_empty() {
            true => Vec::new(),
            false => {
                let mods = self.talent_mods(content).into_owned();
                let mut skills = mods.growth.skills;
                // Master of none: every trained skill counts higher.
                if mods.growth.trained_skills != 0 {
                    let trained = self
                        .skills
                        .iter()
                        .map(|(id, _)| (id, mods.growth.trained_skills));
                    skills.extend(trained);
                }
                skills
            }
        };
        if self.equipment.is_empty() && talents.is_empty() {
            return Vec::new();
        }
        let mut bonus = self.mods(content).skills().to_vec();
        bonus.extend(talents);
        bonus
    }

    /// Its maximum hit points: its (effective) Toughness plus [`Actor::hp_base`] plus what it
    /// wears and wields adds, at least 1. Toughness damage lowers it, as in D&D 3.5.
    pub fn max_hp(&self, content: &Content) -> i32 {
        let mods = self.mods(content);
        let toughness = self.stats_with(content, &mods).score(Stat::Toughness);
        // A companion's grade above its type (`companion.rs`).
        let grown = self.growth_hp(content);
        let max = self.frail(
            content,
            combat::max_hp(
                toughness,
                self.hp_base + mods.get(ItemEffect::MaxHp) + grown,
            ),
        );
        crate::grade::hp(max, self.graded())
    }

    /// Maximum hit points `max` as its talents scale them (Frail), never
    /// below 1.
    fn frail(&self, content: &Content, max: i32) -> i32 {
        if self.talents.is_empty() {
            return max;
        }
        let percent = self.talent_mods(content).vigour.max_hp_percent;
        if percent == 0 {
            return max;
        }
        let scaled = TalentMods::scaled(u64::try_from(max.max(0)).unwrap_or(0), percent);
        i32::try_from(scaled).unwrap_or(i32::MAX).max(1)
    }

    /// Its maximum hit points as they will be once its penalties pass: its Toughness raised by
    /// what it wears and wields, not lowered by its statuses, hunger, or stat damage. Taking off
    /// something that raised them leaves it no more hit points than this (a penalty passes; the
    /// hit points it keeps under one stay).
    pub fn lasting_max_hp(&self, content: &Content) -> i32 {
        let mods = self.mods(content);
        let toughness = self.raised_with(&mods).score(Stat::Toughness);
        let max = self.frail(
            content,
            combat::max_hp(toughness, self.hp_base + mods.get(ItemEffect::MaxHp)),
        );
        crate::grade::hp(max, self.graded())
    }

    /// Whether it has all its hit points ([`Actor::max_hp`]) and mana ([`Actor::max_mana`]),
    /// what it wears and its stats worked out once for both.
    pub fn is_whole(&self, content: &Content) -> bool {
        let mods = self.mods(content);
        let stats = self.stats_with(content, &mods);
        let max_hp = combat::max_hp(
            stats.score(Stat::Toughness),
            self.hp_base + mods.get(ItemEffect::MaxHp),
        );
        let max_mana = self.mana_scaled(
            content,
            crate::mana::max_mana(&stats, self.mana_base + mods.get(ItemEffect::MaxMana)),
        );
        self.hp >= self.frail(content, max_hp) && self.mana >= max_mana
    }

    /// Its maximum mana: [`Actor::mana_base`] plus what it wears and wields
    /// adds, plus its (effective) mental stats' modifiers, at least 0, scaled by its talents'
    /// percent ([`Actor::mana_scaled`]). Damage to those stats
    /// lowers it, as Toughness damage lowers the hit points.
    pub fn max_mana(&self, content: &Content) -> i32 {
        let mods = self.mods(content);
        let stats = self.stats_with(content, &mods);
        let pool = crate::mana::max_mana(&stats, self.mana_base + mods.get(ItemEffect::MaxMana));
        self.mana_scaled(content, self.deeper_pool(content, pool))
    }

    /// Maximum mana `max` as its talents scale them (`max_mana_percent`: Fell-minded), never
    /// below 0.
    fn mana_scaled(&self, content: &Content, max: i32) -> i32 {
        if self.talents.is_empty() {
            return max;
        }
        let percent = self.talent_mods(content).magic.max_mana_percent;
        if percent == 0 {
            return max;
        }
        let scaled = TalentMods::scaled(u64::try_from(max.max(0)).unwrap_or(0), percent);
        i32::try_from(scaled).unwrap_or(i32::MAX)
    }

    /// Its maximum mana as it will be once its penalties pass, like
    /// [`Actor::lasting_max_hp`]: its mental stats raised by what it wears and wields, not
    /// lowered by its statuses, hunger, or stat damage.
    pub fn lasting_max_mana(&self, content: &Content) -> i32 {
        let mods = self.mods(content);
        let stats = self.raised_with(&mods);
        let pool = crate::mana::max_mana(&stats, self.mana_base + mods.get(ItemEffect::MaxMana));
        self.mana_scaled(content, self.deeper_pool(content, pool))
    }

    /// How hurt it looks, in words.
    pub fn health(&self, content: &Content) -> Health {
        Health::of(self.hp, self.max_hp(content))
    }

    /// Its natural armour: its race's (`race`, the player's when the run has
    /// a character, [`crate::world::WorldState::race_of`]) if it has one, else its creature type's.
    pub fn hide<'c>(&self, content: &'c Content, race: Option<&'c RaceDef>) -> Option<&'c Hide> {
        (race.and_then(|r| r.natural.as_ref())).or(content.creature(self.creature).natural.as_ref())
    }

    /// [`Actor::hide`] by its name: `hide:race.<id>` or `hide:creature.<id>` ("shell";
    /// `content/data_word.rs`).
    pub fn hide_phrase(
        &self,
        content: &Content,
        race: Option<&RaceDef>,
    ) -> Option<crate::lang::Phrase> {
        let id = match race.filter(|r| r.natural.is_some()) {
            Some(race) => format!("hide:race.{}", race.id),
            None => {
                let def = content.creature(self.creature);
                def.natural.as_ref()?;
                format!("hide:creature.{}", def.id)
            }
        };
        Some(crate::lang::Phrase::id(id))
    }

    /// Its Defence: 10 plus its Dexterity modifier (capped by the worn
    /// armour that allows the least and by its `burden`, the burden it suffers: the lowest cap
    /// wins), the best armour, shield, and parry of what it wears and wields (each with what its
    /// own affixes add), its natural armour ([`Actor::hide`]), the Dodge its skills give (dodging),
    /// and the Dodge, Deflection, and natural armour its magic items give. Weapon skills add:
    /// the wielded weapon's skill to its parry; and so does the fighting style its hands are in
    /// (a duelist's parry, sword and board's shield, added to a held
    /// shield's). Its combat stance and its status effects add their Dodge and Parry.
    pub fn defence(&self, content: &Content, burden: Burden, race: Option<&RaceDef>) -> Defence {
        let mods = self.mods(content);
        let weapon = self.weapon_item(content);
        let style = self.benefit(content, self.style(content, AttackKind::Melee, None));
        let parry_skill = self.benefit(content, self.melee_skill(content)).parry + style.parry;
        // The style's Shield bonus, or a grown hand's shield's (`extra_limbs.rs`).
        let block = self.block(content);
        let equipped: Vec<(usize, &ObjectDef, Mods, bool)> = (self.equipment.items())
            .filter_map(|(slot, item)| {
                Some((item, content.slot(slot).hand, self.inventory.get(item)?))
            })
            .map(|(item, hand, s)| {
                (
                    item,
                    content.object(s.object),
                    Mods::local(s, content),
                    hand,
                )
            })
            .collect();
        let dexterity = self.stats_with(content, &mods).modifier(Stat::Dexterity);
        // A piece's armour skill raises its cap (`armour_skill.rs`); Pack mule the burden's.
        let talents = self.talent_mods(content);
        let worn = (equipped.iter()).filter_map(|(_, o, m, _)| {
            Some(o.max_dex? + m.get(ItemEffect::MaxDex) + self.armour_max_dex(content, o))
        });
        let cap = worn
            .chain(burden.max_dex().map(|c| c + talents.movement.burden_dex))
            .min();
        let dexterity = cap.map_or(dexterity, |cap| dexterity.min(cap));
        // A weapon readied to throw does not parry: only what is held in a hand.
        let worn = equipped.iter().flat_map(|(item, o, m, hand)| {
            let wielded = Some(*item) == weapon;
            let shield = o.shield + m.get(ItemEffect::Shield);
            let parry = if *hand {
                o.parry + m.get(ItemEffect::Parry)
            } else {
                0
            };
            [
                (Category::Armour, o.armour + m.get(ItemEffect::Armour)),
                (
                    Category::Shield,
                    shield + if o.shield > 0 { block } else { 0 },
                ),
                (
                    Category::Parry,
                    parry + if wielded { parry_skill } else { 0 },
                ),
            ]
        });
        // Talents: Dodge adds up like any Dodge; natural armour (Thick
        // skin) comes on top of whichever natural armour is best, the race's or creature type's
        // hide ([`Actor::hide`]) or a magic item's, or stands alone.
        // A companion's grade adds natural Defence to its hide's, or stands as one (`companion.rs`).
        let own = match (
            self.hide(content, race).map(|hide| hide.defence),
            self.growth_defence(content),
        ) {
            (None, 0) => None,
            (own, grown) => Some(own.unwrap_or(0) + grown),
        };
        let magic_natural = Some(mods.get(ItemEffect::Natural)).filter(|&n| n != 0);
        let added = talents.defence.natural;
        let natural: Vec<(Category, i32)> = match (own, magic_natural) {
            (None, None) if added == 0 => Vec::new(),
            (None, None) => vec![(Category::Natural, added)],
            (own, magic) => (own.into_iter().chain(magic))
                .map(|n| (Category::Natural, n + added))
                .collect(),
        };
        let dodge = Some(self.skill_effect(content, Effect::Dodge) + talents.defence.dodge)
            .filter(|&d| d != 0)
            .map(|d| (Category::Dodge, d));
        let magic = [
            // Bare feet under a unique's Barefoot power (Hushfoot's +3, #2133); Fǣgerfōt's
            // gathered misses (#2128, `gather.rs`).
            (
                Category::Dodge,
                mods.get(ItemEffect::Dodge)
                    + self.barefoot(content).map_or(0, |b| b.dodge)
                    + self.gathered_dodge(content),
            ),
            (
                Category::Deflection,
                // A status's (Mage armour's) on top of worn magic's and the talents'.
                mods.get(ItemEffect::Deflection)
                    + talents.defence.deflection
                    + self.effects.deflection(content),
            ),
        ];
        // Wild guard softens a stance's Dodge penalty.
        let fought = self.fought_as(content);
        let stance =
            (content.stance_def(fought).defence()).map(|(category, bonus)| match category {
                Category::Dodge => (category, talents.defence.stance_dodge(fought, bonus)),
                _ => (category, bonus),
            });
        let defence = Defence::from_bonuses(
            std::iter::once((Category::Dexterity, dexterity))
                .chain(worn)
                .chain(natural)
                .chain(dodge)
                .chain(magic.into_iter().filter(|&(_, b)| b != 0))
                .chain(stance)
                .chain(self.effects.defence(content)),
        );
        // A status that adds to the shield (Walled, Shield wall's) adds on top of it, while one
        // is held.
        match self.effects.shield(content) {
            0 => defence,
            _ if defence.bonus(Category::Shield) <= 0 => defence,
            more => defence.plus(Category::Shield, more),
        }
    }

    /// Its Protection: the damage it soaks off every physical hit, the sum
    /// of what it wears (each piece's `protection` with what its own affixes add; a shield has
    /// none) and its natural armour ([`Actor::hide`]); against each physical kind, more or less
    /// by what the pieces say (chain mail +1 against slashing, −1
    /// against piercing), and nothing against an element.
    pub fn protection(&self, content: &Content, race: Option<&RaceDef>) -> Protection {
        self.protection_plus(content, race, 0)
    }

    /// [`Actor::protection`] with `more` on top against every physical kind: what an ally's
    /// master gives it (`World::protection_of`).
    pub fn protection_plus(
        &self,
        content: &Content,
        race: Option<&RaceDef>,
        more: i32,
    ) -> Protection {
        let worn: Vec<&Stack> = (self.equipment.items())
            .filter_map(|(_, item)| self.inventory.get(item))
            .collect();
        let base: i32 = worn.iter().map(|s| s.protection(content)).sum();
        // A companion's body at its grade, when that is more than its type's own (`companion.rs`).
        let natural = (self.hide(content, race).map_or(0, |h| h.protection))
            .max(self.growth_protection(content));
        // A planted shield's turns (`plant.rs`); the body armour's skill (`armour_skill.rs`).
        let base = base
            + self.talent_protection(content)
            + self.planted_protection(content)
            + self.armour_protection(content)
            + more;
        let adjustments = (worn.iter()).flat_map(|s| s.protects(content).iter().copied());
        if content.damage_types().is_empty() {
            return Protection::plain(base + natural);
        }
        Protection::new(content, base + natural, adjustments)
    }

    /// Whether it wears body armour: armour in a slot worn as body armour (`body_armor`, the
    /// Body slot), anything there that defends, protects, or is a base item; clothing (a robe,
    /// a tunic: none of those, #1173) is no armour, nor is a unique that counts as none
    /// (`counts_as_unarmoured`, Hǣrsceorp's, #2115). Step of the wind asks for none.
    pub fn wears_body_armour(&self, content: &Content) -> bool {
        self.equipment.items().any(|(slot, item)| {
            let armour = |s: &Stack| {
                let def = content.object(s.object);
                let unique =
                    (s.magic().and_then(|m| m.unique.as_deref())).and_then(|id| content.unique(id));
                if unique.is_some_and(|u| u.unarmoured) {
                    return false;
                }
                def.armour != 0 || def.protection != 0 || def.kind.is_some()
            };
            content.slot(slot).action == ActionKind::BodyArmor
                && self.inventory.get(item).is_some_and(armour)
        })
    }

    /// The Protection its talents add (Shield wall while it holds a shield; the artisan's for
    /// every piece of armour worn, anything worn with Protection).
    fn talent_protection(&self, content: &Content) -> i32 {
        if self.talents.is_empty() {
            return 0;
        }
        let mut shield = false;
        let mut pieces = 0;
        for (slot, item) in self.equipment.items() {
            let Some(stack) = self.inventory.get(item) else {
                continue;
            };
            let object = content.object(stack.object);
            // A weapon's Protection (a unique's, the Radiant's) adds to the sum above but is no
            // piece of armour.
            let armour = object.kind.is_some_and(|k| k.is_armour());
            let protection = if armour { stack.protection(content) } else { 0 };
            pieces += i32::from(protection > 0);
            shield |= content.slot(slot).hand && object.shield > 0;
        }
        self.talent_mods(content)
            .defence
            .protection_with(shield, pieces)
    }

    /// The unique items it wears or wields, in equipment order.
    pub fn worn_uniques<'c>(
        &'c self,
        content: &'c Content,
    ) -> impl Iterator<Item = &'c crate::content::UniqueDef> + 'c {
        self.equipment.items().filter_map(move |(_, item)| {
            let id = self.inventory.get(item)?.magic()?.unique.as_deref()?;
            content.unique(id)
        })
    }

    /// What it resists, in percent per kind: what its creature type
    /// is and its race (`race`, the player's when the run has a character), plus what it wears
    /// and wields (each piece's `resist`, the resistance affixes of all of it, a unique's own), its talents,
    /// and its status effects (a potion's `resist`), added up uncapped, and its creature type's
    /// immunities ([`Resistances::sum`]; what counts is capped, [`Resistances::get`]).
    pub fn resistances(&self, content: &Content, race: Option<&RaceDef>) -> Resistances {
        let count = content.damage_types().len();
        let born = race.map_or(&[][..], |r| r.resist.as_slice());
        let def = content.creature(self.creature);
        let innate = (def.resist.iter()).chain(born).copied();
        let worn = (self.equipment.items())
            .filter_map(|(_, item)| self.inventory.get(item))
            .flat_map(|s| s.resists(content).iter().copied());
        let magic = self.mods(content);
        // Talents (Elemental ward) count as gear does.
        let talents = (self
            .talent_mods(content)
            .into_owned()
            .defence
            .resist
            .into_iter())
        .filter_map(|(element, r)| Some((content.damage_type_id(&element)?, r)));
        // And so do its status effects' (a potion's Fire-proof).
        let lent = (self.effects.iter()).flat_map(|e| content.status(e.status).resist.iter());
        // And a unique's own (Demonsoul's, #2095), with its immunities.
        let uniques: Vec<&crate::content::UniqueDef> = self.worn_uniques(content).collect();
        let unique_resist = uniques.iter().flat_map(|u| u.resist.iter().copied());
        let sources: Vec<(DamageTypeId, i32)> = (innate.chain(worn))
            .chain(unique_resist)
            .chain(magic.resistances().iter().copied())
            .chain(talents)
            .chain(lent.copied())
            .collect();
        // The kinds it is immune to: its type's, and a talent's (the ratfolk craving's).
        let immune = (def.immune_kinds.iter().copied())
            .chain(self.talent_immune_kinds(content))
            .chain(uniques.iter().flat_map(|u| u.immune.iter().copied()));
        Resistances::sum(count, immune, sources)
    }

    /// The side of it an attack strikes: its Defence (its `burden` capping
    /// its Dexterity), its Protection, its resistances, and how much less the critical and sneak
    /// multipliers are against it for having no vitals (`Content::vitals_less`).
    pub fn target(&self, content: &Content, burden: Burden, race: Option<&RaceDef>) -> Target {
        Target {
            defence: self.defence(content, burden, race),
            protection: self.protection(content, race),
            resistances: self.resistances(content, race),
            vitals_less: content.vitals_less(self.creature),
        }
    }

    /// What a blow that its Protection soaked to nothing glanced off, in messages: the piece it
    /// wears with the most Protection (the first in slot order of the best), else its natural
    /// armour, if either has any.
    #[cfg(test)]
    pub(crate) fn soaked_by<'c>(
        &self,
        content: &'c Content,
        race: Option<&'c RaceDef>,
    ) -> Option<&'c str> {
        self.soaker(content, race).map(|soak| match soak {
            Ok(object) => content.object(object).name.as_str(),
            Err(hide) => hide.name.as_str(),
        })
    }

    /// [`Actor::soaked_by`] as a phrase: the piece's object (`object:chain_mail_shirt`), or its
    /// natural armour's ([`Actor::hide_phrase`]).
    pub(crate) fn soaked_by_phrase(
        &self,
        content: &Content,
        race: Option<&RaceDef>,
    ) -> Option<crate::lang::Phrase> {
        match self.soaker(content, race)? {
            Ok(object) => Some(crate::lang::Phrase::id(format!(
                "object:{}",
                content.object(object).id
            ))),
            Err(_) => self.hide_phrase(content, race),
        }
    }

    /// What soaks a blow: the object it wears, or its natural armour.
    fn soaker<'c>(
        &self,
        content: &'c Content,
        race: Option<&'c RaceDef>,
    ) -> Option<Result<ObjectId, &'c Hide>> {
        let mut best: Option<(i32, ObjectId)> = None;
        for (_, item) in self.equipment.items() {
            let Some(stack) = self.inventory.get(item) else {
                continue;
            };
            // Armour soaks; a weapon's Protection (the Radiant's) is no armour to name.
            let armour = content
                .object(stack.object)
                .kind
                .is_some_and(|k| k.is_armour());
            let pv = if armour { stack.protection(content) } else { 0 };
            if pv > 0 && best.is_none_or(|(b, _)| pv > b) {
                best = Some((pv, stack.object));
            }
        }
        let hide = self.hide(content, race).filter(|h| h.protection > 0);
        match (best, hide) {
            (Some((pv, _)), Some(hide)) if hide.protection > pv => Some(Err(hide)),
            (Some((_, object)), _) => Some(Ok(object)),
            (None, hide) => hide.map(Err),
        }
    }

    /// Its Hide, on the hider's side of every noticing check against it
    /// (`world/combat/notice.rs`): its Stealth's `hide` and its talents' `hide` (Shadow-wise,
    /// Skulk).
    /// A creature has no talents: its skill's alone.
    pub fn hiding(&self, content: &Content) -> i32 {
        self.skill_effect(content, Effect::Hide) + self.talent_mods(content).stealth.hide
    }

    /// Its Quiet, on the mover's side of the hearing checks of its steps and doors
    /// (`world/turn/hearing.rs`): its Stealth's `quiet` and its talents' `quiet` (Light step,
    /// Skulk, Silent tread, Heavy-footed).
    pub fn quiet(&self, content: &Content) -> i32 {
        self.skill_effect(content, Effect::Quiet) + self.talent_mods(content).stealth.quiet
    }

    /// Its Notice, added to its noticing checks (`world/combat/notice.rs`): its Spot's `spot`
    /// and its talents' `notice` (Sharp-eyed, Tracker).
    pub fn notice(&self, content: &Content) -> i32 {
        self.skill_effect(content, Effect::Spot) + self.talent_mods(content).senses.notice
    }

    /// Its Listen, added to its hearing checks (`world/turn/hearing.rs`): its Listen skill's
    /// `listen`, its creature type's `ears`, and its talents' `listen` (Keen ears, Tracker);
    /// `None`: deaf.
    pub fn listen(&self, content: &Content) -> Option<i32> {
        let ears = content.creature(self.creature).ears?;
        let talents = self.talent_mods(content).senses.listen;
        Some(ears + self.skill_effect(content, Effect::Listen) + talents)
    }

    /// Where in its inventory the weapon it wields is, if any: the first hand that holds one.
    pub fn weapon_item(&self, content: &Content) -> Option<usize> {
        content.hand_slots().find_map(|slot| {
            let item = self.equipment.get(slot)?;
            let stack = self.inventory.get(item)?;
            content.object(stack.object).attack.as_ref().map(|_| item)
        })
    }

    /// The weapon it wields, if any: the first hand that holds one, and what it is.
    pub fn weapon(&self, content: &Content) -> Option<(ObjectId, Attack)> {
        let stack = self.inventory.get(self.weapon_item(content)?)?;
        stack.attack(content).map(|a| (stack.object, a))
    }

    /// Where in its inventory the shield it can bash with lies: the first hand that holds one.
    pub fn shield_item(&self, content: &Content) -> Option<usize> {
        content.hand_slots().find_map(|slot| {
            let item = self.equipment.get(slot)?;
            let stack = self.inventory.get(item)?;
            content.object(stack.object).bash.as_ref().map(|_| item)
        })
    }

    /// The shield it holds that it can bash with, and what a bash with it does: the first hand that
    /// holds one.
    pub fn shield<'c>(&self, content: &'c Content) -> Option<(ObjectId, &'c Attack)> {
        let stack = self.inventory.get(self.shield_item(content)?)?;
        let def = content.object(stack.object);
        def.bash.as_ref().map(|a| (stack.object, a))
    }

    /// What its value in weapon skill `skill` gives (nothing for no skill).
    pub fn benefit(&self, content: &Content, skill: Option<WeaponSkillId>) -> Benefit {
        let Some(id) = skill else {
            return Benefit::default();
        };
        let table = content.weapon_skills();
        let value = self.weapon_skills.value(id);
        if self.talents.is_empty() {
            return table.benefit(id, value);
        }
        // Talents: Stylist reads a style's value higher, Weapon focus and
        // its kind add to the chosen skill's benefits, Deadly aim and its kind to a role's; a
        // free bash grows more likely only where there is one.
        let def = table.skill(id);
        let talents = self.talent_mods(content);
        let (extra, by) = talents.offence.weapon_benefit(&def.id, def.role, value);
        let base = table.benefit(id, TalentMods::raised(value, by));
        let bash = if base.bash > 0 { extra.bash } else { 0 };
        let mut benefit = base.plus(Benefit { bash, ..extra });
        // Tempered (a Metal-born's pick): the weapon skill it knows best threatens lower.
        if talents.offence.best_skill_threat > 0 && self.knows_best(content, id) {
            let more = u8::try_from(talents.offence.best_skill_threat).unwrap_or(u8::MAX);
            benefit.threat = benefit.threat.saturating_add(more);
        }
        benefit
    }

    /// Whether weapon skill `id` is one it knows best (Tempered): a weapon skill, no fighting
    /// style nor shield skill, held at a value no other weapon skill of it beats.
    pub fn knows_best(&self, content: &Content, id: WeaponSkillId) -> bool {
        let table = content.weapon_skills();
        let weapon = |w: WeaponSkillId| {
            matches!(
                table.skill(w).role,
                Role::Melee | Role::Unarmed | Role::Launcher | Role::Thrown
            )
        };
        let value = self.weapon_skills.value(id);
        value > 0
            && weapon(id)
            && (self.weapon_skills.trained())
                .all(|(other, _)| !weapon(other) || self.weapon_skills.value(other) <= value)
    }

    /// The weapon skill of its melee blows: the wielded weapon's, else unarmed (bare hands and
    /// natural attacks alike); with a shield in each hand shield bashing (every blow a bash).
    pub fn melee_skill(&self, content: &Content) -> Option<WeaponSkillId> {
        if self.two_shields(content).is_some() {
            return content.weapon_skills().of_role(Role::ShieldBash);
        }
        match self.weapon(content) {
            Some((weapon, _)) => content.object(weapon).skill,
            None => content.weapon_skills().of_role(Role::Unarmed),
        }
    }

    /// The weapon skill an attack of `kind` made `with` (a missile, a shield for a bash, the
    /// off hand's weapon for its blow, or nothing for a blow) draws on and trains: a blow's
    /// ([`Actor::melee_skill`]), a bash's shield bashing, an off-hand blow's its weapon's, a
    /// shot's the launcher's, a throw's thrown; a spell's none.
    pub fn attack_skill(
        &self,
        content: &Content,
        kind: AttackKind,
        with: Option<ObjectId>,
    ) -> Option<WeaponSkillId> {
        let skills = content.weapon_skills();
        match (kind, with) {
            (AttackKind::Melee, None) => self.melee_skill(content),
            (AttackKind::Melee, Some(with)) => match content.object(with) {
                shield if shield.bash.is_some() => skills.of_role(Role::ShieldBash),
                weapon => weapon.skill,
            },
            (AttackKind::Ranged, _) => self
                .launcher(content)
                .and_then(|(launcher, _)| content.object(launcher).skill),
            (AttackKind::Thrown, _) => skills.of_role(Role::Thrown),
            (AttackKind::Spell, _) => None,
        }
    }

    /// What is in its hands: each thing once (a two-handed weapon is in both), in hand order,
    /// with where in its inventory it is.
    pub(in crate::world) fn in_hands<'c>(
        &self,
        content: &'c Content,
    ) -> Vec<(usize, &'c ObjectDef)> {
        let mut held: Vec<usize> = Vec::new();
        for slot in content.hand_slots() {
            let Some(item) = self.equipment.get(slot) else {
                continue;
            };
            if self.inventory.get(item).is_some() && !held.contains(&item) {
                held.push(item);
            }
        }
        (held.into_iter())
            .map(|item| (item, content.object(self.inventory[item].object)))
            .collect()
    }

    /// The grip its hands are in for a blow, and the weapon skills
    /// of the weapons in them: nothing (unarmed), one one-handed weapon (the other hand empty),
    /// a weapon in each hand, a two-handed weapon, a one-handed weapon and a shield, or a shield
    /// in each hand; `None` for anything else (a shield alone).
    pub fn grip(&self, content: &Content) -> Option<(Grip, Vec<WeaponSkillId>)> {
        let held = self.in_hands(content);
        let weapon = |o: &ObjectDef| o.attack.is_some();
        let skills = held.iter().filter_map(|(_, o)| o.skill).collect();
        let grip = match held.as_slice() {
            [] => Grip::Unarmed,
            [(_, w)] if weapon(w) && w.two_handed => Grip::TwoHanded,
            [(_, w)] if weapon(w) => Grip::OneWeapon,
            [(_, a), (_, b)] if weapon(a) && weapon(b) => Grip::TwoWeapons,
            [(_, a), (_, b)] if (weapon(a) && b.shield > 0) || (a.shield > 0 && weapon(b)) => {
                Grip::WeaponAndShield
            }
            [(_, a), (_, b)] if a.bash.is_some() && b.bash.is_some() => Grip::TwoShields,
            _ => return None,
        };
        Some((grip, skills))
    }

    /// The fighting style an attack of `kind` made `with` (as for [`Actor::attack_skill`]) is
    /// fought in, whatever its rank: a blow's, a bash's, or an
    /// off-hand blow's by the grip of its hands; a shot's by its launcher; a throw's by what is
    /// thrown. A spell has none.
    pub fn style(
        &self,
        content: &Content,
        kind: AttackKind,
        with: Option<ObjectId>,
    ) -> Option<WeaponSkillId> {
        let table = content.weapon_skills();
        let skill_of = |object: ObjectId| content.object(object).skill;
        match kind {
            AttackKind::Melee => {
                // A blow in a martial stance with its style's weapons (`stance_style.rs`).
                if let Some(style) = self.stance_style(content, with) {
                    return Some(style);
                }
                let grip = self.grip(content);
                // What a grown hand holds may fight in a style of its own (`extra_limbs.rs`).
                if let Some(with) = with
                    && let Some(style) = self.extra_style(content, grip.as_ref().map(|g| g.0), with)
                {
                    return style;
                }
                let (grip, weapons) = grip?;
                table.style_for(grip, &weapons)
            }
            AttackKind::Ranged => {
                let (launcher, _) = self.launcher(content)?;
                let weapons: Vec<WeaponSkillId> = skill_of(launcher).into_iter().collect();
                table.style_for(Grip::Launcher, &weapons)
            }
            AttackKind::Thrown => {
                let weapons: Vec<WeaponSkillId> = with.and_then(skill_of).into_iter().collect();
                table.style_for(Grip::Thrown, &weapons)
            }
            AttackKind::Spell => None,
        }
    }

    /// The fighting styles it fights in now, in id order: its hands' (blows and Defence), its
    /// readied missile weapon's, throwing's while it has something ready to throw, and Battle
    /// caster's while what it wears hinders casting.
    pub fn styles_in_use(&self, content: &Content) -> Vec<WeaponSkillId> {
        let thrown = self
            .ready_to_throw(content)
            .map(|i| self.inventory[i].object);
        let mut styles: Vec<WeaponSkillId> = [
            self.style(content, AttackKind::Melee, None),
            self.launcher(content)
                .and_then(|_| self.style(content, AttackKind::Ranged, None)),
            thrown.and_then(|t| self.style(content, AttackKind::Thrown, Some(t))),
            // Battle caster while what it wears hinders casting (a standing fact, as a grip
            // is); never Sniper or Toucher, which each spell cast decides (`cast_style.rs`).
            self.in_armoured_grip(content)
                .then(|| content.weapon_skills().style_for(Grip::ArmouredSpell, &[]))
                .flatten(),
        ]
        .into_iter()
        .flatten()
        .collect();
        // What its grown hands hold, each in its style (`extra_limbs.rs`).
        for (_, item, _) in self.extra_held(content) {
            let with = Some(self.inventory[item].object);
            styles.extend(self.style(content, AttackKind::Melee, with));
        }
        styles.sort_unstable();
        styles.dedup();
        styles
    }

    /// The weapon skill and the fighting style an attack of `kind` made `with` (as for
    /// [`Actor::attack_skill`]) draws on and trains.
    pub fn attack_skills(
        &self,
        content: &Content,
        kind: AttackKind,
        with: Option<ObjectId>,
    ) -> AttackSkills {
        AttackSkills {
            skill: self.attack_skill(content, kind, with),
            style: self.style(content, kind, with),
        }
    }

    /// What its ranks in `skills` give: the weapon skill's benefit and the fighting style's,
    /// together.
    pub fn benefit_of(&self, content: &Content, skills: AttackSkills) -> Benefit {
        (self.benefit(content, skills.skill)).plus(self.benefit(content, skills.style))
    }

    /// What its ranks give an attack of `kind` made `with` (as for [`Actor::attack_skill`]): its
    /// weapon skill's benefit and its fighting style's, together, and its talents' ways
    /// ([`Actor::on_its_way`]).
    pub fn attack_benefit(
        &self,
        content: &Content,
        kind: AttackKind,
        with: Option<ObjectId>,
    ) -> Benefit {
        let object = match kind {
            AttackKind::Melee => with.or_else(|| self.weapon(content).map(|(o, _)| o)),
            AttackKind::Ranged => self.launcher(content).map(|(o, _)| o),
            AttackKind::Thrown => with,
            AttackKind::Spell => None,
        };
        let skills = self.attack_skills(content, kind, with);
        self.on_its_way(
            content,
            kind,
            skills,
            object,
            self.benefit_of(content, skills),
        )
    }

    /// `benefit` with what its talents' narrow ways (the elves' Way of the longbow, ...;
    /// [`crate::talent::OffenceMods::way`]) give an attack of `kind` in `skills` with weapon
    /// `object`: the way's gain, or its cost.
    pub fn on_its_way(
        &self,
        content: &Content,
        kind: AttackKind,
        skills: AttackSkills,
        object: Option<ObjectId>,
        benefit: Benefit,
    ) -> Benefit {
        if self.talents.is_empty() {
            return benefit;
        }
        let offence = &self.talent_mods(content).offence;
        let (to_hit, damage) = offence.way(kind, [skills.skill, skills.style], object);
        Benefit {
            to_hit: benefit.to_hit + to_hit,
            damage: benefit.damage + damage,
            ..benefit
        }
    }

    /// The weapon in its off hand while it holds a weapon in each of two hands: the second, in hand
    /// order, where in its inventory it is, and what it is.
    pub fn off_hand(&self, content: &Content) -> Option<(usize, Attack)> {
        match self.in_hands(content).as_slice() {
            [(_, main), (off, _)] if main.attack.is_some() => {
                Some((*off, self.inventory[*off].attack(content)?))
            }
            _ => None,
        }
    }

    /// Where in its inventory the missile weapon it has ready is: the object in a slot of
    /// action `ready` that launches something.
    pub fn launcher_item(&self, content: &Content) -> Option<usize> {
        content.slot_ids().find_map(|(slot, def)| {
            if def.action != ActionKind::Ready {
                return None;
            }
            let item = self.equipment.get(slot)?;
            let object = content.object(self.inventory.get(item)?.object);
            object.launches.as_ref()?;
            object.attack.as_ref().map(|_| item)
        })
    }

    /// The missile weapon it has ready and what it is.
    pub fn launcher<'c>(&self, content: &'c Content) -> Option<(ObjectId, &'c Attack)> {
        let stack = self.inventory.get(self.launcher_item(content)?)?;
        let object = content.object(stack.object);
        object.attack.as_ref().map(|a| (stack.object, a))
    }

    /// How far its missile weapon shoots, in cells: its `range`, and what its affixes add, times
    /// a unique's Range power ([`Mods::range`]), and its talents'.
    pub fn launcher_range(&self, content: &Content) -> Option<i32> {
        let stack = self.inventory.get(self.launcher_item(content)?)?;
        let object = content.object(stack.object);
        let range = object.range?;
        // Its talents' (Far shot), and those for a launcher of its skill (Slinger's slings).
        let skill = (object.skill).map(|s| content.weapon_skills().skill(s).id.as_str());
        let talents = self.talent_mods(content).offence.launcher_range_for(skill);
        Some(Mods::local(stack, content).range(range) + talents)
    }

    /// How far it throws inventory stack `item`, if it can be thrown: a throwing weapon's
    /// `range`, any other weapon's [`crate::combat::IMPROVISED_RANGE`], and what its affixes add.
    pub fn throw_range(&self, item: usize, content: &Content) -> Option<i32> {
        let stack = self.inventory.get(item)?;
        let range = content.object(stack.object).throw_range()?;
        let talents = self.talent_mods(content).offence.throw_range;
        Some(Mods::local(stack, content).range(range) + talents)
    }

    /// The ammunition it has ready for its launcher: the first ready stack the launcher fires.
    pub fn ammunition(&self, content: &Content) -> Option<ObjectId> {
        self.ammunition_item(content)
            .map(|item| self.inventory[item].object)
    }

    /// Where in its inventory the ammunition it has ready for its launcher is (see
    /// [`Actor::ammunition`]).
    pub fn ammunition_item(&self, content: &Content) -> Option<usize> {
        let (launcher, _) = self.launcher(content)?;
        content.slot_ids().find_map(|(slot, def)| {
            if def.action != ActionKind::Ready {
                return None;
            }
            let item = self.equipment.get(slot)?;
            let stack = self.inventory.get(item)?;
            content.fires(launcher, stack.object).then_some(item)
        })
    }

    /// What it has ready to throw, if anything: the first stack in a `ready` slot (the missile
    /// weapon slot) that can be thrown (a stack of rocks or daggers, or a sword), and where in
    /// its inventory it is.
    pub fn ready_to_throw(&self, content: &Content) -> Option<usize> {
        content.slot_ids().find_map(|(slot, def)| {
            if def.action != ActionKind::Ready {
                return None;
            }
            let item = self.equipment.get(slot)?;
            let stack = self.inventory.get(item)?;
            content.object(stack.object).can_throw().then_some(item)
        })
    }

    /// The digging tool it has ready: the first thing it wears or wields, in
    /// slot order, that digs (a pick-axe in the Tool slot), and its power.
    pub fn dig_tool(&self, content: &Content) -> Option<(ObjectId, u16)> {
        self.equipment.items().find_map(|(_, item)| {
            let stack = self.inventory.get(item)?;
            (content.object(stack.object).dig).map(|power| (stack.object, power))
        })
    }

    /// The carried light it has ready: the first thing it wears or
    /// wields, in slot order, that gives light carried (a lantern in the Tool slot), and where in
    /// its inventory it is. Lit or not.
    pub fn ready_light(&self, content: &Content) -> Option<usize> {
        self.equipment.items().find_map(|(_, item)| {
            let stack = self.inventory.get(item)?;
            (content.object(stack.object).carried_light).map(|_| item)
        })
    }

    /// The key it carries that opens `lock`: the first one made for it, else
    /// the first skeleton key; `None` if it carries none that fits.
    pub fn key_for(&self, content: &Content, lock: &Lock) -> Option<ObjectId> {
        let fitting = (self.inventory.iter())
            .map(|s| s.object)
            .filter_map(|o| Some((o, content.object(o).key.as_ref()?)))
            .filter(|(_, key)| key.opens(lock));
        let mut skeleton = None;
        for (object, key) in fitting {
            match key {
                Key::Lock(_) => return Some(object),
                Key::Skeleton => {
                    skeleton.get_or_insert(object);
                }
            }
        }
        skeleton
    }

    /// What its melee attacks do: with the weapon it wields, else its natural attack, else its
    /// bare hands; Strength to hit and to damage, and what its weapon skill and fighting style
    /// give; then the weapon's own affixes and those of everything it wears and wields; and its
    /// combat stance. With a weapon in each hand this is the main hand's blow, at the main hand's
    /// penalty, less what the style eases ([`Actor::off_hand_blow`] is the other).
    pub fn melee(&self, content: &Content) -> Profile {
        self.melee_with(content, content.creature(self.creature).attack.as_ref())
    }

    /// What its natural attacks after the first do (`[[creature.attack]]`: a dragon's claws
    /// and bite), each as [`Actor::melee`] makes the first's, by its index among them all
    /// ([`crate::content::CreatureDef::natural_attacks`]); none while it wields a weapon, whose
    /// blow stands in for the first.
    pub fn more_natural_blows(&self, content: &Content) -> Vec<(u8, Profile)> {
        if self.weapon_item(content).is_some() {
            return Vec::new();
        }
        let def = content.creature(self.creature);
        (def.more_attacks.iter().enumerate())
            .map(|(i, natural)| {
                let index = u8::try_from(i + 1).unwrap_or(u8::MAX);
                (index, self.melee_with(content, Some(natural)))
            })
            .collect()
    }

    /// [`Actor::melee`] with `natural` as its natural attack.
    fn melee_with(
        &self,
        content: &Content,
        natural: Option<&crate::content::NaturalAttack>,
    ) -> Profile {
        let mods = self.mods(content);
        let weapon = self.weapon_item(content).map(|i| &self.inventory[i]);
        let talents = self.talent_mods(content);
        // Bare hands roll the die of their Unarmed value (#3011).
        let unarmed = || {
            let mut fists = Attack::unarmed(content.unarmed_damage());
            fists.damage = crate::dice::Dice::of(1, self.fist_sides(content)).into();
            fists
        };
        let (attack, local, penetration, added) = match (weapon, natural) {
            (Some(stack), _) => match stack.attack(content) {
                Some(attack) => {
                    let def = content.object(stack.object);
                    (
                        attack,
                        Mods::local(stack, content),
                        def.penetration,
                        def.added,
                    )
                }
                None => (unarmed(), Mods::default(), 0, None),
            },
            (None, Some(natural)) => (natural.attack, Mods::default(), 0, None),
            (None, None) => (unarmed(), Mods::default(), 0, None),
        };
        // Bare hands: no weapon, or a wielded thing that is none (a shield in the main hand).
        let fists = natural.is_none() && weapon.is_none_or(|s| s.attack(content).is_none());
        let benefit = self.attack_benefit(content, AttackKind::Melee, None);
        let mut profile = Profile::melee(&attack, &self.stats_with(content, &mods)).with(&benefit);
        profile.penetration = penetration;
        // A natural attack's own `on_hit` (a giant rat's poison), first of what a hit causes:
        // each of several natural attacks its own (`natural.rs`); bare hands carry the
        // talents' (`unarmed_on_hit`: Clawed's bleeding), and so do a form's natural attacks
        // (a Venom-toothed bear's bite, `world/health/form.rs`).
        if weapon.is_none()
            && let Some(natural) = natural
        {
            profile.on_hit = natural.on_hit.clone();
            profile
                .on_hit
                .extend(talents.offence.unarmed_on_hit.iter().cloned());
        } else if fists {
            profile.on_hit = talents.offence.unarmed_on_hit.clone();
        }
        // A companion's grade sharpens its blow (`companion.rs`).
        profile = self.grown(content, profile);
        // A greater or lesser one's blow (`grade.rs`).
        profile = crate::grade::sharpen(profile, self.graded());
        if self.off_hand(content).is_some() {
            let main = content.weapon_skills().two_weapons().main;
            profile.to_hit += TwoWeapons::eased(main, benefit.ease_main);
        }
        // The weapon's own added damage first, then what its affixes add, then the worn ones',
        // then its talents' (Brawn).
        profile.riders.extend(added);
        local.sharpen(&mut profile);
        mods.sharpen(&mut profile);
        // A status's fire on the blade (Brand), a rider beside the affixes'.
        profile.riders.extend(self.effects.blows(content));
        profile.bonus += talents.offence.melee_damage;
        profile.penetration += talents.offence.penetration_for(&profile.kinds);
        self.stanced(content, profile)
    }

    /// Whether it wades as if on dry land: Undertow's talent, or a status's (Water walking).
    pub fn wades_free(&self, content: &Content) -> bool {
        self.effects.any(content, |s| s.wades_free)
            || (!self.talents.is_empty() && self.talent_mods(content).movement.wades_free)
    }

    /// Whether ice never gives way under it: a status's (Water walking; `World::tread` and
    /// `World::shock`).
    pub fn ice_holds(&self, content: &Content) -> bool {
        self.effects.any(content, |s| s.ice_holds)
    }

    /// `profile` with the to-hit and damage of its combat stance, and of its status effects
    /// (a buff's or a hex's `combat`).
    pub fn stanced(&self, content: &Content, profile: Profile) -> Profile {
        let fought = self.fought_as(content);
        let stance = content.stance_def(fought);
        let mut profile = stance.apply(profile);
        // Talents (Stalwart, Unflinching) soften a stance's to-hit penalty;
        // Bane-eyed (an oath) confirms criticals more surely.
        if !self.talents.is_empty() {
            let talents = self.talent_mods(content);
            let softened = talents.defence.stance_to_hit(fought, stance.to_hit);
            profile.to_hit += softened - stance.to_hit;
            profile.confirm += talents.offence.critical_confirm;
            // Armour-breaker: a confirmed critical ignores more Protection.
            profile.critical_penetration += talents.offence.critical_penetration;
            // Ferocity (a half-orc's): every attack hits harder below a third of its hit points.
            if talents.offence.ferocity != 0 && self.hp.saturating_mul(3) < self.max_hp(content) {
                profile.bonus += talents.offence.ferocity;
            }
        }
        // Its talents' threat (Keen edge): criticals threaten that much lower, never below the
        // lowest roll that can hit.
        if !self.talents.is_empty() {
            let threat = self.talent_mods(content).offence.threat;
            if threat != 0 {
                let lowered = i32::from(profile.threat) - threat;
                let lowest = crate::combat::FUMBLE + 1;
                profile.threat = u8::try_from(lowered.max(lowest)).unwrap_or(profile.threat);
            }
        }
        self.effects.sharpen(content, profile)
    }

    /// The off hand's blow while it holds a weapon in each hand:
    /// that weapon, Strength to hit and to damage, what its own weapon skill and the fighting
    /// style give, at the off hand's penalty less what the style eases; then that weapon's own
    /// affixes and those of everything it wears and wields; and its
    /// combat stance. `None` without one.
    pub fn off_hand_blow(&self, content: &Content) -> Option<(ObjectId, Profile)> {
        let (item, _) = self.off_hand(content)?;
        self.held_blow(content, item)
    }

    /// The blow of the weapon at inventory position `item` beside another: the off hand's, or a
    /// grown hand's (`extra_limbs.rs`), as [`Actor::off_hand_blow`] says, in the style that
    /// weapon is fought in. `None` for no weapon.
    pub fn held_blow(&self, content: &Content, item: usize) -> Option<(ObjectId, Profile)> {
        let stack = self.inventory.get(item)?;
        let attack = stack.attack(content)?;
        let mods = self.mods(content);
        let benefit = self.attack_benefit(content, AttackKind::Melee, Some(stack.object));
        let mut profile = Profile::melee(&attack, &self.stats_with(content, &mods)).with(&benefit);
        profile.penetration = content.object(stack.object).penetration;
        let penalty = content.weapon_skills().two_weapons().off;
        profile.to_hit += TwoWeapons::eased(penalty, benefit.ease_off);
        profile.riders.extend(content.object(stack.object).added);
        Mods::local(stack, content).sharpen(&mut profile);
        mods.sharpen(&mut profile);
        profile.riders.extend(self.effects.blows(content));
        let talents = self.talent_mods(content);
        // Tentacles (a Kraken's pick): the off hand's blows harder.
        profile.bonus += talents.offence.melee_damage + talents.offence.off_hand_damage;
        profile.penetration += talents.offence.penetration_for(&profile.kinds);
        Some((stack.object, self.stanced(content, profile)))
    }

    /// What its shots do, with the missile weapon it has ready (`None` without one): Dexterity to
    /// hit, the launcher's own damage, and less of both for each point of Strength below what a
    /// bow needs; what its skill with the launcher and its fighting style give; then the affixes
    /// of the launcher, of its ammunition, and of everything it wears and wields; and its combat
    /// stance.
    pub fn ranged(&self, content: &Content) -> Option<Profile> {
        let mods = self.mods(content);
        let launcher = &self.inventory[self.launcher_item(content)?];
        let def = content.object(launcher.object);
        let mut attack = launcher.attack(content)?;
        let local = Mods::local(launcher, content);
        let draw = local.get(ItemEffect::Draw);
        attack.strength =
            (attack.strength).map(|s| u8::try_from((i32::from(s) - draw).max(1)).unwrap_or(1));
        let benefit = self.attack_benefit(content, AttackKind::Ranged, None);
        let mut profile = Profile::ranged(&attack, &self.stats_with(content, &mods)).with(&benefit);
        profile.penetration = def.penetration;
        // Added damage: the launcher's own, its affixes', the ammunition's own, its affixes'.
        profile.riders.extend(def.added);
        local.sharpen(&mut profile);
        if let Some(ammo) = self.ammunition_item(content) {
            let ammo = &self.inventory[ammo];
            let ammo_def = content.object(ammo.object);
            profile.penetration += ammo_def.penetration;
            profile.riders.extend(ammo_def.added);
            Mods::local(ammo, content).sharpen(&mut profile);
        }
        mods.sharpen(&mut profile);
        Some(self.stanced(content, profile))
    }

    /// What a throw of inventory stack `item` does (`None` if it cannot be thrown): Dexterity
    /// to hit, Strength to damage (a weapon not made for throwing thrown whole, at
    /// [`Profile::improvised`]), what its skill at throwing and its fighting style give, its own
    /// affixes, those of everything it wears and wields, and its combat stance.
    pub fn thrown(&self, item: usize, content: &Content) -> Option<Profile> {
        let stack = self.inventory.get(item)?;
        let def = content.object(stack.object);
        let attack = stack.attack(content).filter(|_| def.can_throw())?;
        let mods = self.mods(content);
        let benefit = self.attack_benefit(content, AttackKind::Thrown, Some(stack.object));
        let mut profile = Profile::thrown(&attack, &self.stats_with(content, &mods));
        if def.is_improvised() {
            profile = profile.improvised();
        }
        let mut profile = profile.with(&benefit);
        profile.penetration = def.penetration;
        profile.riders.extend(def.added);
        Mods::local(stack, content).sharpen(&mut profile);
        mods.sharpen(&mut profile);
        Some(self.stanced(content, profile))
    }

    /// What its throw does (`None` if its type
    /// throws nothing): Dexterity to hit and Strength to damage as for any throw, what its skill
    /// at throwing and its fighting style give, the affixes of everything it wears and wields,
    /// and its combat stance.
    pub fn hurled(&self, content: &Content) -> Option<Profile> {
        let throw = content.creature(self.creature).throw.as_ref()?;
        let mods = self.mods(content);
        let benefit = self.attack_benefit(content, AttackKind::Thrown, Some(throw.object));
        let stats = self.stats_with(content, &mods);
        let mut profile = Profile::thrown(&throw.attack.attack, &stats).with(&benefit);
        mods.sharpen(&mut profile);
        Some(self.stanced(content, profile))
    }

    /// What a bash with the shield it holds does (`None` without one it can bash with): the
    /// shield's `bash` dice, Strength to hit and to damage as for any blow, what its skill at
    /// shield bashing and its fighting style give, the affixes of everything it wears and
    /// wields, and its combat stance.
    pub fn bash(&self, content: &Content) -> Option<(ObjectId, Profile)> {
        self.bash_with(content, self.shield_item(content)?)
    }

    /// What a bash with the shield at inventory position `item` does (`None` if it is no
    /// shield to bash with), as [`Actor::bash`] says; with a shield in each hand at the
    /// two-shield penalty to hit, eased by the style (`two_shields.rs`).
    pub fn bash_with(&self, content: &Content, item: usize) -> Option<(ObjectId, Profile)> {
        let shield = self.inventory.get(item)?.object;
        let attack = content.object(shield).bash.as_ref()?;
        let benefit = self.attack_benefit(content, AttackKind::Melee, Some(shield));
        let mods = self.mods(content);
        let mut profile = Profile::melee(attack, &self.stats_with(content, &mods)).with(&benefit);
        if let Some(banes) = self.shield_banes(content) {
            profile.to_hit += banes.to_hit;
        }
        // A unique shield's own bash bonus (Demonsoul's, #2095).
        let unique = (self.inventory.get(item))
            .and_then(|s| s.magic()?.unique.as_deref())
            .and_then(|id| content.unique(id));
        profile.bonus += unique.map_or(0, |u| u.bash);
        mods.sharpen(&mut profile);
        profile.penetration += self
            .talent_mods(content)
            .offence
            .penetration_for(&profile.kinds);
        Some((shield, self.stanced(content, profile)))
    }

    /// The sides of the one die its bare hands (and its kicks) roll: the Unarmed skill's `die` at
    /// its value (1d3 without the curve), a talent's `unarmed_die` (Clawed) a floor under it
    /// (#3011).
    pub fn fist_sides(&self, content: &Content) -> u32 {
        let skill = content.weapon_skills().of_role(Role::Unarmed);
        let curve = match self.benefit(content, skill).die {
            0 => crate::combat::UNARMED_SIDES,
            sides => u32::from(sides),
        };
        let floor = self.talent_mods(content).offence.unarmed_die;
        curve.max(floor.map_or(0, u32::from))
    }

    /// What its kicks at a creature do: an unarmed blow whatever it wields
    /// (its bare hands' die, Strength to hit and to damage), with what its unarmed fighting
    /// gives, the affixes of everything it wears and wields, and its combat stance. A `kick_die`
    /// (Mighty kick) rolls the bigger of its die and the bare hands', its `bonus` on top when the
    /// bare hands' die is at least as big (#3011). Crusher adds its penetration. A Firewalk
    /// power's fire rides it.
    pub fn kick(&self, content: &Content) -> Profile {
        let skill = content.weapon_skills().of_role(Role::Unarmed);
        let mods = self.mods(content);
        let talents = self.talent_mods(content);
        let mut fists = Attack::unarmed(content.unarmed_damage());
        let hands = self.fist_sides(content);
        let offence = &talents.offence;
        let die = match offence.kick_die.map(u32::from) {
            Some(kick) if kick > hands => crate::dice::Dice::of(1, kick),
            Some(_) => crate::dice::Dice::of(1, hands).plus(offence.kick_bonus),
            None => crate::dice::Dice::of(1, hands),
        };
        fists.damage = die.into();
        let mut profile = Profile::melee(&fists, &self.stats_with(content, &mods))
            .with(&self.benefit(content, skill));
        mods.sharpen(&mut profile);
        // Sindertread's Firewalk: the kick burns (`world/levels/firewalk.rs`).
        if let Some(walk) = self.firewalk(content) {
            profile.add_rider(walk.kick);
        }
        profile.penetration += talents.offence.penetration_for(&profile.kinds);
        self.stanced(content, profile)
    }
}

impl Actor {
    /// Its creature's base weight plus everything it carries, in grams. Known to the rules (and
    /// dev tools) for every actor; the player is shown only their own.
    pub fn weight(&self, content: &Content) -> Weight {
        Weight {
            base: u64::from(content.creature(self.creature).weight),
            carried: weight_of(&self.inventory, content),
        }
    }
}
