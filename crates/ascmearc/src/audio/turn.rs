//! A shown turn as the sound hears it (docs/design/audio.md §5.2, §5.3, §5.4; PRs 7 and 8): the
//! happenings the player perceived, each with its moment and its place, for the event map to
//! answer.
//!
//! **Perception only.** It reads the turn's perceived events (`Outcome::events`, which core
//! keeps only when the player saw them), the lines new in the message log, and the perception
//! snapshot: the player's own id, the creature tags the actors the player sees show (and showed
//! last turn, for one that died or stepped out of sight; asked of `SeenActor::is`, so a
//! reflection draws no breath), the terrain of a cell as the player sees or remembers it, where
//! the player looks from, and the sounds the player heard from sources they do not see
//! (`PerceptionView::sounds`: a kind, a volume, and the cell the hearing check placed it on, never who made it). There is
//! no trigger that reads the world, so nothing hidden can sound.
//!
//! **The places** are the cells the events name (where a step went, the door, where a blow
//! landed, a spell's origin for its cast and its centre or its bolt's end after), and a heard
//! sound's placed cell, each as cells from where the player looks from.
//!
//! **The moments** are the presentation's (`ui/moments.rs`): a blow when it lands, a death with
//! the blow that caused it, a launch when its missile leaves, a spell's phases at the starts of
//! its timeline; everything else when the turn is shown. With the `motion` effect off every
//! moment is the turn's start.

use super::files::{heard, tags};
use crate::game::Game;
use crate::ui::moments;
use ascmearc_core::combat::Strike;
use ascmearc_core::content::Content;
use ascmearc_core::perception::CellView;
use ascmearc_core::world::ActorId;
use ascmearc_core::{AttackKind, Event, Pos, SpellShape};
use ascmearc_sfx::files::{Happening, Key, Sounds, Trigger};
use std::collections::BTreeMap;

/// A happening the player perceived, at its moment: seconds after the turn was shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Perceived {
    pub at: f64,
    pub happening: Happening,
    /// Where it happened, in cells right of and below where the player looks from; none for
    /// what has no place (a status of the player's own, a level change, a line).
    pub place: Option<(i32, i32)>,
}

impl Perceived {
    /// How many cells away it happened (Chebyshev): 0 with no place.
    pub fn cells(&self) -> i32 {
        self.place.map_or(0, |(dx, dy)| dx.abs().max(dy.abs()))
    }
}

/// What the actors the player sees show of the map's creature tags (a happening's `creature`,
/// [`tags`]), by their ids: kept from one turn to the next, so that a death or a
/// step out of sight still knows what the player saw.
pub type Known = BTreeMap<ActorId, u32>;

/// The happenings of `game`'s last shown turn, as the map of `sounds` asks of them, in the order
/// of its events and then its new lines; `motion` is the effect's switch. `known` is what the last
/// turn's snapshot showed, and becomes this one's.
pub fn happenings(game: &Game, sounds: &Sounds, motion: bool, known: &mut Known) -> Vec<Perceived> {
    let world = &game.world;
    let (content, view) = (world.content(), world.perception());
    let map = sounds.map();
    let mut seen_now: Known = BTreeMap::new();
    for actor in view.actors() {
        seen_now.insert(actor.id, tags(map, content, actor));
    }
    let mut creatures = std::mem::take(known);
    creatures.extend(seen_now.iter().map(|(&id, &tags)| (id, tags)));
    let terrain = |p: Pos| match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => Some(u32::from(t.0)),
        CellView::Unknown => None,
    };
    let viewer = view.viewer();
    let turn = Turn {
        content,
        events: &game.last_outcome.events,
        player: world.player_id(),
        creatures: &creatures,
        motion,
        viewer,
    };
    let mut seen = turn.events(&terrain);
    if map.answers(Trigger::Message) {
        for entry in game.unread() {
            let happening =
                Happening::new(Trigger::Message).id(Key::Id, map.message(entry.id.as_str()));
            seen.push(Perceived {
                at: 0.0,
                happening,
                place: None,
            });
        }
    }
    if map.answers(Trigger::Heard) {
        // What was heard from sources the player does not see: the kind, the volume, the placed
        // cell. When the turn is shown.
        for sound in view.sounds() {
            seen.push(Perceived {
                at: 0.0,
                happening: heard(sound.kind, sound.volume),
                place: Some(offset(viewer, sound.pos)),
            });
        }
    }
    *known = seen_now;
    seen
}

/// `to` as cells right of and below `from`.
fn offset(from: Pos, to: Pos) -> (i32, i32) {
    (to.x - from.x, to.y - from.y)
}

/// What a turn's events are read with.
struct Turn<'a> {
    content: &'a Content,
    events: &'a [Event],
    player: ActorId,
    creatures: &'a Known,
    motion: bool,
    /// Where the player looks from: the listener.
    viewer: Pos,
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
            moments::launches(self.content, events)
        } else {
            Vec::new()
        };
        let spells = moments::spells(self.content, events);
        let mut seen = Vec::new();
        let viewer = self.viewer;
        let mut at = |at: f64, happening: Happening, place: Option<Pos>| {
            seen.push(Perceived {
                at,
                happening,
                place: place.map(|p| offset(viewer, p)),
            });
        };
        for (i, event) in events.iter().enumerate() {
            let breaks = || self.moment(|| moments::breaks(self.content, events, i));
            let door = |act: &str, pos: Pos| {
                (Happening::new(Trigger::Door).word(Key::DoorAct, act))
                    .id(Key::Terrain, terrain(pos))
            };
            match event {
                Event::ActorMoved { actor, to, .. } => {
                    let step = (Happening::new(Trigger::Step).word(Key::Who, self.who(*actor)))
                        .id(Key::Terrain, terrain(*to))
                        .id(Key::Creature, self.creature(*actor));
                    at(0.0, step, Some(*to));
                }
                Event::DoorOpened { pos } => at(0.0, door("open", *pos), Some(*pos)),
                Event::DoorClosed { pos } => at(0.0, door("close", *pos), Some(*pos)),
                Event::DoorKicked { pos } => at(0.0, door("kick", *pos), Some(*pos)),
                Event::DoorBroken { pos, door: was } => {
                    let broken = (Happening::new(Trigger::Door).word(Key::DoorAct, "break"))
                        .id(Key::Terrain, Some(u32::from(was.0)));
                    at(breaks(), broken, Some(*pos));
                }
                Event::ChestBroken { pos } => {
                    let chest = Happening::new(Trigger::Break).word(Key::What, "chest");
                    at(breaks(), chest, Some(*pos));
                }
                Event::WallBroken { pos, .. } => {
                    let wall = Happening::new(Trigger::Break).word(Key::What, "wall");
                    at(breaks(), wall, Some(*pos));
                }
                Event::Attacked {
                    attacker,
                    target,
                    kind,
                    strike,
                    damage,
                    to,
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
                    at(
                        self.moment(|| moments::blow(self.content, events, i)),
                        attack,
                        Some(*to),
                    );
                }
                Event::Missile { from, path, .. } => {
                    let loosed = launches.iter().find(|(e, _)| *e == i).map(|(_, t)| *t);
                    at(
                        self.moment(|| loosed.unwrap_or(0.0)),
                        Happening::new(Trigger::Launch),
                        from.or(path.first().copied()),
                    );
                }
                Event::Died {
                    actor, at: dead, ..
                } => {
                    let death = (Happening::new(Trigger::Death).word(Key::Who, self.who(*actor)))
                        .id(Key::Creature, self.creature(*actor));
                    at(
                        self.moment(|| moments::death(self.content, events, i)),
                        death,
                        Some(*dead),
                    );
                }
                Event::Spell { shape, origin, .. } => {
                    let Some(&(_, effect, start, timeline)) = spells.iter().find(|(e, ..)| *e == i)
                    else {
                        continue;
                    };
                    // Cast where it was cast from; it strikes at its centre or its bolt's end.
                    let (shape, struck) = match shape {
                        SpellShape::Burst { center, .. } => ("burst", *center),
                        SpellShape::Bolt { path } => {
                            ("bolt", path.last().copied().unwrap_or(*origin))
                        }
                    };
                    let spell = (Happening::new(Trigger::Spell))
                        .id(Key::Effect, Some(effect as u32))
                        .word(Key::Shape, shape);
                    let phases = [
                        ("cast", 0.0, *origin),
                        ("impact", timeline.impact_start(), struck),
                        ("linger", timeline.linger_start(), struck),
                    ];
                    for (phase, from, place) in phases {
                        let moment = self.moment(|| start + from);
                        at(moment, spell.word(Key::Phase, phase), Some(place));
                    }
                }
                Event::TrapSprung {
                    trap, at: sprung, ..
                } => {
                    let trap = Happening::new(Trigger::Trap).id(Key::Trap, Some(u32::from(trap.0)));
                    at(0.0, trap, Some(*sprung));
                }
                Event::Status { status, began, .. } => {
                    let status = (Happening::new(Trigger::Status))
                        .id(Key::Status, Some(u32::from(status.0)))
                        .word(Key::Began, if *began { "true" } else { "false" });
                    at(0.0, status, None);
                }
                // With its fade: the new level fades in from black from the turn's start
                // (`ui/effects.rs`, `FADE_SECONDS`).
                Event::LevelChanged { .. } => at(0.0, Happening::new(Trigger::Level), None),
                Event::FellThroughIce { at: fell, .. } => {
                    at(breaks(), Happening::new(Trigger::Fall), Some(*fell));
                }
                _ => {}
            }
        }
        seen
    }
}
