//! The birth sign's gifts in the world: the talents a character's sign
//! grants ([`crate::character::Character::grants`]) are put into the player's
//! [`Actor::talents`](crate::world::Actor) when a run starts, and saved with them: a save holds
//! exactly the talents it was made with (`docs/dev/saves.md`). What each gift does is read through
//! [`crate::talent::TalentMods`] where its rule lives, as every talent is.

use crate::action::{Event, SpellShape};
use crate::character::Character;
use crate::content::{Content, People, TerrainDef};
use crate::damage::Damage;
use crate::geom::Pos;
use crate::ice::Shock;
use crate::msg;
use crate::rng::draw;
use crate::talent::{Taken, Talents};
use crate::world::magic::spell::Caster;
use crate::world::{ActorId, World};
use std::collections::BTreeSet;

/// Puts the talents `people` grants (Versatile, `racial.rs`), the gifts of `character`'s
/// sign, and the flaws a god's wrath marked them with (`boons`: Forsaken) into `talents` in grant
/// order, in place of whatever granted talents it held (none for a run without a character); the
/// other boons (an old altar's bargains) are held too. None of `stripped` (taken for
/// good by the ratfolk craving, `craving.rs`) is granted.
pub(in crate::world) fn grant(
    content: &Content,
    (people, character): (People, Option<&Character>),
    boons: &[Taken],
    stripped: &BTreeSet<String>,
    (slotted, talents): (bool, &mut Talents),
) {
    let mut grants: Vec<&str> =
        (content.people(people).talents.iter().map(String::as_str)).collect();
    let sign = character.map_or(Vec::new(), |c| c.grants(content));
    grants.extend(sign.iter().copied());
    grants.extend(boons.iter().map(|b| b.id.as_str()));
    grants.retain(|id| !stripped.contains(*id));
    talents.regrant(content, slotted, &grants);
    // A gift of a tree others pick from (the Griffin's Keen ears) is held as that pick is: given
    // once, never twice.
    let book = content.talents();
    for id in sign.into_iter().filter(|id| !stripped.contains(*id)) {
        if book.id(id).is_some_and(|t| !book.get(t).granted) {
            talents.take(content, slotted, id, None);
        }
    }
    for boon in boons.iter().filter(|b| !stripped.contains(&b.id)) {
        talents.take(content, slotted, &boon.id, boon.choice.as_deref());
    }
}

/// Whether stepping onto `terrain` is wading (Strong swimmer): water
/// (terrain that freezes) or ground a disease is caught wading in (a marsh).
pub(in crate::world) fn wading(content: &Content, terrain: &TerrainDef) -> bool {
    if terrain.freeze.is_some() {
        return true;
    }
    let Some(id) = content.terrain_id(&terrain.id) else {
        return false;
    };
    (content.disease_ids()).any(|(_, d)| {
        d.wading
            .as_ref()
            .is_some_and(|w| w.terrain.iter().any(|t| t.id() == id))
    })
}

/// What [`Progress::once`](crate::world::Progress) records once the Phoenix has risen.
pub(crate) const RISEN: &str = "risen";
/// What it records once it has risen the second time Second rising allows.
pub(crate) const RISEN_TWICE: &str = "risen_twice";
/// What it records once it has risen by a profane gift (Twice-born, docs/dev/character.md):
/// a once of its own, so a Phoenix who is Twice-born rises once by each.
pub(crate) const PROFANE_RISEN: &str = "profane_risen";

/// Who gives `actor` the rising from the ashes: a talent of theirs that is no profane gift (the
/// Phoenix's sign), and a profane gift (Twice-born).
fn rising_sources(actor: &crate::world::Actor, content: &Content) -> (bool, bool) {
    let book = content.talents();
    let (mut sign, mut profane) = (false, false);
    for taken in actor.rare().talents.iter() {
        let Some(id) = book.id(&taken.id) else {
            continue;
        };
        let rises = (book.get(id).effects.iter()).any(|e| {
            matches!(
                e,
                crate::content::TalentEffect::Vigour(
                    crate::talent::VigourEffect::RiseFromAshes { .. }
                )
            )
        });
        if rises {
            if content.profane().gift(id).is_some() {
                profane = true;
            } else {
                sign = true;
            }
        }
    }
    (sign, profane)
}

impl World {
    /// The player, about to die of a hit, a trap, or a status, rises from the ashes instead if
    /// their talents let them and they have not yet (once in a life): the
    /// once is spent, they are Ashen and back at a share of their (Ashen) hit points, every
    /// degree of bleeding gone (what magical healing cures, `magic_heal.rs`), and flames
    /// burst from them, one roll of their damage for every creature they reach, melting the ice
    /// there. Returns whether they rose. A gameplay draw (the flames' damage) only then.
    pub(in crate::world) fn rise_from_ashes(&mut self, events: &mut Vec<Event>) -> bool {
        let content = self.content.clone();
        let player = self.state.player;
        let mods = self.state.player().talent_mods(&content).clone();
        let Some(rise) = mods.vigour.rise else {
            return false;
        };
        // Once in a life by the sign; Second rising (a Phoenix's pick) allows one more; a
        // profane gift (Twice-born) one of its own, after the sign's.
        let (sign, profane) = rising_sources(self.state.player(), &content);
        let happened = |flag: &str| self.state.progress.happened(flag);
        let flag = if sign && !happened(RISEN) {
            RISEN
        } else if sign && mods.vigour.second_rising && !happened(RISEN_TWICE) {
            RISEN_TWICE
        } else if profane && !happened(PROFANE_RISEN) {
            PROFANE_RISEN
        } else {
            return false;
        };
        self.state.progress.once.insert(flag.to_string());
        self.say(msg::character::RISE_FROM_ASHES);
        // Reborn whole (a lucky day's gift): whole again, and no Ashen (`lucky.rs`).
        if !self.reborn_whole(events) {
            self.afflict(player, rise.status, 1, None, events);
            let me = self.player_mut();
            let max = i64::from(me.max_hp());
            me.hp = i32::try_from(max * i64::from(rise.hp_percent) / 100)
                .unwrap_or(i32::MAX)
                .max(1);
            // Risen by fire, as by a heal of magic: the bleeding stops.
            self.cure_by_magic(player, events);
        }
        let center = self.player_pos();
        let burst = &rise.burst;
        let level = self.state.current();
        let opaque = |p: Pos| p != center && level.is_opaque(&content, p);
        let cells = crate::world::magic::spell::burst_cells(center, burst.radius, opaque);
        // Its fire flashes as a spell's (`world/magic/flash.rs`).
        self.flash(burst.kind, center, &cells);
        events.push(Event::Spell {
            effect: burst.spell.clone(),
            origin: center,
            shape: SpellShape::Burst {
                center,
                radius: burst.radius,
            },
            cells: cells.clone(),
            cast: None,
        });
        let roll = burst
            .damage
            .roll(&mut draw!(self, "stars/burst/player"), burst.reroll);
        let near = self.state.in_focus(&self.state.current_level);
        let caught: Vec<ActorId> = (self.state.actors.of(&near))
            .filter(|a| a.id != player && cells.contains(&a.pos))
            .map(|a| a.id)
            .collect();
        for id in caught {
            let damage = Damage::new(roll, burst.kind);
            self.spell_hurts(Caster::Actor(player), id, (center, false), damage, events);
        }
        self.shock(center, burst.radius, Shock::Heat, events);
        true
    }
}
