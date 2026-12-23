//! The placement step for blocking things (`place.rs`): a placement that would cut a way
//! is nudged to the nearest cell that cuts none, or dropped; and every generated floor, with
//! everything its steps stood on it, still reaches all it needs from its `<`.

use super::connect;
use super::place::{Placing, blocking, cuts};
use super::*;
use crate::test_support::CONTENT;
use ascmearc_floors::search;
use proptest::prelude::*;
use std::collections::BTreeSet;

/// A plan drawn in text: `#` rock, `.` floor, `+` a door, `L` a locked door, `<` the arrival,
/// `>` a staircase (kept).
struct Plan {
    rows: Vec<Vec<char>>,
}

impl Plan {
    fn new(rows: &[&str]) -> Self {
        Self {
            rows: rows.iter().map(|r| r.chars().collect()).collect(),
        }
    }

    fn at(&self, p: Pos) -> char {
        let row = usize::try_from(p.y).ok().and_then(|y| self.rows.get(y));
        let cell = row.and_then(|r| usize::try_from(p.x).ok().and_then(|x| r.get(x)));
        cell.copied().unwrap_or('#')
    }

    fn find(&self, c: char) -> Pos {
        self.cells()
            .find(|&p| self.at(p) == c)
            .expect("in the plan")
    }

    fn cells(&self) -> impl Iterator<Item = Pos> + '_ {
        (0..self.rows.len() as i32)
            .flat_map(move |y| (0..self.rows[0].len() as i32).map(move |x| Pos::new(x, y)))
    }
}

impl Placing for Plan {
    fn size(&self) -> (i32, i32) {
        (self.rows[0].len() as i32, self.rows.len() as i32)
    }

    fn arrival(&self) -> Option<Pos> {
        Some(self.find('<'))
    }

    fn passable(&self, p: Pos) -> bool {
        self.at(p) != '#'
    }

    fn has_locks(&self) -> bool {
        self.cells().any(|p| self.at(p) == 'L')
    }

    fn unlocked(&self, p: Pos) -> bool {
        self.passable(p) && self.at(p) != 'L'
    }

    fn kept(&self, p: Pos) -> bool {
        self.at(p) == '>'
    }
}

/// Two rooms joined by a one-wide corridor through a door: the west room holds the `<`, the
/// east one the `>`.
const ROOMS: &[&str] = &[
    "############",
    "#....#######",
    "#.<..+...###",
    "#....###.###",
    "#....###...#",
    "########.>.#",
    "############",
];

fn floor(plan: &Plan) -> impl Fn(Pos) -> bool + '_ {
    |p| plan.at(p) == '.'
}

/// The walking distance from `a` to `b` on `plan`.
fn steps(plan: &Plan, a: Pos, b: Pos) -> u32 {
    let (w, h) = plan.size();
    search::distances(w, h, [a], |p| plan.passable(p))[b]
}

/// Checks that `at` is nudged to a cell that cuts nothing, and that no cell the plan allows
/// nearer to `at` would have done.
fn nudged(plan: &Plan, at: Pos) -> Pos {
    assert!(cuts(plan, at), "{at} cuts a way");
    let to = blocking(plan, at, floor(plan)).expect("somewhere to go");
    assert_ne!(to, at);
    assert!(!cuts(plan, to), "{to} cuts nothing");
    let d = steps(plan, at, to);
    for p in plan.cells().filter(|&p| floor(plan)(p) && p != at) {
        let e = steps(plan, at, p);
        if e < d || (e == d && (p.y, p.x) < (to.y, to.x)) {
            assert!(cuts(plan, p), "{p} is nearer and fits");
        }
    }
    to
}

#[test]
fn open_floor_keeps_its_cell() {
    let plan = Plan::new(ROOMS);
    let at = Pos::new(1, 4);
    assert!(!cuts(&plan, at));
    assert_eq!(blocking(&plan, at, floor(&plan)), Some(at));
}

#[test]
fn a_one_wide_corridor_is_nudged() {
    let plan = Plan::new(ROOMS);
    let to = nudged(&plan, Pos::new(7, 2));
    // Back through the door into the west room, or on into the east: never the corridor.
    assert!(!(6..=8).contains(&to.x) || to.y >= 4, "{to}");
}

#[test]
fn a_doorway_is_nudged() {
    let plan = Plan::new(ROOMS);
    nudged(&plan, plan.find('+'));
}

#[test]
fn the_cell_before_a_door_is_nudged() {
    let plan = Plan::new(ROOMS);
    nudged(&plan, Pos::new(6, 2));
}

#[test]
fn beside_a_stair_is_nudged() {
    // The `>` at the end of a dead end: the cell before it would wall it off.
    let plan = Plan::new(&["#######", "#<...>#", "#.....#", "#######"]);
    let at = Pos::new(4, 1);
    assert!(
        !cuts(&plan, at),
        "a room's floor beside a stair cuts nothing"
    );
    let plan = Plan::new(&["#######", "#<..#>#", "#...#.#", "#.....#", "#######"]);
    nudged(&plan, Pos::new(5, 2));
    // The stair itself is never taken.
    assert!(cuts(&plan, plan.find('>')));
}

#[test]
fn nowhere_to_go_is_dropped() {
    let plan = Plan::new(ROOMS);
    let corridor = |p: Pos| p.y == 2 && (6..=8).contains(&p.x);
    assert_eq!(blocking(&plan, Pos::new(7, 2), corridor), None);
}

#[test]
fn the_way_without_a_key_is_kept() {
    // Two ways east: one through a locked door. Blocking the open one leaves the `>` reached
    // only with the key.
    let plan = Plan::new(&[
        "#########",
        "#<..L..>#",
        "#.#####.#",
        "#.......#",
        "#########",
    ]);
    let at = Pos::new(4, 3);
    let (w, h) = plan.size();
    let without = search::flood(w, h, [plan.find('<')], |p| p != at && plan.passable(p));
    assert!(
        without[plan.find('>')],
        "the `>` is still reached through the lock"
    );
    assert!(cuts(&plan, at));
    nudged(&plan, at);
}

#[test]
fn nudging_is_deterministic_and_ties_go_by_rows() {
    // A corridor between two rooms: the cells at either end would cut it off too, and of the
    // nearest that fit, the upper one goes first.
    let plan = Plan::new(&[
        "#####", "#<..#", "#...#", "##.##", "#...#", "#...#", "#####",
    ]);
    let at = Pos::new(2, 3);
    let to = nudged(&plan, at);
    assert_eq!(to, Pos::new(2, 1));
    assert_eq!(blocking(&plan, at, floor(&plan)), Some(to));
}

/// Every generated branch's floors, with every blocking thing its steps stood on them, still
/// reach every stair, key, creature, and walkable cell from the `<` (`connect::validate`).
fn every_floor_reaches_all(seed: u64) -> Result<(), TestCaseError> {
    let content = &**CONTENT;
    for dungeon in content.dungeons() {
        let campaign = dungeon.campaign.as_deref().unwrap_or("showcase");
        let depth = match dungeon.endless {
            Some(_) => 2,
            None => dungeon.depth,
        };
        for floor in 1..=depth {
            let id = match dungeon.portal {
                Some(_) => dungeon.pit_level_id(1, floor),
                None => dungeon.level_id(floor),
            };
            let Ok(level) = generate(content, (campaign, seed), &id, None) else {
                continue;
            };
            let valid = connect::validate(&level, content);
            prop_assert!(valid.is_ok(), "{id} seed {seed}: {valid:?}");
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4))]

    #[test]
    fn every_kind_reaches_all_with_its_things_in_place(seed: u64) {
        every_floor_reaches_all(seed)?;
    }
}

#[test]
fn every_kind_reaches_all_on_the_first_seeds() {
    let kinds: BTreeSet<_> = (CONTENT.dungeons())
        .filter_map(|d| d.plan(1).map(|p| p.generator.kind()))
        .collect();
    assert!(kinds.len() >= 5, "{kinds:?}");
    for seed in 1..=3 {
        every_floor_reaches_all(seed).expect("reaches all");
    }
}

/// Whether blocking `p` on `plan` cuts a way, by floods alone (no shortcut round the cell).
fn cuts_by_floods(plan: &Plan, p: Pos) -> bool {
    let from = plan.find('<');
    if p == from || plan.kept(p) {
        return true;
    }
    if !plan.passable(p) {
        return false;
    }
    let (w, h) = plan.size();
    let lost = |way: &dyn Fn(Pos) -> bool| {
        let before = search::flood(w, h, [from], way);
        let after = search::flood(w, h, [from], |q| q != p && way(q));
        plan.cells().any(|q| q != p && before[q] && !after[q])
    };
    lost(&|q| plan.passable(q)) || (plan.has_locks() && lost(&|q| plan.unlocked(q)))
}

proptest! {
    /// The shortcut round a cell (its walkable neighbours joined through the eight cells about
    /// it) never calls a cut no cut, on any small plan, walls and the map's edge included.
    #[test]
    fn the_shortcut_agrees_with_the_floods(cells in proptest::collection::vec(0u8..10, 48)) {
        let mut rows: Vec<String> = (cells.chunks(8))
            .map(|row| {
                (row.iter())
                    .map(|&c| match c {
                        0..=4 => '.',
                        5..=7 => '#',
                        8 => 'L',
                        _ => '+',
                    })
                    .collect()
            })
            .collect();
        rows[2].replace_range(3..4, "<");
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let plan = Plan::new(&rows);
        for p in plan.cells() {
            prop_assert_eq!(cuts(&plan, p), cuts_by_floods(&plan, p), "{} in {:?}", p, rows);
        }
    }
}

/// Chests, the floor's finds and purse, and leavings are laid on an open floor, and none where the
/// whole floor is a room that keeps its own.
#[test]
fn nothing_of_the_floors_is_laid_in_a_room_that_keeps_its_own() {
    let id = "depths:7";
    let visit = Visit::default();
    let (_, _, plan) = floor_plan(&CONTENT, 0, id).expect("a floor");
    let mut plan = plan.clone();
    plan.chests.chance = 100;
    let mut bare = generate(&CONTENT, ("showcase", 0), id, None).expect("generates");
    (bare.objects, bare.chests) = Default::default();
    (bare.creatures, bare.rooms) = Default::default();
    let stamped = Grid::new(bare.terrain.width(), bare.terrain.height(), false);
    let (_, _, spawning) = CONTENT.spawning(id).expect("a population");
    let basilisk = CONTENT.creature_id("basilisk").expect("the basilisk");
    let spots: Vec<Pos> = (bare.terrain.iter())
        .map(|(p, _)| p)
        .filter(|&p| bare.free_for(Thing::Creature, p))
        .collect();
    let laid = |room: Option<&str>| {
        let mut level = bare.clone();
        let end = Pos::new(stamped.width() - 1, stamped.height() - 1);
        level.rooms = (room.iter())
            .map(|id| CONTENT.room_effects().id(id).expect("the effect"))
            .map(|effect| SpecialRoom::rect(effect, Pos::new(0, 0), end))
            .collect();
        let mut finds = level.clone();
        let floor = Floor {
            count: [5, 5],
            purse: plan.purse,
        };
        let mut loot = Loot::new(0, id, &visit);
        place_loot(&mut finds, &CONTENT, &mut loot, &[], (Some(floor), &visit));
        let mut chests = level.clone();
        let chest = (0, &visit, &mut loot.taken);
        chest::fill(&mut chests, &CONTENT, chest, &plan, &stamped);
        let placed: Vec<CreatureSpawn> = (spots.iter())
            .map(|&p| population::spawn_of(basilisk, p, Vec::new()))
            .step_by(40)
            .collect();
        let rng = &mut crate::rng::Rng::stream(0, "place_tests");
        leavings::lay(&mut level, &CONTENT, rng, (spawning, &stamped), &placed);
        [
            finds.objects.len(),
            chests.chests.len() + chests.creatures.len(),
            level.statues.len(),
        ]
    };
    assert!(laid(None).iter().all(|n| *n > 0), "{:?}", laid(None));
    let rooms = [
        "teeming",
        "hoard",
        "treasury",
        "great_treasury",
        "hidden_cave",
    ];
    assert_eq!(
        rooms.map(|r| (r, laid(Some(r)))),
        rooms.map(|r| (r, [0; 3]))
    );
}
