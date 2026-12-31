//! Look mode: a cursor the player moves over the map to read what is there. It is a
//! free action — no game time passes — and it only describes what the player perceives, in a
//! panel beside the cell ([`draw_panel`]) that the go menu and targeting draw too.
//!
//! It is said from `assets/lang/en/ui/look.toml`: a sentence entry per shape of the cell,
//! the clauses it holds nested in it as messages (`docs/dev/localization.md` "Nested messages"),
//! an empty slot for a clause that does not apply. Creatures, things, and the ground are
//! phrases, so the language gives their articles and numbers.

use super::menu::wrap_hard;
use super::target::in_view;
use super::text::{UiText, look as T, ui_msg_in, ui_with};
use super::{PANEL_BG, Rect2, TEXT, TEXT_DIM};
use crate::render::console::{Cell, Console};
use ascmearc_simulation::Pos;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::data_line::{animated_moves, description};
use ascmearc_simulation::content::{
    ActionKind, Altar, Content, CreatureId, MaterialId, Noun, ServiceKind, Stance, TerrainId,
    Trait, TrapId, ZoneKind,
};
use ascmearc_simulation::damage::ResistanceWord;
use ascmearc_simulation::lang::{Arg, MessageId, Modifier, Msg, Person, Phrase, Word};
use ascmearc_simulation::magic::Numbers;
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::perception::{BelowView, CellView, PerceptionView, SeenActor};
use ascmearc_simulation::world::ActorId;
use std::cmp::Ordering;

/// The widest the panel gets: beside a cursor in the middle of 80 columns.
const PANEL_W: i32 = 38;
/// The least room the side away from the player needs, or the panel goes to the other side.
const PANEL_ROOM: i32 = 24;

/// Cursor colors: dark glyph on a warm highlight, so it reads on any terrain and under any light.
pub const CURSOR_FG: Rgb = Rgb::new(0x14, 0x12, 0x10);
pub const CURSOR_BG: Rgb = Rgb::new(0xe0, 0xc0, 0x70);

/// What the panel says of the cell `p`, a paragraph each: what is there ([`describe`]), and what
/// the player knows of a creature's kind ([`known`]).
fn about(view: &PerceptionView<'_>, p: Pos, blood: bool) -> Vec<String> {
    let mut said = vec![describe(view, p, blood)];
    said.extend(known(view, p));
    said
}

/// Draws the panel that tells what is on the cell `p`, shown at console cell `at` of the map's
/// `area`, beside it and level with it, on the side away from the player, whence a line of fire
/// comes. With no room there it stands on their side, above or below that line.
pub(super) fn draw_panel(
    console: &mut Console,
    area: Rect2,
    at: (i32, i32),
    view: &PerceptionView<'_>,
    p: Pos,
    blood: bool,
) {
    let me = view.viewer();
    let room = |right| match right {
        true => area.x + area.w - at.0 - 2,
        false => at.0 - 1 - area.x,
    };
    let away = p.x >= me.x;
    let beyond = room(away) >= PANEL_ROOM.min(room(!away));
    let on_right = away == beyond;
    let width = PANEL_W.min(room(on_right));
    if width < 5 || area.h < 3 {
        return;
    }
    let lines: Vec<String> = (about(view, p, blood).iter())
        .flat_map(|text| wrap_hard(text, width - 4))
        .take((area.h - 2) as usize)
        .collect();
    let widest = lines.iter().map(|l| l.chars().count()).max();
    let (w, h) = (widest.unwrap_or(0) as i32 + 4, lines.len() as i32 + 2);
    let x = if on_right { at.0 + 2 } else { at.0 - 1 - w };
    let last = area.y + area.h - h;
    let y = match me.y.cmp(&p.y) {
        _ if beyond => at.1 - 1,
        Ordering::Less => at.1 + 1,
        Ordering::Equal if at.1 < last => at.1 + 1,
        Ordering::Equal | Ordering::Greater => at.1 - h,
    };
    let y = y.clamp(area.y, last);
    console.frame(x, y, w, h, TEXT_DIM, PANEL_BG);
    for (row, line) in (y + 1..).zip(&lines) {
        console.print(x + 2, row, line, TEXT);
    }
}

/// What Tab goes through in look mode: the creatures the player sees, nearest first, then the
/// places they know ([`PerceptionView::places`]).
pub fn interests(view: &PerceptionView<'_>) -> Vec<Pos> {
    let mut cells: Vec<Pos> = in_view(view).iter().map(|a| a.pos).collect();
    for place in view.places() {
        if !cells.contains(&place.at) {
            cells.push(place.at);
        }
    }
    cells
}

/// One line describing what the player knows about `p`: who is there, what lies there (as seen
/// or remembered), on what (a known trap on its terrain: "on a pit on stone floor"), in which
/// special room (once they have been in it), and what was heard there; over the air of a floor
/// above the ground, what is far below ([`far_below`]). Blood they know of there
/// reads before the terrain ("on blood-stained stone floor"), and char before that ("on charred
/// stone floor"), if `blood` is shown. A named place
/// with a note adds it after: "A mountain pass, Beorggeat. The way you came, and the way out.
/// Snow lies on it, but it can be crossed."; so does terrain with a description (a spent altar's), an altar's kind's or its
/// church's ("A hallowed altar. Its light is warm."), and then a
/// gravestone's inscription.
pub fn describe(view: &PerceptionView<'_>, p: Pos, blood: bool) -> String {
    let mut lines = vec![describe_cell(view, p, blood)];
    lines.extend(keeper(view, p));
    // A seal's sign next, before any long description: it is what the player looks for.
    lines.extend(view.seal_sign(p));
    if let Some(below) = view.below(p) {
        lines.push(clause(T::FAR_BELOW, [("below", far_below(view, below))]));
    }
    // The data's own words after it, as written: a place's note, a terrain's description (a
    // spent altar's), an altar's, or a chest's band's, and a gravestone's inscription last ("A
    // gravestone. Here lies Ælfric Wudu, 1381–1427.").
    lines.extend((view.place(p)).and_then(|place| place.note_arg()));
    let content = view.content();
    let band = (view.chest_at(p)).and_then(|c| content.chests().bands.get(c.band));
    let described = match (band, view.cell(p)) {
        (Some(band), _) => Some(description("chest", &band.id)),
        // An altar's by its kind, or its church's.
        (None, CellView::Visible(t) | CellView::Remembered(t)) => match lit_altar(view, p, t) {
            Some(altar) => content.altar_description(&altar),
            None => {
                let def = content.terrain(t);
                def.description
                    .as_ref()
                    .map(|_| description("terrain", &def.id))
            }
        },
        (None, CellView::Unknown) => None,
    };
    lines.extend(described.map(Arg::said));
    lines.extend(view.epitaph(p).cloned());
    // The run's content renders it: the names nested in it are its lines of data.
    let msg = Msg::new(MessageId::new(T::LINES.id)).role("lines", Arg::List(lines));
    ui_msg_in(view.content(), msg)
}

/// What a shopkeeper the player sees at `p` is, hinted at.
fn keeper(view: &PerceptionView<'_>, p: Pos) -> Option<Arg> {
    let content = view.content();
    let actor = (view.actor_at(p)).filter(|a| a.is(content, Trait::Shopkeeper))?;
    let who = proper_name(content, actor).unwrap_or_else(|| kind(content, actor));
    Some(clause(T::KEEPER, [("who", who.into())]))
}

/// What the player's Knowledge tells of the creature at `p`, if it tells anything: "You know the
/// skeleton is immune to poison, resistant to piercing, and vulnerable to bludgeoning." Words of
/// the `stats` layer's resistances, never a number (Knowledge).
fn known(view: &PerceptionView<'_>, p: Pos) -> Option<String> {
    let content = view.content();
    let actor = view.actor_at(p)?;
    let known = view.known_resistances(actor);
    let kinds = |word| -> Vec<Arg> {
        (known.iter().filter(|(_, w)| *w == word))
            .map(|(k, _)| Phrase::id(format!("damage_type:{}", content.damage_type(*k).id)).into())
            .collect()
    };
    let parts: Vec<Arg> = [
        (ResistanceWord::Immune, T::IMMUNE_TO),
        (ResistanceWord::Resistant, T::RESISTANT_TO),
        (ResistanceWord::Vulnerable, T::VULNERABLE_TO),
    ]
    .into_iter()
    .filter_map(|(word, text)| {
        let kinds = kinds(word);
        (!kinds.is_empty()).then(|| clause(text, [("kinds", Arg::List(kinds))]))
    })
    .collect();
    let absorbs = kinds(ResistanceWord::Absorbs);
    let text = match (parts.is_empty(), absorbs.is_empty()) {
        (true, true) => return None,
        (false, true) => T::KNOWN,
        (true, false) => T::KNOWN_ABSORBS,
        (false, false) => T::KNOWN_ABSORBS_TOO,
    };
    let who = match proper_name(content, actor) {
        Some(proper) => proper,
        None if actor.ally => made_of(content, actor, kind(content, actor)).owned_by(you()),
        None => made_of(content, actor, kind(content, actor)),
    };
    Some(ui_with(
        text,
        &[
            ("who", who.into()),
            ("parts", Arg::List(parts)),
            ("kinds", Arg::List(absorbs)),
        ],
    ))
}

/// A UI entry said inside another, with its slots filled.
fn clause<const N: usize>(text: UiText, args: [(&'static str, Arg); N]) -> Arg {
    let msg = (args.into_iter()).fold(Msg::new(MessageId::new(text.id)), |msg, (role, arg)| {
        msg.role(role, arg)
    });
    msg.into()
}

/// An empty slot: a clause that does not apply.
fn none() -> Arg {
    Arg::empty()
}

/// `items` joined by `joiner` (`listed`, `tags`), a nested entry per join; none for none.
fn joined(joiner: UiText, items: Vec<Arg>) -> Option<Arg> {
    let mut items = items.into_iter().rev();
    let last = items.next()?;
    Some(items.fold(last, |rest, first| {
        clause(joiner, [("first", first), ("rest", rest)])
    }))
}

/// The player, as an owner ("your wolf").
fn you() -> Phrase {
    Phrase::literal("").person(Person::You)
}

/// A `word:` phrase: a fixed lexicon id, a word the screen names ("object").
fn word(text: &'static str) -> Phrase {
    // lang: label a fixed id, a word the screen names
    Phrase::id(format!("word:{text}"))
}

/// A creature type as a phrase.
fn creature_phrase(content: &Content, creature: CreatureId) -> Phrase {
    Phrase::id(format!("creature:{}", content.creature(creature).id))
}

/// A seen creature's type as a phrase.
fn kind(content: &Content, actor: &SeenActor) -> Phrase {
    creature_phrase(content, actor.creature)
}

/// A terrain as a phrase.
fn terrain_phrase(content: &Content, t: TerrainId) -> Phrase {
    Phrase::id(format!("terrain:{}", content.terrain(t).id))
}

/// A known trap as a phrase: its name (`trap:<id>`).
fn trap_phrase(content: &Content, trap: TrapId) -> Phrase {
    content.trap_phrase(trap)
}

/// What look mode says of a zone on a cell (`world/magic/zone.rs`).
fn zone_words(kind: ZoneKind) -> Arg {
    let text = match kind {
        ZoneKind::Fire => T::ZONE_FIRE,
        ZoneKind::Fouled => T::ZONE_FOULED,
        ZoneKind::Rime => T::ZONE_RIME,
        ZoneKind::Slick => T::ZONE_SLICK,
        ZoneKind::Dark => T::ZONE_DARK,
        ZoneKind::Smoke => T::ZONE_SMOKE,
    };
    clause(text, [])
}

/// [`describe`] without a place's note: who is there ([`creature`]), what lies there
/// ([`pile`]), on what ground ([`ground`], a known trap), and what was heard there.
fn describe_cell(view: &PerceptionView<'_>, p: Pos, blood: bool) -> Arg {
    let content = view.content();
    // The ground after "on", with the room it lies in.
    let on = |t| ground(view, p, t, blood, false, room_after(view, p));
    // A known trap is part of the ground: "a fireball trap on stone floor".
    let trap = (view.trap(p).filter(|_| view.chest_at(p).is_none()))
        .map(|t| Arg::from(trap_phrase(content, t)));
    let terrain = |t| match &trap {
        Some(trap) => clause(T::TRAP_ON, [("trap", trap.clone()), ("ground", on(t))]),
        None => on(t),
    };
    // The ground named alone, with its article unless it is named in the plural ("webs") or as
    // a mass noun ("open air").
    let named = |t| match &trap {
        Some(_) => terrain(t),
        None => ground(view, p, t, blood, true, room_after(view, p)),
    };
    // Nothing but a trap there: the trap first ("A pit, on stone floor.").
    if let Some(trap) = &trap
        && view.actor_at(p).is_none()
        && view.objects(p).is_empty()
    {
        return trap_alone(view, p, trap.clone(), on);
    }
    // A sound heard there (never on a cell the player sees): "You hear footsteps here."
    let heard = view.sound_at(p).map(|s| Arg::from(s.you_hear()));
    let things = pile(view, p);
    let here = (things.clone()).map_or_else(none, |o| clause(T::HERE, [("things", o)]));
    // What the player remembers at a cell out of sight.
    let memory = |t| match &things {
        Some(things) => clause(
            T::THINGS_ON,
            [("things", things.clone()), ("ground", terrain(t))],
        ),
        None => named(t),
    };
    let in_case = |things: &Arg, t| {
        let case = Arg::from(terrain_phrase(content, t));
        [("things", things.clone()), ("case", case)]
    };
    match (view.cell(p), heard) {
        (CellView::Visible(t), _) => match (view.actor_at(p), &things) {
            (Some(_), _) if p == view.viewer() => {
                clause(T::YOU, [("ground", terrain(t)), ("here", here)])
            }
            (Some(actor), _) => clause(
                T::SEEN_CREATURE,
                [
                    ("who", creature(view, actor)),
                    ("ground", terrain(t)),
                    ("here", here),
                ],
            ),
            (None, Some(things)) if content.terrain(t).case => {
                clause(T::SEEN_THINGS_IN, in_case(things, t))
            }
            (None, Some(things)) => clause(
                T::SEEN_THINGS,
                [("things", things.clone()), ("ground", terrain(t))],
            ),
            (None, None) => clause(T::SEEN_GROUND, [("ground", named(t))]),
        },
        (CellView::Remembered(t), Some(heard)) => clause(
            T::HEARD_WHERE_REMEMBERED,
            [("heard", heard), ("memory", memory(t))],
        ),
        (CellView::Remembered(t), None) => match &things {
            Some(things) if content.terrain(t).case => {
                clause(T::REMEMBER_THINGS_IN, in_case(things, t))
            }
            Some(things) => clause(
                T::REMEMBER_THINGS,
                [("things", things.clone()), ("ground", terrain(t))],
            ),
            None => {
                let room = (room(view, p))
                    .map_or_else(none, |room| clause(T::ROOM_AFTER_COMMA, [("room", room)]));
                let ground = ground(view, p, t, blood, true, none());
                clause(T::REMEMBER_GROUND, [("ground", ground), ("room", room)])
            }
        },
        (CellView::Unknown, Some(heard)) => clause(T::HEARD_HERE, [("heard", heard)]),
        (CellView::Unknown, None) if view.smoke_face(p) => clause(T::UNKNOWN_SMOKE, []),
        (CellView::Unknown, None) => clause(T::UNKNOWN, []),
    }
}

/// What is far below an air cell of a floor above the ground, as the player sees or remembers it
/// (docs/dev/world.md): the creature standing there as it stood ("a wolf, on grass"; it is not
/// examined further: how it stands toward them, how hurt it is, and what it wears stay unknown
/// from this height), else what lies there ("a dagger, on grass"), else the ground ("grass");
/// remembered, the ground as last seen from above.
fn far_below(view: &PerceptionView<'_>, below: BelowView<'_>) -> Arg {
    let content = view.content();
    let ground = Arg::from(terrain_phrase(content, below.terrain()));
    let (actor, pile) = match below {
        BelowView::Visible(cell) => (cell.actor, cell.pile.as_ref()),
        BelowView::Remembered(_) => (None, None),
    };
    match (actor, pile) {
        (Some(actor), _) => clause(
            T::BELOW_CREATURE,
            [
                ("who", creature_phrase(content, actor.creature).into()),
                ("ground", ground),
            ],
        ),
        (None, Some(top)) => clause(
            T::BELOW_THING,
            [("what", view.lore().phrase(top).into()), ("ground", ground)],
        ),
        (None, None) => clause(T::BELOW_GROUND, [("ground", ground)]),
    }
}

/// The ground of `p`, of terrain `t`, as look mode names it, a clause: said after "on"
/// (`ground`), or alone with its article (`ground_named`, by the terrain's noun) if `named`;
/// with `room` after it ([`room_after`], or none).
fn ground(
    view: &PerceptionView<'_>,
    p: Pos,
    t: TerrainId,
    blood: bool,
    named: bool,
    room: Arg,
) -> Arg {
    let (phrase, of, place) = fixture(view, p, t, blood);
    let text = match (named, view.content().terrain(t).noun) {
        (false, _) => T::GROUND,
        (true, Noun::One) => T::GROUND_NAMED,
        (true, Noun::Plural) => T::GROUND_NAMED_PLURAL,
        (true, Noun::Mass) => T::GROUND_NAMED_MASS,
    };
    clause(
        text,
        [
            ("ground", phrase.into()),
            ("of", of),
            ("where", place),
            ("room", room),
        ],
    )
}

/// What the ground of `p`, of terrain `t`, is called with what stands on it, as look mode names
/// it: the terrain, or a chest or a statue there, a wall found hollow, with blood and char
/// before it if `blood` is shown; its `of` clause (a statue's, a chest's known trap); and its
/// `where` clause: where it leads, that it is partly dug, or the named place.
fn fixture(view: &PerceptionView<'_>, p: Pos, t: TerrainId, blood: bool) -> (Phrase, Arg, Arg) {
    let content = view.content();
    // A chest goes by its band: "a coffer", "an open coffer", "a locked coffer" (Chest-wise);
    // its known trap after it: "a coffer, trapped: an arrow trap".
    let chest = view.chest_at(p);
    let chest_trap = view.trap(p).filter(|_| chest.is_some());
    let def = content.terrain(t);
    // The chest's state, said nearest its name: "a charred open coffer".
    let mut state = None;
    let (phrase, of) = match (chest, view.statue_at(p)) {
        (Some(chest), _) => {
            // The band's name (`chest:<band>`) with its state (`chest_state:`), else the terrain.
            let name = match chest.phrase(content.chests()) {
                Some((name, said)) => {
                    state = said;
                    name
                }
                None => terrain_phrase(content, t),
            };
            let trapped = chest_trap.map_or_else(none, |trap| {
                clause(T::TRAPPED, [("trap", trap_phrase(content, trap).into())])
            });
            (name, trapped)
        }
        // A statue of the stoned goes by what it was: "a statue of a dwarf, mouth open", or
        // by the past character the graveyard names it for: "a statue of Brakka the dwarf".
        (None, Some(was)) => {
            let of = match view.statue_name(p) {
                Some(fallen) if !fallen.race.is_empty() => clause(
                    T::FALLEN,
                    [
                        ("name", Phrase::literal(&fallen.name).into()),
                        ("race", content.species_phrase(&fallen.race).into()),
                    ],
                ),
                Some(fallen) => Phrase::literal(&fallen.name).into(),
                None => creature_phrase(content, was).into(),
            };
            let of = clause(T::STATUE_OF, [("of", of)]);
            (terrain_phrase(content, t), of)
        }
        // An altar goes by its kind: "a hallowed altar" (a spent one is a spent altar).
        (None, None) => match lit_altar(view, p, t) {
            Some(altar) => (content.altar_phrase(&altar), none()),
            None => (terrain_phrase(content, t), none()),
        },
    };
    // Char reads before the blood: "charred blood-stained stone floor"; a wall the player found
    // sounds hollow (a sealed room's breach) says so: "a hollow stone wall".
    let char = (view.scorch(p).filter(|_| blood)).map(ascmearc_simulation::scorch::adjective);
    let stain = (view.blood(p).filter(|_| blood)).map(|stain| stain.adjective(!def.transparent));
    // Snow reads nearest the ground's name, blood over it: "blood-stained snow-covered grass".
    let snow = (content.climate().snow())
        .and_then(|snow| snow.band(view.snow(p)))
        .map(|band| Word::id(format!("snow:{}", band.id)));
    let hollow = (view.hollow(p) && chest.is_none() && view.statue_at(p).is_none())
        .then(|| Word::id("word:hollow"));
    let phrase = [char, stain, snow, hollow, state]
        .into_iter()
        .flatten()
        .fold(phrase, |phrase, adjective| {
            phrase.with(Modifier::Adjective(adjective))
        });
    // Stairs and locations name where they lead: "a staircase down, leading to the Depths 1";
    // a wall in sight that was dug into says so: "a stone wall, partly dug"; a named place its
    // name: "a volcano, Fyrbeorg".
    let place = match view.leads_to(p) {
        Some(to) => clause(T::LEADING_TO, [("to", to)]),
        None if view.is_dug(p) => clause(T::PARTLY_DUG, []),
        None => match view.place(p) {
            Some(place) => clause(T::PLACE, [("place", place.name_arg())]),
            None => none(),
        },
    };
    (phrase, of, place)
}

/// The altar standing at `p` on terrain `t`, as the player sees or remembers it: one with its
/// glow, not spent.
fn lit_altar(view: &PerceptionView<'_>, p: Pos, t: TerrainId) -> Option<Altar> {
    (Some(t) == view.content().altars().terrain)
        .then(|| view.altar_at(p))
        .flatten()
}

/// The room clause after the ground's name ([`room`]): after a comma where the ground leads
/// somewhere ("a staircase down, leading to the Vast Caverns, in a sanctuary"); none for none.
fn room_after(view: &PerceptionView<'_>, p: Pos) -> Arg {
    match (room(view, p), view.leads_to(p)) {
        (Some(room), Some(_)) => clause(T::ROOM_AFTER_COMMA, [("room", room)]),
        (Some(room), None) => clause(T::ROOM, [("room", room)]),
        (None, _) => none(),
    }
}

/// Where the walkable ground of `p` lies, as it reads after the ground's name: the special room
/// the player has been in ("in a sanctuary") and a zone lying on it ("under a foul reek"), a
/// list; none for neither.
fn room(view: &PerceptionView<'_>, p: Pos) -> Option<Arg> {
    let walkable = match view.cell(p) {
        CellView::Visible(t) | CellView::Remembered(t) => view.content().terrain(t).walkable,
        CellView::Unknown => false,
    };
    let room = (view.room(p).filter(|_| walkable)).map(|r| {
        let room = Phrase::id(format!("room:{}", r.id));
        clause(T::IN_ROOM, [("room", room.into())])
    });
    let zone = view.zone_at(p).map(zone_words);
    joined(T::LISTED, [room, zone].into_iter().flatten().collect())
}

/// A cell that holds nothing but a known trap `trap`: the trap first ("A pit, on stone floor."),
/// on its ground (`on`).
fn trap_alone(view: &PerceptionView<'_>, p: Pos, trap: Arg, on: impl Fn(TerrainId) -> Arg) -> Arg {
    match (view.cell(p), view.sound_at(p)) {
        (CellView::Visible(t), _) => clause(T::SEEN_TRAP, [("trap", trap), ("ground", on(t))]),
        (CellView::Remembered(t), Some(heard)) => {
            let memory = clause(T::TRAP_ON, [("trap", trap), ("ground", on(t))]);
            clause(
                T::HEARD_WHERE_REMEMBERED,
                [("heard", heard.you_hear().into()), ("memory", memory)],
            )
        }
        (CellView::Remembered(t), None) => {
            clause(T::REMEMBER_TRAP, [("trap", trap), ("ground", on(t))])
        }
        (CellView::Unknown, _) => clause(T::UNKNOWN, []),
    }
}

/// Stacks as the line names them: one its phrase, two or three a list, more a count of objects
/// ("17 objects"); `item` makes each of a list. None for none.
fn stacks(stacks: &[Stack], item: impl Fn(&Stack) -> Arg) -> Option<Arg> {
    match stacks {
        [] => None,
        [one] => Some(item(one)),
        [_, _] | [_, _, _] => Some(Arg::List(stacks.iter().map(item).collect())),
        _ => {
            let count: u32 = stacks.iter().map(|s| s.count).sum();
            Some(word("object").count(count).into())
        }
    }
}

/// What lies on `p` as look mode names it: "a dagger", "a dagger and 12 arrows", "17 objects";
/// none for nothing. Each says what it gives in numbers (`magic::numbers`), and goods for sale in a
/// shop their price: "a dagger (+0 hit, 1d4, range 5; for sale, 45 gold)".
fn pile(view: &PerceptionView<'_>, p: Pos) -> Option<Arg> {
    let content = view.content();
    let seen = matches!(view.cell(p), CellView::Visible(_));
    let item = |stack: &Stack| {
        let what = Arg::from(view.lore().phrase(stack));
        let numbers = Numbers::of(stack, content).words(content);
        // A trained eye (Appraise, Survival) tells food's freshness of what it sees.
        let fresh = (seen.then(|| view.judge(stack)).flatten())
            .map(|stage| clause(T::LOOKS, [("fresh", stage.word().into())]));
        let price = (view.price_tag(p, stack))
            .map(|g| clause(T::FOR_SALE, [("gold", Arg::Number(i64::from(g)))]));
        let tags = [numbers, fresh, price].into_iter().flatten().collect();
        match joined(T::TAGS, tags) {
            Some(tags) => clause(T::TAGGED, [("what", what), ("tags", tags)]),
            None => what,
        }
    };
    stacks(view.objects(p), item)
}

/// A creature the player sees (not themselves), as it reads before ", on" its ground: its name,
/// how it stands toward them, how hurt it looks and the effects that show on it, and what it
/// wears and wields.
fn creature(view: &PerceptionView<'_>, actor: &SeenActor) -> Arg {
    let content = view.content();
    let proper = proper_name(content, actor);
    // A named ally of the player's is theirs: "(your ally, unhurt)"; any other ally is said
    // as theirs: "Your wolf (unhurt)".
    let ally = (actor.ally && proper.is_some()).then(|| clause(T::ALLY, []));
    // Its type tells the player how it stands toward them (its faction).
    let hostile = match view.stance(actor) {
        _ if actor.ally => None,
        Stance::Hostile => Some(clause(T::HOSTILE, [])),
        Stance::Neutral => None,
    };
    // They see how hurt it is: in words, never in hit points.
    let health = Some(Arg::from(actor.health.word()));
    // The status effects that show on it: ", bleeding" (`status_seen:<id>`).
    let effects = (view.effects_of(actor.id))
        .filter_map(|s| content.seen_phrase(s))
        .map(Arg::from);
    // Stalker's eye: it has not noticed the player (never said without it).
    let unaware = actor.unaware.then(|| clause(T::UNAWARE, []));
    // A called beast the Root power holds past its time (`world/allies/root.rs`).
    let rooted = (view.allies().iter())
        .any(|a| a.id == actor.id && a.rooted)
        .then(|| clause(T::ROOTED, []));
    let state: Vec<Arg> = [ally, hostile, health]
        .into_iter()
        .flatten()
        .chain(effects)
        .chain([unaware, rooted].into_iter().flatten())
        .collect();
    let state = joined(T::LISTED, state).unwrap_or_else(none);
    // What lives in it shows: "writhing".
    let writhing = match content.creature(actor.creature).dies_into {
        Some(_) => clause(T::WRITHING, []),
        None => none(),
    };
    let moves = (moves(content, actor)).map_or_else(none, |m| clause(T::MOVES, [("moves", m)]));
    let [wielding, wearing, ready] = gear(view, actor.id);
    let after = |who: Arg, services: Arg| {
        [
            ("who", who),
            ("state", state.clone()),
            ("services", services),
            ("writhing", writhing.clone()),
            ("moves", moves.clone()),
            ("wielding", wielding.clone()),
            ("wearing", wearing.clone()),
            ("ready", ready.clone()),
        ]
    };
    match proper {
        // A unique character the player knows by name: "Sister Hild (unhurt), who
        // cures and mends for gold, on plank floor."; or a named monster by its type's
        // proper name: "Black Wystan (hostile, unhurt), ...".
        Some(proper) => clause(T::CREATURE, after(proper.into(), services(content, actor))),
        // The player's kept beast by its name: "Snel, your hound (unhurt), ...".
        None if actor.companion => {
            let name = (view.kept()).find(|(a, _)| a.id == actor.id).map_or_else(
                || clause(T::YOUR_COMPANION, []),
                // lang: typed a kept beast's name
                |(_, c)| Arg::text(c.name.clone()),
            );
            let who = made_of(content, actor, kind(content, actor)).owned_by(you());
            clause(
                T::COMPANION,
                [
                    ("name", name),
                    ("who", who.into()),
                    ("state", state),
                    ("writhing", writhing),
                    ("moves", moves),
                    ("wielding", wielding),
                    ("wearing", wearing),
                    ("ready", ready),
                ],
            )
        }
        // Its grade, which anyone sees: "A big kobold"; messages name its type alone.
        None => {
            let def = content.creature(actor.creature);
            let who = kind(content, actor);
            let who = match Content::grade_word(def, actor.grade) {
                Some(grade) => who.with(Modifier::Adjective(grade)),
                None => who,
            };
            let who = made_of(content, actor, who);
            let who = match actor.ally {
                true => who.owned_by(you()),
                false => who,
            };
            clause(T::CREATURE, after(who.into(), none()))
        }
    }
}

/// A seen creature as a question names it: a kept beast or a person by name, any other ally as
/// the player's ("your wolf"), anyone else by its type.
pub(super) fn called(view: &PerceptionView<'_>, actor: &SeenActor) -> Phrase {
    let content = view.content();
    if let Some((_, kept)) = view.kept().find(|(a, _)| a.id == actor.id) {
        return Phrase::literal(&kept.name);
    }
    match proper_name(content, actor) {
        Some(name) => name,
        None if actor.ally => kind(content, actor).owned_by(you()),
        None => kind(content, actor),
    }
}

/// The proper name a seen creature goes by, if any: a unique character's or a named monster's.
fn proper_name(content: &Content, actor: &SeenActor) -> Option<Phrase> {
    let name = &content.creature(actor.creature).name;
    match (actor.dialogue).and_then(|d| content.proper_name_phrase(d)) {
        Some(name) => Some(name),
        None => ascmearc_simulation::content::is_proper(name).then(|| kind(content, actor)),
    }
}

/// What a seen creature sells as a service, as it reads after its name: ", who cures and mends
/// for gold"; nothing if it sells none (campaign design §6.1).
fn services(content: &Content, actor: &SeenActor) -> Arg {
    let Some(dialogue) = actor.dialogue else {
        return none();
    };
    let mut verbs: Vec<UiText> = Vec::new();
    for service in &content.dialogue(dialogue).services {
        let verb = match service.does {
            ServiceKind::Cure => T::CURES,
            ServiceKind::Decurse => T::FREES_THE_CURSED,
            ServiceKind::Identify => T::IDENTIFIES,
            ServiceKind::Mend => T::MENDS,
            ServiceKind::TrainSkill => T::TEACHES,
        };
        if !verbs.contains(&verb) {
            verbs.push(verb);
        }
    }
    if verbs.is_empty() {
        return none();
    }
    let verbs = verbs.into_iter().map(|verb| clause(verb, [])).collect();
    clause(T::SERVICES, [("verbs", Arg::List(verbs))])
}

/// What a seen animated thing's body is made of, if it is one.
fn animated(content: &Content, actor: &SeenActor) -> Option<MaterialId> {
    // A household thing's body; a blade's weapon is told by the gear line instead.
    (actor.shape)
        .filter(|_| content.animated_body(actor.creature).is_some())
        .map(|shape| shape.material)
}

/// `who`, a seen creature's phrase, with what it is made of if it is an animated thing:
/// "animated candlestick of silver".
fn made_of(content: &Content, actor: &SeenActor, who: Phrase) -> Phrase {
    match animated(content, actor) {
        Some(material) => {
            let material = format!("material:{}", content.material(material).id);
            who.with(Modifier::Of(Word::id(material)))
        }
        None => who,
    }
}

/// How a seen animated thing moves, the data's word ("rocking"); none for any other creature.
fn moves(content: &Content, actor: &SeenActor) -> Option<Arg> {
    animated(content, actor)?;
    let body = content.animated_body(actor.creature)?;
    (body.spec.moves.as_ref()).map(|_| Arg::said(animated_moves(&body.spec.id)))
}

/// What a seen creature wields, wears, and has ready, as each reads after its name: ", wielding
/// a spear", ", wearing a leather jerkin", ", with a short bow and 20 arrows ready"; each none if
/// it has none. That is all the player sees of what it carries.
fn gear(view: &PerceptionView<'_>, actor: ActorId) -> [Arg; 3] {
    let content = view.content();
    let mut groups: [Vec<Stack>; 3] = Default::default();
    for g in view.gear(actor) {
        let group = match content.slot(g.slot).action {
            ActionKind::Wield => 0,
            ActionKind::Ready => 2,
            _ => 1,
        };
        groups[group].push(g.stack.clone());
    }
    let said = |text: UiText, group: &[Stack]| {
        stacks(group, |stack| view.lore().phrase(stack).into())
            .map_or_else(none, |what| clause(text, [("what", what)]))
    };
    [
        said(T::WIELDING, &groups[0]),
        said(T::WEARING, &groups[1]),
        said(T::READY, &groups[2]),
    ]
}

/// Draws the cursor at console cell `(x, y)`, showing what the player perceives there.
pub fn draw_cursor(console: &mut Console, x: i32, y: i32, view: &PerceptionView<'_>, p: Pos) {
    draw_cursor_on(console, (x, y), view, p, CURSOR_BG);
}

/// [`draw_cursor`] on background `bg` (targeting marks a target out of reach with its own).
pub fn draw_cursor_on(
    console: &mut Console,
    (x, y): (i32, i32),
    view: &PerceptionView<'_>,
    p: Pos,
    bg: Rgb,
) {
    let content = view.content();
    let top = view.objects(p).first();
    // A chest keeps its glyph over its known trap.
    let trap = view.trap(p).filter(|_| view.chest_at(p).is_none());
    let ch = match (view.cell(p), view.actor_at(p), top) {
        (CellView::Visible(_), Some(actor), _) => actor.glyph(content),
        _ if view.sound_at(p).is_some() => super::sounds::MARKER,
        (CellView::Visible(_) | CellView::Remembered(_), None, _) if trap.is_some() => {
            trap.map_or(' ', |t| content.trap(t).glyph)
        }
        (CellView::Visible(_) | CellView::Remembered(_), None, Some(top)) => {
            content.object(top.object).glyph
        }
        (CellView::Visible(t) | CellView::Remembered(t), _, _) => content.terrain(t).glyph,
        (CellView::Unknown, _, _) => ' ',
    };
    console.put(
        x,
        y,
        Cell {
            ch,
            fg: CURSOR_FG,
            bg,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::content::Content;
    use ascmearc_simulation::messages::english_arg;
    use ascmearc_simulation::{Action, Dir, World};
    use std::sync::Arc;

    fn world() -> World {
        let content = crate::test_support::CONTENT.clone();
        World::new(content, "showcase", None).expect("world")
    }

    /// Applies action text (`goto:74,15 move:S`) to `w`.
    fn run(w: &mut World, actions: &str) {
        for action in ascmearc_simulation::action::parse_actions(actions).expect("actions") {
            w.apply(&action);
        }
    }

    #[test]
    fn a_companion_is_seen_wearing_its_collar() {
        let content = crate::test_support::CONTENT.clone();
        let spec = "human,ranger".parse().expect("a character");
        let mut w = World::start_run(content, "showcase", None, Some(&spec), None, true)
            .expect("a ranger's run");
        // A bone amulet, the darkness chamber's (wished for, not fetched), with the hound
        // beside from the start, in the light of the lantern.
        run(&mut w, "wish:bone_amulet use_tool");
        // The amulet picked up, wherever the kit left room for it (a ranger's random scrolls).
        let amulet = (w.perception().inventory().iter())
            .position(|s| w.content().object(s.object).id == "bone_amulet")
            .expect("the amulet");
        let give = format!("give:{amulet}");
        for action in ascmearc_simulation::action::parse_actions(&give).expect("actions") {
            w.apply(&action);
        }
        let view = w.perception();
        let (ally, data) = view.companion().expect("a companion");
        assert_eq!(ally.wears.len(), 1, "it took the amulet");
        let seen = (view.actors().iter()).find(|a| a.id == ally.id);
        let at = seen.expect("the hound is in sight").pos;
        let line = describe(&view, at, false);
        assert!(
            line.starts_with(&format!("{}, your hound (unhurt), wearing a ", data.name)),
            "{line}"
        );
    }

    #[test]
    fn named_places_say_their_name_and_note() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "ascmearc", None).expect("the Ascmearc");
        let pass = w.player_pos();
        // The run starts under the early snow of the first winter (campaign.toml).
        assert_eq!(
            describe(&w.perception(), pass, true),
            "You, on snow-covered mountain pass, Beorggeat. The way you came, and the way out. Snow lies on it, but it can be crossed."
        );
        for _ in 0..3 {
            w.apply(&Action::Move(Dir::E));
        }
        let town = Pos::new(18, 28);
        assert_eq!(
            describe(&w.perception(), town, true),
            "A snow-covered town, leading to Cēaptūn."
        );
        assert_eq!(
            describe(&w.perception(), pass, true),
            "A snow-covered mountain pass, Beorggeat. The way you came, and the way out. Snow lies on it, but it can be crossed."
        );
    }

    #[test]
    fn a_gravestone_reads_its_inscription() {
        // Līctūn, Cēaptūn's churchyard: four cells down the south road.
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "ascmearc", None).expect("the Ascmearc");
        let walk = [(Dir::E, 6), (Dir::S, 4), (Dir::E, 1)];
        for (dir, n) in walk {
            for _ in 0..n {
                w.apply(&Action::Move(dir));
            }
        }
        w.apply(&Action::Descend);
        // The yard is its square of the walk, stamped centred in it.
        assert_eq!(
            w.perception().level_id(),
            ascmearc_simulation::content::SURFACE
        );
        let content = w.content();
        let square = (content.world_of("ascmearc")).and_then(|d| d.chunk_of("lictun"));
        let yard = content.level("lictun").expect("the yard");
        let size = (yard.terrain.width(), yard.terrain.height());
        let chunk = ascmearc_simulation::chunk::CHUNK;
        let at = ascmearc_simulation::content::centred((chunk, chunk), size);
        let o = square.expect("the yard's square").origin();
        // On the road outside the gate, where the yard's map starts a player.
        let gate = format!("goto:{},{} wait", o.x + at.x + 2, o.y + at.y + 13);
        for action in ascmearc_simulation::action::parse_actions(&gate).expect("actions") {
            w.apply(&action);
        }
        // One of the town's own, by the chapel (a fixed grave, `docs/dev/world.md`).
        let stone = Pos::new(o.x + at.x + 21, o.y + at.y + 19);
        let cut = ascmearc_simulation::messages::english_arg(
            w.content(),
            &w.ground_truth().0.graves()[&stone],
            "bare",
        );
        // November's snow lies on it as on the grass it stands on.
        assert_eq!(
            describe(&w.perception(), stone, true),
            format!("A snow-covered gravestone. {cut}")
        );
    }

    #[test]
    fn leavings_are_named_for_what_they_are() {
        // Webs, acid-pitted floor, and torn cloth (`content/leaving.rs`), never what left them.
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/leavings.toml",
            "name = \"Leavings\"\nambient = [255, 255, 255, 0]\nmap = '''\n#######\n#@wac.#\n\
             #######\n'''\n[legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"w\" = { terrain = \"web\" }\n\"a\" = { terrain = \"acid_pit\" }\n\
             \"c\" = { terrain = \"floor\", objects = [\"torn_cloth\"] }\n",
        );
        files.insert(
            "scenarios/leavings.toml",
            "name = \"Leavings\"\nstart_level = \"leavings\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let w = World::new(content, "leavings", None).expect("world");
        let view = w.perception();
        let at = |x| describe(&view, Pos::new(x, 1), false);
        assert!(at(2).starts_with("Webs."), "{}", at(2));
        // A mass noun takes no article (as open air).
        assert!(at(3).starts_with("Acid-pitted floor."), "{}", at(3));
        assert!(at(4).contains("scrap of torn cloth"), "{}", at(4));
    }

    #[test]
    fn an_altar_says_its_kind_or_its_church_and_a_spent_one_what_it_is() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "shrine", None).expect("the shrine");
        // A church's altar, south of the hall: its kind's name, its church's words.
        let walk = "open:S move:S";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            w.apply(&action);
        }
        assert_eq!(
            describe(&w.perception(), Pos::new(13, 10), true),
            "A hallowed altar. It is the Hearth's: a kettle hangs over a small fire beside it."
        );
        let mut w = World::new(w.content().clone(), "shrine", None).expect("the shrine");
        let walk = "move:N open:N move:N*3";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            w.apply(&action);
        }
        let altar = Pos::new(13, 3);
        assert_eq!(
            describe(&w.perception(), altar, true),
            "An old altar in an altar room. An altar of worn stone. Its carvings have been rubbed smooth by \
             hands or by time, and whatever god it served has no name left. Something here still \
             listens."
        );
        for _ in 0..8 {
            w.apply(&Action::Pray);
        }
        // Spent, it sheds no light: the lantern shows it.
        w.apply(&Action::UseTool);
        assert_eq!(
            describe(&w.perception(), altar, true),
            "A spent altar in an altar room. An altar of worn stone, cold and dark. Whatever listened here has \
             stopped.",
            "eight prayers at one altar spend it, but for one chance in 256"
        );
    }

    /// A chest goes by its band, with the band's description; open, it is the pile's ground.
    #[test]
    fn a_chest_goes_by_its_band() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/look_chests.toml",
            "name = \"Chests\"\nambient = [255, 255, 255, 0]\nitem_level = 9\nmap = '''\n\
             #####\n#C.K#\n#@..#\n#####\n'''\n[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"C\" = { terrain = \"chest\", chest = \"coffer\", objects = [\"dagger\"] }\n\
             \"K\" = { terrain = \"chest\", locked = true, trap = \"arrow\", known = true }\n",
        );
        files.insert(
            "scenarios/look_chests.toml",
            "name = \"C\"\nstart_level = \"look_chests\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::new(content, "look_chests", None).expect("world");
        let (coffer, banded) = (Pos::new(1, 1), Pos::new(3, 1));
        assert_eq!(
            describe(&w.perception(), coffer, true),
            "A coffer. A small wooden box with an iron hasp."
        );
        assert_eq!(
            describe(&w.perception(), banded, true),
            "A banded chest, trapped: an arrow trap. A heavy chest banded with black iron, its \
             lid studded with nails.",
            "the level's own: 9; a known trap after the name; whether it is locked is not shown"
        );
        w.apply(&Action::Open(Dir::N));
        assert_eq!(
            describe(&w.perception(), coffer, true),
            "A dagger (+0 hit, 1d4, range 5), on open coffer. A small wooden box with an iron hasp."
        );
    }

    /// A disguised mimic is a coffer in look mode, word for word; found out, it is the creature.
    /// What a wizard's Knowledge tells, in the stats layer's words; nothing of a creature above
    /// it, nor of what the player cannot see as a creature (a disguised mimic). The core tests
    /// hold the level's edge (`knowledge_tests.rs`).
    #[test]
    fn knowledge_says_what_a_creature_resists_in_words() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/look_lore.toml",
            "name = \"Lore\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             #######\n#s.M.d#\n#@.C..#\n#######\n'''\n[legend]\n\".\" = \"floor\"\n\
             \"#\" = \"wall\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"s\" = { terrain = \"floor\", creature = \"skeleton\" }\n\
             \"d\" = { terrain = \"floor\", creature = \"rotting_drake\" }\n\
             \"M\" = { terrain = \"floor\", chest = 1, mimic = true }\n\
             \"C\" = { terrain = \"chest\", chest = 1 }\n",
        );
        files.insert(
            "scenarios/look_lore.toml",
            "name = \"L\"\nstart_level = \"look_lore\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let spec = "human,wizard".parse().expect("a character");
        let w = World::start_run(content, "look_lore", None, Some(&spec), None, true)
            .expect("a wizard's run");
        let view = w.perception();
        assert_eq!(
            known(&view, Pos::new(1, 1)).as_deref(),
            Some(
                "You know the skeleton is immune to poison, resistant to piercing, and vulnerable \
                 to bludgeoning, and absorbs necrotic harm."
            )
        );
        assert_eq!(known(&view, Pos::new(5, 1)), None, "above their Knowledge");
        assert_eq!(
            known(&view, Pos::new(3, 1)),
            None,
            "a chest, as they see it"
        );
        assert_eq!(known(&view, w.player_pos()), None);
        assert_eq!(known(&view, Pos::new(2, 1)), None, "nobody there");
    }

    #[test]
    fn a_disguised_mimic_looks_like_a_chest() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/look_mimic.toml",
            "name = \"Mimic\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
             #####\n#M.C#\n#@..#\n#####\n'''\n[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"M\" = { terrain = \"floor\", chest = 1, mimic = true }\n\
             \"C\" = { terrain = \"chest\", chest = 1 }\n",
        );
        files.insert(
            "scenarios/look_mimic.toml",
            "name = \"M\"\nstart_level = \"look_mimic\"\nhp = 1000\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::new(content, "look_mimic", None).expect("world");
        let (mimic, coffer) = (Pos::new(1, 1), Pos::new(3, 1));
        assert_eq!(
            describe(&w.perception(), mimic, true),
            "A coffer. A small wooden box with an iron hasp."
        );
        assert_eq!(
            describe(&w.perception(), mimic, true),
            describe(&w.perception(), coffer, true)
        );
        // Touched, it is found out: a creature.
        w.apply(&Action::Move(Dir::N));
        let seen = describe(&w.perception(), mimic, true);
        assert!(seen.starts_with("A mimicling (hostile"), "{seen}");
    }

    #[test]
    fn people_are_named_with_the_services_they_sell() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "ceaptun", None).expect("Cēaptūn");
        // Inside the Mynster, beside Sister Hild (put there).
        run(&mut w, "goto:26,24");
        assert_eq!(
            describe(&w.perception(), Pos::new(27, 25), true),
            "Sister Hild (unhurt), who cures, mends, and frees the cursed for gold, on plank floor in a \
             sanctuary."
        );
    }

    /// Every terrain, the seasons' own too, so that a plural or a mass name without its `noun`
    /// shows in the diff.
    #[test]
    fn every_terrain_is_named_with_its_article() {
        let w = world();
        let (view, me) = (w.perception(), w.player_pos());
        let said: Vec<String> = ((0..).map(TerrainId).zip(view.content().terrain_defs()))
            .map(|(t, def)| {
                let ground = ground(&view, me, t, false, true, none());
                let line = Msg::new(MessageId::new(T::SEEN_GROUND.id)).role("ground", ground);
                format!("{}: {}", def.id, ui_msg_in(view.content(), line))
            })
            .collect();
        insta::assert_snapshot!(said.join("\n"));
    }

    #[test]
    fn a_zone_says_what_lies_on_the_ground() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "showcase", None).expect("the hub");
        let me = w.player_pos();
        let spot = ascmearc_simulation::geom::Pos::new(me.x + 1, me.y);
        let words: Vec<(ZoneKind, String)> = (ZoneKind::ALL.iter())
            .map(|&kind| {
                let lay = format!("zone:{}@{},{},0", kind.id(), spot.x, spot.y);
                w.apply(&lay.parse().expect("parses"));
                (kind, describe(&w.perception(), spot, true))
            })
            .collect();
        insta::assert_debug_snapshot!(words);
    }

    #[test]
    fn the_player_is_described_on_their_ground() {
        let w = world();
        let me = w.player_pos();
        assert_eq!(describe(&w.perception(), me, true), "You, on stone floor.");
    }

    /// In another body (a form) the player is still "you".
    #[test]
    fn look_at_self_in_form_says_you() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "data/status/990-bear_form.toml",
            "[[status]]\nid = \"bear_form\"\nname = \"Bear-shaped\"\nmax = 1\neases = 60\n\
             form = \"bear\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::new(content, "showcase", None).expect("world");
        run(&mut w, "afflict:bear_form");
        let me = w.player_pos();
        assert_eq!(describe(&w.perception(), me, true), "You, on stone floor.");
    }

    #[test]
    fn a_wall_is_named() {
        let w = world();
        let wall = Pos::new(0, w.player_pos().y);
        assert_eq!(describe(&w.perception(), wall, true), "A stone wall.");
    }

    #[test]
    fn a_closed_door_is_named() {
        let w = world();
        let me = w.player_pos();
        let door = Pos::new(me.x, me.y - 4);
        assert_eq!(describe(&w.perception(), door, true), "A closed door.");
    }

    #[test]
    fn a_cell_never_seen_is_unknown() {
        let w = world();
        assert_eq!(
            describe(&w.perception(), Pos::new(70, 3), true),
            "You don't know what is there."
        );
    }

    /// The near face of smoke, over ground never seen and over the start room's floor, seen
    /// before: a kobold in it is not named.
    #[test]
    fn smoke_that_hides_a_cell_is_named() {
        let mut w = world();
        let me = w.player_pos();
        // Under the closed door (put there), opened on smoke.
        let (x, y) = (me.x, me.y - 5);
        run(
            &mut w,
            &format!("goto:{x},{} summon:kobold@{x},{y}", me.y - 3),
        );
        run(
            &mut w,
            &format!("zone:smoke@{x},{y},0 zone:smoke@{x},{},0 open:N", me.y + 1),
        );
        let view = w.perception();
        let [unknown, known] = [y, me.y + 1].map(|y| Pos::new(x, y));
        assert!(view.smoke_face(unknown) && view.smoke_face(known));
        assert_eq!(
            [unknown, known].map(|p| describe(&view, p, true)),
            [
                "Thick smoke hangs here, hiding whatever lies behind it.",
                "You remember a stone floor here, in thick smoke."
            ]
        );
    }

    /// Out of the start room, behind its closed door (put there): its floor is remembered,
    /// not seen.
    #[test]
    fn a_cell_out_of_sight_is_remembered() {
        let mut w = world();
        let me = w.player_pos();
        run(&mut w, "goto:15,10");
        let text = describe(&w.perception(), me, true);
        assert!(text.starts_with("You remember"), "{text}");
    }

    /// In the stairs nook (put there), which is a sanctuary: the player knows it once in
    /// it.
    fn in_the_nook() -> World {
        let mut w = world();
        run(&mut w, "goto:74,15");
        w
    }

    #[test]
    fn stairs_name_where_they_lead() {
        let w = in_the_nook();
        let view = w.perception();
        let (level, _) = w.ground_truth();
        let down = (0..level.height())
            .flat_map(|y| (0..level.width()).map(move |x| Pos::new(x, y)))
            .find(|&p| {
                let to = view.leads_to(p);
                to.is_some_and(|to| english_arg(view.content(), &to, "bare") == "The Vast Caverns")
            })
            .expect("the staircase to the vast level is in view");
        assert_eq!(
            describe(&view, down, true),
            "A staircase down, leading to the Vast Caverns, in a sanctuary."
        );
    }

    #[test]
    fn the_player_in_a_known_room_is_described_in_it() {
        let w = in_the_nook();
        let here = describe(&w.perception(), w.player_pos(), true);
        assert_eq!(here, "You, on stone floor in a sanctuary.");
    }

    #[test]
    fn walls_name_no_room() {
        let w = in_the_nook();
        let wall = Pos::new(79, 15);
        assert_eq!(describe(&w.perception(), wall, true), "A stone wall.");
    }

    /// Out of it again, behind its closed door: the nook is remembered as a sanctuary.
    #[test]
    fn a_known_room_is_remembered_by_its_name() {
        let mut w = in_the_nook();
        run(&mut w, "goto:74,10");
        let floor = Pos::new(76, 18);
        let text = describe(&w.perception(), floor, true);
        assert_eq!(text, "You remember a stone floor here, in a sanctuary.");
    }

    /// At the stairs nook's door, opened (put there): the nook is seen, but not entered.
    fn at_the_nook_door() -> World {
        let mut w = world();
        run(&mut w, "goto:74,10 open:S");
        w
    }

    /// A cell inside the nook, seen from its door.
    const INSIDE: Pos = Pos::new(74, 13);

    #[test]
    fn a_special_room_seen_but_not_entered_is_not_named() {
        let w = at_the_nook_door();
        let view = w.perception();
        assert!(view.is_visible(INSIDE));
        assert_eq!(describe(&view, INSIDE, true), "A stone floor.");
    }

    /// Two steps in: entering it is the subject.
    #[test]
    fn a_special_room_once_entered_is_named() {
        let mut w = at_the_nook_door();
        run(&mut w, "move:S*2");
        assert_eq!(
            describe(&w.perception(), INSIDE, true),
            "A stone floor in a sanctuary."
        );
    }

    #[test]
    fn heard_sounds_are_described_where_they_were_heard() {
        let mut w = world();
        // At the patrol gallery's closed door (put there): the kobold on its round is
        // heard behind it; waiting for its round to come by is the subject.
        run(&mut w, "goto:43,10");
        while w.perception().sounds().is_empty() && w.turn() < 200 {
            w.apply(&Action::Wait);
        }
        let view = w.perception();
        let sound = view.sounds().first().expect("footsteps behind the door");
        let text = describe(&view, sound.pos, true);
        assert!(
            text == "You hear footsteps here." || text == "You faintly hear footsteps here.",
            "{text}"
        );
    }

    #[test]
    fn objects_are_named_where_they_lie_and_where_they_are_remembered() {
        let mut w = world();
        let gold = Pos::new(10, 14);
        let pile = Pos::new(5, 17);
        assert_eq!(
            describe(&w.perception(), gold, true),
            "12 gold coins, on stone floor."
        );
        assert_eq!(
            describe(&w.perception(), pile, true),
            "A leather jerkin (Dv +1, Pv 1), a dagger (+0 hit, 1d4, range 5), and 2 wax candles, \
             on stone floor."
        );
        w.apply(&Action::Move(Dir::SW));
        w.apply(&Action::Move(Dir::SW));
        assert_eq!(
            describe(&w.perception(), pile, true),
            "You, on stone floor; here: a leather jerkin (Dv +1, Pv 1), a dagger (+0 hit, 1d4, \
             range 5), and 2 wax candles."
        );
        // Out of the room, the gold is remembered.
        for dir in [Dir::NE, Dir::NE, Dir::N, Dir::N, Dir::N] {
            w.apply(&Action::Move(dir));
        }
        w.apply(&Action::Open(Dir::N));
        for _ in 0..3 {
            w.apply(&Action::Move(Dir::N));
        }
        w.apply(&Action::Move(Dir::E));
        for _ in 0..8 {
            w.apply(&Action::Move(Dir::E));
        }
        let text = describe(&w.perception(), gold, true);
        assert_eq!(text, "You remember 12 gold coins here, on stone floor.");
        let mut console = Console::default();
        console.resize(3, 1);
        draw_cursor(&mut console, 1, 0, &w.perception(), gold);
        assert_eq!(console.get(1, 0).map(|c| c.ch), Some('$'));
    }

    #[test]
    fn hostile_creatures_are_marked_as_such() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        w.apply(&Action::Wait);
        let view = w.perception();
        let content = view.content();
        let described: Vec<(String, String)> = view
            .actors()
            .iter()
            .filter(|a| a.pos != view.viewer())
            .map(|a| {
                let id = content.creature(a.creature).id.clone();
                (id, describe(&view, a.pos, true))
            })
            .collect();
        let of = |id: &str| described.iter().find(|(c, _)| c == id).map(|(_, d)| d);
        let rat = of("rat").expect("a giant rat in view");
        assert!(
            rat.starts_with("A giant rat (hostile, unhurt), on "),
            "{rat}"
        );
        let bat = of("bat").expect("a cave bat in view");
        // Its grade word, if it has a grade, comes first.
        assert!(
            ["A cave bat", "A big cave bat", "A small cave bat"]
                .iter()
                .any(|start| bat.starts_with(&format!("{start} (unhurt), on "))),
            "{bat}"
        );
    }

    /// The arena after a turn, its creatures in view (the player's own cell left out), each with
    /// its grade's word if it has one.
    fn arena_creatures() -> (World, Vec<(Pos, Option<String>)>) {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        w.apply(&Action::Wait);
        let view = w.perception();
        let content = view.content();
        let seen = (view.actors().iter())
            .filter(|a| a.pos != view.viewer())
            .map(|a| {
                let def = content.creature(a.creature);
                let word = ascmearc_simulation::grade::word(def, a.grade).map(str::to_string);
                (a.pos, word)
            })
            .collect();
        (w, seen)
    }

    /// The name before the parenthesis of `text`'s creature: `kobold`, `greater kobold`.
    fn named(w: &World, p: Pos) -> (String, String) {
        let view = w.perception();
        let actor = view.actor_at(p).expect("a creature");
        let name = view.content().creature(actor.creature).name.clone();
        (describe(&view, p, true), name)
    }

    /// The arena's fixed draws give one of the creatures in view a grade: that one is named
    /// with its word (one creature, not "some of those in view").
    #[test]
    fn a_greater_or_lesser_creature_is_named_with_its_grade() {
        let (w, seen) = arena_creatures();
        let (at, word) = (seen.iter())
            .find_map(|(p, word)| word.clone().map(|w| (*p, w)))
            .expect("a graded creature in view at the arena's seed");
        let (text, name) = named(&w, at);
        assert!(text.contains(&format!("{word} {name} (")), "{text}");
    }

    #[test]
    fn a_creature_with_no_grade_is_named_plainly() {
        let (w, seen) = arena_creatures();
        let at = (seen.iter())
            .find_map(|(p, word)| word.is_none().then_some(*p))
            .expect("an ungraded creature in view at the arena's seed");
        let (text, name) = named(&w, at);
        assert!(text.contains(&format!(" {name} (")), "{text}");
    }

    /// A kobold placed with `status` beside the player, in a lit cell of its own (placed
    /// so, no brawl waited out).
    fn kobold_with(status: &str) -> World {
        let cell = r##"
name = "Cell"
ambient = [255, 255, 255, 0]
map = '''
#####
#@k.#
#####
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold", status = [STATUS] }
"##
        .replace("STATUS", status);
        let mut files = ascmearc_assets::files();
        files.insert("levels/cell.toml", &cell);
        files.insert(
            "scenarios/cell.toml",
            "name = \"Cell\"\nstart_level = \"cell\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        World::new(content, "cell", None).expect("cell")
    }

    /// A kobold asleep (so it stays beside the player) and bleeding, once its bleeding has
    /// ticked (every 40 seconds, a hit point: the time passing is what hurts it).
    fn bled_kobold() -> World {
        let mut w = kobold_with("\"asleep\", \"bleeding\"");
        let tick = w.time() + ascmearc_simulation::time::Duration::seconds(40);
        while w.time() < tick {
            w.apply(&Action::Wait);
        }
        w
    }

    /// The health word, then what shows of its statuses.
    #[test]
    fn creatures_look_as_hurt_as_they_are_in_words() {
        let w = bled_kobold();
        let view = w.perception();
        let kobold = Pos::new(2, 1);
        let health = view.actor_at(kobold).expect("the kobold").health;
        assert_ne!(health, ascmearc_simulation::combat::Health::Unhurt);
        let text = describe(&view, kobold, true);
        let word = crate::ui::text::word(health.word(), "bare");
        let named = [format!(", {word})"), format!(", {word}, ")];
        assert!(named.iter().any(|n| text.contains(n)), "{text}");
    }

    /// Never a number of hit points.
    #[test]
    fn a_hurt_creature_shows_no_number() {
        let w = bled_kobold();
        let view = w.perception();
        let health = view.actor_at(Pos::new(2, 1)).expect("the kobold").health;
        assert_ne!(
            health,
            ascmearc_simulation::combat::Health::Unhurt,
            "the premise"
        );
        let text = describe(&view, Pos::new(2, 1), true);
        assert!(!text.chars().any(|c| c.is_ascii_digit()), "{text}");
    }

    /// The other side: a kobold placed with no bleeding, and no time passed, looks unhurt.
    #[test]
    fn an_unhurt_creature_looks_unhurt() {
        let w = kobold_with("\"asleep\"");
        let text = describe(&w.perception(), Pos::new(2, 1), true);
        assert!(text.contains("unhurt"), "{text}");
    }

    #[test]
    fn a_creature_not_bleeding_does_not_look_it() {
        let w = kobold_with("\"asleep\"");
        let text = describe(&w.perception(), Pos::new(2, 1), true);
        assert!(!text.contains("bleeding"), "{text}");
    }

    #[test]
    fn a_bleeding_creature_looks_it() {
        let w = kobold_with("\"bleeding\"");
        let text = describe(&w.perception(), Pos::new(2, 1), true);
        assert!(text.contains(", bleeding)"), "{text}");
    }

    /// The arena with blood put on a cell of its torchlit floor in the player's view, at `30,12`
    /// (no brawl waited out for a blow to spill it).
    fn blood_beside() -> (World, Pos) {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        for action in ascmearc_simulation::action::parse_actions("blood:30,12").expect("actions") {
            w.apply(&action);
        }
        (w, Pos::new(30, 12))
    }

    #[test]
    fn blood_is_named_before_the_terrain() {
        let (w, stained) = blood_beside();
        let view = w.perception();
        let word = view.blood(stained).expect("the blood in view").word(false);
        assert_eq!(
            describe(&view, stained, true),
            format!("A {word} stone floor.")
        );
    }

    /// The other side: with blood not shown (blood off in the effects settings), the floor is plain.
    #[test]
    fn hidden_blood_is_not_named() {
        let (w, stained) = blood_beside();
        let view = w.perception();
        assert!(view.blood(stained).is_some(), "the premise: blood in view");
        assert_eq!(describe(&view, stained, false), "A stone floor.");
    }

    #[test]
    fn creatures_are_seen_with_what_they_wield_and_wear() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("arena");
        // The war band comes into the torchlight of the fire pit, all of it still standing.
        for _ in 0..8 {
            w.apply(&Action::Wait);
        }
        let view = w.perception();
        let content = view.content();
        let described: Vec<(String, String)> = (view.actors().iter())
            .map(|a| {
                let id = content.creature(a.creature).id.clone();
                (id, describe(&view, a.pos, true))
            })
            .collect();
        let of = |id: &str| {
            (described
                .iter()
                .find(|(c, _)| c == id)
                .map(|(_, d)| d.as_str()))
            .unwrap_or_else(|| panic!("a {id} in view: {described:#?}"))
        };
        // How hurt each looks comes before what it wields: "(hostile, wounded), wielding...".
        let kobold = of("kobold");
        assert!(
            kobold.starts_with("A kobold (hostile, ")
                && kobold.contains("), wielding a spear, on "),
            "{kobold}"
        );
        let archer = of("kobold+archer");
        assert!(
            [
                "A kobold archer",
                "A big kobold archer",
                "A small kobold archer"
            ]
            .iter()
            .any(|start| archer.starts_with(&format!("{start} (hostile, ")))
                && archer.contains("), with a short bow and ")
                && archer.contains(" arrows ready, on "),
            "{archer}"
        );
        let shaman = of("kobold+shaman");
        assert!(
            shaman.starts_with("A kobold shaman (hostile, ")
                && shaman.contains("), wearing a bone amulet, on "),
            "{shaman}"
        );
        // Nothing else of what they carry; and nothing of what the rats do not have.
        let rat = of("rat");
        assert!(rat.starts_with("A giant rat (hostile, ") && !rat.contains("wield"));
    }

    /// The trap hall.
    fn trap_hall() -> World {
        let content = crate::test_support::CONTENT.clone();
        World::new(content, "traps", None).expect("the trap hall")
    }

    /// A hidden trap (the fireball in the crossing) is just floor.
    #[test]
    fn a_hidden_trap_is_just_floor() {
        let w = trap_hall();
        assert_eq!(
            describe(&w.perception(), Pos::new(27, 11), true),
            "A stone floor."
        );
    }

    /// Below the proving row's arrow trap (put there).
    #[test]
    fn a_known_trap_is_named_on_its_ground() {
        let mut w = trap_hall();
        run(&mut w, "goto:16,3");
        assert_eq!(
            describe(&w.perception(), Pos::new(16, 2), true),
            "An arrow trap, on stone floor."
        );
    }

    /// On the trap with the player (put there): part of the ground they stand on.
    #[test]
    fn a_known_trap_underfoot_is_part_of_the_ground() {
        let mut w = trap_hall();
        run(&mut w, "goto:16,2");
        let view = w.perception();
        let here = view.viewer();
        assert!(describe(&view, here, true).starts_with("You, on an arrow trap on stone floor"));
    }

    #[test]
    fn animated_things_are_seen_by_what_they_are_made_of() {
        let hall = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#######
#.c@r.#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"c" = { terrain = "floor", creature = "animated_candlestick", animated = { material = "silver" } }
"r" = { terrain = "floor", creature = "animated_rug" }
"##;
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let w = World::new(content, "hall", None).expect("hall");
        let view = w.perception();
        assert_eq!(
            describe(&view, Pos::new(2, 1), true),
            "An animated candlestick of silver (hostile, unhurt), rocking, on stone floor."
        );
        assert_eq!(
            describe(&view, Pos::new(4, 1), true),
            "An animated rug of wool (hostile, unhurt), rippling, on stone floor."
        );
    }

    #[test]
    fn a_shopkeeper_looks_like_no_easy_mark() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/hall.toml",
            "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n#####\n#@s.#\n#####\n'''\n\
             [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"s\" = { terrain = \"floor\", creature = \"shopkeeper\" }\n",
        );
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let w = World::new(content, "hall", None).expect("hall");
        assert_eq!(
            describe(&w.perception(), Pos::new(2, 1), true),
            "A shopkeeper (unhurt), wielding a spear and a small shield, wearing an iron helm and \
             a chain mail shirt, on stone floor. The shopkeeper watches your hands with the calm \
             of someone who has buried thieves."
        );
    }

    #[test]
    fn what_lives_in_a_wormhost_shows_writhing() {
        let hall = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#######
#.w@h.#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"w" = { terrain = "floor", creature = "wormhost" }
"h" = { terrain = "floor", creature = "charnel_heap" }
"##;
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let w = World::new(content, "hall", None).expect("hall");
        let view = w.perception();
        // Either may be graded ("A withered charnel heap"): the grade word is not the point.
        let host = describe(&view, Pos::new(2, 1), true);
        assert!(
            host.ends_with("wormhost (hostile, unhurt), writhing, on stone floor."),
            "{host}"
        );
        let heap = describe(&view, Pos::new(4, 1), true);
        assert!(
            heap.ends_with("charnel heap (hostile, unhurt), on stone floor."),
            "{heap}"
        );
    }

    /// A hall beside a greater treasure room's breach, at `3,1`, the player a step from it.
    /// Finding a breach is made certain (its difficulty, the secret doors', at 0, which
    /// every check makes), so one turn of searching finds it.
    fn beside_a_breach() -> World {
        let hall = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#########
#@.#....#
#..#....#
#########
'''
[[room]]
effect = "great_treasury"
area = [3, 0, 8, 3]
breach = [3, 1]
[legend]
"@" = { terrain = "floor", spawn = "player" }
"##;
        let search = include_str!("../../../../assets/data/rules/search.toml");
        let certain = search.replacen("secret_door = 14", "secret_door = 0", 1);
        assert_ne!(certain, search, "a breach is found as a secret door");
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        files.insert("data/rules/search.toml", &certain);
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::new(content, "hall", None).expect("hall");
        w.apply(&Action::Move(Dir::E));
        w
    }

    const BREACH: Pos = Pos::new(3, 1);

    #[test]
    fn a_breach_not_yet_found_is_a_wall() {
        let w = beside_a_breach();
        assert_eq!(describe(&w.perception(), BREACH, true), "A stone wall.");
    }

    #[test]
    fn a_wall_found_to_sound_hollow_says_so() {
        let mut w = beside_a_breach();
        run(&mut w, "search:1");
        assert_eq!(
            describe(&w.perception(), BREACH, true),
            "A hollow stone wall."
        );
    }

    #[test]
    fn a_composite_is_seen_by_its_gear() {
        let hall = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#######
#.a@p.#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"a" = { terrain = "floor", creature = "animated_armour_12" }
"p" = { terrain = "floor", creature = "animated_panoply_70" }
"##;
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let spec = "dwarf,warrior".parse::<ascmearc_simulation::character::CharacterSpec>();
        let mut said = Vec::new();
        let talents = ["sworn_foe:kobold", "healthy", "lean"]
            .map(String::from)
            .to_vec();
        let spec = spec.expect("a character").with_talents(talents);
        let w = World::start_run(content.clone(), "hall", Some(1), Some(&spec), None, true)
            .expect("hall");
        let view = w.perception();
        // The gear line names what it wears and wields, unidentified.
        said.extend([Pos::new(2, 1), Pos::new(4, 1)].map(|p| describe(&view, p, true)));
        insta::assert_snapshot!(said.join("\n"));
    }

    #[test]
    fn an_ally_is_yours() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "showcase", None).expect("showcase");
        for action in ascmearc_simulation::action::parse_actions("ally:dire_warg").expect("actions")
        {
            w.apply(&action);
        }
        let view = w.perception();
        let ally = (view.actors().iter())
            .find(|a| a.ally)
            .expect("the warg beside the player");
        assert_eq!(
            describe(&view, ally.pos, true),
            "Your dire warg (unhurt), on stone floor."
        );
    }

    #[test]
    fn a_call_wyrtruma_holds_past_its_time_is_rooted() {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "quarry", None).expect("the quarry");
        // To the staff, wielded, and a wolf called for a minute that stays by the player.
        let walk = "move:SW*3 move:W*2 pickup equip:main_hand:d ally:wolf:1:1m wait*30";
        for action in ascmearc_simulation::action::parse_actions(walk).expect("actions") {
            w.apply(&action);
        }
        let view = w.perception();
        let wolf = (view.actors().iter())
            .find(|a| a.ally)
            .expect("the wolf beside the player");
        assert!(
            describe(&view, wolf.pos, true).starts_with("Your wolf (unhurt, rooted), on "),
            "{}",
            describe(&view, wolf.pos, true)
        );
    }

    #[test]
    fn stalkers_eye_tells_a_creature_unaware_of_you() {
        // A dark hall: the dwarf sees the deer by darkvision; the deer's eyes miss them.
        let hall = r##"
name = "Hall"
ambient = [0, 0, 0, 0]
map = '''
#######
#@..d.#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"d" = { terrain = "floor", creature = "deer" }
"##;
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let spec = "dwarf,ranger"
            .parse::<ascmearc_simulation::character::CharacterSpec>()
            .expect("a character")
            .with_talents(
                ["sworn_foe:kobold", "healthy", "lean"]
                    .map(String::from)
                    .to_vec(),
            );
        // A ranger gains the talent at level 2. A run whose deer is big (its grade is the
        // run's, `rng.rs` "Actor keys"), so the grade word shows before the talent's.
        let start = |seed: u64, actions: &str| {
            let mut w =
                World::start_run(content.clone(), "hall", Some(seed), Some(&spec), None, true)
                    .expect("starts");
            for action in ascmearc_simulation::action::parse_actions(actions).expect("actions") {
                w.apply(&action);
            }
            describe(&w.perception(), Pos::new(4, 1), true)
        };
        let seed = (1..200u64)
            .find(|&seed| start(seed, "").starts_with("A big deer"))
            .expect("a big deer");
        let said: Vec<String> = ["", "xp:691 levelup:auto*2"]
            .into_iter()
            .map(|actions| start(seed, actions))
            .collect();
        assert_eq!(said[0], "A big deer (unhurt), on stone floor.");
        assert_eq!(
            said[1],
            "A big deer (unhurt, unaware of you), on stone floor."
        );
    }

    #[test]
    fn a_blade_is_seen_by_the_weapon_it_wields() {
        let hall = r##"
name = "Hall"
ambient = [255, 255, 255, 0]
map = '''
#######
#.b@c.#
#######
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"b" = { terrain = "floor", creature = "animated_blade_8" }
"c" = { terrain = "floor", creature = "animated_blade_19" }
"##;
        let mut files = ascmearc_assets::files();
        files.insert("levels/hall.toml", hall);
        files.insert(
            "scenarios/hall.toml",
            "name = \"Hall\"\nstart_level = \"hall\"\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let w = World::new(content, "hall", None).expect("hall");
        let view = w.perception();
        // No material word: the gear line names the weapon as anyone's, unidentified.
        let said = [Pos::new(2, 1), Pos::new(4, 1)].map(|p| describe(&view, p, true));
        insta::assert_snapshot!(said.join("\n"));
    }
}
