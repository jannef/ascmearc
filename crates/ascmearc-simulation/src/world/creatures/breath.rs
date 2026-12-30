//! Breaths: a dragon's, a `combat = "dragon"` creature's with `[creature.breath]` in its type
//! (`content/breath.rs`), a cone of its element; or one a birth sign's pick or a profane gift
//! gives (`talent/sign.rs`), a bolt.
//!
//! **When** a creature breathes ([`World::breathes_at`], asked in `ai.rs::fight` after a
//! summoning and a throw): its cooldown status is off and the hostile it sees stands in the cone it would breathe at
//! it (within its `length`, in its line of sight), with a clear line between them (no opaque
//! cell and nobody in the way, as a shot's), and it does not absorb the breath. Deciding draws
//! nothing. Otherwise it fights as a melee creature: it closes in and strikes with its natural
//! attacks (`natural.rs`), so it never stands off doing nothing.
//!
//! **What** ([`World::breathe`]), whoever breathes: it is heard (a body's as far as a howl, a
//! gift's as a spell), and strikes through the spells' shared code: a cone
//! ([`World::cast_cone`]: no roll to hit, Evasion halving it) or a bolt ([`World::cast_bolt`]:
//! along the line toward the cell aimed at and on, as far as its length or the first opaque
//! cell), one roll of its damage for everyone in it and resistances taking their share (a
//! dragon, immune to its element, takes nothing). Then its element's spell type falls on those it
//! harmed (fire's burning, one in four; `spell_type.rs`), and its `riders`, each by its own
//! chance, on everyone it harmed who still lives (`World::rider`: a status's degrees, a drain's
//! check; the gorgon's stiffening), and the breather takes the cooldown. The blows are the
//! breather's: one that kills the player is what killed them. The action costs a `cast`.
//!
//! **Words**: the player who sees the dragon is told it breathes ("The fire drake breathes
//! fire!"), and a gift's has its own line; each blow on someone they see is said as a spell's
//! ("The fire burns you."). Unseen, the roar is heard.

use crate::action::{AttackKind, Event};
use crate::content::{ActionKind, Bolt, Breath, OnHit, SignActive, StatusId};
use crate::geom::Pos;
use crate::lang::{Msg, Phrase};
use crate::msg;
use crate::noise::Act;
use crate::world::character::sign_picks::breath_words;
use crate::world::combat::fight;
use crate::world::magic::cast::harmed_by;
use crate::world::magic::spell::{Caster, cone_cells};
use crate::world::{ActorId, World};

/// A breath as it is breathed: what is said to strike, what flies, the cooldown and its degrees,
/// and the riders.
type Breathed = (Phrase, Bolt, (StatusId, u16), Vec<OnHit>);

impl World {
    /// Whether creature `id` breathes now at `target`, a hostile it sees at `at` (module docs).
    pub(super) fn breathes_at(&self, id: ActorId, target: ActorId, at: Pos) -> bool {
        let me = &self.state.actors[&id];
        let Some(breath) = self.content.creature(me.creature).breath.as_ref() else {
            return false;
        };
        !me.effects.has(breath.status)
            && self.in_breath(me.pos, at, breath)
            && self.clear_shot(me.pos, at, id, target)
            && !self.resistances_of(target).absorbs(Some(breath.kind))
    }

    /// Whether `breath`, breathed from `from` at `at`, reaches `at`.
    fn in_breath(&self, from: Pos, at: Pos, breath: &Breath) -> bool {
        let level = self.state.current();
        let opaque = |p: Pos| level.is_opaque(&self.content, p);
        cone_cells(from, at, breath.length, opaque).contains(&at)
    }

    /// The breath of actor `id`: the one its `gift` gives, else its body's.
    fn breath_of(&self, id: ActorId, gift: Option<SignActive>) -> Option<Breathed> {
        let content = &self.content;
        let me = &self.state.actors[&id];
        if let Some(active) = gift {
            let breath = me.talent_mods(content).sign.breaths.get(&active)?;
            let wear = (breath.cooldown, breath.degrees);
            let noun = content.sign_noun_phrase(active);
            return Some((noun, breath.bolt.clone(), wear, Vec::new()));
        }
        let def = content.creature(me.creature);
        let breath = def.breath.as_ref()?;
        let bolt = Bolt {
            spell: breath.effect.clone(),
            length: breath.length,
            damage: breath.damage.into(),
            reroll: 0,
            kind: Some(breath.kind),
        };
        let wear = (breath.status, breath.degrees);
        let noun = content.breath_noun_phrase(def);
        Some((noun, bolt, wear, breath.riders.clone()))
    }

    /// Actor `id` breathes its body's breath, or its `gift`'s, at the cell `at` (module docs).
    /// Returns the price: a `cast`.
    pub(in crate::world) fn breathe(
        &mut self,
        id: ActorId,
        gift: Option<SignActive>,
        at: Pos,
        events: &mut Vec<Event>,
    ) -> i64 {
        let price = self.price_of(id, ActionKind::Cast);
        let Some((noun, bolt, (cooldown, degrees), riders)) = self.breath_of(id, gift) else {
            return price;
        };
        let here = self.state.actors[&id].pos;
        self.breath_begins(id, gift);
        let (by, mut made) = (Caster::Actor(id), Vec::new());
        if gift.is_some() {
            let path = self.bolt_line(here, at, bolt.length);
            self.cast_bolt(by, here, &path, &bolt, &mut made);
        } else {
            let cone = (&bolt.spell[..], bolt.damage, bolt.reroll, bolt.kind);
            self.cast_cone(by, (here, at, bolt.length), cone, &mut made);
        }
        let harmed = harmed_by(id, &made);
        let words = fight::Words::of_kind_or_burns(noun, bolt.kind, &self.content);
        self.say_spell(words, made, events);
        self.spell_type_lands(id, bolt.kind, &harmed, events);
        for target in harmed {
            for &rider in &riders {
                if !self.stands(target) {
                    break;
                }
                self.rider(id, target, rider, events);
            }
        }
        self.gift_cooldown(id, cooldown, degrees, events);
        price
    }

    /// The breath of actor `id` (its body's, or its `gift`'s) is heard, and told of.
    fn breath_begins(&mut self, id: ActorId, gift: Option<SignActive>) {
        if let Some(active) = gift {
            self.say(breath_words(active).1);
            self.make_noise(id, Act::Attack(AttackKind::Spell));
            return;
        }
        self.make_noise(id, Act::Roar);
        let me = &self.state.actors[&id];
        if self.sees_doer(id, me.pos) {
            let def = self.content.creature(me.creature);
            let line = Msg::new(msg::creatures::BREATHES).role("who", fight::creature(def));
            let verb = crate::content::data_word::creature_verb(def.words(), "breath");
            self.say(line.role("verb", crate::lang::Arg::said(verb)));
        }
    }
}
