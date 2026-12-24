//! What a running world keeps beside its state and never saves, grouped by how long it lasts:
//! each group is made anew whole (`World::after_action` for the action's and the blow's, as a
//! world is made or loaded for the counts), so no field outlives its group by being forgotten.

use crate::action::Event;
use crate::lang::Msg;
use crate::world::combat::{gather, trample, weapon_active};
use crate::world::levels::encounter;
use crate::world::people::talk::Mutter;
use crate::world::turn::stepwise::Pending;
use crate::world::{Actor, ActorId};
use std::collections::BTreeMap;

/// The long action under way: what its turns do beyond a wait's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::world) enum Long {
    #[default]
    None,
    /// A wait of an hour or a smoke (`World::rest_on`): the player heals faster.
    Rest,
    /// A search, which is waiting: sounds heard then train Listen.
    Search,
    /// A run (`World::run_step`): seen through to its end, it trains no Willpower (`keep_end`).
    Run,
}

/// What the player's action under way keeps, from `World::start` to `World::after_action`.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct ActionState {
    /// Creatures that died, as they were: what they did is said when it is perceived.
    pub fallen: Vec<Actor>,
    /// Those whose death was said as it happened, with the blow that dealt it: perception says
    /// every other one the player sees.
    pub told: Vec<ActorId>,
    /// The player's death ([`Event::Died`]): kept apart, for the blow that brought it on may keep
    /// none of its events. Perceived, and said, last.
    pub death: Option<Event>,
    /// What the player's kills earned them: said after the attack's own messages.
    pub news: Vec<Msg>,
    /// Notes the action earned: said after its own messages and the news, as notes that do not
    /// stop a rest (an alignment band crossed, `alignment.rs`).
    pub notes: Vec<Msg>,
    /// What is said while an act's lines are held back (`World::aside`).
    pub held: Option<Vec<Msg>>,
    /// The sleeper the player's attack found asleep (`surprise.rs`): its waking is said after
    /// the attack's own line ("You hit the sleeping goblin.").
    pub sleeper_struck: Option<ActorId>,
    /// Lines muttered during the turn: said when perception runs, if the player heard them.
    pub mutters: Vec<Mutter>,
    /// The mutters the rest under way has logged (`talk.rs`).
    pub mutters_logged: u32,
    pub long: Long,
    /// The creatures whose last turn in a rest was paid for ahead, many times over
    /// (`World::pays_ahead`), and what one action of it costs.
    pub ahead: BTreeMap<ActorId, i64>,
    /// Whether a stretch of a long action is under way (`World::keep_stretch`), as for any
    /// long action (a dig, a study): the notes logged meanwhile are
    /// [`crate::lang::Entry::passing`].
    pub working: bool,
    /// Whether the player's step this turn was a Swim check already (`swim.rs`): the turn asks
    /// no second.
    pub stroked: bool,
    /// Whether the player broke free of something (`World::struggle`): refused after all, the
    /// action has still changed that.
    pub freed: bool,
    /// The intensity of what the player did (`health/hunger.rs`, `World::exert`): 0 for
    /// none, burned as its turn runs (`World::burn_exertion`).
    pub exertion: u16,
    /// The price of the turns the player sleeps on through this turn (`den.rs` `World::doze`):
    /// 0 when they do not; a blow before they are ready gives back what is left.
    pub dozing: i64,
    /// The run or the wait under way between its steps (`world/turn/stepwise.rs`).
    pub pending: Option<Box<Pending>>,
    /// The player's weapon active: what its attack does beyond a plain one, read where that is
    /// resolved (`weapon_active.rs`).
    pub technique: weapon_active::Technique,
    /// What the action did toward a unique's momentum (`gather.rs`).
    pub footwork: gather::Underway,
    /// The trample chain of the player's attack (`trample.rs`).
    pub chain: trample::Chain,
    /// The area an encounter on the map opens once the action is over (`encounter.rs`).
    pub opening: Option<encounter::Opening>,
    /// [`crate::action::Outcome::fallbacks`].
    pub fallbacks: Vec<(String, u64)>,
}

/// What one blow is struck with beyond its arguments, set as it begins and taken or cleared as
/// it ends: at rest between blows, which `World::after_action` checks.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct BlowState {
    /// Whether the missile that just reached someone was caught (Diamond soul, `ascetic.rs`):
    /// its flight ends there, and it falls.
    pub caught: bool,
    /// The creature a spell with `crystal` is striking (Soulglass, `crystal.rs`): if it dies of
    /// the blow it leaves crystals, not a corpse.
    pub glassing: Option<ActorId>,
    /// The thrust-through under way (Gār's, `thrust.rs`): its percent of the blow's damage,
    /// taken by the next `World::resolve`.
    pub thrusting: Option<u8>,
    /// The multi-attack under way (`ambush.rs`): its attacker and target, and whether its
    /// first blow found the target unaware (`None` before it is struck).
    pub sequence: Option<(ActorId, ActorId, Option<bool>)>,
    /// Who rigged the trap going off, if the player did (`trap.rs`, `rig.rs`): its blows are
    /// theirs.
    pub rigger: Option<ActorId>,
    /// How many powers deep the world is, one set off by another (`powers.rs`).
    pub chain: u8,
}

impl BlowState {
    /// Whether no blow is under way. Names every field, so one added does not compile until it
    /// is placed.
    pub fn at_rest(&self) -> bool {
        let Self {
            caught,
            glassing,
            thrusting,
            sequence,
            rigger,
            chain,
        } = self;
        !caught
            && glassing.is_none()
            && thrusting.is_none()
            && sequence.is_none()
            && rigger.is_none()
            && *chain == 0
    }
}

/// What has happened since the world was made or loaded, counted: a long action stops, or
/// looks again, when one of them moves.
#[derive(Clone, Debug, Default)]
pub(in crate::world) struct Counts {
    /// Messages logged: a rest stops when it changes.
    pub said: u64,
    /// Times an actor froze (`World::freeze_chunk`, `World::stepped_in`): a turn asks whether a
    /// scheduled creature froze only once this has moved since the turn began (`schedule.rs`).
    pub freezes: u64,
    /// [`Counts::freezes`] when pursuers left behind were last looked for (`pursuer.rs`).
    pub left_behind: Option<u64>,
    /// Changes the player could perceive: a trap going off, a sound they hear, their own move, a
    /// flash, a disease's news, a turn's event a long action may stop for (`World::stamp_kept`);
    /// a creature made counts by its id (`World::stamp`).
    pub perceivable: u64,
    /// Changes of sight on any level (`World::set_terrain_on`): a rest keeps the player's line
    /// of sight while it is unchanged.
    pub reshaped: u64,
    /// Hidden features the player found: searching for a while stops when one is found
    /// (`search.rs`).
    pub found: u64,
}

impl crate::world::World {
    /// Whether the player rests: they heal faster.
    pub(in crate::world) fn resting(&self) -> bool {
        self.action.long == Long::Rest
    }
}
