//! The casters' class tables in the world: the priest's,
//! druid's, wizard's, and witch's level tables, their spells (migrated onto the one cast path,
//! Paid in mana by the spell level), and the passives with rules of their own.

use crate::ability::{Ability, Unavailable};
use crate::character::CharacterSpec;
use crate::content::{LevelKind, SpellId};
use crate::stats::Stat;
use crate::test_support::{
    act, english_of, here_mut, kobold_at, last, learn, level_to_spent, no_miscasts, peek, refuses,
    replays_and_saves, run, said, showcase_caster, spell_id, status,
};
use crate::world::*;

/// A human of `class` in the showcase (seed 7), with their kit, born under no sign, every score
/// 14, and plenty of mana.
fn world(class: &str) -> World {
    showcase_caster(no_miscasts(), class)
}

fn suffers(world: &World, who: ActorId, id: &str) -> bool {
    world.state.actors[&who].effects.has(status(world, id))
}

fn own(world: &World, spell: SpellId) -> Option<Option<Unavailable>> {
    (world.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Spell(spell))
        .map(|a| a.unavailable)
}

/// [`level_to_spent`], mana topped up again.
fn reach(w: &mut World, level: u8) {
    level_to_spent(w, level);
    w.player_mut().mana = 40;
}

/// The first harms of the wizard and the witch: everyone in the fan is hurt by the one roll, with
/// no hit roll to miss, and whoever stands aside is not.
#[test]
fn a_starting_caster_breathes_a_short_fan_that_needs_no_hit_roll() {
    for (class, spell) in [("wizard", "burning_hands"), ("witch", "grave_breath")] {
        let mut w = world(class);
        w.player_takes(spell, None);
        let id = w.content().spell_id(spell).expect("the spell");
        assert!(w.state.player().knows_spell(w.content(), id), "{class}");
        let within = [(1, 0), (2, 1), (3, -1)].map(|at| kobold_at(&mut w, at, 100));
        let aside = kobold_at(&mut w, (0, 2), 100);
        let label = "spell/cone/player";
        let me = w.state.player();
        let roll = me.spell_roll(w.content(), w.content().spell(id), CastBy::Own);
        let rolled = roll.expect("dice").roll(&mut peek(&w, label), 0);
        let cost = me.spell_cost(w.content(), w.content().spell(id));
        let here = w.player_pos();
        let aim = Pos::new(here.x + 3, here.y);
        let out = w.apply(&Action::Cast(spell.into(), Some(aim)));
        assert!(out.took_turn, "{class}: {:?}", said(&w));
        assert_eq!(40 - w.state.player().mana, cost, "{class}'s {spell}");
        let lost = |id: ActorId| 100 - w.state.actors[&id].hp;
        assert!(rolled >= 1);
        assert_eq!(
            within.map(lost),
            [rolled; 3],
            "{class}: one roll for the fan"
        );
        assert_eq!(lost(aside), 0, "{class}: beside the fan");
    }
}

#[test]
fn the_spells_are_abilities_by_difficulty() {
    let content = no_miscasts();
    let every = Ability::every(&content);
    let difficulties: Vec<u8> = (every.iter())
        .filter_map(|a| match a {
            Ability::Spell(id) => Some(content.spell(*id).difficulty),
            _ => None,
        })
        .collect();
    assert!(!difficulties.is_empty());
    assert!(difficulties.is_sorted(), "{difficulties:?}");
}

#[test]
fn an_aimed_spell_is_an_ability_aimed_at_a_cell() {
    let content = no_miscasts();
    let bolt = Ability::Spell(spell_id("arcane_bolt"));
    assert_eq!(bolt.source(), crate::ability::Source::Spell);
    assert_eq!(bolt.aim(&content), crate::ability::Aim::Cell);
    let length = content.spell(spell_id("arcane_bolt")).length;
    assert!(length.is_some());
    assert_eq!(bolt.reach(&content), length.map(i32::from));
    let at = Pos::new(3, 4);
    let cast = Action::Cast("arcane_bolt".into(), Some(at));
    assert_eq!(bolt.action_at(&content, at), Some(cast));
}

#[test]
fn a_spell_on_oneself_is_an_ability_with_no_aim() {
    let content = no_miscasts();
    let bless = Ability::Spell(spell_id("blessing"));
    assert_eq!(bless.aim(&content), crate::ability::Aim::Nothing);
    let cast = Action::Cast("blessing".into(), None);
    assert_eq!(bless.action(&content, None), Some(cast));
    assert_eq!(bless.cost(), Some(crate::content::ActionKind::Cast));
}

/// A priest at level 3, who knows Blessing, and what it costs them.
fn blesser() -> (World, i32) {
    let mut w = world("priest");
    reach(&mut w, 3);
    let blessing = w.content().spell(spell_id("blessing"));
    let cost = w.state.player().spell_cost(w.content(), blessing);
    (w, cost)
}

#[test]
fn a_class_spell_comes_with_its_level() {
    let before = world("priest");
    assert_eq!(own(&before, spell_id("blessing")), None);
    let (w, _) = blesser();
    assert_eq!(own(&w, spell_id("blessing")), Some(None));
}

#[test]
fn blessing_costs_mana_and_time_and_blesses() {
    let (mut w, cost) = blesser();
    let (time, player) = (w.time(), w.state.player);
    let willpower = |w: &World| w.state.player().effective_stats().score(Stat::Willpower);
    let before = willpower(&w);
    run(&mut w, "use:blessing");
    assert_eq!(w.state.player().mana, 40 - cost);
    assert!(suffers(&w, player, "blessed"));
    assert!(said(&w).contains(&"You feel blessed.".to_string()));
    assert!(w.time() > time, "it took time");
    assert!(willpower(&w) > before, "and it does its work");
}

#[test]
fn a_spell_is_greyed_out_and_refused_a_point_short_of_its_mana() {
    let (mut w, cost) = blesser();
    let blessing = spell_id("blessing");
    w.player_mut().mana = cost;
    assert_eq!(own(&w, blessing), Some(None));
    w.player_mut().mana = cost - 1;
    assert_eq!(own(&w, blessing), Some(Some(Unavailable::NoMana)));
    let why = Unavailable::NoMana.reason(w.content());
    assert_eq!(english_of(w.content(), &why), "you have too little mana");
    refuses(&mut w, "use:blessing", "You have too little mana.");
}

#[test]
fn a_spell_the_player_does_not_know_is_refused() {
    let (mut w, _) = blesser();
    refuses(&mut w, "use:arcane_bolt:12,5", "You have no such ability.");
}

/// A priest at level 3 and the action that casts Cure wounds on themselves.
fn healer() -> (World, String) {
    let mut w = world("priest");
    reach(&mut w, 3);
    let here = w.player_pos();
    (w, format!("use:cure_wounds:{},{}", here.x, here.y))
}

#[test]
fn a_heal_wants_a_cell_and_a_wound() {
    let (mut w, on_me) = healer();
    let asks = "Cast it where? Name a cell: `use:cure_wounds:12,5`.";
    refuses(&mut w, "use:cure_wounds", asks);
    refuses(&mut w, &on_me, "You are not hurt.");
}

#[test]
fn cure_wounds_gives_back_its_roll() {
    let (mut w, on_me) = healer();
    w.player_mut().hp = 1;
    let cure = w.content().spell(spell_id("cure_wounds"));
    let me = w.state.player();
    let (roll, cost) = (
        me.spell_roll(w.content(), cure, CastBy::Own),
        me.spell_cost(w.content(), cure),
    );
    let rolled = roll
        .expect("dice")
        .roll(&mut peek(&w, "cast/heal/player/player"), 0);
    run(&mut w, &on_me);
    assert_eq!(last(&w), "Your wounds close.");
    assert_eq!(w.state.player().hp, 1 + rolled);
    assert_eq!(w.state.player().mana, 40 - cost);
}

#[test]
fn cure_wounds_takes_the_time_of_two_casts() {
    let (mut w, on_me) = healer();
    w.player_mut().hp = 1;
    let cure = act(&mut w, &on_me).elapsed.as_seconds();
    let bless = act(&mut w, "use:blessing").elapsed.as_seconds();
    // To the second, as the clock goes.
    assert!(cure + 1 >= 2 * bless, "two casts: {cure} s, one {bless} s");
}

#[test]
fn remove_disease_ends_diseases_and_poison() {
    let mut w = world("priest");
    reach(&mut w, 12);
    learn(&mut w, "remove_disease");
    refuses(&mut w, "use:remove_disease", "There is nothing to cure.");
    run(&mut w, "infect:the_shakes afflict:poisoned*2");
    assert!(!w.state.player().rare().diseases.is_empty());
    run(&mut w, "use:remove_disease");
    assert!(w.state.player().rare().diseases.is_empty());
    assert!(!suffers(&w, w.state.player, "poisoned"));
    assert!(w.state.player().mana < 40, "paid");
    assert!(said(&w).contains(&"A cleansing warmth runs through you.".to_string()));
    let poisoned = w
        .content()
        .status(crate::test_support::status(&w, "poisoned"));
    let ended = poisoned.end.clone().expect("a line");
    assert_eq!(crate::test_support::times_said(&w, &ended), 1, "{ended}");
}

/// A witch at level 32 and a kobold three cells east of her.
fn hexer() -> (World, ActorId) {
    let mut w = world("witch");
    reach(&mut w, 32);
    let near = kobold_at(&mut w, (3, 0), 50);
    (w, near)
}

/// The action that casts `spell` `dx` cells east of the player.
fn east(w: &World, spell: &str, dx: i32) -> String {
    let here = w.player_pos();
    format!("use:{spell}:{},{}", here.x + dx, here.y)
}

#[test]
fn a_hex_wants_a_cell_in_reach_and_someone_seen_there() {
    let (mut w, _) = hexer();
    let asks = "Cast it where? Name a cell: `use:evil_eye:12,5`.";
    refuses(&mut w, "use:evil_eye", asks);
    let (empty, far) = (east(&w, "evil_eye", 2), east(&w, "evil_eye", 9));
    refuses(&mut w, &empty, "You see no one there to hex.");
    refuses(&mut w, &far, "That is out of range.");
}

#[test]
fn a_hex_lays_its_status_and_is_told() {
    for (spell, lays) in [
        ("evil_eye", "ill_wished"),
        ("hex_of_weakness", "weakened"),
        ("curse_of_sloth", "sluggish"),
    ] {
        let (mut w, near) = hexer();
        let content = w.content().clone();
        let cost = (w.state.player()).spell_cost(&content, content.spell(spell_id(spell)));
        let action = east(&w, spell, 3);
        run(&mut w, &action);
        assert!(suffers(&w, near, lays), "{spell}: {:?}", said(&w));
        assert!(last(&w).starts_with("The kobold "), "{spell}: {}", last(&w));
        assert_eq!(w.state.player().mana, 40 - cost, "{spell}");
    }
}

#[test]
fn a_curse_of_sloth_makes_its_victims_actions_longer() {
    let (mut w, near) = hexer();
    let step = |w: &World| w.price_of(near, crate::content::ActionKind::Step);
    let before = step(&w);
    let action = east(&w, "curse_of_sloth", 3);
    run(&mut w, &action);
    assert!(step(&w) > before);
}

#[test]
fn call_lightning_wants_the_open_sky() {
    let mut w = world("druid");
    reach(&mut w, 12);
    let target = kobold_at(&mut w, (2, 0), 500);
    let here = w.player_pos();
    let at = Pos::new(here.x + 2, here.y);
    let turn = w.state.turn;
    w.apply(&Action::Cast("call_lightning".into(), Some(at)));
    assert_eq!(last(&w), "You need the open sky above you for that.");
    assert_eq!((w.state.turn, w.state.player().mana), (turn, 40));
    here_mut(&mut w).kind = LevelKind::Outdoor;
    let floor = w.content().terrain_id("floor").expect("floor");
    w.set_terrain(here, floor);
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

/// Herbs and gems enough for every call a test makes (their `material`, `material.rs`).
fn gather(w: &mut World) {
    run(w, "wish:glowcap:30 wish:gem:ruby:5");
}

/// A druid at `level`, the wild called once.
fn called(level: u8) -> World {
    let mut w = world("druid");
    reach(&mut w, level);
    gather(&mut w);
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
    assert!(
        pack(&w)[0]
            .rare()
            .ally
            .as_ref()
            .expect("an ally")
            .until
            .is_some()
    );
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
fn a_call_of_the_elements_brings_one_elemental() {
    // Of the elements the wild chooses.
    let mut w = world("druid");
    reach(&mut w, 40);
    gather(&mut w);
    w.player_mut().mana = 100;
    run(&mut w, "use:call_the_elements");
    let elementals = (pack(&w).into_iter())
        .filter(|a| w.content().kind_is(a.creature, "elemental"))
        .count();
    assert_eq!(elementals, 1);
}

/// The wolf's first blow at the kobold, landed or not, is told as an ally's.
#[test]
fn a_called_wolf_fights_as_yours() {
    let mut w = world("druid");
    reach(&mut w, 6);
    gather(&mut w);
    let foe = kobold_at(&mut w, (3, 0), 500);
    run(&mut w, "use:call_of_the_wild");
    let wolf = pack(&w)[0].id;
    let struck = (0..10).any(|_| {
        let out = w.apply(&Action::Wait);
        (out.events.iter()).any(|e| {
            matches!(e, crate::action::Event::Attacked { attacker, target, .. }
                if *attacker == wolf && *target == foe)
        })
    });
    assert!(struck, "{:?}", said(&w));
    assert!(said(&w).iter().any(|m| m.starts_with("Your wolf ")));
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
fn blight_poisons_everyone_it_reaches_and_no_one_past_it() {
    let mut w = world("witch");
    reach(&mut w, 40);
    let struck = [(3, 0), (4, 1)].map(|at| kobold_at(&mut w, at, 500));
    let blight = w.content().spell(spell_id("blight"));
    let reach = w.state.player().spell_reach(w.content(), blight);
    let radius = reach.radius.expect("a burst");
    let past = kobold_at(&mut w, (3 + radius + 1, 0), 500);
    let action = east(&w, "blight", 3);
    run(&mut w, &action);
    assert!(struck.iter().all(|&id| suffers(&w, id, "poisoned")));
    assert!(!suffers(&w, past, "poisoned"));
}

#[test]
fn a_spell_is_paid_through_the_talents_mana_cost() {
    let (mut w, plain) = blesser();
    learn(&mut w, "remove_disease");
    let cost = |w: &World, id: &str| {
        w.state
            .player()
            .spell_cost(w.content(), w.content().spell(spell_id(id)))
    };
    let uncut = cost(&w, "remove_disease");
    w.player_takes("frugal_caster", None);
    let cut = cost(&w, "remove_disease");
    assert!(cut < uncut && cost(&w, "blessing") <= plain);
    run(&mut w, "afflict:poisoned use:remove_disease");
    assert_eq!(w.state.player().mana, 40 - cut);
    // One mana short of the cut cost: greyed out.
    let cleanse = spell_id("remove_disease");
    w.player_mut().mana = cut;
    assert_eq!(own(&w, cleanse), Some(None));
    w.player_mut().mana = cut - 1;
    assert_eq!(own(&w, cleanse), Some(Some(Unavailable::NoMana)));
}

#[test]
fn the_hags_bargain_costs_presence_for_good() {
    let mut w = world("witch");
    w.player_takes("hags_bargain", None);
    let player = w.state.player;
    let presence = w.state.player().stats.score(Stat::Presence);
    let mut events = Vec::new();
    assert!(!w.hurt(
        player,
        999,
        crate::world::combat::fight::Harm::Barbs(w.state.player),
        &mut events
    ));
    assert_eq!(w.state.player().hp, 1);
    assert_eq!(w.state.player().stats.score(Stat::Presence), presence - 2);
}

#[test]
fn poison_lore_hurts_the_poisoned_more() {
    let mut w = world("witch");
    w.player_takes("poison_lore", None);
    let target = kobold_at(&mut w, (1, 0), 500);
    let player = w.state.player;
    let hit = crate::combat::Blow::plain(5, None);
    assert_eq!(w.lore_blow(player, target, hit).damage, 5);
    let poisoned = status(&w, "poisoned");
    let mut events = Vec::new();
    w.afflict(target, poisoned, 1, None, &mut events);
    assert_eq!(w.lore_blow(player, target, hit).damage, 7);
}

#[test]
fn casts_replay_and_save() {
    let spec: CharacterSpec = "human,priest".parse().expect("a character");
    let w = World::start_run(no_miscasts(), "showcase", Some(7), Some(&spec), None, true)
        .expect("world");
    let actions = "use:blessing wait*3 xp:800 levelup:auto drain:1 use:blessing";
    replays_and_saves(w, actions);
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
