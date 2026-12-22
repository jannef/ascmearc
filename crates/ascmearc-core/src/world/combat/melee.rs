//! One melee attack from beginning to end, whoever makes it ([`World::melee_attack`]): the first
//! blow, what it leaves at once, the further blows, what the end of an attack brings, the feint.
//!
//! Every attack goes through it: a plain one ([`World::attack`], the player's
//! [`World::player_attacks`]), a kick, a smite, a palm's blow, a weapon technique's. What an
//! attack leaves out on purpose stands in its [`MeleeAttack`]: only a plain attack strikes
//! further blows, and only it and a kick feint. A free blow is no attack of its own: it is
//! struck alone (`free_blow.rs`).

use super::free_blow;
use super::hands::Hand;
use super::knockback::Knock;
use crate::action::{AttackKind, Event};
use crate::combat::{Blow, Profile};
use crate::content::{Content, ObjectId, Role};
use crate::geom::Dir;
use crate::lang::MessageId;
use crate::talent::PalmBlow;
use crate::world::{Actor, ActorId, AttackSkills, World};

/// A melee blow to strike: made with what, and how.
#[derive(Clone, Debug)]
pub(in crate::world) struct MeleeBlow {
    /// A shield or the off hand's weapon; `None` for what the striker wields, else its natural
    /// attack or bare hands.
    pub(in crate::world) with: Option<ObjectId>,
    pub(in crate::world) profile: Profile,
    pub(in crate::world) skills: AttackSkills,
    /// Made with the foot, and said so.
    pub(in crate::world) kick: bool,
}

impl MeleeBlow {
    /// `me`'s blow made `with` something in hand (or not) as `profile` says.
    pub(in crate::world) fn of(
        me: &Actor,
        with: Option<ObjectId>,
        profile: Profile,
        content: &Content,
    ) -> Self {
        Self {
            with,
            profile,
            skills: me.attack_skills(content, AttackKind::Melee, with),
            kick: false,
        }
    }

    /// The first blow of `me`'s plain attack: with what it wields, and with a shield in each hand
    /// a bash (`two_shields.rs`).
    fn plain(me: &Actor, content: &Content) -> Self {
        match me.opening_bash(content) {
            Some((shield, profile)) => Self::of(me, Some(shield), profile, content),
            None => Self::of(me, None, me.melee(content), content),
        }
    }

    /// `me`'s kick: an unarmed blow whatever the hands hold, drawing on unarmed fighting and no
    /// style ([`Actor::kick`]).
    fn kick(me: &Actor, content: &Content) -> Self {
        Self {
            with: None,
            profile: me.kick(content),
            skills: AttackSkills::only(content.weapon_skills().of_role(Role::Unarmed)),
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
    /// Further blows follow the first: the off hand's, a shield's, a grown hand's, a creature's
    /// other natural attacks.
    pub(in crate::world) more: bool,
    /// The end of an attack brings its free blows (`free_blow.rs`); not over a pace between: the
    /// foe stands too far to answer, and nobody is beside to cleave on to.
    pub(in crate::world) answered: bool,
    /// Whoever is trained in Bluff feints once it is over (`world/skills/feint.rs`).
    pub(in crate::world) feints: bool,
}

impl MeleeAttack {
    /// The player's attack of one blow, `first`, at `at`, which they `seen` or not.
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
            let with = blow.with;
            let struck = self.strike_more(blow, seen, events);
            parried |= free_blow::parried(struck);
            if hand == Hand::Other {
                self.both_hands(by, at, (first, struck), with, events);
            }
        }
        // A creature's natural attacks after the first: a dragon's claws and bite
        // (`natural.rs`). The player in such a form strikes with the first alone.
        if by != self.state.player {
            parried |= self.more_natural_blows(by, at, events);
        }
        parried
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
        let made = (AttackKind::Melee, blow.with, blow.skills);
        self.resolve(by, at, made, blow.profile, noisy, events)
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
        self.plain_attack((by, at), false, events)
    }

    /// The player's plain attack on `target`, which they `seen` or not. Whether its first blow
    /// hit.
    pub(in crate::world) fn player_attacks(
        &mut self,
        target: ActorId,
        seen: bool,
        events: &mut Vec<Event>,
    ) -> bool {
        let player = self.state.player;
        (self.plain_attack((player, target), seen, events)).is_some_and(|b| b.strike.is_hit())
    }

    fn plain_attack(
        &mut self,
        (by, at): (ActorId, ActorId),
        seen: bool,
        events: &mut Vec<Event>,
    ) -> Option<Blow> {
        let first = MeleeBlow::plain(self.state.actors.get(&by)?, &self.content);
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
        let struck = self.melee_attack(attack, events);
        if breaks {
            self.knock_back(target, dir, struck, Knock::PACE, events);
        }
    }
}
