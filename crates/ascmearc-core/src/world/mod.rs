//! The simulation: world state and the turn pipeline.
//!
//! Turn phases, in order: player action → the other actors on the level act in time order until
//! the player may act again, the clock advancing to the moment of each action (the energy
//! scheduler, `schedule.rs`; [`World::creature_turn`] is one creature's action) → environment →
//! perception (sight, light, memory) → perceived events are returned to the caller.
//!
//! Time: every action that takes time has a cost in energy (`data/actions.toml`, 1000
//! for a normal action; [`ActionKind`]) and a base time: 6 s ([`crate::content::BASE_TURN`])
//! for everything but a step on the overworld, whose base is the terrain's travel time. Its
//! energy price is the cost times the base in seconds ([`crate::content::price`]; for a step,
//! [`LevelState::step_price`]), and the actor's speed decides how long that takes:
//! `cost / 1000 × 1000 / speed × base`, so a normal action takes the player (normal speed) 6 s,
//! and twice the speed takes half of it. Resting ([`Action::Rest`]) passes many turns in one
//! action.
//!
//! Hearing ([`crate::noise`]): steps and doors make noise as they happen, and
//! every other actor in earshot on the level hears it at once ([`Actor::heard`], until it next
//! acts). Perception turns what the player heard from unseen sources into perceived sounds, and
//! news among them into messages ("You hear footsteps to the north-east."), which stop a rest.
//!
//! Weather ([`crate::weather`]) is a pure function of the seed and the time;
//! the world only keeps a dev override. Perception knows it under the open sky, and a change seen
//! there is a message ("It starts to rain."). Rain starting or growing heavier stops a rest; the
//! rest of the news does not.
//!
//! The overworld: stairs down on it are locations leading into other levels; `>` on
//! any other cell enters that cell's local area (`local:x,y`, generated on the first visit) on
//! the side the player walked onto the cell from ([`WorldState`]'s last overworld step), and
//! walking off a local area's edge leads back to its overworld cell (the level state's edge exit).
//!
//! Objects: piles lie on cells of a level ([`LevelState`]), actors carry inventories.
//! Picking up and dropping are actions with their own costs; stepping onto a pile says what lies
//! there. An actor's weight is its creature's plus what it carries ([`Actor::weight`]), worn and
//! wielded things included. Wearing and wielding (`equip.rs`) take the time of each slot's
//! action; dropping something worn takes it off first.
//!
//! Combat (`fight.rs`): attacks are rolled against Defence and take hit
//! points; a creature at 0 dies and drops what it carried, and the player's death ends the run
//! ([`World::death`]): every action after it is refused. Hit points come back with game time.
//!
//! Burden ([`crate::burden`]): what an actor carries against what its
//! Strength, Toughness, and size let it carry slows every action it takes (in the prices,
//! `schedule.rs`), caps its Dexterity in Defence, makes its steps louder, and, overloaded, keeps
//! it from moving. The player is told when their burden changes.
//!
//! Ranged combat (`shoot.rs`): shots and throws fly along a line, attack whoever stands in their
//! way, and come down to be picked up again; burning missiles are fires that light the level
//! until they burn out.
//!
//! Special rooms ([`crate::content::RoomEffectDef`]): a level's special
//! rooms change the rules inside them, through one question, [`World::effects_at`]: the
//! light (and so what the player and creatures see), the noise made there, regeneration, and
//! whether creatures hostile to the player step in. The first time the player is inside one they
//! are told what it is.
//! Weapon skills ([`crate::weapon_skills`], `fight.rs`): every attack
//! draws on a skill (the weapon's, unarmed, thrown, shield bashing) for its to-hit, damage,
//! threat, and cost, and the player's attacks and shield blocks earn marks toward its next rank
//! ("You feel more skilled with daggers."). A shield bash ([`Action::Bash`]) is a blow with a
//! held shield.
//! Digging (`dig.rs`): walls that break give way to a digging tool, turn after turn like a rest,
//! and to explosions stronger than they are hard; they become rubble.
//! Blood (`bleed.rs`, [`crate::blood`]): big hits and kills stain the floor and the walls around
//! the victim. Presentation state kept with the level; no rule reads it. Char (`sear.rs`,
//! [`crate::scorch`]): fire scorches the floor and walls it burns, the same way.
//! Status effects and healing (`status.rs`): big hits and
//! criticals make their targets bleed, a giant rat's bite may poison; effects cost hit points
//! and ease as the clock moves, slow healing, and can kill. Hit points come back with game
//! time, twice as fast while the player rests.
//! Hunger (`hunger.rs`, `eat.rs`): game time burns the player's nutrition, and
//! the state it leaves them in takes effect (Weak, Fainting, Starving, Bloated); meals pass turns
//! like a rest and feed at their end. Creatures that die leave corpses, which rot away.
//! Temperature and ice (`ice.rs`): water freezes in the cold and
//! thaws in the warmth, brought up to the clock as it moves on the player's level (and on
//! arrival), never ticking while nobody is there. Ice holds actors by their weight; one that
//! breaks through plunges into the freezing water and climbs out onto the ice in a few turns.
//!
//! Traps (`trap.rs`): whoever steps onto a trap sets it off, the player and
//! creatures alike: arrows, spears, fireballs, lightning, pits, alarms, and teleports. Traps are
//! hidden until the player finds one, sets one off, or sees a creature do it; then they are
//! known and remembered.
//! Searching (`search.rs`): secret doors look like walls and hidden traps
//! like the floor until the player finds them, searching (a check of Intelligence) or in passing
//! (of Willpower, after every turn, for those who notice such things).

// The modules, one folder per subsystem (docs/dev/merging.md, "Hot registries"): each folder's
// `mod.rs` lists its modules, then its test modules, each sorted by name. A new module is one line
// in its folder's list.

/// Gives every item inside `#[cfg(test)]`, so a test module is one line in its folder. Shaped and
/// named after the `cfg-if` crate's macro on purpose: rustfmt follows `mod` declarations inside a
/// `cfg_if!` (and inside no other macro), so `cargo fmt` still reaches these files.
macro_rules! cfg_if {
    (if #[cfg(test)] { $($item:item)* }) => {
        $(#[cfg(test)] $item)*
    };
}

#[cfg(test)]
pub(crate) mod test_actors;

// The run, the turn, and time (docs/dev/time.md, saves.md, rendering.md's perception).
mod turn;

// Travel, levels, and the overworld (docs/dev/overworld.md, encounters.md, mapgen.md,
// temperature.md).
mod levels;

// Combat (docs/dev/combat.md, ranged-combat.md, weapon-skills.md, weapon-abilities.md, blood.md,
// surprise.md).
pub(crate) mod combat;

// Statuses, healing, hunger, and potions (docs/dev/status-effects.md, hunger.md, potions.md,
// burden.md).
pub(crate) mod health;

// Magic: mana, spells, scrolls, wands (docs/dev/mana.md, spells.md, caster-styles.md, scrolls.md).
mod magic;

// Creatures (docs/dev/creatures.md, summoning.md, animated.md).
mod creatures;

// Allies (docs/dev/allies.md, companion.md, familiar.md).
mod allies;

// The character: creation, progression, stats (docs/dev/character-creation.md, background.md,
// progression.md, experience.md, stats.md, skills.md, alignment.md, resources.md).
mod character;

// Classes and their abilities (docs/dev/progression.md).
mod classes;

// Faith and prayer (docs/dev/faith.md, prayer.md).
mod faith;

// Skill uses (docs/dev/skills.md, searching.md, stealing.md, hearing.md).
mod skills;

// Objects, equipment, and magic items (docs/dev/objects.md, equipment.md, magic-items.md).
pub(crate) mod items;

// Crafting, enchanting, and digging (docs/dev/crafting.md, enchanting.md, digging.md).
pub(crate) mod crafting;

// Doors, chests, traps, and special rooms (docs/dev/doors.md, chests.md, traps.md,
// special-rooms.md).
pub(crate) mod fixtures;

// People: talk, quests, shops, guilds (docs/dev/npcs.md, quests.md, shops.md, guild.md).
mod people;

// The campaigns' places and people, end to end.
mod campaigns;

pub use allies::ally::{Ally, AllySource, MAX_DEV_ALLIES, Order};
pub(crate) use allies::beast_friend::calms;
pub use allies::collar::fits_neck;
pub(crate) use allies::companion::smelt_within;
pub use allies::companion::{CompanionData, draw as companion_draw, name_for as companion_name};
pub(crate) use allies::familiar::powers as familiar_powers;
pub use character::alignment::Deed;
pub use character::creation::{
    chosen_with_talents, creation_bonus, creation_count, creation_free, parse_talents, pick_text,
};
pub use character::experience::{Discovered, Progress};
pub use character::gifts::Streak;
pub use character::skill_roll::{
    RollBonus, RollCount, SkillRef, SkillRoll, roll_count, skill_roll,
};
pub(crate) use character::stars::{PROFANE_RISEN, RISEN, RISEN_TWICE};
pub use character::talent::Due;
pub(crate) use classes::class::{class_school, table_race};
pub use combat::attacks::{AttackSource, OwnAttack};
pub use combat::fight::{Cause, Death};
pub use combat::free_blow::FreeBlows;
pub use combat::gather::Gathered;
pub(crate) use combat::item_damage::protected_in;
pub use combat::plant::Planted;
pub use combat::stance_menu::{StanceRefusal, StanceRow};
pub(crate) use crafting::craft::recipe_rows;
pub use crafting::craft::{RecipeLack, RecipeRow};
#[cfg(test)]
pub(crate) use crafting::craft_make::PlanEn;
pub use crafting::craft_make::{CraftOption, CraftPlan, CraftStep, CraftStepKind, Grade, grade};
pub(crate) use crafting::craft_make::{craft_plan, craft_steps};
pub use crafting::cut::{CutBand, cut_band, cut_outcome, cuttable};
pub use crafting::dig::{MAX_DIG, WORK_SCALE, dig_refusal, dig_work, digs_to_break};
pub(crate) use crafting::enchant::craft_steps_given;
pub use crafting::enchant::{EnchantBand, enchant_band, enchant_difficulty};
pub(crate) use crafting::field_forge::open_ground;
pub use crafting::make_do::mendable;
pub(crate) use crafting::make_do::mends_any;
pub(crate) use crafting::rig::rigged_rows;
pub use crafting::rig::{RigRow, takes_words};
pub use crafting::salvage::{chipped, salvage_percent, salvageable};
pub use crafting::seal::MOST_SEALS;
pub use crafting::set::{SetBand, set_band, settable};
pub use crafting::temper::{temperable, whittleable, workable, workable_wood};
pub use creatures::parley::Truce;
pub(crate) use creatures::spawn::Spawner;
pub use creatures::statue::Statue;
pub use creatures::summon_dev::MAX_DEV_SUMMONS;
pub(crate) use creatures::unseen::{
    Concealed, eyes_miss, fade_refused, invisible_to, unnoticed_by_player, unseen_by_player,
};
pub(crate) use faith::altar::living_refusal;
pub(crate) use faith::convert::takes_in;
pub use faith::piety::PietyRow;
pub(crate) use faith::piety::{pray_clause, standing_of};
pub use faith::pray::PrayerState;
pub(crate) use faith::pray::prayer_title;
pub(crate) use faith::sacrifice::offerings_lie;
pub use fixtures::curse::{Rising, rise_candidates, rises_as};
pub use fixtures::graveyard::{Departed, Fallen, Graveyard};
pub use fixtures::mirrors::Image;
pub use health::form::Underneath;
pub(crate) use health::form::body_refuses;
pub(crate) use health::heal::allies_beside;
pub use health::shield::Shield;
pub(crate) use items::body_slots::has_slot;
pub use items::loot::Identified;
pub(crate) use items::untakeable::untakeable_in;
pub use items::wish_dev::MAX_DEV_WISH;
pub use levels::depart::Ending;
pub use levels::encounter::{
    Choice as EncounterChoice, EncounterView, Forced as EncounterForced,
    Outcome as EncounterOutcome, Party, Pending,
};
pub(crate) use levels::encounter::{party_name, view as encounter_view};
pub use levels::fire::Blaze;
pub use levels::pit::Pit;
pub(crate) use levels::swim::shore_refusal;
pub(crate) use levels::talk_past::offered as encounter_choices;
use levels::travel::{enter_room, instantiate_level, level_template};
pub use levels::web::Web;
pub use magic::cast::Reach;
pub use magic::decipher::undeciphered;
pub use magic::learn::{Odds, UNTRAINED, study_bonus, study_odds, study_turns};
pub use magic::miscast::entry_for as miscast_entry;
pub use magic::scribe::{scribe_odds, scribe_turns};
pub use magic::spell::cone_cells;
pub use magic::spell_rung::CastBy;
pub use magic::spell_words::{SpellRoll, reach_words, reroll_words, roll_words};
pub use magic::zone::Zone;
pub use people::escort::{escort_slot, fits_escort};
pub use people::guild::GuildRank;
pub use people::quarrel::{Parting, PartingChoice, PartingView, Side};
pub use people::quest::{QuestRecord, QuestView, Quests, Stage, asks as quest_asks};
pub use people::shop::{Shop, ShopStatus, count_of, favour, part_of, unpaid_parts};
pub use people::talk::{Conversation, Speech, Talk, TopicName, TopicView};
pub(crate) use skills::forage::forage_ground;
pub(crate) use skills::gather::{fungus_ways, unskilled};
pub use turn::actor::{
    Actor, ActorId, ActorKey, ActorKind, AttackSkills, Derived, Edit, Inputs, Locked, Mind,
    Noticed, PLAYER_KEY, Patrol, RareInputs,
};
pub(crate) use turn::actor_key::by_text as noticed_by_text;
pub use turn::actor_rare::{Rare, RareMut};
pub use turn::actors::{Actors, KeyOf};
pub(crate) use turn::hash::{FNV_OFFSET, fnv1a, fnv1a_fold};
pub use turn::level::{Fire, LevelState};
pub use turn::record::{ChunkRecord, Residency};
use turn::rest::Ended;
use turn::run::Toward;
use turn::stepwise::{After, Pending as RunPending};

use crate::action::{Action, Event, Outcome, Rest};
use crate::alignment::Score;
use crate::burden::{self, Burden, Load};
use crate::character::{Character, CharacterSpec};
use crate::content::{
    ActionKind, CombatStance, Content, Here, ObjectId, RaceDef, StairsDir, Stance, StatusId,
    TalentActive, TalentEffect,
};
use crate::geom::{Dir, Pos};
use crate::hunger::Satiation;
use crate::ident::Ident;
use crate::inventory::Inventory;
use crate::lang::Msg;
use crate::light::{LightCache, Sky};
use crate::messages::{Message, MessageLog};
use crate::noise::Recent;
use crate::object::Stack;
use crate::perception::{Perception, PerceptionView};
use crate::rng::{Draws, Rng};
use crate::scroll_label::{Labels, Lore};
use crate::skills::{Skills, Use};
use crate::time::{Duration, GameTime};
use crate::weapon_skills::WeaponSkills;
use crate::weather;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Why a world could not be created or restored.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("unknown scenario `{0}`")]
    UnknownScenario(String),
    #[error("unknown level `{0}`")]
    UnknownLevel(String),
    #[error("level `{0}` has no player start")]
    NoPlayerStart(String),
    #[error("cannot create the character: {0}")]
    Character(String),
    #[error("cannot generate level `{0}`: {1}")]
    Generation(String, String),
    #[error("saved state is inconsistent: {0}")]
    InconsistentState(String),
}

/// The sky of a moment, kept with the state: derived, never saved, and equal to any other (it is
/// no part of what the state is), so it never makes two states differ.
#[derive(Clone, Debug, Default)]
pub(crate) struct Heavens(Option<(GameTime, u64, Sky, weather::Conditions)>);

impl PartialEq for Heavens {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Heavens {}

/// All persistent simulation state. This is what saves contain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldState {
    pub(crate) scenario: String,
    /// The campaign the run is of: its scenario's. Local areas are its overworld's,
    /// and saves carry its content fingerprint ([`Content::fingerprint_for`]). A save without
    /// one takes its scenario's ([`World::from_state`]).
    #[serde(default)]
    pub(crate) campaign: String,
    pub(crate) seed: u64,
    /// The moment's draws (`rng.rs`, "Keys"): how many times each label was drawn in the current
    /// second, so every rule's roll takes a key of its own; continued across saves. Map
    /// generation never draws by the moment: each generated level has its own streams derived
    /// from the seed and its id.
    #[serde(default)]
    pub(crate) draws: Draws,
    pub(crate) turn: u64,
    /// The game clock.
    pub(crate) time: GameTime,
    pub(crate) current_level: String,
    /// The levels visited, by id; the state hash sees each as with no graveyard
    /// (`turn/hash.rs::levels`, `fixtures/graves.rs`).
    #[serde(serialize_with = "turn::hash::levels")]
    pub(crate) levels: BTreeMap<String, LevelState>,
    pub(crate) actors: Actors,
    pub(crate) player: ActorId,
    pub(crate) next_actor_id: u32,
    pub(crate) messages: MessageLog,
    /// The player's vision profile (an id in `data/vision.toml`).
    pub(crate) vision: String,
    /// Whether `vision` is the dev `vision:` override, which a unique item's Vision power never
    /// betters (`world/turn/eyes.rs`).
    #[serde(default)]
    pub(crate) vision_dev: bool,
    /// The player's character: race and class, birth date, and birth sign; none when the
    /// scenario gives the player's eyes and stats itself.
    #[serde(default)]
    pub(crate) character: Option<Character>,
    /// Whether the run started with the character's starting kit (a character the player chose);
    /// replays record it.
    #[serde(default)]
    pub(crate) kit: bool,
    /// The step that brought the player onto their overworld cell, if they walked there: `>`
    /// then arrives on the side of the local area they came from. Cleared on any level change.
    #[serde(default)]
    pub(crate) overworld_step: Option<Dir>,
    /// The surface's cell the player went up to the map from, while the surface stays loaded and
    /// frozen for them (`world/levels/walk_map.rs`): `>` straight back down comes down there;
    /// the first step on the map, or any other way off it, stores the surface and clears it.
    pub(crate) walk_left: Option<Pos>,
    /// The closed door the player listens at during the turn being taken, and how much fainter
    /// a sound they hear through it (`world/skills/listen.rs`). Set by the action, cleared as it ends:
    /// never in a save.
    #[serde(skip)]
    pub(crate) listening: Option<crate::noise::Listening>,
    /// The clear sky and the climate's weather at [`WorldState::time`] for the run's seed,
    /// derived: set where the clock moves ([`WorldState::refresh_heavens`]) and when a world is
    /// assembled, never saved or hashed. [`WorldState::sky`] reads it, checking it against a fresh
    /// computation in debug builds, and computes afresh if the clock or the seed was changed
    /// some other way (a test's).
    #[serde(skip)]
    pub(crate) heavens: Heavens,
    /// The overworld encounters' random stream (the rate roll,
    /// the entry, the party's dice), made on the first roll (`world/levels/encounter.rs`).
    #[serde(default)]
    pub(crate) encounters: Option<Rng>,
    /// The encounter the player must answer before anything else (`world/levels/encounter.rs`).
    #[serde(default)]
    pub(crate) encounter: Option<levels::encounter::Pending>,
    /// The parting the player must answer before anything else (`world/people/quarrel.rs`).
    #[serde(default)]
    pub(crate) parting: Option<people::quarrel::Parting>,
    /// The endless branches' floors made and depths reached (`world/levels/endless.rs`).
    #[serde(default)]
    pub(crate) endless: levels::endless::EndlessFloors,
    /// The Pits' records by their integers (`world/levels/pit.rs`).
    #[serde(default)]
    pub(crate) pits: BTreeMap<u32, levels::pit::Pit>,
    /// The parties encounters made, by their areas (`world/levels/encounter.rs`).
    #[serde(default)]
    pub(crate) parties: Vec<levels::encounter::Party>,
    /// What traders offer, by trader, once asked (`world/people/wares.rs`): the item and its price.
    #[serde(default)]
    pub(crate) wares: BTreeMap<ActorId, people::wares::Wares>,
    /// The unique items traders' offers have made in the run (`world/people/wares.rs`): each once.
    #[serde(default)]
    pub(crate) uniques_offered: BTreeSet<String>,
    /// The drop pool's uniques the run has found, wherever they came (`magic/drop_pool.rs`):
    /// each once. Written only by [`WorldState::note_dropped`].
    #[serde(default)]
    pub(crate) uniques_dropped: BTreeSet<String>,
    /// The player's steps in a row unseen by any hostile, while they wear an Approach power
    /// (`world/combat/approach.rs`).
    #[serde(default)]
    pub(crate) unseen_steps: u8,
    /// Every profane gift the player has ever taken, by talent id, held or lost since: none is
    /// given twice (`world/character/profane.rs`, #1805).
    #[serde(default)]
    pub(crate) gifts_received: BTreeSet<String>,
    /// What an aristocrat's family has put by for them, until their servant hands it over
    /// (`world/classes/stipend.rs`).
    #[serde(default)]
    pub(crate) stipend: classes::stipend::Stipend,
    /// The player's stake with the business partner (`world/classes/invest.rs`).
    #[serde(default)]
    pub(crate) fund: classes::invest::Fund,
    /// A craftsperson's commissions from their patron (`world/crafting/patron.rs`).
    #[serde(default)]
    pub(crate) patron: crafting::patron::Patron,
    /// Sounds the player perceived lately: those like them are no news ([`noise::news`]).
    #[serde(default)]
    pub(crate) recent_sounds: Vec<Recent>,
    /// The training random stream: the chances of training marks, apart from
    /// the gameplay stream so training never changes a fight's rolls.
    pub(crate) training: Rng,
    /// The levels random stream: what level-ups roll (skill rolls, stat
    /// checks), apart from the gameplay stream so a level moves no fight. Made on the first
    /// draw ([`Rng::levels`]).
    #[serde(default)]
    pub(crate) levels_rng: Option<Rng>,
    /// The ruin random stream: which items lying in an area spell
    /// are lost. Made on the first draw ([`Rng::ruin`]).
    #[serde(default)]
    pub(crate) ruin_rng: Option<Rng>,
    /// When the daily stat check comes next (06:00 game time;
    /// `world/character/stat_training.rs`). `None` while the content has no training rules.
    #[serde(default)]
    pub(crate) next_stat_check: Option<GameTime>,
    /// The band of the player's blood (a talent's `temperature_speed`, Cold-blooded) as it was
    /// last told (`world/character/cold_blood.rs`); none without one.
    #[serde(default)]
    pub(crate) blood_band: Option<u8>,
    /// The weapon skill or style, and its value, a target dummy last said it teaches nothing more
    /// of (`world/combat/dummy.rs`): said once until the skill or its value changes.
    #[serde(default)]
    pub(crate) dummy_told: Option<(crate::content::WeaponSkillId, u8)>,
    /// Dev: the weather set by hand (`weather:rain`), until it runs out.
    #[serde(default)]
    pub(crate) weather_override: Option<weather::Override>,
    /// How the run ended, once the player has died: nothing more happens.
    #[serde(default)]
    pub(crate) death: Option<Death>,
    /// How the run ended, once the player has left by an ending (`levels/depart.rs`): nothing
    /// more happens.
    #[serde(default)]
    pub(crate) ending: Option<Ending>,
    /// The player's experience total; their level follows from it.
    #[serde(default)]
    pub(crate) experience: u32,
    /// What the player has discovered for experience.
    #[serde(default)]
    pub(crate) progress: Progress,
    /// The player's quests and the kills they count.
    #[serde(default)]
    pub(crate) quests: Quests,
    /// The hidden locations revealed so far, by id: applied to the
    /// overworld as it is made, if it was not yet when they were revealed.
    #[serde(default)]
    pub(crate) revealed: BTreeSet<String>,
    /// The marks of the run struck so far, by id (`world/fixtures/seal.rs`): a shut seal gate of
    /// one opens as the player arrives on its level.
    #[serde(default)]
    pub(crate) seals_struck: BTreeSet<String>,
    /// The scroll types the player has identified ([`crate::scroll_label`]):
    /// they show by their names, the rest by their labels.
    #[serde(default)]
    pub(crate) known_scrolls: BTreeSet<ObjectId>,
    /// The dead and the departed of past runs, the most recent first, as the app gave them when
    /// the run began (`world/fixtures/graveyard.rs`): statues' names, graves, and the departed's
    /// statues, decoration out of the state hash.
    #[serde(default, skip_serializing_if = "crate::unhashed::unhashed")]
    pub(crate) graveyard: Graveyard,
    /// What a quest still needs, come off a forgotten floor, waiting for the campaign's lost and
    /// found level to be made (`world/levels/forgotten.rs`), top first.
    #[serde(default)]
    pub(crate) lost: Vec<Stack>,
    /// The creatures the player has marked (Survival's Mark, `world/skills/mark.rs`), the oldest
    /// first; each carries the mark's status while it lasts.
    #[serde(default)]
    pub(crate) marks: Vec<ActorId>,
}

impl WorldState {
    pub(crate) fn player(&self) -> &Actor {
        &self.actors[&self.player]
    }

    /// Notes the drop pool's uniques among `stacks` found by the run, so none comes again: what
    /// a level's loot holds as it is first made, what a creature drops, what a feature leaves.
    /// The one place [`WorldState::uniques_dropped`] is written.
    pub(crate) fn note_dropped<'a>(
        &mut self,
        content: &Content,
        stacks: impl IntoIterator<Item = &'a Stack>,
    ) {
        crate::magic::drop_pool::note(content, stacks, &mut self.uniques_dropped);
    }

    /// The sky over the place the player is in now ([`WorldState::here`]), under the weather of
    /// the moment (the dev override while it lasts): the sun, the moons, and their light through
    /// the clouds; `None` in a place not under the open sky. The player's perception and creature
    /// sight both see this sky.
    pub(crate) fn sky(&self, content: &Content) -> Option<Sky> {
        let here = self.here();
        here.kind.is_sky_exposed().then(|| {
            let fresh;
            let (clear, weather) = match &self.heavens.0 {
                Some((time, seed, clear, weather)) if (*time, *seed) == (self.time, self.seed) => {
                    debug_assert_eq!(
                        (clear, *weather),
                        (
                            &Sky::clear(self.time, content.sky()),
                            self.weather(content, None)
                        ),
                        "the stored sky is the sky of the moment"
                    );
                    (clear, *weather)
                }
                _ => {
                    fresh = Sky::clear(self.time, content.sky());
                    (&fresh, self.weather(content, None))
                }
            };
            let now = match self.weather_over(content, &here.id) {
                Some(over) => self.weather(content, Some(&over)),
                None => weather,
            };
            clear.under(now)
        })
    }

    /// The weather at this moment under the override `over`, if any.
    fn weather(&self, content: &Content, over: Option<&weather::Override>) -> weather::Conditions {
        weather::conditions(self.seed, self.time, self.climate(content), over)
    }

    /// The run's climate: the shared one with its campaign's spans ([`Content::climate_for`]).
    pub(crate) fn climate<'c>(&self, content: &'c Content) -> &'c crate::content::Climate {
        content.climate_for(&self.scenario)
    }

    /// Stores the clear sky and the climate's weather of the moment ([`WorldState::heavens`]):
    /// called where the clock moves.
    pub(crate) fn refresh_heavens(&mut self, content: &Content) {
        let clear = Sky::clear(self.time, content.sky());
        let weather = self.weather(content, None);
        self.heavens = Heavens(Some((self.time, self.seed, clear, weather)));
    }

    /// What overrides the day's weather on level `id`: the level's own weather
    /// ([`Content::level_weather`], a castle's roof's), else the dev override or a spell's while
    /// it lasts.
    pub(crate) fn weather_over(&self, content: &Content, id: &str) -> Option<weather::Override> {
        match content.level_weather(id) {
            Some(w) => Some(weather::Override::always(w)),
            None => self.weather_override,
        }
    }

    pub(crate) fn current(&self) -> &LevelState {
        &self.levels[&self.current_level]
    }

    /// The record of the place the player is in (`docs/design/continuous-world.md` §3.2): on a
    /// dense level the level's own, on a chunked one the record of the player's chunk. It
    /// decides the ambient light and the sky of everything the player sees, and of creature
    /// sight with them.
    pub(crate) fn here(&self) -> &ChunkRecord {
        self.current().record_at(self.player().pos)
    }

    /// The racial table of `actor`'s body: the player's race when the run has a character, or
    /// in a form the form's (`world/health/form.rs`); `None` for anyone else, who goes by its
    /// body's creature type. What stays their own species' reads [`WorldState::species_of`].
    pub(crate) fn race_of<'c>(&self, content: &'c Content, actor: &Actor) -> Option<&'c RaceDef> {
        let player = self.character.is_some() && actor.kind == ActorKind::Player;
        match &actor.rare().underneath {
            Some(_) if player => content.species(crate::content::Species::Type(actor.creature)),
            _ => self.species_of(content, actor).filter(|_| player),
        }
    }

    /// What `actor` carries against what it can: the player by their race's
    /// size (and whether it ignores Burdened) when the run has a character, anyone else by its
    /// creature type's size; inside a special room that scales the limit (a heavy hall), by its
    /// percent. The one place the rules ask for a load.
    pub(crate) fn load(&self, content: &Content, actor: &Actor) -> Load {
        self.load_at(content, actor, actor.pos)
    }

    /// [`WorldState::load`] as it would be were `actor` at `pos` on its level (a step into a
    /// heavy hall).
    pub(crate) fn load_at(&self, content: &Content, actor: &Actor, pos: Pos) -> Load {
        let room = (self.levels.get(actor.level.as_str()))
            .map_or(100, |l| l.effects_at(content, pos).burden());
        burden::load(actor, self.race_of(content, actor), content, room)
    }

    /// The size of `actor`, an index into [`Content::sizes`]: the player's race's when the run
    /// has a character, else its creature type's.
    pub(crate) fn size_of(&self, content: &Content, actor: &Actor) -> usize {
        let race = self.race_of(content, actor);
        race.map_or(content.creature(actor.creature).size, |r| r.size)
    }

    fn current_mut(&mut self) -> &mut LevelState {
        self.levels
            .get_mut(&self.current_level)
            .expect("current level is instantiated")
    }

    /// Who stands on `p` of level `level`, if anyone: never an ally in the retinue, which stands
    /// in no one's way (`ally.rs`). Only the chunk that holds `p` is read (§6.1).
    fn actor_at(&self, level: &str, p: Pos) -> Option<&Actor> {
        (self.actors.at_cell(level, p)).find(|a| a.pos == p && !a.in_retinue())
    }

    fn check(&self) -> Result<(), WorldError> {
        let bad = |m: String| Err(WorldError::InconsistentState(m));
        if !self.levels.contains_key(&self.current_level) {
            return bad(format!("current level `{}` missing", self.current_level));
        }
        // A dead player stopped where they fell, whether or not they were ready to act.
        match self.actors.get(&self.player) {
            Some(p)
                if p.kind == ActorKind::Player
                    && p.level == self.current_level
                    && (p.energy >= 0 || self.death.is_some()) => {}
            _ => return bad("player actor missing, misplaced, or not ready to act".into()),
        }
        // Every actor of the run: the state's own check (§6.1).
        for actor in self.actors.values() {
            let Some(level) = self.levels.get(actor.level.as_str()) else {
                return bad(format!("actor {} is on missing level", actor.id));
            };
            if !level.terrain.in_bounds(actor.pos) || actor.id.0 >= self.next_actor_id {
                return bad(format!(
                    "actor {} is out of bounds or has a future id",
                    actor.id
                ));
            }
        }
        Ok(())
    }
}

/// A running game: state plus the content it refers to and the current perception.
#[derive(Clone, Debug)]
pub struct World {
    content: Arc<Content>,
    /// Boxed: the state (with its random stream) is large, and worlds are moved around whole.
    state: Box<WorldState>,
    /// Boxed: the snapshot is large and replaced wholesale every turn.
    perception: Box<Perception>,
    /// Cached light masks; derived, never saved.
    lights: LightCache,
    /// The generated terrain of a world's chunks loaded and recently evicted
    /// (`world/levels/chunk_cache.rs`); derived, never saved.
    chunk_cache: levels::chunk_cache::ChunkCache,
    /// The thread that makes a world's squares' terrain ahead (`world/levels/worker.rs`); not
    /// state, never saved.
    worker: levels::worker::Worker,
    /// The run's drainage of its campaign's overworld, what its surface's squares' streams are
    /// read from (`mapgen/local/fall.rs`): made once as the world is made or loaded (none for a
    /// campaign with no overworld), and shared with the worker; derived, never saved.
    fall: Option<Arc<crate::mapgen::Fall>>,
    /// The chunked level whose every chunk's ice was last brought up to the clock, and the
    /// ice's tick then (`world/levels/ice.rs`, [`World::update_ice`]); not state, never saved.
    ice_ticked: Option<(String, u64)>,
    /// The level whose plants were last shown in their phases, and the phases then
    /// (`world/levels/leaves.rs`, [`World::update_leaves`]); not state, never saved.
    leaves_shown: Option<(String, [crate::leaves::Phase; crate::leaves::PROTOTYPES])>,
    /// The ten prototypes' leaves of a game hour, and the hour: worked out once an hour
    /// (`world/levels/leaves.rs`, [`World::leaves_now`]); not state, never saved.
    leaf_hour: Option<(u64, crate::leaves::Seen)>,
    /// The ice a square's water gets as it is made or loaded, worked out so far
    /// (`world/levels/ice_curve.rs`); not state, never saved.
    ice_curves: levels::ice_curve::IceCurves,
    /// The unidentified scrolls' labels of the run; derived from the seed, never saved.
    labels: Labels,
    /// Messages logged since this world was created or loaded (not saved): resting stops when it
    /// changes.
    said: u64,
    /// Whether a long action is under way ([`World::keep_at`]; not saved): the notes logged
    /// meanwhile are [`crate::lang::Entry::passing`].
    working: bool,
    /// Creatures that died during the current action, as they were (not saved): what they did
    /// that turn is said when it is perceived.
    fallen: Vec<Actor>,
    /// How many times an actor has frozen since this world was made or loaded (not saved;
    /// `World::freeze_chunk`, `World::stepped_in`): a turn asks whether a scheduled creature froze
    /// only once this has moved since the turn began (`schedule.rs`).
    freezes: u64,
    /// What the player's kills earned them during the current action (not saved): said after
    /// the attack's own messages.
    news: Vec<Msg>,
    /// Notes the current action earned (not saved): said after its own messages and the news,
    /// as notes that do not stop a rest (an alignment band crossed, `alignment.rs`).
    notes: Vec<Msg>,
    /// While the player strikes a free blow in another's turn (not saved): what is said
    /// meanwhile, to join the news (`free_blow.rs`).
    held: Option<Vec<Msg>>,
    /// The sleeper the player's attack now under way found asleep (not saved; `surprise.rs`):
    /// its waking is said after the attack's own line ("You hit the sleeping goblin.").
    sleeper_struck: Option<ActorId>,
    /// The attackers the player noticed by being struck since they last perceived (not saved;
    /// `notice.rs`): their blows are told as by something unseen ("Something hits you.").
    /// Cleared as the player perceives.
    struck_unnoticed: Vec<ActorId>,
    /// The hostiles the player's look failed to notice this turn, and the turn (not saved;
    /// `notice.rs`): a second perception in the same turn (an action that takes no time) makes
    /// no second check for them.
    player_missed: (u64, Vec<ActorId>),
    /// The (watcher, hider) pairs whose noticing check the current creature action has failed
    /// (not saved; `notice.rs`): a second look in the same action (an ally's or a familiar's
    /// several, `ally.rs`, `familiar.rs`) makes no second check. Cleared as each creature acts.
    missed_looks: Vec<(ActorId, ActorId)>,
    /// Whether the missile that just reached someone was caught (not saved; Diamond soul,
    /// `ascetic.rs`): its flight ends there, and it falls.
    caught: bool,
    /// The creature a spell with `crystal` is striking now (not saved; Soulglass, `crystal.rs`):
    /// if it dies of the blow it leaves crystals, not a corpse.
    glassing: Option<ActorId>,
    /// The thrust-through under way (not saved; Gār's, `thrust.rs`): its percent of the blow's
    /// damage, taken by the next `World::resolve`.
    thrusting: Option<u8>,
    /// The multi-attack under way (not saved; `ambush.rs`): its attacker and target, and
    /// whether its first blow found the target unaware (`None` before it is struck).
    sequence: Option<(ActorId, ActorId, Option<bool>)>,
    /// Every attack that rolled to hit, as (attacker, target, sneak attack) (tests only;
    /// `fight.rs::resolve`).
    #[cfg(test)]
    pub(crate) sneak_log: Vec<(ActorId, ActorId, bool)>,
    /// Traps sprung since this world was created or loaded (not saved): a rest perceives every
    /// turn in which one went off (a teleport moves someone farther than a step).
    sprung: u64,
    /// Who rigged the trap going off now, if the player did (not saved; `trap.rs`, `rig.rs`):
    /// its blows are theirs.
    rigger: Option<ActorId>,
    /// Creatures that came to the player's level since this world was created or loaded (not
    /// saved): a rest perceives every turn in which one came (`spawn.rs`).
    spawned: u64,
    /// Terrain changes made on any level since this world was created or loaded (not saved;
    /// [`World::set_terrain`]): a rest keeps the player's line of sight while it is unchanged.
    reshaped: u64,
    /// Hidden features the player found since this world was created or loaded (not saved):
    /// searching for a while stops when one is found (`search.rs`).
    found: u64,
    /// Lines muttered during the current turn (not saved): said when perception runs, if the
    /// player heard them.
    mutters: Vec<people::talk::Mutter>,
    /// Whether the player is resting ([`World::rest`]; not saved: a rest is one action): they
    /// heal faster.
    resting: bool,
    /// Whether the player is waiting, which is searching (#1326; not saved): sounds heard then
    /// train Listen.
    waiting: bool,
    /// Whether the player's step this turn was a Swim check already (not saved; `swim.rs`): the
    /// turn asks no second.
    stroked: bool,
    /// The intensity of what the player's action did (`health/hunger.rs`, [`World::exert`]; not
    /// saved): 0 for none, burned as its turn runs ([`World::burn_exertion`]).
    exertion: u16,
    /// Whether the player is running ([`World::run_step`]; not saved): a run seen through to
    /// its end trains no Willpower (`keep_at`).
    running: bool,
    /// The run under way between its steps ([`World::start`], `world/turn/stepwise.rs`; not
    /// saved).
    pending: Option<Box<RunPending>>,
    /// The game time of the last perception (not saved: a loaded world has just perceived its
    /// moment): the birthday's note looks for the dawn between it and now.
    perceived_at: GameTime,
    /// Where the player stood at the last perception (`feature.rs`; not saved): arriving
    /// elsewhere names a feature of the ground there.
    stood_on: fixtures::feature::StoodOn,
    /// Whose action is under way (not saved): the player's outside the turn's schedule, a
    /// creature's during its turn, nobody's while time passes (`schedule.rs`).
    acting: Option<ActorId>,
    /// Statuses with `per_action` given to an actor during its own action (not saved): that
    /// action does not ease them (`weapon_ability.rs`).
    fresh: Vec<(ActorId, StatusId)>,
    /// The price of the turns the player sleeps on through this turn (not saved; `den.rs`
    /// `World::doze`): 0 when they do not; a blow before they are ready gives back what is left.
    dozing: i64,
    /// Spell reflection's counts a turn and the reflector chosen (not saved; `reflect.rs`).
    reflection: combat::reflect::Reflections,
    /// The player's weapon active under way (not saved): what its attack does beyond a plain
    /// one, read where that is resolved (`weapon_active.rs`).
    technique: combat::weapon_active::Technique,
    /// The turn of the player's last lurk blow (not saved; Lurk, `classes/thief.rs`): one a turn.
    lurk_turn: Option<u64>,
    /// What the action under way did toward a unique's momentum (not saved: `gather.rs`).
    footwork: combat::gather::Underway,
    /// The trample chain of the player's attack under way (not saved: `trample.rs`).
    chain: combat::trample::Chain,
    /// What an overworld encounter has under way within the action (not saved:
    /// `encounter.rs`).
    encounter: levels::encounter::Underway,
}

/// How much time an action took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spent {
    /// Refused or failed: nothing changed but the message log.
    Nothing,
    /// Changed state without game time passing; perception must be recomputed.
    NoTime,
    /// A turn: the player's action costs this energy price; the others act until the player may
    /// act again (the clock advances), then perception is recomputed.
    Turn(i64),
    /// A rest until this moment (see [`World::rest`]).
    Rest(GameTime, Rest),
    /// Running in this direction (see [`World::begin_run`], `world/turn/run.rs`).
    Run(Dir),
    /// Running to the nearest known stairs going this way (`world/turn/run_stairs.rs`).
    RunToStairs(StairsDir),
    /// A meal (see [`World::dine`]).
    Meal(health::eat::Dish),
    /// Smoking a pipe until this moment (see [`World::smoke`]).
    Smoke(GameTime),
    /// Digging into the wall at this cell (see [`World::dig`]).
    Dig(Pos),
    /// Searching for up to this many turns (see [`World::search`]).
    Search(u8),
    /// Studying a spell from a scroll (see [`World::study`]).
    Study(magic::learn::Lesson),
    /// Writing a scroll of a spell (see [`World::scribe`]).
    Scribe(magic::scribe::Writing),
    /// Praying at an old altar (see [`World::pray`]).
    Pray(fixtures::pray::Prayer),
    /// Drinking at a healing spring (see [`World::drink`]).
    Drink(fixtures::drink::Draught),
    /// Foraging in the wild for this many seconds (see [`World::forage`]).
    Forage(u32),
    /// Gathering herbs from the glowing fungus beside the player (see [`World::gather`]).
    Gather(skills::gather::Gathering),
    /// Long work: deciphering, a craft, salvage, a rig (see [`World::work`]).
    Work(crafting::work::Work),
    /// Taming a beast beside the player (see [`World::tame`]).
    Tame(allies::tame::Taming),
    /// Dev: the clock jumps ahead; nobody acts, then perception is recomputed.
    Skip(Duration),
}

impl World {
    /// Starts a new run of `scenario` with the scenario's own character. `seed` defaults to the
    /// scenario's seed.
    pub fn new(
        content: Arc<Content>,
        scenario: &str,
        seed: Option<u64>,
    ) -> Result<Self, WorldError> {
        Self::with_character(content, scenario, seed, None)
    }

    /// Starts a new run of `scenario` as `character`; without
    /// one, as the scenario's character, or if it names none, with the eyes and stats it gives.
    /// `seed` defaults to the scenario's seed. The character's name is the run's default
    /// ([`character::default_name`](crate::character::default_name)).
    pub fn with_character(
        content: Arc<Content>,
        scenario: &str,
        seed: Option<u64>,
        character: Option<&CharacterSpec>,
    ) -> Result<Self, WorldError> {
        Self::with_character_named(content, scenario, seed, character, None)
    }

    /// [`World::with_character`], the character named `name` (checked by
    /// [`character::check_name`](crate::character::check_name)); `None` gives the run's default
    /// name. A run without a character has no name either.
    pub fn with_character_named(
        content: Arc<Content>,
        scenario: &str,
        seed: Option<u64>,
        character: Option<&CharacterSpec>,
        name: Option<&str>,
    ) -> Result<Self, WorldError> {
        Self::start_run(content, scenario, seed, character, name, false)
    }

    /// [`World::with_character_named`]; with `kit`, the character starts with their starting
    /// kit and the scenario's `carry` on top, as a run whose
    /// character the player chose does (New run, `--character`, `--name`). Without it, with the
    /// scenario's pack alone, as a dev launch on the scenario's own character does (tests,
    /// golden walks, `--scenario` alone). A run without a character has no kit. A run with the
    /// kit also takes the character's creation picks (`world/character/creation.rs`): the talents `character`
    /// names, else the Random picks, recorded in the character.
    pub fn start_run(
        content: Arc<Content>,
        scenario: &str,
        seed: Option<u64>,
        character: Option<&CharacterSpec>,
        name: Option<&str>,
        kit: bool,
    ) -> Result<Self, WorldError> {
        // The scenario's own character's named picks (`character = { .., talents = [..] }`): for
        // a run as that character (none given, or the same race and class naming no
        // picks of its own, as a replay records it).
        let own = (content.scenario(scenario))
            .filter(|s| match (character, &s.character) {
                (None, _) => true,
                (Some(c), Some(theirs)) => c.talents.is_empty() && *c == *theirs,
                (Some(_), None) => false,
            })
            .map(|s| s.character_talents.clone())
            .unwrap_or_default();
        let mut world = Self::begin(content, scenario, seed, character, name, kit)?;
        if !world.started_with_kit() && !own.is_empty() {
            world.take_scenario_picks(&own)?;
            // Stamina full again by what the picks made of it (a Toughness gift, Deep lungs).
            world.hold_everyones_pool();
            *world.perception = world.computed_perception();
        }
        if world.started_with_kit() {
            world.take_creation(&own)?;
            world.tell_background();
            world.player_mut().mana = world.state.player().max_mana();
            world.hold_everyones_pool();
            *world.perception = world.computed_perception();
            world
                .perception
                .remember_in(&mut world.state, &world.content);
        }
        Ok(world)
    }

    /// [`World::start_run`] with the creation picks still due (`world/character/creation.rs`).
    fn begin(
        content: Arc<Content>,
        scenario: &str,
        seed: Option<u64>,
        character: Option<&CharacterSpec>,
        name: Option<&str>,
        kit: bool,
    ) -> Result<Self, WorldError> {
        let def = content
            .scenario(scenario)
            .ok_or_else(|| WorldError::UnknownScenario(scenario.to_string()))?;
        let seed = seed.unwrap_or(def.seed);
        // The player's hit points beyond their Toughness (and mana beyond their mental stats):
        // what their race and class give, or without a character what the scenario gives.
        // Without a character the player is trained in nothing, has no weapon skills, and
        // starts Neutral.
        let chosen = character.or(def.character.as_ref());
        let start = match chosen {
            Some(spec) => {
                let mut s =
                    (spec.start(&content, seed, def.start)).map_err(WorldError::Character)?;
                s.character.name = match name {
                    Some(name) => crate::character::check_name(name)
                        .map_err(WorldError::Character)?
                        .to_string(),
                    None => crate::character::default_name(&content, def, seed, spec),
                };
                Some(s)
            }
            None => None,
        };
        // The character's kit, if they start with it, then the scenario's pack on top.
        let kit = start.as_ref().filter(|_| kit).map(|s| &s.kit);
        let mut pack = crate::kit::starting_pack(&content, def, kit);
        // A wand of the scenario's own pack draws its rung (a kit's has one already).
        let mut rng = crate::rng::Rng::objects(seed, "pack");
        for stack in &mut pack.items {
            stack.draw_wand_rung(&content, &mut rng);
        }
        let with_kit = kit.is_some();
        // Everything a character sets out with is known by type, the kit's and the scenario's
        // own pack alike. A run without a character (a test's
        // hall) knows nothing: its pack is as found.
        let known_scrolls: BTreeSet<ObjectId> = match start {
            Some(_) => crate::kit::known_types(&content, &pack.items).collect(),
            None => BTreeSet::new(),
        };
        let (stats, vision, (hp_base, mana_base), skills, character, weapon_skills, alignment) =
            match start {
                Some(s) => {
                    let character = Some(s.character);
                    (
                        s.stats,
                        s.vision,
                        (s.hp, s.mana),
                        s.skills,
                        character,
                        s.weapon_skills,
                        s.alignment,
                    )
                }
                None => (
                    def.player_stats,
                    def.vision().to_string(),
                    (i32::from(def.hp), i32::from(def.mana)),
                    Skills::default(),
                    None,
                    WeaponSkills::default(),
                    Score::ZERO,
                ),
            };
        let campaign = def.campaign.clone().unwrap_or_default();
        // A run that starts on a Pit's floor (a dev scenario) climbs out to its campaign's start.
        let pit_from = levels::pit::start_from(&content, &campaign, &def.start_level);
        // A run on the surface (the `walk` dev scenario) makes it as it arrives, below.
        let on_surface = def.start_level == crate::content::SURFACE;
        let start = match on_surface {
            true => None,
            false => Some(level_template(
                &content,
                (
                    &campaign,
                    levels::endless::floor_seed(&content, seed, &def.start_level, 0),
                ),
                &def.start_level,
                (pit_from.as_deref(), &Default::default()),
            )?),
        };
        let start_id = def.start_level.clone();
        let player_pos = match &start {
            Some(start) => {
                (start.player_start).ok_or_else(|| WorldError::NoPlayerStart(start.id.clone()))?
            }
            None => Pos::new(0, 0),
        };
        let player_creature = content
            .ids()
            .player
            .expect("content validation guarantees a player creature");

        let mut state = WorldState {
            scenario: def.id.clone(),
            campaign,
            seed,
            draws: Draws::default(),
            training: Rng::training(seed),
            levels_rng: None,
            ruin_rng: None,
            next_stat_check: None,
            turn: 0,
            time: def.start,
            current_level: start_id.clone(),
            levels: BTreeMap::new(),
            actors: Actors::default(),
            player: ActorId(0),
            next_actor_id: 1,
            messages: MessageLog::default(),
            vision,
            vision_dev: false,
            character,
            kit: with_kit,
            overworld_step: None,
            walk_left: None,
            listening: None,
            heavens: Heavens::default(),
            encounters: None,
            encounter: None,
            parting: None,
            endless: Default::default(),
            pits: BTreeMap::new(),
            parties: Vec::new(),
            wares: BTreeMap::new(),
            uniques_offered: BTreeSet::new(),
            uniques_dropped: BTreeSet::new(),
            unseen_steps: 0,
            gifts_received: BTreeSet::new(),
            stipend: classes::stipend::Stipend::default(),
            fund: classes::invest::Fund::default(),
            patron: crafting::patron::Patron::default(),
            recent_sounds: Vec::new(),
            blood_band: None,
            dummy_told: None,
            weather_override: None,
            death: None,
            ending: None,
            experience: 0,
            progress: Progress::default(),
            quests: Quests::default(),
            revealed: BTreeSet::new(),
            seals_struck: BTreeSet::new(),
            known_scrolls,
            graveyard: Graveyard::default(),
            lost: Vec::new(),
            marks: Vec::new(),
        };
        let mut player = Actor {
            id: ActorId(0),
            key: ActorKey::PLAYER,
            kind: ActorKind::Player,
            level: Ident::new(&start_id),
            pos: player_pos,
            patrol: None,
            energy: 0,
            heard: Vec::new(),
            mind: Mind::default(),
            noticed: Default::default(),
            waited: false,
            hp: 0,
            regen: 0,
            mana: 0,
            mana_regen: 0,
            weapon_skills,
            // The scenario's spells, known from the start (a test world's fixture).
            spells: (def.spells.iter())
                .map(|&s| (s, crate::skills::Trained::at(magic::spell_value::LEARNED)))
                .collect(),
            stance: CombatStance::Neutral,
            frozen_at: None,
            rare: crate::world::Rare {
                resources: Default::default(),
                diseases: Default::default(),
                drained: Default::default(),
                faction_override: None,
                summoner: None,
                split_from: None,
                risen: None,
                alignment: content.alignment().map(|_| alignment),
                alignment_override: None,
                // Everyone starts faithless (#2810): a faith is taken up at an altar (`faith/convert.rs`),
                // or is the class's own, professed below.
                faith: None,
                npc: None,
                talk: Talk::default(),
                home: None,
                rage_sleeps: None,
                tallies: Default::default(),
                planted: None,
                gathered: None,
                truce: None,
                shield: None,
                streak: None,
                free_blows: FreeBlows::default(),
                boons: Vec::new(),
                stat_marks: Default::default(),
                inputs: Locked::new(RareInputs {
                    satiation: content.hunger().map(|h| Satiation::new(h.start)),
                    ..RareInputs::NONE
                }),
            }
            .boxed(),
            inputs: Locked::new(Inputs {
                creature: player_creature,
                inventory: Inventory::new(pack.items, pack.equipment, &content),
                stats,
                hp_base,
                mana_base,
                skills,
                effects: Default::default(),
                grade: 0,
            }),
            derived: Default::default(),
        };
        player.rederive(&content);
        let slotted = player.slotted(&content);
        character::stars::grant(
            &content,
            state.character.as_ref(),
            &[],
            &Default::default(),
            (slotted, &mut player.edit(&content).rare().talents),
        );
        // The class abilities of level 1.
        // A lineage's template is given after this (below), so the race chosen is the one its
        // raced rows read (a half-elf's, #3113).
        let race = chosen.map_or("", |s| s.race.as_str());
        let given =
            classes::class::grant(&content, (state.character.as_ref(), race), &mut player, 1);
        player.hp = player.max_hp();
        player.mana = player.max_mana();
        (player.edit(&content).inventory).change_each(&content, |_, s| {
            crate::rot::made_at([s], &content, def.start)
        });
        state.actors.insert(ActorId(0), player);
        if let (Some(from), Some((s, _))) = (pit_from, levels::pit::pit_of(&content, &start_id)) {
            state.pits.insert(s, levels::pit::Pit::new(from));
        }
        match &start {
            Some(start) => instantiate_level(&mut state, &content, start),
            None => {
                let surface = levels::surface::surface(&content, (&state.campaign, def.start))
                    .ok_or_else(|| WorldError::UnknownLevel(start_id.clone()))?;
                state.insert_level(surface);
            }
        }
        drop(start); // It may borrow `content`, which `assemble` takes.
        let name = crate::lang::Arg::from(crate::content::place_word::scenario(&def.id));
        let welcome = Msg::new(crate::msg::world::WELCOME).role("place", name);
        state.messages.push(0, welcome);
        if def.arrival.is_some() {
            let line = crate::content::data_line::scenario_arrival(&def.id);
            state
                .messages
                .push(0, crate::content::data_line::said(line));
        }
        if let Some(text) = fixtures::rooms::pervade_line(&state, &content) {
            state.messages.push(0, text);
        }
        for text in fixtures::treasury::arrive_lines(&state, &content) {
            state.messages.push(0, text);
        }
        if let Some(text) = enter_room(&mut state, &content) {
            state.messages.push(0, text);
        }
        for text in fixtures::feature::feature_lines(&state, &content, None) {
            state.messages.push(0, text);
        }
        // A lineage's template (the half-elf's), held from birth (`character/template.rs`).
        let lineage = chosen.and_then(|s| content.race(&s.race)?.lineage.clone());
        let place = def.start_place.clone();
        let mut world = Self::assemble(content, state);
        if on_surface {
            world.arrive_on_surface(place.as_deref())?;
        }
        if let Some(lineage) = lineage {
            world.be_born_of(&lineage.template);
        }
        // The class's starting faith (the berserker's Howl; the stages design §3.4): professed
        // at piety 0, with the gifts of its standing, as unannounced as the class's own level 1.
        let faith = (world.state.character.as_ref())
            .and_then(|c| world.content.class(&c.spec.class)?.faith);
        if let Some(faith) = faith {
            let said = world.notes.len();
            world.profess(faith);
            world.give_gifts(faith, world.standing(faith));
            world.notes.truncate(said);
        }
        // What the class's level-1 talents hand down (the aristocrat's Family wealth: its gold
        // and gems, on top of the kit), as a creation pick's would be (`heirloom.rs`).
        let content = world.content.clone();
        let handed: Vec<_> = (given.iter())
            .flat_map(|&id| content.talents().get(id).effects.iter().cloned())
            .filter(TalentEffect::is_handed_down)
            .collect();
        world.hand_down(handed.into_iter());
        // Animal companion's beast (`companion.rs`), before the story knows it.
        world.bring_companion();
        // Music's songs bring the pools they are paid in (Inspire's inspiration).
        world.hold_song_pools();
        // Every character holds stamina (the `everyone` pool) from creation; creatures never do.
        world.hold_everyones_pool();
        world.settle_in();
        // The player's first look (`notice.rs`): who is in view when they arrive, and what its
        // snapshot shows remembered (one it noticed lights more, `perception/lighting.rs`), as a
        // load of this state remembers it.
        world.look_round();
        world
            .perception
            .remember_in(&mut world.state, &world.content);
        if let Some(text) = world.birthday_welcome() {
            world.state.messages.push(0, text);
        }
        if with_kit {
            world.open_creation();
        }
        Ok(world)
    }

    /// Restores a world from saved state. The player's sign's gifts are granted afresh
    /// (`world/character/stars.rs`), as the content now has them.
    pub fn from_state(content: Arc<Content>, mut state: WorldState) -> Result<Self, WorldError> {
        state.check()?;
        let Some(scenario) = content.scenario(&state.scenario) else {
            return Err(WorldError::UnknownScenario(state.scenario.clone()));
        };
        let campaign = scenario.campaign.as_deref().unwrap_or_default();
        if state.campaign.is_empty() {
            state.campaign = campaign.to_string();
        } else if state.campaign != campaign {
            return Err(WorldError::InconsistentState(format!(
                "campaign `{}` is not scenario `{}`'s",
                state.campaign, state.scenario
            )));
        }
        if content.vision(&state.vision).is_none() {
            return Err(WorldError::InconsistentState(format!(
                "unknown vision profile `{}`",
                state.vision
            )));
        }
        if let Some(character) = &state.character {
            character
                .check(&content)
                .map_err(|m| WorldError::InconsistentState(format!("character: {m}")))?;
        }
        let epilogue = (state.ending.as_ref()).and_then(|e| {
            crate::background::unknown_epilogue_line(&content, &state.campaign, &e.told)
        });
        if let Some(line) = (state.character.as_ref())
            .and_then(|c| crate::background::unknown_line(&content, &state.campaign, c))
            .or(epilogue)
        {
            return Err(WorldError::InconsistentState(format!(
                "story line `{line}` is not in this content"
            )));
        }
        // Every actor of the run, checked against the content (§6.1).
        if let Some((actor, id)) = (state.actors.values())
            .find_map(|a| a.rare().talents.unknown_to(&content).map(|id| (a.id, id)))
        {
            return Err(WorldError::InconsistentState(format!(
                "actor {actor} holds talent `{id}`, which this content does not have"
            )));
        }
        if let Some(id) = state.quests.unknown_to(&content) {
            return Err(WorldError::InconsistentState(format!(
                "the quests know `{id}`, which this content does not have"
            )));
        }
        if let Some(id) = (state.revealed.iter())
            .find(|id| content.hidden_location(&state.campaign, id).is_none())
        {
            return Err(WorldError::InconsistentState(format!(
                "hidden location `{id}` was revealed, which this content does not have"
            )));
        }
        if let Some(level) = state.levels.values().find(|l| !l.ids_valid_for(&content)) {
            return Err(WorldError::InconsistentState(format!(
                "level `{}` uses terrain, lights, or objects this content does not have",
                level.record.id
            )));
        }
        let creatures = content.creature_defs().len();
        let skills = content.skills().len();
        if let Some(actor) = state.actors.values().find(|a| {
            usize::from(a.creature.0) >= creatures
                || !a.inventory.iter().all(|s| s.is_valid_for(&content))
                || !a.equipment().is_valid_for(&a.inventory, &content)
                || a.skills.iter().any(|(id, _)| usize::from(id.0) >= skills)
                || !a.weapon_skills.is_valid_for(content.weapon_skills())
        }) {
            return Err(WorldError::InconsistentState(format!(
                "actor {} is a creature, carries objects, wears them in slots, or knows skills or \
                 weapon skills this content does not have",
                actor.id
            )));
        }
        if let Some(actor) = state
            .actors
            .values()
            .find(|a| !a.effects.is_valid_for(&content, &a.talent_mods(&content)))
        {
            return Err(WorldError::InconsistentState(format!(
                "actor {} suffers status effects this content does not have",
                actor.id
            )));
        }
        // Diseased exactly while a disease shows; stat damage no score could carry is refused.
        let diseased = |a: &Actor| content.disease_status().is_some_and(|s| a.effects.has(s));
        if let Some(actor) = state.actors.values().find(|a| {
            !a.rare().diseases.is_valid_for(&content)
                || diseased(a) != a.rare().diseases.shows()
                || !a.rare().damage.is_valid_for(&a.stats)
        }) {
            return Err(WorldError::InconsistentState(format!(
                "actor {} carries diseases or stat damage this content does not allow",
                actor.id
            )));
        }
        // What is derived and never saved, made afresh from what was read back, once it is
        // known to fit the content: each level's room index and what is derived of each actor
        // (`World::assemble` makes the actors' again, once the player's gifts are granted).
        for level in state.levels.values_mut() {
            level.index_rooms();
        }
        for actor in state.actors.values_mut() {
            actor.rebuild(&content);
        }
        // A named character is one actor a run, so no quest picks between two (#3254); an
        // encounter's voice is many actors'.
        if let Some((npc, ids)) = (state.actors.voices()).find(|(npc, _)| !content.is_voice(npc)) {
            let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
            return Err(WorldError::InconsistentState(format!(
                "npc `{npc}` is actors {}: a named character is one actor",
                ids.join(", ")
            )));
        }
        // What the class gives up to the player's level, if its table grew since; a birth sign's
        // gifts first.
        if let Some(player) = state.actors.get_mut(&state.player) {
            let boons = std::mem::take(&mut player.rare_mut().boons);
            let slotted = player.slotted(&content);
            character::stars::grant(
                &content,
                state.character.as_ref(),
                &boons,
                &state.progress.stripped,
                (slotted, &mut player.edit(&content).rare().talents),
            );
            player.rare_mut().boons = boons;
        }
        let mut world = Self::assemble(content, state);
        world.grant_class(world.player_level(), false);
        // The save was made after this turn's look: whom it missed stays missed (`notice.rs`).
        world.player_missed_as_saved();
        Ok(world)
    }

    fn assemble(content: Arc<Content>, mut state: WorldState) -> Self {
        // What is derived of each actor is made once, as it is loaded: what it wears summed and
        // weighed (`inventory.rs`), its talents summed, its numbers (`actor_derived.rs`).
        for actor in state.actors.values_mut() {
            actor.rebuild(&content);
        }
        character::stat_training::schedule(&mut state, &content);
        // What the quests protect, never saved (`Quests::protected`).
        state.quests.campaign = state.campaign.clone();
        state.quests.rebuild(&content);
        state.refresh_heavens(&content);
        // A world-sized level's actors are indexed by chunk too (`actors.rs`).
        let chunked: Vec<String> = (state.levels.iter())
            .filter(|(_, level)| level.terrain.dense().is_none())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &chunked {
            state.actors.chunk_level(id);
        }
        let mut lights = LightCache::default();
        // The snow cover of the moment, for the first look (`world/levels/snow.rs`).
        let mut ice_curves = levels::ice_curve::IceCurves::default();
        levels::snow::bring_cover(&mut ice_curves, &state, &content);
        // The plants in their phases of the year, for the first look (`world/levels/leaves.rs`).
        let (leaf_hour, leaves_shown) =
            levels::leaves::bring(&mut ice_curves, &mut state, &content);
        let cover = ice_curves.cover().unwrap_or(crate::snow::Cover::NONE);
        let sky = state.current().record.kind.is_sky_exposed();
        let leaves = leaf_hour.map(|(_, s)| s).filter(|_| sky);
        let perception = Box::new(Perception::compute(
            &state,
            &content,
            &mut lights,
            &cover,
            leaves,
        ));
        perception.remember_in(&mut state, &content);
        let time = state.time;
        let player = state.player;
        let stood_on = fixtures::feature::standing(&state);
        let labels = Labels::draw(&content, state.seed);
        let fall =
            crate::mapgen::Fall::of_world(&content, &state.campaign, state.seed).map(Arc::new);
        Self {
            content,
            state: Box::new(state),
            perception,
            lights,
            chunk_cache: Default::default(),
            worker: Default::default(),
            fall,
            ice_ticked: None,
            leaves_shown,
            leaf_hour,
            ice_curves,
            labels,
            said: 0,
            working: false,
            fallen: Vec::new(),
            freezes: 0,
            news: Vec::new(),
            notes: Vec::new(),
            held: None,
            sleeper_struck: None,
            struck_unnoticed: Vec::new(),
            player_missed: (0, Vec::new()),
            missed_looks: Vec::new(),
            caught: false,
            glassing: None,
            thrusting: None,
            sequence: None,
            #[cfg(test)]
            sneak_log: Vec::new(),
            sprung: 0,
            rigger: None,
            spawned: 0,
            reshaped: 0,
            found: 0,
            mutters: Vec::new(),
            resting: false,
            waiting: false,
            stroked: false,
            exertion: 0,
            running: false,
            pending: None,
            perceived_at: time,
            stood_on,
            acting: Some(player),
            fresh: Vec::new(),
            dozing: 0,
            reflection: Default::default(),
            technique: combat::weapon_active::Technique::default(),
            lurk_turn: None,
            footwork: combat::gather::Underway::default(),
            chain: combat::trample::Chain::default(),
            encounter: Default::default(),
        }
    }

    pub fn content(&self) -> &Arc<Content> {
        &self.content
    }

    /// The campaign the run is of.
    pub fn campaign(&self) -> &str {
        &self.state.campaign
    }

    /// The content fingerprint a save of the run carries: its campaign's
    /// ([`Content::fingerprint_for`]).
    pub fn fingerprint(&self) -> u64 {
        self.content.fingerprint_for(&self.state.campaign)
    }

    /// The state, to rig (`test_support::rig`).
    #[cfg(test)]
    pub(crate) fn state_mut(&mut self) -> &mut WorldState {
        &mut self.state
    }

    /// Sets the run's seed, and remakes the drainage made from it ([`World::fall`]'s field): how
    /// a test rigs a run (`test_support::rig`), never by the seed alone, which would leave the
    /// surface's squares read from the old seed's streams.
    #[cfg(test)]
    pub(crate) fn reseed(&mut self, seed: u64) {
        self.state.seed = seed;
        self.fall =
            crate::mapgen::Fall::of_world(&self.content, &self.state.campaign, seed).map(Arc::new);
    }

    pub fn state(&self) -> &WorldState {
        &self.state
    }

    pub fn scenario(&self) -> &str {
        &self.state.scenario
    }

    pub fn seed(&self) -> u64 {
        self.state.seed
    }

    /// The player's quests and the kills they count. For dev tools; the
    /// player's quest log reads [`PerceptionView::quests`].
    pub fn quests(&self) -> &Quests {
        &self.state.quests
    }

    /// The player's character, if the run has one.
    pub fn character(&self) -> Option<&Character> {
        self.state.character.as_ref()
    }

    /// Whether the run started with the character's starting kit ([`World::start_run`]).
    pub fn started_with_kit(&self) -> bool {
        self.state.kit
    }

    pub fn turn(&self) -> u64 {
        self.state.turn
    }

    /// The game clock. Month names are in [`Content::calendar`].
    pub fn time(&self) -> GameTime {
        self.state.time
    }

    pub fn player_id(&self) -> ActorId {
        self.state.player
    }

    pub fn player_pos(&self) -> Pos {
        self.state.player().pos
    }

    /// How actors `a` and `b` stand toward each other: the stance of their factions: their types'
    /// unless a level placed them elsewhere; [`Stance::Neutral`] if either is unknown, or if they
    /// are a Beast-friend and an animal they befriended ([`allies::beast_friend::befriended`]).
    pub fn stance(&self, a: ActorId, b: ActorId) -> Stance {
        match (self.state.actors.get(&a), self.state.actors.get(&b)) {
            (Some(a), Some(b)) => stance_between(&self.state, &self.content, a, b),
            _ => Stance::Neutral,
        }
    }

    /// The message log as core keeps it: entries, which the app renders in the player's language.
    pub fn log(&self) -> &MessageLog {
        &self.state.messages
    }

    /// The message log rendered in English, keys left written: what tests and dev tools read.
    pub fn messages(&self) -> Vec<Message> {
        (self.state.messages.iter())
            .map(|entry| Message::english(&self.content, entry))
            .collect()
    }

    /// What the player perceives right now. Rendering and dumps must go through this.
    pub fn perception(&self) -> PerceptionView<'_> {
        PerceptionView {
            content: &self.content,
            level: self.state.current(),
            below: (self.state.current().below.as_deref()).and_then(|id| self.state.levels.get(id)),
            player: self.state.player(),
            character: self.state.character.as_ref(),
            campaign: &self.state.campaign,
            time: self.state.time,
            turn: self.state.turn,
            death: self.state.death.as_ref(),
            ending: self.state.ending.as_ref(),
            departure: (!self.run_over())
                .then(|| self.ending_here().first().copied())
                .flatten(),
            experience: self.state.experience,
            progress: &self.state.progress,
            quests: &self.state.quests,
            patron: &self.state.patron,
            messages: &self.state.messages,
            lore: self.lore(),
            snapshot: &self.perception,
            encounter: self.state.encounter.as_ref(),
            parting: self.state.parting.as_ref(),
            seed: self.state.seed,
        }
    }

    /// What the player knows of scroll types ([`crate::scroll_label`]): how they name what they
    /// see.
    pub fn lore(&self) -> Lore<'_> {
        Lore {
            content: &self.content,
            labels: &self.labels,
            known: &self.state.known_scrolls,
        }
    }

    /// Replaces the run's labels ([`crate::scroll_label`]) with `labels`, until the world is
    /// loaded again (labels are never saved): the screen snapshots' way to pin what unknown
    /// types are called, so a type added elsewhere renames nothing they show (#3177,
    /// `crates/ascmearc/src/ui/screen_snapshots/labels.rs`). Never an action of the rules.
    #[doc(hidden)]
    pub fn pin_labels(&mut self, labels: BTreeMap<ObjectId, String>) {
        self.labels = Labels::pinned(labels);
    }

    /// The weight of actor `id`, on any level: its creature's base weight plus everything it
    /// carries (tests; the player is shown only their own,
    /// [`PerceptionView::own_weight`]).
    #[cfg(test)]
    pub fn actor_weight(&self, id: ActorId) -> Option<crate::object::Weight> {
        self.state.actors.get(&id).map(|a| a.weight(&self.content))
    }

    /// What actor `id`, on any level, carries against what it can. For the
    /// rules and dev tools; the player is shown only their own ([`PerceptionView::own_load`]).
    pub fn actor_load(&self, id: ActorId) -> Option<Load> {
        (self.state.actors.get(&id)).map(|a| self.state.load(&self.content, a))
    }

    /// What actor `id` carries against what it can.
    fn load_of(&self, id: ActorId) -> Load {
        self.state.load(&self.content, &self.state.actors[&id])
    }

    /// Ground truth for the current level, **for developer tools only** (reveal mode, debug
    /// dumps). Gameplay presentation must use [`World::perception`].
    pub fn ground_truth(&self) -> (&LevelState, impl Iterator<Item = &Actor>) {
        let level = self.state.current();
        (level, self.state.actors.on_level(&level.record.id))
    }

    /// What the special rooms do at `pos` on level `level`: the effect
    /// of the room there and the one covering the level, none for a level not visited. This is
    /// the one question the rules ask of special rooms (through the level's state inside the
    /// core); ground truth, **for the rules, tests, and developer tools**: the player knows only
    /// the rooms they have been in ([`PerceptionView::room`]).
    pub fn effects_at(&self, level: &str, pos: Pos) -> Here<'_> {
        (self.state.levels.get(level))
            .map_or_else(Here::default, |l| l.effects_at(&self.content, pos))
    }

    /// Checks what is kept derived against what it is derived from, made afresh (debug builds,
    /// before and after each action): the current level's room index, and what is derived of
    /// every actor (its worn sum and weight, its talent sum, its numbers:
    /// [`Actor::derived_afresh`]).
    #[cfg(debug_assertions)]
    fn check_derived(&self) {
        assert!(
            self.state.current().rooms_indexed(),
            "the room index is stale"
        );
        if let Some(actor) = (self.state.actors.values()).find(|a| !a.derived_afresh(&self.content))
        {
            panic!("actor {}'s derived numbers are stale", actor.id);
        }
    }

    /// Applies one player action and runs the rest of the turn if it took time. Once the run is
    /// over ([`World::run_over`]: the player died or left), nothing more happens: every action is
    /// refused. A run is taken to its end: [`World::start`] presents it step by step.
    pub fn apply(&mut self, action: &Action) -> Outcome {
        let mut outcome = self.start(action);
        while self.run_pending() {
            outcome = self.go_on();
        }
        outcome
    }

    /// Applies one player action as [`World::apply`] does, but a run (to the stairs too) takes
    /// only its first step: the others are [`World::go_on`]'s, one a call, until it ends or
    /// [`World::halt`] stops it (`world/turn/stepwise.rs`). Called with a run under way, it
    /// takes that run to its end first.
    pub fn start(&mut self, action: &Action) -> Outcome {
        while self.run_pending() {
            self.go_on();
        }
        if self.run_over() {
            return Outcome::default();
        }
        #[cfg(debug_assertions)]
        self.check_derived();
        self.fallen.clear();
        self.stroked = false;
        self.exertion = 0;
        let (turn, time) = (self.state.turn, self.state.time);
        let mut events = Vec::new();
        let load = self.load_of(self.state.player);
        let (burden, slowed) = (load.burden(), load.penalty() != Burden::Unburdened);
        let quests = self.quest_progress();
        // A spell's flash lasts until the player's next action (`world/magic/flash.rs`).
        let flashes = self.take_flashes();
        let spent = self.player_acts(action, &mut events);
        // A wait, a search, or a rest is still (`notice.rs`): every turn of it, until the next
        // action that takes time.
        if !matches!(spent, Spent::Nothing | Spent::NoTime) {
            let still = matches!(spent, Spent::Search(_) | Spent::Rest(..));
            self.set_waited(self.state.player, still);
        }
        let mut flashes = Some(flashes);
        if matches!(spent, Spent::Nothing | Spent::NoTime) {
            self.give_back_flashes(flashes.take().unwrap_or_default());
        }
        self.forget_floors(&events);
        self.drop_orphan_pits(&events);
        // Taking off what raised them lowers the player's maximum hit points, mana, and pools.
        self.keep_hp_within_max(self.state.player);
        self.keep_mana_within_max(self.state.player);
        self.keep_resources_within_max(self.state.player);
        // A song newly sung brings the pool it is paid in (`world/skills/song.rs`).
        self.hold_song_pools();
        self.burden_news(burden);
        self.quest_news(&quests);
        // Acting (not waiting or searching, `Spent::Search`) under a load that slows the player
        // trains balance.
        let acted = matches!(spent, Spent::Turn(_));
        if acted && slowed && self.trains(Use::Burdened) {
            self.train(Use::Burdened);
        }
        // Acting (not waiting or dropping) while Overloaded costs Dexterity marks.
        if acted && burden == Burden::Overloaded && !matches!(action, Action::Drop(_)) {
            self.stat_deed(crate::content::StatDeed::Overloaded);
        }
        if acted {
            self.train_hungry_step();
        }
        // A status effect that lowers Strength during the turn may change it too, and a wound
        // the player gave may kill what a quest asks for.
        let burden = self.load_of(self.state.player).burden();
        let quests = self.quest_progress();
        let mut run = None;
        match spent {
            Spent::Nothing => {}
            Spent::NoTime => self.perceive(&mut events),
            Spent::Turn(price) => {
                self.run_turn(price, &mut events);
                self.perceive(&mut events);
            }
            Spent::Rest(until, goal) => self.rest(until, goal, &mut events),
            Spent::Run(dir) => run = Some(self.begin_run(Toward::Way(dir, Cell::new(None)))),
            Spent::RunToStairs(way) => {
                let toward = Toward::Stairs(way, Cell::new(false), self.said);
                run = Some(self.begin_run(toward));
            }
            Spent::Meal(dish) => self.dine(dish, &mut events),
            Spent::Smoke(until) => self.smoke(until, &mut events),
            Spent::Dig(at) => self.dig(at, &mut events),
            Spent::Search(turns) => {
                // A sound heard again while waiting trains Listen a little (`perceive.rs`).
                self.waiting = true;
                self.search(turns, &mut events);
                self.waiting = false;
            }
            Spent::Study(lesson) => self.study(lesson, &mut events),
            Spent::Scribe(writing) => self.scribe(writing, &mut events),
            Spent::Pray(prayer) => self.pray(prayer, &mut events),
            Spent::Drink(draught) => self.drink(draught, &mut events),
            Spent::Forage(seconds) => self.forage(seconds, &mut events),
            Spent::Gather(gathering) => self.gather(gathering, &mut events),
            Spent::Work(work) => self.work(work, &mut events),
            Spent::Tame(taming) => self.tame(taming, &mut events),
            Spent::Skip(duration) => {
                // Nobody acts or gains energy.
                self.state.time += duration;
                self.state.refresh_heavens(&self.content);
                self.player_mut().heard.clear();
                self.perceive(&mut events);
            }
        }
        let after = After {
            turn,
            time,
            flashes,
            burden,
            quests,
        };
        match run {
            Some(run) => self.run_on(RunPending { run, after }, events, true),
            None => self.after_action(after, events),
        }
    }

    /// What follows the player's action, once it is over ([`World::start`]; a run's last step,
    /// [`World::go_on`]): the week's return, an encounter, the news of the burden and the
    /// quests, and the outcome.
    pub(in crate::world) fn after_action(
        &mut self,
        after: After,
        mut events: Vec<Event>,
    ) -> Outcome {
        let After {
            turn,
            time,
            flashes,
            burden,
            quests,
        } = after;
        // A long action that ran no turn passed no time: its flashes shine on (`flash.rs`).
        if let Some(flashes) =
            flashes.filter(|_| (self.state.turn, self.state.time) == (turn, time))
        {
            self.give_back_flashes(flashes);
        }
        self.state.listening = None;
        // The player's stake takes every week's return begun meanwhile (`invest.rs`).
        self.tick_fund();
        self.encounter_tick(&mut events);
        if !self.run_over() {
            self.burden_news(burden);
            self.quest_news(&quests);
        }
        // A level changed past `Actors::set_level`, or a position on a chunked level past
        // `Actors::set_pos`, would leave the index behind (`actors.rs`).
        debug_assert!(
            self.state.actors.indexed(),
            "the actors' level and chunk index is stale"
        );
        // No actor holds an empty block of rare fields (`world/turn/actor_rare.rs`).
        debug_assert!(
            self.state.actors.values().all(Actor::rare_is_tight),
            "an actor holds an empty block of rare fields"
        );
        // A quest record changed past `Quests::edit` would leave the protected set behind.
        debug_assert!(
            self.state.quests.protected_is_fresh(&self.content),
            "the quests' protected objects are stale"
        );
        // Every change to what an actor is derived from makes it again (`inventory.rs`,
        // `actor_derived.rs`).
        #[cfg(debug_assertions)]
        self.check_derived();
        Outcome {
            took_turn: self.state.turn != turn,
            elapsed: self.state.time.since(time),
            events,
        }
    }

    fn player_mut(&mut self) -> &mut Actor {
        let player = self.state.player;
        self.state
            .actors
            .get_mut(&player)
            .expect("the player actor exists")
    }

    /// The player's inputs to change ([`Actor::edit`]): what is derived of them is made again
    /// as the change is done.
    pub(crate) fn edit_player(&mut self) -> Edit<'_> {
        let player = self.state.player;
        (self.state.actors.get_mut(&player))
            .expect("the player actor exists")
            .edit(&self.content)
    }

    /// Actor `id`'s inputs to change ([`Actor::edit`]), if it exists: tests' set-up (the rules
    /// change one actor's through `self.state.actors`, hunger's through
    /// [`Actor::change_satiation`]).
    #[cfg(test)]
    pub(crate) fn edit_actor(&mut self, id: ActorId) -> Option<Edit<'_>> {
        Some(self.state.actors.get_mut(&id)?.edit(&self.content))
    }

    /// Appends a system notice (for example "Game saved.") to the message log.
    pub fn notice(&mut self, msg: impl Into<Msg>) {
        self.say(msg);
    }

    /// Logs a message: a template's (`msg::doors::LOCKED`, or a [`Msg`] with its roles), or
    /// finished text, a literal line until its subsystem is converted (`docs/dev/localization.md`).
    /// It stops a rest. While the player strikes in another's turn (a free blow, `free_blow.rs`),
    /// it is held instead, to be said with the news after that turn's reports.
    fn say(&mut self, msg: impl Into<Msg>) {
        if let Some(held) = &mut self.held {
            held.push(msg.into());
            return;
        }
        self.note(msg);
        self.said += 1;
    }

    /// Logs a message that does not stop a rest; logged during a long action, the message line
    /// passes over it ([`crate::lang::Entry::passing`]).
    fn note(&mut self, msg: impl Into<Msg>) {
        let turn = self.state.turn;
        self.state.messages.push_as(turn, msg, self.working);
    }

    /// A turn of the player's action `kind` if they did it, else nothing.
    fn took(&self, done: bool, kind: ActionKind) -> Spent {
        if done {
            Spent::Turn(self.price_of(self.state.player, kind))
        } else {
            Spent::Nothing
        }
    }

    /// Phase 1. Returns what the action cost.
    fn player_acts(&mut self, action: &Action, events: &mut Vec<Event>) -> Spent {
        if let Some(refused) = self.refuse_due(action) {
            return refused;
        }
        if let Some(refused) = self.refuse_pending(action) {
            return refused;
        }
        // What bonds stop or slow is a struggle to break free (`hold.rs`).
        if let Some(spent) = self.struggle(action, events) {
            return spent;
        }
        if let Some(refused) = self.refuse_blocked(action) {
            return refused;
        }
        // A unique's vow of silence (`hush.rs`).
        if let Some(refused) = self.refuse_hushed(action) {
            return refused;
        }
        let here = self.player_pos();
        // Whether the action was done, and what kind of action it was for its cost (the same on
        // any level: taking stairs ends on another).
        let (done, kind) = match action {
            Action::Move(dir) => return self.player_moves(*dir, events),
            Action::Run(dir) => return self.start_running(*dir, events),
            Action::RunToStairs(way) => return self.start_running_to_stairs(*way),
            Action::Open(dir) => return self.open_door(here.step(*dir), events),
            Action::Kick(dir) => return self.kick(*dir, events),
            Action::PickLock(dir) => return self.pick_lock(*dir, events),
            Action::Close(dir) => (
                self.close_door(here.step(*dir), events),
                ActionKind::CloseDoor,
            ),
            Action::Descend => (
                self.take_stairs(StairsDir::Down, events),
                ActionKind::Stairs,
            ),
            Action::Ascend => (self.take_stairs(StairsDir::Up, events), ActionKind::Stairs),
            Action::Depart => return self.depart(),
            Action::UseTool => return self.use_tool(),
            Action::PickUp(positions) => return self.pick_up_objects(positions),
            Action::Drop(positions) => return self.drop_objects(positions),
            Action::Sell(positions) => {
                return self.trade(positions, true).unwrap_or_else(|| {
                    self.say(crate::msg::world::NOBODY_TO_SELL_TO);
                    Spent::Nothing
                });
            }
            Action::Pay(then) => return self.pay_then(*then, events),
            Action::Equip { slot, item } => return self.equip(slot, *item),
            Action::Remove(slot) => return self.remove(slot),
            Action::Bash(dir) => return self.bash(*dir, events),
            Action::Fire(at) => return self.fire(*at, events),
            Action::Throw { item, at } => return self.throw(*item, *at, events),
            Action::Rest(goal) => return self.start_rest(*goal),
            Action::Encounter(choice) => return self.answer_encounter(*choice),
            Action::Parting(choice) => return self.answer_parting(*choice),
            Action::Chat(dir) => return self.chat(*dir, events),
            Action::Ask { dir, topic } => return self.ask(*dir, topic, events),
            Action::Steal(dir) => return self.steal(*dir),
            Action::Tame(dir) => return self.start_tame(*dir),
            Action::Sing(id) => return self.sing(id, events),
            Action::Intimidate(at) => return self.intimidate(*at, events),
            Action::Mark(at) => return self.mark(*at, events),
            Action::ThrowVoice(at) => return self.throw_voice(*at, events),
            Action::Order(command) => return self.order(*command, events),
            Action::Eat(meal) => return self.eat(*meal, events),
            Action::Read { item, target } => return self.read(*item, *target, events),
            Action::Scribe { spell } => return self.start_scribe(spell),
            Action::Dig(dir) => return self.start_dig(*dir),
            // Waiting is searching (#1326): a turn of it looks around, one code path. Afloat, the
            // turn passes without the checks (`search_turn`); searching for a while is refused.
            Action::Search(turns)
                if *turns > 1
                    && self.refused_afloat(crate::msg::turn::CANNOT_SEARCH_IN_DEEP_WATER) =>
            {
                return Spent::Nothing;
            }
            Action::Wait => return Spent::Search(1),
            Action::Search(turns) => return Spent::Search(*turns),
            Action::Disarm(dir) => return self.disarm(*dir, events),
            Action::Listen(dir) => return self.listen(*dir),
            Action::Wedge(dir) => return self.wedge(*dir),
            Action::Heal { what, ally } => return self.heal(what.as_deref(), *ally, events),
            Action::Pray => return self.pray_action(events),
            Action::Drink => return self.start_drink(),
            Action::Forage => return self.start_forage(),
            Action::Gather(dir) => return self.start_gather(*dir),
            Action::Craft { recipe, picks } => return self.start_craft(recipe, picks),
            Action::Decipher { item } => return self.start_decipher(*item),
            Action::Temper { item } => return self.start_temper(*item),
            Action::Whittle { item } => return self.start_whittle(*item),
            Action::Salvage { item } => return self.start_salvage(*item),
            Action::Rig { rig, dir } => return self.start_rig(rig, *dir),
            Action::Give { item, ally } => return self.give_collar(*item, *ally),
            Action::UseTalent(TalentActive::Vigour) => return self.vigour(events),
            Action::UseTalent(TalentActive::BloodMagic) => return self.blood_magic(),
            Action::UseTalent(TalentActive::Fade) => return self.fade_from_sight(events),
            Action::Resume => return self.resume_shape(events),
            Action::Use(active, dir) => return self.use_class(*active, *dir, events),
            Action::UseAt(active, at) => return self.use_class_at(*active, *at, events),
            Action::UseOn(active, item) => return self.use_class_on(*active, *item),
            Action::Gift(active, at) => return self.use_gift(*active, *at, events),
            // A `use:ID` that names no spell but a weapon active is that active.
            Action::Cast(id, at)
                if self.content.spell_id(id).is_none()
                    && self.content.weapon_ability_id(id).is_some() =>
            {
                let aim = at.map_or(
                    combat::weapon_active::Aimed::Nothing,
                    combat::weapon_active::Aimed::Cell,
                );
                return self.use_weapon(id, aim, events);
            }
            Action::Cast(spell, at) => {
                let at = at.map(crate::action::ReadTarget::Cell);
                return self.cast_spell(spell, at, events);
            }
            Action::Act(id, dir) => {
                return self.use_weapon(id, combat::weapon_active::Aimed::Dir(*dir), events);
            }
            Action::CastOn(spell, on) => {
                let on = Some(crate::action::ReadTarget::Item(*on));
                return self.cast_spell(spell, on, events);
            }
            Action::Talent { id, choice } => return self.take_talent(id, choice.as_deref()),
            Action::Advance(skill) => return self.advance_skill(skill),
            Action::SetVision(id) => return self.set_vision(id),
            Action::SetStance(id) => return self.set_stance(id),
            Action::SetWeather(weather) => return self.set_weather_dev(*weather),
            Action::SkipTime(duration) => return self.skip_time_dev(*duration),
            Action::Spawn => return self.spawn_dev(),
            Action::Ally {
                creature,
                count,
                lasts,
            } => return self.ally_dev(creature, *count, *lasts),
            Action::Summon {
                creature,
                at,
                count,
            } => return self.summon_dev(creature, *at, *count),
            Action::Meet { entry, outcome } => return self.meet_dev(entry, *outcome),
            Action::Effect { effect, at, to } => {
                return self.show_effect(effect, *at, *to, events);
            }
            Action::Identify(positions) => return self.identify_dev(positions),
            Action::Wish { item, count } => return self.wish_dev(item, *count),
            Action::Freeze { at, radius } => return self.freeze_dev(*at, *radius, events),
            Action::Thaw { at, radius } => return self.thaw_dev(*at, *radius, events),
            Action::Web { at, radius } => return self.web_dev(*at, *radius, events),
            Action::Zone { kind, at, radius } => {
                return self.zone_dev(*kind, *at, *radius, events);
            }
            Action::Afflict(id) => return self.afflict_dev(id, events),
            Action::Drain(amount) => return self.drain_dev(*amount),
            Action::Resource(id) => return self.grant_resource_dev(id, events),
            Action::Infect(id) => return self.infect_dev(id),
            Action::Reveal(id) => return self.reveal_dev(id),
            Action::Lure(id) => return self.lure_dev(id),
            Action::QuestDone(id) => return self.quest_done_dev(id),
            Action::QuestGiven(id) => return self.quest_given_dev(id),
            Action::Travel(id) => return self.travel_dev(id),
            Action::Goto(at) => return self.goto_dev(*at),
            Action::Blood(at) => return self.blood_dev(*at),
            Action::Profane(id) => return self.gift_dev(id),
            Action::Rescind(id) => return self.rescind_dev(id),
            Action::QuestRoll { quest, target } => return self.quest_roll_dev(quest, target),
            Action::LevelUpAuto => return self.level_up_auto(),
            Action::GrantXp(xp) => return self.grant_xp_dev(*xp),
            Action::SetPiety(score) => return self.set_piety_dev(*score),
            Action::Profess(id) => return self.profess_dev(id),
            Action::SetWeaponValue { skill, value } => {
                return self.set_weapon_value_dev(skill, *value);
            }
        };
        self.took(done, kind)
    }

    /// The player takes combat stance `id`. Takes no time, but a wait's
    /// for those set in their ways.
    /// A stance by no id and a martial stance not known are refused (`martial_stance.rs`); the
    /// frenzy stance is refused, and so is any while rage holds the player in it, one below the
    /// craving's floor, and a martial stance whose weapons are not in hand (`frenzy.rs`,
    /// `stance_menu.rs`).
    fn set_stance(&mut self, id: &str) -> Spent {
        let Some(stance) = self.stance_named(id) else {
            return Spent::Nothing;
        };
        if let Some(refused) = self.stance_refused(stance) {
            return refused;
        }
        self.player_mut().stance = stance;
        let content = self.content.clone();
        self.say(stance.taken(&content));
        if self
            .state
            .player()
            .talent_mods(&self.content)
            .defence
            .stance_costs
        {
            return Spent::Turn(self.price_of(self.state.player, ActionKind::Wait));
        }
        Spent::NoTime
    }
}

/// How actors `a` and `b` stand toward each other ([`World::stance`], for a borrowed state): the
/// stance of their factions, [`Stance::Neutral`] for a Beast-friend and an animal they befriended.
pub(crate) fn stance_between(
    state: &WorldState,
    content: &Content,
    a: &Actor,
    b: &Actor,
) -> Stance {
    // A faction friendly to nothing is hostile to its own, never to itself.
    if a.id == b.id || allies::beast_friend::befriended(state, content, a, b) {
        return Stance::Neutral;
    }
    // A creature holding its hand under a Parley (`parley.rs`).
    if creatures::parley::holds_hand(state, a, b) {
        return Stance::Neutral;
    }
    (state.progress).stance_of(content, a.faction(content), b.faction(content))
}

#[cfg(test)]
impl World {
    /// Gives the player talent `id` for `choice`, its sum made again, as a pick does
    /// (`Actor::take_talent`).
    pub(crate) fn player_takes(&mut self, id: &str, choice: Option<&str>) {
        let content = self.content().clone();
        self.player_mut().take_talent(&content, id, choice);
    }

    /// Lets the player's talent `id` go, its sum made again (`Actor::forget_talent`).
    pub(crate) fn player_forgets(&mut self, id: &str) {
        let content = self.content().clone();
        self.player_mut().forget_talent(&content, id);
    }
}
