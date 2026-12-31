//! Reading scrolls: spell scrolls cast with the traps' rules, aimed by the
//! reader, whose kills are theirs; the scroll of identify; refusals that keep the scroll; deaths
//! by one's own scroll; loot; saves and replays.

use crate::action::{ReadTarget, SpellShape, parse_actions};
use crate::content::{Reading, SpellPurpose};
use crate::magic::{LootGrade, Rarity};
use crate::stats::Stat;
use crate::test_support::{
    act, affixed, builtin, gives, gives_stack, hp_lost, last, made, object, peek, refused_files,
    refuses, replays_and_saves, run, said as texts, scene, times_said,
};
use crate::world::*;

// A training dummy takes a lot and never fights back.
const DUMMY: &str = "[[creature]]\nid = \"dummy\"\nname = \"training dummy\"\nglyph = \"D\"\n\
     fg = \"#806040\"\nweight = 30000\nfaction = \"wildlife\"\nbase_hp = 1000\n";

/// The pack every test starts with: a, three scrolls of fireball; b, two of lightning; c, one of
/// frost; d, two of identify.
const PACK: &str = "carry = [\"scroll_of_fireball*3\", \"scroll_of_lightning*2\", \"scroll_of_frost\", \
     \"scroll_of_identify*2\"]";

/// A lit hall of `map` (`@` the player, `D` a dummy, `r` a giant rat), the player with `hp`
/// hit points beyond their Toughness.
fn world_with(map: &str, hp: u16) -> World {
    hall(map, hp, 255)
}

/// [`world_with`] under white `ambient` light (0: dark).
fn hall(map: &str, hp: u16, ambient: u16) -> World {
    scene(map)
        .level(&format!("ambient = [{ambient}, {ambient}, {ambient}, 0]"))
        .legend('D', "creature = \"dummy\"")
        .legend('r', "creature = \"rat\"")
        .without_decipher()
        .start(&format!("hp = {hp}\n{PACK}"))
        .at_peace()
        .file("data/creatures/dummy.toml", DUMMY)
        .world()
}

fn world(map: &str) -> World {
    world_with(map, 1000)
}

fn at(w: &World, p: Pos) -> ActorId {
    (w.state.actors.values())
        .find(|a| a.pos == p)
        .map(|a| a.id)
        .expect("someone stands there")
}

/// How many of `object` the player carries: in the pack, or melded into a form (a scroll of
/// Bear shape read melds the rest of the stack, `world/health/form.rs`).
fn count(w: &World, object: &str) -> u32 {
    let id = w.content.object_id(object).expect("object");
    let me = w.state.player();
    let melded = me
        .rare()
        .underneath
        .as_ref()
        .map(|u| u.inventory.as_slice());
    (me.inventory.iter().chain(melded.unwrap_or_default()))
        .filter(|s| s.object == id)
        .map(|s| s.count)
        .sum()
}

fn spell(out: &Outcome) -> (&str, Pos, &SpellShape) {
    (out.events.iter())
        .find_map(|e| match e {
            Event::Spell {
                effect,
                origin,
                shape,
                ..
            } => Some((effect.as_str(), *origin, shape)),
            _ => None,
        })
        .expect("a spell")
}

/// Every scroll of the content, two of it read by a wounded reader beside a wounded dummy and a
/// corpse, at what it is read on: one is used up in a turn, or the refusal is the fixture's.
#[test]
fn every_builtin_scroll_can_be_read() {
    let mut base = world("############\n#@D........#\n#..........#\n############\n");
    let content = base.content.clone();
    let beside = Pos::new(2, 1);
    let dummy = at(&base, beside);
    base.state.actors.get_mut(&dummy).expect("dummy").hp -= 10;
    base.player_mut().hp -= 10;
    let rat = content.creature_id("rat").expect("rats");
    let corpse = content.corpse_of(rat).expect("a rat leaves a corpse");
    let stack = Stack::corpse(corpse, base.state.time);
    base.state.current_mut().set_pile(beside, vec![stack]);
    *base.perception = base.computed_perception();
    let mut read = 0;
    for def in content.object_defs() {
        let Some(reading) = &def.read else {
            assert!(!def.id.starts_with("scroll_of_"), "{}: no reading", def.id);
            continue;
        };
        // Those that work on an item have tests of their own (`rework_tests.rs`).
        if reading.rework().is_some() {
            continue;
        }
        // Under a roof, with no lock there, at the peaceful dummy, hale, leaning to no side.
        let refusal = match reading.scroll().map(|s| content.spell(s.spell)) {
            None => Some("nothing to restore"),
            Some(s) if s.open_sky => Some("open sky"),
            Some(s) if s.aims_lock() => Some("no lock there"),
            Some(s) if s.effect.rite.is_some() => Some("does not lean"),
            Some(s) => match s.kind {
                SpellPurpose::Hex => Some("means you no harm"),
                SpellPurpose::Cleanse => Some("nothing to cure"),
                SpellPurpose::Heal if s.about_caster() => Some("No one here is hurt"),
                _ => None,
            },
        };
        let mut w = base.clone();
        let item = gives(&mut w, &def.id, 2);
        let held = count(&w, &def.id);
        let target = match reading {
            _ if reading.on_item() => Some(ReadTarget::Item(0)),
            _ if reading.aimed() => Some(ReadTarget::Cell(beside)),
            _ => None,
        };
        let said = |w: &World| texts(w).join(" | ");
        if target.is_some() {
            let mut bare = w.clone();
            let out = bare.apply(&Action::Read { item, target: None });
            assert!(
                out.took_turn || said(&bare) != said(&w),
                "{}: silent",
                def.id
            );
        }
        if w.apply(&Action::Read { item, target }).took_turn {
            assert_eq!(count(&w, &def.id), held - 1, "{}: one used up", def.id);
            read += 1;
        } else {
            let why = refusal.unwrap_or_else(|| panic!("{}: {}", def.id, said(&w)));
            assert!(said(&w).contains(why), "{}: {}", def.id, said(&w));
        }
    }
    assert!(read > 20, "only {read} scrolls");
}

/// A reader with two scrolls of restoration (e).
fn restorer() -> World {
    let mut w = world("#####\n#@..#\n#####\n");
    gives(&mut w, "scroll_of_restoration", 2);
    w
}

#[test]
fn a_hale_readers_restoration_or_one_aimed_is_refused() {
    refuses(&mut restorer(), "read:e", "There is nothing to restore.");
    let aimed = "It is read on yourself: `read:a`.";
    refuses(&mut restorer(), "read:e:2,1", aimed);
}

#[test]
fn the_scroll_of_restoration_mends_and_restores() {
    let mut w = restorer();
    let strength = w.state.player().stats.score(Stat::Strength);
    let mut me = w.edit_player();
    me.rare().damage.take(Stat::Dexterity, 3, 10);
    let lost = me.stats.drain(Stat::Strength, 2, 3);
    drop(me);
    w.player_mut().rare_mut().drained[Stat::Strength] = lost;
    assert!(lost > 0);
    assert!(act(&mut w, "read:e").took_turn);
    assert_eq!(count(&w, "scroll_of_restoration"), 1, "one used up");
    let me = w.state.player();
    assert!(!me.rare().damage.is_damaged());
    assert_eq!(me.rare().drained[Stat::Strength], 0);
    assert_eq!(me.stats.score(Stat::Strength), strength);
    for stat in ["strength", "dexterity"] {
        assert!(times_said(&w, &format!("You feel your {stat} return.")) > 0);
    }
}

/// A dark corridor, the player at its west end having read a scroll of light (e).
fn read_light() -> World {
    let mut w = hall("##########\n#@.......#\n##########\n", 1000, 0);
    let content = w.content.clone();
    let light = w.content.object_id("scroll_of_light").expect("scroll");
    w.edit_player().inventory.push(Stack::one(light), &content);
    assert_eq!(seen(&w, 3), None, "dark beyond the reader's cell");
    let out = run(&mut w, "read:e");
    assert!(out[0].took_turn);
    w
}

/// The light the player sees on corridor cell `x`.
fn seen(w: &World, x: i32) -> Option<crate::perception::PerceivedLight> {
    w.perception().light(Pos::new(x, 1))
}

fn lit(w: &World) -> bool {
    let lit = w.content.status_id("lit").expect("lit");
    w.state.player().effects.has(lit)
}

/// The scroll of light: read in the dark, its reader is Lit and sheds a light that goes
/// where they go, until the status wears off.
#[test]
fn the_scroll_of_light_is_used_up_making_its_reader_lit() {
    let w = read_light();
    assert_eq!(count(&w, "scroll_of_light"), 0);
    assert!(lit(&w));
    assert!(
        texts(&w)
            .iter()
            .any(|t| t == "A pale light gathers about you.")
    );
}

#[test]
fn a_lit_reader_sheds_light_around_them() {
    let w = read_light();
    assert!(seen(&w, 3).is_some_and(|l| l.brightness() > 0));
}

#[test]
fn a_lit_readers_light_goes_along_with_them() {
    let mut w = read_light();
    run(&mut w, "move:E*3");
    assert!(seen(&w, 7).is_some_and(|l| l.brightness() > 0));
}

#[test]
fn a_lit_readers_light_wears_off_with_the_status() {
    // Half an hour a degree, three at most: by two hours it is gone, and so is the light.
    let mut w = read_light();
    run(&mut w, "move:E*3 rest*2");
    assert!(!lit(&w));
    assert_eq!(seen(&w, 8), None, "dark again");
}

#[test]
fn bad_readings_are_reported() {
    refused_files(
        &[
            (
                "kind = \"burst\"\nspell = \"fireball\"",
                "unknown variant `burst`",
            ),
            ("kind = \"identify\"", "unknown variant `identify`"),
            (
                "kind = \"spell\"\nspell = \"identify\"\nnoun = \"x\"",
                "unknown field `noun`",
            ),
            ("kind = \"spell\"", "needs its `spell`"),
            // Fields of the other kind would never be read.
            (
                "kind = \"spell\"\nspell = \"fireball\"\nmends = true",
                "belong to a `cleanse` reading",
            ),
        ]
        .map(|(read, message)| {
            let text = format!(
                "[[object]]\nid = \"scroll_of_folly\"\nname = \"scroll of folly\"\nglyph = \"?\"\n\
                 fg = \"#ffffff\"\nclass = \"scrolls\"\nmaterials = [\"paper\"]\nweight = 50\n\
                 value = 10\nstackable = true\n[object.read]\n{read}\n"
            );
            ("data/objects/scroll_of_folly.toml", text, message)
        }),
    );
}

/// What the player's next draw of `label` gives the harm of the scroll of `spell`.
fn drawn(w: &World, spell: &str, label: &str) -> i32 {
    let object = w.content.object(object(w, &format!("scroll_of_{spell}")));
    let scroll = object
        .read
        .as_ref()
        .and_then(Reading::scroll)
        .expect("reads");
    let roll = w.content.spell(scroll.spell).roll_at(scroll.rungs.into());
    roll.expect("a roll").roll(&mut peek(w, label), 0)
}

#[test]
fn a_fireball_flies_to_the_cell_aimed_at_and_bursts_like_the_trap() {
    // Two dummies beside the cell aimed at, in the inner radius and at its edge.
    let mut w = world("############\n#@.......D.#\n#........D.#\n#..........#\n############\n");
    let (near, edge) = (at(&w, Pos::new(9, 1)), at(&w, Pos::new(9, 2)));
    let drawn = drawn(&w, "fireball", "spell/burst/player");
    let out = run(&mut w, "read:a:8,1");
    assert!(out[0].took_turn, "reading takes a turn");
    assert_eq!(
        out[0].elapsed,
        Duration::seconds(6),
        "the `read` action's time"
    );
    let (effect, origin, shape) = spell(&out[0]);
    assert_eq!(effect, "fireball");
    assert_eq!(origin, Pos::new(1, 1), "it flies from the reader");
    assert_eq!(
        *shape,
        SpellShape::Burst {
            center: Pos::new(8, 1),
            radius: 2
        }
    );
    assert_eq!(hp_lost(&w, near), drawn);
    // (9, 2) is at squared distance 2 from the center: inner (radius 1 reaches 2), the full roll.
    assert_eq!(hp_lost(&w, edge), drawn);
    assert_eq!(hp_lost(&w, w.state.player), 0, "out of its reach");
    assert_eq!(count(&w, "scroll_of_fireball"), 2, "used up");
    let said = texts(&w);
    assert!(
        said.contains(&"It is a scroll of fireball.".to_string()),
        "read unknown, then named: {said:?}"
    );
    // Both dummies: the same words, said once with a count.
    let burns = "The fireball burns the training dummy. (×2)";
    assert!(said.iter().any(|t| t == burns), "{said:?}");
}

#[test]
fn a_burst_goes_off_on_the_first_creature_in_its_way_or_before_a_wall() {
    let mut w = world("##########\n#@..D....#\n#......#.#\n##########\n");
    let out = run(&mut w, "read:a:7,1");
    let (_, _, shape) = spell(&out[0]);
    assert!(matches!(shape, SpellShape::Burst { center, .. } if *center == Pos::new(4, 1)));
    // Aimed past a wall: it bursts on the last open cell before it.
    let out = run(&mut w, "read:a:8,3");
    let (_, _, shape) = spell(&out[0]);
    let SpellShape::Burst { center, .. } = shape else {
        panic!("{shape:?}")
    };
    assert_eq!(
        *center,
        Pos::new(6, 2),
        "before the wall its line runs into"
    );
}

#[test]
fn a_fireball_aimed_close_catches_its_reader_and_may_kill_them() {
    let mut w = world("########\n#@.....#\n########\n");
    run(&mut w, "read:a:2,1");
    assert!(hp_lost(&w, w.state.player) > 0, "it caught the reader");
    // A frail reader dies of it, and the scroll is what killed them.
    let mut w = world_with("########\n#@.....#\n########\n", 0);
    let max = w.state.player().max_hp();
    w.player_mut().hp = 1;
    assert!(max > 1);
    run(&mut w, "read:a:2,1");
    let death = w.state.death.clone().expect("dead");
    let fireball = w.content.object_id("scroll_of_fireball").expect("scroll");
    assert_eq!(death.cause, Some(Cause::Scroll(fireball)));
    assert_eq!(death.by, None);
    assert_eq!(
        crate::test_support::epitaph(&w.content, death.cause.expect("cause")),
        "Killed by their own scroll of fireball"
    );
    assert_eq!(texts(&w).last().map(String::as_str), Some("You die..."));
}

#[test]
fn lightning_runs_through_everyone_on_its_line_but_the_reader() {
    let mut w = world("###############\n#@.D.D...D....#\n###############\n");
    let (a, b, far) = (
        at(&w, Pos::new(3, 1)),
        at(&w, Pos::new(5, 1)),
        at(&w, Pos::new(9, 1)),
    );
    let drawn = drawn(&w, "lightning", "spell/bolt/player");
    let out = run(&mut w, "read:b:3,1");
    let (effect, origin, shape) = spell(&out[0]);
    assert_eq!((effect, origin), ("lightning_bolt", Pos::new(1, 1)));
    let SpellShape::Bolt { path } = shape else {
        panic!("{shape:?}")
    };
    // On past the cell aimed at, as far as the reader casts Lightning bolt: its base length,
    // 8, to (9, 1).
    assert_eq!(path.first(), Some(&Pos::new(2, 1)));
    assert_eq!(path.last(), Some(&Pos::new(9, 1)));
    assert_eq!([a, b, far].map(|id| hp_lost(&w, id)), [drawn; 3]);
    assert_eq!(hp_lost(&w, w.state.player), 0);
    assert_eq!(count(&w, "scroll_of_lightning"), 1);
}

#[test]
fn the_readers_kills_are_theirs_and_earn_experience() {
    let mut w = world("##########\n#@...r...#\n##########\n");
    let rat = at(&w, Pos::new(5, 1));
    w.state.actors.get_mut(&rat).expect("rat").hp = 1;
    assert_eq!(w.state.experience, 0);
    run(&mut w, "read:a:5,1");
    assert!(!w.state.actors.contains_key(&rat), "the fireball killed it");
    assert!(w.state.experience > 0, "the rat's experience");
    assert!(texts(&w).contains(&"The giant rat dies.".to_string()));
}

#[test]
fn frost_freezes_water_and_bites() {
    let mut w = world("##########\n#@...D...#\n#...~~~..#\n##########\n");
    let dummy = at(&w, Pos::new(5, 1));
    let drawn = drawn(&w, "frost", "spell/burst/player");
    run(&mut w, "read:c:5,1");
    assert_eq!(hp_lost(&w, dummy), drawn);
    let level = w.state.current();
    assert!(
        (4..=6).all(|x| level.ice_at(Pos::new(x, 2)).is_some()),
        "the water it reached froze"
    );
}

#[test]
fn refused_readings_take_no_time_and_keep_the_scroll() {
    let mut w = world("##########\n#@.......#\n##########\n");
    let content = w.content.clone();
    // Fireballs known: identify has nothing to learn about them.
    let fire = w.content.object_id("scroll_of_fireball").expect("fireball");
    w.state.known_scrolls.insert(fire);
    let refusals = [
        ("read:a", "Cast it where?"),
        ("read:a:1,1", "You cannot cast at yourself."),
        ("read:a:30,1", "That is out of range."),
        ("read:d", "Read it on what?"),
        ("read:d:a", "You already know what"),
        ("read:z", "You carry no such thing."),
    ];
    for (action, said) in refusals {
        let out = run(&mut w, action);
        assert!(!out[0].took_turn, "{action}");
        let last = texts(&w).last().cloned().unwrap_or_default();
        assert!(last.starts_with(said), "{action}: {last}");
    }
    assert_eq!(count(&w, "scroll_of_fireball"), 3);
    assert_eq!(count(&w, "scroll_of_identify"), 2);
    // A stack that is no scroll is not read.
    let apple = Stack::one(w.content.object_id("apple").expect("apple"));
    w.edit_player().inventory.push(apple, &content);
    run(&mut w, "read:e");
    assert_eq!(
        texts(&w).last().map(String::as_str),
        Some("You cannot read an apple.")
    );
}

/// The player with the pack, its scrolls of identify (d) known by sight (unknown ones:
/// `scroll_label_tests.rs`), and `rings` unidentified magic rings from e on.
fn with_rings(rings: usize) -> World {
    let mut w = world("######\n#@...#\n######\n");
    let identify = object(&w, "scroll_of_identify");
    w.state.known_scrolls.insert(identify);
    for _ in 0..rings {
        let ring = affixed(&w.content, "silver_ring", &[("of_the_mule", 1)]);
        gives_stack(&mut w, ring);
    }
    w
}

/// The stack `out` tells was identified by a cast.
fn identified(out: &Outcome) -> Option<usize> {
    (out.events.iter()).find_map(|e| match e {
        Event::Identified { item } => Some(*item),
        _ => None,
    })
}

#[test]
fn the_scroll_of_identify_identifies_an_item_and_is_used_up() {
    let mut w = with_rings(1);
    let out = act(&mut w, "read:d:e");
    assert_eq!((out.took_turn, identified(&out)), (true, Some(4)));
    assert!(w.state.player().inventory[4].is_identified());
    assert_eq!(count(&w, "scroll_of_identify"), 1);
    assert!(times_said(&w, "You read the scroll of identify.") > 0);
    assert!(last(&w).starts_with("This is a silver ring of the Mule"));
    // Nothing left to learn.
    let out = act(&mut w, "read:d:e");
    assert_eq!((out.took_turn, identified(&out)), (false, None));
}

#[test]
fn the_last_scroll_identifies_a_stack_behind_it() {
    // The ring is identified before the scroll goes, which moves the ring up.
    let mut w = with_rings(2);
    run(&mut w, "read:d:e read:d:f");
    assert_eq!(count(&w, "scroll_of_identify"), 0);
    let pack = &w.state.player().inventory;
    assert_eq!(pack.len(), 5);
    assert!(pack.iter().all(Stack::is_identified));
}

#[test]
fn the_dev_identify_is_no_cast() {
    let out = act(&mut with_rings(1), "identify:e");
    assert_eq!(identified(&out), None);
}

#[test]
fn reading_replays_and_saves() {
    let w = world("############\n#@.....D...#\n#..........#\n############\n");
    replays_and_saves(w, "read:a:7,1 wait read:b:9,2 read:c:5,2");
}

#[test]
fn a_read_at_an_item_parses_from_its_text() {
    let text = parse_actions("read:a:7,1 read:d:e read:b").expect("parse");
    assert_eq!(
        text[1],
        Action::Read {
            item: 3,
            target: Some(ReadTarget::Item(4))
        }
    );
}

/// Made of at least Magic, a scroll stays plain where a ring does not.
#[test]
fn a_scroll_is_never_magic() {
    let content = builtin();
    let rng = || Rng::stream(1, "loot-test");
    let scroll = content.object_id("scroll_of_light").expect("a scroll");
    let made = made(&content, &mut rng(), scroll, 1, 3, LootGrade::Magic);
    assert_eq!(made.rarity(), Rarity::Normal);
    let ring = content.object_id("iron_ring").expect("a ring");
    let ring = crate::test_support::made(&content, &mut rng(), ring, 1, 3, LootGrade::Magic);
    assert_ne!(ring.rarity(), Rarity::Normal);
}
