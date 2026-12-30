//! The spells that each need one small rule, each from its one hook on the cast path:
//!
//! - **Leech** ([`World::leech`], from `spell_attack`): a share of the harm done comes back.
//! - **Benison** ([`World::cast_heal_about`]): one roll, for the caster and
//!   each of their living allies in the burst about them; every undead in it, friend or foe,
//!   takes it as harm (`heal_harm.rs`). Living hostiles nothing.
//! - **Rebuke and Bramble**: `only_tags` ([`World::is_of_tags`]) and `only_terrain`
//!   ([`World::stands_on`]) filter whom a burst takes; everything else of it stands.
//! - **Flare**: `only_sighted` ([`World::sees_flash`]) passes the eyeless by: a flash is light.
//! - **Gale** ([`World::cast_gale`]): everyone on the line is driven on, nearest
//!   first, and its fires are out. No harm, no roll, no draw; a shut door stands.
//! - **Blink** ([`World::cast_blink`]): to a free cell in reach, and the statuses it ends end.
//!   Held, webbed, and pinned block a step, not a cast.
//! - **Cloudburst** ([`World::cast_weather`]): the weather, as the dev override sets it, for a
//!   spell's time; rain puts out what burns under the open sky as it begins.
//! - **Sense the quick** ([`World::heartbeats`], from the end of `run_turn`): a status's `senses`
//!   pushes a sound on the player's heard list, which perception places roughly and only where
//!   they do not see. No creature hears it, and it is no noise.
//!
//! Determinism: Blink's one `below(n)` over its cells in cell order, Benison's one roll; the rest
//! draw nothing. Saves: nothing new but [`crate::weather::Override`]'s start.

use super::cast::Cast;
use super::spell::burst_cells;
use crate::action::{Event, SpellShape};
use crate::content::{OnlyTerrain, SpellData, Trait};
use crate::fov::radius2;
use crate::geom::{Dir, Pos};
use crate::lang::Msg;
use crate::msg;
use crate::noise::{Heard, Volume};
use crate::rng::draw;
use crate::weather::{Override, Weather};
use crate::world::{Actor, ActorId, World};

/// How far a blink of `def` lands.
fn blink_reach(def: &SpellData) -> i32 {
    def.effect.blink.as_ref().map_or(0, |b| i32::from(b.cells))
}

impl World {
    /// `by`'s single-target spell `def` took `harm` hit points: its `leech` share, rounded down,
    /// comes back to `by` by magic ([`World::heal_by_magic`]), never past their maximum. One who
    /// absorbs its kind (the undead) is fed by the harm itself ([`World::absorbed`]), not seared.
    pub(super) fn leech(
        &mut self,
        by: ActorId,
        def: &SpellData,
        harm: i32,
        events: &mut Vec<Event>,
    ) {
        let Some(percent) = def.effect.leech else {
            return;
        };
        let back = harm * i32::from(percent) / 100;
        if back <= 0 || self.state.death.is_some() {
            return;
        }
        if self.resistances_of(by).absorbs(def.damage_type) {
            return self.absorbed(by, back, events);
        }
        if self.heal_by_magic((by, by), back, events) > 0 && by == self.state.player {
            self.say(msg::magic::TAKES_MENDS_YOU);
        }
    }

    /// Whether actor `a` has one of the traits `only` (none: anyone will do).
    pub(in crate::world) fn is_of_tags(&self, a: &Actor, only: &[String]) -> bool {
        only.is_empty() || (only.iter()).any(|t| a.is_named(&self.content, t))
    }

    /// Whether `a` is reached by a hex that reaches `only_sighted` (Flare): any creature with
    /// eyes (not `eyeless`), never one wearing a Nightside unique (the Sonneles,
    /// `world/combat/nightside.rs`).
    pub(in crate::world) fn sees_flash(&self, a: &Actor, only_sighted: bool) -> bool {
        let dark_eyed = crate::world::combat::nightside::nightside(a, &self.content).is_some();
        !only_sighted || (!a.is(Trait::Eyeless) && !dark_eyed)
    }

    /// Whether cell `p` of the current level is the ground `only` asks for (none: anywhere).
    pub(in crate::world) fn stands_on(&self, p: Pos, only: Option<OnlyTerrain>) -> bool {
        let Some(only) = only else {
            return true;
        };
        let terrain = self.state.current().terrain.get(p);
        terrain.is_some_and(|t| match only {
            OnlyTerrain::Plants => self.content.terrain(*t).plants,
        })
    }

    /// Who is hurt in Benison's burst about the player (they and every living ally of theirs), and
    /// every undead in it but the player, in actor-id order.
    fn healed_about(&self, cast: &Cast<'_>) -> (Vec<ActorId>, Vec<ActorId>) {
        let (player, here) = (self.state.player, self.player_pos());
        let level = self.state.current();
        let opaque = |p: Pos| p != here && level.is_opaque(&self.content, p);
        let cells = burst_cells(here, cast.reach.radius.unwrap_or(1), opaque);
        let near = self.state.in_focus(level.id());
        let within: Vec<&Actor> = (self.state.actors.of(&near))
            .filter(|a| cells.contains(&a.pos) && !a.in_retinue())
            .collect();
        let undead: Vec<ActorId> = (within.iter())
            .filter(|a| a.id != player && a.is(Trait::Undead))
            .map(|a| a.id)
            .collect();
        let hurt = (within.iter())
            .filter(|a| {
                a.id == player || a.rare().ally.as_ref().is_some_and(|x| x.master == player)
            })
            .filter(|a| a.hp < a.max_hp() || !self.cured_by_magic(a.id).is_empty())
            .filter(|a| !undead.contains(&a.id))
            .map(|a| a.id)
            .collect();
        (hurt, undead)
    }

    /// A heal over a burst about the caster asks for someone hurt or undead in it.
    pub(super) fn may_heal_about(&self, cast: &Cast<'_>) -> Result<(), Msg> {
        let (hurt, undead) = self.healed_about(cast);
        match hurt.is_empty() && undead.is_empty() {
            true => Err(msg::magic::NO_ONE_HERE_HURT.into()),
            false => Ok(()),
        }
    }

    /// A heal over a burst about the caster (Benison): one roll, back to the caster and every
    /// living ally of theirs in it, each said, and harm to every undead in it, friend or foe
    /// (`heal_harm.rs`).
    pub(super) fn cast_heal_about(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let (hurt, undead) = self.healed_about(cast);
        let here = self.player_pos();
        self.sound_at(cast.noise(), here);
        let back = (cast.roll.unwrap_or_default())
            .roll(&mut draw!(self, "spell_rule/heal_all/player"), cast.reroll)
            .max(0);
        for id in hurt {
            self.spell_heals(cast, id, back, events);
            self.spell_landed(cast, id, back > 0);
        }
        self.heal_sears_about(cast, (&undead, back, here), events);
    }

    /// A wind down a line toward `at` (Gale): everyone on it, nearest first and each once, is
    /// driven `push` cells straight away from the caster, as far as they will go (no one is
    /// pushed into another, and one a status holds stays), then its fires go out.
    pub(super) fn cast_gale(&mut self, cast: &Cast<'_>, at: Pos, events: &mut Vec<Event>) {
        let (range, push) = (cast.reach.range.unwrap_or(1), cast.def.effect.push);
        let here = self.player_pos();
        self.sound_at(cast.noise(), here);
        let path = self.bolt_line(here, at, range);
        // A wind of a type that flashes flashes too (`flash.rs`).
        self.flash(cast.def.damage_type, here, &path);
        if let Some(effect) = &cast.def.look.effect {
            events.push(Event::Spell {
                effect: effect.clone(),
                origin: here,
                shape: SpellShape::Bolt { path: path.clone() },
                cells: path.clone(),
                cast: None,
            });
        }
        let level = *self.state.current().id();
        let caught: Vec<ActorId> = (path.iter())
            .filter_map(|p| self.state.actor_at(&level, *p).map(|a| a.id))
            .collect();
        for id in caught {
            let moved = self.driven(id, here, push.unwrap_or(0), events);
            // An attack, as a blow is (`provoke.rs`).
            self.provoke(id);
            self.spell_landed(cast, id, moved);
        }
        if cast.def.effect.douses {
            for &p in &path {
                if self.state.current().fires.contains_key(&p) {
                    self.put_out(p);
                }
            }
            self.douse_fires(&path);
        }
        // Clouds are torn away: the zones it clears lose the cells of its line (`zone.rs`).
        let clears = &cast.def.effect.clears;
        if !clears.is_empty() {
            (self.state.current_mut()).clear_zone_cells(&path, clears);
        }
    }

    /// `id` is driven up to `cells` cells straight away from `from`, unless a status holds it,
    /// said where the player sees it. Whether it moved.
    fn driven(&mut self, id: ActorId, from: Pos, cells: u8, events: &mut Vec<Event>) -> bool {
        let Some(at) = self.state.actors.get(&id).map(|a| a.pos) else {
            return false;
        };
        let Some(dir) = Dir::toward(from, at).filter(|_| !self.held_fast(id)) else {
            return false;
        };
        let mut moved = false;
        for _ in 0..cells {
            moved |= self.drive_back(id, dir, events).is_some();
        }
        let seen = (self.actor_or_fallen(id)).and_then(|a| self.seen_phrase_at(a, at));
        if let Some(who) = seen.filter(|_| moved) {
            self.say(Msg::new(msg::magic::DRIVEN_BACK).role("who", who));
        }
        moved
    }

    /// Blink asks for a cell to land on, and nothing that anchors the player.
    pub(super) fn may_blink(&self, def: &SpellData) -> Result<(), Msg> {
        if self.anchored(self.state.player) {
            return Err(msg::fixtures::TELEPORT_FAILS.into());
        }
        match self
            .blink_cells(self.player_pos(), blink_reach(def))
            .is_empty()
        {
            true => Err(msg::magic::NOWHERE_TO_GO.into()),
            false => Ok(()),
        }
    }

    /// Blink: the caster is teleported to a cell within its `cells`, through a wall or not
    /// (`teleport.rs`: walkable, not their own), one drawn evenly in cell order.
    pub(super) fn cast_blink(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let (player, here) = (self.state.player, self.player_pos());
        self.sound_at(cast.noise(), here);
        let cells = self.blink_cells(here, blink_reach(cast.def));
        let to = self.draw_landing(player, &cells).unwrap_or(here);
        self.teleport(&[(player, to)], events);
        self.spell_landed(cast, player, true);
    }

    /// The cells a blink from `here` may land on within `reach`, in cell order.
    pub(in crate::world) fn blink_cells(&self, here: Pos, reach: i32) -> Vec<Pos> {
        let span = here.y - reach..=here.y + reach;
        (span.flat_map(|y| (here.x - reach..=here.x + reach).map(move |x| Pos::new(x, y))))
            .filter(|&p| p != here && p.dist2(here) <= radius2(reach) && self.lands_on(p))
            .collect()
    }

    /// A spell of weather asks for the open sky if its data does.
    pub(super) fn may_call_down(&self, def: &SpellData) -> Result<(), Msg> {
        match def.open_sky && !self.under_open_sky() {
            true => Err(msg::magic::OPEN_SKY.into()),
            false => Ok(()),
        }
    }

    /// Cloudburst: the weather is the spell's for its time, as the dev override sets it. Rain
    /// begun, every fire and every Burning creature under the open sky is put out.
    pub(super) fn cast_weather(&mut self, cast: &Cast<'_>, events: &mut Vec<Event>) {
        let Some(weather) = cast.def.effect.weather else {
            return;
        };
        self.sound_at(cast.noise(), self.player_pos());
        let over = Override::lasting(
            weather.kind,
            self.state.time,
            crate::time::Duration::hours(u64::from(weather.hours)),
        );
        let past = self.state.weather_override.replace(over);
        self.state.past_weather = past.or(self.state.past_weather);
        if weather.kind >= Weather::Rain {
            self.rain_begins(events);
        }
        self.spell_landed(cast, self.state.player, true);
    }

    /// Rain falls on the current level: what burns under the open sky goes out (in a place under
    /// it, [`crate::world::LevelState::record_at`], and under no roof).
    fn rain_begins(&mut self, events: &mut Vec<Event>) {
        let (content, level) = (self.content.clone(), self.state.current());
        let open =
            |p: Pos| level.record_at(p).kind.is_sky_exposed() && !level.roofed_at(&content, p);
        let fires: Vec<Pos> = level.fires.keys().copied().filter(|&p| open(p)).collect();
        let near = self.state.in_focus(level.id());
        let wet: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| !a.in_retinue() && open(a.pos))
            .map(|a| a.id)
            .collect();
        for p in fires {
            self.put_out(p);
        }
        for id in wet {
            self.quench(id, events);
        }
    }

    /// The end of a turn, for a player whose status `senses`: every living creature within its
    /// reach is on their heard list, faint, with no hearing check, on a cell picked as a faint
    /// sound's is (`World::guess`; perception shows it only where they do not see the creature;
    /// the deaf hear nothing). A lookup and no more without such a status.
    pub(in crate::world) fn heartbeats(&mut self) {
        let content = self.content.clone();
        let me = self.state.player();
        let senses = (me.effects.iter())
            .filter_map(|e| content.status(e.status).senses)
            .max_by_key(|s| s.reach);
        let (Some(senses), Some(_)) = (senses, me.listen(&content)) else {
            return;
        };
        let (here, player) = (me.pos, me.id);
        let near = self.state.in_focus(&self.state.current_level);
        let at: Vec<Pos> = (self.state.actors.of(&near))
            .filter(|a| a.id != player && !a.in_retinue())
            .filter(|a| a.pos.dist2(here) <= radius2(senses.reach))
            .filter(|a| !a.is(Trait::Lifeless))
            .map(|a| a.pos)
            .collect();
        for source in at {
            let beat = Heard {
                kind: senses.kind,
                at: self.guess(player, source, Volume::Faint),
                source,
                loudness: 1,
                volume: Volume::Faint,
                seen: false,
            };
            self.player_mut().heard.push(beat);
            self.counts.perceivable += 1;
        }
    }
}
