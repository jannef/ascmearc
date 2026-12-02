//! A shown turn as the sound hears it (docs/design/audio.md §5.2, §5.3; PR 7): the happenings
//! the player perceived, each with its moment, for the event map to answer.
//!
//! **Perception only.** It reads the turn's perceived events (`Outcome::events`, which core
//! keeps only when the player saw them), the lines new in the message log, and the perception
//! snapshot: the player's own id, the creature tags the actors the player sees show (and showed
//! last turn, for one that died or stepped out of sight; asked of `SeenActor::has_tag`, so a
//! reflection draws no breath), and the terrain of a cell as the
//! player sees or remembers it. There is no trigger that reads the world, so nothing hidden can
//! sound.
//!
//! **The moments** are the presentation's (`ui/moments.rs`): a blow when it lands, a death with
//! the blow that caused it, a launch when its missile leaves, a spell's phases at the starts of
//! its timeline; everything else when the turn is shown. With the `motion` effect off every
//! moment is the turn's start.

use crate::game::Game;
use crate::ui::moments;
use ascmearc_core::combat::Strike;
use ascmearc_core::content::Content;
use ascmearc_core::content::sound::{Happening, Key, Trigger};
use ascmearc_core::perception::CellView;
use ascmearc_core::world::ActorId;
use ascmearc_core::{AttackKind, Event, Pos, SpellShape};
use std::collections::BTreeMap;

/// A happening the player perceived, at its moment: seconds after the turn was shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perceived {
    pub at: f64,
    pub happening: Happening,
}

/// What the actors the player sees show of the map's creature tags (a happening's `creature`,
/// `SoundMap::creature`), by their ids: kept from one turn to the next, so that a death or a
/// step out of sight still knows what the player saw.
pub type Known = BTreeMap<ActorId, u32>;

/// The happenings of `game`'s last shown turn, in the order of its events and then its new
/// lines; `motion` is the effect's switch. `known` is what the last turn's snapshot showed, and
/// becomes this one's.
pub fn happenings(game: &Game, motion: bool, known: &mut Known) -> Vec<Perceived> {
    let world = &game.world;
    let (content, view) = (world.content(), world.perception());
    let map = content.sounds().map();
    let mut seen_now: Known = BTreeMap::new();
    for actor in view.actors() {
        seen_now.insert(actor.id, map.creature(content, actor));
    }
    let mut creatures = std::mem::take(known);
    creatures.extend(seen_now.iter().map(|(&id, &tags)| (id, tags)));
    let terrain = |p: Pos| match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => Some(u32::from(t.0)),
        CellView::Unknown => None,
    };
    let turn = Turn {
        content,
        events: &game.last_outcome.events,
        player: world.player_id(),
        creatures: &creatures,
        motion,
    };
    let mut seen = turn.events(&terrain);
    if map.answers(Trigger::Message) {
        for entry in game.unread() {
            let happening =
                Happening::new(Trigger::Message).id(Key::Id, map.message(entry.id.as_str()));
            seen.push(Perceived { at: 0.0, happening });
        }
    }
    *known = seen_now;
    seen
}

/// What a turn's events are read with.
struct Turn<'a> {
    content: &'a Content,
    events: &'a [Event],
    player: ActorId,
    creatures: &'a Known,
    motion: bool,
}

impl Turn<'_> {
    /// `player` or `other`.
    fn who(&self, actor: ActorId) -> &'static str {
        if actor == self.player {
            "player"
        } else {
            "other"
        }
    }

    /// The map's creature tags the player saw `actor` show, if they saw it.
    fn creature(&self, actor: ActorId) -> Option<u32> {
        self.creatures.get(&actor).copied()
    }

    /// A moment the presentation gives, or the turn's start without `motion`.
    fn moment(&self, at: impl FnOnce() -> f32) -> f64 {
        if self.motion { f64::from(at()) } else { 0.0 }
    }

    /// The events' happenings; `terrain` is a cell's terrain as the player knows it.
    fn events(&self, terrain: &dyn Fn(Pos) -> Option<u32>) -> Vec<Perceived> {
        let events = self.events;
        let launches = if self.motion {
            moments::launches(events)
        } else {
            Vec::new()
        };
        let spells = moments::spells(self.content, events);
        let mut seen = Vec::new();
        let mut at = |at: f64, happening: Happening| seen.push(Perceived { at, happening });
        for (i, event) in events.iter().enumerate() {
            let door = |act: &str, pos: Pos| {
                (Happening::new(Trigger::Door).word(Key::DoorAct, act))
                    .id(Key::Terrain, terrain(pos))
            };
            match event {
                Event::ActorMoved { actor, to, .. } => {
                    let step = (Happening::new(Trigger::Step).word(Key::Who, self.who(*actor)))
                        .id(Key::Terrain, terrain(*to))
                        .id(Key::Creature, self.creature(*actor));
                    at(0.0, step);
                }
                Event::DoorOpened { pos } => at(0.0, door("open", *pos)),
                Event::DoorClosed { pos } => at(0.0, door("close", *pos)),
                Event::DoorKicked { pos } => at(0.0, door("kick", *pos)),
                Event::DoorBroken { door: was, .. } => {
                    let broken = (Happening::new(Trigger::Door).word(Key::DoorAct, "break"))
                        .id(Key::Terrain, Some(u32::from(was.0)));
                    at(0.0, broken);
                }
                Event::ChestBroken { .. } => {
                    at(0.0, Happening::new(Trigger::Break).word(Key::What, "chest"));
                }
                Event::WallBroken { .. } => {
                    at(0.0, Happening::new(Trigger::Break).word(Key::What, "wall"));
                }
                Event::Attacked {
                    attacker,
                    target,
                    kind,
                    strike,
                    damage,
                    ..
                } => {
                    let kind = match kind {
                        AttackKind::Melee => "melee",
                        AttackKind::Ranged => "ranged",
                        AttackKind::Thrown => "thrown",
                        AttackKind::Spell => "spell",
                    };
                    let mut attack = (Happening::new(Trigger::Attack).word(Key::Kind, kind))
                        .word(Key::Target, self.who(*target))
                        .id(Key::Damage, damage.map(|d| u32::from(d.0)))
                        .id(Key::Creature, self.creature(*attacker));
                    if let Some(strike) = strike {
                        let word = match strike {
                            Strike::Hit { critical: false } => "hit",
                            Strike::Hit { critical: true } => "critical",
                            Strike::Missed { .. } => "missed",
                            Strike::Soaked => "soaked",
                            Strike::Resisted => "resisted",
                        };
                        attack = attack.word(Key::Strike, word);
                    }
                    at(self.moment(|| moments::blow(events, i)), attack);
                }
                Event::Missile { .. } => {
                    let loosed = launches.iter().find(|(e, _)| *e == i).map(|(_, t)| *t);
                    at(
                        self.moment(|| loosed.unwrap_or(0.0)),
                        Happening::new(Trigger::Launch),
                    );
                }
                Event::Died { actor, .. } => {
                    let death = (Happening::new(Trigger::Death).word(Key::Who, self.who(*actor)))
                        .id(Key::Creature, self.creature(*actor));
                    at(self.moment(|| moments::death(events, i)), death);
                }
                Event::Spell { shape, .. } => {
                    let Some(&(_, effect, start, timeline)) = spells.iter().find(|(e, ..)| *e == i)
                    else {
                        continue;
                    };
                    let shape = match shape {
                        SpellShape::Burst { .. } => "burst",
                        SpellShape::Bolt { .. } => "bolt",
                    };
                    let spell = (Happening::new(Trigger::Spell))
                        .id(Key::Effect, Some(effect as u32))
                        .word(Key::Shape, shape);
                    let phases = [
                        ("cast", 0.0),
                        ("impact", timeline.impact_start()),
                        ("linger", timeline.linger_start()),
                    ];
                    for (phase, from) in phases {
                        let moment = self.moment(|| start + from);
                        at(moment, spell.word(Key::Phase, phase));
                    }
                }
                Event::TrapSprung { trap, .. } => {
                    let sprung =
                        Happening::new(Trigger::Trap).id(Key::Trap, Some(u32::from(trap.0)));
                    at(0.0, sprung);
                }
                Event::Status { status, began, .. } => {
                    let status = (Happening::new(Trigger::Status))
                        .id(Key::Status, Some(u32::from(status.0)))
                        .word(Key::Began, if *began { "true" } else { "false" });
                    at(0.0, status);
                }
                // With its fade: the new level fades in from black from the turn's start
                // (`ui/effects.rs`, `FADE_SECONDS`).
                Event::LevelChanged { .. } => at(0.0, Happening::new(Trigger::Level)),
                Event::FellThroughIce { .. } => at(0.0, Happening::new(Trigger::Fall)),
                _ => {}
            }
        }
        seen
    }
}
