//! What an effect changes is drawn as it was until the effect strikes: a wall blasted open, grass
//! set alight, a zone laid, a creature summoned or teleported, and the light of them all.
//!
//! One rule, on the turn's one clock ([`moments`]): the cells a spell reaches or a death is on and
//! those beside them, and a wall, a door, or a chest that breaks, stay as they were drawn until
//! their event strikes, the last one that names them. When the player stood still, a cell that
//! comes into sight or goes out of it changed through one of these, and waits for the last strike;
//! and all light stays until the first, so that a torch goes out with its bearer. For a death's
//! blow neither waits longer than [`LONGEST`].
//! Creatures that appear, and lights, wait as the cell they are on does; one that jumped stays
//! where it was until its event falls.
//!
//! Only the picture waits, and only what the last turn drew is shown again, so nothing is known
//! early. New input shows everything as it is: what it finds waiting does not wait again. With
//! `motion` off nothing waits.

use super::dying::Dying;
use super::missiles::Missiles;
use super::moments;
use super::motion::Motion;
use super::presentation::Beat;
use crate::client::watch::Tracked;
use crate::game::Game;
use crate::looks::Looks;
use crate::render::Effects;
use crate::render::console::Picture;
use crate::render::grid::MapGrid;
use crate::render::lighting::{VisualLight, WasLit};
use ascmearc_simulation::content::{ObjectId, TerrainId};
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::{Dir, Event, Pos};
use glam::{IVec2, UVec2};
use std::collections::{BTreeMap, BTreeSet};

/// A cell drawn as the last turn left it.
#[derive(Debug, Clone)]
pub struct HeldCell {
    pub at: Pos,
    /// The visual time it is shown as it is.
    until: f32,
    picture: Picture,
    /// Its terrain, if the free-glyph layer drew it.
    free: Option<TerrainId>,
    /// Its bytes of the solid cells' field ([`solid_bytes`]).
    solid: [u16; 6],
    pub light: WasLit,
}

/// The longest that a death's blow keeps the light, and who comes into sight, waiting, in seconds
/// after the turn began: no danger stays unseen for a long flight or a big fight.
const LONGEST: f32 = 0.5;

/// What waits for its strike ([`MapGrid::held`]) beside the creatures ([`Motion`]).
#[derive(Debug, Default)]
pub struct Held {
    /// By position.
    pub cells: Vec<HeldCell>,
    /// The new sources of light, by their keys, not lit until the visual time beside each.
    lights: Vec<(u64, f32)>,
    /// The visual time all light stays as it was until: the first strike, if the player stood still.
    pub light_until: Option<f32>,
    /// What lies on the map but is not there yet, one stack each: what a missile on its way will
    /// lie as, what a death left ([`Dying::left`]).
    pub things: Vec<(Pos, ObjectId)>,
}

impl Held {
    /// How much waits: what is made from it is made again when that changes within a turn.
    pub fn count(&self) -> usize {
        self.cells.len() + self.lights.len()
    }

    /// The top of the pile at `p` as the map shows it, without the [`Held::things`].
    pub fn top<'a>(&self, view: &PerceptionView<'a>, p: Pos) -> Option<&'a Stack> {
        top_but(view.objects(p), p, &self.things)
    }

    /// Whether the source of light `key` is not lit yet.
    pub fn is_dark(&self, key: u64) -> bool {
        self.lights.iter().any(|l| l.0 == key)
    }
}

/// The top of `pile` at `p` but for one stack of each of `things` there.
fn top_but<'a>(pile: &'a [Stack], p: Pos, things: &[(Pos, ObjectId)]) -> Option<&'a Stack> {
    let mut skip: Vec<ObjectId> = (things.iter())
        .filter(|(q, _)| *q == p)
        .map(|e| e.1)
        .collect();
    pile.iter()
        .find(|s| match skip.iter().position(|o| *o == s.object) {
            Some(i) => {
                skip.swap_remove(i);
                false
            }
            None => true,
        })
}

/// Whether the cell at `p` is drawn as it was.
pub(super) fn waits(held: &[HeldCell], p: Pos) -> bool {
    held.binary_search_by_key(&p, |c| c.at).is_ok()
}

/// Reads a new turn, before the map is drawn anew: what its effects changed waits.
pub(super) fn track(
    game: &Tracked<Game>,
    looks: &Looks,
    beat: &Beat,
    effects: &Effects,
    (grid, light): (&mut MapGrid, &VisualLight),
    (motion, dying): (&mut Motion, &Dying),
) {
    let (now, start) = (beat.now, beat.start);
    grid.held.cells.retain(|c| c.until > now);
    grid.held.lights.retain(|l| l.1 > now);
    grid.held.light_until = grid.held.light_until.filter(|&t| t > now);
    if !beat.changed {
        return;
    }
    let light_waited = grid.held.light_until.take().is_some();
    let waited: BTreeSet<Pos> = grid.held.cells.drain(..).map(|c| c.at).collect();
    let dark = std::mem::take(&mut grid.held.lights);
    // What was drawn last is the turn just before this one's, or there is no picture to hold.
    if !beat.next || !effects.motion {
        return;
    }
    let events = &game.last_outcome.events;
    let player = game.world.player_id();
    let mut still = true;
    for event in events {
        match *event {
            Event::LevelChanged { .. } => return,
            Event::ActorMoved { actor, from, to } if actor == player => {
                if from.chebyshev(to) > 1 {
                    return;
                }
                still = false;
            }
            _ => {}
        }
    }

    let view = game.world.perception();
    let (mut struck, mut last) = (BTreeMap::new(), now);
    // When a cell that no event names shows, and where something died.
    let (mut others, mut fallen) = (now, BTreeSet::new());
    let moments = moments::moments(looks, events, true);
    for (event, moment) in events.iter().zip(moments) {
        let lands = start + moment.lands;
        match event {
            Event::Spell { cells, .. } => {
                for &p in cells {
                    struck.insert(p, lands);
                    struck.extend(Dir::ALL.map(|d| (p.step(d), lands)));
                }
            }
            // What it drops falls there or beside it.
            &Event::Died { at, .. } => {
                struck.insert(at, lands);
                fallen.insert(at);
                // A corpse beside it does not wait for this blow too.
                let beside = Dir::ALL.map(|d| at.step(d)).into_iter();
                struck.extend(beside.filter(|p| !fallen.contains(p)).map(|p| (p, lands)));
                last = lands;
                others = others.max(lands.min(start + LONGEST));
                continue;
            }
            Event::WallBroken { pos, .. }
            | Event::DoorBroken { pos, .. }
            | Event::ChestBroken { pos } => {
                struck.insert(*pos, lands);
            }
            &Event::ActorMoved { actor, from, to } => {
                if from.chebyshev(to) > 1 {
                    // Where the player did not see it, it is not shown.
                    motion.wait(actor, Some(from).filter(|&p| light.lit(p)), lands);
                }
                continue;
            }
            _ => continue,
        }
        (last, others) = (lands, lands);
    }
    if last <= now {
        return;
    }
    let first = (struck.values().copied()).fold(last.min(start + LONGEST), f32::min);
    // The next key shows the light too.
    grid.held.light_until = Some(first).filter(|&t| still && !light_waited && t > now);
    // When what is new at `p` shows.
    let shows = |p: Pos| (struck.get(&p).copied()).unwrap_or(if still { others } else { now });

    for y in 0..grid.console.rows() as i32 {
        for x in 0..grid.console.cols() as i32 {
            let p = Pos::new(grid.level_origin.x + x, grid.level_origin.y + y);
            let turned = light.lit(p) != view.is_visible(p);
            let until = match struck.get(&p) {
                // One the player only now walked into sight of was not seen before.
                Some(&t) if still || light.lit(p) => t,
                None if still && turned => others,
                _ => continue,
            };
            if until > now
                && !waited.contains(&p)
                && let Some((picture, light)) = grid.console.picture(x, y).zip(light.was(p))
            {
                let free = grid.free_terrain.iter().find(|f| f.0 == p).map(|f| f.1);
                let solid = solid_bytes(grid, p, None);
                let cell = HeldCell {
                    at: p,
                    until,
                    picture,
                    free,
                    solid,
                    light,
                };
                grid.held.cells.push(cell);
            }
        }
    }
    grid.held.cells.sort_by_key(|c| c.at);

    for source in view.light_sources() {
        if let Some(p) = source.pos()
            && !source.is_flash()
            && !(light.has(source.key) || dark.iter().any(|l| l.0 == source.key))
            && shows(p) > now
        {
            grid.held.lights.push((source.key, shows(p)));
        }
    }
    let walked =
        |id| (events.iter()).any(|e| matches!(e, Event::ActorMoved { actor, .. } if *actor == id));
    for a in view.actors() {
        // One that walked onto a cell in sight all along is no effect's doing.
        if !dying.saw(a.id) && !(walked(a.id) && light.lit(a.pos)) {
            motion.wait(a.id, None, shows(a.pos));
        }
    }
}

/// Says anew what is not there yet ([`Held::things`]).
pub(super) fn hold_things(
    grid: &mut MapGrid,
    view: &PerceptionView<'_>,
    missiles: &Missiles,
    dying: &Dying,
    now: f32,
) {
    // What joins a stack hides none of it.
    let alone = |&(p, object): &(Pos, ObjectId)| {
        let mut pile = view.objects(p).iter();
        pile.any(|s| s.object == object && s.count == 1)
    };
    let arriving = missiles.arriving(now).into_iter().filter(alone);
    grid.held.things = arriving.chain(dying.left(now)).collect();
}

/// Puts the cells that wait back as they were, once the map is drawn as it is.
pub(super) fn put_back(grid: &mut MapGrid) {
    let held = std::mem::take(&mut grid.held.cells);
    for c in &held {
        let at = grid.to_console(c.at);
        grid.console.put_back(at.x, at.y, &c.picture);
        grid.free_terrain.retain(|f| f.0 != c.at);
        grid.free_terrain.extend(c.free.map(|t| (c.at, t)));
        solid_bytes(grid, c.at, Some(c.solid));
    }
    grid.solid_sent &= held.is_empty();
    grid.held.cells = held;
}

/// What the solid cells' field says of `p` (whether it is solid, its air, what it casts, its
/// heat), after setting it to `to`, if given; 0 for what the field leaves out.
fn solid_bytes(grid: &mut MapGrid, p: Pos, to: Option<[u16; 6]>) -> [u16; 6] {
    let Some(solid) = &mut grid.solid else {
        return [0; 6];
    };
    let at = IVec2::new(p.x, p.y) - grid.level_origin + UVec2::from(solid.before).as_ivec2();
    if !(0..solid.size[0] as i32).contains(&at.x) || at.y < 0 {
        return [0; 6];
    }
    let i = (at.y * solid.size[0] as i32 + at.x) as usize;
    let mut out = [0; 6];
    let bytes = [
        &mut solid.cells,
        &mut solid.air,
        &mut solid.casts,
        &mut solid.height_noise,
        &mut solid.heat,
    ];
    for (n, field) in bytes.into_iter().enumerate() {
        if let Some(byte) = field.get_mut(i) {
            *byte = to.map_or(*byte, |to| to[n] as u8);
            out[n] = (*byte).into();
        }
    }
    if let Some(word) = solid.air_spread.get_mut(i) {
        *word = to.map_or(*word, |to| to[5]);
        out[5] = *word;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Client;
    use crate::frontend::InputEvent;
    use crate::render::console::Cell;
    use crate::test_support::LOOKS;
    use ascmearc_simulation::content::Content;
    use ascmearc_simulation::{Action, SpellShape};
    use clap::Parser;
    use std::sync::Arc;

    /// A client on `scenario`, its first frame shown.
    fn client(scenario: &str, flags: &[&str]) -> Client {
        client_in(crate::test_support::CONTENT.clone(), scenario, flags)
    }

    fn client_in(content: Arc<Content>, scenario: &str, flags: &[&str]) -> Client {
        let world =
            ascmearc_simulation::World::new(content.clone(), scenario, None).expect("a run");
        let args = ["ascmearc", "--capture", "shot.png"];
        let args = crate::cli::Args::parse_from(args.iter().chain(flags));
        let run = Game::from_world(world, "held".into());
        let mut client = Client::for_test(&args, content, Some(run));
        let (size, scale) = ([1920, 1080], 1.0);
        client.frame(&[InputEvent::Resized { size, scale }], 0.0);
        client
    }

    fn apply(client: &mut Client, action: &str) {
        let action: Action = action.parse().expect("an action");
        client.run_mut().expect("a run").apply(&action);
    }

    /// What the map draws at `p`.
    fn drawn(client: &Client, p: Pos) -> Option<Cell> {
        let grid = client.map_grid();
        let at = grid.to_console(p);
        grid.console.cells()[(at.y * grid.console.cols() as i32 + at.x) as usize]
    }

    /// The last strike of the last turn, in seconds after it began.
    fn strike(client: &Client) -> f32 {
        let run = client.run().expect("a run");
        let moments = moments::moments(&LOOKS, &run.last_outcome.events, true);
        moments.iter().fold(0.0, |last, m| m.lands.max(last))
    }

    /// The trap hall as a kobold walks into the fireball that breaks the pillars beside it, the
    /// turn not shown yet: each pillar with how it was drawn before.
    fn blast(flags: &[&str]) -> (Client, Vec<(Pos, Option<Cell>)>) {
        let mut client = client("traps", flags);
        for _ in 0..40 {
            client.frame(&[], 1.0);
            apply(&mut client, "wait");
            let events = &client.run().expect("a run").last_outcome.events;
            let broken: Vec<_> = (events.iter())
                .filter_map(|e| match *e {
                    Event::WallBroken { pos, .. } => Some((pos, drawn(&client, pos))),
                    _ => None,
                })
                .collect();
            if !broken.is_empty() {
                return (client, broken);
            }
        }
        panic!("the fireball breaks a pillar");
    }

    #[test]
    fn a_blasted_wall_stands_until_the_strike() {
        let (mut client, walls) = blast(&[]);
        let strikes = strike(&client);
        assert!(strikes > 0.0);
        let stand = |client: &Client| walls.iter().all(|&(p, was)| drawn(client, p) == was);
        let fallen = |client: &Client| walls.iter().all(|&(p, was)| drawn(client, p) != was);
        client.frame(&[], 0.0);
        assert!(stand(&client), "as the turn begins");
        client.frame(&[], strikes * 0.9);
        assert!(stand(&client), "just before the strike");
        client.frame(&[], strikes * 0.2);
        assert!(fallen(&client), "rubble once it struck");

        let (mut client, _) = blast(&[]);
        client.frame(&[], 0.0);
        apply(&mut client, "wait");
        client.frame(&[], 0.0);
        assert!(fallen(&client), "the next key shows it");

        let (mut client, _) = blast(&["--reduced-effects"]);
        client.frame(&[], 0.0);
        assert!(fallen(&client), "at once without motion");
    }

    /// A run's first frame, or one that shows more than one action, has no picture of the turn
    /// just before to hold: it shows everything, whoever stands there too.
    #[test]
    fn nothing_waits_that_was_not_drawn_just_before() {
        let content = crate::test_support::CONTENT.clone();
        let world = ascmearc_simulation::World::new(content.clone(), "traps", None).expect("a run");
        let mut run = Game::from_world(world, "held".into());
        let blasts = |run: &Game| {
            let events = &run.last_outcome.events;
            events.iter().any(|e| matches!(e, Event::WallBroken { .. }))
        };
        while !blasts(&run) {
            run.apply(&"wait".parse().expect("an action"));
        }
        let args = crate::cli::Args::parse_from(["ascmearc", "--capture", "shot.png"]);
        let mut client = Client::for_test(&args, content, Some(run));
        assert!(strike(&client) > 0.0);
        let (size, scale) = ([1920, 1080], 1.0);
        client.frame(&[InputEvent::Resized { size, scale }], 0.0);
        let seen = client.run().expect("a run").world.perception().actors();
        let stands = |p| client.map_grid().gives_way.contains(p);
        assert!(seen.iter().all(|a| stands(&a.pos)));
    }

    /// What a death left is not drawn before its blow lands, one stack per entry and only on
    /// its own cell: the pile's other stacks, the same object's older stack included, are.
    #[test]
    fn what_a_death_left_is_held_back_and_nothing_else() {
        let (corpse, dagger) = (ObjectId(7), ObjectId(2));
        let at = Pos::new(5, 6);
        let pile = [Stack::one(corpse), Stack::one(dagger), Stack::one(corpse)];
        let top = |left: &[(Pos, ObjectId)]| top_but(&pile, at, left).map(|s| s.object);
        assert_eq!(top(&[]), Some(corpse));
        assert_eq!(top(&[(at, corpse)]), Some(dagger));
        assert_eq!(top(&[(at, corpse), (at, dagger)]), Some(corpse));
        let all = [(at, corpse), (at, dagger), (at, corpse)];
        assert_eq!(top(&all), None);
        assert_eq!(
            top(&[(Pos::new(4, 6), corpse)]),
            Some(corpse),
            "another cell's"
        );
    }

    /// A kobold's torch, fallen on its cell or beside it: neither its glow, its embers, nor its
    /// light is there before the blow that kills it lands, nor does the kobold's own go out.
    #[test]
    fn a_fallen_torch_waits_for_the_blow() {
        // Alone with it in the dark: no other's blow or death is in the turn.
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/pit.toml",
            "name = \"Pit\"\nambient = [0, 0, 0, 0]\nmap = '''\n\
             #######\n#.....#\n#..k..#\n#.@...#\n#.....#\n#######\n'''\n[legend]\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
             \"k\" = { terrain = \"floor\", creature = \"kobold\" }\n",
        );
        let scenario = "name = \"Pit\"\nstart_level = \"pit\"\nhp = 500\n";
        files.insert("scenarios/pit.toml", scenario);
        let content = Content::load(&files).expect("it loads");
        let mut client = client_in(content.into(), "pit", &[]);
        let kobold = Pos::new(3, 2);
        let torch = crate::test_support::CONTENT.object_id("burning_torch");
        let torch = torch.expect("a torch");
        let mut emitters = Vec::new();
        for _ in 0..200 {
            let frame = client.frame(&[], 1.0);
            emitters = frame.particles.emitters.unwrap_or(emitters);
            apply(&mut client, "move:NE");
            let run = client.run().expect("a run");
            let died = |e: &Event| matches!(e, Event::Died { .. });
            if run.last_outcome.events.iter().any(died) {
                break;
            }
        }
        let view = client.run().expect("a run").world.perception();
        let mut around = Dir::ALL.map(|d| kobold.step(d)).to_vec();
        around.push(kobold);
        let lies = |p: &Pos| view.objects(*p).iter().any(|s| s.object == torch);
        let at = around.into_iter().find(lies).expect("its torch");
        let mut shown = |client: &mut Client, dt| {
            let frame = client.frame(&[], dt);
            emitters = (frame.particles.emitters).unwrap_or(std::mem::take(&mut emitters));
            let light = frame.light_params;
            let center = [at.x - light.origin[0], at.y - light.origin[1]].map(|c| c as f32 + 0.5);
            let grid = client.map_grid();
            let c = grid.to_console(at);
            let cols = grid.console.cols() as i32;
            [
                grid.console.glow()[(c.y * cols + c.x) as usize] > 0,
                emitters
                    .iter()
                    .any(|e| e.origin == [at.x as f32, at.y as f32]),
                (light.lights.iter()).any(|l| !l.soft && l.at == center && l.fade > 0.0),
                frame.light.is_some(),
            ]
        };
        let lands = strike(&client);
        assert_eq!(shown(&mut client, 0.0), [false; 4]);
        assert_eq!(shown(&mut client, lands * 0.9), [false; 4]);
        assert_eq!(shown(&mut client, 1.0), [true; 4]);
    }

    /// Two deaths side by side, the second by an arrow a second on its way, told of a turn in
    /// which a kobold comes into sight: neither the kobold, the light, nor the first corpse waits
    /// for that arrow (the kobold no longer than [`LONGEST`]); the next key shows the light.
    #[test]
    fn a_long_flight_holds_back_only_what_it_strikes() {
        let mut client = client("arena", &[]);
        client.frame(&[], 1.0);
        let kobold = Pos::new(21, 17);
        let fallen = [Pos::new(23, 17), Pos::new(24, 17)];
        // Killed by an arrow from `cells` away.
        let killed = |at: Pos, cells: i32| {
            let shot = Event::Missile {
                object: ObjectId(0),
                from: Some(Pos::new(at.x + cells, at.y)),
                path: (0..cells).rev().map(|x| Pos::new(at.x + x, at.y)).collect(),
                end: ascmearc_simulation::MissileEnd::Struck,
            };
            let died = Event::Died {
                actor: ascmearc_simulation::world::ActorId(9999),
                at,
                of: None,
            };
            [shot, died, Event::ActionEnds]
        };
        let told = [killed(fallen[0], 3), killed(fallen[1], 30)].concat();
        let turn = |client: &mut Client, action| {
            apply(client, action);
            client.run_mut().expect("a run").last_outcome.events = told.clone();
        };
        // Whether the kobold, the light, and the two cells wait.
        let waiting = |client: &mut Client, dt| {
            client.frame(&[], dt);
            let grid = client.map_grid();
            let cells = fallen.map(|p| waits(&grid.held.cells, p));
            let kobold = !grid.gives_way.contains(&kobold);
            [kobold, grid.held.light_until.is_some(), cells[0], cells[1]]
        };
        turn(&mut client, "summon:kobold@21,17");
        assert_eq!(waiting(&mut client, 0.0), [true; 4]);
        assert_eq!(waiting(&mut client, 0.2), [true, false, false, true]);
        assert_eq!(waiting(&mut client, 0.31), [false, false, false, true]);

        turn(&mut client, "wait");
        assert!(waiting(&mut client, 0.0)[1]);
        turn(&mut client, "wait");
        assert!(
            !waiting(&mut client, 0.0)[1],
            "the next key shows the light"
        );
    }

    /// Who walks behind a wall is not seen until the wall is down, though they moved this turn.
    #[test]
    fn who_a_breach_reveals_waits_for_the_strike() {
        let mut client = client("courtyard", &[]);
        for action in [
            "wish:scroll_of_shatter",
            "identify",
            "goto:25,9",
            "wait",
            "wait",
        ] {
            apply(&mut client, action);
        }
        client.frame(&[], 1.0);
        let seen = |client: &Client| -> Vec<_> {
            let view = client.run().expect("a run").world.perception();
            view.actors().iter().map(|a| (a.id, a.pos)).collect()
        };
        let before = seen(&client);
        apply(&mut client, "read:b:25,4");
        let events = &client.run().expect("a run").last_outcome.events;
        let walked = |id| {
            (events.iter()).any(|e| matches!(e, Event::ActorMoved { actor, .. } if *actor == id))
        };
        let revealed: Vec<_> = (seen(&client).into_iter())
            .filter(|(id, _)| walked(*id) && before.iter().all(|b| b.0 != *id))
            .collect();
        assert!(!revealed.is_empty(), "the gardener walks behind the wall");
        let strikes = strike(&client);
        let stands = |client: &Client| {
            let cells = &client.map_grid().gives_way;
            revealed.iter().any(|(_, p)| cells.contains(p))
        };
        client.frame(&[], 0.0);
        assert!(!stands(&client), "as the turn begins");
        client.frame(&[], strikes * 1.1);
        assert!(stands(&client), "once it struck");
    }

    /// Said to be a burst's doing: grass set alight, a kobold called beside it, and another that
    /// jumped there. Neither the fire, its light, nor the kobolds' new places show until it
    /// strikes; the one that jumped out of smoke is not shown in it.
    #[test]
    fn a_fire_its_light_and_who_a_spell_moves_wait_for_the_strike() {
        let [fire, called, from, to] =
            [(14, 5), (15, 5), (17, 5), (15, 6)].map(|p| Pos::new(p.0, p.1));
        for smoke in [false, true] {
            let mut client = client("courtyard", &[]);
            apply(&mut client, "summon:kobold@15,6");
            if smoke {
                apply(&mut client, "zone:smoke@17,5,0");
            }
            client.frame(&[], 1.0);
            let view = client.run().expect("a run").world.perception();
            assert_eq!(view.smoke_face(from), smoke);
            let was = drawn(&client, fire);
            apply(&mut client, "summon:kobold@15,5");
            apply(&mut client, "zone:fire@14,5,0");
            let run = client.run_mut().expect("a run");
            run.applied -= 1; // both one action's doing
            let actor = run.world.perception().actor_at(to).expect("a kobold").id;
            let burst = Event::Spell {
                effect: "fireball".into(),
                origin: run.world.perception().viewer(),
                shape: SpellShape::Burst {
                    center: fire,
                    radius: 1,
                },
                cells: vec![fire],
                cast: None,
            };
            run.last_outcome.events = vec![burst, Event::ActorMoved { actor, from, to }];
            let strikes = strike(&client);

            // Whether the fire is drawn, burns, and lights, and who stands where.
            let shown = |client: &mut Client, dt| {
                let frame = client.frame(&[], dt);
                let light = frame.light_params;
                let at =
                    [fire.x - light.origin[0], fire.y - light.origin[1]].map(|c| c as f32 + 0.5);
                let lit = |l: &crate::frontend::PointLight| !l.soft && l.at == at && l.fade > 0.0;
                let stands = |p| client.map_grid().gives_way.contains(&p);
                (
                    drawn(client, fire) != was,
                    frame.burn.params.on,
                    light.lights.iter().any(lit),
                    [called, from, to].map(stands),
                )
            };
            let before = (false, false, false, [false, !smoke, false]);
            assert_eq!(shown(&mut client, 0.0), before);
            assert_eq!(shown(&mut client, strikes * 0.9), before);
            let after = (true, true, true, [true, false, true]);
            assert_eq!(shown(&mut client, strikes * 0.2), after);
        }
    }
}
