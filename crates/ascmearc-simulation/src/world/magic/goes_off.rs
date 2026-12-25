//! What a spell does once it goes off ([`World::spell_goes_off`]): one place for the player's
//! spells, scrolls and wands and a creature's spells (`cast.rs`), a unique's
//! power (`free_spell.rs`), and a flask's splash (`flask.rs`). Each of them keeps only its own
//! front: the aim and what refuses it, the choice and the payment, or the flask's flight.
//!
//! A flask goes off from where it broke, a corpse burst from its corpse: at the cell it comes
//! from, so it flies nowhere.

use super::cast::Cast;
use super::spell::{Caster, burst_cells};
use crate::action::{Event, SpellShape};
use crate::content::{Bolt, Burst, Shape, SpellPurpose, Trait};
use crate::geom::Pos;
use crate::rng::draw;
use crate::world::{ActorId, World};

impl World {
    /// `cast`, aimed and paid for, does what its kind does, `from` a cell `at` a cell: a buff on
    /// its caster, a heal on whoever stands there, a hex, or harm. The kinds only the player
    /// casts have their own code (`cast.rs::goes_off`).
    pub(in crate::world) fn spell_goes_off(
        &mut self,
        cast: &Cast<'_>,
        (from, at): (Pos, Pos),
        events: &mut Vec<Event>,
    ) {
        match cast.def.kind {
            SpellPurpose::Buff => {
                if let (Some((status, _)), Some(degrees)) = (cast.def.effect.laid(), cast.degrees) {
                    self.afflict(cast.by, status, degrees, Some(cast.by), events);
                    self.spell_landed(cast, cast.by, true);
                }
            }
            SpellPurpose::Heal => self.spell_mends(cast, at, events),
            SpellPurpose::Hex => self.spell_hexes(cast, (from, at), events),
            SpellPurpose::Damage => self.spell_harms(cast, (from, at), events),
            _ => {}
        }
    }

    /// Where `cast` goes off (what is heard of it is heard there), and the cells it reaches: a
    /// burst's, a line's, or the one aimed at.
    fn spell_cells(&self, cast: &Cast<'_>, (from, at): (Pos, Pos)) -> (Pos, Vec<Pos>) {
        let range = cast.reach.range.unwrap_or(1);
        if cast.bursts() {
            let level = self.state.current();
            let center = self.burst_center(from, at, range);
            let opaque = |p: Pos| p != center && level.is_opaque(&self.content, p);
            let radius = cast.reach.radius.unwrap_or(1);
            return (center, burst_cells(center, radius, opaque));
        }
        match cast.def.shape {
            Shape::Line => (from, self.bolt_line(from, at, range)),
            _ => (at, vec![at]),
        }
    }

    /// A heal by touch: its dice back to whoever stands on `at`, or an undead there seared
    /// (`heal_harm.rs`).
    fn spell_mends(&mut self, cast: &Cast<'_>, at: Pos, events: &mut Vec<Event>) {
        let on = self.state.actor_at(&self.state.current_level, at);
        if on.is_some_and(|a| a.is(Trait::Undead)) {
            return self.heal_sears(cast, at, events);
        }
        let (Some(on), Some(heal)) = (on.map(|a| a.id), cast.roll) else {
            return;
        };
        let mut rng = draw!(
            self,
            "cast/heal/{}/{}",
            self.state.actors.key(cast.by),
            self.state.actors.key(on)
        );
        let back = heal.roll(&mut rng, cast.reroll).max(0);
        self.spell_heals(cast, on, back, events);
        self.spell_landed(cast, on, back > 0);
    }

    /// A hex on the cells it reaches, whether or not it finds anyone: its zone (Mirk), its webs
    /// (Web), or its status on everyone there but its caster, friend or foe, each the player sees
    /// named.
    fn spell_hexes(&mut self, cast: &Cast<'_>, (from, at): (Pos, Pos), events: &mut Vec<Event>) {
        let def = cast.def;
        let (center, cells) = self.spell_cells(cast, (from, at));
        self.sound_at(cast.noise(), center);
        // A hex of a type that flashes flashes too (`flash.rs`).
        self.flash(def.damage_type, from, &cells);
        if let (Some(effect), Shape::Burst) = (&def.look.effect, def.shape) {
            let radius = cast.reach.radius.unwrap_or(1);
            events.push(Event::Spell {
                effect: effect.clone(),
                origin: from,
                shape: SpellShape::Burst { center, radius },
                cells: cells.clone(),
                cast: None,
            });
        }
        if def.effect.zone.is_some() {
            self.lay_spell_zone(cast, cells, events);
            cast.work_done();
            return;
        }
        if def.effect.web {
            for (id, caught) in self.lay_webs(&cells, Some(cast.by), events) {
                if id != cast.by {
                    self.spell_landed(cast, id, caught);
                }
            }
            cast.work_done();
            return;
        }
        let (Some((status, _)), Some(degrees)) = (def.effect.laid(), cast.degrees) else {
            return;
        };
        let near = self.state.in_focus(&self.state.current_level);
        let caught: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| a.id != cast.by && cells.contains(&a.pos) && !self.untouched(a.id))
            .filter(|a| self.is_of_tags(a, &def.effect.only_tags))
            .filter(|a| self.stands_on(a.pos, def.effect.only_terrain))
            .filter(|a| self.sees_flash(a, def.effect.only_sighted))
            .map(|a| a.id)
            .collect();
        for id in caught {
            if !self.state.actors.contains_key(&id) || self.state.death.is_some() {
                continue;
            }
            let fear = self.spell_fear(def, (status, degrees));
            let fright = self.lay_status(Some(cast.by), id, (status, degrees), fear, events);
            let them = &self.state.actors[&id];
            // The player's own is said by the status's words.
            if id != self.state.player && self.perception.sees_actors_at(them.pos) {
                let who = self.called_phrase(them);
                if let Some(line) = self.hex_words(cast, who, status, fright) {
                    self.say(line);
                }
            }
            self.spell_landed(cast, id, self.suffers(id, status));
        }
    }

    /// A damage spell, by its shape (`cast.rs`), then its type's spread, its status on everyone
    /// it harms who lives, its zone, and its way back from a shield that turns spells
    /// (`reflect.rs`).
    fn spell_harms(&mut self, cast: &Cast<'_>, (from, at): (Pos, Pos), events: &mut Vec<Event>) {
        let def = cast.def;
        let range = cast.reach.range.unwrap_or(1);
        let (roll, reroll) = (cast.roll.unwrap_or_default(), cast.reroll);
        let effect = def.look.effect.clone().unwrap_or_default();
        let caster = Caster::Actor(cast.by);
        // Before the harm: who stands in its way may fall (`zone.rs`).
        let zone = (def.effect.zone).map(|_| self.spell_cells(cast, (from, at)).1);
        let (mut made, mut answers) = (Vec::new(), Vec::new());
        let mut turned = None;
        let rolled = match def.shape {
            _ if cast.bursts() => {
                let burst = Burst {
                    spell: effect,
                    radius: cast.reach.radius.unwrap_or(1),
                    damage: roll,
                    reroll,
                    kind: def.damage_type,
                    blast: def.look.blast,
                    ice: def.look.ice,
                };
                let center = self.burst_center(from, at, range);
                self.sound_at(cast.noise(), center);
                let only = &def.effect.only_tags[..];
                self.cast_burst_at(caster, (from, center), (&burst, only), &mut made)
            }
            Shape::Line => {
                let bolt = Bolt {
                    spell: effect,
                    length: range,
                    damage: roll,
                    reroll,
                    kind: def.damage_type,
                };
                let path = self.bolt_line(from, at, range);
                self.sound_at(cast.noise(), from);
                let rolled = self.cast_bolt(caster, from, &path, &bolt, &mut made);
                self.spell_type_cell(def.damage_type, path.last().copied(), &mut made);
                rolled
            }
            Shape::Cone => {
                self.sound_at(cast.noise(), from);
                let cone = (&effect[..], roll, reroll, def.damage_type);
                self.cast_cone(caster, (from, at, range), cone, &mut made)
            }
            Shape::Ray | Shape::Bolt | Shape::Touch => {
                self.sound_at(cast.noise(), from);
                let (shot, by) = ((&effect[..], roll, reroll), (def, cast.own_skills()));
                let rolled;
                let way = (from, at, range);
                (turned, rolled) =
                    self.cast_single(cast.by, way, shot, by, &mut made, &mut answers);
                rolled
            }
            Shape::Burst | Shape::Myself => 0,
        };
        self.spell_type_spreads(cast.by, (def, cast.reach.jumps), rolled, &mut made);
        self.spell_lands(cast.by, (def, &cast.riders), made, Some(cast), events);
        if let Some(cells) = zone {
            self.lay_spell_zone(cast, cells, events);
        }
        if let Some(turned) = turned {
            let mut back = Vec::new();
            self.turn_back(&turned, &mut back, &mut answers);
            self.spell_lands(turned.reflector, (def, &cast.riders), back, None, events);
        }
        events.append(&mut answers);
    }
}
