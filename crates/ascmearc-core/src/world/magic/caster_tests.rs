//! The casters' class tables in the world (#245): the priest's,
//! druid's, wizard's, and witch's level tables, their spells (migrated onto the one cast path,
//! #395: paid in mana by the spell level), and the passives with rules of their own.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::content::{Factor, LevelKind, SpellId, StatusId};
use crate::dump::{self, Layer};
use crate::replay::Replay;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::{last, run, said};
use crate::world::*;
use std::sync::LazyLock;

static BUILTIN: LazyLock<Arc<Content>> = LazyLock::new(|| Arc::new(quiet()));

/// The built-in files without `data/miscast.toml`: no Spellcraft check after a cast, so the tests
/// of a cast's own draws and effects read the cast alone (miscasts are `miscast_tests.rs`').
pub(in crate::world) fn files() -> crate::content::ContentFiles {
    let mut files = crate::content::ContentFiles::builtin();
    files.remove("data/miscast.toml");
    files
}

/// The built-in content as [`files`] has it: no miscasts.
pub(in crate::world) fn quiet() -> Content {
    Content::load(&files()).expect("content")
}

/// A human of `class` in the showcase (seed 7), with their kit, born under no sign, every score
/// 14, and plenty of mana.
fn world(class: &str) -> World {
    world_with(BUILTIN.clone(), class)
}

/// [`world`] with `content`.
pub(in crate::world) fn world_with(content: Arc<Content>, class: &str) -> World {
    let spec: CharacterSpec = format!("human,female,{class}")
        .parse()
        .expect("a character");
    // Creation picks that no test here reads (a human's three: Versatile adds one).
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    let w = World::start_run(
        content.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut state = w.state().clone();
    state.character.as_mut().expect("a character").sign = None;
    let mut w = World::from_state(content, state).expect("restores");
    w.player_mut().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    w.player_mut().mana_base = 60;
    w.player_mut().mana = 40;
    // Everyone starts faithless (#2810); the priest's rite is held for a faith's side.
    crate::test_support::profess(&mut w, "mynster");
    w
}

/// Grants the XP that takes the player to `level` and spends every choice it brings, mana
/// topped up again.
pub(in crate::world) fn reach(world: &mut World, level: u8) {
    let spec = world.state.character.as_ref().map(|c| &c.spec);
    let factor = Factor::of(world.content(), spec);
    let need = world.content().experience().threshold_for(level, factor);
    let more = need - world.player_xp();
    run(world, &format!("xp:{more}"));
    assert_eq!(world.player_level(), level, "reached level {level}");
    if world.due().is_some() {
        run(world, "levelup:auto");
    }
    assert_eq!(world.due(), None, "every choice spent");
    world.player_mut().mana = 40;
}

fn status(world: &World, id: &str) -> StatusId {
    world.content().status_id(id).expect("a status")
}

fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

fn class_rows(world: &World) -> Vec<String> {
    (dump::layer_rows(world, Layer::Talents).into_iter())
        .filter_map(|row| row.strip_suffix(" (class)").map(str::to_string))
        .collect()
}

/// The spell of id `name` in the shipped content.
pub(in crate::world) fn sp(name: &str) -> SpellId {
    BUILTIN.spell_id(name).expect("a spell")
}

fn own(world: &World, spell: SpellId) -> Option<Option<Unavailable>> {
    (world.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(spell))
        .map(|a| a.unavailable)
}

/// A kobold `dx` cells east of the player with `hp` hit points; its id.
pub(in crate::world) fn kobold(world: &mut World, dx: i32, hp: i32) -> ActorId {
    kobold_at(world, (dx, 0), hp)
}

/// A kobold `(dx, dy)` from the player with `hp` hit points; its id.
pub(in crate::world) fn kobold_at(world: &mut World, (dx, dy): (i32, i32), hp: i32) -> ActorId {
    let content = world.content().clone();
    let here = world.player_pos();
    let at = Pos::new(here.x + dx, here.y + dy);
    let template = (world.state.actors.values())
        .find(|a| a.id != world.state.player)
        .cloned()
        .expect("a creature in the showcase");
    let id = ActorId(world.state.next_actor_id);
    world.state.next_actor_id += 1;
    let creature = content.creature_id("kobold").expect("kobolds");
    let def = content.creature(creature);
    let actor = Actor {
        id,
        key: format!("test/{}", id.0),
        creature,
        pos: at,
        patrol: None,
        npc: None,
        faction_override: None,
        summoner: None,
        ally: None,
        risen: None,
        alignment_override: None,
        faith: None,
        grade: 0,
        inventory: Vec::new(),
        equipment: Default::default(),
        stats: def.stats,
        skills: def.skills.clone(),
        weapon_skills: def.weapon_skills.clone(),
        effects: Default::default(),
        hp_base: hp,
        hp,
        level: world.state.current_level.clone(),
        ..template
    };
    world.state.actors.insert(id, actor);
    // It has looked and noticed the player (`notice.rs`).
    crate::test_support::noticed(world);
    *world.perception =
        crate::perception::Perception::compute(&world.state, &world.content, &mut world.lights);
    id
}

#[test]
fn every_caster_has_its_table_by_level_sixty() {
    // (class, how many rows level 1 gives, every row by level 60.)
    let tables = [
        (
            "priest",
            1,
            vec![
                "Mend",
                "Blessing",
                "Cure wounds",
                "Consecrate",
                "Renewal",
                "Silence",
                "Rebuke",
                "Benison",
                "Sanctuary",
            ],
        ),
        (
            "druid",
            3,
            vec![
                "Beast-friend",
                "Wild kinship",
                "Spark",
                "Willow's sway",
                "Call of the wild",
                "Water walking",
                "Bramble",
                "Call lightning",
                "Rime",
                "Nature's ward",
                "Gale",
                "Call of the forest",
                "Cloudburst",
                "Pack leader",
                "Call the elements",
                "Flame and frost",
                "Lord of the wild",
            ],
        ),
        (
            "witch",
            4,
            vec![
                "Herb lore",
                "Evil eye",
                "Grave breath",
                "Familiar",
                "Hex of weakness",
                "Cackle",
                "Flay",
                "Poison lore",
                "Cause wounds",
                "Grave feast",
                "Soulglass",
                "Malison",
                "Charnel burst",
                "Leech",
                "Second sight",
                "Familiar's senses",
                "Rouse the dead",
                "Curse of sloth",
                "Fear",
                "Blight",
                "Beguile",
                "Cauldron",
                "Hag's bargain",
            ],
        ),
    ];
    for (class, first, rows) in tables {
        let mut w = world(class);
        assert_eq!(class_rows(&w), rows[..first], "{class} at level 1");
        reach(&mut w, 60);
        assert_eq!(class_rows(&w), rows, "{class} at 60");
    }
    let mut w = world("wizard");
    let first = [
        "Scroll adept",
        "Ray of frost",
        "Burning hands",
        "Arcane training",
    ];
    assert_eq!(class_rows(&w), first);
    reach(&mut w, 12);
    assert_eq!(
        class_rows(&w),
        [
            "Scroll adept",
            "Ray of frost",
            "Burning hands",
            "Arcane training",
            "Magic missile",
            "Knock",
            "Blink",
            "Shatter",
            "Scribe"
        ]
    );
}

/// The wizard's and the witch's first harm (#979): known at level 1, 6 mana (the cost table's
/// cone price at the mana floor, #1264), and everyone in the fan is hurt by the one roll, with no
/// hit roll to miss; whoever stands aside is not.
#[test]
fn a_starting_caster_breathes_a_short_fan_that_needs_no_hit_roll() {
    for (class, spell) in [("wizard", "burning_hands"), ("witch", "grave_breath")] {
        for seed in 0..12 {
            let mut w = world(class);
            w.state.seed = seed;
            let id = w.content().spell_id(spell).expect("the spell");
            assert!(w.state.player().knows_spell(w.content(), id), "{class}");
            let mine = kobold_at(&mut w, (1, 0), 100);
            let yours = kobold_at(&mut w, (2, 1), 100);
            let theirs = kobold_at(&mut w, (3, -1), 100);
            let aside = kobold_at(&mut w, (0, 2), 100);
            let here = w.player_pos();
            let mana = w.state.player().mana;
            let out = w.apply(&Action::Cast(
                spell.into(),
                Some(Pos::new(here.x + 3, here.y)),
            ));
            assert!(out.took_turn, "{class}: {:?}", said(&w));
            assert_eq!(mana - w.state.player().mana, 6, "{class}'s {spell}");
            let lost = |id: ActorId| 100 - w.state.actors[&id].hp;
            assert!(lost(mine) >= 1, "{class}: {:?}", said(&w));
            assert_eq!(lost(mine), lost(yours), "{class}: one roll for the fan");
            assert_eq!(lost(mine), lost(theirs), "{class}: one roll for the fan");
            assert_eq!(lost(aside), 0, "{class}: beside the fan");
        }
    }
}

/// The size of it (#979, #1264): a pool buys several casts, and Magic missile, cheaper (4 to the
/// fan's 6: no area), always rolls more, a target at a time, and reaches further.
#[test]
fn the_first_fan_does_not_outclass_magic_missile() {
    let content = BUILTIN.clone();
    let rules = content.spell_rules().expect("the cost table");
    let def = |id: &str| content.spell(content.spell_id(id).expect("a spell"));
    let missile = def("magic_missile");
    for fan in ["burning_hands", "grave_breath"] {
        let fan = def(fan);
        assert!(rules.mana(fan, 0) > rules.mana(missile, 0), "{}", fan.id);
        assert_eq!((rules.mana(fan, 0), rules.mana(missile, 0)), (6, 4));
        assert!(
            i32::from(fan.difficulty) <= 9,
            "{} from difficulty 9",
            fan.id
        );
        assert!(fan.length.map(i32::from) < missile.range.map(i32::from));
        let rungs = |d: &crate::content::SpellData| {
            (0..=3)
                .map(|r| d.roll_at(r).expect("a roll").to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(rungs(fan), ["2d4", "2d6", "4d4", "4d4+2"], "{}", fan.id);
        assert_eq!(rungs(missile), ["2d4", "4d4", "6d4", "6d4+1"]);
    }
}

#[test]
fn the_spells_are_abilities_by_difficulty() {
    let content = BUILTIN.clone();
    let every = Ability::every(&content);
    let spells: Vec<String> = (every.iter())
        .filter(|a| matches!(a, Ability::Spell(_)))
        .map(|a| a.name(&content).into_owned())
        .collect();
    assert_eq!(
        spells,
        [
            // Difficulty 8.
            "Evil eye",
            "Light",
            // Difficulty 9.
            "Burning hands",
            "Grave breath",
            "Mend",
            "Ray of frost",
            "Spark",
            // Difficulty 10.
            "Flare",
            // Difficulty 11.
            "Acid splash",
            "Willow's sway",
            "Blessing",
            "Cure wounds",
            "Curse of sloth",
            "Hex of weakness",
            "Magic missile",
            // Difficulty 12.
            "Cause wounds",
            "Fume",
            "Nightsight",
            // Difficulty 13.
            "Acid arrow",
            "Mesmerise",
            "Sense the quick",
            "Water walking",
            // Difficulty 14.
            "Arcane bolt",
            "Blink",
            "Frost",
            "Grave feast",
            "Identify",
            "Drowse",
            "Slick",
            // Difficulty 15.
            "Blight",
            "Brand",
            "Scorching ray",
            "See invisible",
            "Thunderclap",
            "Web",
            // Difficulty 16.
            "Bramble",
            "Flay",
            "Glamour",
            "Pitch fire",
            "Shatter",
            "Unbinding",
            // Difficulty 17.
            "Bind",
            "Call of the wild",
            "Charnel burst",
            "Rime",
            // Difficulty 18.
            "Fear",
            "Leech",
            "Renewal",
            // Difficulty 19.
            "Call lightning",
            "Fireball",
            "Gale",
            "Haste",
            "Lightning bolt",
            "Remove disease",
            "Silence",
            "Soulglass",
            // Difficulty 20.
            "Benison",
            "Fire cloak",
            "Flame",
            "Mirk",
            // Difficulty 21.
            "Reek",
            // Difficulty 22.
            "Grave spear",
            "Rebuke",
            // Difficulty 23.
            "Slumber",
            // Difficulty 24.
            "Balefire",
            "Beguile",
            // Difficulty 28.
            "Chain lightning",
            "Cloudburst",
            // Difficulty 30.
            "Call of the forest",
            // Difficulty 32.
            "Rouse the dead",
            // Difficulty 38.
            "Sunfire",
            // Difficulty 40.
            "Call the elements",
        ]
    );
    let bolt = Ability::Spell(sp("arcane_bolt"));
    assert_eq!(bolt.source(), crate::ability::Source::Spell);
    assert_eq!(bolt.aim(&content), crate::ability::Aim::Cell);
    assert_eq!(bolt.reach(&content), Some(6));
    assert_eq!(Ability::Spell(sp("evil_eye")).reach(&content), Some(6));
    assert_eq!(Ability::Spell(sp("flame")).reach(&content), Some(10));
    let at = Pos::new(3, 4);
    assert_eq!(
        bolt.action_at(&content, at),
        Some(Action::Cast("arcane_bolt".into(), Some(at)))
    );
    let bless = Ability::Spell(sp("blessing"));
    assert_eq!(bless.aim(&content), crate::ability::Aim::Nothing);
    assert_eq!(
        bless.action(&content, None),
        Some(Action::Cast("blessing".into(), None))
    );
    assert_eq!(bless.cost(), Some(crate::content::ActionKind::Cast));
}

#[test]
fn blessing_costs_mana_and_wants_more_than_there_is() {
    let mut w = world("priest");
    assert_eq!(
        own(&w, sp("blessing")),
        None,
        "a priest blesses from level 3"
    );
    reach(&mut w, 3);
    let player = w.state.player;
    assert_eq!(own(&w, sp("blessing")), Some(None));
    let time = w.time();
    run(&mut w, "use:blessing");
    assert_eq!(w.state.player().mana, 36, "level 3 at the floor: 4");
    assert!(suffers(&w, player, "blessed"));
    assert!(said(&w).contains(&"You feel blessed.".to_string()));
    assert!(w.time() > time, "it took time");
    // Blessed: +1 to hit and Willpower 1 higher.
    let me = w.state.player();
    assert_eq!(me.effective_stats(w.content()).score(Stat::Willpower), 15);
    // Without the mana: greyed out, and refused with no time.
    w.player_mut().mana = 0;
    assert_eq!(own(&w, sp("blessing")), Some(Some(Unavailable::NoMana)));
    assert_eq!(
        crate::test_support::english_of(w.content(), &Unavailable::NoMana.reason(w.content())),
        "you have too little mana"
    );
    let turn = w.state.turn;
    run(&mut w, "use:blessing");
    assert_eq!(last(&w), "You have too little mana.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 0));
    // A spell the class does not give.
    run(&mut w, "use:arcane_bolt:12,5");
    assert_eq!(last(&w), "You have no such ability.");
}

#[test]
fn cure_wounds_heals_by_touch_in_two_casts() {
    let mut w = world("priest");
    reach(&mut w, 3);
    let turn = w.state.turn;
    run(&mut w, "use:cure_wounds");
    assert_eq!(
        last(&w),
        "Cast it where? Name a cell: `use:cure_wounds:12,5`."
    );
    let here = w.player_pos();
    let on_me = format!("use:cure_wounds:{},{}", here.x, here.y);
    run(&mut w, &on_me);
    assert_eq!(last(&w), "You are not hurt.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 40));
    w.player_mut().hp = 1;
    let time = w.time();
    run(&mut w, &on_me);
    assert_eq!(last(&w), "Your wounds close.");
    let back = w.state.player().hp - 1;
    // 2d6 (level 3 at the floor, a touch: 4 × 0.7 mana).
    assert!((2..=12).contains(&back), "{back}");
    assert_eq!(w.state.player().mana, 37);
    let cure = w.time().seconds() - time.seconds();
    let time = w.time();
    run(&mut w, "use:blessing");
    let bless = w.time().seconds() - time.seconds();
    assert!(cure + 1 >= 2 * bless, "two casts: {cure} s, one {bless} s");
}

#[test]
fn remove_disease_ends_diseases_and_poison() {
    let mut w = world("priest");
    reach(&mut w, 12);
    // The priest's table no longer gives it (the prayer does its work); its scroll teaches it.
    w.player_mut().spells.insert(sp("remove_disease"), 1);
    run(&mut w, "use:remove_disease");
    assert_eq!(last(&w), "There is nothing to cure.");
    assert_eq!(w.state.player().mana, 40);
    run(&mut w, "infect:the_shakes afflict:poisoned*2");
    assert!(!w.state.player().diseases.is_empty());
    run(&mut w, "use:remove_disease");
    let me = w.state.player();
    assert!(me.diseases.is_empty());
    assert!(!suffers(&w, w.state.player, "poisoned"));
    assert_eq!(w.state.player().mana, 29, "level 11's 11");
    assert!(said(&w).contains(&"A cleansing warmth runs through you.".to_string()));
}

#[test]
fn hexes_fall_on_a_foe_the_witch_sees_within_reach() {
    let mut w = world("witch");
    reach(&mut w, 32);
    // Frugal caster, which `levelup:auto` took with the witch's bonus picks before #2807.
    w.player_mut().talents.take("frugal_caster", None);
    let near = kobold(&mut w, 3, 50);
    let here = w.player_pos();
    let cell = |dx: i32| Pos::new(here.x + dx, here.y);
    // The kobold is put back where it stood before each cast (it moves between turns).
    let cast = |w: &mut World, spell: &str, at: Pos| {
        w.state.actors.get_mut(&near).expect("the kobold").pos = cell(3);
        *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
        w.apply(&Action::Cast(spell.into(), Some(at)));
    };
    // No one there, or too far: refused with no time and no mana.
    let turn = w.state.turn;
    cast(&mut w, "evil_eye", cell(2));
    assert_eq!(last(&w), "You see no one there to hex.");
    cast(&mut w, "evil_eye", cell(9));
    assert_eq!(last(&w), "That is out of range.");
    run(&mut w, "use:evil_eye");
    assert_eq!(last(&w), "Cast it where? Name a cell: `use:evil_eye:12,5`.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 40));
    cast(&mut w, "evil_eye", cell(3));
    assert_eq!(last(&w), "The kobold is hexed.");
    assert!(suffers(&w, near, "ill_wished"));
    assert_eq!(
        w.state.player().mana,
        37,
        "level 0 at the floor, 4, less Frugal caster's fifth: 3"
    );
    cast(&mut w, "hex_of_weakness", cell(3));
    assert!(suffers(&w, near, "weakened"), "{:?}", said(&w));
    cast(&mut w, "curse_of_sloth", cell(3));
    assert!(suffers(&w, near, "sluggish"));
    assert!(w.state.player().talents.has("frugal_caster"));
    // Level 3 at the floor, 4 each, less Frugal caster's fifth (`levelup:auto` took it).
    assert_eq!(w.state.player().mana, 31, "3 each");
    // Presence 14 (+2): one degree more of each hex, so it lasts twice as long.
    let sluggish = status(&w, "sluggish");
    assert_eq!(
        w.state.actors[&near]
            .effects
            .get(sluggish)
            .map(|e| e.severity),
        Some(2)
    );
    let content = w.content().clone();
    let effects = &w.state.actors[&near].effects;
    assert_eq!(
        effects.slow(&content, 100),
        150,
        "sluggish: half again as long"
    );
}

#[test]
fn bolts_and_bursts_strike_as_scrolls_do_and_cost_mana() {
    let mut w = world("wizard");
    reach(&mut w, 18);
    // `levelup:auto` takes Frugal caster at 18 (it took Attuned before it went); these tests
    // read the plain costs.
    w.player_mut().talents.forget("frugal_caster");
    let target = kobold(&mut w, 2, 500);
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    w.apply(&Action::Cast("arcane_bolt".into(), Some(at)));
    let hurt = 500 - w.state.actors[&target].hp;
    assert!((6..=36).contains(&hurt), "6d6 at level 18: {hurt}");
    assert_eq!(w.state.player().mana, 29, "level 6 × 1.8 for a line");
    assert!(
        said(&w).iter().any(|m| m.contains("arcane bolt")),
        "{:?}",
        said(&w)
    );
    // Fireball, learned, at 40: a burst.
    reach(&mut w, 40);
    // Frugal caster, which `levelup:auto` took with the wizard's bonus picks before #2807.
    w.player_mut().talents.take("frugal_caster", None);
    w.player_mut().spells.insert(sp("fireball"), 1);
    let far = Pos::new(here.x + 2, here.y);
    let before = w.state.actors[&target].hp;
    w.apply(&Action::Cast("fireball".into(), Some(far)));
    assert!(w.state.actors[&target].hp < before);
    assert!(w.state.player().talents.has("frugal_caster"));
    // Level 11 × 2.4 for a burst of radius 2, less Empower's tenth (23), less Frugal caster's
    // fifth (18).
    assert_eq!(w.state.player().mana, 22);
}

#[test]
fn call_lightning_wants_the_open_sky() {
    let mut w = world("druid");
    reach(&mut w, 12);
    let target = kobold(&mut w, 2, 500);
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    let turn = w.state.turn;
    w.apply(&Action::Cast("call_lightning".into(), Some(at)));
    assert_eq!(last(&w), "You need the open sky above you for that.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 40));
    w.state.current_mut().kind = LevelKind::Outdoor;
    let floor = w.content().terrain_id("floor").expect("floor");
    w.state.current_mut().terrain.set(here, floor);
    w.apply(&Action::Cast("call_lightning".into(), Some(at)));
    let hurt = 500 - w.state.actors[&target].hp;
    assert!(hurt >= 1, "2d6, less what it resists: {hurt}");
    assert_eq!(w.state.player().mana, 20, "level 11 × 1.8");
}

/// The player's allies, by id.
fn pack(world: &World) -> Vec<&Actor> {
    (world.state.actors.values())
        .filter(|a| a.master() == Some(world.state.player))
        .collect()
}

/// How many of the player's allies are of creature type `id`.
fn of_kind(world: &World, id: &str) -> usize {
    (pack(world).into_iter())
        .filter(|a| world.content().creature(a.creature).id == id)
        .count()
}

#[test]
fn a_druid_calls_the_wild_from_level_6() {
    let mut w = world("druid");
    assert_eq!(own(&w, sp("call_of_the_wild")), None);
    reach(&mut w, 6);
    assert_eq!(own(&w, sp("call_of_the_wild")), Some(None));
}

/// A druid at `level`, the wild called once.
fn called(level: u8) -> World {
    let mut w = world("druid");
    reach(&mut w, level);
    w.player_mut().mana = 100;
    run(&mut w, "use:call_of_the_wild");
    w
}

#[test]
fn a_call_of_the_wild_says_so_and_brings_a_wolf_for_a_while() {
    let w = called(6);
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "You call, and the wild answers.")
    );
    assert_eq!(last(&w), "A wolf comes to your call.");
    assert_eq!(of_kind(&w, "wolf"), 1);
    assert!(pack(&w)[0].ally.as_ref().expect("an ally").until.is_some());
}

#[test]
fn a_second_call_and_the_first_gives_way() {
    // One at a time.
    let mut w = called(6);
    let first = pack(&w)[0].id;
    w.player_mut().mana = 40;
    run(&mut w, "use:call_of_the_wild");
    assert_eq!(of_kind(&w, "wolf"), 1);
    assert!(!w.state.actors.contains_key(&first));
}

#[test]
fn the_cap_on_the_called_is_each_calls_own() {
    // A bear beside the wolf.
    let mut w = called(25);
    run(&mut w, "use:call_of_the_forest");
    assert_eq!((of_kind(&w, "wolf"), of_kind(&w, "bear")), (1, 1));
}

#[test]
fn pack_leader_brings_two_wolves_from_one_call() {
    assert_eq!(of_kind(&called(32), "wolf"), 2);
}

#[test]
fn the_elements_called_with_pack_leader_are_two_greater_elementals() {
    // Of the elements the wild chooses.
    let mut w = world("druid");
    reach(&mut w, 40);
    w.player_mut().mana = 100;
    run(&mut w, "use:call_the_elements");
    let elementals = (pack(&w).into_iter())
        .filter(|a| w.content().has_tag(a.creature, "elemental"))
        .count();
    assert_eq!(elementals, 2);
}

#[test]
fn lord_of_the_wild_keeps_one_more_and_they_stay_until_slain() {
    // Pack leader's two a call, and three kept of two calls.
    let mut w = called(60);
    w.player_mut().mana = 100;
    run(&mut w, "use:call_of_the_wild");
    assert_eq!(of_kind(&w, "wolf"), 3);
    assert!(
        (pack(&w).iter()).any(|a| a.ally.as_ref().is_some_and(|x| x.until.is_none())),
        "a lasting call"
    );
}

#[test]
fn a_called_wolf_fights_as_yours() {
    let mut w = world("druid");
    reach(&mut w, 6);
    kobold(&mut w, 3, 500);
    run(&mut w, "use:call_of_the_wild wait*6");
    assert!(
        said(&w).iter().any(|m| m.starts_with("Your wolf ")),
        "{:?}",
        said(&w)
    );
}

#[test]
fn a_called_wolf_slips_back_into_the_dark_at_its_time() {
    // Presence 14: eight minutes; then it goes, said by its type's own words.
    let mut w = called(6);
    run(&mut w, "skip:1h wait");
    assert_eq!(of_kind(&w, "wolf"), 0);
    assert!(
        said(&w)
            .iter()
            .any(|m| m == "The wolf slips back into the dark."),
        "{:?}",
        said(&w)
    );
}

#[test]
fn blight_poisons_everyone_it_reaches() {
    let mut w = world("witch");
    reach(&mut w, 40);
    // Frugal caster, which `levelup:auto` took with the witch's bonus picks before #2807.
    w.player_mut().talents.take("frugal_caster", None);
    let target = kobold(&mut w, 3, 500);
    let here = w.player_pos();
    w.apply(&Action::Cast(
        "blight".into(),
        Some(Pos::new(here.x + 3, here.y)),
    ));
    assert!(suffers(&w, target, "poisoned"));
    assert!(w.state.player().talents.has("frugal_caster"));
    // Level 7 × 2.4 (17), less Frugal caster's fifth.
    assert_eq!(w.state.player().mana, 26, "14");
}

#[test]
fn the_rung_talents_and_archmage_mana() {
    let content = BUILTIN.clone();
    let book = content.talents();
    let mods = |ids: &[&str]| {
        let effects = ids.iter().flat_map(|id| {
            let def = book.get(book.id(id).expect("a talent"));
            def.effects.clone()
        });
        crate::talent::TalentMods::of(&content, effects)
    };
    let every = |ids: &[&str]| {
        mods(ids)
            .magic
            .spell_mods(&["evocation", "damage", "burst", "fire"])
    };
    assert_eq!(every(&[]), crate::content::SpellMods::default());
    assert_eq!(
        (
            every(&["scroll_adept"]).scroll_rungs,
            every(&["scroll_adept"]).rungs
        ),
        (1, 0)
    );
    assert_eq!(every(&["empower"]).rungs, 1);
    assert_eq!(every(&["scroll_adept", "empower", "archmage"]).rungs, 3);
    let all = mods(&["scroll_adept", "empower", "archmage"]);
    // Archmage's half and Empower's tenth off.
    assert_eq!((all.magic.spell_mana(10), all.magic.spell_mana(1)), (4, 1));
    assert_eq!(mods(&[]).magic.spell_mana(9), 9);
}

#[test]
fn a_spell_is_paid_through_the_talents_mana_cost() {
    let mut w = world("priest");
    reach(&mut w, 12);
    let content = w.content().clone();
    w.player_mut().spells.insert(sp("remove_disease"), 1);
    w.player_mut().talents.take("frugal_caster", None);
    let cleanse = content
        .class_spell(sp("remove_disease"))
        .expect("remove disease");
    assert_eq!(
        w.state.player().spell_cost(&content, cleanse),
        9,
        "11, a fifth less"
    );
    run(&mut w, "afflict:poisoned use:remove_disease");
    assert_eq!(w.state.player().mana, 31);
    // One mana short of the cut cost: greyed out.
    w.player_mut().mana = 8;
    assert_eq!(
        own(&w, sp("remove_disease")),
        Some(Some(Unavailable::NoMana))
    );
}

#[test]
fn mage_armour_deflects_only_without_body_armour() {
    let mut w = world("wizard");
    let content = w.content().clone();
    let deflection = |w: &World| {
        let me = w.state.player();
        let d = me.defence(&content, crate::burden::Burden::Unburdened, None);
        d.bonus(crate::combat::Category::Deflection)
    };
    let before = deflection(&w);
    reach(&mut w, 25);
    assert_eq!(deflection(&w), before + 2, "a wizard wears no body armour");
}

#[test]
fn the_hags_bargain_costs_presence_for_good() {
    let mut w = world("witch");
    reach(&mut w, 60);
    let player = w.state.player;
    let presence = w.state.player().stats.score(Stat::Presence);
    let mut events = Vec::new();
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Barbs,
        &mut events
    ));
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(w.state.player().stats.score(Stat::Presence), presence - 2);
}

#[test]
fn poison_lore_hurts_the_poisoned_more() {
    let mut w = world("witch");
    reach(&mut w, 12);
    let target = kobold(&mut w, 1, 500);
    let player = w.state.player;
    let hit = crate::combat::Blow::plain(5, None);
    assert_eq!(w.lore_blow(player, target, hit).damage, 5);
    let poisoned = status(&w, "poisoned");
    let mut events = Vec::new();
    w.afflict(target, poisoned, 1, None, &mut events);
    assert_eq!(w.lore_blow(player, target, hit).damage, 7);
}

const PRIESTS: &str = "use:blessing wait*3 xp:800 levelup:auto drain:1 use:blessing";

/// A priest's run after [`PRIESTS`], and its replay.
fn priest_casting() -> (World, Replay) {
    let spec: CharacterSpec = "human,female,priest".parse().expect("a character");
    let mut w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut replay = Replay::new(&w);
    for action in parse_actions(PRIESTS).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn casts_replay_the_same() {
    let (w, replay) = priest_casting();
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn casts_save_the_same() {
    let (w, _) = priest_casting();
    let bytes = crate::save::encode(&w);
    let loaded = crate::save::decode(&bytes, BUILTIN.clone()).expect("loads");
    assert_eq!(loaded.state(), w.state());
}

#[test]
fn a_cast_is_written_and_read_as_action_text() {
    let text = Action::Cast("frost".into(), Some(Pos::new(4, 7))).to_string();
    assert_eq!(text, "use:frost:4,7");
    assert_eq!(
        text.parse::<Action>(),
        Ok(Action::Cast("frost".into(), Some(Pos::new(4, 7))))
    );
}

/// Sets every spell of `files` to `difficulty` (the miscast tests: 1, a cast that never fails;
/// 78, one that always fails, by far), each at its built-in cost (its `mana` given outright, as
/// the difficulty would move it), and the kits' random scrolls drawn below 79 so that some spell
/// is still below their bound.
pub(in crate::world) fn every_spell_at(files: &mut crate::content::ContentFiles, difficulty: u8) {
    let builtin = crate::test_support::builtin();
    let rules = builtin.spell_rules().expect("the cost table");
    files.edit_table("classes", |text| {
        text.replace("below_difficulty = 18", "below_difficulty = 79")
    });
    files.edit_table("spells", |text| {
        let id = (text.lines())
            .find_map(|l| l.strip_prefix("id = \""))
            .map(|l| l.trim_end_matches('"').to_string());
        let cost = (id.as_deref())
            .and_then(|id| builtin.spell_id(id))
            .filter(|&s| builtin.spell(s).mana.is_none())
            .map(|s| rules.mana(builtin.spell(s), 0));
        let lines = text.lines().map(|l| match l.starts_with("difficulty = ") {
            true => match cost {
                Some(cost) => format!("difficulty = {difficulty}\nmana = {cost}"),
                None => format!("difficulty = {difficulty}"),
            },
            false => l.to_string(),
        });
        lines.collect::<Vec<_>>().join("\n") + "\n"
    });
}
