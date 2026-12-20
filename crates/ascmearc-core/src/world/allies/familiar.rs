//! The familiar (`docs/dev/creatures.md`): a small beast of the old craft at its caster's heel,
//! called by a familiar spell (`world/magic/familiar_spell.rs`). It is an ally of the core
//! (`ally.rs`) with `source = Familiar(CompanionData)`, `until = None`: a **kept** beast
//! ([`crate::world::AllySource::kept`]) as the ranger's companion is, so it is named, grows with
//! its master's level, always comes along, and leaves a corpse by the companion's rules
//! (`companion.rs`). What is its own:
//!
//! - **how it comes** ([`World::make_familiar`]): at a free cell beside its master (in the
//!   retinue on the overworld), named on `companion/name/<actor id>` (one draw) unless it is the
//!   one remembered come back, and remembered from then on (`Character::familiar`, with its
//!   tier); one of a lower tier gives way to it ([`World::familiar_departs`]);
//! - **the touch** ([`World::familiar_touch`], from `fight.rs::resolve`): a hit of its that
//!   leaves the target alive lays its master's hex (`[familiar] touch`, Evil eye's status) at the
//!   degrees she would cast it now, **with her as the giver**, and refreshes every other hex of
//!   hers on the target at its own degree (a hex that stacks by refreshing): her hexes stick, and
//!   everything that reads "a hex of hers" (Cackle, the tithe) sees them;
//! - **the top rung's template** (in [`World::make_familiar`]): called at a rung above the
//!   graded ones, it is given the template of its caster's lean (`familiars.toml`'s `[template]`,
//!   [`World::bestow`]), if its body fits it;
//! - **its tier's powers** ([`powers`]; `familiars.toml`'s `[[tier]]`, each adding to the tiers
//!   below): a greater familiar's senses are its master's (`perception/seeing.rs`), and its blow
//!   bites harder at what she has hexed ([`World::familiar_bite`]); a fiend familiar's master is
//!   paid for what dies under her hex (`world/magic/malison.rs`);
//! - **the harrying** ([`World::quarry`], from `ally.rs::ally_plan`): a familiar picks the nearest
//!   creature under a hex of its master's before any other, under its order's reach.
//!
//! Nothing here draws but a new familiar's name. A run without a familiar calls none of it to any
//! effect.

use crate::action::{AttackKind, Event};
use crate::alignment::Alignment;
use crate::character::RememberedFamiliar;
use crate::combat::Blow;
use crate::content::{Content, CreatureId, FamiliarPowers, LevelKind, Stacking, data_line};
use crate::geom::Pos;
use crate::lang::{Arg, Msg, Phrase};
use crate::msg;
use crate::rng::Rng;
use crate::world::combat::fight;
use crate::world::{Actor, ActorId, AllySource, CompanionData, World, WorldState};

impl Actor {
    /// Its familiar data, if it is someone's familiar.
    pub fn familiar(&self) -> Option<&CompanionData> {
        match &self.rare().ally.as_ref()?.source {
            AllySource::Familiar(data) => Some(data),
            _ => None,
        }
    }
}

/// What the player's familiar brings them by its tier: the tier of the one they remember
/// (`Character::familiar`), which is the living one's while one lives; nothing without one or
/// without the data. Whether it lives is the caller's to ask.
pub fn powers(state: &WorldState, content: &Content) -> FamiliarPowers {
    let tier = (state.character.as_ref())
        .and_then(|c| c.familiar.as_ref())
        .map(|f| f.tier);
    (content.familiars())
        .zip(tier)
        .map(|(rules, tier)| rules.powers(tier))
        .unwrap_or_default()
}

/// The name of the familiar that is actor `id` in the run of `seed`: one draw on
/// `companion/name/<id>` (a kept beast's name stream) from the familiars' names.
pub fn name_for(content: &Content, seed: u64, id: ActorId) -> String {
    let Some(rules) = content.familiars() else {
        return String::new();
    };
    let mut rng = Rng::stream(seed, &format!("companion/name/{}", id.0));
    let at = rng.below(u32::try_from(rules.names.len()).unwrap_or(u32::MAX));
    rules.names.get(at as usize).cloned().unwrap_or_default()
}

impl World {
    /// The player's familiar, if they have one: their one ally of source `Familiar`, on any
    /// level or in the retinue.
    pub fn familiar(&self) -> Option<ActorId> {
        (self.allies_of(self.state.player).into_iter())
            .find(|id| self.state.actors[id].familiar().is_some())
    }

    /// Where a new familiar comes: a free cell near the player, or their own on the overworld,
    /// where it joins the retinue; `None` with no free cell.
    pub(in crate::world) fn familiar_cell(&self) -> Option<Pos> {
        let here = self.player_pos();
        if self.state.current().record.kind == LevelKind::Overworld {
            return Some(here);
        }
        let at = self.free_cell_near(&self.state.current_level, here);
        (at != here).then_some(at)
    }

    /// Makes a familiar of type `creature` called by a familiar spell of `tier` cast at `rung`
    /// at `at`: at the player's grade lifted by the rung (`FamiliarRules::lift`, kept as its
    /// `lift`), given the template of the player's lean at a rung above the graded ones
    /// (`FamiliarRules::template`, if its body fits), whole, named, and said: "Tibb, your cat,
    /// winds about your ankles." On
    /// the overworld it is in the retinue. With `returning`, the name of the familiar she
    /// remembers, it is that one come back: "Tibb, your cat, comes back to you out of the
    /// dark." Either way it is the one her character remembers from now on
    /// (`Character::familiar`). The last turn's perception did not know it: it perceives once
    /// more.
    pub(in crate::world) fn make_familiar(
        &mut self,
        (creature, tier, rung): (CreatureId, u8, usize),
        at: Pos,
        returning: Option<String>,
        events: &mut Vec<Event>,
    ) {
        let content = self.content.clone();
        let overworld = self.state.current().record.kind == LevelKind::Overworld;
        let own = content.creature(creature).level;
        let master = self.player_level();
        let grade = (content.companions()).map_or(master.max(own), |r| r.growth.grade(master, own));
        let lift = (content.familiars()).map_or(0, |r| r.lift(rung));
        let data = CompanionData {
            name: String::new(),
            grade: grade.saturating_add(lift),
            lift,
            scent: None,
            quarry: None,
        };
        let id = self.make_ally(creature, at, AllySource::Familiar(data), None);
        let me = self.state.player();
        let lean = (me.leans(Alignment::Good), me.leans(Alignment::Evil));
        if let Some(template) = (content.familiars()).and_then(|r| r.template(rung, lean.0, lean.1))
        {
            self.bestow(id, template, None);
        }
        let back = returning.is_some();
        let name = returning.unwrap_or_else(|| name_for(&content, self.state.seed, id));
        if let Some(actor) = self.state.actors.get_mut(&id) {
            {
                let mut edit = actor.edit(&content);
                if let Some(data) = edit.kept() {
                    data.name = name.clone();
                }
                if overworld && let Some(ally) = edit.ally() {
                    ally.retinue = true;
                }
            }
            // Its grade raised its maximum: it starts whole.
            actor.hp = actor.max_hp();
        }
        if let Some(character) = self.state.character.as_mut() {
            character.familiar = Some(RememberedFamiliar {
                creature,
                name: name.clone(),
                tier,
            });
        }
        let kind = fight::creature(content.creature(creature));
        let arrives = (content.familiars()).and_then(|rules| rules.arrives(creature));
        let said = match (back, arrives) {
            (true, _) => Msg::new(msg::allies::FAMILIAR_BACK),
            (false, Some(_)) => Msg::new(msg::allies::FAMILIAR_ARRIVES).role(
                "line",
                Arg::said(data_line::familiar_arrives(&content.creature(creature).id)),
            ),
            (false, None) => Msg::new(msg::allies::FAMILIAR_HEELS),
        };
        self.say(said.role("name", Phrase::literal(&name)).role("kind", kind));
        self.end_seen(events, |_, _| {});
    }

    /// The player's familiar `id` gives way to one of a higher tier: it goes, wherever it is,
    /// leaving nothing behind (no corpse, no pile), and she is told so: "Tibb, your cat, goes
    /// back into the dark."
    pub(in crate::world) fn familiar_departs(&mut self, id: ActorId, events: &mut Vec<Event>) {
        let Some(actor) = self.state.actors.remove(&id) else {
            return;
        };
        let name = actor.familiar().map(|d| d.name.clone()).unwrap_or_default();
        let kind = fight::creature(self.content.creature(actor.creature));
        if actor.level == self.state.current_level && !actor.in_retinue() {
            events.push(Event::Departed {
                actor: id,
                at: actor.pos,
            });
            self.action.fallen.push(actor);
        }
        let said = Msg::new(msg::allies::FAMILIAR_DEPARTS);
        self.say(said.role("name", Phrase::literal(&name)).role("kind", kind));
    }

    /// The touch (the module docs): `attacker`'s melee hit landed on `target`, who lives. When
    /// the attacker is a familiar, its master's hex (`[familiar] touch`) is laid on the target
    /// at the degrees they would cast it now, with them as the giver, and every other hex of
    /// theirs on it that stacks by refreshing starts afresh at its own degree. Nothing for
    /// anyone else, for a target that is the master, or without the data.
    pub(in crate::world) fn familiar_touch(
        &mut self,
        attacker: ActorId,
        target: ActorId,
        kind: AttackKind,
        events: &mut Vec<Event>,
    ) {
        if kind != AttackKind::Melee {
            return;
        }
        let Some(master) = (self.state.actors.get(&attacker))
            .filter(|a| a.familiar().is_some())
            .and_then(Actor::master)
        else {
            return;
        };
        let content = self.content.clone();
        let Some(rules) = content.familiars() else {
            return;
        };
        if target == master || !self.state.actors.get(&target).is_some_and(|a| a.hp > 0) {
            return;
        }
        let spell = content.spell(rules.touch);
        let Some((status, _)) = spell.effect.status else {
            return;
        };
        let Some(degrees) =
            (self.state.actors.get(&master)).and_then(|m| m.spell_degrees(&content, spell))
        else {
            return;
        };
        // Her other hexes on it, each at its own degree, before the touch's own is laid.
        let hexes = content.hex_statuses();
        let others: Vec<_> = (self.state.actors[&target].effects.iter())
            .filter(|e| e.by == Some(master) && e.status != status && hexes.contains(&e.status))
            .filter(|e| content.status(e.status).stacking == Stacking::Refresh)
            .map(|e| (e.status, e.severity))
            .collect();
        for (other, severity) in others {
            self.afflict(target, other, severity, Some(master), events);
        }
        self.afflict(target, status, degrees, Some(master), events);
    }

    /// The bite (the module docs): `attacker`'s `blow` at `target`, more by its tier's `bite`
    /// when it hit, the attacker is a familiar, and the target is under a hex of its master's
    /// (from `fight.rs::resolve`, beside `lore_blow`). No draw.
    pub(in crate::world) fn familiar_bite(
        &self,
        attacker: ActorId,
        target: ActorId,
        blow: Blow,
    ) -> Blow {
        if !blow.strike.is_hit() {
            return blow;
        }
        let Some(master) = (self.state.actors.get(&attacker))
            .filter(|a| a.familiar().is_some())
            .and_then(Actor::master)
        else {
            return blow;
        };
        let bite = powers(&self.state, &self.content).bite;
        let hexes = self.content.hex_statuses();
        let hexed = (self.state.actors.get(&target)).is_some_and(|t| {
            (t.effects.iter()).any(|e| e.by == Some(master) && hexes.contains(&e.status))
        });
        if bite == 0 || !hexed {
            return blow;
        }
        Blow {
            damage: blow.damage + bite,
            ..blow
        }
    }

    /// What ally `id` finds to fight under `wanted` (`ally.rs::ally_plan`): a familiar, the
    /// nearest creature it sees under a hex of its master's first (the harrying); else, and for
    /// every other ally, the nearest it senses (`ally.rs::senses`).
    pub(super) fn quarry(
        &mut self,
        id: ActorId,
        wanted: &dyn Fn(&WorldState, &Content, &Actor, &Actor) -> bool,
    ) -> Option<(ActorId, Pos, bool)> {
        let master = (self.state.actors.get(&id))
            .filter(|a| a.familiar().is_some())
            .and_then(Actor::master);
        if let Some(master) = master {
            let hexes = self.content.hex_statuses().to_vec();
            let hexed = |s: &WorldState, c: &Content, me: &Actor, a: &Actor| {
                wanted(s, c, me, a)
                    && (a.effects.iter()).any(|e| e.by == Some(master) && hexes.contains(&e.status))
            };
            if let Some((target, at)) = self.nearest_in_sight(id, &hexed) {
                return Some((target, at, false));
            }
        }
        self.senses(id, wanted)
    }
}

#[cfg(test)]
impl World {
    /// Tests: a familiar comes to the player, the first beast of their race's first-tier list,
    /// as a cast of Call familiar brings one (`familiar_spell.rs`).
    pub(in crate::world) fn give_familiar(&mut self) {
        let race = self.lineage_spec().expect("a character").race;
        let rules = self.content.familiars().expect("familiars.toml");
        let list = rules
            .tier(1)
            .and_then(|t| t.list_of(&race))
            .expect("a list");
        let creature = list[0];
        let at = self.familiar_cell().expect("room for it");
        self.make_familiar((creature, 1, 0), at, None, &mut Vec::new());
    }

    /// Tests: the player's living familiar is of `tier`, as if a spell of that tier had called
    /// it (`Character::familiar`, which a cast sets).
    pub(in crate::world) fn set_familiar_tier(&mut self, tier: u8) {
        let id = self.familiar().expect("a familiar");
        let actor = &self.state.actors[&id];
        let remembered = RememberedFamiliar {
            creature: actor.creature,
            name: actor.familiar().expect("familiar data").name.clone(),
            tier,
        };
        let character = self.state.character.as_mut().expect("a character");
        character.familiar = Some(remembered);
    }
}

#[cfg(test)]
#[path = "familiar_tests.rs"]
mod tests;
