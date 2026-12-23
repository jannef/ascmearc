//! Class abilities in the world: the ranger's, thief's, and
//! bard's level tables, and the kill tally of every creature type. A
//! level brings its abilities, each passive changes
//! the rule it names, and the actives (Sic 'em, Inspire) are used from the abilities menu.

use crate::ability::{Ability, Unavailable};
use crate::character::CharacterSpec;
use crate::combat::{Blow, Strike};
use crate::content::School;
use crate::noise::{self, Act};
use crate::stats::{PerStat, Stats};
use crate::test_support::{
    Noticed, beside, draws, level_to_spent, replays_and_saves, rig_trial, run, said, scene,
};
use crate::world::*;

/// A human of `class` in the hall, with their kit, born under no sign, every score
/// 14.
fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,{class}").parse().expect("a character");
    // Creation picks that no test here reads (a human's Versatile adds one).
    let mut picks = vec!["keen_ears".into(), "lean".into(), "healthy".into()];
    if class == "bard" {
        picks.push("tunneler".into());
    }
    let spec = spec.with_talents(picks);
    let content = super::class_active_tests::hall().content();
    let mut w =
        World::start_run(content, "scene", Some(7), Some(&spec), None, true).expect("world");
    crate::test_support::born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    w
}

fn own(world: &World, ability: Ability) -> Option<Option<Unavailable>> {
    (world.perception().abilities().into_iter())
        .find(|a| a.ability == ability)
        .map(|a| a.unavailable)
}

fn suffers(world: &World, id: &str) -> bool {
    let status = world.content().status_id(id).expect("a status");
    world.state.player().effects.has(status)
}

/// Talent `id` handed out to `actor` as a class table gives it at `level`.
fn hand_out(content: &Content, actor: &mut Actor, id: &str, level: u8) {
    let book = content.talents();
    super::class::hand_out(content, actor, book.get(book.id(id).expect(id)), level);
}

#[test]
fn jack_of_all_trades_raises_an_unused_weapon_skill() {
    let b = world("bard");
    let content = b.content().clone();
    let table = content.weapon_skills();
    let mut actor = b.state.player().clone();
    let before: Vec<u16> = (table.ids())
        .map(|(id, _)| actor.weapon_skills.value(id))
        .collect();
    assert_eq!(
        actor
            .weapon_skills
            .value(table.id("long_blades").expect("row")),
        0
    );
    hand_out(&content, &mut actor, "jack_of_all_trades", 25);
    for ((id, skill), was) in table.ids().zip(&before) {
        let now = actor.weapon_skills.value(id);
        match skill.hidden || skill.is_armour() {
            // Hidden styles (Two Shields) and the armour skills (no weapon's) are left out.
            true => assert_eq!(now, *was, "{} untouched", skill.id),
            // Every other row at 10 at least; a value held already is untouched.
            false => assert_eq!(now, (*was).max(10), "{}", skill.id),
        }
    }
}

#[test]
fn weapon_values_walks_the_content_or_the_rows_it_names() {
    // A weapon skill the content adds later is the bard's too: the hand-out reads the table.
    let content = scene("")
        .rewrite("weapon_skills", |text| {
            format!(
                "{text}\n[[skill]]\nid = \"flails\"\nname = \"Flails\"\nphrase = \"with flails\"\n\
             role = \"melee\"\ncurve = \"melee\"\nto_hit = [0, 1, 1, 2, 2, 3, 3, 4, 5, 6, 7]\n"
            )
        })
        // And a hand-out that names its rows raises only those.
        .file(
            "data/talents/fixture_trade.toml",
            "[[talent]]\nid = \"fixture_trade\"\nname = \"Trade\"\ntree = \"class\"\n\
         granted = true\ndescription = \"x\"\nsystems = [\"weapon_skills\"]\n\
         effects = [{ kind = \"weapon_values\", to = 30, skills = [\"bows\", \"duelist\"] }]\n",
        )
        .content();
    let table = content.weapon_skills();
    let mut actor = world("bard").state().player().clone();
    let flails = table.id("flails").expect("flails");
    hand_out(&content, &mut actor, "jack_of_all_trades", 25);
    assert_eq!(actor.weapon_skills.value(flails), 10);
    actor.weapon_skills = Default::default();
    let book = content.talents();
    let trade = book.get(book.id("fixture_trade").expect("the fixture"));
    super::class::hand_out(&content, &mut actor, trade, 1);
    let ranked: Vec<&str> = (actor.weapon_skills.trained())
        .filter(|(_, t)| t.value == 30)
        .map(|(id, _)| table.skill(id).id.as_str())
        .collect();
    assert_eq!(ranked, ["bows", "duelist"]);
}

#[test]
fn every_kill_is_tallied_by_type_over_every_level() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let id = |name: &str| content.creature_id(name).expect("a creature type");
    w.tally_kill(id("kobold"), "hub");
    w.tally_kill(id("rat"), "depths-1");
    w.tally_kill(id("rat"), "hub");
    assert_eq!(w.state.quests.killed("rat"), 2);
    // Saved and restored, and in the hash.
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restored");
    assert_eq!(restored.state.quests.killed("rat"), 2);
}

#[test]
fn a_ranger_who_has_killed_many_of_one_kind_gets_no_bonus_against_it() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let player = w.state.player;
    let rat = beside(&mut w, "rat", Dir::E, 50, Noticed::Each);
    level_to_spent(&mut w, 60);
    // The picks of sixty levels swear the ranger against every kind, vermin too: let go of
    // those, to see the kill count's alone.
    w.player_forgets("sworn_foe");
    for _ in 0..20 {
        w.tally_kill(content.creature_id("rat").expect("rat"), "hub");
    }
    let profile = w.state.player().melee(&content);
    assert_eq!(w.favoured(player, rat, profile.clone()), profile);
}

#[test]
fn tracker_listens_and_notices_keener() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let listen = w.state.player().listen(&content).expect("hears");
    let notice = w.state.player().notice(&content);
    level_to_spent(&mut w, 6);
    assert_eq!(w.state.player().listen(&content), Some(listen + 2));
    assert_eq!(w.state.player().notice(&content), notice + 2);
}

#[test]
fn a_ranger_gains_stalkers_eye_at_level_two() {
    let mut w = world("ranger");
    let sees = |w: &World| {
        w.state
            .player()
            .talent_mods(w.content())
            .stealth
            .sees_unaware
    };
    assert!(!sees(&w));
    level_to_spent(&mut w, 2);
    assert!(sees(&w));
    assert!(said(&w).contains(&"You gain Stalker's eye.".to_string()));
    // Nobody picks it: it is the ranger's own.
    let book = w.content().talents();
    let eye = book.get(book.id("stalkers_eye").expect("stalker's eye"));
    assert!(eye.granted);
}

/// The loudness of the thief's `act` under `burden`; 0 when it makes no noise.
fn loudness(w: &World, burden: Burden, act: Act) -> u16 {
    let noise = noise::noise(
        w.content(),
        w.state.current(),
        w.state.player(),
        burden,
        act,
    );
    noise.map_or(0, |n| n.loudness)
}

/// The thief at 50, whom the level gives Silent tread, and the same without it.
fn silent_and_not() -> (World, World) {
    let mut w = world("thief");
    level_to_spent(&mut w, 50);
    assert!(w.state.player().rare().talents.holds("silent_tread", None));
    let mut plain = w.clone();
    plain.player_forgets("silent_tread");
    (w, plain)
}

#[test]
fn silent_tread_makes_an_unburdened_step_silent() {
    let (silent, plain) = silent_and_not();
    let step = Act::Step(silent.player_pos().step(Dir::E));
    assert!(loudness(&plain, Burden::Unburdened, step) > 0);
    assert_eq!(loudness(&silent, Burden::Unburdened, step), 0);
    assert!(loudness(&silent, Burden::Burdened, step) > 0);
}

/// Counted when burdened: an unburdened step makes no noise to hear.
#[test]
fn silent_tread_adds_to_quiet() {
    let (silent, plain) = silent_and_not();
    let quiet = |w: &World| w.state.player().quiet(w.content());
    assert!(quiet(&silent) > quiet(&plain));
}

#[test]
fn silent_tread_quiets_the_attacks() {
    let (silent, plain) = silent_and_not();
    let blow = Act::Attack(crate::action::AttackKind::Melee);
    let (with, without) = (
        loudness(&silent, Burden::Unburdened, blow),
        loudness(&plain, Burden::Unburdened, blow),
    );
    assert!(with < without, "{with} and {without}");
}

#[test]
fn sneak_attacks_step_up_and_master_thief_threatens_sooner() {
    let mut w = world("thief");
    let content = w.content().clone();
    let player = w.state.player;
    // At level 1 the thief's multiplier is everyone's (the class passive has no step).
    let mods = w.state.player().talent_mods(&content);
    assert_eq!(mods.stealth.sneak_step, 0);
    assert_eq!(w.sneak_multiplier(player, None), 2);
    // Improved sneak attack's step adds to it.
    level_to_spent(&mut w, 32);
    assert_eq!(w.sneak_multiplier(player, None), 3);
    let profile = w.state.player().melee(&content);
    assert_eq!(w.sneak_threat(player, true, profile.clone()), profile);
    assert_eq!(
        w.sneak_profile(player, (None, true), profile.clone()).sneak,
        3
    );
    level_to_spent(&mut w, 60);
    let profile = w.state.player().melee(&content);
    let sneaking = w.sneak_threat(player, true, profile.clone());
    assert_eq!(sneaking.threat, profile.threat - 2);
    assert_eq!(w.sneak_threat(player, false, profile.clone()), profile);
    assert_eq!(
        w.sneak_profile(player, (None, false), profile.clone()),
        profile
    );
    // A hit, unseen or not, draws nothing of its own.
    let hit = Blow {
        strike: Strike::Hit { critical: false },
        damage: 2,
        kind: None,
    };
    let rng = draws(&w);
    w.ambushed((player, player), false, hit);
    w.ambushed((player, player), true, hit);
    assert_eq!(draws(&w), rng);
}

/// Had, with nothing beside the player to use them on.
#[test]
fn the_thiefs_skills_give_disarm_pick_lock_and_steal_from_the_first_level() {
    use crate::beside::Target;
    let w = world("thief");
    let none = |target| Some(Some(Unavailable::NoTarget(target)));
    assert_eq!(own(&w, Ability::Disarm), none(Target::Trap));
    assert_eq!(own(&w, Ability::PickLock), none(Target::Lock));
    assert_eq!(own(&w, Ability::Steal), none(Target::Mark));
}

#[test]
fn a_save_holding_a_talent_the_content_no_longer_has_is_refused() {
    let w = world("thief");
    let content = w.content.clone();
    let mut state = w.state().clone();
    let player = state.player;
    let me = state.actors.get_mut(&player).expect("the player");
    let mut talents: Vec<crate::talent::Taken> = me.rare().talents.iter().cloned().collect();
    talents.push(crate::talent::Taken {
        id: "trapfinding".into(),
        choice: None,
    });
    me.edit(&content).rare().talents =
        serde_json::from_value(serde_json::to_value(&talents).expect("json")).expect("talents");
    let refused = World::from_state(content, state)
        .err()
        .map(|e| e.to_string());
    assert!(
        refused
            .as_ref()
            .is_some_and(|e| e.contains("talent `trapfinding`")),
        "{refused:?}"
    );
}

/// A level-40 thief beside a kobold of 1 hit point, asleep (so unaware of them: a blow at it is
/// a sneak attack) if `asleep`, else awake and aware; the thief's blow at it rigged to kill it
/// (`rig_trial`: the whole blow, its roll and its damage). The world after the blow.
fn struck_down(asleep: bool) -> World {
    let mut w = world("thief");
    let content = w.content().clone();
    level_to_spent(&mut w, 40);
    let kobold = beside(&mut w, "kobold", Dir::E, 1, Noticed::Each);
    if asleep {
        let sleep = content.sleep_status().expect("asleep");
        let them = w.state.actors.get_mut(&kobold).expect("kobold");
        them.edit(&content)
            .effects
            .add(sleep, content.status(sleep), 1, None);
    }
    let kills = |w: &mut World| run(w, "move:E");
    rig_trial(&mut w, kills, |w, _| !w.state.actors.contains_key(&kobold));
    assert!(!suffers(&w, "light_footed"));
    run(&mut w, "move:E");
    assert!(!w.state.actors.contains_key(&kobold), "the blow killed it");
    w
}

#[test]
fn a_sneak_attack_that_kills_leaves_the_thief_light_footed() {
    assert!(suffers(&struck_down(true), "light_footed"));
}

#[test]
fn a_kill_that_is_no_sneak_attack_leaves_the_thief_as_they_were() {
    assert!(!suffers(&struck_down(false), "light_footed"));
}

/// Talent `id`'s own effects, alone.
fn own_mods(content: &Content, id: &str) -> crate::talent::TalentMods {
    let book = content.talents();
    let talent = book.get(book.id(id).expect("a talent"));
    crate::talent::TalentMods::of(content, talent.effects.iter().cloned())
}

#[test]
fn the_thiefs_25_gives_the_burden_lines_first_two_steps() {
    let mut t = world("thief");
    level_to_spent(&mut t, 25);
    let me = t.state.player();
    assert!(me.rare().talents.holds("pack_mule", None) && me.rare().talents.holds("porter", None));
}

#[test]
fn the_burden_lines_steps_count_their_dexterity_together() {
    let mut t = world("thief");
    let content = t.content().clone();
    level_to_spent(&mut t, 25);
    let steps = own_mods(&content, "pack_mule").movement.burden_dex
        + own_mods(&content, "porter").movement.burden_dex;
    let held = t.state.player().talent_mods(&content).movement.burden_dex;
    assert_eq!(held, steps);
}

#[test]
fn fast_healer_hastens_resting_by_its_percent() {
    // Fast healer, the Vigour talent the bard's table gives at 12.
    let mut b = world("bard");
    let content = b.content().clone();
    level_to_spent(&mut b, 12);
    let after = (b.state.player().talent_mods(&content))
        .vigour
        .resting_percent;
    // Measured against a twin without it (the level's own pick may move the pace too).
    let mut twin = b.state().clone();
    let player = twin.player;
    (twin.actors.get_mut(&player).expect("player")).forget_talent(&content, "fast_healer");
    let before = (twin.actors[&player].talent_mods(&content))
        .vigour
        .resting_percent;
    let own = own_mods(&content, "fast_healer").vigour.resting_percent;
    assert!(own > 0);
    assert_eq!(after, before + own);
}

/// The first benefit of Dodging (whose effect every trained bard has).
fn dodging_effect(content: &Content) -> crate::skills::Effect {
    let id = content.skill_id("dodging").expect("dodging");
    (content.skill(id).benefits.first())
        .expect("a benefit")
        .effect
}

#[test]
fn jack_of_all_trades_adds_nothing_to_the_skills_it_takes_up() {
    let mut b = world("bard");
    let content = b.content().clone();
    let effect = dodging_effect(&content);
    level_to_spent(&mut b, 25);
    let me = b.state.player();
    assert_eq!(
        me.skill_effect(&content, effect),
        me.skills.effect_above(&content, effect, &[], 0)
    );
    assert_eq!(me.talent_mods(&content).growth.trained_skills, 0);
}

#[test]
fn master_of_none_raises_every_trained_skills_benefits() {
    let mut b = world("bard");
    let content = b.content().clone();
    let effect = dodging_effect(&content);
    level_to_spent(&mut b, 50);
    let more = own_mods(&content, "master_of_none").growth.trained_skills;
    assert!(more > 0);
    let me = b.state.player();
    let bonus: Vec<_> = me.skills.iter().map(|(s, _)| (s, more)).collect();
    let raised = me.skills.effect_above(&content, effect, &bonus, 0);
    assert_eq!(me.skill_effect(&content, effect), raised);
    assert_eq!(me.talent_mods(&content).growth.trained_skills, more);
}

/// The skills the player is trained in, by id, with their values.
fn skill_values(w: &World) -> Vec<(String, u8)> {
    (w.state.player().skills.iter())
        .map(|(id, t)| (w.content().skill(id).id.clone(), t.value))
        .collect()
}

/// The bard a level short of Jack of all trades, and as that level gives it.
fn jacks() -> (World, World) {
    let mut before = world("bard");
    level_to_spent(&mut before, 24);
    assert!(
        !before
            .state
            .player()
            .rare()
            .talents
            .has("jack_of_all_trades")
    );
    let mut after = before.clone();
    level_to_spent(&mut after, 25);
    assert!(
        after
            .state
            .player()
            .rare()
            .talents
            .has("jack_of_all_trades")
    );
    (before, after)
}

/// A skill held already may have been raised by the level's rolls, never taken up again.
#[test]
fn jack_of_all_trades_takes_up_every_skill_but_the_schools() {
    let (before, after) = jacks();
    let (before, trained) = (skill_values(&before), skill_values(&after));
    let value = |of: &[(String, u8)], id: &str| of.iter().find(|(s, _)| s == id).map(|s| s.1);
    for (_, skill) in after.content().skill_ids() {
        let (had, now) = (value(&before, &skill.id), value(&trained, &skill.id));
        let school = School::ALL.iter().any(|s| s.id() == skill.id);
        match had {
            // The bard keeps to its own schools (the bard design §3).
            None if school => assert_eq!(now, None, "never a school: {}", skill.id),
            _ => assert!(now.is_some() && now >= had, "{}: {now:?}", skill.id),
        }
    }
}

#[test]
fn jack_of_all_trades_is_told() {
    let (_, after) = jacks();
    let line = "You find you know a little of everything, every weapon too.";
    for told in ["You gain Jack of all trades.", line] {
        assert!(said(&after).iter().any(|m| m == told), "{told}");
    }
}

#[test]
fn master_of_none_takes_no_skill_up() {
    let mut b = world("bard");
    level_to_spent(&mut b, 49);
    let kept = skill_values(&b).len();
    level_to_spent(&mut b, 50);
    assert!(b.state.player().rare().talents.has("master_of_none"));
    assert_eq!(skill_values(&b).len(), kept);
}

#[test]
fn sic_em_replays_and_is_saved() {
    let w = super::class_active_tests::hall()
        .character("human,ranger")
        .kit()
        .world();
    let at = w.player_pos().step(Dir::E).step(Dir::E);
    let actions = format!(
        "xp:3000000 levelup:auto summon:kobold@{0},{1} use:sic:{0},{1} wait",
        at.x, at.y
    );
    let (w, _) = replays_and_saves(w, &actions);
    let set_on = |m: &String| m.contains("for the kobold's throat");
    assert!(said(&w).iter().any(set_on), "{:?}", said(&w).last());
}

/// What a trained hand's weapon and Ambusher add to a sneak attack's multiplier, each on top of
/// the rest.
#[test]
fn daggers_and_ambusher_step_the_sneak_attack_up() {
    let mut w = world("thief");
    let player = w.state.player;
    let daggers = w.content().weapon_skills().id("daggers").expect("daggers");
    let bare = w.sneak_multiplier(player, None);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), bare, "untrained");
    w.player_mut().weapon_skills.raise(daggers, 80);
    let with = w.sneak_multiplier(player, Some(daggers));
    assert!(with > bare);
    w.player_takes("ambusher", None);
    let step = own_mods(w.content(), "ambusher").stealth.sneak_step;
    assert!(step > 0);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), with + step);
}
