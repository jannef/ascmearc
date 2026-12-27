//! No line names a creature the player does not perceive (`phrase.rs`): each kind of line that
//! tells of one is told of an ogre in view by its name, and of the same ogre unseen, which has
//! moved since the player last looked, by "something" or not at all, in English and Finnish.

use crate::action::Event;
use crate::geom::Pos;
use crate::lang::written_key;
use crate::messages::render_in;
use crate::test_support::{afflict, builtin, first_of, known, scene, status, ungrade};
use crate::world::combat::fight::Harm;
use crate::world::*;

/// Where the ogre stood when the player last looked, and where it stands now.
const WAS: Pos = Pos::new(5, 2);
const IS: Pos = Pos::new(6, 2);

/// A kind of line: what makes it, and what is told in English and Finnish of one unseen, if
/// anything.
struct Line {
    kind: &'static str,
    tell: fn(&mut World, ActorId, &mut Vec<Event>),
    unseen: Option<[&'static str; 2]>,
}

const LINES: [Line; 10] = [
    Line {
        kind: "its wounds close",
        tell: |w, id, _| w.say_wounds_close(id, Some(-1000)),
        unseen: None,
    },
    Line {
        kind: "an anchor holds it",
        tell: |w, id, _| {
            afflict(w, id, "anchored", 1);
            assert!(w.held_by_anchor(&[id]));
        },
        unseen: None,
    },
    Line {
        kind: "it takes a threat",
        tell: |w, id, events| {
            let (player, fear) = (w.state.player, status(w, "frightened"));
            w.cow(player, id, 10, (fear, 1), events);
        },
        unseen: None,
    },
    Line {
        kind: "it wakes",
        tell: |w, id, _| {
            afflict(w, id, "asleep", 1);
            w.wake(id);
        },
        unseen: None,
    },
    Line {
        kind: "magic stops its bleeding",
        tell: |w, id, events| {
            afflict(w, id, "bleeding", 1);
            w.cure_by_magic(id, events);
        },
        unseen: None,
    },
    Line {
        kind: "it is driven back",
        tell: |_, actor, events| events.push(Event::Driven { actor, from: WAS }),
        unseen: None,
    },
    Line {
        kind: "it falls through the ice",
        tell: |_, actor, events| events.push(Event::FellThroughIce { actor, at: WAS }),
        unseen: None,
    },
    Line {
        kind: "it uses an ability",
        tell: |_, by, events| {
            let ability = crate::ability::Ability::Vigour;
            events.push(Event::Used {
                by,
                at: WAS,
                ability,
            });
        },
        unseen: None,
    },
    Line {
        kind: "it dies",
        tell: |w, id, events| assert!(w.hurt(id, 1000, Harm::Place, events)),
        unseen: Some(["Something dies.", "Jokin kuolee."]),
    },
    Line {
        kind: "the player comes down on it",
        tell: |w, _, events| {
            let player = w.state.player;
            assert!(w.teleport(&[(player, IS)], events));
        },
        unseen: Some([
            "You crash into something and are flung aside.",
            "Törmäät johonkin ja sinkoudut sivuun.",
        ]),
    },
];

/// What `line` tells of the ogre, `seen` or not: in English, in Finnish, and whether by its name.
fn told(line: &Line, seen: bool) -> ([String; 2], bool) {
    let room = scene("##########\n#........#\n#@...o...#\n#........#\n##########");
    let mut w = room.legend('o', "creature = \"ogre\"").world();
    ungrade(&mut w);
    let ogre = first_of(&w, "ogre");
    known(&mut w, ogre);
    if !seen {
        afflict(&mut w, ogre, "invisible", 1);
    }
    w.look_again();
    w.state.actors.get_mut(&ogre).expect("the ogre").pos = IS;
    let from = w.log().len();
    let mut events = Vec::new();
    (line.tell)(&mut w, ogre, &mut events);
    w.perceive(&mut events);
    let new: Vec<_> = w.log().iter().skip(from).cloned().collect();
    // The shared content has the Finnish; a scene's own may not.
    let content = builtin();
    let said = ["en", "fi"].map(|code| {
        let said = |e| render_in(&content, code, e, &written_key);
        new.iter().map(said).collect::<Vec<_>>().join(" ")
    });
    (said, format!("{new:?}").contains("creature:ogre"))
}

#[test]
fn a_creature_in_view_is_told_of_by_name() {
    for line in &LINES {
        let (said, named) = told(line, true);
        assert!(named, "{}: {said:?}", line.kind);
    }
}

#[test]
fn an_unseen_creature_is_never_named() {
    for line in &LINES {
        let (said, named) = told(line, false);
        assert!(!named, "{}: {said:?}", line.kind);
        match line.unseen {
            Some(wanted) => {
                for (said, wanted) in said.iter().zip(wanted) {
                    assert!(said.contains(wanted), "{}: {said:?}", line.kind);
                }
            }
            None => assert!(!said[0].contains("omething"), "{}: {said:?}", line.kind),
        }
    }
}
