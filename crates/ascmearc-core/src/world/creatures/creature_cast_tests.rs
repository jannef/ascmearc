//! Creatures' spells (`creature_cast.rs`): a caster
//! casts the spells of its list through the player's spell code while it has the mana and they
//! go, else fights; low-level casters are rare and know only the weakest spells.

use crate::action::{AttackKind, Event, parse_actions};
use crate::content::ContentFiles;
use crate::replay::Replay;
use crate::test_support::run;
use crate::world::*;

/// The built-in content with `map`: the player at `@`, a caster of type `caster` at `k`, a
/// creature of type `friend` at `f` (of the caster's faction), each hostile by its type.
fn world(map: &str, caster: &str, friend: &str) -> World {
    let mut w = fresh(map, caster, friend);
    let content = w.content.clone();
    // Gear rolled with it (an amulet of mana, say) would change its pool.
    for a in w
        .state
        .actors
        .values_mut()
        .filter(|a| a.id != w.state.player)
    {
        a.edit(&content).inventory.set_stacks(Vec::new(), &content);
        a.edit(&content)
            .inventory
            .set_equipment(Default::default(), &content);
    }
    w
}

/// [`world`] as it starts, gear and all.
fn fresh(map: &str, caster: &str, friend: &str) -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_room.toml",
        &format!(
            "name = \"Test\"\nambient = [200, 200, 200, 0]\nmap = '''\n{map}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"{caster}\" }}\n\
             \"f\" = {{ terrain = \"floor\", creature = \"{friend}\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_room.toml",
        "name = \"T\"\nstart_level = \"test_room\"\nhp = 400\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    World::new(content, "test_room", None).expect("world")
}

/// A hall, the player four cells from the caster.
const HALL: &str = "\
############
#..........#
#..@...k...#
#..........#
############
";

fn of(w: &World, kind: &str) -> ActorId {
    let kind = w.content.creature_id(kind).expect("a type");
    (w.state.actors.values())
        .find(|a| a.creature == kind)
        .expect("there")
        .id
}

fn said(w: &World, text: &str) -> bool {
    w.messages().iter().any(|m| m.text.contains(text))
}

fn status(w: &World, id: &str) -> crate::content::StatusId {
    w.content.status_id(id).expect("a status")
}

/// The attacks in `outs` by `by`: their kind.
fn attacks_by(outs: &[Outcome], by: ActorId) -> Vec<AttackKind> {
    (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match *e {
            Event::Attacked { attacker, kind, .. } if attacker == by => Some(kind),
            _ => None,
        })
        .collect()
}

#[test]
fn a_shaman_casts_spark_through_the_spell_code_and_pays_mana() {
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    let mana = w.state.actors[&shaman].mana;
    let hp = w.state.player().hp;
    let outs = run(&mut w, "wait");
    assert_eq!(attacks_by(&outs, shaman), [AttackKind::Spell]);
    assert!(said(&w, "The kobold shaman casts spark at you!"));
    // Its blow is said as a spell's, and hurts: spark never misses.
    assert!(said(&w, "The spark"), "{:?}", w.messages());
    assert!(w.state.player().hp < hp);
    let spark = w.content.spell_id("spark").expect("spark");
    let cost = w.state.actors[&shaman].spell_cost(&w.content, w.content.spell(spark));
    assert_eq!(w.state.actors[&shaman].mana, mana - cost);
    // It stood where it was: in reach, it casts rather than steps.
    assert_eq!(w.state.actors[&shaman].pos, Pos::new(7, 2));
}

/// The casts of the perceived spell effects in `outs`.
fn casts(outs: &[Outcome]) -> Vec<Option<crate::action::SpellCast>> {
    (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match e {
            Event::Spell { cast, .. } => Some(*cast),
            _ => None,
        })
        .collect()
}

#[test]
fn a_seen_casters_spark_is_told_as_its_cast_in_its_school() {
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    let outs = run(&mut w, "wait");
    let spark = w.content.spell(w.content.spell_id("spark").expect("spark"));
    let by = crate::action::SpellCast {
        by: shaman,
        school: spark.school,
    };
    assert_eq!(casts(&outs), [Some(by)]);
}

#[test]
fn an_unseen_casters_spark_is_seen_but_not_who_cast_it() {
    // An invisible shaman's spark is light itself and seen, but not the shaman casting it.
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    w.afflict(shaman, status(&w, "invisible"), 1, None, &mut Vec::new());
    let mana = w.state.actors[&shaman].mana;
    let outs = run(&mut w, "wait");
    assert!(!w.perception.shows(shaman), "unseen");
    assert!(w.state.actors[&shaman].mana < mana, "it cast");
    assert_eq!(casts(&outs), [None]);
}

#[test]
fn out_of_mana_a_caster_closes_in_and_fights_never_idle() {
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    w.state.actors.get_mut(&shaman).expect("there").mana = 0;
    let outs = run(&mut w, "wait*8");
    let pos = w.state.actors[&shaman].pos;
    assert_eq!(pos.chebyshev(w.player_pos()), 1, "it closed in: {pos:?}");
    let kinds = attacks_by(&outs, shaman);
    assert!(kinds.contains(&AttackKind::Melee), "{kinds:?}");
    assert!(kinds.iter().all(|&k| k == AttackKind::Melee), "{kinds:?}");
}

#[test]
fn a_hex_falls_once_then_the_harm_follows() {
    let mut w = world(HALL, "barrow_wight", "kobold");
    let wight = of(&w, "barrow_wight");
    let weakened = status(&w, "weakened");
    run(&mut w, "wait");
    assert!(said(&w, "The barrow wight casts hex of weakness at you!"));
    assert!(w.state.player().effects.has(weakened));
    // Hexed already, it closes in for its grave breath (a cone of 3) instead.
    let outs = run(&mut w, "wait*3");
    assert!(said(&w, "casts grave breath at you!"), "{:?}", w.messages());
    assert!(attacks_by(&outs, wight).contains(&AttackKind::Spell));
}

#[test]
fn a_buff_first_then_the_heaviest_spell_that_goes() {
    let mut w = world(HALL, "lich", "kobold");
    let lich = of(&w, "lich");
    let hasted = status(&w, "hasted");
    run(&mut w, "wait");
    assert!(said(&w, "The lich casts haste."));
    assert!(w.state.actors[&lich].effects.has(hasted));
    run(&mut w, "wait");
    assert!(said(&w, "The lich casts chain lightning at you!"));
}

#[test]
fn a_healer_mends_a_hurt_friend_beside_it() {
    let map = "\
############
#..........#
#..@...fk..#
#..........#
############
";
    let mut w = world(map, "kobold_shaman", "kobold");
    let kobold = of(&w, "kobold");
    let max = w.state.actors[&kobold].max_hp();
    let k = w.state.actors.get_mut(&kobold).expect("there");
    k.hp = 1;
    // It stays beside the shaman.
    k.energy = i64::MIN / 4;
    run(&mut w, "wait");
    assert!(said(&w, "The kobold shaman casts mend on the kobold."));
    let hp = w.state.actors[&kobold].hp;
    assert!(hp > 1 && hp <= max, "{hp}");
}

#[test]
fn an_area_spell_spares_the_casters_friends() {
    // The goblin wizard's burning hands would catch the goblin beside the player: it sparks.
    let map = "\
##########
#........#
#.@fk....#
#........#
##########
";
    let mut w = world(map, "goblin_wizard", "goblin");
    // The goblin stands in the way of a bolt's clear line; it moves first, so hold it.
    let goblin = of(&w, "goblin");
    w.state.actors.get_mut(&goblin).expect("there").energy = i64::MIN / 4;
    let wizard = of(&w, "goblin_wizard");
    w.state.actors.get_mut(&wizard).expect("there").pos = Pos::new(3, 1);
    let burning = w.content.spell_id("burning_hands").expect("a spell");
    let at = w.player_pos();
    let cast = w.creature_spell(wizard, w.state.player, at);
    assert!(cast.is_some_and(|(s, _)| s != burning), "{cast:?}");
    // Alone, it burns.
    w.state.actors.remove(&goblin);
    let cast = w.creature_spell(wizard, w.state.player, at);
    assert_eq!(cast.map(|(s, _)| s), Some(burning));
}

/// The hall with a hobgoblin warcaster (frost, a burst; arcane bolt, a line; magic missile, a
/// bolt) of mana enough for anything; the warcaster.
fn warcaster() -> (World, ActorId) {
    let mut w = world(HALL, "hobgoblin_warcaster", "kobold");
    let caster = of(&w, "hobgoblin_warcaster");
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    (w, caster)
}

/// The spell the warcaster would cast at the player now.
fn its_choice(w: &mut World, caster: ActorId) -> Option<crate::content::SpellId> {
    let at = w.player_pos();
    w.creature_spell(caster, w.state.player, at).map(|(s, _)| s)
}

#[test]
fn its_area_spell_cooldown_off_the_warcaster_chooses_frost() {
    let (mut w, caster) = warcaster();
    assert_eq!(its_choice(&mut w, caster), Some(spell(&w, "frost")));
}

#[test]
fn an_area_spell_cast_takes_its_cooldown() {
    let (mut w, caster) = warcaster();
    run(&mut w, "wait");
    assert!(said(&w, "casts frost at you!"), "{:?}", w.messages());
    assert!(
        w.state.actors[&caster]
            .effects
            .has(status(&w, "area_spell"))
    );
}

#[test]
fn cooling_it_casts_the_first_on_its_list_that_harms_no_area() {
    let (mut w, caster) = warcaster();
    let cooling = status(&w, "area_spell");
    w.afflict(caster, cooling, 1, None, &mut Vec::new());
    assert_eq!(its_choice(&mut w, caster), Some(spell(&w, "magic_missile")));
}

#[test]
fn every_caster_has_an_area_cooldown_and_only_a_caster() {
    let content = crate::test_support::builtin();
    for def in content.creature_defs() {
        assert_eq!(
            def.area_cooldown.is_some(),
            !def.spells.is_empty(),
            "{}",
            def.id
        );
    }
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/creatures/odd.toml",
        "[[creature]]\nid = \"odd\"\nname = \"odd\"\nglyph = \"o\"\nfg = \"#808080\"\n\
         weight = 30000\narea_cooldown = 30\n",
    );
    let err = Content::load(&files).expect_err("no spells").to_string();
    assert!(err.contains("`area_cooldown` needs `spells`"), "{err}");
}

#[test]
fn silenced_it_casts_nothing() {
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    let silenced = status(&w, "silenced");
    let mut events = Vec::new();
    w.afflict(shaman, silenced, 50, None, &mut events);
    let at = w.player_pos();
    assert_eq!(w.creature_spell(shaman, w.state.player, at), None);
    assert_eq!(w.spell_reach_at(shaman, w.state.player), None);
    let outs = run(&mut w, "wait");
    assert!(!attacks_by(&outs, shaman).contains(&AttackKind::Spell));
}

/// A silenced nymph (Mesmerise a sign, Magic missile spoken) still mesmerises, and casts no
/// Magic missile; webbed, it casts neither (the spell components design §11).
#[test]
fn a_silenced_caster_casts_only_its_silent_spells() {
    let mut w = world(HALL, "nymph", "kobold");
    let nymph = of(&w, "nymph");
    let (player, at) = (w.state.player, w.player_pos());
    let (mesmerise, missile) = (spell(&w, "mesmerise"), spell(&w, "magic_missile"));
    assert_eq!(
        w.creature_spell(nymph, player, at),
        Some((mesmerise, player))
    );
    let mut events = Vec::new();
    w.afflict(nymph, status(&w, "silenced"), 50, None, &mut events);
    assert_eq!(
        w.creature_spell(nymph, player, at),
        Some((mesmerise, player))
    );
    // Already transfixed, the player is no hex's target: spoken, the missile stays unsaid.
    w.afflict(player, status(&w, "transfixed"), 2, None, &mut events);
    assert_eq!(w.creature_spell(nymph, player, at), None);
    let silenced = status(&w, "silenced");
    w.edit_actor(nymph).expect("nymph").effects.remove(silenced);
    assert_eq!(w.creature_spell(nymph, player, at), Some((missile, player)));
    // Webbed, its arms are bound: neither goes, and it closes on no spell's reach.
    w.afflict(nymph, status(&w, "webbed"), 6, None, &mut events);
    let transfixed = status(&w, "transfixed");
    w.edit_player().effects.remove(transfixed);
    assert_eq!(w.creature_spell(nymph, player, at), None);
    assert_eq!(w.spell_reach_at(nymph, player), None);
}

/// A shaman with a sword and a shield in hand has no hand to sign Spark with: it casts nothing
/// (the spell components design §11).
#[test]
fn hands_full_a_caster_casts_no_gestured_spell() {
    let mut w = world(HALL, "kobold_shaman", "kobold");
    let shaman = of(&w, "kobold_shaman");
    let (player, at) = (w.state.player, w.player_pos());
    let content = w.content.clone();
    let me = w.state.actors.get_mut(&shaman).expect("shaman");
    for id in ["long_sword", "small_shield"] {
        let object = content.object_id(id).expect(id);
        let item = me
            .edit(&content)
            .inventory
            .push(crate::object::Stack::new(object, 1), &content);
        let slot = crate::equipment::free_slot(&content, me.equipment(), object).expect("a hand");
        let slots = crate::equipment::slots_taken(&content, object, slot);
        me.edit(&content).inventory.put_on(&slots, item, &content);
    }
    assert_eq!(w.creature_spell(shaman, player, at), None);
}

fn spell(w: &World, id: &str) -> crate::content::SpellId {
    w.content.spell_id(id).expect("a spell")
}

/// The hall with a dark wizard after six turns of its fight, and the replay of them.
fn caster_fight() -> (World, Replay) {
    let mut w = fresh(HALL, "dark_wizard", "kobold");
    let mut replay = Replay::new(&w);
    for action in parse_actions("wait*6").expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    (w, replay)
}

#[test]
fn a_fight_with_casters_replays_exactly() {
    let (w, replay) = caster_fight();
    // The fixture's level is not a shipped scenario's: verify against the same content.
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(w.content.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
}

#[test]
fn a_fight_with_casters_saved_goes_on_identically() {
    let (mut w, _) = caster_fight();
    let bytes = crate::save::encode(&w);
    let mut loaded = crate::save::decode(&bytes, w.content.clone()).expect("loads");
    run(&mut w, "wait*3");
    run(&mut loaded, "wait*3");
    assert_eq!(loaded.state_hash(), w.state_hash());
}

#[test]
fn a_magic_missile_flies_past_the_casters_friend_to_the_player() {
    // The warcaster's kobold stands between it and the player: no clear line, but a seeking
    // bolt needs none.
    let map = "\
############
#..........#
#..@.f.k...#
#..........#
############
";
    let mut w = world(map, "hobgoblin_warcaster", "kobold");
    let caster = of(&w, "hobgoblin_warcaster");
    let friend = of(&w, "kobold");
    w.state.actors.get_mut(&friend).expect("there").energy = i64::MIN / 4;
    w.state.actors.get_mut(&caster).expect("there").mana = 1000;
    // Its area spells cooling: the magic missile is what is left.
    let cooling = status(&w, "area_spell");
    w.afflict(caster, cooling, 1, None, &mut Vec::new());
    let missile = w.content.spell_id("magic_missile").expect("a spell");
    let at = w.player_pos();
    let cast = w.creature_spell(caster, w.state.player, at);
    assert_eq!(cast.map(|(s, _)| s), Some(missile));
    let (hp, kobold) = (w.state.player().hp, w.state.actors[&friend].hp);
    let outs = run(&mut w, "wait");
    assert!(
        said(&w, "casts magic missile at you!"),
        "{:?}",
        w.messages()
    );
    let struck: Vec<ActorId> = (outs.iter().flat_map(|o| &o.events))
        .filter_map(|e| match *e {
            Event::Attacked {
                attacker, target, ..
            } if attacker == caster => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(struck, [w.state.player]);
    assert!(w.state.player().hp < hp);
    assert_eq!(w.state.actors[&friend].hp, kobold, "the friend untouched");
}
