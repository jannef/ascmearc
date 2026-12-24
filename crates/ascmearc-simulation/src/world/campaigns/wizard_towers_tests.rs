//! The three wizards' towers, Drȳtorr, Wedertorr, and Steorratorr: each hidden until it is
//! revealed, its ground floor the square come down into, its stair climbing every floor to the
//! wizard's hand-made top. And the wizards' quarrel, which Master Ordgar of Drȳtorr gives: either
//! rival's offer on the first arrival, joining and refusing them, their pay, and the parting.

use crate::action::{Action, Event, Meal};
use crate::content::{DungeonDef, Reward, Stance};
use crate::object::Stack;
use crate::test_support::{
    QUIET as CONTENT, act, ask, beside_person, builtin, carried, heard, leads_to, level_name,
    placed_cell, quiet, replays_and_saves, run, set_nutrition, stage, stand_and_look, texts,
    topics,
};
use crate::world::people::quarrel::Side;
use crate::world::*;

const QUARREL: &str = "the_wizards_quarrel";

/// A tower, named as its level and its hidden cell on the overworld are.
struct Tower {
    id: &'static str,
    name: &'static str,
    /// What is said as the player comes down in its square.
    arrival: &'static str,
}

const TOWERS: [Tower; 3] = [
    Tower {
        id: "drytorr",
        name: "Drȳtorr",
        arrival: "A clearing in the holly wood",
    },
    Tower {
        id: "wedertorr",
        name: "Wedertorr",
        arrival: "The bare top of a down",
    },
    Tower {
        id: "steorratorr",
        name: "Steorratorr",
        arrival: "A green plain running down to the grey sea",
    },
];

fn branch(id: &str) -> &'static DungeonDef {
    CONTENT.dungeon(&format!("{id}_tower")).expect("its floors")
}

/// The tower's stair, from the ground floor up.
fn stair(id: &str) -> &'static [Pos] {
    &branch(id).tower.as_ref().expect("a tower").stairs
}

/// Its cell on the overworld.
fn cell(id: &str) -> Pos {
    CONTENT.hidden_location("ascmearc", id).expect(id).0
}

/// The cell revealed, the player on it and gone down.
fn come_down(id: &str) -> World {
    let mut w = quiet("ascmearc");
    run(&mut w, &format!("reveal:{id}"));
    stand_and_look(&mut w, cell(id));
    run(&mut w, "descend");
    w
}

#[test]
fn a_towers_cell_is_seen_and_leads_nowhere_until_it_is_revealed() {
    for Tower { id, name, .. } in &TOWERS {
        let mut w = quiet("ascmearc");
        let map = w.state.current();
        let beside = (Dir::ALL.map(|d| cell(id).step(d)).into_iter())
            .find(|p| map.is_walkable(&CONTENT, *p))
            .expect("a way to it");
        stand_and_look(&mut w, beside);
        assert!(w.perception().is_visible(cell(id)), "{id}");
        assert_eq!(leads_to(&w, cell(id)), None, "{id}");
        run(&mut w, &format!("reveal:{id}"));
        assert_eq!(leads_to(&w, cell(id)).as_deref(), Some(*name));
    }
}

#[test]
fn descending_on_a_towers_cell_comes_down_in_its_square_and_up_leaves_again() {
    for Tower { id, arrival, .. } in &TOWERS {
        let mut w = come_down(id);
        assert_eq!(w.perception().level_id(), crate::content::SURFACE);
        let square = crate::chunk::Chunk::new(cell(id).x, cell(id).y);
        assert_eq!(crate::chunk::Chunk::of(w.player_pos()), square, "{id}");
        assert!(heard(&w, arrival), "{id}: {:?}", texts(&w));
        // Anywhere but on the tower's own stair, up is out.
        assert_ne!(w.player_pos(), placed_cell(&w, id, stair(id)[0]));
        // With no enemy of the wood about, who would hold them.
        let me = w.state.player;
        w.state.actors.retain(|&id, _| id == me);
        run(&mut w, "ascend");
        let at = (w.perception().level_id(), w.player_pos());
        assert_eq!(at, ("ascmearc", cell(id)), "{id}: {:?}", texts(&w));
    }
}

#[test]
fn a_towers_stair_climbs_from_its_square_to_its_first_floor_and_back() {
    for Tower { id, name, .. } in &TOWERS {
        let mut w = come_down(id);
        let foot = placed_cell(&w, id, stair(id)[0]);
        stand_and_look(&mut w, foot);
        run(&mut w, "ascend");
        assert_eq!(w.state.here().id, branch(id).level_id(1));
        assert_eq!(
            level_name(&w),
            format!("{name} 2"),
            "the ground is the first"
        );
        assert_eq!(w.player_pos(), foot);
        run(&mut w, "descend");
        let at = (w.perception().level_id(), w.player_pos());
        assert_eq!(at, (crate::content::SURFACE, foot));
    }
}

/// The rooms under a top's roof are a hearth room, warmer than the day by its 12 degrees; the
/// balcony outside stands at the day's temperature.
#[test]
fn every_wizards_top_is_warm_under_the_roof_and_the_balcony_is_not() {
    let hearth = CONTENT.room_effects().id("hearth").expect("the hearth");
    let flagstones = CONTENT.terrain_id("flagstones").expect("flagstones");
    for Tower { id, .. } in &TOWERS {
        let mut w = quiet("holtwic");
        let place = format!("{id}_top");
        w.travel(&place, None).expect("the top");
        let top = placed_cell(&w, &place, *stair(id).last().expect("the top's stair"));
        stand_and_look(&mut w, top);
        assert!(heard(&w, "Braziers keep these rooms warm."), "{id}");
        let level = w.state.current();
        let rooms: Vec<_> = level.rooms().iter().map(|r| r.effect).collect();
        assert_eq!(rooms, [hearth], "{id}");
        let map = &CONTENT.level(&place).expect("the top").terrain;
        let balcony = (map.iter()).find_map(|(p, &t)| (t == flagstones).then_some(p));
        let outside = w.temperature_at(placed_cell(&w, &place, balcony.expect("a balcony")));
        let inside = w.temperature_at(top);
        assert_eq!(inside.tenths() - outside.tenths(), 120, "{id}");
    }
}

/// One of the two wizards Ordgar quarrels with, and how their lines begin.
struct Rival {
    npc: &'static str,
    name: &'static str,
    tower: &'static str,
    talk: &'static str,
    offer: &'static str,
    joined: &'static str,
    refused: &'static str,
    paid: [&'static str; 3],
    /// The item of their pay.
    item: &'static str,
    parting: &'static str,
}

const AELFSWITH: Rival = Rival {
    npc: "aelfswith",
    name: "Mistress Ælfswīð",
    tower: "wedertorr",
    talk: "Shut the door.",
    offer: "Ordgar sent you.",
    joined: "Good. Quick, too.",
    refused: "Then you're weather, and I deal with weather.\"",
    paid: [
        "Mistress Ælfswīð says: \"Two down, and I'm still standing.",
        "Ælfswīð shows you the shape of a spell",
        "She sends you out onto the balcony in a squall",
    ],
    item: "wand_of_lightning_bolt",
    parting: "That's the end of it.",
};

const SIGERIC: Rival = Rival {
    npc: "sigeric",
    name: "Master Sigeric",
    tower: "steorratorr",
    talk: "You have climbed a long way",
    offer: "Ordgar's errand-runner",
    joined: "Wise, and gracious",
    refused: "A pity. I had such hopes for you.",
    paid: [
        "Master Sigeric says: \"Two of us gone",
        "Sigeric shows you a spell as a made thing",
        "He sets a plain ring in your hand",
    ],
    item: "gold_ring",
    parting: "And so we part",
};

/// Each rival, with the other.
const RIVALS: [(Rival, Rival); 2] = [(AELFSWITH, SIGERIC), (SIGERIC, AELFSWITH)];

impl Rival {
    fn top(&self) -> String {
        format!("{}_top", self.tower)
    }

    fn said(&self, w: &World, line: &str) -> bool {
        heard(w, &format!("{} says: \"{line}", self.name))
    }

    /// The highest generated floor and its way up in `w`'s run.
    fn below(&self, w: &World) -> (String, Pos) {
        let floors = branch(self.tower);
        let (floor, up) = (floors.level_id(floors.depth), stair(self.tower).last());
        let up = placed_cell(w, &floor, *up.expect("a stair"));
        (floor, up)
    }

    /// Up their last stair to the top; whether their offer opened the dialogue as the player
    /// arrived.
    fn arrive(&self, w: &mut World) -> bool {
        let (floor, up) = self.below(w);
        w.travel(&floor, None).expect("the floor");
        stand_and_look(w, up);
        let out = act(w, "ascend");
        assert_eq!(w.state.here().id, self.top(), "{:?}", texts(w));
        let side = format!("side-{QUARREL}");
        (out.events.iter())
            .any(|e| matches!(e, Event::Talked(c) if c.topics.iter().any(|t| t.id == side)))
    }

    /// The first arrival with the quarrel given, answered with `side` or `refuse`.
    fn answered(&self, answer: &str) -> World {
        let mut w = quarrel_given();
        self.arrive(&mut w);
        ask(&mut w, self.npc, &format!("{answer}-{QUARREL}"));
        w
    }

    /// Their side taken, both other wizards dead by the player's hand, and the player back at
    /// their top, the kills' levels spent.
    fn victorious(&self, other: &Rival) -> World {
        let mut w = self.answered("side");
        for (npc, tower) in [("ordgar", "drytorr"), (other.npc, other.tower)] {
            w.travel(&format!("{tower}_top"), None).expect("their top");
            let id = wizard(&w, npc);
            crate::world::people::slain::slain(&mut w, id);
            assert!(w.state.actors.named(npc).is_none(), "{npc} is dead");
        }
        w.travel(&self.top(), None).expect("back");
        run(&mut w, "levelup:auto");
        w
    }

    fn reward(&self) -> &'static Reward {
        let def = CONTENT.quest(CONTENT.quest_id(QUARREL).expect("the quarrel"));
        let taker = def.quarrel.takers.iter().find(|t| t.npc == self.npc);
        &taker.expect("their taker").reward
    }
}

/// Where wizard `npc` stands in the quarrel, `None` while not met.
fn side(w: &World, npc: &str) -> Option<Side> {
    w.quests().record(QUARREL)?.sides.get(npc).copied()
}

/// The wizard, on whatever floor.
fn wizard(w: &World, npc: &str) -> ActorId {
    w.state.actors.named(npc).expect(npc).id
}

fn hostile(w: &World, npc: &str) -> bool {
    w.stance(w.state.player, wizard(w, npc)) == Stance::Hostile
}

/// Beside Master Ordgar on his top floor, his quarrel given (the rowan handed in already).
fn quarrel_given() -> World {
    let mut w = quiet("holtwic");
    run(
        &mut w,
        "quest_done:taken_under_the_hill quest_done:rowan_for_the_wizard",
    );
    w.travel("drytorr_top", None).expect("Drȳtorr's top");
    ask(&mut w, "ordgar", &format!("quest-{QUARREL}"));
    assert_eq!(stage(&w, QUARREL), Some(Stage::Active), "{:?}", texts(&w));
    w
}

#[test]
fn ordgar_tells_of_the_three_and_marks_both_towers_as_he_gives_the_quarrel() {
    let w = quarrel_given();
    assert!(heard(&w, "Master Ordgar says: \"There are three of us"));
    for (rival, _) in &RIVALS {
        assert!(w.state.revealed.contains(rival.tower), "{}", rival.tower);
    }
}

#[test]
fn before_the_quarrel_a_rival_offers_nothing_and_talks_of_their_tower() {
    for (rival, _) in &RIVALS {
        let mut w = quiet("holtwic");
        assert!(!rival.arrive(&mut w), "{}", rival.npc);
        let to = beside_person(&mut w, rival.npc);
        run(&mut w, &format!("chat:{to}"));
        assert!(rival.said(&w, rival.talk), "{:?}", texts(&w));
    }
}

#[test]
fn on_the_first_arrival_with_the_quarrel_a_rival_offers_their_side() {
    for (rival, _) in &RIVALS {
        let mut w = quarrel_given();
        assert!(rival.arrive(&mut w), "{:?}", texts(&w));
        assert!(rival.said(&w, rival.offer), "{:?}", texts(&w));
        assert_eq!(side(&w, rival.npc), Some(Side::Offered));
        let answers = ["side", "refuse"].map(|a| format!("{a}-{QUARREL}"));
        assert_eq!(topics(&w, rival.npc)[..2], answers);
    }
}

#[test]
fn a_rivals_side_taken_allies_them_and_turns_the_other_two() {
    for (rival, other) in &RIVALS {
        let mut w = rival.answered("side");
        assert_eq!(side(&w, rival.npc), Some(Side::Allied), "{:?}", texts(&w));
        assert!(!hostile(&w, rival.npc));
        assert_eq!(side(&w, "ordgar"), Some(Side::Hostile));
        assert!(hostile(&w, "ordgar"), "at once, floors away");
        assert_eq!(side(&w, other.npc), Some(Side::Turned), "not met yet");
        assert!(rival.said(&w, rival.joined), "{:?}", texts(&w));
        let told = format!(
            "{} is with you now. Master Ordgar and {} will have heard.",
            rival.name, other.name
        );
        assert!(heard(&w, &told), "{:?}", texts(&w));
        assert!(!rival.arrive(&mut w), "offered once");
    }
}

#[test]
fn a_rival_refused_turns_alone() {
    for (rival, other) in &RIVALS {
        let w = rival.answered("refuse");
        assert_eq!(side(&w, rival.npc), Some(Side::Hostile));
        assert!(rival.said(&w, rival.refused), "{:?}", texts(&w));
        assert!(hostile(&w, rival.npc) && !hostile(&w, "ordgar"));
        assert_eq!(side(&w, other.npc), None, "still to be met");
        assert!(!topics(&w, rival.npc).iter().any(|t| t.ends_with(QUARREL)));
    }
}

#[test]
fn the_other_two_dead_the_ally_pays_their_reward() {
    for (rival, other) in &RIVALS {
        let before = rival.victorious(other);
        let hand_in = format!("quest-{QUARREL}");
        assert_eq!(topics(&before, rival.npc)[0], hand_in);
        let mut w = before.clone();
        ask(&mut w, rival.npc, &hand_in);
        assert_eq!(stage(&w, QUARREL), Some(Stage::Done), "{:?}", texts(&w));
        for line in rival.paid {
            assert!(heard(&w, line), "{line}: {:?}", texts(&w));
        }
        let reward = rival.reward();
        let skill = |w: &World, id| w.state.player().skills.value(id);
        assert!(!reward.skills.is_empty());
        for taught in &reward.skills {
            assert_eq!(skill(&before, taught.skill), None, "untrained before");
            assert!(skill(&w, taught.skill).is_some(), "taught");
        }
        let more = |id: &str| carried(&w, id) - carried(&before, id);
        assert_eq!((more("gold_coin"), more(rival.item)), (reward.gold, 1));
        let xp = w.state.experience - before.state.experience;
        assert_eq!(xp, reward.xp);
    }
}

#[test]
fn the_quarrel_won_the_ally_is_parted_with_in_peace_or_betrayed() {
    let betrayed = "Mistress Ælfswīð says: \"I wondered when you'd try.";
    let left = "You take your leave of Master Sigeric.";
    for ((rival, other), (answer, turns, line)) in
        (RIVALS.iter()).zip([("betray", true, betrayed), ("leave", false, left)])
    {
        let mut w = rival.victorious(other);
        ask(&mut w, rival.npc, &format!("quest-{QUARREL}"));
        let parting = w.perception().parting().expect("the parting pends");
        let who = format!("speaker:ascmearc.{}", rival.npc);
        assert_eq!(parting.who, crate::lang::Phrase::id(who).proper(true));
        assert!(parting.text.starts_with(rival.parting), "{}", parting.text);
        run(&mut w, &format!("levelup:auto parting:{answer}"));
        assert_eq!(hostile(&w, rival.npc), turns, "{answer}");
        assert!(heard(&w, line), "{:?}", texts(&w));
        assert!(w.perception().parting().is_none(), "{answer}");
    }
}

#[test]
fn a_rivals_corpse_teaches_the_skills_its_type_gives() {
    for (rival, _) in &RIVALS {
        let mut w = quiet(rival.tower);
        let creature = CONTENT.creature(CONTENT.creature_id(rival.npc).expect(rival.npc));
        let gifts = &creature.on_eat.as_ref().expect("a gift").skills;
        let trained = |w: &World, id: &str| {
            let skill = CONTENT.skill_id(id).expect("a skill");
            w.state.player().skills.value(skill)
        };
        assert!(gifts.len() > 1);
        assert!(gifts.keys().all(|id| trained(&w, id).is_none()));
        let corpse = CONTENT.object_id(&format!("{}_corpse", rival.npc));
        let corpse = Stack::corpse(corpse.expect("a corpse"), w.time());
        let here = w.player_pos();
        w.state.current_mut().set_pile(here, vec![corpse]);
        set_nutrition(&mut w, 1000);
        w.apply(&Action::Eat(Meal::Floor(0)));
        assert!(heard(&w, "Something stirs behind your eyes"));
        for (id, gift) in gifts {
            assert_eq!(trained(&w, id), Some(gift.gives), "{}: {id}", rival.npc);
        }
    }
}

/// The dev action `quest_given:ID` gives a quest with no words, as its giver would.
#[test]
fn quest_given_gives_the_quarrel_and_marks_the_towers() {
    let mut w = quiet("wedertorr");
    run(&mut w, &format!("quest_given:{QUARREL}"));
    assert_eq!(stage(&w, QUARREL), Some(Stage::Active));
    assert!(w.state.revealed.contains("wedertorr"));
    assert!(heard(&w, "The wizards' quarrel is given."));
    run(&mut w, "quest_given:no_such_quest");
    assert!(heard(&w, "There is no quest `no_such_quest`."));
}

/// The dev action `travel:ID` moves the player to a level at once, with no time passing.
#[test]
fn travel_moves_the_player_to_a_level() {
    let mut w = quiet("steorratorr");
    let now = w.time();
    run(&mut w, "travel:steorratorr_top");
    let stair = *stair("steorratorr").last().expect("the top's stair");
    let stair = placed_cell(&w, "steorratorr_top", stair);
    assert_eq!(w.state.here().id, "steorratorr_top");
    assert_eq!((w.player_pos(), w.time()), (stair, now));
    assert!(heard(&w, "You are on the Top of Steorratorr (dev)."));
    run(&mut w, "travel:steorratorr_top travel:no_such_level");
    assert!(heard(&w, "You are on `steorratorr_top` already."));
    let unknown = "You cannot go there: unknown level `no_such_level`.";
    assert!(heard(&w, unknown));
}

/// Up a rival's last stair to their offer, and it answered: the built-in content whole, so
/// `cargo dev-cli replay --create` plays the same.
#[test]
fn the_quarrel_answered_either_way_replays_and_saves() {
    for ((rival, _), (answer, want)) in
        (RIVALS.iter()).zip([("side", Side::Allied), ("refuse", Side::Hostile)])
    {
        let mut there = quiet(rival.tower);
        run(&mut there, &format!("travel:{}", rival.top()));
        let to = beside_person(&mut there, rival.npc);
        let ((floor, up), by) = (rival.below(&there), there.player_pos());
        let actions = format!(
            "quest_done:taken_under_the_hill quest_done:rowan_for_the_wizard \
             quest_given:{QUARREL} travel:{floor} levelup:auto goto:{},{} ascend \
             levelup:auto goto:{},{} ask:{to}:{answer}-{QUARREL}",
            up.x, up.y, by.x, by.y
        );
        let start = World::new(builtin(), rival.tower, None).expect("the tower's square");
        let (w, _) = replays_and_saves(start, &actions);
        assert_eq!(side(&w, rival.npc), Some(want), "{:?}", texts(&w));
    }
}
