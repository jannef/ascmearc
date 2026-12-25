//! Skills: what an actor has trained in, ADOM-like.
//!
//! The skills themselves are content (`data/skills/`, [`crate::content::SkillDef`]): an id,
//! a name, a one-line description, what kind of skill it is, when it earns training marks, and
//! what it gives. This module holds what an actor has of them and the rules that read them.
//!
//! - **Trained or not**: every actor has a set of trained skills ([`Skills`]), each with a value
//!   ([`Trained`]). A skill that is not in the set is **untrained**: it does not exist for that
//!   actor, is never shown, and gives nothing. That is not the same as a value of 0, which is
//!   trained (and shown) but gives little.
//! - **Values** start from what the race and the class grant (dice, rolled when the character is
//!   made, [`roll_grants`]), or what a creature type lists, and grow only by **skill rolls**
//!   (`world/character/skill_roll.rs`), smaller the higher the value stands
//!   ([`RollRules::counted`]). At most [`MAX_VALUE`].
//! - **Training marks**: a meaningful use of a skill ([`Use`]) may earn it a mark, with the
//!   chance its rule in data gives ([`MarkRule`]), drawn from the run's own training stream
//!   (never the gameplay stream, so training never changes a fight's rolls). Marks are a
//!   reservoir ([`Skills::mark`]) of 0 to [`MOST_MARKS`], the one scale of every skill, weapon
//!   skills too: halved as the value rises, they set the die of the skill's next level-up roll
//!   on the [`Ladder`],
//!   and the roll consumes half of them ([`Skills::roll`]). Full marks stay full until a roll
//!   drains them: no skill rolls by itself. Only the player trains, for now.
//! - **Benefits**: a skill may give passive effects ([`Effect`]) that grow with its value
//!   ([`Benefit`]). The rules ask an actor's skills for an effect (`Actor::skill_effect`); its
//!   untrained skills add nothing.
//!
//! What the player sees: their own trained skills with their values, and a coarse sense of how
//! practised each is (its ladder step, [`progress`]). Never a benefit's number, a mark, or a chance.
//!
//! Escape artist adds to the automatic check against bonds ([`Effect::Escape`], [`Use::Escape`];
//! `world/health/hold.rs`) and shortens a pit's climb ([`Effect::Climb`], [`Use::Climb`], which Athletics
//! takes marks from too, and no effect; `world/fixtures/trap.rs`). Athletics adds to the Strength a kick at a door is rolled
//! against ([`Effect::Kick`], [`Use::Kick`]) and makes the actor quicker ([`Effect::Speed`],
//! marked by [`Use::Burdened`] and [`Use::Travel`] too), Open lock to picking a lock
//! ([`Effect::Pick`], [`Use::Pick`]), the professions to their crafts, tempering
//! and whittling among them ([`Effect::Craft`]; [`Use::Temper`], [`Use::Whittle`]), and Swim to wading and a plunge through the ice
//! ([`Effect::Wade`], [`Use::Wade`]; [`Effect::Swim`], [`Use::Swim`], [`Use::Stroke`]).

use crate::content::{AFFINITY, Content};
use crate::dice::Dice;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// The highest value a skill can reach: 255, every skill's (the owner: one scale with the
/// marks; a [`Trained`] holds it in a byte).
pub const MAX_VALUE: u16 = u8::MAX as u16;

/// The most training marks a skill holds: every skill's on the one scale, 0 to 255, the
/// ladder's top step at most this. More marks are lost until a roll drains them.
pub const MOST_MARKS: u8 = u8::MAX;

/// How finely the player senses how practised a skill is (its ladder step): in quarters.
pub const PROGRESS_STEPS: u8 = 4;

/// The most a skill adds to searching or to noticing in passing.
pub const MAX_SEARCH_BONUS: i32 = 20;

/// The most a skill adds to disarming a trap.
pub const MAX_DISARM_BONUS: i32 = 20;

/// The most a skill adds to the check against bonds (`world/health/hold.rs`).
pub const MAX_ESCAPE_BONUS: i32 = 20;

/// The most a skill cuts a pit's climb: 1 halves it, 2 skips it (`world/fixtures/trap.rs`).
pub const MAX_CLIMB_CUT: i32 = 2;

/// The most a skill adds to the check that avoids a known trap (`world/skills/sidestep.rs`).
pub const MAX_SIDESTEP_BONUS: i32 = 25;

/// The most points a skill takes off a fall's damage (`world/skills/fall.rs`).
pub const MAX_FALL_CUT: i32 = 20;

/// The most a skill adds to the check of studying a spell (as Spellcraft's to the cast's: the
/// spell difficulty design §5).
pub const MAX_STUDY_BONUS: i32 = 40;

/// The most a skill adds to the Spellcraft check every cast makes (`world/magic/miscast.rs`).
pub const MAX_CAST_BONUS: i32 = 40;

/// The most a school skill adds to the learn and cast checks of its school's spells
/// (`world/magic/school.rs`).
pub const MAX_SCHOOL_BONUS: i32 = 20;

/// The most a skill takes off a miscast's total.
pub const MAX_WARD_BONUS: i32 = 30;

/// The most cells farther a search may reach than the cells around the searcher.
pub const MAX_SEARCH_REACH: i32 = 2;

/// The most a skill adds to a hider's side of a watcher's noticing check (Hide), or a mover's
/// side of a listener's hearing check (Quiet).
pub const MAX_HIDE_BONUS: i32 = 20;
/// The most a skill adds to a listener's hearing check (Listen).
pub const MAX_LISTEN_BONUS: i32 = 20;
/// The most a skill adds to an overworld encounter's lookout, stalk, or evade.
pub const MAX_ENCOUNTER_BONUS: i32 = 20;
/// The most a skill adds to stealing from someone.
pub const MAX_STEAL_BONUS: i32 = 20;
/// The most a skill adds to the feint rider's roll (Bluff).
pub const MAX_FEINT_BONUS: i32 = 20;
/// The most a skill adds to the difficulty of the check a party's lead makes when the player
/// talks past it (Bluff).
pub const MAX_TALK_PAST_BONUS: i32 = 20;
/// The most a skill adds to the difficulty of the check a war cry asks of those who hear it
/// (Intimidate).
pub const MAX_INTIMIDATE_BONUS: i32 = 20;
/// The most degrees a skill adds to a song (the bard's songs), before
/// the status's own `max`.
pub const MAX_SONG_DEGREES: i32 = 10;
/// The most a skill adds to the difficulty of the check a song asks of those who hear it against
/// them (the bard's songs).
pub const MAX_SONG_CRAFT: i32 = 20;
/// The most a skill adds to treating bleeding, poison, or a disease (Heal).
pub const MAX_HEAL_BONUS: i32 = 20;
/// The most a skill adds to taming a beast (Tame).
pub const MAX_TAME_BONUS: i32 = 20;
/// The most a skill adds to picking a lock.
pub const MAX_PICK_BONUS: i32 = 20;
/// The most a skill adds to the sturdiness of a wedged door.
pub const MAX_WEDGE_BONUS: i32 = 12;
/// The most percent a skill adds to the chance of a forage finding food.
pub const MAX_FORAGE_BONUS: i32 = 30;
/// The most a profession adds to a check of its craft (making a recipe, `world/crafting/craft_make.rs`;
/// salvage, `world/crafting/salvage.rs`; tempering and whittling, `world/crafting/temper.rs`).
pub const MAX_CRAFT_BONUS: i32 = 20;
/// The highest item level an enchanting recipe's reach gives (the
/// ladders' top).
pub const MAX_ENCHANT_LEVEL: i32 = 40;
/// The most a skill adds to reading a scroll (`world/magic/decipher.rs`).
pub const MAX_DECIPHER_BONUS: i32 = 20;
/// The most a skill adds to a Swim check (a plunge through the ice).
pub const MAX_SWIM_BONUS: i32 = 20;
/// The most a skill adds to resisting a creature's ability (Knowledge): kept
/// small, know your enemy.
pub const MAX_RESIST_BONUS: i32 = 6;
/// The most percent a skill adds to the pace mana comes back at.
pub const MAX_MANA_REGEN_BONUS: i32 = 100;
/// The most mana points a skill adds to the maximum, before the fifth's cap.
pub const MAX_MANA_POOL_BONUS: i32 = 20;

/// Index of a skill in [`Content::skills`]: in file order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SkillId(pub u8);

/// What a skill is for: the wiki groups them so. Rules never read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillKind {
    /// It works by itself, all the time (stealth, listen, dodging).
    Passive,
    /// It is used as an action (search, open lock, heal), once actions for it exist.
    Action,
    /// Rules read it when something calls for it (athletics when kicking a door in).
    Rules,
}

impl SkillKind {
    /// How the wiki says it: `passive`.
    pub const fn name(self) -> &'static str {
        match self {
            SkillKind::Passive => "passive",
            SkillKind::Action => "action",
            SkillKind::Rules => "read by rules",
        }
    }
}

/// A passive effect a skill can give, by its value ([`Benefit`]). Each is read in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// A bonus to Defence in the Dodge category, whose bonuses add up.
    Dodge,
    /// Points on the mover's side of a listener's hearing check for its steps and doors (Quiet,
    /// `world/turn/hearing.rs`).
    Quiet,
    /// Points added to the actor's own hearing checks (Listen, `world/turn/hearing.rs`).
    Listen,
    /// Points added to an active search for hidden features (`world/skills/search.rs`).
    Search,
    /// Cells farther a search reaches than the cells around the searcher.
    SearchReach,
    /// Points added to noticing hidden features in passing; a skill with
    /// it, trained, lets the actor notice them at all; hidden traps are Detect traps' instead.
    Spot,
    /// Points added to finding hidden traps, searching and in passing alike
    /// (`world/skills/search.rs`), in place of Search's and Spot's; a skill with it, trained, lets
    /// the actor notice traps in passing at all.
    DetectTraps,
    /// Points added to the check of studying a spell (`world/magic/learn.rs`); a skill with it,
    /// trained, lets the actor learn from a grimoire at all.
    Study,
    /// Points added to the Spellcraft check every cast with one's own mana makes
    /// (`world/magic/miscast.rs`).
    Cast,
    /// Points added to the learn and the cast checks of the spells of the skill's school: the
    /// school whose id is the skill's (`world/magic/school.rs`). Nothing else reads it.
    School,
    /// Points taken off a miscast's total on the miscast table.
    Ward,
    /// Points added to reading a scroll one cannot simply read (`world/magic/decipher.rs`). The
    /// check is everyone's: none of it asks for the skill.
    Decipher,
    /// Points added to disarming a trap (`world/skills/disarm.rs`); a skill
    /// with it, trained, lets the actor disarm traps at all (the Disarm ability).
    Disarm,
    /// Percent less of the burden's slowdown: Burdened ×1.25 becomes ×1.10
    /// at 60.
    Burden,
    /// Percent less time a journey on the overworld takes.
    Travel,
    /// Percent of what wading adds to a step that is spared (Swim;
    /// `World::step_price`), under the talents that spare all of it.
    Wade,
    /// Percent of what rough ground (bush, reeds, rubble, ice: not water) adds to a step that is
    /// spared (Balance; `World::step_price`).
    Footing,
    /// Percent added to the chance of a forage finding food (`world/skills/forage.rs`); a skill
    /// with it, trained, lets the actor forage at all (the abilities menu's Forage).
    Forage,
    /// Percent chance, on a forage that found something, of one more find from the ground's
    /// `herbs` (Herbalism; `world/skills/forage.rs`); only a skill with it, trained,
    /// gives it at all.
    Herbs,
    /// Percent chance, an hour at a time, of telling how fresh a corpse or food is (Appraise,
    /// Survival; `world/health/freshness.rs`); only a skill with it, trained, gives it at all.
    Freshness,
    /// Percent better prices in shops (`world/people/shop.rs`): less to pay and more
    /// offered, together with Presence at most half.
    Bargain,
    /// Percent chance, each game hour, of telling one unidentified thing the actor carries or
    /// wears for what it is (Appraise; `world/skills/appraise.rs`); only a skill with
    /// it, trained, gives it at all.
    Identify,
    /// [`Effect::Identify`]'s chance for a potion or flask whose kind the actor does not know
    /// (Alchemy; `world/skills/appraise.rs`); only a skill with it, trained, gives it.
    IdentifyPotion,
    /// [`Effect::Identify`]'s chance for a magic thing whose magic the actor does not know
    /// (Enchanting; `world/skills/appraise.rs`); only a skill with it, trained, gives
    /// it.
    IdentifyMagic,
    /// Points added to the hider's side of a watcher's noticing check, its Hide
    /// (`world/combat/notice.rs`).
    Hide,
    /// Points added to the player's lookout for a party on the overworld
    /// (`world/levels/encounter.rs`), and a creature's Spot to the party's.
    Lookout,
    /// Points added to the other side's lookout difficulty on the overworld: the actor stalks
    /// unseen (`world/levels/encounter.rs`); and, while the party is unaware, to slipping away.
    Stalk,
    /// Points added to slipping away from a party on the overworld (`world/levels/encounter.rs`).
    Evade,
    /// Points added to the feint rider's roll (Bluff; `world/skills/feint.rs`); a skill with
    /// it, trained, lets the actor feint as it attacks at all.
    Feint,
    /// Points added to the difficulty of the Willpower check a party's lead makes when the
    /// player talks past it (Bluff; `world/levels/talk_past.rs`), and of a Parley's
    /// (`world/creatures/parley.rs`); a skill with it, trained, offers talking past at all.
    TalkPast,
    /// No points: a skill with it, trained, lets the actor throw their voice (Bluff;
    /// `world/turn/voice.rs`, the Throw your voice ability).
    ThrowVoice,
    /// Points added to stealing from someone (`world/skills/steal.rs`); a skill
    /// with it, trained, lets the actor steal at all (the abilities menu's Steal).
    Steal,
    /// Percent of the extra cost of the action the actor takes Staggered that is spared
    /// (`World::status_cost`).
    SteadyEase,
    /// Points added to treating oneself (Heal; `world/health/heal.rs`): bleeding,
    /// poison, a disease; a skill with it, trained, lets the actor treat at all (the Heal
    /// ability).
    Heal,
    /// Points added to the difficulty of the Willpower check the actor's war cry asks of those
    /// who hear and see it (War cry; `world/classes/war_cry.rs`), and their
    /// threat at one foe (Intimidate; `world/skills/intimidate.rs`), whose degrees of
    /// fear the points also set; a skill with it, trained, lets the actor intimidate at all (the
    /// Intimidate ability).
    Intimidate,
    /// Points added to the Willpower check that tames a beast (Tame;
    /// `world/allies/tame.rs`); a skill with it, trained, lets the actor tame at all (the Tame
    /// ability).
    Tame,
    /// Degrees added to what a song gives (the bard's songs;
    /// `world/skills/song.rs`), before the status's `max`.
    SongDegrees,
    /// Points added to the difficulty of the check a song asks of those who hear it against them
    /// (the bard's songs: the Lullaby's).
    SongCraft,
    /// Points added to the Strength score a kick at a closed door is rolled against
    /// (`world/fixtures/door.rs`).
    Kick,
    /// Percent more work a turn of digging does (Mining; `world/crafting/dig.rs`),
    /// added to the talents' and items' `dig_percent`.
    Dig,
    /// Points added to the check against bonds (`world/health/hold.rs`); a
    /// skill with it, trained, makes an action that bonds stop that check at all.
    Escape,
    /// How far a pit's climb is cut (`world/fixtures/trap.rs`): 1 halves it, 2 skips it.
    /// For those trained in the skill only.
    Climb,
    /// Points added to the check that avoids a known trap the actor steps onto of its own will
    /// (Dodging; `world/skills/sidestep.rs`), on top of its dodge.
    Sidestep,
    /// Points taken off the damage of a fall into a pit (`world/fixtures/trap.rs`), never below 1
    /// (Dodging; `world/skills/fall.rs`).
    Fall,
    /// Points added to picking a lock (`world/skills/lockpick.rs`); a skill with it,
    /// trained, lets the actor pick locks at all (the Pick lock ability).
    Pick,
    /// Points added to the sturdiness of a door the actor wedges shut (`world/skills/wedge.rs`); a
    /// skill with it, trained, lets the actor wedge doors at all (the Wedge ability).
    Wedge,
    /// Points a profession adds to the checks of its craft (a
    /// recipe made, `world/crafting/craft_make.rs`; salvage, `world/crafting/salvage.rs`; Temper
    /// and Whittle, `world/crafting/temper.rs`): read for the one skill
    /// whose material is worked ([`crate::world::Actor::skill_effect_of`]), never summed across
    /// skills.
    Craft,
    /// The item level an enchanting recipe rolls its affixes at, before the item's own
    /// (the reach; `world/crafting/enchant.rs`): Enchanting's, at most
    /// [`MAX_ENCHANT_LEVEL`].
    EnchantLevel,
    /// Points added to a Swim check (Swim; `world/levels/ice.rs`, a plunge through the
    /// ice, asked only of one trained; `world/levels/swim.rs`, every turn in deep water, asked of
    /// anyone).
    Swim,
    /// Percent faster the actor regains mana (`World::mana_rate`), added to its
    /// items' and talents' percent; only a trained skill gives it ([`crate::world::Actor::mind`]).
    ManaRegen,
    /// Mana points added to the actor's maximum ([`crate::world::Actor::max_mana`]),
    /// never more than a fifth of the pool without them ([`crate::mana::deeper`]); only a trained
    /// skill gives it.
    MaxMana,
    /// Percent quicker the actor is in everything ([`crate::world::Actor::speed`]): its speed,
    /// added to its talents' percent, the two together at most [`crate::content::MAX_SPEED`].
    Speed,
    /// Points added to the player's check resisting a creature's ability (Knowledge;
    /// `world/skills/knowledge.rs`): read at how far the skill's value stands **above the
    /// creature's level**, not at the value itself ([`Skills::effect_above`]).
    Resist,
}

impl Effect {
    /// The largest value a benefit of this effect may reach: the percent effects at most 100.
    pub const fn max(self) -> i32 {
        match self {
            Effect::Dodge => MAX_VALUE as i32,
            Effect::Burden
            | Effect::Travel
            | Effect::Wade
            | Effect::Footing
            | Effect::SteadyEase
            | Effect::Bargain
            | Effect::Freshness
            | Effect::Identify
            | Effect::IdentifyPotion
            | Effect::IdentifyMagic
            | Effect::Herbs
            | Effect::Dig => 100,
            Effect::Kick => *crate::stats::SCORES.end() as i32,
            Effect::Search | Effect::Spot | Effect::DetectTraps => MAX_SEARCH_BONUS,
            Effect::Study => MAX_STUDY_BONUS,
            Effect::Cast => MAX_CAST_BONUS,
            Effect::School => MAX_SCHOOL_BONUS,
            Effect::Ward => MAX_WARD_BONUS,
            Effect::Decipher => MAX_DECIPHER_BONUS,
            Effect::Hide | Effect::Quiet => MAX_HIDE_BONUS,
            Effect::Listen => MAX_LISTEN_BONUS,
            Effect::Lookout | Effect::Stalk | Effect::Evade => MAX_ENCOUNTER_BONUS,
            Effect::Steal => MAX_STEAL_BONUS,
            Effect::Feint => MAX_FEINT_BONUS,
            Effect::TalkPast => MAX_TALK_PAST_BONUS,
            Effect::ThrowVoice => 0,
            Effect::Heal => MAX_HEAL_BONUS,
            Effect::Intimidate => MAX_INTIMIDATE_BONUS,
            Effect::Tame => MAX_TAME_BONUS,
            Effect::SongDegrees => MAX_SONG_DEGREES,
            Effect::SongCraft => MAX_SONG_CRAFT,
            Effect::Disarm => MAX_DISARM_BONUS,
            Effect::Escape => MAX_ESCAPE_BONUS,
            Effect::Climb => MAX_CLIMB_CUT,
            Effect::Sidestep => MAX_SIDESTEP_BONUS,
            Effect::Fall => MAX_FALL_CUT,
            Effect::Pick => MAX_PICK_BONUS,
            Effect::Forage => MAX_FORAGE_BONUS,
            Effect::Wedge => MAX_WEDGE_BONUS,
            Effect::Craft => MAX_CRAFT_BONUS,
            Effect::EnchantLevel => MAX_ENCHANT_LEVEL,
            Effect::Swim => MAX_SWIM_BONUS,
            Effect::ManaRegen => MAX_MANA_REGEN_BONUS,
            Effect::MaxMana => MAX_MANA_POOL_BONUS,
            Effect::SearchReach => MAX_SEARCH_REACH,
            Effect::Speed => crate::content::MAX_SPEED,
            Effect::Resist => MAX_RESIST_BONUS,
        }
    }
}

/// A meaningful use of a skill, which may earn it a training mark ([`MarkRule`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// A step within earshot of a creature that could hear it, before stealth made it quieter.
    Sneak,
    /// Hearing something new: a sound that is news.
    Hear,
    /// A turn spent searching, whatever it finds.
    Search,
    /// Noticing something hidden in passing, not a trap.
    Spot,
    /// Finding a hidden trap, searching or in passing.
    FindTrap,
    /// A spell studied, whatever comes of it.
    Study,
    /// A check made to read a scroll, whatever comes of it.
    Decipher,
    /// A scroll read and used up: a spell scroll, identify, restoration.
    Read,
    /// Mana spent: a spell cast, an ability paid in mana, whatever it costs (once a spend).
    Cast,
    /// A point of mana spent: reported once for each point a spend actually costs, so a big
    /// spend practises more than a small one (Concentration).
    Mana,
    /// An attempt to disarm a trap, whatever comes of it.
    Disarm,
    /// An attack that missed because the actor dodged it (the Dexterity or Dodge category), or a
    /// known trap the player stepped past.
    Dodge,
    /// An action taken (not waiting) while the burden slows the actor.
    Burdened,
    /// A step on the overworld: a journey.
    Travel,
    /// A lookout for a party met on the overworld, whatever
    /// came of it.
    Lookout,
    /// A forage that ran its time, whatever it found.
    Forage,
    /// A gather that ran its time (Herbalism), whatever it found.
    Gather,
    /// An attempt to steal from someone, whatever comes of it.
    Steal,
    /// A roll of the feint rider as the actor attacks (Bluff), made or not.
    Feint,
    /// A try at talking past a party on the overworld (Bluff),
    /// whatever comes of it. Named `talk_past` in the data.
    #[serde(rename = "talk_past")]
    Bluffed,
    /// A voice thrown (Bluff), whatever comes of it.
    ThrowVoice,
    /// A sneak attack that hit.
    SneakAttack,
    /// A try at treating oneself (Heal), whatever comes of it.
    Heal,
    /// An order given to one's allies, an ally's kill, or a try at taming a beast (Handle animal,
    /// Tame).
    Handle,
    /// A war cry roared (War cry) or a foe threatened (Intimidate), whatever comes of it.
    Intimidate,
    /// A foe marked with Survival's Mark (`world/skills/mark.rs`), not one a bow marked.
    Mark,
    /// A song sung (the bard's songs), whatever it does.
    Song,
    /// A check against bonds (`world/health/hold.rs`), whatever came of it.
    Escape,
    /// A climb out of a pit (`world/fixtures/trap.rs`).
    Climb,
    /// A try at wriggling past a creature that will not make way (`world/levels/wriggle.rs`),
    /// whatever came of it.
    Wriggle,
    /// A kick at a closed door.
    Kick,
    /// A try at picking a lock, whatever comes of it.
    Pick,
    /// A door wedged shut.
    Wedge,
    /// An attempt on an item at a forge's anvil done, whatever comes of
    /// it.
    Temper,
    /// An attempt at whittling a wooden item done, whatever comes of it.
    Whittle,
    /// A recipe's work that ran its time (professions), whatever came of it.
    Craft,
    /// A check of salvaging a material from an item, whatever comes of it (`world/crafting/salvage.rs`):
    /// marks only the profession that worked the material.
    Salvage,
    /// A step onto wading terrain (Swim; `World::wade`).
    Wade,
    /// A step onto rough ground that is not water (Balance;
    /// `World::train_rough_step`).
    RoughStep,
    /// An action taken Staggered (Balance; `World::spend_actions`).
    Staggered,
    /// A Swim check, whatever comes of it (Swim; a plunge through the ice).
    Swim,
    /// A Swim check in deep water, whatever comes of it (Swim; `world/levels/swim.rs`).
    Stroke,
    /// A deal made in a shop: goods paid for, or the player's own sold.
    Deal,
    /// A carried thing told for what it is by looking it over (Appraise).
    Appraise,
    /// A food whose freshness the player's eye told, eaten (Appraise).
    Judged,
    /// Discovery experience gained (a first kill of a kind, an arrival
    /// that pays).
    Discover,
    /// A check rolled to resist a creature's ability (Knowledge), whatever
    /// comes of it.
    Resist,
    /// A creature seen for the first time that has not noticed the player: Spot's passive side.
    Sight,
    /// A hidden trap that went off under the player, or under a creature they see.
    Sprung,
    /// A sound heard that is not news while the player rests or waits.
    Overhear,
    /// A turn spent listening at a closed door, whatever is heard.
    Listen,
    /// A wall the player dug through, breaking it (Mining).
    Dug,
}

impl Use {
    /// How the wiki says it.
    pub const fn describe(self) -> &'static str {
        match self {
            Use::Sneak => {
                "a step within earshot of a creature that could hear it, or a creature's look you \
                 stay unnoticed by"
            }
            Use::Hear => "hearing something new",
            Use::Search => "a turn spent searching",
            Use::Spot => "noticing something hidden in passing",
            Use::FindTrap => "finding a hidden trap, searching or in passing",
            Use::Study => "reading a grimoire through, whatever comes of it",
            Use::Decipher => "making out a scroll you cannot simply read",
            Use::Read => "reading a scroll and using it up",
            Use::Cast => "spending mana: a spell, or an ability paid in it",
            Use::Mana => "each point of mana you spend",
            Use::Disarm => "trying to disarm a trap",
            Use::Dodge => "dodging an attack or a known trap",
            Use::Burdened => "acting (not waiting) while your load slows you",
            Use::Travel => "a journey on the overworld",
            Use::Lookout => "keeping a lookout for those met on the overworld",
            Use::Forage => "foraging in the wild",
            Use::Gather => "gathering herbs from the glowing fungus",
            Use::Steal => "trying to steal from someone",
            Use::Feint => "a feint as you attack, made or not",
            Use::Bluffed => "trying to talk your way past a party met on the way",
            Use::ThrowVoice => "throwing your voice",
            Use::SneakAttack => "a sneak attack that hits",
            Use::Heal => "trying to treat bleeding, poison, or a disease",
            Use::Handle => {
                "giving your allies an order, a kill of theirs, or a try at taming a beast"
            }
            Use::Intimidate => "roaring a war cry, or threatening a foe",
            Use::Mark => "marking a foe",
            Use::Song => "singing a song",
            Use::Escape => "struggling against bonds, whatever comes of it",
            Use::Climb => "climbing out of a pit",
            Use::Wriggle => "wriggling past a creature in the way, whatever comes of it",
            Use::Kick => "kicking at a closed door",
            Use::Pick => "a try at picking a lock",
            Use::Wedge => "wedging a door shut",
            Use::Temper => "tempering an item at an anvil",
            Use::Whittle => "whittling a wooden item with a knife",
            Use::Craft => "making a recipe, whatever comes of it",
            Use::Salvage => "salvaging a material of the skill's from an item",
            Use::Wade => "a step wading through water or marsh",
            Use::RoughStep => "a step onto rough ground that slows (bush, reeds, rubble, ice)",
            Use::Staggered => "acting while Staggered",
            Use::Swim => "a plunge through the ice",
            Use::Stroke => "a step in deep water",
            Use::Deal => "a deal made in a shop",
            Use::Appraise => "telling something you carry for what it is",
            Use::Judged => "eating food whose freshness you could tell",
            Use::Discover => "gaining discovery experience (a first kill of a kind, a new place)",
            Use::Resist => "resisting a creature's ability (a drain, a disease, a hold)",
            Use::Sight => "noticing a creature by the noticing check",
            Use::Sprung => "a hidden trap going off under you, or under a creature you see",
            Use::Overhear => "hearing a sound that is no news while resting or waiting",
            Use::Listen => "a turn spent listening at a closed door",
            Use::Dug => "digging through a wall",
        }
    }
}

/// When a skill earns training marks: on each `on`, `chance` hundredths of a mark, each whole
/// hundred a mark and the rest a chance of one more (`World::chance_marks`), so that a skill used
/// often does not race ahead and one used rarely is not left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkRule {
    pub on: Use,
    pub chance: u16,
}

/// How a benefit grows with the skill's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Growth {
    /// One for each of `at` the value has reached, then one more for every `every` points past
    /// the last of them (or past 0 without any).
    Steps { at: Vec<u16>, every: Option<u16> },
    /// A line through `points` (value, effect), ascending in value from 0, rounded down between
    /// them and level after the last ([`Growth::curve`] checks them). Weapon skills' benefits
    /// read the same (`content::weapon_skill`).
    Curve(Vec<(u16, i32)>),
}

impl Growth {
    /// A [`Growth::Curve`] through `points`, checked: at least two, the first at value 0, rising
    /// in value (it interpolates between them). The error says what the points need.
    pub(crate) fn curve(points: Vec<(u16, i32)>) -> Result<Growth, &'static str> {
        if points.len() < 2 || points[0].0 != 0 {
            return Err("needs at least two points, the first at value 0");
        }
        if points.windows(2).any(|w| w[0].0 >= w[1].0) {
            return Err("has values that must rise from point to point");
        }
        Ok(Growth::Curve(points))
    }

    /// What it gives at value `value`.
    pub fn at(&self, value: u16) -> i32 {
        match self {
            Growth::Steps { at, every } => {
                let reached = at.iter().filter(|&&s| s <= value).count() as i32;
                let last = at.last().copied().unwrap_or(0);
                let more = match every {
                    Some(every) if value > last => i32::from((value - last) / every),
                    _ => 0,
                };
                reached + more
            }
            Growth::Curve(points) => {
                let after = points.iter().position(|&(x, _)| x > value);
                match after {
                    // The first point is at 0, so a later one follows a reached one.
                    Some(i) => {
                        let ((x0, y0), (x1, y1)) = (points[i - 1], points[i]);
                        let (x0, y0, x1, y1) =
                            (i64::from(x0), i64::from(y0), i64::from(x1), i64::from(y1));
                        // Rounded down, also where the curve falls or is below 0.
                        let y = y0 + ((y1 - y0) * (i64::from(value) - x0)).div_euclid(x1 - x0);
                        // Between two `i32`s, so within them.
                        i32::try_from(y).unwrap_or_default()
                    }
                    None => points.last().map_or(0, |&(_, y)| y),
                }
            }
        }
    }
}

/// A passive effect of a skill and how it grows with the skill's value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Benefit {
    pub effect: Effect,
    pub growth: Growth,
}

/// A benefit as data writes it: `{ effect = "dodge", steps = [20, 40], every = 25 }` or
/// `{ effect = "listen", curve = [[0, 0], [100, 8]] }`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BenefitSpec {
    effect: Effect,
    #[serde(default)]
    steps: Vec<u16>,
    every: Option<u16>,
    curve: Option<Vec<[u16; 2]>>,
}

impl BenefitSpec {
    /// Checks the growth and resolves it: one form, `every` at least 1 (it divides), a curve of
    /// at least two points from value 0, rising in value (it interpolates between them), and
    /// within the effect's range (several are percents taken off a quantity).
    pub(crate) fn resolve(self) -> Result<Benefit, String> {
        let effect = self.effect;
        let growth = match self.curve {
            Some(points) => {
                if !self.steps.is_empty() || self.every.is_some() {
                    return Err("a benefit has `steps` and `every`, or a `curve`, not both".into());
                }
                let points = points.iter().map(|p| (p[0], i32::from(p[1]))).collect();
                Growth::curve(points).map_err(|e| format!("a `curve` {e}"))?
            }
            None => {
                if self.steps.is_empty() && self.every.is_none() {
                    return Err("a benefit needs `steps`, `every`, or a `curve`".into());
                }
                if self.every == Some(0) {
                    return Err("`every` must be at least 1".into());
                }
                Growth::Steps {
                    at: self.steps,
                    every: self.every,
                }
            }
        };
        let benefit = Benefit { effect, growth };
        if (0..=MAX_VALUE).any(|v| !(0..=effect.max()).contains(&benefit.at(v))) {
            return Err(format!(
                "a `{}` benefit must stay within 0 to {}",
                effect.id(),
                effect.max()
            ));
        }
        Ok(benefit)
    }
}

impl Use {
    /// Its id in data: `sneak`.
    pub const fn id(self) -> &'static str {
        match self {
            Use::Sneak => "sneak",
            Use::Hear => "hear",
            Use::Search => "search",
            Use::Spot => "spot",
            Use::FindTrap => "find_trap",
            Use::Study => "study",
            Use::Decipher => "decipher",
            Use::Read => "read",
            Use::Cast => "cast",
            Use::Mana => "mana",
            Use::Disarm => "disarm",
            Use::Dodge => "dodge",
            Use::Burdened => "burdened",
            Use::Travel => "travel",
            Use::Lookout => "lookout",
            Use::Forage => "forage",
            Use::Gather => "gather",
            Use::Steal => "steal",
            Use::Feint => "feint",
            Use::Bluffed => "talk_past",
            Use::ThrowVoice => "throw_voice",
            Use::SneakAttack => "sneak_attack",
            Use::Heal => "heal",
            Use::Handle => "handle",
            Use::Intimidate => "intimidate",
            Use::Mark => "mark",
            Use::Song => "song",
            Use::Escape => "escape",
            Use::Climb => "climb",
            Use::Wriggle => "wriggle",
            Use::Kick => "kick",
            Use::Pick => "pick",
            Use::Wedge => "wedge",
            Use::Temper => "temper",
            Use::Whittle => "whittle",
            Use::Craft => "craft",
            Use::Salvage => "salvage",
            Use::Wade => "wade",
            Use::RoughStep => "rough_step",
            Use::Staggered => "staggered",
            Use::Swim => "swim",
            Use::Stroke => "stroke",
            Use::Deal => "deal",
            Use::Appraise => "appraise",
            Use::Judged => "judged",
            Use::Discover => "discover",
            Use::Resist => "resist",
            Use::Sight => "sight",
            Use::Sprung => "sprung",
            Use::Overhear => "overhear",
            Use::Listen => "listen",
            Use::Dug => "dug",
        }
    }
}

impl Effect {
    /// Its id in data: `dodge`.
    pub const fn id(self) -> &'static str {
        match self {
            Effect::Dodge => "dodge",
            Effect::Quiet => "quiet",
            Effect::Listen => "listen",
            Effect::Search => "search",
            Effect::SearchReach => "search_reach",
            Effect::Spot => "spot",
            Effect::DetectTraps => "detect_traps",
            Effect::Study => "study",
            Effect::Cast => "cast",
            Effect::School => "school",
            Effect::Ward => "ward",
            Effect::Decipher => "decipher",
            Effect::Disarm => "disarm",
            Effect::Burden => "burden",
            Effect::Travel => "travel",
            Effect::Wade => "wade",
            Effect::Footing => "footing",
            Effect::SteadyEase => "steady_ease",
            Effect::Forage => "forage",
            Effect::Herbs => "herbs",
            Effect::Freshness => "freshness",
            Effect::Bargain => "bargain",
            Effect::Identify => "identify",
            Effect::IdentifyPotion => "identify_potion",
            Effect::IdentifyMagic => "identify_magic",
            Effect::Hide => "hide",
            Effect::Lookout => "lookout",
            Effect::Stalk => "stalk",
            Effect::Evade => "evade",
            Effect::Steal => "steal",
            Effect::Feint => "feint",
            Effect::TalkPast => "talk_past",
            Effect::ThrowVoice => "throw_voice",
            Effect::Heal => "heal",
            Effect::Intimidate => "intimidate",
            Effect::Tame => "tame",
            Effect::SongDegrees => "song_degrees",
            Effect::SongCraft => "song_craft",
            Effect::Escape => "escape",
            Effect::Climb => "climb",
            Effect::Sidestep => "sidestep",
            Effect::Fall => "fall",
            Effect::Kick => "kick",
            Effect::Dig => "dig",
            Effect::Pick => "pick",
            Effect::Wedge => "wedge",
            Effect::Craft => "craft",
            Effect::EnchantLevel => "enchant_level",
            Effect::Swim => "swim",
            Effect::ManaRegen => "mana_regen",
            Effect::MaxMana => "max_mana",
            Effect::Speed => "speed",
            Effect::Resist => "resist",
        }
    }
}

impl Benefit {
    /// What it gives at skill value `value`.
    pub fn at(&self, value: u16) -> i32 {
        self.growth.at(value)
    }
}

/// The skill ladder (ADOM's): the die a level-up roll on a skill throws, set by
/// the training marks it has gathered since its last roll. `dice[i]` is thrown from `marks[i]`
/// marks on (`[ladder]` in `data/skills.toml`: `1d2` at 0 marks, `1d3` at 5, … `4d5` at 255,
/// [`MOST_MARKS`]).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    /// The dice, one per step, lowest first.
    pub dice: Vec<Dice>,
    /// The marks each step starts at: 0 first, rising.
    pub marks: Vec<u8>,
}

impl Default for Ladder {
    /// ADOM's ladder with a die at the bottom: `1d2`, `1d3`, `1d5`, `2d4`, `3d3`, `3d4`,
    /// `3d5`, `4d4`, `4d5`, the marks roughly doubling from step to step up to 100, the top at
    /// [`MOST_MARKS`].
    fn default() -> Self {
        let dice = [
            (1, 2),
            (1, 3),
            (1, 5),
            (2, 4),
            (3, 3),
            (3, 4),
            (3, 5),
            (4, 4),
            (4, 5),
        ];
        Self {
            dice: (dice.iter()).map(|&(n, s)| Dice::of(n, s)).collect(),
            marks: vec![0, 5, 12, 25, 50, 100, 150, 200, MOST_MARKS],
        }
    }
}

impl Ladder {
    /// Checks that it has a step ([`Ladder::die`] indexes the dice) and a mark threshold per
    /// die.
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.dice.is_empty() || self.dice.len() != self.marks.len() {
            return Err("ladder: `dice` and `marks` need one entry per step, at least one".into());
        }
        Ok(())
    }

    /// The step a skill with `marks` stands on (0 the lowest): the last whose marks it has, the
    /// same for every skill.
    pub fn step(&self, marks: u8) -> usize {
        (self.marks.iter()).rposition(|&m| m <= marks).unwrap_or(0)
    }

    /// The die of step `step`, the top one for any step above it.
    pub fn die(&self, step: usize) -> Dice {
        self.dice[step.min(self.top())]
    }

    /// The highest step.
    pub fn top(&self) -> usize {
        self.dice.len().saturating_sub(1)
    }
}

/// How many skill rolls a level gives (everyone's base, and Intelligence's; the race's are its
/// own), and what a roll costs (`[rolls]` in `data/skills.toml`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RollRules {
    /// The rolls every level gives every character, whatever the class.
    pub base: u8,
    /// One more roll for an Intelligence score of this or more…
    pub intelligence_from: u8,
    /// …and one more for every this many points above it.
    pub intelligence_every: u8,
    /// The percent of a skill's marks a roll on it consumes, rounded up.
    pub spend: u8,
    /// The points of a skill's value that halve what its marks count for: the one brake on
    /// growth, the same for every skill.
    pub halving: u8,
    /// How many points each point of the character's affinity for the skill adds to `halving`
    /// ([`crate::world::affinity`]).
    pub affinity: u8,
    /// The affinity a trade gives with its skill ([`crate::talent::CraftEffect::Trade`]).
    pub trade: i32,
    /// The affinity a skill taught gives, with the race's ([`crate::talent::GrowthEffect::Trains`]).
    pub taught: i32,
    /// How a creature's level rolls go ([`crate::world::Actor::grow_to`]).
    #[serde(default)]
    pub creature: CreatureRolls,
}

/// The rolls of whoever chooses none and earns no marks: a creature that rises
/// (`[rolls.creature]` in `data/skills.toml`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureRolls {
    /// The marks each roll is taken to be of.
    pub marks: u8,
    /// The value past which a skill gets no more rolls.
    pub most: u8,
}

impl Default for RollRules {
    /// 2 for everyone; +1 at Intelligence 14, +2 at 18, …; a roll spends half the marks;
    /// every 25 points of value halve what the marks count for.
    fn default() -> Self {
        Self {
            base: 2,
            intelligence_from: 14,
            intelligence_every: 4,
            spend: 50,
            halving: 25,
            affinity: 1,
            trade: 2,
            taught: 1,
            creature: CreatureRolls {
                marks: 25,
                most: 100,
            },
        }
    }
}

impl RollRules {
    /// Checks that a halving takes at least a point of value, at the worst affinity too
    /// ([`RollRules::counted`] divides by it).
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.halved_every(*AFFINITY.start()) < 1 {
            return Err("rolls: `halving` must stay above 0 at the worst affinity".into());
        }
        Ok(())
    }

    /// The points of value that halve the marks at affinity `affinity`.
    fn halved_every(&self, affinity: i32) -> i32 {
        i32::from(self.halving) + i32::from(self.affinity) * affinity
    }

    /// The rolls an Intelligence score of `score` adds to a level's.
    pub fn for_intelligence(&self, score: u8) -> u8 {
        match score.checked_sub(self.intelligence_from) {
            Some(above) => 1 + above / self.intelligence_every.max(1),
            None => 0,
        }
    }

    /// What `marks` count for in a roll at value `value` on a skill of affinity `affinity`:
    /// `marks × ½^(value ÷ halving)`, rounded up, so that any mark counts for something. In fixed
    /// point, the same on every machine.
    pub fn counted(&self, marks: u8, value: u8, affinity: i32) -> u8 {
        const ONE: u64 = 1 << 30;
        let halving = self.halved_every(affinity) as u32;
        let mut share = ONE.checked_shr(u32::from(value) / halving).unwrap_or(0);
        // The part of a halving left over, a binary digit at a time: ½^½, ½^¼, …
        let (mut rest, mut root) = (u32::from(value) % halving, ONE / 2);
        for _ in 0..20 {
            root = (root * ONE).isqrt();
            rest *= 2;
            if rest >= halving {
                rest -= halving;
                share = share * root / ONE;
            }
        }
        (u64::from(marks) * share.max(1)).div_ceil(ONE) as u8
    }

    /// The marks a roll consumes of `marks`: [`RollRules::spend`] percent, rounded up.
    pub fn spent(&self, marks: u8) -> u8 {
        let spent = (u32::from(marks) * u32::from(self.spend)).div_ceil(100);
        u8::try_from(spent).unwrap_or(marks).min(marks)
    }
}

/// A trained skill: its value and the training marks gathered since its last level-up roll
/// (a reservoir of 0 to [`MOST_MARKS`]: they set the roll's die, [`Ladder`], and the roll
/// consumes some). 2 bytes: both are bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trained {
    pub value: u8,
    pub marks: u8,
}

impl Trained {
    /// Trained at `value`, no marks yet.
    pub const fn at(value: u8) -> Self {
        Self { value, marks: 0 }
    }

    /// `by` more marks, kept within [`MOST_MARKS`]: full marks stay full.
    pub fn add_marks(&mut self, by: u32) {
        let by = u8::try_from(by).unwrap_or(MOST_MARKS);
        self.marks = self.marks.saturating_add(by);
    }
}

impl Trained {
    /// A roll of `rolled` on it: its value grows by it (within [`MAX_VALUE`]), and the roll
    /// consumes its share of the marks ([`RollRules::spent`]). The one growth of a regular skill,
    /// a weapon skill, and a spell alike. Returns the points gained.
    pub fn grow(&mut self, rolled: i32, rules: &RollRules) -> u16 {
        let before = self.value;
        self.value = (i32::from(before) + rolled.max(0)).min(i32::from(MAX_VALUE)) as u8;
        self.marks -= rules.spent(self.marks);
        u16::from(self.value - before)
    }
}

/// How practised a skill whose marks count for `counted` at its value is, in [`PROGRESS_STEPS`]:
/// its step on the ladder ([`Ladder::step`]), scaled to the meter (0 at
/// `1d2`, 2 at `2d4`, full near the top). What the player senses of how big their next roll on
/// it is, never the marks or the die.
pub fn progress(counted: u8, ladder: &Ladder) -> u8 {
    let top = ladder.top().max(1);
    let step = ladder.step(counted);
    let cells = (step * usize::from(PROGRESS_STEPS)).div_ceil(top);
    cells.min(usize::from(PROGRESS_STEPS)) as u8
}

/// An actor's trained skills, by skill. A skill not here is untrained: it gives nothing and is
/// never shown. Saved and hashed as a map from skill index to [`Trained`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Skills(BTreeMap<SkillId, Trained>);

impl Skills {
    /// Whether the actor is trained in nothing.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The skill `id`, if trained.
    pub fn get(&self, id: SkillId) -> Option<Trained> {
        self.0.get(&id).copied()
    }

    /// The value of skill `id`; `None` if untrained (not the same as 0).
    pub fn value(&self, id: SkillId) -> Option<u16> {
        self.get(id).map(|t| u16::from(t.value))
    }

    /// Every trained skill, in skill order.
    pub fn iter(&self) -> impl Iterator<Item = (SkillId, Trained)> + '_ {
        self.0.iter().map(|(&id, &t)| (id, t))
    }

    /// Trains skill `id` (at 0 if it was untrained) and adds `by` to its value, within 0 to
    /// [`MAX_VALUE`].
    pub fn add(&mut self, id: SkillId, by: i32) {
        let trained = self.0.entry(id).or_default();
        let value = (i32::from(trained.value) + by).clamp(0, i32::from(MAX_VALUE));
        trained.value = value as u8;
    }

    /// One training mark for skill `id`, if trained (they gather until a level-up roll spends
    /// them, [`Skills::roll`]). Returns whether it was trained.
    pub fn mark(&mut self, id: SkillId) -> bool {
        self.add_marks(id, 1)
    }

    /// `by` training marks for skill `id`, if trained ([`Skills::mark`]). Returns whether it
    /// was trained.
    pub fn add_marks(&mut self, id: SkillId, by: u32) -> bool {
        let Some(trained) = self.0.get_mut(&id) else {
            return false;
        };
        trained.add_marks(by);
        true
    }

    /// A level-up roll of `rolled` on skill `id`, if trained ([`Trained::grow`]). Returns the points gained, `None` if untrained.
    pub fn roll(&mut self, id: SkillId, rolled: i32, rules: &RollRules) -> Option<u16> {
        let trained = self.0.get_mut(&id)?;
        Some(trained.grow(rolled, rules))
    }

    /// Whether a skill with a benefit of `effect` is trained, whatever it gives at its value
    /// (the Spot skill lets the actor notice hidden features in passing at all).
    pub fn trains_effect(&self, content: &Content, effect: Effect) -> bool {
        self.iter()
            .any(|(id, _)| (content.skill(id).benefits.iter()).any(|b| b.effect == effect))
    }

    /// What its skills give of `effect` with `bonus` added to some skills' values (what magic
    /// items add; `Actor::skill_effect`): a skill with a bonus gives as if its value were that
    /// much higher, and so does an untrained one, from 0. Values stay within 0 to
    /// [`MAX_VALUE`]. Each is read at how far its value (with `bonus`) stands above `floor`,
    /// nothing at or below it (Knowledge's resist against a creature of level `floor`,
    /// [`Effect::Resist`]; `floor` 0 reads the values themselves).
    pub(crate) fn effect_above(
        &self,
        content: &Content,
        effect: Effect,
        bonus: &[(SkillId, i32)],
        floor: u16,
    ) -> i32 {
        if bonus.is_empty() {
            return self
                .iter()
                .map(|(id, t)| {
                    (content.skill(id).benefits.iter())
                        .filter(|b| b.effect == effect)
                        .map(|b| b.at(u16::from(t.value).saturating_sub(floor)))
                        .sum::<i32>()
                })
                .sum();
        }
        (self.values_with(bonus))
            .map(|(id, value)| {
                (content.skill(id).benefits.iter())
                    .filter(|b| b.effect == effect)
                    .map(|b| b.at(value.saturating_sub(floor)))
                    .sum::<i32>()
            })
            .sum()
    }

    /// Whether a skill giving `effect` stands above `floor`, its value with `bonus` counted
    /// (Knowledge above a creature's level: what it knows of it, `world/skills/knowledge.rs`), even
    /// where the margin is too small for the benefit's curve to give anything yet.
    pub fn stands_above(
        &self,
        content: &Content,
        effect: Effect,
        bonus: &[(SkillId, i32)],
        floor: u16,
    ) -> bool {
        (self.values_with(bonus)).any(|(id, value)| {
            value > floor
                && content
                    .skill(id)
                    .benefits
                    .iter()
                    .any(|b| b.effect == effect)
        })
    }

    /// Every skill trained or raised by `bonus`, by id, with its value with the bonus counted.
    fn values_with(&self, bonus: &[(SkillId, i32)]) -> impl Iterator<Item = (SkillId, u16)> {
        let mut ids: Vec<SkillId> = self.0.keys().copied().collect();
        ids.extend(bonus.iter().map(|&(id, _)| id));
        ids.sort();
        ids.dedup();
        ids.into_iter().map(|id| {
            let base = self.value(id).map_or(0, i32::from);
            let more: i32 = (bonus.iter())
                .filter(|(s, _)| *s == id)
                .map(|(_, v)| v)
                .sum();
            (id, (base + more).clamp(0, i32::from(MAX_VALUE)) as u16)
        })
    }
}

impl FromIterator<(SkillId, Trained)> for Skills {
    fn from_iter<I: IntoIterator<Item = (SkillId, Trained)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl fmt::Display for SkillId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "skill {}", self.0)
    }
}

/// Grants (a race's or a class's `skills`) as data gives them, in skill order.
pub fn grants(mut data: Vec<(SkillId, Dice)>) -> Vec<(SkillId, Dice)> {
    data.sort_by_key(|&(id, _)| id);
    data
}

/// Rolls `grants` from `rng` in their order (fixed numbers draw nothing) and adds each to
/// `skills`, training those it names.
pub fn roll_grants(grants: &[(SkillId, Dice)], skills: &mut Skills, rng: &mut Rng) {
    for &(id, dice) in grants {
        skills.add(id, dice.roll(rng));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(at: &[u16], every: Option<u16>) -> Benefit {
        Benefit {
            effect: Effect::Dodge,
            growth: Growth::Steps {
                at: at.to_vec(),
                every,
            },
        }
    }

    fn spec(text: &str) -> Result<Benefit, String> {
        #[derive(Deserialize)]
        struct One {
            benefit: BenefitSpec,
        }
        let one: One = toml::from_str(&format!("benefit = {text}")).map_err(|e| e.to_string())?;
        one.benefit.resolve()
    }

    #[test]
    fn steps_count_the_thresholds_reached_then_every_so_many_points() {
        // Dodging's Dodge: +1 at 20, 40, 60, 80, 100, then +1 per 25 past 100.
        let dodge = steps(&[20, 40, 60, 80, 100], Some(25));
        let at = |v| dodge.at(v);
        assert_eq!(
            [0, 19, 20, 39, 40, 99, 100, 124, 125, 150, 200].map(at),
            [0, 0, 1, 1, 2, 4, 5, 5, 6, 7, 9]
        );
        // One per 10 points.
        let listen = steps(&[], Some(10));
        assert_eq!([0, 9, 10, 55, 100].map(|v| listen.at(v)), [0, 0, 1, 5, 10]);
        // Steps alone stop at the last.
        assert_eq!(steps(&[10, 20], None).at(500), 2);
    }

    #[test]
    fn curves_run_straight_between_points_and_level_off_after_the_last() {
        let quiet = Benefit {
            effect: Effect::Quiet,
            growth: Growth::Curve(vec![(0, 0), (100, 60), (150, 75)]),
        };
        let at = |v| quiet.at(v);
        assert_eq!(
            [0, 1, 2, 50, 99, 100, 101, 125, 150, 999].map(at),
            [0, 0, 1, 30, 59, 60, 60, 67, 75, 75]
        );
    }

    #[test]
    fn benefits_parse_and_refuse_bad_growth() {
        assert_eq!(
            spec("{ effect = \"dodge\", steps = [20, 40], every = 25 }"),
            Ok(steps(&[20, 40], Some(25)))
        );
        assert_eq!(
            spec("{ effect = \"travel\", curve = [[0, 0], [100, 20]] }").map(|b| b.at(50)),
            Ok(10)
        );
        for (text, why) in [
            (
                "{ effect = \"dodge\" }",
                "needs `steps`, `every`, or a `curve`",
            ),
            ("{ effect = \"dodge\", every = 0 }", "at least 1"),
            (
                "{ effect = \"quiet\", curve = [[5, 0], [100, 60]] }",
                "at value 0",
            ),
            (
                "{ effect = \"quiet\", curve = [[0, 0]] }",
                "at least two points",
            ),
            (
                "{ effect = \"quiet\", curve = [[0, 0], [0, 5]] }",
                "must rise",
            ),
            (
                "{ effect = \"burden\", curve = [[0, 0], [100, 120]] }",
                "within 0 to 100",
            ),
            (
                "{ effect = \"quiet\", curve = [[0, 0], [9, 9]], steps = [3] }",
                "not both",
            ),
            ("{ effect = \"luck\", every = 3 }", "unknown variant `luck`"),
        ] {
            let err = spec(text).unwrap_err();
            assert!(err.contains(why), "{text}: {err}");
        }
    }

    #[test]
    fn the_ladder_steps_up_with_the_marks() {
        let ladder = Ladder::default();
        assert_eq!(ladder.check(), Ok(()));
        let die = |marks| ladder.die(ladder.step(marks)).to_string();
        assert_eq!(
            [0, 4, 5, 11, 12, 25, 50, 99, 100, 150, 200, 254, 255].map(die),
            [
                "1d2", "1d2", "1d3", "1d3", "1d5", "2d4", "3d3", "3d3", "3d4", "3d5", "4d4", "4d4",
                "4d5"
            ]
        );
        assert_eq!(ladder.die(99).to_string(), "4d5", "above the top, the top");
        for bad in [
            Ladder {
                marks: vec![0],
                dice: vec![],
            },
            Ladder {
                marks: vec![0, 5],
                dice: vec![Dice::fixed(1)],
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn rolls_grow_a_trained_skill_and_spend_half_its_marks() {
        let rules = RollRules::default();
        let (stealth, listen) = (SkillId(3), SkillId(5));
        let mut skills = Skills::default();
        assert!(skills.is_empty());
        assert!(!skills.mark(stealth), "no marks for an untrained skill");
        assert_eq!(skills.roll(stealth, 3, &rules), None);
        assert_eq!(skills.get(stealth), None);
        skills.add(stealth, 0);
        assert_eq!(
            skills.value(stealth),
            Some(0),
            "trained at 0 is not untrained"
        );
        for _ in 0..50 {
            assert!(skills.mark(stealth));
        }
        assert_eq!(skills.value(stealth), Some(0), "marks alone raise nothing");
        // 50 → 25 → 12 → 6 → 3: each roll spends half the marks, rounded up.
        assert_eq!(skills.roll(stealth, 7, &rules), Some(7));
        assert_eq!(
            skills.get(stealth),
            Some(Trained {
                value: 7,
                marks: 25
            })
        );
        skills.roll(stealth, 1, &rules);
        assert_eq!(skills.get(stealth).map(|t| t.marks), Some(12));
        skills.roll(stealth, 1, &rules);
        skills.roll(stealth, 1, &rules);
        assert_eq!(skills.get(stealth).map(|t| t.marks), Some(3));
        // What is rolled is what is added, however high the value.
        skills.add(listen, 200);
        assert_eq!(skills.roll(listen, 5, &rules), Some(5));
        // Values stay within 0 to 255.
        skills.add(stealth, -50);
        assert_eq!(skills.value(stealth), Some(0));
        skills.add(stealth, 5000);
        assert_eq!(skills.roll(stealth, 9, &rules), Some(0));
        assert_eq!(skills.value(stealth), Some(MAX_VALUE));
        assert_eq!(
            skills.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            [stealth, listen]
        );
    }

    /// Marks gather to [`MOST_MARKS`] and stay there.
    #[test]
    fn marks_stop_at_255() {
        let id = SkillId(3);
        let mut skills = Skills::default();
        skills.add(id, 0);
        assert!(skills.add_marks(id, 250));
        assert!(skills.add_marks(id, 10));
        assert_eq!(skills.get(id).map(|t| t.marks), Some(MOST_MARKS));
        assert!(skills.add_marks(id, 100_000));
        assert_eq!(skills.get(id).map(|t| t.marks), Some(MOST_MARKS));
    }

    /// A skill's value and marks are a byte each: 2 bytes a trained skill.
    #[test]
    fn a_trained_skill_is_two_bytes() {
        assert_eq!(std::mem::size_of::<Trained>(), 2);
    }

    #[test]
    fn intelligence_adds_a_roll_from_14_and_every_4_more() {
        let rules = RollRules::default();
        assert_eq!(
            [3, 13, 14, 17, 18, 21, 22, 40].map(|s| rules.for_intelligence(s)),
            [0, 0, 1, 1, 2, 2, 3, 7]
        );
        assert_eq!(
            [0, 1, 2, 3, 49, 50].map(|m| rules.spent(m)),
            [0, 1, 1, 2, 25, 25]
        );
    }

    /// The one rule of diminishing returns, worked out by hand: a halving every 25 points of
    /// value, one point more for each point of affinity, rounded up.
    #[test]
    fn a_value_halves_what_marks_count_for() {
        let rules = RollRules {
            halving: 25,
            affinity: 1,
            ..RollRules::default()
        };
        for (marks, value, affinity, counted) in [
            (100, 0, 0, 100),
            (100, 25, 0, 50),
            (100, 50, 0, 25),
            (100, 75, 0, 13), // 12.5
            (60, 20, 0, 35),  // 60 × 0.574 = 34.5
            (100, 40, 0, 33), // 100 × 0.330 = 32.99
            // By the affinity: a halving every 21 points to every 31.
            (100, 42, -4, 25),
            (100, 60, 5, 25),
            (100, 62, 6, 25),
            // A few marks are not lost, and never grow.
            (5, 1, 0, 5),
            (1, 1, 0, 1),
            (1, 255, -4, 1),
            // Both ends: full marks, no marks.
            (255, 0, -4, 255),
            (255, 0, 6, 255),
            (255, 255, -4, 1),
            (255, 255, 6, 1),
            (0, 0, 6, 0),
            (0, 255, 0, 0),
        ] {
            let why = format!("{marks} marks at {value}, affinity {affinity}");
            assert_eq!(rules.counted(marks, value, affinity), counted, "{why}");
        }
    }

    #[test]
    fn the_meter_shows_the_ladder_step_coarsely() {
        let ladder = Ladder::default();
        let at = |counted| progress(counted, &ladder);
        assert_eq!(
            [0, 5, 12, 25, 50, 100, 150, 200, 255].map(at),
            [0, 1, 1, 2, 2, 3, 3, 4, 4]
        );
    }

    #[test]
    fn skills_serialize_by_index_and_round_trip() {
        let mut skills = Skills::default();
        skills.add(SkillId(2), 17);
        skills.add(SkillId(0), 0);
        skills.mark(SkillId(2));
        let json = serde_json::to_string(&skills).expect("serializes");
        assert_eq!(
            json,
            r#"{"0":{"value":0,"marks":0},"2":{"value":17,"marks":1}}"#
        );
        let back: Skills = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, skills);
    }

    #[test]
    fn grants_resolve_and_roll_in_skill_order() {
        let dice = |t: &str| t.parse::<Dice>().expect("dice");
        let resolved = grants(vec![
            (SkillId(2), dice("2d6+10")),
            (SkillId(0), Dice::fixed(5)),
        ]);
        assert_eq!(
            resolved,
            [(SkillId(0), Dice::fixed(5)), (SkillId(2), dice("2d6+10"))]
        );
        let mut rng = Rng::stream(1, "skills-test");
        let mut skills = Skills::default();
        roll_grants(&resolved, &mut skills, &mut rng);
        assert_eq!(skills.value(SkillId(0)), Some(5));
        assert!((12..=22).contains(&skills.value(SkillId(2)).expect("rolled")));
        assert_eq!(skills.value(SkillId(1)), None);
        let mut again = Rng::stream(1, "skills-test");
        assert_eq!(
            skills.value(SkillId(2)).map(i32::from),
            Some(dice("2d6+10").roll(&mut again))
        );
    }
}
