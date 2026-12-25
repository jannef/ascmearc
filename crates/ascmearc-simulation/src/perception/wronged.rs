//! Whom a deed of the player's would hurt of those who mean them no harm, as far as the player
//! knows ([`PerceptionView::wronged`]): what the client asks about before it sends the deed. The
//! rules never ask, and nothing here changes what they do.
//!
//! The way a missile or a spell goes is the rules' own (`world/magic/goes_off.rs`,
//! `world/combat/shoot.rs`), over the ground and the creatures the player knows. A deed the rules
//! would refuse, or that harms nobody (a heal, a buff, Mirk's darkness), wrongs no one, and one
//! the rules keep for a foe wrongs only in blind fury ([`PerceptionView::may_strike`]). An item
//! of an unknown type counts as a plain missile, whatever it is.

use super::{PerceptionView, SeenActor};
use crate::ability::Ability;
use crate::action::{Action, ReadTarget};
use crate::content::{
    ActionKind, ClassActive, OnlyTerrain, RodShape, Shape, SignActive, SpellData, SpellPurpose,
    Stance, Trait, WeaponDoes, ZoneKind,
};
use crate::fov::radius2;
use crate::geom::Pos;
use crate::world::{Reach, burst_cells, cone_cells};

impl<'a> PerceptionView<'a> {
    /// The nearest creature the player sees that `action` would hurt though it is their ally or
    /// not hostile to them (module docs); never a training dummy.
    pub fn wronged(&self, action: &Action) -> Option<&'a SeenActor> {
        let me = self.viewer();
        let (cells, spell) = self.struck_by(action)?;
        (self.actors().iter())
            .filter(|a| a.pos != me && cells.contains(&a.pos))
            .filter(|a| a.ally || self.stance(a) != Stance::Hostile)
            .filter(|a| self.content.creature(a.creature).training.is_none())
            .filter(|a| spell.is_none_or(|spell| self.harms(spell, a)))
            .min_by_key(|a| (a.pos.dist2(me), a.id))
    }

    /// The cells whose creatures `action` would strike, and the spell it strikes with, if any.
    fn struck_by(&self, action: &Action) -> Option<(Vec<Pos>, Option<&'a SpellData>)> {
        let (me, content) = (self.viewer(), self.content);
        let plain = |cells: Vec<Pos>| Some((cells, None));
        let known = |item: usize| {
            let stack = self.inventory().get(item)?;
            let known = self.lore().is_identified(stack.object);
            Some((content.object(stack.object), known))
        };
        // Aimed beyond its range, it is refused.
        let within = |at: Pos, range: i32| (at.dist2(me) <= radius2(range)).then_some(range);
        match action {
            Action::Kick(dir) => plain(vec![me.step(*dir)]),
            Action::Move(dir)
            | Action::Run(dir)
            | Action::Use(_, Some(dir))
            | Action::Act(_, dir) => plain(self.foe(me.step(*dir))),
            Action::UseAt(ClassActive::Charge, at) => plain(self.foe(*at)),
            Action::Fire(at) => {
                let Some(item) = self.ready_wand().or(self.ready_rod()) else {
                    let (_, _, range) = self.ready_to_fire()?;
                    return plain(self.flown(*at, within(*at, range)?, false));
                };
                let (object, known) = known(item)?;
                if !known {
                    return plain(self.flown(*at, me.chebyshev(*at), false));
                }
                if let Some(wand) = object.wand {
                    return self.cast_at(wand.spell, Some(*at));
                }
                let (_, reach) = self.own_rod(item)?;
                let effect = content.rod_effect(object.rod?.effect.id());
                plain(match effect.shape {
                    RodShape::Line => return None,
                    RodShape::Bolt => self.first(*at, reach),
                    RodShape::Burst => {
                        self.burst(*at, within(*at, reach)?, i32::from(effect.radius))
                    }
                })
            }
            Action::Throw { item, at } => {
                let range = within(*at, self.throw_range(*item)?)?;
                let (object, known) = known(*item)?;
                if !known || !object.shatters() {
                    return plain(self.flown(*at, range, false));
                }
                let flask = object.flask.as_ref()?;
                let radius = flask.splash(content).radius.unwrap_or(0);
                let cells = self.burst(*at, range, radius);
                Some((cells, Some(content.spell(flask.spell))))
            }
            Action::Read { item, target } => {
                let (object, _) = known(*item).filter(|(_, known)| *known)?;
                let at = match target {
                    Some(ReadTarget::Cell(at)) => Some(*at),
                    _ => None,
                };
                self.cast_at(object.read.as_ref()?.scroll()?.spell, at)
            }
            Action::Cast(id, at) => {
                if let Some(spell) = content.spell_id(id) {
                    return (self.can_use(Ability::Spell(spell)))
                        .then(|| self.cast_at(spell, *at))?;
                }
                let ability = content.weapon_ability(content.weapon_ability_id(id)?);
                let active = ability.active?;
                let (_, _, range) =
                    (self.ready_to_fire()).filter(|_| active.action == ActionKind::Shoot)?;
                let at = (*at)?;
                let pierces = ability.effect == WeaponDoes::PierceShot;
                plain(self.flown(at, within(at, range)?, pierces))
            }
            Action::Gift(active, at) if self.can_use(Ability::Sign(*active)) => {
                let sign = &self.player.talent_mods(content).sign;
                if *active == SignActive::Blaze {
                    let radius = (sign.wildfire.map(|(radius, _)| radius))
                        .or(sign.blaze.as_ref().map(|blaze| blaze.radius))?;
                    return plain(self.burst(me, 0, radius));
                }
                plain(self.line((*at)?, sign.breaths.get(active)?.bolt.length))
            }
            _ => None,
        }
    }

    /// [`PerceptionView::struck_by`] of `spell` cast by the player (or read, or zapped) at `at`,
    /// on themselves without.
    fn cast_at(
        &self,
        spell: crate::content::SpellId,
        at: Option<Pos>,
    ) -> Option<(Vec<Pos>, Option<&'a SpellData>)> {
        let me = self.viewer();
        let at = at.unwrap_or(me);
        let Reach { range, radius, .. } = self.own_spell_reach(spell)?;
        let spell = self.content.spell_of(spell)?;
        let range = range.unwrap_or(1);
        let own_cell = spell.about_caster() || spell.aims_corpse();
        if (at == me && !own_cell) || at.dist2(me) > radius2(range) {
            return None;
        }
        let effect = &spell.effect;
        let cells = match spell.shape {
            Shape::Burst if spell.aims_corpse() => self.burst_around(at, radius?),
            Shape::Burst => self.burst(at, range, radius?),
            Shape::Line => self.line(at, range),
            // A hex on one creature is refused at any but a foe.
            _ if spell.kind == SpellPurpose::Hex && effect.zone.is_none() => self.foe(at),
            Shape::Cone => cone_cells(me, at, range, |p| self.solid(p)),
            Shape::Touch => vec![at],
            Shape::Ray | Shape::Bolt if spell.seeking => {
                let mut on = self.line(at, range).into_iter().skip_while(|&p| p != at);
                on.find(|&p| self.actor_at(p).is_some())
                    .into_iter()
                    .collect()
            }
            Shape::Ray | Shape::Bolt => self.first(at, range),
            Shape::Myself => return None,
        };
        Some((cells, Some(spell)))
    }

    /// Whether `spell` harms creature `a` when it reaches it.
    fn harms(&self, spell: &SpellData, a: &SeenActor) -> bool {
        let effect = &spell.effect;
        let harmful = match spell.kind {
            SpellPurpose::Damage => true,
            // Healing sears the undead (`heal_harm.rs`), but for a feast on a corpse.
            SpellPurpose::Heal => !spell.aims_corpse() && a.is(self.content, Trait::Undead),
            // Darkness and smoke only hide.
            SpellPurpose::Hex => !(effect.zone.as_ref())
                .is_some_and(|z| matches!(z.kind, ZoneKind::Dark | ZoneKind::Smoke)),
            _ => false,
        };
        let only = &effect.only_tags;
        harmful
            && (only.is_empty() || only.iter().any(|t| self.content.kind_is(a.creature, t)))
            && effect.only_terrain.is_none_or(|OnlyTerrain::Plants| {
                (self.known(a.pos)).is_some_and(|t| self.content.terrain(t).plants)
            })
    }

    /// Whether the player has `ability` and nothing keeps them from using it now.
    fn can_use(&self, ability: Ability) -> bool {
        (self.abilities().iter()).any(|own| own.ability == ability && own.unavailable.is_none())
    }

    /// The cell `p`, if a creature the rules let the player strike stands there.
    fn foe(&self, p: Pos) -> Vec<Pos> {
        (self.actor_at(p).filter(|a| self.may_strike(a)))
            .map(|a| a.pos)
            .into_iter()
            .collect()
    }

    /// The cells from the player through `at` and on, `range` of them, before the first the
    /// player knows to be solid.
    fn line(&self, at: Pos, range: i32) -> Vec<Pos> {
        (self.viewer().ray(at).take(range.max(0) as usize))
            .take_while(|&p| !self.solid(p))
            .collect()
    }

    /// The first creature the player sees on the way through `at`, within `range`.
    fn first(&self, at: Pos, range: i32) -> Vec<Pos> {
        (self.line(at, range).into_iter())
            .find(|&p| self.actor_at(p).is_some())
            .into_iter()
            .collect()
    }

    /// Whom a missile loosed at `at` meets first (`World::fly`), and with `pierces` the next
    /// behind them. Where nobody stands at `at` it comes down there.
    fn flown(&self, at: Pos, range: i32, pierces: bool) -> Vec<Pos> {
        let steps = match self.actor_at(at) {
            Some(_) => range,
            None => self.viewer().chebyshev(at),
        };
        (self.line(at, steps).into_iter())
            .filter(|&p| self.actor_at(p).is_some())
            .take(1 + usize::from(pierces))
            .collect()
    }

    /// The cells a burst of `radius` loosed at `at` reaches.
    fn burst(&self, at: Pos, range: i32, radius: i32) -> Vec<Pos> {
        self.burst_around(self.burst_center(at, range), radius)
    }

    fn burst_around(&self, center: Pos, radius: i32) -> Vec<Pos> {
        burst_cells(center, radius, |p| p != center && self.solid(p))
    }

    /// Where a burst the player looses at `at` goes off, as far as they know: along the line of
    /// fire on the first creature they see, before the first cell they know is solid, or at `at`.
    pub fn burst_center(&self, at: Pos, range: i32) -> Pos {
        let steps = self.viewer().chebyshev(at).min(range);
        let way = self.line(at, steps);
        (way.iter().copied())
            .find(|&p| self.actor_at(p).is_some())
            .or(way.last().copied())
            .unwrap_or(self.viewer())
    }

    /// Whether the player knows `p` to be solid: it lets no light through.
    pub fn solid(&self, p: Pos) -> bool {
        (self.known(p)).is_some_and(|t| !self.content.terrain(t).transparent)
    }
}
