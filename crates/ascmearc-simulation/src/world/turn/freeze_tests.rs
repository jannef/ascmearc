//! Freezing and the shift on thaw (`docs/design/continuous-world.md` §5.3, §5.4, §13 O11): a
//! chunk out of focus keeps its moments still, and comes back as it was.
//!
//! The fixture is a row of five grass chunks ((0, 1) to (4, 1)) anchored on (2, 1), the player in
//! its middle; chunk (3, 1) is a floor of Lytelscræf's (its spawner), under a roof, so the
//! weather (a function of the clock) never reaches its fire. Its every timed thing lies far from
//! the others: a fire, a burning arrow, a smoke cloud, a rising with no corpse to take, blood
//! and char, a rotting corpse, and two creatures that never act (a summon whose stay ends, one
//! risen with a status, a shield, and a sleeping rage). No random draw keyed by the clock
//! reaches any of it, so a run a day later makes the same events at the same moments.

use crate::chunk::{CHUNK, Chunk};
use crate::geom::Pos;
use crate::test_support::{chunked_run_now, run, stand_at};
use crate::time::{Duration, GameTime};
use crate::world::{ActorId, Ally, AllySource, Order, Rising, Shield, World, Zone};

/// The chunk that freezes.
const FROZEN: Chunk = Chunk::new(3, 1);
/// The fixture's anchor, in whose focus [`FROZEN`] is.
const ANCHOR: Chunk = Chunk::new(2, 1);
/// A day, a frozen chunk's time away.
const DAY: Duration = Duration::hours(24);

/// A cell of chunk `c`, `dx` and `dy` into it.
fn cell(c: Chunk, dx: i32, dy: i32) -> Pos {
    let o = c.origin();
    Pos::new(o.x + dx, o.y + dy)
}

/// What lies where in [`FROZEN`] (module docs): the fire's cell first.
fn fire_cell() -> Pos {
    cell(FROZEN, 40, 60)
}

/// The row, the player in the anchor's middle, only [`FROZEN`] with a spawner, under a roof.
fn row() -> World {
    let ids: Vec<String> = (0..5).map(|x| format!("local:{x},1")).collect();
    let places: Vec<(Chunk, &str)> = (0..5)
        .map(|x| {
            let c = Chunk::new(x, 1);
            (
                c,
                if c == FROZEN {
                    "lytelscraef:1"
                } else {
                    ids[x as usize].as_str()
                },
            )
        })
        .collect();
    let mut w = chunked_run_now(&places, cell(ANCHOR, 60, 60));
    let level = w.state.current_mut();
    level.anchor = Some(ANCHOR);
    for (c, record) in &mut level.chunks {
        if *c == FROZEN {
            record.kind = crate::content::LevelKind::Dungeon;
        } else {
            record.spawner = None;
        }
    }
    w
}

/// A rat at `p` on the current level that never acts.
fn still_rat(w: &mut World, p: Pos) -> ActorId {
    let spawn = crate::content::CreatureSpawn {
        creature: w.content().creature_id("rat").expect("a rat"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let id = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&id).expect("the rat").energy = -1_000_000_000;
    id
}

/// The fixture's timed things in [`FROZEN`] (module docs), from now; the two creatures.
fn fill(w: &mut World) -> [ActorId; 2] {
    let (now, me) = (w.state.time, w.state.player);
    let at = |s: u64| now + Duration::seconds(s);
    w.catch_fire(&[fire_cell()]);
    let content = w.content.clone();
    let rat = content.creature_id("rat").expect("rat");
    let corpse = content.corpse_of(rat).expect("a corpse");
    let light = content.light_id("torch").expect("a torch's light");
    let level = w.state.current_mut();
    let until = at(60);
    level
        .fires
        .insert(cell(FROZEN, 95, 40), crate::world::Fire { light, until });
    level.zones.push(Zone {
        kind: crate::content::ZoneKind::Smoke,
        cells: [cell(FROZEN, 90, 20), cell(FROZEN, 91, 20)].into(),
        until: at(90),
        by: me,
        harm: 0,
        light: None,
        spell: None,
    });
    level.risings.push(Rising {
        at: at(120),
        pos: cell(FROZEN, 90, 100),
        from: rat,
        into: rat,
    });
    let stain = crate::blood::Stain {
        amount: 3,
        color: crate::color::Rgb::new(120, 0, 0),
        spilled: now,
        faces: 0,
    };
    level.blood.insert(cell(FROZEN, 100, 60), stain);
    level.scorch.insert(cell(FROZEN, 101, 60), stain);
    level.set_pile(
        cell(FROZEN, 100, 90),
        vec![crate::object::Stack::corpse(corpse, now)],
    );
    let spawner = (level.chunks.get_mut(&FROZEN))
        .and_then(|r| r.spawner.as_mut())
        .expect("a spawner");
    spawner.at = at(100_000);
    let summon = still_rat(w, cell(FROZEN, 110, 10));
    let ally = Ally {
        master: me,
        source: AllySource::Summoned { spell: None },
        order: Order::default(),
        retinue: false,
        until: Some(at(150)),
        rooted: false,
    };
    w.state.actors.set_ally(&w.content, summon, Some(ally));
    let risen = still_rat(w, cell(FROZEN, 110, 110));
    let silenced = content.status_id("silenced").expect("silenced");
    let def = content.status(silenced);
    let rat = w.state.actors.get_mut(&risen).expect("the rat");
    rat.edit(&content).effects.add(silenced, def, 3, None);
    rat.rare_mut().risen = Some(at(200));
    rat.rare_mut().rage_sleeps = Some(at(40));
    rat.rare_mut().shield = Some(Shield {
        hp: 5,
        until: at(70),
    });
    [summon, risen]
}

/// Seconds from now to `t`.
fn rel(w: &World, t: GameTime) -> i64 {
    t.seconds() as i64 - w.state.time.seconds() as i64
}

/// Everything timed in [`FROZEN`] and the fixture's creatures, every moment counted from now:
/// what a run there has made of it.
fn seen(w: &World, rats: [ActorId; 2]) -> Vec<String> {
    let level = w.state.current();
    let inside = |p: &Pos| Chunk::of(*p) == FROZEN;
    let mut out = Vec::new();
    for (p, b) in level.burning.iter().filter(|(p, _)| inside(p)) {
        out.push(format!("burning {p:?} {:?} {}", b.from, rel(w, b.lit)));
    }
    for (p, t) in level.catching.iter().filter(|(p, _)| inside(p)) {
        out.push(format!("catching {p:?} {}", rel(w, *t)));
    }
    for (t, p) in level.burn_due.iter().filter(|(_, p)| inside(p)) {
        out.push(format!("due {p:?} {}", rel(w, *t)));
    }
    let f = fire_cell();
    for y in f.y - 30..=f.y + 30 {
        for x in f.x - 30..=f.x + 30 {
            let p = Pos::new(x, y);
            out.push(format!("terrain {p:?} {:?}", level.terrain_at(p)));
        }
    }
    for (p, fire) in level.fires.iter().filter(|(p, _)| inside(p)) {
        out.push(format!("fire {p:?} {}", rel(w, fire.until)));
    }
    for z in level.zones.iter().filter(|z| z.cells.iter().any(inside)) {
        out.push(format!(
            "zone {:?} {:?} {}",
            z.kind,
            z.cells,
            rel(w, z.until)
        ));
    }
    for r in level.risings.iter().filter(|r| inside(&r.pos)) {
        out.push(format!("rising {:?} {}", r.pos, rel(w, r.at)));
    }
    for p in [cell(FROZEN, 100, 60), cell(FROZEN, 101, 60)] {
        let stains = [level.blood.get(&p), level.scorch.get(&p)];
        for s in stains.into_iter().flatten() {
            out.push(format!("stain {p:?} {} {}", s.amount, rel(w, s.spilled)));
        }
    }
    for (p, pile) in level.objects.iter().filter(|(p, _)| inside(p)) {
        for s in pile {
            let died = s.died().map(|d| rel(w, d));
            out.push(format!("pile {p:?} {:?} {died:?}", s.object));
        }
    }
    let spawner = level.chunks[&FROZEN].spawner.as_ref().expect("a spawner");
    out.push(format!("spawner {}", rel(w, spawner.at)));
    for id in rats {
        let Some(a) = w.state.actors.get(&id) else {
            out.push(format!("{id:?} gone"));
            continue;
        };
        let until = a
            .rare()
            .ally
            .as_ref()
            .and_then(|x| x.until)
            .map(|t| rel(w, t));
        let shield = a.rare().shield.map(|s| (s.hp, rel(w, s.until)));
        out.push(format!(
            "{id:?} {:?} {} {:?} ally {until:?} risen {:?} rage {:?} shield {shield:?}",
            a.pos,
            a.hp,
            a.effects,
            a.rare().risen.map(|t| rel(w, t)),
            a.rare().rage_sleeps.map(|t| rel(w, t)),
        ));
    }
    out
}

/// The fixture filled, [`FROZEN`] frozen, `away` passed, then thawed: what each of 50 turns of
/// waiting makes of it.
fn frozen_for(away: Duration) -> Vec<Vec<String>> {
    let mut w = row();
    let rats = fill(&mut w);
    w.freeze_chunk("world:0", FROZEN);
    w.state.time += away;
    assert!(w.thaw_chunk("world:0", FROZEN), "it was frozen");
    (0..50)
        .map(|_| {
            run(&mut w, "wait");
            seen(&w, rats)
        })
        .collect()
}

#[test]
fn a_chunk_frozen_a_day_then_run_50_turns_makes_the_same_events_as_one_frozen_for_no_time() {
    let (day, none) = (frozen_for(DAY), frozen_for(Duration::ZERO));
    // The fixture's events come in the turns run: the summon and the risen go, the zone fades,
    // the fire spreads.
    assert_ne!(none.first(), none.last());
    for (turn, (a, b)) in day.iter().zip(&none).enumerate() {
        assert_eq!(a, b, "turn {turn}");
    }
}

/// The fixture anchored a chunk west, so [`FROZEN`] is out of focus, frozen, and a fire lit on
/// the edge of its western neighbour, in focus, so a cell of [`FROZEN`] is beside it: the cell
/// beside, across the line. The player stands where the anchor's next move brings it back.
fn fire_at_the_line() -> (World, Pos) {
    let mut w = row();
    w.state.current_mut().anchor = Some(Chunk::new(1, 1));
    w.freeze_chunk("world:0", FROZEN);
    let burning = cell(ANCHOR, CHUNK - 1, 60);
    w.catch_fire(&[burning]);
    assert!(w.state.current().is_burning(burning));
    (w, cell(FROZEN, 0, 60))
}

#[test]
fn fire_beside_a_frozen_chunk_gives_it_no_catch_moment() {
    let (w, beside) = fire_at_the_line();
    assert_eq!(w.state.current().catching.get(&beside), None);
}

#[test]
fn on_thaw_a_cell_beside_fire_across_the_line_starts_its_wait_then() {
    let (mut w, beside) = fire_at_the_line();
    w.state.time += Duration::seconds(5);
    w.refocus();
    assert_eq!(w.state.current().anchor, Some(ANCHOR));
    let grass = w.content().terrain_id("grass").expect("grass");
    let burn = w.content().terrain(grass).burn.expect("grass burns");
    let wait = u64::from(burn.catch.under(w.weather_over(beside)));
    let due = w.state.time + Duration::seconds(wait);
    assert_eq!(w.state.current().catching.get(&beside), Some(&due));
}

#[test]
fn a_chunk_stored_while_frozen_and_loaded_back_shifts_as_one_kept_loaded() {
    let thawed = |stored: bool| {
        let mut w = row();
        let rats = fill(&mut w);
        w.freeze_chunk("world:0", FROZEN);
        if stored {
            let level = w.state.current_mut();
            assert!(level.store(FROZEN, None));
            assert!(level.unstore(FROZEN, None));
        }
        w.state.time += DAY;
        assert!(w.thaw_chunk("world:0", FROZEN));
        seen(&w, rats)
    };
    let mut never = row();
    let rats = fill(&mut never);
    let unfrozen = seen(&never, rats);
    assert_eq!(thawed(true), unfrozen);
    assert_eq!(thawed(false), unfrozen);
}

#[test]
fn the_anchors_move_freezes_a_chunk_it_leaves_out_of_focus() {
    let mut w = row();
    let rats = fill(&mut w);
    let now = w.state.time;
    // Sixty cells into (1, 1): more than H outside the anchor, so it moves there.
    stand_at(&mut w, cell(Chunk::new(1, 1), 60, 60));
    w.refocus();
    assert_eq!(w.state.current().anchor, Some(Chunk::new(1, 1)));
    assert_eq!(w.state.current().chunks[&FROZEN].frozen_at, Some(now));
    for id in rats {
        assert_eq!(w.state.actors[&id].frozen_at, Some(now), "{id:?}");
    }
}

#[test]
fn the_anchors_move_thaws_a_frozen_chunk_it_brings_into_focus() {
    let mut w = row();
    fill(&mut w);
    w.state.current_mut().anchor = Some(Chunk::new(1, 1));
    w.freeze_chunk("world:0", FROZEN);
    w.state.time += DAY;
    stand_at(&mut w, cell(ANCHOR, 60, 60));
    w.refocus();
    assert_eq!(w.state.current().anchor, Some(ANCHOR));
    assert_eq!(w.state.current().chunks[&FROZEN].frozen_at, None);
}

#[test]
fn a_run_saved_with_a_frozen_chunk_goes_on_as_the_run_not_saved() {
    let mut w = row();
    fill(&mut w);
    w.freeze_chunk("world:0", FROZEN);
    w.state.time += DAY;
    // A turn, so what the player sees is remembered, as a load remembers it (the fixture, made
    // by hand, has not looked yet).
    run(&mut w, "wait");
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content().clone()).expect("loads");
    assert_eq!(loaded.state_hash(), w.state_hash());
    for w in [&mut w, &mut loaded] {
        assert!(w.thaw_chunk("world:0", FROZEN));
        run(w, "wait*10");
    }
    assert_eq!(loaded.state_hash(), w.state_hash());
}

/// The fixture anchored a chunk west, so [`FROZEN`] is out of focus and frozen; the cell on the
/// edge of focus beside it, its western neighbour's.
fn at_the_line() -> (World, Pos) {
    let mut w = row();
    w.state.current_mut().anchor = Some(Chunk::new(1, 1));
    w.freeze_chunk("world:0", FROZEN);
    (w, cell(ANCHOR, CHUNK - 1, 60))
}

#[test]
fn a_bolt_stops_at_a_frozen_chunks_line() {
    let (w, edge) = at_the_line();
    let from = Pos::new(edge.x - 3, edge.y);
    let path = w.bolt_line(from, Pos::new(edge.x + 5, edge.y), 10);
    assert_eq!(path.last(), Some(&edge), "{path:?}");
}

#[test]
fn a_fire_zone_at_the_focus_edge_leaves_the_frozen_side_as_it_was() {
    let (mut w, edge) = at_the_line();
    run(&mut w, &format!("zone:fire@{},{},3", edge.x, edge.y));
    let level = w.state.current();
    let inside = |p: &Pos| Chunk::of(*p) == FROZEN;
    assert!(
        level.burning.keys().any(|p| !inside(p)),
        "it burns in focus"
    );
    assert!(!level.burning.keys().any(inside));
    assert!(!level.catching.keys().any(inside));
    assert!(!level.scorch.keys().any(inside));
    assert!(!level.zones.iter().any(|z| z.cells.iter().any(inside)));
}
