//! Sacrifice (`docs/dev/prayer.md` "Sacrifice"; the design `docs/design/sacrifice.md` §2.1 step
//! 1, §2.2, §2.3): what a prayer at an altar is while something the player's god takes, or
//! something that offends it, lies on it.
//!
//! - **Where**: a hearer that takes worship ([`Hearer::worships`]) at an altar: a living altar of
//!   the player's side, any living altar for a faith of no side (the Big Ones). Communion with the
//!   dark has no stone to lay things on, and the other side's altar (heresy) and an old one (the
//!   gamble) touch nothing that lies there.
//! - **When**: before the prayer and the worship, at any standing, whatever ails the player, while
//!   anything on the altar's cell is **wanted** (matched by a row of their god's offerings:
//!   `piety.toml`'s side base with the faith's own over it, `content/offering.rs`) or
//!   **offends** (an offences row, which wins over an offering's), and is neither a unique nor a
//!   thing a quest asks for (no softlocking the win). So is the **living** creature standing on
//!   the altar ([`World::altar_victim`]): the player's ally or a helpless one (asleep, flat-footed,
//!   or held where it stands), never a summoned or risen one, a unique, a named one, or one a quest
//!   escorts. Nothing wanted and nothing offensive: the prayer or the worship goes ahead and
//!   nothing on the altar is touched.
//! - **What**: a cast's time; everything wanted or offensive is consumed, everything else left
//!   lying. A creature taken dies by the player's hand ([`World::dies`]: the kill's experience,
//!   deeds, and alignment, as any kill), after its line (`altar_slay`), and leaves no corpse; what
//!   it carried falls on the altar, no part of this offering.
//! - **An offering**: worth its things' worth in gold (`[sacrifice]`, [`SacrificeRules::worth`]:
//!   a stack's value, magic not counted, a coin of `coins` at its rate, a corpse `corpse` gold a
//!   level of its creature; a living creature `living` gold a level), each times its row's
//!   percent; it buys a point of piety per `gold` (never past the normal range) and eases the
//!   strain by `ease` percent of that. The `sacrifice` line (`sacrifice_great` from `great`
//!   piety), then `spurned` if anything was left; a band crossed says its note. No price, no
//!   strain added, no wrath, no draw.
//! - **An offence** spoils it: nothing is bought and nothing eased; the strain rises by the
//!   gravest offence's `strain`, and divine wrath falls once (`wrath.rs`, [`Trigger::Offence`]),
//!   its line the `offended` one, its tier never below that offence's `least_wrath`.
//!
//! [`SacrificeRules::worth`]: crate::content::SacrificeRules::worth
//! [`World::dies`]: crate::world::World::dies

use super::pray::Hearer;
use super::wrath::Trigger;
use crate::action::Event;
use crate::content::{ActionKind, Content, CreatureId, FaithId, ObjectId, Offence};
use crate::geom::Pos;
use crate::lang::Msg;
use crate::msg;
use crate::object::Stack;
use crate::world::{ActorId, ActorKind, AllySource, Quests, Spent, World};
use std::collections::BTreeSet;

/// What a thing, or a creature, on the altar is to the god.
#[derive(Clone, Copy)]
enum Verdict {
    /// Taken, counting for this percent of its worth.
    Wanted(u16),
    Offends(Offence),
}

/// What `stack` is to `faith`'s god, if anything: an offence, else an offering; a unique or one
/// of `quest`'s objects is nothing to any god.
fn judge(
    content: &Content,
    faith: FaithId,
    quest: &BTreeSet<ObjectId>,
    stack: &Stack,
) -> Option<Verdict> {
    if stack.is_unique() || quest.contains(&stack.object) {
        return None;
    }
    let table = content.piety()?.table(faith)?;
    if let Some(offence) = table.offences.for_stack(content, stack) {
        return Some(Verdict::Offends(offence));
    }
    let worth = table.offerings.for_stack(content, stack);
    worth.filter(|&w| w > 0).map(Verdict::Wanted)
}

/// What a living creature of type `creature` on the altar is to `faith`'s god, if anything.
fn judge_living(content: &Content, faith: FaithId, creature: CreatureId) -> Option<Verdict> {
    let table = content.piety()?.table(faith)?;
    if let Some(offence) = table.offences.for_living(content, creature) {
        return Some(Verdict::Offends(offence));
    }
    let worth = table.offerings.for_living(content, creature);
    worth.filter(|&w| w > 0).map(Verdict::Wanted)
}

/// Whether anything in `pile`, or the living creature of type `living` on the altar, is wanted
/// by `faith`'s god or offends it while the quests stand as `quests`: Pray's clause beside an
/// altar (the perception reads the pile as the player knows it, and only an ally it sees there).
pub(crate) fn offerings_lie(
    content: &Content,
    quests: &Quests,
    faith: FaithId,
    pile: &[Stack],
    living: Option<CreatureId>,
) -> bool {
    if content.piety().is_none_or(|p| p.sacrifice.is_none()) {
        return false;
    }
    let quest = crate::world::combat::item_damage::quest_objects(content, quests);
    (pile.iter()).any(|s| judge(content, faith, &quest, s).is_some())
        || living.is_some_and(|c| judge_living(content, faith, c).is_some())
}

impl World {
    /// The player's prayer at the altar on `at` to `hearer` as a sacrifice, if something its god
    /// takes or is offended by lies there (module docs); `None`: nothing touched.
    pub(super) fn sacrifice(
        &mut self,
        at: Pos,
        hearer: &Hearer,
        events: &mut Vec<Event>,
    ) -> Option<Spent> {
        let content = self.content.clone();
        let piety = content.piety()?;
        let rules = piety.sacrifice.as_ref()?;
        let faith = hearer.asks.filter(|_| hearer.worships)?;
        let quest = self.quest_objects();
        let pile = self.state.current().objects_at(at).to_vec();
        let mut worth: u64 = 0;
        let mut gravest: Option<Offence> = None;
        let mut left = Vec::new();
        for stack in pile {
            match judge(&content, faith, &quest, &stack) {
                Some(Verdict::Wanted(percent)) => {
                    worth += rules.worth(&content, &stack) * u64::from(percent);
                }
                Some(Verdict::Offends(offence)) => gravest = gravest.max(Some(offence)),
                None => left.push(stack),
            }
        }
        let victim = self.altar_victim(at).and_then(|id| {
            let creature = self.state.actors.get(&id)?.creature;
            Some((id, creature, judge_living(&content, faith, creature)?))
        });
        match victim {
            Some((_, creature, Verdict::Wanted(percent))) => {
                worth += rules.living_worth(&content, creature) * u64::from(percent);
            }
            Some((_, _, Verdict::Offends(offence))) => gravest = gravest.max(Some(offence)),
            None => {}
        }
        let taken = self.state.current().objects_at(at).len() > left.len();
        if !taken && victim.is_none() {
            return None;
        }
        let spurned = !left.is_empty();
        self.state.current_mut().set_pile(at, left);
        let spent = Spent::Turn(self.price_of(self.state.player, ActionKind::Cast));
        if let Some((id, creature, _)) = victim {
            self.slay_on_altar(id, creature, at, events);
        }
        let Hearer { words, face, .. } = *hearer;
        if let Some(offence) = gravest {
            self.raise_strain(offence.strain);
            let line = self.prayer_line(words, face, "offended");
            self.divine_wrath(Trigger::Offence, line, offence.least, events);
            return Some(spent);
        }
        let gained = rules.piety(worth, piety.normal);
        let line = match gained >= rules.great {
            true => "sacrifice_great",
            false => "sacrifice",
        };
        self.say(self.prayer_line(words, face, line));
        if spurned {
            self.say(self.prayer_line(words, face, "spurned"));
        }
        self.please_god(faith, |_| gained);
        let eased = rules.eased(gained);
        if eased > 0 {
            self.ease_strain(Some(eased));
        }
        Some(spent)
    }

    /// The creature on the altar on `at` a god could take (module docs): not the player, a
    /// creature that is the player's ally or helpless, and never a summoned or risen one, a
    /// target dummy, a unique, a named one, or one a quest escorts.
    fn altar_victim(&self, at: Pos) -> Option<ActorId> {
        let player = self.state.player;
        let level = &self.state.current_level;
        let actor = (self.state.actors.on_level(level))
            .find(|a| a.pos == at && !a.in_retinue() && a.id != player)?;
        let ally = actor.ally.as_ref();
        let summoned = actor.summoner.is_some()
            || actor.risen.is_some()
            || ally.is_some_and(|a| matches!(a.source, AllySource::Summoned { .. }));
        let spared = summoned
            || actor.kind != ActorKind::Creature
            || actor.npc.is_some()
            || self.content.creature(actor.creature).unique
            || ally.is_some_and(|a| a.source.is_escort())
            || self.dummy(actor.id).is_some();
        let ours = ally.is_some_and(|a| a.master == player);
        (!spared && (ours || self.helpless(actor.id))).then_some(actor.id)
    }

    /// Whether actor `id` cannot act against what is done to it: asleep, flat-footed (Stunned,
    /// Surprised: `surprise.rs`), or held where it stands (a status that blocks a step).
    fn helpless(&self, id: ActorId) -> bool {
        let held = (self.state.actors.get(&id)).is_some_and(|a| {
            a.effects
                .blocking(&self.content, ActionKind::Step)
                .is_some()
        });
        held || self.asleep(id) || self.off_guard(id)
    }

    /// The player slays creature `id`, of type `creature`, on the altar on `at`: its line, then
    /// its death by their hand; its body is the god's, so the corpse and the body's crafting
    /// stock it left (`material_drops.rs`, a function of the run and the actor) are taken with it.
    fn slay_on_altar(
        &mut self,
        id: ActorId,
        creature: CreatureId,
        at: Pos,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let who = crate::world::combat::fight::creature(content.creature(creature));
        self.say(Msg::new(msg::fixtures::ALTAR_SLAY).role("who", who));
        let (player, now) = (self.state.player, self.state.time);
        let mut body = (self.state.actors.get(&id)).map_or_else(Vec::new, |a| self.drops_of(a));
        body.extend(content.corpse_of(creature).map(|c| Stack::corpse(c, now)));
        self.dies(id, Some(player), None, now, events);
        let mut pile = self.state.current().objects_at(at).to_vec();
        for gone in &body {
            let found = (pile.iter_mut().rev())
                .find(|s| s.same_goods(gone) && (s.died.is_none() || s.died == gone.died));
            if let Some(stack) = found {
                stack.count = stack.count.saturating_sub(gone.count);
            }
        }
        pile.retain(|s| s.count > 0);
        self.state.current_mut().set_pile(at, pile);
    }
}
