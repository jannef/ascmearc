//! Quests (`assets/data/quests.toml` and the campaigns' `data/quests/`, #148): simple, ADOM-like
//! errands people give the player through their dialogue topics.
//!
//! Each `[[quest]]` has an `id`, a `name` (the quest log's title and the topic it is asked
//! about), a `giver` (a speaker in `data/dialogue.toml`: a creature type with a dialogue, or an
//! npc id), a `type` and a `target`:
//!
//! - `kill`: `target` a creature type, or a trait (`trait:goblin`, [`super::traits`]: any type that
//!   carries it); `count` of them (default 1), optionally on one `level` (a level id, or a
//!   dungeon branch id for any of its levels). The player's own kills count, on every level.
//!   `what` says what they are called instead of the type's or the tag's name ("greenskins").
//! - `bring`: `target` an object type; `count` of them (default 1), handed in from the pack to
//!   the giver, or to the speaker `to`.
//! - `reach`: `target` a level id (`depths:3` for a level of a branch): the player gets there.
//! - `deliver`: `target` an object type the giver hands over on accepting; carried to the
//!   speaker `to` and handed in there.
//! - `escort`: `target` a level id, `escort` a unique character (an npc id with a dialogue):
//!   chatted with while the quest is active, they fall in behind the player saying `joins`
//!   (`world/people/escort.rs`); the quest is done when they stand on the target level with the
//!   player: they say `thanks` (optional), and the giver, if on that level, else the escort,
//!   says `done` and pays. `waits` places the escort as the quest is given
//!   (`world/people/escort_waits.rs`). Their death fails it.
//! - `lure`: `target` a unique creature type, `level` the hand-made level it is lured to,
//!   `waits` the place the quest makes it on as it is given and again whenever the player comes
//!   to that level and it is nowhere (killed, it forms anew), and `[quest.binding]`: what becomes
//!   of it once it stands on `level` with the player and the giver (`world/people/lure.rs`).
//!
//! Asking the giver about a quest **gives** it (there is no accepting or declining, #422): the
//! giver says `offer`, then `accept` (optional) in the same reply, and it is active at once.
//! `reminder` is what they say asked again; `done` is said by whoever the quest is handed in to (the recipient of a bring with `to` or a delivery,
//! else the giver). The `reward` is `gold` (gold coins), `items` (placement strings, `"apple*2"`),
//! `xp`, and `skills` (by skill id: `start`, the dice an untrained skill is trained at, `marks`,
//! the training marks a trained one gets, and `taught`/`more`, what is said of each), each
//! optional. `requires` names a quest, or a list of them (loaded before this
//! one), that must all be done (or failed) before this one is offered, and `requires_alignment` the bands the player must be in for it
//! to be offered; `min_level` the character level the player must have
//! reached for it to be given, with `early`, what the giver says asked about it before then (the
//! topic is listed; the quest is not given); `alignment` moves their score as it is completed;
//! `repeatable` quests are offered again once done (never a reach). `reveals` names a hidden
//! location of the overworld revealed as the quest is given (the default) or done, or a list of
//! them, and `where` says where its goal lies after the objective. A kill quest may name who may
//! complete it, the sides of a quarrel, the parting, and the hoard ([`super::quarrel`]).
//!
//! A kill or bring quest may draw its target as it is given instead of naming it: a `pick` or
//! `[[quest.variant]]`s ([`super::quest_roll`]), its texts naming the roll through placeholders.

use super::creature::CreatureId;
use super::dialogue::{DialogueId, ID_SHAPE, Speaker, is_id};
use super::object::{ObjectId, parse_stacks};
use super::quest_roll::{self, PickSpec, Rolled, Variant, VariantSpec};
use super::traits::{TRAIT_TARGET, spoken};
use super::{Content, ContentError};
use super::{FactionId, StatusId};
use crate::alignment::{MAX as ALIGNMENT_MAX, Requirement};
use crate::dice::Dice;
use crate::geom::Pos;
use crate::lang::{Arg, Phrase, Role};
use crate::object::Stack;
use crate::skills::SkillId;
use serde::Deserialize;
use std::collections::BTreeMap;

/// The object a reward's `gold` is paid in.
pub const GOLD: &str = "gold_coin";

/// Index of a quest in [`Content::quests`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QuestId(pub u16);

/// What kind of errand a quest is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestKind {
    Kill,
    Bring,
    Reach,
    Deliver,
    Escort,
    Lure,
    /// A patron's commission (`world/crafting/patron.rs`): never in a quest file, only in the log while
    /// one is open, and counted as no quest (no experience, rank, or record).
    #[serde(skip_deserializing)]
    Commission,
    /// A campaign's errand (`content/errand.rs`): never in a quest file, listed first in the log
    /// while the run lasts, and counted as no quest (no giver, experience, rank, or record).
    #[serde(skip_deserializing)]
    Errand,
}

impl QuestKind {
    /// Its `type` in the file.
    pub fn id(self) -> &'static str {
        match self {
            QuestKind::Kill => "kill",
            QuestKind::Bring => "bring",
            QuestKind::Reach => "reach",
            QuestKind::Deliver => "deliver",
            QuestKind::Escort => "escort",
            QuestKind::Lure => "lure",
            QuestKind::Commission => "commission",
            QuestKind::Errand => "errand",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuestFile {
    #[serde(default)]
    quest: Vec<QuestSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuestSpec {
    id: String,
    name: String,
    giver: String,
    #[serde(rename = "type")]
    kind: QuestKind,
    target: Option<String>,
    pick: Option<PickSpec>,
    #[serde(default)]
    variant: Vec<VariantSpec>,
    count: Option<u32>,
    level: Option<String>,
    to: Option<String>,
    what: Option<String>,
    escort: Option<String>,
    joins: Option<String>,
    thanks: Option<String>,
    waits: Option<WaitsSpec>,
    binding: Option<BindingSpec>,
    #[serde(default)]
    reward: RewardSpec,
    on_accept: Option<OnAcceptSpec>,
    offer: Option<String>,
    accept: Option<String>,
    reminder: Option<String>,
    done: Option<String>,
    requires: Option<Requires>,
    requires_alignment: Option<Requirement>,
    min_level: Option<u8>,
    early: Option<String>,
    #[serde(default)]
    alignment: i32,
    #[serde(default)]
    repeatable: bool,
    reveals: Option<Reveals>,
    #[serde(rename = "where")]
    where_: Option<String>,
    #[serde(default)]
    taker: Vec<super::quarrel::TakerSpec>,
    #[serde(default)]
    side: Vec<super::quarrel::SideSpec>,
    parting: Option<super::quarrel::PartingSpec>,
    hoard: Option<super::quarrel::HoardSpec>,
    feud: Option<String>,
}

/// A quest's `reveals`: one location, or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum Reveals {
    One(RevealSpec),
    Many(Vec<RevealSpec>),
}

impl Reveals {
    fn into_vec(self) -> Vec<RevealSpec> {
        match self {
            Reveals::One(r) => vec![r],
            Reveals::Many(rs) => rs,
        }
    }
}

/// A quest's `requires`: one quest id, or a list of them (`["barrow_rats", "barrow_heart"]`).
#[derive(Deserialize)]
#[serde(untagged)]
enum Requires {
    One(String),
    Many(Vec<String>),
}

impl Requires {
    fn ids(&self) -> &[String] {
        match self {
            Requires::One(id) => std::slice::from_ref(id),
            Requires::Many(ids) => ids,
        }
    }
}

/// An escort quest's `waits = { creature = "cottar", level = "aelfham:3", at = "the moss bed" }`;
/// a lure quest's names no `creature` (it is the quest's `target`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WaitsSpec {
    creature: Option<String>,
    level: String,
    at: String,
}

/// A lure quest's `[quest.binding]` (`world/people/lure.rs`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BindingSpec {
    status: String,
    faction: String,
    post: [i32; 2],
    words: Vec<String>,
    shatters: Option<String>,
    reforms: Option<String>,
    boon: Option<BoonSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoonSpec {
    skill: String,
    bonus: i32,
}

/// What becomes of a lure quest's creature once it is brought home (`world/people/lure.rs`): bound by
/// the giver, it carries `status` for good (a glowing one: its bearer's glyph shows it), joins
/// `faction`, walks to `post` on the quest's level and stays there, and gives its `boon`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    /// The status it carries from then on (no `eases`: it lasts until cured, and nothing cures
    /// it).
    pub status: StatusId,
    /// The faction it joins (one at peace with the player: `peaceful`).
    pub faction: FactionId,
    /// The cell of the quest's level it walks to and keeps.
    pub post: Pos,
    /// What the player is told as it is bound, a message each, before the giver's `done`.
    pub words: Vec<String>,
    /// What the player is told as it dies unbound, while the quest is active.
    pub shatters: Option<String>,
    /// What the player is told as it forms anew on its level after a death.
    pub reforms: Option<String>,
    /// What it does for the player's checks while it stands bound on their level.
    pub boon: Option<Boon>,
}

/// A bound creature's help (`world/people/lure.rs`): `bonus` to the player's checks of skill `skill`'s
/// recipes (Jewelcraft's Cut and Set) made on its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boon {
    pub skill: SkillId,
    pub bonus: i32,
}

/// Where an escort quest places its escort as it is given (`world/people/escort.rs`, [`Waits`]): a
/// creature of type `creature` that is the escort, on the named place `at` of level `level`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waits {
    pub creature: CreatureId,
    pub level: String,
    /// A named place of the level (a legend's `name`: a hand-made level's, or a vault's the
    /// level stamps for certain).
    pub at: String,
}

/// A quest's `reveals = { location = "ID", when = "given" }`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RevealSpec {
    location: String,
    #[serde(default)]
    when: RevealWhen,
}

/// At which of a quest's stages its hidden location is revealed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RevealWhen {
    /// As the giver gives it.
    #[default]
    Given,
    /// As it is done.
    Done,
}

impl RevealWhen {
    /// Its `when` in the file.
    pub fn id(self) -> &'static str {
        match self {
            RevealWhen::Given => "given",
            RevealWhen::Done => "done",
        }
    }
}

/// The hidden location a quest reveals, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reveal {
    /// A hidden location of the overworld, by id.
    pub location: String,
    pub when: RevealWhen,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RewardSpec {
    #[serde(default)]
    gold: u32,
    #[serde(default)]
    xp: u32,
    #[serde(default)]
    items: Vec<String>,
    /// Skills taught, by skill id, in id order.
    #[serde(default)]
    skills: BTreeMap<String, SkillRewardSpec>,
}

/// A quest's `on_accept`: a reward's fields, paid as it is given, with `once` and `says`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OnAcceptSpec {
    #[serde(default)]
    gold: u32,
    #[serde(default)]
    xp: u32,
    #[serde(default)]
    items: Vec<String>,
    #[serde(default)]
    skills: BTreeMap<String, SkillRewardSpec>,
    once: Option<String>,
    says: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillRewardSpec {
    start: Option<Dice>,
    #[serde(default)]
    marks: u32,
    taught: Option<String>,
    more: Option<String>,
}

/// What a kill quest is after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KillTarget {
    /// A creature type.
    Creature(CreatureId),
    /// Any creature type with a trait (`goblin`).
    Trait(String),
}

impl KillTarget {
    /// Whether a kill of a `creature` is one of these: of the type, or of any member of its
    /// family (`animated_blade` counts every blade).
    pub fn has(&self, content: &Content, creature: CreatureId) -> bool {
        match self {
            KillTarget::Creature(c) => content.family(*c) == content.family(creature),
            KillTarget::Trait(tag) => content.kind_is(creature, tag),
        }
    }

    /// One of them ("goblin chief", "marsh thing") or several ("goblin chiefs", "marsh
    /// things": a tag's plural from the plural dictionary).
    pub fn name(&self, content: &Content, one: bool) -> String {
        match (self, one) {
            (KillTarget::Creature(c), true) => content.creature(*c).name.clone(),
            (KillTarget::Creature(c), false) => content.creature(*c).plural.clone(),
            (KillTarget::Trait(tag), true) => spoken(tag),
            (KillTarget::Trait(tag), false) => content.plural(&spoken(tag)),
        }
    }
}

/// What a quest asks of the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Kill `count` creatures of a type or a tag, on `level` (a level id or a branch id) if
    /// given; `what` is what they are called, if not the type's or the tag's name.
    Kill {
        target: KillTarget,
        count: u32,
        level: Option<String>,
        what: Option<String>,
    },
    /// Hand in `count` objects of a type to the giver, or to `to`.
    Bring {
        object: ObjectId,
        count: u32,
        to: Option<DialogueId>,
    },
    /// Get to a level.
    Reach { level: String },
    /// Carry the object the giver hands over to `to`.
    Deliver { object: ObjectId, to: DialogueId },
    /// Bring `escort`, a unique character, to `level` (`world/people/escort.rs`): chatted with while
    /// the quest is active, they say `joins` and follow the player.
    Escort {
        escort: DialogueId,
        level: String,
        joins: String,
        /// What the escort says as they come home, before whoever thanks the player says
        /// `done` (`world/people/escort.rs`).
        thanks: Option<String>,
        /// Where the quest places the escort as it is given; `None`: a level places them.
        waits: Option<Waits>,
    },
    /// Lure `creature`, a unique type the quest makes on `waits`, to `level`, a hand-made level,
    /// where the giver binds it (`world/people/lure.rs`).
    Lure {
        creature: CreatureId,
        level: String,
        waits: Waits,
        binding: Binding,
    },
}

/// What completing a quest gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    /// Gold coins.
    pub gold: u32,
    pub xp: u32,
    pub items: Vec<Stack>,
    /// The skills it teaches (`world/people/quest.rs`): a skill the player is untrained in is trained
    /// at `start`, a trained one gets `marks`.
    pub skills: Vec<SkillReward>,
}

/// A skill a quest's reward teaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillReward {
    pub skill: SkillId,
    /// The roll an untrained skill starts at; `None`: an untrained one is not taught.
    pub start: Option<Dice>,
    /// The training marks a trained skill gets.
    pub marks: u32,
    /// What is said as it is taught (untrained); `None`: the default words.
    pub taught: Option<String>,
    /// What is said as a trained one gets its marks; `None`: the default words.
    pub more: Option<String>,
}

impl Reward {
    /// The objects it gives: the gold coins, then the items.
    pub fn stacks(&self, content: &Content) -> Vec<Stack> {
        let gold = (content.object_id(GOLD))
            .filter(|_| self.gold > 0)
            .map(|object| Stack::new(object, self.gold));
        gold.into_iter().chain(self.items.iter().cloned()).collect()
    }
}

/// What a quest gives as it is given (`on_accept`, #1991): a reward, paid at the giving, its
/// objects known as they are handed over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnAccept {
    pub reward: Reward,
    /// A key shared by quests that pay once between them: only the first given of the quests
    /// carrying it pays (`Quests::once`, saved); `None`: it pays each time the quest is given.
    pub once: Option<String>,
    /// What the giver says as they hand it over (`quest:<id>.on_accept.says`), if anything.
    pub says: Option<String>,
}

/// What the people of a quest say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestTexts {
    /// The giver, asked about the quest: what they want, as they give it.
    pub offer: String,
    /// The giver, after the offer in the same reply, if they say more.
    pub accept: Option<String>,
    /// The giver, asked about it before it is done.
    pub reminder: String,
    /// Whoever it is handed in to, as it is.
    pub done: String,
}

/// A quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestDef {
    /// Its id in topics (`quest-rats`) and saves.
    pub id: String,
    /// Its title in the quest log, and the topic it is asked about.
    pub name: String,
    /// Who gives it: whoever speaks this dialogue.
    pub giver: DialogueId,
    pub goal: Goal,
    pub reward: Reward,
    /// What it gives as it is given; `None` for most quests.
    pub on_accept: Option<OnAccept>,
    pub texts: QuestTexts,
    /// The quests that must all be done (or failed) before this one is offered.
    pub requires: Vec<QuestId>,
    /// The alignment the player must be of for it to be offered.
    pub requires_alignment: Option<Requirement>,
    /// The character level the player must have reached for it to be given, and what the giver
    /// says, asked about it before then (`early`): the topic is listed, the quest not given.
    pub min_level: Option<(u8, String)>,
    /// How far completing it moves the player's alignment score:
    /// helping quests good, dark ones evil.
    pub alignment: i32,
    /// Offered again once done.
    pub repeatable: bool,
    /// The campaign whose `data/quests/` it is in; `None` outside every campaign.
    pub campaign: Option<String>,
    /// The hidden locations it reveals, and at which stage each.
    pub reveals: Vec<Reveal>,
    /// Where its goal lies, in words, after the objective in the quest log ("The minster lies
    /// in Micelfenn, east of Fennhām.").
    pub where_: Option<String>,
    /// How its target is drawn as it is given ([`super::quest_roll`]); `None`: it names it.
    /// For a rolled quest `goal` is a template: its target is the pool's first, and only the
    /// goal of the quest as given ([`QuestDef::rolled`]) is read.
    pub roll: Option<Rolled>,
    /// Who may complete it, the sides, the parting, and the hoard (`super::quarrel`); empty for
    /// most quests.
    pub quarrel: super::quarrel::Quarrel,
    /// As given, the keys of the words a drawn variant says instead of the quest's, by field
    /// ([`super::data_line::QUEST_TEXTS`]); empty for any other quest.
    pub variant_keys: BTreeMap<&'static str, String>,
    /// As given, what its words name: a rolled quest's draw ([`QuestDef::rolled`]); else nothing.
    pub words: BTreeMap<Role, Arg>,
}

impl QuestDef {
    /// Its words `field` ([`super::data_line::QUEST_TEXTS`]: `offer`, `where`) as said, by its
    /// key, with what they name: a drawn variant's where it says its own.
    pub fn said(&self, field: &str) -> Arg {
        let key = (self.variant_keys.get(field).cloned())
            .unwrap_or_else(|| super::data_line::quest(&self.id, field));
        (self.words.iter()).fold(Arg::said(key), |said, (role, arg)| {
            said.with(role.clone(), arg.clone())
        })
    }

    /// Its name as the quest log and the lines that name it say it: its `name`, a line of
    /// data by its key (`quest:<id>.name`), so a saved line renders in any language.
    pub fn name_arg(&self) -> Arg {
        Arg::said(super::data_line::quest(&self.id, "name"))
    }

    pub fn kind(&self) -> QuestKind {
        match self.goal {
            Goal::Kill { .. } => QuestKind::Kill,
            Goal::Bring { .. } => QuestKind::Bring,
            Goal::Reach { .. } => QuestKind::Reach,
            Goal::Deliver { .. } => QuestKind::Deliver,
            Goal::Escort { .. } => QuestKind::Escort,
            Goal::Lure { .. } => QuestKind::Lure,
        }
    }

    /// Who it is handed in to, and who rewards it: the recipient of a bring with `to` or a
    /// delivery, else the giver.
    pub fn turn_in(&self) -> DialogueId {
        match self.goal {
            Goal::Bring { to: Some(to), .. } | Goal::Deliver { to, .. } => to,
            _ => self.giver,
        }
    }

    /// What is handed in from the pack to complete it, and how many (bring and deliver).
    pub fn hand_in(&self) -> Option<(ObjectId, u32)> {
        match self.goal {
            Goal::Bring { object, count, .. } => Some((object, count)),
            Goal::Deliver { object, .. } => Some((object, 1)),
            _ => None,
        }
    }

    /// Whether a kill of a `creature` on level `level` counts toward it.
    pub fn counts_kill(&self, content: &Content, creature: CreatureId, level: &str) -> bool {
        match &self.goal {
            Goal::Kill {
                target,
                level: place,
                ..
            } => {
                target.has(content, creature)
                    && place.as_deref().is_none_or(|p| content.is_in(level, p))
            }
            _ => false,
        }
    }

    /// The levels or branches it names: a kill's `level`, a reach's or an escort's target, a
    /// lure's level.
    pub fn places(&self) -> impl Iterator<Item = &str> {
        let place = match &self.goal {
            Goal::Kill { level, .. } => level.as_deref(),
            Goal::Reach { level } | Goal::Escort { level, .. } | Goal::Lure { level, .. } => {
                Some(level.as_str())
            }
            _ => None,
        };
        place.into_iter()
    }

    /// A lure quest's creature, its level, where it waits, and its binding (`world/people/lure.rs`).
    pub fn lure(&self) -> Option<(CreatureId, &str, &Waits, &Binding)> {
        match &self.goal {
            Goal::Lure {
                creature,
                level,
                waits,
                binding,
            } => Some((*creature, level.as_str(), waits, binding)),
            _ => None,
        }
    }

    /// What a kill quest is after.
    pub fn kill_target(&self) -> Option<&KillTarget> {
        match &self.goal {
            Goal::Kill { target, .. } => Some(target),
            _ => None,
        }
    }

    /// How many it asks for: a kill's or a bring's `count`, else 1.
    pub fn count(&self) -> u32 {
        match self.goal {
            Goal::Kill { count, .. } | Goal::Bring { count, .. } => count,
            _ => 1,
        }
    }

    /// The types carrying tag `tag` that its run can meet, by their plurals: "goblins, goblin
    /// archers, and goblin chiefs". A family (animated blades) is named once; a unique by its
    /// name ("Master Ordgar").
    pub fn members(&self, content: &Content, tag: &str) -> String {
        let plurals: Vec<&str> = (content.kinds_in(tag, self.campaign.as_deref()))
            .filter(|&c| content.family(c) == c)
            .map(|c| content.creature(c))
            .map(|c| if c.unique { &c.name } else { &c.plural })
            .map(String::as_str)
            .collect();
        crate::text::and_list(&plurals)
    }

    /// The types of tag `tag` as a rolled quest's `members` names them: each family's, a unique
    /// by its name, any other in the plural.
    pub(crate) fn member_phrases(&self, content: &Content, tag: &str) -> Vec<crate::lang::Arg> {
        (content.kinds_in(tag, self.campaign.as_deref()))
            .filter(|&c| content.family(c) == c)
            .map(|c| content.creature(c))
            .map(|c| {
                let one = crate::lang::Phrase::id(format!("creature:{}", c.id));
                crate::lang::Arg::Phrase(if c.unique { one } else { one.count(2) })
            })
            .collect()
    }

    /// Everyone it names: the giver, whoever it is handed in to, and an escort.
    pub fn speakers(&self) -> impl Iterator<Item = DialogueId> {
        [self.giver, self.turn_in()]
            .into_iter()
            .chain(self.escort())
    }

    /// The unique character an escort quest brings home (`world/people/escort.rs`).
    pub fn escort(&self) -> Option<DialogueId> {
        match self.goal {
            Goal::Escort { escort, .. } => Some(escort),
            _ => None,
        }
    }
}

impl Content {
    /// The quests (`data/quests.toml`; none without it), in file order.
    pub fn quests(&self) -> &[QuestDef] {
        &self.quests
    }

    pub fn quest(&self, id: QuestId) -> &QuestDef {
        &self.quests[usize::from(id.0)]
    }

    /// The quest with id `id`.
    pub fn quest_id(&self, id: &str) -> Option<QuestId> {
        (self.quests.iter().position(|q| q.id == id)).map(|i| QuestId(i as u16))
    }

    /// Whether level `level` is `place`: the level itself, or a level of the branch `place`.
    pub fn is_in(&self, level: &str, place: &str) -> bool {
        level == place || (self.branch_level(level)).is_some_and(|(branch, _)| branch.id == place)
    }

    /// What `place` (a level or a branch id) is called: "The Arena", "The Depths".
    pub fn place_name(&self, place: &str) -> String {
        (self.level_display_name(place))
            .or_else(|| self.dungeon(place).map(|d| d.name.clone()))
            .unwrap_or_else(|| place.to_string())
    }

    /// The creature type whoever speaks dialogue `id` is: its own, or for an npc that of the
    /// creature a level makes it.
    pub fn speaker_creature(&self, id: DialogueId) -> Option<CreatureId> {
        match &self.dialogue(id).speaker {
            Speaker::Creature(c) => Some(*c),
            Speaker::Npc(npc) => (self.levels.values())
                .flat_map(|l| &l.creatures)
                .find(|s| s.npc.as_deref() == Some(npc))
                .map(|s| s.creature),
        }
    }

    /// Whoever speaks dialogue `id` as a phrase, what [`Content::speaker_called`] says, said
    /// `the`: its proper name ("Sister Hild"), else its creature type ("the old hermit").
    pub fn speaker_phrase(&self, id: DialogueId) -> Phrase {
        if let Some(name) = self.proper_name_phrase(id) {
            return name;
        }
        match self.speaker_creature(id) {
            Some(c) => Phrase::id(format!("creature:{}", self.creature(c).id)),
            // lang: id an npc no level places, by its id
            None => Phrase::id(format!("word:{}", self.speaker_name(id))),
        }
    }

    /// Whoever speaks dialogue `id` by its proper name, if it has one ("Headman Peran"): the
    /// lexicon word `speaker:<scope>` (`content/lexicon.rs`), so a translation names them with
    /// their title in its own words and cases (#2062).
    pub fn proper_name_phrase(&self, id: DialogueId) -> Option<Phrase> {
        let d = self.dialogue(id);
        d.name.as_ref()?;
        Some(Phrase::id(format!("speaker:{}", d.scope)).proper(true))
    }

    /// Whoever speaks dialogue `id`'s register and race, for a line of data they say
    /// ([`Arg::spoken_by`]): the dialogue's own register, its creature's race.
    pub fn speaker_voice(&self, id: DialogueId) -> (Option<String>, Option<String>) {
        let race = (self.speaker_creature(id)).and_then(|c| self.creature(c).race.clone());
        (self.dialogue(id).register.clone(), race)
    }

    /// What whoever speaks dialogue `id` is called, without an article: a unique npc's proper
    /// name ("Sister Hild"), its creature type's name ("old hermit"), or for a unique npc
    /// without one that of the creature a level makes it.
    pub fn speaker_name(&self, id: DialogueId) -> String {
        if let Some(name) = &self.dialogue(id).name {
            return name.clone();
        }
        match (self.speaker_creature(id), &self.dialogue(id).speaker) {
            (Some(c), _) => self.creature(c).name.clone(),
            (None, Speaker::Npc(npc)) => npc.clone(),
            (None, Speaker::Creature(_)) => String::new(),
        }
    }

    /// The dialogue spoken by the speaker named `name`: a creature type with a dialogue, else an
    /// npc with one.
    pub(super) fn speaker(&self, name: &str) -> Option<DialogueId> {
        let find = |s: &Speaker| self.dialogues.iter().position(|d| d.speaker == *s);
        let creature = self
            .creature_id(name)
            .and_then(|c| find(&Speaker::Creature(c)));
        creature
            .or_else(|| find(&Speaker::Npc(name.to_string())))
            .map(|i| DialogueId(i as u16))
    }
}

/// Parses the quest table (`data/quests.toml`, `data/quests/`, and each campaign's
/// `data/quests/`; [`super::ContentFiles::table`]) against the creatures, objects, dialogues,
/// levels, and dungeon branches loaded already.
pub(super) fn parse<'a>(
    table: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Vec<QuestDef>, ContentError> {
    let mut quests: Vec<QuestDef> = Vec::new();
    let mut seen: std::collections::BTreeMap<String, &str> = std::collections::BTreeMap::new();
    let mut last = "data/quests.toml";
    for (file, text) in table {
        last = file;
        let err = |m: String| ContentError::new(file, m);
        let parsed: QuestFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
        for spec in parsed.quest {
            let id = spec.id.clone();
            let bad = |m: String| err(format!("quest `{id}`: {m}"));
            if !is_id(&spec.id) {
                return Err(bad(ID_SHAPE.into()));
            }
            if let Some(first) = seen.insert(spec.id.clone(), file) {
                return Err(super::duplicate_id("quest", &spec.id, file, first));
            }
            let campaign = super::campaign::of_path(file);
            let mut quest = resolve(spec, &quests, (content, campaign)).map_err(bad)?;
            quest.campaign = campaign.map(str::to_string);
            if quest.is_rolled() {
                super::quest_roll::check(content, &quest).map_err(bad)?;
            }
            quests.push(quest);
        }
    }
    let err = |m: String| ContentError::new(last, m);
    if quests.len() > usize::from(u16::MAX) {
        return Err(err("too many quests".into()));
    }
    // A dialogue's lines after a quest, and a business partner's bonus for one, name one that
    // exists.
    let named = (content.dialogues.iter()).flat_map(|d| {
        let after = (d.after.iter()).map(move |a| (d, &a.quest, "has lines after"));
        let bonus = (d.partner.iter())
            .flat_map(move |p| (p.bonus.keys()).map(move |q| (d, q, "has a partner's bonus for")));
        after.chain(bonus)
    });
    for (d, quest, what) in named {
        if !quests.iter().any(|q| q.id == *quest) {
            let who = match &d.speaker {
                Speaker::Creature(c) => content.creature(*c).id.clone(),
                Speaker::Npc(npc) => npc.clone(),
            };
            return Err(err(format!(
                "the dialogue of `{who}` {what} `{quest}`, which is no quest"
            )));
        }
    }
    Ok(quests)
}

/// One quest as written, checked against `content` and the quests before it.
/// `campaign` is the one whose table it is in (its local areas are the ones a quest may name).
fn resolve(
    mut spec: QuestSpec,
    before: &[QuestDef],
    (content, campaign): (&Content, Option<&str>),
) -> Result<QuestDef, String> {
    let owner = campaign;
    let campaign = campaign.unwrap_or_default();
    let speaker = |name: &str| {
        content.speaker(name).ok_or_else(|| {
            format!("`{name}` is no one who talks (a creature or npc with a dialogue)")
        })
    };
    let giver = speaker(&spec.giver)?;
    let object = |id: &str| (content.object_id(id)).ok_or_else(|| format!("unknown object `{id}`"));
    let kind = spec.kind;
    let unused = |field: &str, given: bool| {
        if given {
            Err(format!("a {} quest has no `{field}`", kind.id()))
        } else {
            Ok(())
        }
    };
    let variants = std::mem::take(&mut spec.variant);
    let roll = match (&spec.target, spec.pick.take(), variants.is_empty()) {
        (Some(_), None, true) => None,
        (None, Some(pick), true) => Some(Rolled::Pick(quest_roll::parse_pick(
            pick, kind, content, owner,
        )?)),
        (None, None, false) => Some(Rolled::Variants(quest_roll::parse_variants(
            variants, kind, content, owner,
        )?)),
        _ => return Err("a quest has exactly one of `target`, `pick`, and variants".into()),
    };
    // A rolled quest's goal is a template: its target is the pool's first.
    let target = match &roll {
        None => spec.target.clone().unwrap_or_default(),
        Some(roll) => (roll
            .candidates(content, owner, &|_| true)
            .into_iter()
            .next())
        .map(|c| c.target)
        .ok_or("`pick`: the pool is empty")?,
    };
    let texts = texts(&spec, roll.as_ref())?;
    let quarrel = super::quarrel::QuarrelSpec {
        takers: std::mem::take(&mut spec.taker),
        sides: std::mem::take(&mut spec.side),
        parting: spec.parting.take(),
        hoard: spec.hoard.take(),
        feud: spec.feud.take(),
    };
    let paid = spec.done.is_some() || !reward_is_empty(&spec.reward);
    let quarrel = super::quarrel::resolve(quarrel, content, (kind, giver, paid))?;
    if kind != QuestKind::Escort {
        unused("escort", spec.escort.is_some())?;
        unused("joins", spec.joins.is_some())?;
        unused("thanks", spec.thanks.is_some())?;
    }
    if !matches!(kind, QuestKind::Escort | QuestKind::Lure) {
        unused("waits", spec.waits.is_some())?;
    }
    if kind != QuestKind::Lure {
        unused("binding", spec.binding.is_some())?;
    }
    let goal = match kind {
        QuestKind::Kill => {
            unused("to", spec.to.is_some())?;
            let target = match target.strip_prefix(TRAIT_TARGET) {
                Some(tag) => KillTarget::Trait(check_trait(content, owner, tag)?),
                None => KillTarget::Creature(
                    (content.creature_id(&target))
                        .filter(|_| target != "player")
                        .ok_or_else(|| format!("unknown creature `{target}`"))?,
                ),
            };
            let count = spec.count.unwrap_or(1);
            if let Some(level) = &spec.level
                && !names_level(content, campaign, level)
                && content.dungeon(level).is_none_or(|d| d.portal.is_some())
            {
                return Err(format!("unknown level or dungeon branch `{level}`"));
            }
            Goal::Kill {
                target,
                count,
                level: spec.level,
                what: spec.what,
            }
        }
        QuestKind::Bring => {
            unused("what", spec.what.is_some())?;
            unused("level", spec.level.is_some())?;
            let to = spec.to.as_deref().map(speaker).transpose()?;
            Goal::Bring {
                object: object(&target)?,
                count: spec.count.unwrap_or(1),
                to: to.filter(|&to| to != giver),
            }
        }
        QuestKind::Reach => {
            unused("what", spec.what.is_some())?;
            unused("level", spec.level.is_some())?;
            unused("to", spec.to.is_some())?;
            unused("count", spec.count.is_some())?;
            if roll.is_some() {
                return Err("a reach quest is not rolled".into());
            }
            // An endless branch's floor may be a target (#1119): it is forgotten on leaving, but
            // the arrival (`World::reach`) marks the quest, which is kept.
            if !names_level(content, campaign, &target) {
                return Err(format!("unknown level `{target}`"));
            }
            Goal::Reach { level: target }
        }
        QuestKind::Deliver => {
            unused("what", spec.what.is_some())?;
            unused("level", spec.level.is_some())?;
            unused("count", spec.count.is_some())?;
            if roll.is_some() {
                return Err("a deliver quest is not rolled".into());
            }
            let to = speaker(spec.to.as_deref().ok_or("a deliver quest needs `to`")?)?;
            Goal::Deliver {
                object: object(&target)?,
                to,
            }
        }
        QuestKind::Escort => {
            unused("what", spec.what.is_some())?;
            unused("level", spec.level.is_some())?;
            unused("to", spec.to.is_some())?;
            unused("count", spec.count.is_some())?;
            if roll.is_some() {
                return Err("an escort quest is not rolled".into());
            }
            if !names_level(content, campaign, &target) {
                return Err(format!("unknown level `{target}`"));
            }
            let name = spec
                .escort
                .as_deref()
                .ok_or("an escort quest needs `escort`")?;
            let escort = speaker(name)?;
            if !matches!(content.dialogue(escort).speaker, Speaker::Npc(_)) {
                return Err(format!(
                    "`escort`: `{name}` is no unique character (an npc id)"
                ));
            }
            let joins = spec.joins.clone().ok_or("an escort quest needs `joins`")?;
            let waits = (spec.waits.as_ref())
                .map(|w| {
                    let creature = (w.creature.as_deref()).ok_or("`waits` needs `creature`")?;
                    waits(content, campaign, creature, w)
                })
                .transpose()?;
            Goal::Escort {
                escort,
                level: target,
                joins,
                thanks: spec.thanks.clone(),
                waits,
            }
        }
        QuestKind::Lure => {
            unused("what", spec.what.is_some())?;
            unused("to", spec.to.is_some())?;
            unused("count", spec.count.is_some())?;
            if roll.is_some() {
                return Err("a lure quest is not rolled".into());
            }
            lure(content, campaign, &target, &spec)?
        }
        // Never read from a file (`skip_deserializing`).
        QuestKind::Commission => return Err("a commission is no quest of a file".into()),
        QuestKind::Errand => return Err("an errand is no quest of a file".into()),
    };
    let reward = reward(&spec.reward, content)?;
    let on_accept = spec
        .on_accept
        .take()
        .map(|o| on_accept(o, content))
        .transpose()?;
    let min_level = match (spec.min_level, &spec.early) {
        (None, None) => None,
        (Some(level), Some(early)) => Some((level, early.clone())),
        (Some(_), None) => return Err("`min_level` needs `early`, the giver's refusal".into()),
        (None, Some(_)) => return Err("`early` is for a quest with a `min_level`".into()),
    };
    // The shift is multiplied by the scale (`Score::shifted`): past it, it would overflow.
    if spec.alignment.abs() > ALIGNMENT_MAX {
        return Err(format!(
            "`alignment` is -{ALIGNMENT_MAX} to {ALIGNMENT_MAX}"
        ));
    }
    let mut requires = Vec::new();
    for id in spec.requires.as_ref().map_or(&[][..], Requires::ids) {
        let quest = (before.iter().position(|q| q.id == *id))
            .map(|i| QuestId(i as u16))
            .ok_or_else(|| format!("`requires`: no quest `{id}` before this one"))?;
        requires.push(quest);
    }
    let reveals = (spec
        .reveals
        .map_or_else(Vec::new, Reveals::into_vec)
        .into_iter())
    .map(|r| reveal(content, owner, r))
    .collect::<Result<Vec<_>, _>>()?;
    Ok(QuestDef {
        id: spec.id,
        name: spec.name,
        giver,
        goal,
        reward,
        on_accept,
        texts,
        requires,
        requires_alignment: spec.requires_alignment,
        min_level,
        alignment: spec.alignment,
        repeatable: spec.repeatable,
        campaign: None,
        reveals,
        where_: spec.where_,
        roll,
        quarrel,
        variant_keys: BTreeMap::new(),
        words: BTreeMap::new(),
    })
}

/// A quest's `on_accept`, checked against `content`: a reward that gives something, and a
/// `once` key of the shape of an id.
fn on_accept(spec: OnAcceptSpec, content: &Content) -> Result<OnAccept, String> {
    let paid = RewardSpec {
        gold: spec.gold,
        xp: spec.xp,
        items: spec.items,
        skills: spec.skills,
    };
    if reward_is_empty(&paid) {
        return Err("`on_accept` gives nothing".into());
    }
    if let Some(once) = spec.once.as_deref().filter(|k| !is_id(k)) {
        return Err(format!("`on_accept.once` `{once}`: {ID_SHAPE}"));
    }
    let reward = reward(&paid, content).map_err(|e| format!("on_accept: {e}"))?;
    Ok(OnAccept {
        reward,
        once: spec.once,
        says: spec.says,
    })
}

/// Whether a quest's `reward` gives nothing.
fn reward_is_empty(r: &RewardSpec) -> bool {
    r.gold == 0 && r.xp == 0 && r.items.is_empty() && r.skills.is_empty()
}

/// A `reward` (a quest's, or a taker's), checked against `content`.
pub(super) fn reward(reward: &RewardSpec, content: &Content) -> Result<Reward, String> {
    if reward.gold > 0 && content.object_id(GOLD).is_none() {
        return Err(format!("reward: gold needs the object `{GOLD}`"));
    }
    let items = parse_stacks(&reward.items, content).map_err(|e| format!("reward: {e}"))?;
    let mut skills = Vec::new();
    for (name, s) in &reward.skills {
        let skill =
            (content.skill_id(name)).ok_or_else(|| format!("reward: unknown skill `{name}`"))?;
        if s.start.is_none() && s.marks == 0 {
            return Err(format!("reward: skill `{name}` needs `start` or `marks`"));
        }
        skills.push(SkillReward {
            skill,
            start: s.start,
            marks: s.marks,
            taught: s.taught.clone(),
            more: s.more.clone(),
        });
    }
    Ok(Reward {
        gold: reward.gold,
        xp: reward.xp,
        items,
        skills,
    })
}

/// Whether a quest of campaign `campaign` may name level `id`: one it can reach, and no Pit's
/// floor (nothing leads into a Pit but a portal).
fn names_level(content: &Content, campaign: &str, id: &str) -> bool {
    content.has_level(campaign, id) && !content.is_portal_floor(id)
}

/// A lure quest's goal, checked: `target` a unique creature type, `level` a hand-made level of
/// the campaign, `waits` (with no `creature` of its own) a place for it, and a `binding` whose
/// status lasts, whose faction is known, and whose post is a walkable cell of `level`.
fn lure(content: &Content, campaign: &str, target: &str, spec: &QuestSpec) -> Result<Goal, String> {
    let creature = (content.creature_id(target))
        .filter(|&c| target != "player" && content.creature(c).unique)
        .ok_or_else(|| format!("`target`: `{target}` is no unique creature type"))?;
    let level = spec.level.as_deref().ok_or("a lure quest needs `level`")?;
    let template = (content.level(level))
        .filter(|_| names_level(content, campaign, level))
        .ok_or_else(|| format!("`level`: `{level}` is no hand-made level of the campaign"))?;
    let w = spec.waits.as_ref().ok_or("a lure quest needs `waits`")?;
    if w.creature.is_some() {
        return Err("a lure quest's `waits` has no `creature`: it is the `target`".into());
    }
    let waits = waits(content, campaign, target, w)?;
    let b = spec
        .binding
        .as_ref()
        .ok_or("a lure quest needs `binding`")?;
    let bad = |m: String| format!("`binding`: {m}");
    let status = (content.status_id(&b.status))
        .ok_or_else(|| bad(format!("unknown status `{}`", b.status)))?;
    if content.status(status).eases.is_some() {
        return Err(bad(format!(
            "status `{}` eases away: it must last",
            b.status
        )));
    }
    let faction = (content.factions().id(&b.faction))
        .ok_or_else(|| bad(format!("unknown faction `{}`", b.faction)))?;
    let post = Pos::new(b.post[0], b.post[1]);
    let walkable = (template.terrain.get(post)).is_some_and(|&t| content.terrain(t).walkable);
    if !walkable {
        return Err(bad(format!(
            "`post` {post} is no walkable cell of `{level}`"
        )));
    }
    if b.words.is_empty() {
        return Err(bad("`words` needs at least one line".into()));
    }
    let boon = match &b.boon {
        Some(boon) => Some(Boon {
            skill: (content.skill_id(&boon.skill))
                .ok_or_else(|| bad(format!("boon: unknown skill `{}`", boon.skill)))?,
            bonus: boon.bonus,
        }),
        None => None,
    };
    Ok(Goal::Lure {
        creature,
        level: level.to_string(),
        waits,
        binding: Binding {
            status,
            faction,
            post,
            words: b.words.clone(),
            shatters: b.shatters.clone(),
            reforms: b.reforms.clone(),
            boon,
        },
    })
}

/// An escort quest's `waits` (or a lure quest's, `creature` its target), checked: a known
/// creature type, a level of the campaign, and a place of that name on it (a hand-made level's,
/// or a vault's its branch level stamps for certain), exactly one.
fn waits(
    content: &Content,
    campaign: &str,
    creature: &str,
    w: &WaitsSpec,
) -> Result<Waits, String> {
    let creature = (content.creature_id(creature))
        .filter(|_| creature != "player")
        .ok_or_else(|| format!("`waits`: unknown creature `{creature}`"))?;
    if !names_level(content, campaign, &w.level) {
        return Err(format!("`waits`: unknown level `{}`", w.level));
    }
    let named = |places: &std::collections::BTreeMap<crate::geom::Pos, super::Place>| {
        places.values().filter(|p| p.name == w.at).count()
    };
    let found = match (content.level(&w.level), content.branch_level(&w.level)) {
        (Some(level), _) => named(&level.places),
        (None, Some((dungeon, depth))) => (dungeon.vaults(depth).iter())
            .filter_map(|id| content.vaults().iter().find(|v| v.id() == id))
            .map(|v| named(&v.template.places))
            .sum(),
        (None, None) => 0,
    };
    if found != 1 {
        return Err(format!(
            "`waits`: level `{}` has {found} places named `{}`, not one",
            w.level, w.at
        ));
    }
    Ok(Waits {
        creature,
        level: w.level.clone(),
        at: w.at.clone(),
    })
}

/// The texts of quest `spec`: each of `offer`, `reminder`, and `done` it must have, unless it is
/// rolled from variants that each say their own.
fn texts(spec: &QuestSpec, roll: Option<&Rolled>) -> Result<QuestTexts, String> {
    let variants = match roll {
        Some(Rolled::Variants(v)) => &v[..],
        _ => &[],
    };
    let text =
        |own: &Option<String>, field: &str, theirs: fn(&Variant) -> &Option<String>| match own {
            Some(text) => Ok(text.clone()),
            None if !variants.is_empty() && variants.iter().all(|v| theirs(v).is_some()) => {
                Ok(String::new())
            }
            None => Err(format!("a quest needs `{field}`")),
        };
    // A quest with takers says no `done` of its own: each taker says theirs.
    let done = match (&spec.done, spec.taker.is_empty()) {
        (None, false) => String::new(),
        _ => text(&spec.done, "done", |v| &v.done)?,
    };
    Ok(QuestTexts {
        offer: text(&spec.offer, "offer", |v| &v.offer)?,
        accept: spec.accept.clone(),
        reminder: text(&spec.reminder, "reminder", |v| &v.reminder)?,
        done,
    })
}

/// A `reveals` of a quest of campaign `campaign`, checked: it names a hidden location of one of
/// the campaign's levels (its overworld's, or a hand-made level's).
pub(super) fn reveal(
    content: &Content,
    campaign: Option<&str>,
    r: RevealSpec,
) -> Result<Reveal, String> {
    if content
        .hidden_location(campaign.unwrap_or_default(), &r.location)
        .is_none()
    {
        return Err(format!(
            "`reveals`: the campaign has no hidden location `{}`",
            r.location
        ));
    }
    Ok(Reveal {
        location: r.location,
        when: r.when,
    })
}

/// The trait a kill quest of campaign `owner` (`None`: outside every campaign) names, checked:
/// one of a creature type a run of the campaign can meet (a typo is no one's; another
/// campaign's types do not count).
pub(super) fn check_trait(
    content: &Content,
    owner: Option<&str>,
    tag: &str,
) -> Result<String, String> {
    if content.kinds_in(tag, owner).next().is_some() {
        return Ok(tag.to_string());
    }
    match content.kinds_in(tag, None).next() {
        Some(c) => Err(format!(
            "trait `{tag}`: only creatures of campaign `{}` have it",
            content.creature(c).campaign.as_deref().unwrap_or_default()
        )),
        None => Err(format!("trait `{tag}`: no creature has it")),
    }
}
