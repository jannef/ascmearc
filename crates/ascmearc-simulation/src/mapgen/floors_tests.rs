//! What every floor of every branch promises, whatever its generator: one rule, one function, held
//! by the same floors of a few seeds ([`SWEPT`], made once). The weekly sweep holds the same rules
//! on many more ([`every_rule_holds_for_many_seeds`]).

use super::tests::nothing_on_a_wall;
use super::*;
use crate::content::{ContentFiles, Count, Spawning, Turn};
use crate::test_support::{CONTENT, any_way, floors, run, scene, stamps};
use crate::world::World;
use ascmearc_floors::search::{longest_walk, walks};
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;

/// A floor as the game makes it, with its branch's plan, what it took, and its vaults' cells.
pub(super) struct Made {
    pub seed: u64,
    pub def: &'static DungeonDef,
    pub depth: u32,
    pub plan: &'static LevelPlan,
    pub effort: Effort,
    pub stamped: Grid<bool>,
    pub level: LevelTemplate,
}

impl Made {
    /// Its staircase of `dir` (the first).
    pub fn stair(&self, dir: StairsDir) -> Option<Pos> {
        (self.level.stairs.iter().find(|s| s.dir == dir)).map(|s| s.pos)
    }
}

/// Floor `id`, `failed` attempts of its own generator taken as failed already.
pub(super) fn make(
    content: &'static Content,
    (campaign, seed): (&str, u64),
    (id, failed): (&str, u32),
) -> Made {
    let (def, depth, plan) = floor_plan(content, seed, id).expect("a floor");
    let visit = Visit {
        campaign,
        ..Visit::default()
    };
    let mut effort = Effort {
        attempts: failed,
        ..Effort::default()
    };
    let shape = Shape::of(content, id, &visit);
    let made = terrain_counting(content, (campaign, seed), id, None, (shape, &mut effort))
        .unwrap_or_else(|e| panic!("{id} seed {seed}: {e}"));
    Made {
        seed,
        def,
        depth,
        plan,
        effort,
        stamped: made.stamped().expect("a branch's floor").clone(),
        level: contents(content, made, &visit),
    }
}

/// Every branch's floors for `seeds`, made on every core.
fn sweep(content: &'static Content, seeds: Range<u64>) -> Vec<Made> {
    sweep_after(content, seeds, 0)
}

/// [`sweep`], each floor with `failed` attempts of its generator taken as failed already.
fn sweep_after(content: &'static Content, seeds: Range<u64>, failed: u32) -> Vec<Made> {
    let all: Vec<(&str, String, u64)> = (seeds)
        .flat_map(|seed| (floors(content).into_iter()).map(move |(c, id)| (c, id, seed)))
        .collect();
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        let parts: Vec<_> = (all.chunks(all.len().div_ceil(threads)))
            .map(|part| {
                let made = move |(c, id, seed): &(&str, String, u64)| {
                    make(content, (c, *seed), (id, failed))
                };
                scope.spawn(move || part.iter().map(made).collect::<Vec<_>>())
            })
            .collect();
        (parts.into_iter())
            .flat_map(|part| part.join().expect("its floors are made"))
            .collect()
    })
}

pub(super) static SWEPT: LazyLock<Vec<Made>> = LazyLock::new(|| sweep(&CONTENT, 0..8));

/// [`SWEPT`]'s floors of branch `id`.
pub(super) fn swept(id: &str) -> impl Iterator<Item = &'static Made> {
    let mut floors = SWEPT.iter().filter(move |f| f.def.id == id).peekable();
    assert!(floors.peek().is_some(), "no branch {id}");
    floors
}

/// Whether it stands on the land, entered with no stair: a castle's gate floor, or an entrance.
fn on_land(f: &Made) -> bool {
    f.depth == 0 || (f.def.climbs && f.depth == 1)
}

type Rule = fn(&Made) -> Result<(), String>;

/// `rule` holds on each of `floors`; it panics with the floors where it does not.
fn holds(rule: Rule, floors: &[Made]) {
    let faults: Vec<String> = (floors.iter())
        .filter_map(|f| {
            let fault = rule(f).err()?;
            Some(format!("{} seed {}: {fault}", f.level.id, f.seed))
        })
        .collect();
    assert!(!floors.is_empty());
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// `Err` with what `cells` first gives, if anything.
fn none<T: std::fmt::Debug>(what: &str, mut cells: impl Iterator<Item = T>) -> Result<(), String> {
    cells
        .next()
        .map_or(Ok(()), |c| Err(format!("{what}: {c:?}")))
}

fn def_at(level: &LevelTemplate, p: Pos) -> &'static crate::content::TerrainDef {
    CONTENT.terrain(level.terrain[p])
}

/// Its own generator makes it, never the last attempt's plain cave; one given its stairs at once.
fn made_by_its_generator(f: &Made) -> Result<(), String> {
    let most = match f.plan.generator.is_given_stairs() {
        true => 1,
        false => MAX_ATTEMPTS,
    };
    none(
        "attempts",
        (f.effort.attempts > most).then_some(&f.effort).into_iter(),
    )
}

#[test]
fn every_floor_is_made_by_its_own_generator() {
    holds(made_by_its_generator, &SWEPT);
}

/// With every blocking thing its contents stood on it (`place.rs`), it is still as valid as its
/// terrain was: every stair, key, and creature reached; a floor on the land from where it is walked
/// into.
fn valid(f: &Made) -> Result<(), String> {
    let mut level = f.level.clone();
    if on_land(f) {
        let up = level.stairs[0].clone();
        let pos = level.player_start.ok_or("no way in")?;
        let dir = StairsDir::Up;
        level.stairs.push(StairsLink { pos, dir, ..up });
    }
    connect::validate(&level, &CONTENT).map_err(|e| format!("{e:?}"))
}

#[test]
fn every_floor_reaches_all_with_its_things_in_place() {
    holds(valid, &SWEPT);
}

/// What [`valid`] rests on: a small level, sound as it is, broken one way at a time.
#[test]
fn validation_refuses_a_level_with_a_way_a_key_or_a_light_missing() {
    use connect::Invalid;
    let map = scene(
        "
##########
#@...+...#
#k.r.#...#
#..O.#...#
##########",
    );
    let content = (map.legend('@', "terrain = \"stairs_up\""))
        .legend('O', "terrain = \"sconce\"")
        .legend('+', "terrain = \"door_closed\", lock = \"guard_post\"")
        .legend('k', "objects = [\"brass_key\"]")
        .legend('r', "creature = \"rat\", route = \"E1 W1\"")
        .content();
    let sound = content.level("scene").expect("the level").clone();
    assert_eq!(connect::validate(&sound, &content), Ok(()));
    let id = |name| content.terrain_id(name).expect("terrain");
    let (wall, floor) = (id("wall"), id("floor"));
    let (door, behind) = (Pos::new(5, 1), Pos::new(7, 1));
    type Break<'a> = &'a dyn Fn(&mut LevelTemplate);
    let rows: [(Break, Invalid); 7] = [
        (&|l| l.player_start = None, Invalid::NoUpStairs),
        (
            &|l| {
                l.terrain[door] = wall;
                l.locks.clear();
            },
            Invalid::Unreachable(Pos::new(6, 1)),
        ),
        (
            &|l| {
                let up = l.stairs[0].clone();
                l.stairs.push(StairsLink { pos: behind, ..up });
            },
            Invalid::LockedAway(behind),
        ),
        (&|l| l.terrain[door] = floor, Invalid::BadLock(door)),
        (&|l| l.objects.clear(), Invalid::NoKey(door)),
        (
            &|l| {
                let key = l.objects.pop_first().expect("the key").1;
                l.objects.insert(behind, key);
            },
            Invalid::NoKey(door),
        ),
        (&|l| l.terrain[Pos::new(3, 3)] = floor, Invalid::Dark),
    ];
    for (breaks, fault) in rows {
        let mut level = sound.clone();
        breaks(&mut level);
        assert_eq!(connect::validate(&level, &content), Err(fault));
    }
    let mut level = sound.clone();
    level.creatures[0].route = vec![Dir::S];
    let said = connect::validate(&level, &content);
    assert!(matches!(said, Err(Invalid::BadPatrol(_))), "{said:?}");
}

/// What its branch asks of it: its name and size, its stairs where they were given and leading to
/// its neighbours, and its lair's hidden way down.
fn as_its_branch_asks(f: &Made) -> Result<(), String> {
    let (def, depth, level) = (f.def, f.depth, &f.level);
    let boss = def.boss_at(depth);
    let hidden = boss.is_some() && def.leads_down(depth);
    let down = (def.leads_down(depth) && !hidden) || def.tower.is_some();
    // A portal to its `above`, hidden, is its way in, or the land it stands on.
    let no_stair = on_land(f) || (depth == 1 && def.above.is_some());
    let ways = usize::from(!no_stair) + usize::from(down);
    let leads = |to: Option<String>| (level.stairs.iter()).any(|s| s.to.map(String::from) == to);
    let given = stairs::of_floor(&CONTENT, f.seed, &level.id);
    let promises = [
        ("name", level.name == def.level_name(depth)),
        (
            "size",
            (level.terrain.width(), level.terrain.height()) == (f.plan.width, f.plan.height),
        ),
        ("hidden way", !hidden || !level.hidden.is_empty()),
        ("ways", level.stairs.len() == ways),
        (
            "stairs",
            (level.stairs.iter()).all(|s| def_at(level, s.pos).stairs == Some(s.dir)),
        ),
        (
            "way back",
            depth == def.first() || leads(Some(sibling(&level.id, depth - 1))),
        ),
        (
            "way on",
            !down || def.tower.is_some() || leads(def.down_to(&level.id, depth)),
        ),
        (
            "arrival",
            // A mouth's is before it.
            (given.as_ref())
                .is_none_or(|g| on_land(f) || level.player_start == g.up.first().copied()),
        ),
        (
            "place of its way on",
            // A climbing castle's is a `<`.
            given.is_none_or(|g| !down || level.stairs.iter().any(|s| g.down == [s.pos])),
        ),
    ];
    none("not as asked", promises.iter().filter(|(_, kept)| !kept))
}

#[test]
fn every_floor_is_as_its_branch_asks() {
    holds(as_its_branch_asks, &SWEPT);
}

/// Whether all of `vault`, turned, lies on `level` with its top-left corner at `corner`: those who
/// keep it, on their rounds with what they carry, what lies in it, its locks and traps, and its
/// chests, filled as it says.
fn lies_whole(level: &LevelTemplate, vault: &LevelTemplate, corner: Pos) -> bool {
    let at = |p: Pos| Pos::new(corner.x + p.x, corner.y + p.y);
    let kept = (vault.creatures.iter()).all(|c| {
        (level.creatures.iter()).any(|o| {
            (o.pos, o.creature, &o.npc, &o.route) == (at(c.pos), c.creature, &c.npc, &c.route)
                && c.carry.iter().all(|s| o.carry.contains(s))
        })
    });
    let lies = (vault.objects.iter()).all(|(p, pile)| {
        let here = level.objects.get(&at(*p)).map_or(&[][..], Vec::as_slice);
        (pile.iter()).all(|s| here.iter().any(|o| o.object == s.object))
    });
    let chests = (vault.chests.iter()).all(|(p, own)| {
        (level.chests.get(&at(*p))).is_some_and(|c| own.holds.is_empty() || c.holds == own.holds)
            && level.locks.contains_key(&at(*p)) == vault.locks.contains_key(p)
            && level.traps.contains_key(&at(*p)) == vault.traps.contains_key(p)
    });
    let shut = (vault.locks.iter())
        .all(|(p, own)| (level.locks.get(&at(*p))).is_some_and(|l| l.id == own.id));
    let trapped = (vault.traps.iter())
        .all(|(p, own)| (level.traps.get(&at(*p))).is_some_and(|t| t.kind == own.kind));
    kept && lies && chests && shut && trapped
}

/// Every vault it names lies whole on it, once, and no other vault that is only ever named does.
fn only_its_named_vaults(f: &Made) -> Result<(), String> {
    let boss = f.def.boss_at(f.depth);
    let named = boss.map_or(f.plan.vaults.as_slice(), |b| std::slice::from_ref(&b.vault));
    let alike = |a: &LevelTemplate, b: &LevelTemplate| a.terrain == b.terrain;
    for vault in CONTENT.vaults().iter().filter(|v| v.pinned) {
        let times = named.iter().filter(|v| *v == vault.id()).count();
        // The showcase's strong-room is drawn as a shared one, which may lie anywhere.
        let mut shared = CONTENT.vaults().iter().filter(|v| !v.pinned);
        if times == 0 && shared.any(|s| alike(&s.template, &vault.template)) {
            continue;
        }
        // One whose walls look alike turned may lie several ways at one corner.
        let found = stamps(&f.level, vault);
        let whole = |(corner, turn): &&(Pos, Turn)| {
            lies_whole(&f.level, &vault.turned(*turn).template, *corner)
        };
        let corners: BTreeSet<Pos> = found.iter().filter(whole).map(|(at, _)| *at).collect();
        if corners.len() != times || (times == 0 && !found.is_empty()) {
            let id = vault.id();
            return Err(format!(
                "{id}: {found:?}, whole at {corners:?}, named {times} times"
            ));
        }
    }
    Ok(())
}

#[test]
fn a_named_vault_lies_with_all_it_holds_where_it_is_named_and_nowhere_else() {
    holds(only_its_named_vaults, &SWEPT);
}

/// No vault drawn at random that keeps to a range of dangers lies on a floor out of it.
fn vaults_in_their_range(f: &Made) -> Result<(), String> {
    let danger = (CONTENT.spawning(&f.level.id)).map_or(0, |(rule, at, _)| {
        rule.at(at, Visit::default().player_level)
    });
    let vaults = (CONTENT.vaults().iter()).filter(|v| !v.pinned && !v.is_outdoor());
    let strays = vaults.filter(|v| !v.suits(danger)).filter(|v| {
        (stamps(&f.level, v).iter())
            .any(|(at, turn)| lies_whole(&f.level, &v.turned(*turn).template, *at))
    });
    none("out of its danger", strays.map(|v| v.id()))
}

#[test]
fn a_vault_of_a_danger_range_lies_on_no_floor_out_of_it() {
    holds(vaults_in_their_range, &SWEPT);
}

/// The last attempt too, forced here as no play reaches it, makes every floor so.
#[test]
fn the_last_attempt_makes_every_floor() {
    let floors = sweep_after(&CONTENT, 0..4, MAX_ATTEMPTS);
    assert!(floors.iter().all(|f| f.effort.fell_back()));
    holds(valid, &floors);
    holds(as_its_branch_asks, &floors);
    holds(only_its_named_vaults, &floors);
}

/// A floor its own generator can never make is made by the last attempt: a mines station as big as
/// the floor leaves no lode for the way down to be joined to. The action that makes it says so.
#[test]
fn a_floor_no_attempt_can_make_is_made_by_the_last() {
    let content = scene("")
        .edit("generators", "station = [7, 5]", "station = [999, 999]")
        .content();
    let (level, effort) =
        generate_measured(&content, ("ascmearc", 1), "fyrdelf:4", Default::default());
    assert!(level.is_ok());
    assert!(effort.fell_back());
    let mut world = World::new(content, "arena", Some(1)).expect("world");
    let told = run(&mut world, "travel:fyrdelf:4 wait").into_iter();
    let told: Vec<_> = told.map(|outcome| outcome.fallbacks).collect();
    assert_eq!(told, [vec![("fyrdelf:4".to_string(), 1)], vec![]]);
}

fn laid_right(f: &Made) -> Result<(), String> {
    nothing_on_a_wall(&CONTENT, &f.level)
}

#[test]
fn nothing_lies_or_stands_on_a_wall() {
    holds(laid_right, &SWEPT);
}

/// Off its vaults (hand-made, exempt) a trap or a light shares its cell with nothing, and a pile
/// or a creature with nothing but each other (`Canvas::is_free_floor`, `LevelTemplate::free_for`).
fn shares_nothing(f: &Made) -> Result<(), String> {
    let level = &f.level;
    let stood: BTreeSet<Pos> = level.creatures.iter().map(|c| c.pos).collect();
    let alone = |p: &Pos| level.traps.contains_key(p) || level.lights.contains_key(p);
    let shared = |p: &&Pos| {
        let things = [
            level.objects.contains_key(p),
            stood.contains(p),
            level.traps.contains_key(p),
            level.lights.contains_key(p),
        ];
        alone(p) && things.iter().filter(|b| **b).count() > 1
    };
    let laid = (level.objects.keys())
        .chain(&stood)
        .chain(level.traps.keys());
    none("shared", laid.filter(|p| !f.stamped[**p]).filter(shared))
}

#[test]
fn no_two_things_share_a_cell() {
    holds(shares_nothing, &SWEPT);
}

/// The floor is closed: nobody walks off its edge, but by the road out of one on the land.
fn walled_in(f: &Made) -> Result<(), String> {
    let (w, h) = (f.level.terrain.width(), f.level.terrain.height());
    let edge = |p: &Pos| p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1;
    let cells = f.level.terrain.iter().map(|(p, _)| p);
    none(
        "open",
        cells.filter(edge).filter(|&p| {
            let def = def_at(&f.level, p);
            let road = on_land(f) && def.id == "dirt_road";
            def.walkable && !road
        }),
    )
}

#[test]
fn every_floor_is_walled_in() {
    holds(walled_in, &SWEPT);
}

/// The special rooms of `level` its odds drew: a hidden cave is made by its own step.
fn drawn_rooms<'a>(content: &'a Content, level: &'a LevelTemplate) -> impl Iterator<Item = Pos> {
    (level.rooms.iter())
        .filter(|r| content.room_effect(r.effect).cave.is_none())
        .map(|r| r.min)
}

/// Its special rooms are at most its odds' `per_level`, a castle's roles counted.
fn few_special_rooms(f: &Made) -> Result<(), String> {
    let most = usize::from(f.plan.room_odds.per_level);
    none("too many rooms", drawn_rooms(&CONTENT, &f.level).skip(most))
}

#[test]
fn no_floor_has_more_special_rooms_than_its_odds_say() {
    holds(few_special_rooms, &SWEPT);
}

fn rooms_apart(f: &Made) -> Result<(), String> {
    let (level, rooms) = (&f.level, &f.level.rooms);
    let (w, h) = (level.terrain.width(), level.terrain.height());
    let wrong = |(i, room): &(usize, &SpecialRoom)| {
        !room.is_valid_within(w, h)
            || rooms[..*i].iter().any(|o| o.overlaps(room))
            || level.player_start.is_some_and(|p| room.contains(p))
    };
    none("room", rooms.iter().enumerate().filter(wrong))
}

#[test]
fn special_rooms_lie_apart_and_away_from_the_arrival() {
    holds(rooms_apart, &SWEPT);
}

/// No creature's patrol enters a room creatures shun.
fn shunned(f: &Made) -> Result<(), String> {
    let walked = (f.level.creatures.iter()).flat_map(|c| c.pos.walk(&c.route));
    none(
        "walked",
        walked.filter(|p| f.level.in_room(&CONTENT, *p, |e| e.shunned)),
    )
}

#[test]
fn no_patrol_enters_a_room_creatures_shun() {
    holds(shunned, &SWEPT);
}

/// A secret door is a closed one behind the look of a wall, and has no lock.
fn secrets_look_like_walls(f: &Made) -> Result<(), String> {
    let shows = |(p, secret): &(&Pos, &Secret)| {
        let look = def_at(&f.level, **p);
        look.walkable
            || look.transparent
            || f.level.locks.contains_key(p)
            || !CONTENT.terrain(secret.door).is_closed_door()
    };
    none("secret door", f.level.secrets.iter().filter(shows))
}

#[test]
fn a_secret_door_looks_like_a_wall_and_is_never_locked() {
    holds(secrets_look_like_walls, &SWEPT);
}

/// The doors its own stream hid (no vault's, no treasure room's) are no more than its branch's
/// `secret_doors` says.
fn few_secrets(f: &Made) -> Result<(), String> {
    let treasury = |p: Pos| f.level.in_room(&CONTENT, p, |e| e.secret_doors.is_some());
    let own = (f.level.secrets.keys()).filter(|p| !f.stamped[**p] && !treasury(**p));
    none(
        "one door too many",
        own.skip(f.plan.secret_doors[1] as usize),
    )
}

#[test]
fn a_floor_hides_no_more_doors_than_its_branch_says() {
    holds(few_secrets, &SWEPT);
}

/// The traps its own stream hid: no vault's, no chest's.
fn own_traps(f: &Made) -> impl Iterator<Item = (Pos, &Trap)> {
    (f.level.traps.iter())
        .filter(|(p, _)| !f.stamped[**p] && !f.level.chests.contains_key(p))
        .map(|(p, trap)| (*p, trap))
}

/// And a chest's trap is one that opening it sets off.
fn traps_of_its_kinds(f: &Made) -> Result<(), String> {
    let in_chests = (f.level.traps.iter()).filter(|(p, _)| f.level.chests.contains_key(p));
    let fits = |t: &Trap| CONTENT.trap(t.kind).effect.fits_fixture();
    none("chest's trap", in_chests.filter(|(_, t)| !fits(t)))?;
    none(
        "trap",
        own_traps(f).filter(|(_, t)| t.known || !f.plan.traps.contains(&t.kind)),
    )
}

#[test]
fn a_floor_s_own_traps_are_hidden_and_of_its_branch_s_kinds() {
    holds(traps_of_its_kinds, &SWEPT);
}

/// Hidden again on a floor emptied of its traps, a vault's too.
#[test]
fn a_floor_hides_as_many_traps_as_its_branch_says() {
    for f in SWEPT.iter().filter(|f| !f.plan.traps.is_empty()) {
        let mut level = f.level.clone();
        level.traps.clear();
        hide_traps(&mut level, &CONTENT, f.seed, f.plan);
        let [least, most] = f.plan.traps_per_level.map(|n| n as usize);
        let count = level.traps.len();
        assert!((least..=most).contains(&count), "{}: {count}", level.id);
    }
}

/// None by a staircase (a lair's hidden one too), where the player arrives, nor on a patrol, which
/// would spring it every round, nor in a shop or a sealed room.
fn traps_out_of_the_way(f: &Made) -> Result<(), String> {
    let walked: BTreeSet<Pos> = (f.level.creatures.iter())
        .flat_map(|c| c.pos.walk(&c.route))
        .collect();
    let by_stairs = |p: Pos| {
        let mut ways = (f.level.stairs.iter().map(|s| s.pos)).chain(f.level.hidden.keys().copied());
        ways.any(|s| s.chebyshev(p) <= 1)
    };
    let shut = |p: Pos| {
        f.level.shops.iter().any(|s| s.contains(p))
            || f.level.in_room(&CONTENT, p, |e| e.sealed.is_some())
    };
    let wrong = |(p, _): &(Pos, &Trap)| by_stairs(*p) || walked.contains(p) || shut(*p);
    none("trap", own_traps(f).filter(wrong))
}

#[test]
fn no_trap_lies_by_a_staircase_on_a_patrol_or_in_a_shop() {
    holds(traps_out_of_the_way, &SWEPT);
}

/// At most one shop, none in caves nor where the chance is nought, its keeper, of one of its
/// branch's names, at their post.
fn shops_as_planned(f: &Made) -> Result<(), String> {
    let none_here = f.plan.shop_odds.chance == 0 || f.plan.generator.kind() == GeneratorKind::Caves;
    let most = usize::from(!none_here);
    let kept = |s: &ShopPlan| {
        f.plan.shop_odds.names.contains(&s.keeper)
            && f.level.creatures.iter().any(|c| c.pos == s.post)
    };
    let mut shops = f.level.shops.iter();
    none("no keeper", shops.clone().filter(|s| !kept(s)))?;
    none("shop", shops.nth(most).into_iter())
}

#[test]
fn a_floor_has_at_most_one_shop_with_its_keeper_and_caves_none() {
    holds(shops_as_planned, &SWEPT);
}

/// A wall is cracked only where a hidden cave is, and never on the edge (`hidden_cave.rs`).
fn cracks_at_hidden_caves(f: &Made) -> Result<(), String> {
    let cracked = CONTENT.terrain_id("cracked_wall");
    let hidden = (f.level.rooms.iter()).any(|r| CONTENT.room_effect(r.effect).cave.is_some());
    let edge = |p: Pos| {
        let (w, h) = (f.level.terrain.width(), f.level.terrain.height());
        p.x == 0 || p.y == 0 || p.x == w - 1 || p.y == h - 1
    };
    let walls = (f.level.terrain.iter()).filter(|(_, t)| Some(**t) == cracked);
    none("cracked wall", walls.filter(|(p, _)| !hidden || edge(*p)))
}

#[test]
fn walls_are_cracked_only_at_hidden_caves() {
    holds(cracks_at_hidden_caves, &SWEPT);
}

/// Deep water only in caves (`deep.rs`), a minster's drowned floors, and vaults.
fn deep_only_in_caves(f: &Made) -> Result<(), String> {
    if [GeneratorKind::Caves, GeneratorKind::Minster].contains(&f.plan.generator.kind()) {
        return Ok(());
    }
    let deep = CONTENT.terrain_id("deep_water");
    let cells = (f.level.terrain.iter()).filter(|(p, t)| Some(**t) == deep && !f.stamped[*p]);
    none("deep water", cells)
}

#[test]
fn floors_of_rooms_have_no_deep_water() {
    holds(deep_only_in_caves, &SWEPT);
}

/// Its walks to the key: over walkable ground and doors, those hidden after the key was placed
/// too; a vault's secret door was a wall to it already.
fn key_passable(f: &Made) -> impl Fn(Pos) -> bool + '_ {
    |p| {
        (f.level.terrain.get(p)).is_some_and(|t| {
            let def = CONTENT.terrain(*t);
            def.walkable || def.is_closed_door()
        }) || (f.level.secrets.contains_key(&p) && !f.stamped[p])
    }
}

/// The doors of `f` its branch's own key locks, and where that key lies.
fn locked(f: &Made) -> (Vec<Pos>, Vec<Pos>) {
    let opens = f.plan.key.and_then(|k| match &CONTENT.object(k).key {
        Some(crate::door::Key::Lock(id)) => Some(id.as_str()),
        _ => None,
    });
    let doors = (f.level.locks.iter())
        .filter(|(p, l)| opens.is_some() && l.id.as_deref() == opens && !f.stamped[**p]);
    let lies = |pile: &[Stack]| pile.iter().any(|s| Some(s.object) == f.plan.key);
    let keys = (f.level.objects.iter()).filter(|(_, pile)| lies(pile));
    (
        doors.map(|(p, _)| *p).collect(),
        keys.map(|(p, _)| *p).collect(),
    )
}

/// A floor of rooms locks at most two and leaves their key, one, at least a third of the floor's
/// longest walk from each; a floor that locks none leaves none.
fn key_far_from_its_doors(f: &Made) -> Result<(), String> {
    let (doors, keys) = locked(f);
    if f.plan.generator.kind() != GeneratorKind::Voronoi {
        return Ok(());
    }
    if doors.len() > 2 || keys.len() != usize::from(!doors.is_empty()) {
        return Err(format!("doors {doors:?}, keys {keys:?}"));
    }
    let (w, h) = (f.level.terrain.width(), f.level.terrain.height());
    let up = f.level.player_start.expect("an arrival");
    let most = longest_walk(w, h, up, key_passable(f));
    let steps = |door: &Pos| walks(w, h, [*door], key_passable(f))[keys[0]];
    // A door past a shut seal gate is not reached at all, and as far as can be.
    let near = |door: &&Pos| steps(door).saturating_mul(3) < most;
    none("near its key", doors.iter().filter(near))
}

#[test]
fn a_locked_room_s_key_lies_far_from_its_door() {
    holds(key_far_from_its_doors, &SWEPT);
}

/// Each floor of seed 0 emptied of its creatures and given its initial population again, with its
/// branch's rules for it.
fn populated() -> impl Iterator<Item = (LevelTemplate, &'static Spawning)> {
    let first = SWEPT.iter().filter(|f| f.seed == 0);
    first.filter_map(|f| {
        let (rule, depth, spawning) = CONTENT.spawning(&f.level.id)?;
        let mut level = f.level.clone();
        level.creatures.clear();
        let (w, h) = (level.terrain.width(), level.terrain.height());
        let fill = (rule.at(depth, 1), spawning);
        let nothing = (&Visit::default(), &[][..], &Grid::new(w, h, false));
        population::populate(&mut level, &CONTENT, f.seed, fill, nothing);
        Some((level, spawning))
    })
}

/// It keeps [`population::AWAY`] steps on foot from every staircase, over doors and secret ones;
/// and a wall between does count: somewhere a creature stands nearer a stair than that as the crow
/// flies.
#[test]
fn the_population_keeps_its_steps_from_the_stairs() {
    let mut behind_a_wall = 0;
    for (level, _) in populated() {
        let (w, h) = (level.terrain.width(), level.terrain.height());
        for s in &level.stairs {
            let steps = walks(w, h, [s.pos], |p| any_way(&level, p));
            for at in level.creatures.iter().map(|c| c.pos) {
                let (id, n) = (&level.id, steps[at]);
                assert!(n >= population::AWAY, "{id}: {at} {n} steps from {}", s.pos);
                behind_a_wall += u32::from(s.pos.chebyshev(at) < 8);
            }
        }
    }
    assert!(behind_a_wall > 0);
}

/// As many as its branch says, of those who live there or, strays and out of depth, may come.
#[test]
fn the_population_is_of_its_branch_s_folk_and_count() {
    for (level, spawning) in populated() {
        let (least, most) = match spawning.count {
            Count::Fixed(n) => (n, n),
            Count::PerCells { least, most, .. } => (least, most),
        };
        let count = u32::try_from(level.creatures.len()).expect("a count");
        assert!((least..=most).contains(&count), "{}: {count}", level.id);
        for c in &level.creatures {
            // Itself, or the first of a family generated by level.
            let named = [c.creature, CONTENT.family(c.creature)];
            let id = &CONTENT.creature(c.creature).id;
            let mut comes = spawning.population.iter().chain(&spawning.generic);
            assert!(comes.any(|k| named.contains(k)), "{}: {id}", level.id);
        }
    }
}

/// What the rules are about occurs in the few seeds swept: a rule never tried holds for nothing.
#[test]
fn the_floors_swept_have_what_their_rules_are_about() {
    type Has = fn(&Made) -> bool;
    let cases: [(&str, Has); 17] = [
        ("as many special rooms as the odds allow", |f| {
            let most = usize::from(f.plan.room_odds.per_level);
            most > 0 && drawn_rooms(&CONTENT, &f.level).count() == most
        }),
        ("two rooms to lie apart", |f| f.level.rooms.len() > 1),
        ("a sealed room", |f| {
            f.level
                .rooms
                .iter()
                .any(|r| CONTENT.room_effect(r.effect).sealed.is_some())
        }),
        ("a hidden cave", |f| {
            f.level
                .rooms
                .iter()
                .any(|r| CONTENT.room_effect(r.effect).cave.is_some())
        }),
        ("a patrol where a room is shunned", |f| {
            f.level
                .rooms
                .iter()
                .any(|r| CONTENT.room_effect(r.effect).shunned)
                && f.level.creatures.iter().any(|c| !c.route.is_empty())
        }),
        ("a door hidden off a vault", |f| {
            f.level.secrets.keys().any(|p| !f.stamped[*p])
        }),
        ("a trap where someone patrols", |f| {
            own_traps(f).next().is_some() && f.level.creatures.iter().any(|c| !c.route.is_empty())
        }),
        ("a trap where a shop is kept", |f| {
            own_traps(f).next().is_some() && !f.level.shops.is_empty()
        }),
        ("a trapped chest", |f| {
            f.level.chests.keys().any(|p| f.level.traps.contains_key(p))
        }),
        ("a shop", |f| !f.level.shops.is_empty()),
        ("a locked room", |f| !locked(f).0.is_empty()),
        ("a cracked wall", |f| {
            let cracked = CONTENT.terrain_id("cracked_wall").expect("cracks");
            f.level.terrain.cells().contains(&cracked)
        }),
        ("deep water in a cave", |f| {
            let deep = CONTENT.terrain_id("deep_water").expect("deep water");
            f.plan.generator.kind() == GeneratorKind::Caves
                && f.level.terrain.cells().contains(&deep)
        }),
        ("a lair's hidden way down", |f| {
            f.def.boss_at(f.depth).is_some() && !f.level.hidden.is_empty()
        }),
        ("a vault of a danger range", |f| {
            let mut ranged = CONTENT.vaults().iter().filter(|v| v.danger.is_given());
            ranged.any(|v| {
                (stamps(&f.level, v).iter())
                    .any(|(at, turn)| lies_whole(&f.level, &v.turned(*turn).template, *at))
            })
        }),
        ("a chest off a vault", |f| {
            f.level.chests.keys().any(|p| !f.stamped[*p])
        }),
        ("a vault's chest", |f| {
            f.level.chests.keys().any(|p| f.stamped[*p])
        }),
    ];
    let missing = cases.iter().filter(|(_, has)| !SWEPT.iter().any(has));
    let missing: Vec<&str> = missing.map(|(what, _)| *what).collect();
    assert!(missing.is_empty(), "{missing:?}");
}

const RULES: [Rule; 19] = [
    made_by_its_generator,
    valid,
    as_its_branch_asks,
    only_its_named_vaults,
    vaults_in_their_range,
    laid_right,
    shares_nothing,
    walled_in,
    few_special_rooms,
    rooms_apart,
    shunned,
    secrets_look_like_walls,
    few_secrets,
    traps_of_its_kinds,
    traps_out_of_the_way,
    shops_as_planned,
    cracks_at_hidden_caves,
    deep_only_in_caves,
    key_far_from_its_doors,
];

#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_rule_holds_for_many_seeds() {
    for from in (8..200).step_by(8) {
        let floors = sweep(&CONTENT, from..from + 8);
        for rule in RULES {
            holds(rule, &floors);
        }
    }
}

/// Every local area of every campaign's overworld (about 5,000) is made, with a way out (a walkable
/// rim cell joined to every arrival: its validation).
#[test]
#[ignore = "the long sweep: run weekly and by hand (#1514)"]
fn every_local_area_generates_with_a_way_out() {
    let mut made = 0;
    for campaign in CONTENT.campaigns() {
        let map = CONTENT.overworld_of(&campaign.id);
        for p in map.iter().flat_map(|m| m.terrain.iter()).map(|(p, _)| p) {
            let id = crate::content::local_area_id(p);
            if CONTENT.local_area(&campaign.id, &id).is_none() {
                continue;
            }
            for seed in 1..4 {
                let level = generate(&CONTENT, (&campaign.id, seed), &id, None);
                assert!(level.is_ok(), "{id} seed {seed}: {level:?}");
                made += 1;
            }
        }
    }
    assert!(made > 1000, "{made}");
}

/// The same seed gives the same floor, map and all that lies and stands on it, on every branch.
#[test]
fn every_floor_is_the_same_made_twice() {
    for f in SWEPT.iter().filter(|f| f.seed == 0) {
        let campaign = f.def.campaign.as_deref().unwrap_or("showcase");
        let again = make(&CONTENT, (campaign, f.seed), (&f.level.id, 0));
        assert!(again.level == f.level, "{}", f.level.id);
    }
}

/// Where the chance of a special room is sure, every floor makes as many as its odds allow, but
/// a castle's roof, which holds none (`castle/roof.rs`), and, on the land, a mine's gallery and
/// an endless branch's entrance, whose few rooms may have no fit one.
#[test]
fn a_sure_chance_fills_every_floor_with_special_rooms() {
    static SURE: LazyLock<Content> = LazyLock::new(|| {
        let mut files = ContentFiles::builtin();
        files.flatten_table("room_effects");
        files.edit_table("room_effects", |text| {
            text.replace("\nchance = 33\n", "\nchance = 100\n")
        });
        Content::load(&files).expect("fixture content")
    });
    let mut sure = 0;
    for f in &sweep(&SURE, 0..3) {
        let odds = &f.plan.room_odds;
        let mines = f.plan.generator.kind() == GeneratorKind::Mines;
        let few = f.depth == 0 && (mines || f.def.endless.is_some());
        if odds.chance < 100 || f.def.is_roof(f.depth) || few {
            continue;
        }
        let rooms = drawn_rooms(&SURE, &f.level).count();
        assert_eq!(
            rooms,
            usize::from(odds.per_level),
            "{} {}",
            f.level.id,
            f.seed
        );
        sure += 1;
    }
    assert!(sure > 0);
}
