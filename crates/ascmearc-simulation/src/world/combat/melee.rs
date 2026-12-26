//! One melee attack from beginning to end, whoever makes it ([`World::melee_attack`]): the first
//! blow, what it leaves at once, the further blows, what the end of an attack brings, the feint.
//!
//! Every attack goes through it: a plain one ([`World::attack`]), a kick, a smite, a palm's blow,
//! a weapon technique's. What an attack leaves out on purpose stands in its [`MeleeAttack`]: only
//! a plain attack strikes further blows, and only it and a kick feint. A free blow is no attack of
//! its own: it is struck alone (`free_blow.rs`).

use super::blow::Made;
use super::free_blow;
use super::hands::Hand;
use super::knockback::Knock;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::{ActionKind, Content, Role};
use crate::geom::Dir;
use crate::lang::MessageId;
use crate::talent::PalmBlow;
use crate::world::{Actor, ActorId, AttackSkills, World};

/// A melee blow to strike: made with what, and how.
#[derive(Clone, Debug)]
pub(in crate::world) struct MeleeBlow {
    pub(in crate::world) made: Made,
    pub(in crate::world) profile: Profile,
    /// Made with the foot, and said so.
    pub(in crate::world) kick: bool,
}

impl MeleeBlow {
    /// `me`'s blow with what lies at `item` of its inventory, or with what it wields
    /// ([`Made::melee`]), as `profile` says.
    pub(in crate::world) fn of(
        me: &Actor,
        item: Option<usize>,
        profile: Profile,
        content: &Content,
    ) -> Self {
        Self {
            made: Made::melee(me, item, content),
            profile,
            kick: false,
        }
    }

    /// The first blow of `me`'s plain attack: with what it wields, and with a shield in each hand
    /// a bash (`two_shields.rs`).
    fn plain(me: &Actor, content: &Content) -> Self {
        match me.opening_bash(content) {
            Some((_, profile)) => Self::of(me, me.blow_item(content), profile, content),
            None => Self::of(me, None, me.melee(content), content),
        }
    }

    /// `me`'s kick: an unarmed blow whatever the hands hold, drawing on unarmed fighting and no
    /// style ([`Actor::kick`]).
    fn kick(me: &Actor, content: &Content) -> Self {
        Self {
            made: Made {
                hand: None,
                skills: AttackSkills::only(content.weapon_skills().of_role(Role::Unarmed)),
                ..Made::melee(me, None, content)
            },
            profile: me.kick(content),
            kick: true,
        }
    }
}

/// What an attack's first blow leaves at once, before anything answers it.
#[derive(Clone, Debug)]
pub(in crate::world) enum Leaves {
    Nothing,
    /// A palm's status on one it wounds, and the line that tells of it (`ascetic.rs`).
    Palm(PalmBlow, Option<MessageId>),
    /// Word that a sure critical found no vitals (`ambush.rs`).
    NoVitals,
}

/// A melee attack: who strikes whom, the first blow, and what comes after it.
#[derive(Clone, Debug)]
pub(in crate::world) struct MeleeAttack {
    pub(in crate::world) by: ActorId,
    pub(in crate::world) at: ActorId,
    /// Whether the player, striking, sees the target.
    pub(in crate::world) seen: bool,
    pub(in crate::world) first: MeleeBlow,
    pub(in crate::world) leaves: Leaves,
    /// Further blows follow the first: the off hand's, a shield's, a grown hand's, the other
    /// natural attacks.
    pub(in crate::world) more: bool,
    /// The end of an attack brings its free blows (`free_blow.rs`); not over a pace between: the
    /// foe stands too far to answer, and nobody is beside to cleave on to.
    pub(in crate::world) answered: bool,
    /// Whoever is trained in Bluff feints once it is over (`world/skills/feint.rs`).
    pub(in crate::world) feints: bool,
}

impl MeleeAttack {
    /// `by`'s attack of one blow, `first`, at `at`, which the player `seen` or not.
    pub(in crate::world) fn single(by: ActorId, at: ActorId, seen: bool, first: MeleeBlow) -> Self {
        Self {
            by,
            at,
            seen,
            first,
            leaves: Leaves::Nothing,
            more: false,
            answered: true,
            feints: false,
        }
    }
}

impl World {
    /// Strikes `attack` (the module docs). Returns its first blow, if one was struck.
    pub(in crate::world) fn melee_attack(
        &mut self,
        attack: MeleeAttack,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let MeleeAttack { by, at, seen, .. } = attack;
        // Every blow of it is one sequence: unaware is asked once (`ambush.rs`).
        self.open_sequence(by, at);
        let first = self.strike_melee((by, at), seen, attack.first, true, events);
        match attack.leaves {
            Leaves::Nothing => {}
            Leaves::Palm(palm, line) => self.palm_lands(at, first, (palm, line), events),
            Leaves::NoVitals => self.no_vital_spot(first),
        }
        let mut parried = free_blow::parried(first);
        if attack.more {
            parried |= self.further_blows((by, at), seen, first, events);
        }
        self.close_sequence();
        if attack.answered {
            self.after_attack(by, at, parried, events);
        }
        if attack.feints {
            self.feint_rider(by, at, events);
        }
        first
    }

    /// The blows after the `first` of `by`'s attack on `at`: each hand's in turn (`hands.rs`), each
    /// struck before the next is decided, until either has fallen. Whether one was parried.
    pub(super) fn further_blows(
        &mut self,
        (by, at): (ActorId, ActorId),
        seen: bool,
        first: Option<Blow>,
        events: &mut Vec<Event>,
    ) -> bool {
        let hit = first.is_some_and(|b| b.strike.is_hit());
        let hands = (self.state.actors.get(&by))
            .map_or_else(Vec::new, |me| me.further_hands(&self.content));
        let mut parried = false;
        for hand in hands {
            if !self.stands(by) || !self.stands(at) {
                break;
            }
            let Some(blow) = self.hand_blow((by, at), hand, hit, events) else {
                continue;
            };
            let with = (blow.with)
                .and_then(|i| Some(self.state.actors.get(&by)?.inventory.get(i)?.object));
            let struck = self.strike_more(blow, seen, events);
            parried |= free_blow::parried(struck);
            if hand == Hand::Other {
                self.both_hands(by, at, (first, struck), with, events);
            }
        }
        // Its natural attacks after the first: a dragon's claws and bite (`natural.rs`).
        parried | self.more_natural_blows((by, at), seen, events)
    }

    /// `by` strikes `at` one `blow`, with its noise if `noisy`: the player's said as it is
    /// struck, by whether they `seen` the target; a creature's told by its event.
    pub(super) fn strike_melee(
        &mut self,
        (by, at): (ActorId, ActorId),
        seen: bool,
        blow: MeleeBlow,
        noisy: bool,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        if by == self.state.player {
            return self.player_strikes(at, seen, blow, noisy, events);
        }
        self.resolve(by, at, blow.made, blow.profile, noisy, events)
    }

    /// Actor `id` strikes at `target` beside it (`Plan::Strike`) in its own way: a vortex bursts
    /// (`creature_burst.rs`), Holy wrath's swing takes every hostile beside, from the one attacked
    /// (`holy_wrath.rs`), anyone else makes a plain attack. Returns the price, set as the attack
    /// begins (every attack's is), before the blows.
    pub(in crate::world) fn strike(
        &mut self,
        id: ActorId,
        target: ActorId,
        events: &mut Vec<Event>,
    ) -> i64 {
        let price = self.blow_price(id);
        if self.bursts_on_touch(id) {
            self.creature_bursts(id, events);
        } else if let Some(around) = self.wrath_around(id, target) {
            let (here, there) = (self.state.actors[&id].pos, self.state.actors[&target].pos);
            let from = Dir::from_delta(there.x - here.x, there.y - here.y).unwrap_or(Dir::N);
            self.strike_around(id, around, from, 0, events);
        } else {
            self.attack(id, target, events);
        }
        price
    }

    /// The energy price of actor `id`'s melee attack, with what it strikes with.
    pub(in crate::world) fn blow_price(&self, id: ActorId) -> i64 {
        let with = self.state.actors[&id].blow_item(&self.content);
        let skills = self.skills_of(id, AttackKind::Melee, None);
        self.attack_price(id, ActionKind::Melee, with, skills)
    }

    /// Actor `by`'s plain attack on `at` in melee: a blow with what it wields (else its natural
    /// attack, else its bare hands) and all that may follow. Returns the first blow, if one was
    /// struck.
    pub(in crate::world) fn attack(
        &mut self,
        by: ActorId,
        at: ActorId,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let first = MeleeBlow::plain(self.state.actors.get(&by)?, &self.content);
        let seen = self
            .perception
            .sees_actors_at(self.state.actors.get(&at)?.pos);
        let attack = MeleeAttack {
            more: true,
            feints: true,
            ..MeleeAttack::single(by, at, seen, first)
        };
        self.melee_attack(attack, events)
    }

    /// The player kicks `target`, which they `seen` or not, in `dir`; with Breaker the foe reels
    /// a cell back, once all the attack brings is done.
    pub(in crate::world) fn player_kicks(
        &mut self,
        target: ActorId,
        dir: Dir,
        seen: bool,
        events: &mut Vec<Event>,
    ) {
        let me = self.state.player();
        let breaks = me.talent_mods(&self.content).offence.kick_back;
        let attack = MeleeAttack {
            feints: true,
            ..MeleeAttack::single(me.id, target, seen, MeleeBlow::kick(me, &self.content))
        };
        let me = me.id;
        let struck = self.melee_attack(attack, events);
        if breaks {
            self.knock_back((me, target), dir, struck, Knock::PACE, events);
        }
    }
}
