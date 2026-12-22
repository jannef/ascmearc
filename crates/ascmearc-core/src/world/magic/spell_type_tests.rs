//! The spell types (`world/magic/spell_type.rs`, `[types]` in `data/spells.toml`): fire's burn and the
//! fire it leaves, cold's numbing and what it freezes and puts out, and who reads them.

use super::caster_tests::{kobold_at, sp};
use super::spell::Caster;
use crate::action::{Action, Event};
use crate::character::CharacterSpec;
use crate::combat::Strike;
use crate::content::{Burst, ContentFiles, Reading, StatusId};
use crate::stats::{PerStat, Stats};
use crate::world::*;
use std::sync::LazyLock;

/// A lit hall with a pond (x 5 to 7, y 2 to 4), the player at (2, 3), and a kobold walled up in a
/// closet (`kobold_at` copies one).
const HALL: &str = "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
    ######################\n#..................#K#\n#....~~~...........###\n#.@..~~~...........#\n\
    #....~~~...........#\n#..................#\n####################\n'''\n\
    [legend]\n\"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
    \"~\" = { terrain = \"water\" }\n\
    \"K\" = { terrain = \"floor\", creature = \"kobold\" }\n";

pub(in crate::world) fn files() -> ContentFiles {
    let mut files = super::caster_tests::files();
    files.insert("levels/hall.toml", HALL);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n",
    );
    files
}

/// The content of [`files`], loaded once for the tests that start a world for every sample.
pub(super) static HALL_CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&files()).expect("content")));

pub(in crate::world) fn start(content: Arc<Content>, seed: u64) -> World {
    let spec: CharacterSpec = "human,wizard".parse().expect("a character");
    // Not Keen ears: a Griffin (some seeds' sign) holds it from birth.
    let spec = spec.with_talents(vec!["deep_lungs".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(content.clone(), "hall", Some(seed), Some(&spec), None, true)
        .expect("world");
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    for spell in ["fireball", "frost", "scorching_ray", "ray_of_frost"]
        .into_iter()
        .chain(["magic_missile", "blight", "grave_breath"])
    {
        w.player_mut()
            .spells
            .insert(sp(spell), crate::skills::Trained::at(10));
    }
    w
}

fn hall(seed: u64) -> World {
    start(Arc::new(Content::load(&files()).expect("content")), seed)
}

pub(super) fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect("a status")
}

pub(in crate::world) fn cell(x: i32, y: i32) -> Pos {
    Pos::new(x, y)
}

/// `target` stands at `at` again, whole and untouched by any status.
pub(super) fn put_back(w: &mut World, target: ActorId, at: Pos) {
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&target).expect("there");
    actor.pos = at;
    actor.hp = 10_000;
    actor.edit(&content).effects = Default::default();
}

/// The player, whole and with mana, untrained so no rank grows the dice, casts `spell` at `at`:
/// what the cast did to `target`.
pub(in crate::world) fn cast(
    w: &mut World,
    spell: &str,
    at: Pos,
    target: Option<ActorId>,
) -> Vec<Strike> {
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w.edit_player().mana_base = 400;
    w.player_mut().mana = 400;
    w.player_mut().weapon_skills = Default::default();
    *w.perception = w.computed_perception();
    let out = w.apply(&Action::Cast(spell.into(), Some(at)));
    (out.events.iter())
        .filter_map(|e| match e {
            Event::Attacked {
                target: t,
                strike: Some(strike),
                ..
            } if Some(*t) == target => Some(*strike),
            _ => None,
        })
        .collect()
}

/// A Fireball at a kobold (made a `creature` if one is named), the fire's rider rigged to fall
/// just under its chance (`burns`) or on it: whether the kobold burns.
fn fireball_burns(creature: Option<&str>, burns: bool) -> bool {
    let mut w = hall(1);
    let at = cell(12, 3);
    let target = kobold_at(&mut w, (10, 0), 10_000);
    if let Some(id) = creature {
        let id = w.content().creature_id(id).expect("a creature");
        w.edit_actor(target).expect("there").creature = id;
    }
    put_back(&mut w, target, at);
    let fire = w.content().damage_type_id("fire");
    let chance = u32::from(
        (w.content().spell_type(fire).and_then(|r| r.rider))
            .expect("fire's rider")
            .chance,
    );
    let wanted = if burns { chance - 1 } else { chance };
    let label = format!("spell_type/rider/player/{}", w.state.actors.key(target));
    crate::test_support::rig(&mut w, &label, |rng| rng.below(100) == wanted);
    cast(&mut w, "fireball", at, Some(target));
    w.state.actors[&target].effects.has(status(&w, "burning"))
}

#[test]
fn fire_burns_when_its_draw_falls_under_the_riders_chance() {
    assert!(fireball_burns(None, true));
}

#[test]
fn fire_does_not_burn_when_its_draw_falls_on_the_riders_chance() {
    assert!(!fireball_burns(None, false));
}

#[test]
fn what_is_immune_to_fire_never_burns() {
    assert!(!fireball_burns(Some("hell_hound"), true));
}

/// A kobold at (12, 3) set burning by no one: the hall, it, and the ember light's id.
fn burning_kobold() -> (World, ActorId, crate::content::LightId) {
    let mut w = hall(1);
    let target = kobold_at(&mut w, (10, 0), 10_000);
    let burning = status(&w, "burning");
    w.afflict(target, burning, 1, None, &mut Vec::new());
    *w.perception = w.computed_perception();
    let ember = w.content().light_id("ember").expect("ember");
    (w, target, ember)
}

/// Whether the perceived lights hold `ember` on `target`'s cell.
fn sheds(w: &World, target: ActorId, ember: crate::content::LightId) -> bool {
    let at = w.state.actors[&target].pos;
    (w.perception().light_sources().iter())
        .any(|s| s.pos() == Some(at) && s.preset() == Some(ember))
}

#[test]
fn a_burning_creature_sheds_the_embers_small_light() {
    let (w, target, ember) = burning_kobold();
    assert!(sheds(&w, target, ember));
    assert!(w.content().light(ember).radius <= 1, "a small one");
}

#[test]
fn a_creature_not_burning_sheds_no_ember() {
    let (mut w, target, ember) = burning_kobold();
    let burning = status(&w, "burning");
    w.edit_actor(target).expect("there").effects.remove(burning);
    *w.perception = w.computed_perception();
    assert!(!sheds(&w, target, ember));
}

#[test]
fn look_shows_a_seen_creature_burning() {
    let (w, target, _) = burning_kobold();
    let burning = status(&w, "burning");
    assert!(w.perception().effects_of(target).any(|s| s == burning));
}

#[test]
fn burning_goes_out_by_itself_within_a_minute_and_costs_hit_points() {
    let (mut w, target, _) = burning_kobold();
    let burning = status(&w, "burning");
    let (at, hp) = (w.state.actors[&target].pos, w.state.actors[&target].hp);
    let mut waited = 0;
    while w.state.actors[&target].effects.has(burning) && waited < 60 {
        w.apply(&Action::Wait);
        w.state.actors.get_mut(&target).expect("there").pos = at;
        waited += 1;
    }
    assert!(!w.state.actors[&target].effects.has(burning), "burnt out");
    assert!(w.state.actors[&target].hp < hp, "and it cost hit points");
}

#[test]
fn a_step_into_water_puts_it_out_and_dry_ground_does_not() {
    let mut w = hall(1);
    let burning = status(&w, "burning");
    let player = w.state.player;
    let mut events = Vec::new();
    w.afflict(player, burning, 3, None, &mut events);
    w.apply(&Action::Move(crate::geom::Dir::E));
    assert_eq!(w.player_pos(), cell(3, 3));
    assert!(w.state.player().effects.has(burning), "dry ground");
    w.apply(&Action::Move(crate::geom::Dir::E));
    assert!(w.state.player().effects.has(burning), "dry ground");
    w.apply(&Action::Move(crate::geom::Dir::E));
    assert_eq!(w.player_pos(), cell(5, 3), "in the pond");
    assert!(!w.state.player().effects.has(burning), "put out");
    let told: Vec<String> = w.messages().iter().map(|m| m.display()).collect();
    assert!(
        told.iter().any(|m| m == "The flames go out."),
        "and told: {told:?}"
    );
}

/// A Ray of frost at a kobold, its attack roll rigged to `rolled` (the rider a cold spell lays,
/// Numbing cold's, now the type's): whether the kobold is left Sluggish.
fn ray_of_frost_numbs(rolled: crate::test_support::Rolled) -> bool {
    let mut w = hall(1);
    let at = cell(4, 3);
    let target = kobold_at(&mut w, (2, 0), 10_000);
    put_back(&mut w, target, at);
    let label = format!("cast/strike/player/{}", w.state.actors.key(target));
    crate::test_support::rig_each(&mut w, &[(&label, &|rng| rolled.rolls(rng))]);
    let strikes = cast(&mut w, "ray_of_frost", at, Some(target));
    assert_eq!(
        strikes[0].is_hit(),
        rolled != crate::test_support::Rolled::Miss
    );
    w.state.actors[&target].effects.has(status(&w, "sluggish"))
}

#[test]
fn cold_numbs_a_target_it_harms() {
    assert!(ray_of_frost_numbs(crate::test_support::Rolled::Hit));
}

#[test]
fn cold_leaves_a_target_it_missed_unnumbed() {
    assert!(!ray_of_frost_numbs(crate::test_support::Rolled::Miss));
}

#[test]
fn another_types_spell_does_not_numb_and_a_cold_one_ends_burning() {
    let mut w = hall(1);
    let (sluggish, burning) = (status(&w, "sluggish"), status(&w, "burning"));
    let at = cell(12, 3);
    let target = kobold_at(&mut w, (10, 0), 10_000);
    put_back(&mut w, target, at);
    cast(&mut w, "fireball", at, Some(target));
    assert!(!w.state.actors[&target].effects.has(sluggish), "not cold");
    put_back(&mut w, target, at);
    let mut events = Vec::new();
    w.afflict(target, burning, 2, None, &mut events);
    cast(&mut w, "frost", at, Some(target));
    let effects = &w.state.actors[&target].effects;
    assert!(!effects.has(burning), "the flames are out");
    assert!(effects.has(sluggish), "and it is numb");
}

#[test]
fn a_ray_of_frost_freezes_the_cell_it_strikes_and_a_scorching_ray_melts_it() {
    let mut w = hall(1);
    let aim = cell(5, 3);
    cast(&mut w, "ray_of_frost", aim, None);
    let level = w.state.current();
    assert!(level.ice_at(aim).is_some(), "the cell aimed at");
    for p in [cell(6, 3), cell(7, 3), cell(5, 2), cell(5, 4)] {
        assert!(level.ice_at(p).is_none(), "that cell alone: {p:?}");
    }
    cast(&mut w, "scorching_ray", aim, None);
    assert!(w.state.current().ice_at(aim).is_none(), "melted");
    // At a creature it is the creature's cell.
    let target = kobold_at(&mut w, (4, 0), 10_000);
    put_back(&mut w, target, cell(6, 3));
    let strikes = cast(&mut w, "ray_of_frost", cell(8, 3), Some(target));
    assert_eq!(strikes.len(), 1);
    assert!(w.state.current().ice_at(cell(6, 3)).is_some());
    assert!(w.state.current().ice_at(cell(7, 3)).is_none());
}

#[test]
fn a_burst_freezes_or_melts_by_its_type_with_no_field_on_the_spell() {
    let mut w = hall(1);
    assert_eq!(w.content().spell(sp("frost")).look.ice, None);
    assert_eq!(w.content().spell(sp("fireball")).look.ice, None);
    cast(&mut w, "frost", cell(6, 3), None);
    let frozen = |w: &World| {
        (2..=4)
            .flat_map(|y| (5..=7).map(move |x| cell(x, y)))
            .filter(|&p| w.state.current().ice_at(p).is_some())
            .count()
    };
    assert_eq!(frozen(&w), 9, "the whole pond");
    let um = w.state.current().ice_at(cell(6, 3)).expect("ice").um;
    assert_eq!(um, 100_000, "100 mm, as Frost's field said");
    cast(&mut w, "fireball", cell(6, 3), None);
    assert_eq!(frozen(&w), 0, "melted");
}

#[test]
fn a_spells_own_field_stands_in_for_its_types() {
    let mut files = files();
    let text = "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"frost\"\nname = \"Frost\"\ndescription = \"x\"\ndifficulty = 14\n\
                school = \"evocation\"\nkind = \"damage\"\nshape = \"burst\"\n\
                resolution = \"area\"\ndamage_type = \"cold\"\nrange = 10\nradius = 2\n\
                damage = \"2d6\"\n[spell.cast]\nfrost = 10\n";
    files.insert("data/spells/frost.toml", text);
    let mut w = start(Arc::new(Content::load(&files).expect("loads")), 1);
    cast(&mut w, "frost", cell(6, 3), None);
    let um = w.state.current().ice_at(cell(6, 3)).expect("ice").um;
    assert_eq!(um, 10_000, "its own 10 mm");
}

#[test]
fn a_fire_burst_leaves_a_fire_on_its_centre_and_frost_puts_it_out() {
    let mut w = hall(1);
    let at = cell(12, 3);
    let lasts = crate::time::Duration::seconds(60);
    let before = w.state.time;
    cast(&mut w, "fireball", at, None);
    let fires = &w.state.current().fires;
    assert_eq!(
        fires.keys().copied().collect::<Vec<_>>(),
        [at],
        "its centre"
    );
    let fire = fires[&at];
    assert!(fire.until <= w.state.time + lasts && fire.until >= before + lasts);
    assert_eq!(
        fire.light,
        w.content().light_id("arrow_fire").expect("light")
    );
    // A cast later the fire stays where it was: it never spreads.
    w.apply(&Action::Wait);
    assert_eq!(w.state.current().fires.len(), 1);
    cast(&mut w, "frost", cell(13, 3), None);
    assert!(w.state.current().fires.is_empty(), "doused by the burst");
    // A ray of frost puts out the one it strikes.
    w.lay_fire(cell(4, 3), fire.light, 60);
    cast(&mut w, "ray_of_frost", cell(4, 3), None);
    assert!(w.state.current().fires.is_empty(), "doused by the ray");
}

#[test]
fn a_fire_is_laid_on_walkable_ground_only() {
    let mut w = hall(1);
    let light = w.content().light_id("ember").expect("light");
    w.lay_fire(cell(0, 0), light, 60);
    assert!(w.state.current().fires.is_empty(), "not in a wall");
}

#[test]
fn a_burst_that_is_no_spell_reads_no_type() {
    let mut w = hall(1);
    let burst = Burst {
        spell: String::new(),
        radius: 2,
        damage: crate::dice::Roll::fixed(1),
        reroll: 0,
        kind: w.content().damage_type_id("fire"),
        blast: 0,
        ice: None,
    };
    let at = cell(12, 3);
    let mut events = Vec::new();
    w.cast_burst(Caster::Place, (at, at), &burst, &mut events);
    assert!(w.state.current().fires.is_empty(), "no fire left");
}

#[test]
fn the_rider_hook_stays_for_a_talent_beside_the_types_own() {
    let mut files = files();
    let text = "[[talent]]\nid = \"scorcher\"\nname = \"Scorcher\"\ntree = \"spellcraft\"\n\
                description = \"x\"\nsystems = [\"spells\"]\neffects = [{ kind = \"spell_mod\", \
                rider = { status = \"sluggish\", severity = 1 }, when = [\"fire\"] }]\n";
    files.insert("data/talents/scorcher.toml", text);
    let mut w = start(Arc::new(Content::load(&files).expect("loads")), 1);
    w.player_takes("scorcher", None);
    let sluggish = status(&w, "sluggish");
    let at = cell(12, 3);
    let target = kobold_at(&mut w, (10, 0), 10_000);
    put_back(&mut w, target, at);
    cast(&mut w, "fireball", at, Some(target));
    assert!(
        w.state.actors[&target].effects.has(sluggish),
        "the talent's"
    );
}

#[test]
fn the_menu_and_the_dump_say_the_rule_after_the_roll() {
    let w = hall(1);
    let view = w.perception();
    let text = |id: &str| {
        (view.own_spell_roll(sp(id))).map(|r| crate::test_support::english_of(&w.content, &r.text))
    };
    assert_eq!(text("ray_of_frost").as_deref(), Some("2d6 cold, numbs"));
    assert_eq!(
        text("scorching_ray")
            .as_deref()
            .map(|t| t.split_once(' ').map(|x| x.1.to_string())),
        Some(Some("fire, burns one in four".to_string()))
    );
    // The dice left out: they grow with the score.
    let rule = |id: &str| {
        let text = crate::test_support::english_of(
            &w.content,
            &view.own_spell_roll(sp(id)).expect("a roll").text,
        );
        text.split_once(", ").map(|x| x.1.to_string())
    };
    // Magic missile never shoves (`shove = false`): force's words are left unsaid.
    assert_eq!(rule("magic_missile"), None);
    assert_eq!(rule("blight").as_deref(), Some("poisons"));
    assert_eq!(rule("grave_breath").as_deref(), Some("bites the wounded"));
}

#[test]
fn a_backfired_scroll_of_a_type_carries_its_rule() {
    // A cold spell's scroll going wrong in the reader's face numbs them too (the design's §4).
    let mut w = hall(1);
    let sluggish = status(&w, "sluggish");
    let object = w
        .content()
        .object_id("scroll_of_frost")
        .expect("the scroll");
    let content = w.content().clone();
    let Some(Reading::Cast(scroll)) = content.object(object).read else {
        panic!("a spell's scroll");
    };
    w.player_mut().hp = 1000;
    let mut events = Vec::new();
    w.backfire_spell(scroll.spell, object, &mut events);
    assert!(w.state.player().effects.has(sluggish));
}
#[test]
fn zz_probe_noise() {
    for (spell, old) in [("frost", true), ("frost", false), ("rime", false)] {
        let mut f = files();
        if old { f.replace_in_table("data/spells/frost.toml", "noise = { sound = \"explosion\", loudness = 40 }", ""); }
        let c = Arc::new(Content::load(&f).unwrap());
        let mut woke = 0;
        for seed in 0..20 {
            let mut w = start(c.clone(), seed);
            w.player_mut().spells.insert(sp("rime"), crate::skills::Trained::at(10));
            let sleeper = kobold_at(&mut w, (14, 0), 10_000);
            put_back(&mut w, sleeper, cell(16, 3));
            let asleep = status(&w, "asleep");
            let content = w.content.clone();
            let a = w.state.actors.get_mut(&sleeper).unwrap();
            a.edit(&content).effects.add(asleep, content.status(asleep), 1, None);
            let dist = if spell == "frost" { cell(10, 3) } else { cell(4, 3) };
            cast(&mut w, spell, dist, None);
            woke += u32::from(!w.state.actors[&sleeper].effects.has(asleep));
        }
        println!("PROBE {spell} old data {old}: sleeper woke in {woke} of 20");
    }
}
