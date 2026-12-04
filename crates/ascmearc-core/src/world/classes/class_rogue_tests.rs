//! Class abilities in the world (#244): the ranger's, thief's, and
//! bard's level tables, and the kill tally of every creature type that Favoured prey reads. A
//! level brings its abilities, the bonus picks come from the class's trees, each passive changes
//! the rule it names, and the actives (Volley, Inspire) are used from the abilities menu.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::character::CharacterSpec;
use crate::combat::{Blow, Strike};
use crate::content::{ClassActive, ContentFiles, Factor};
use crate::dump::{self, Layer};
use crate::noise::{self, Act};
use crate::replay::Replay;
use crate::stats::{PerStat, Stats};
use crate::test_support::draws;
use crate::test_support::spoken;
use crate::test_support::{CONTENT as BUILTIN, last, run, said};
use crate::world::*;

/// A human of `class` in the showcase (seed 7), with their kit, born under no sign, every score
/// 14.
fn world(class: &str) -> World {
    let spec: CharacterSpec = format!("human,male,{class}").parse().expect("a character");
    // Creation picks that no test here reads (a human's Versatile adds one).
    let mut picks = vec!["keen_ears".into(), "lean".into(), "healthy".into()];
    if class == "bard" {
        picks.push("tunneler".into());
    }
    let spec = spec.with_talents(picks);
    let w = World::start_run(
        BUILTIN.clone(),
        "showcase",
        Some(7),
        Some(&spec),
        None,
        true,
    )
    .expect("world");
    let mut state = w.state().clone();
    state.character.as_mut().expect("a character").sign = None;
    let mut w = World::from_state(BUILTIN.clone(), state).expect("restores");
    w.player_mut().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    let max = w.state.player().max_hp(w.content());
    w.player_mut().hp = max;
    w
}

/// Grants the XP that takes the player to `level` and spends every choice it brings.
fn reach(world: &mut World, level: u8) {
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
}

/// The names of the class abilities the player holds, in the order given.
fn class_rows(world: &World) -> Vec<String> {
    (dump::layer_rows(world, Layer::Talents).into_iter())
        .filter_map(|row| row.strip_suffix(" (class)").map(str::to_string))
        .collect()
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

/// A creature of type `creature` placed `dir` of the player, with `hp` hit points; its id.
fn beside(world: &mut World, creature: &str, hp: i32, dir: Dir) -> ActorId {
    let content = world.content().clone();
    let at = world.player_pos().step(dir);
    let template = (world.state.actors.values())
        .find(|a| a.id != world.state.player)
        .cloned()
        .expect("a creature in the showcase");
    let id = ActorId(world.state.next_actor_id);
    world.state.next_actor_id += 1;
    let creature = content.creature_id(creature).expect("a creature type");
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
    id
}

#[test]
fn the_three_tables_come_with_the_levels() {
    let mut w = world("ranger");
    assert_eq!(
        class_rows(&w),
        [
            "Fletcher",
            "Animal companion",
            "Wild kinship",
            "Favoured prey"
        ]
    );
    reach(&mut w, 60);
    assert_eq!(
        class_rows(&w),
        [
            "Fletcher",
            "Animal companion",
            "Wild kinship",
            "Favoured prey",
            "Stalker's eye",
            "Tracker",
            "Willow's sway",
            "Nightsight",
            "Rapid shot",
            "Water walking",
            "Pack tactics",
            "Hunter's bond",
            "Evasion",
            "Sic 'em",
            "Volley",
            "Master hunter"
        ]
    );
    // The thief: nothing of its class at 1, and no stamina until a weapon rank grants it.
    let mut t = world("thief");
    assert!(class_rows(&t).is_empty());
    let stamina = t.content().resource_id("stamina").expect("stamina");
    assert!(
        t.state.player().resources.get(stamina).is_none(),
        "no stamina pool"
    );
    run(&mut t, "rank:daggers:10");
    assert!(
        t.state.player().resources.get(stamina).is_some(),
        "an active rank grants it"
    );
    reach(&mut t, 18);
    assert!(said(&t).contains(&"You gain Evasion.".to_string()));
    let mut b = world("bard");
    assert_eq!(class_rows(&b), ["Mend"]);
    reach(&mut b, 6);
    assert_eq!(class_rows(&b), ["Mend", "Travelled hands"]);
    let restored = World::from_state(b.content().clone(), b.state().clone()).expect("restored");
    assert_eq!(class_rows(&restored), class_rows(&b));
}

#[test]
fn travelled_hands_raises_every_weapon_skill_and_style_held_at_nothing_to_one() {
    let mut b = world("bard");
    let content = b.content().clone();
    let table = content.weapon_skills();
    let rank = |w: &World, id: &str| w.state.player().weapon_skills.rank(table.id(id).expect(id));
    // The bard starts in short blades and Duelist, nothing else of a fighter's.
    let held = |w: &World| -> Vec<u8> {
        (table.ids())
            .map(|(id, _)| w.state.player().weapon_skills.rank(id))
            .collect()
    };
    let before = held(&b);
    assert_eq!(rank(&b, "long_blades"), 0);
    assert_eq!(rank(&b, "marksman"), 0);
    reach(&mut b, 5);
    assert_eq!(held(&b), before, "nothing before level 6");
    reach(&mut b, 6);
    for ((id, skill), was) in table.ids().zip(&before) {
        let now = b.state.player().weapon_skills.rank(id);
        let left = skill.hidden;
        match left {
            // Hidden styles (Two Shields) are left out.
            true => assert_eq!(now, *was, "{} untouched", skill.id),
            // Every other row at 1 at least; a rank held already is untouched.
            false => assert_eq!(now, (*was).max(1), "{}", skill.id),
        }
    }
    assert_eq!(rank(&b, "two_shields"), 0);
    assert!(said(&b).contains(&"You gain Travelled hands.".to_string()));
    assert!(said(&b).contains(&"Your hands know every weapon a little.".to_string()));
    // Blessing is no longer the bard's: a priest's spell.
    assert!(!b.state.player().talents.has("blessing"));
    // The rank is real: a restored run keeps it, and marks carry it on.
    let restored = World::from_state(content.clone(), b.state().clone()).expect("restored");
    assert_eq!(rank(&restored, "long_blades"), 1);
}

#[test]
fn weapon_ranks_walks_the_content_or_the_rows_it_names() {
    // A weapon skill the content adds later is the bard's too: the hand-out reads the table.
    let mut files = ContentFiles::builtin();
    files.edit_table("weapon_skills", |text| {
        format!(
            "{text}\n[[skill]]\nid = \"flails\"\nname = \"Flails\"\nphrase = \"with flails\"\n\
             role = \"melee\"\ncurve = \"melee\"\nto_hit = [0, 1, 1, 2, 2, 3, 3, 4, 5, 6, 7]\n"
        )
    });
    // And a hand-out that names its rows raises only those.
    files.insert(
        "data/talents/fixture_trade.toml",
        "[[talent]]\nid = \"fixture_trade\"\nname = \"Trade\"\ntree = \"class\"\n\
         granted = true\ndescription = \"x\"\nsystems = [\"weapon_skills\"]\n\
         effects = [{ kind = \"weapon_ranks\", to = 3, skills = [\"bows\", \"duelist\"] }]\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let table = content.weapon_skills();
    let state = world("bard").state().clone();
    let mut b = World::from_state(content.clone(), state).expect("restores");
    let flails = table.id("flails").expect("flails");
    reach(&mut b, 6);
    assert_eq!(b.state.player().weapon_skills.rank(flails), 1);
    let mut actor = b.state.player().clone();
    actor.weapon_skills = Default::default();
    let book = content.talents();
    let trade = book.get(book.id("fixture_trade").expect("the fixture"));
    super::class::hand_out(&content, &mut actor, trade, 1);
    let ranked: Vec<&str> = (actor.weapon_skills.trained())
        .filter(|(_, t)| t.rank == 3)
        .map(|(id, _)| table.skill(id).id.as_str())
        .collect();
    assert_eq!(ranked, ["bows", "duelist"]);
}

#[test]
fn the_thiefs_bonus_picks_start_at_four_from_shadow_finesse_and_delver() {
    let mut w = world("thief");
    reach(&mut w, 3);
    let need = (w.content().experience()).threshold_for(
        4,
        Factor::of(w.content(), w.state.character.as_ref().map(|c| &c.spec)),
    );
    let more = need - w.player_xp();
    run(&mut w, &format!("xp:{more}"));
    let due = w.due().expect("a pick due");
    assert_eq!((due.level, due.bonus), (4, 1));
    run(&mut w, "talent:hardy");
    assert_eq!(
        last(&w),
        "You must choose a talent of Finesse, Shadow, or Delver."
    );
}

#[test]
fn every_kill_is_tallied_and_the_most_killed_type_is_the_prey() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let id = |name: &str| content.creature_id(name).expect("a creature type");
    assert_eq!(w.state.quests.prey(), None);
    w.tally_kill(id("kobold"), "hub");
    assert_eq!(w.state.quests.prey(), Some("kobold"));
    w.tally_kill(id("rat"), "depths-1");
    assert_eq!(
        w.state.quests.prey(),
        Some("kobold"),
        "a tie: the first there"
    );
    w.tally_kill(id("rat"), "hub");
    assert_eq!(w.state.quests.prey(), Some("rat"));
    assert_eq!(w.state.quests.killed("rat"), 2);
    // Saved and restored, and in the hash.
    let restored = World::from_state(w.content().clone(), w.state().clone()).expect("restored");
    assert_eq!(restored.state.quests.prey(), Some("rat"));
}

#[test]
fn favoured_prey_hits_its_prey_surer_and_harder() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let player = w.state.player;
    let rat = beside(&mut w, "rat", 50, Dir::E);
    let kobold = beside(&mut w, "kobold", 50, Dir::W);
    let profile = w.state.player().melee(&content);
    assert_eq!(
        w.favoured(player, rat, profile.clone()),
        profile,
        "no kills yet"
    );
    w.tally_kill(content.creature_id("rat").expect("rat"), "hub");
    let favoured = w.favoured(player, rat, profile.clone());
    assert_eq!(
        (favoured.to_hit, favoured.bonus),
        (profile.to_hit + 1, profile.bonus + 2)
    );
    assert_eq!(w.favoured(player, kobold, profile.clone()), profile);
    // Master hunter doubles it, and bows threaten sooner.
    reach(&mut w, 60);
    // The picks of sixty levels swear the ranger against every kind, vermin too: let go of
    // those, to see the prey's alone.
    w.player_mut().talents.forget("sworn_foe");
    let profile = w.state.player().melee(&content);
    let favoured = w.favoured(player, rat, profile.clone());
    assert_eq!(
        (favoured.to_hit, favoured.bonus),
        (profile.to_hit + 2, profile.bonus + 4)
    );
}

#[test]
fn tracker_listens_and_notices_keener() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let listen = w.state.player().listen(&content).expect("hears");
    let notice = w.state.player().notice(&content);
    reach(&mut w, 6);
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
    reach(&mut w, 2);
    assert!(sees(&w));
    assert!(said(&w).contains(&"You gain Stalker's eye.".to_string()));
    // Nobody picks it: it is the ranger's own.
    let book = w.content().talents();
    let eye = book.get(book.id("stalkers_eye").expect("stalker's eye"));
    assert!(eye.granted);
}

#[test]
fn rapid_shot_grants_focus() {
    let mut w = world("ranger");
    let content = w.content().clone();
    let focus = content.resource_id("focus").expect("focus");
    assert!(w.state.player().resources.get(focus).is_none());
    reach(&mut w, 12);
    // Rapid shot grants Focus (its quicker shots are `focus_tests.rs`'s).
    let held = w.state.player().resources.get(focus).map(|p| p.value);
    assert_eq!(held, Some(10), "Rapid shot: Focus, full");
}

#[test]
fn silent_tread_quiets_the_steps() {
    let step = |w: &World, burden| {
        let to = w.player_pos().step(Dir::E);
        let a = w.state.player();
        noise::noise(w.content(), w.state.current(), a, burden, Act::Step(to))
            .map_or(0, |n| n.loudness)
    };
    let attack = |w: &World| {
        let a = w.state.player();
        let act = Act::Attack(crate::action::AttackKind::Melee);
        noise::noise(w.content(), w.state.current(), a, Burden::Unburdened, act)
            .map_or(0, |n| n.loudness)
    };
    // Silent tread: silent while Unburdened, Quiet +4 (counted when burdened: an unburdened
    // step makes no noise to hear), quieter attacks.
    let mut t = world("thief");
    let loud = attack(&t);
    // Quiet past what Stealth gives (the levels' skill rolls raise that too).
    let talents = |w: &World| {
        let me = w.state.player();
        me.quiet(w.content()) - me.skill_effect(w.content(), crate::skills::Effect::Quiet)
    };
    reach(&mut t, 49);
    assert!(step(&t, Burden::Unburdened) > 0);
    let quiet = talents(&t);
    reach(&mut t, 50);
    assert!(said(&t).contains(&"You gain Silent tread.".to_string()));
    assert_eq!(step(&t, Burden::Unburdened), 0);
    assert!(step(&t, Burden::Burdened) > 0);
    assert_eq!(talents(&t), quiet + 4);
    assert_eq!(attack(&t), loud / 2);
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
    reach(&mut w, 32);
    assert_eq!(w.sneak_multiplier(player, None), 3);
    let profile = w.state.player().melee(&content);
    assert_eq!(w.sneak_threat(player, true, profile.clone()), profile);
    assert_eq!(
        w.sneak_profile(player, (None, true), profile.clone()).sneak,
        3
    );
    reach(&mut w, 60);
    let profile = w.state.player().melee(&content);
    let sneaking = w.sneak_threat(player, true, profile.clone());
    assert_eq!(sneaking.threat, profile.threat - 2);
    assert_eq!(w.sneak_threat(player, false, profile.clone()), profile);
    assert_eq!(
        w.sneak_profile(player, (None, false), profile.clone()),
        profile
    );
    // A hit, unseen or not, draws nothing of its own.
    let hit = Some(Blow {
        strike: Strike::Hit { critical: false },
        damage: 2,
        kind: None,
    });
    let rng = draws(&w);
    w.ambushed((player, player), false, hit);
    w.ambushed((player, player), true, hit);
    assert_eq!(draws(&w), rng);
}

#[test]
fn the_thiefs_skills_give_disarm_pick_lock_and_steal_from_the_first_level() {
    // Trapfinding, Pick lock, and Light fingers are gone (#684): the class's skills give what
    // they gave, Detect traps and Disable device known for.
    let mut w = world("thief");
    let content = w.content().clone();
    for id in ["trapfinding", "pick_lock", "light_fingers"] {
        assert!(content.talents().id(id).is_none(), "{id} is gone");
    }
    let known = &content.class("thief").expect("the thief").known_for;
    for skill in ["detect_traps", "disable_device"] {
        let id = content.skill_id(skill).expect("a skill");
        assert!(known.contains(&id), "{skill} known for");
    }
    // Had, with nothing beside the player to use them on (#1327).
    let none = |target| Some(Some(Unavailable::NoTarget(target)));
    use crate::beside::Target;
    assert_eq!(own(&w, Ability::Disarm), none(Target::Trap));
    assert_eq!(own(&w, Ability::PickLock), none(Target::Lock));
    if content.steal().is_some() {
        assert_eq!(own(&w, Ability::Steal), none(Target::Mark));
    }
    reach(&mut w, 60);
    assert_eq!(
        class_rows(&w),
        [
            "Lurk",
            "Practised feint",
            "Evasion",
            "Pack mule",
            "Porter",
            "Improved sneak attack",
            "Vanishing act",
            "Silent tread",
            "Master thief"
        ]
    );
}

#[test]
fn a_save_holding_a_talent_the_content_no_longer_has_is_refused() {
    let w = world("thief");
    let mut state = w.state().clone();
    let player = state.player;
    let me = state.actors.get_mut(&player).expect("the player");
    let mut talents: Vec<crate::talent::Taken> = me.talents.iter().cloned().collect();
    talents.push(crate::talent::Taken {
        id: "trapfinding".into(),
        choice: None,
    });
    me.talents =
        serde_json::from_value(serde_json::to_value(&talents).expect("json")).expect("talents");
    let refused = World::from_state(BUILTIN.clone(), state)
        .err()
        .map(|e| e.to_string());
    assert!(
        refused
            .as_ref()
            .is_some_and(|e| e.contains("talent `trapfinding`")),
        "{refused:?}"
    );
}

/// Moves creature `id` to `to` as a step and lets whoever it steps up beside answer
/// ([`World::step_up`]); what the step brought.
fn step_to(w: &mut World, id: ActorId, to: Pos) -> Vec<Event> {
    let from = w.state.actors[&id].pos;
    w.state.actors.get_mut(&id).expect("the creature").pos = to;
    let mut events = Vec::new();
    w.step_up(id, from, &mut events);
    events
}

fn struck(events: &[Event], by: ActorId, at: ActorId) -> bool {
    (events.iter()).any(|e| {
        matches!(e, Event::Attacked { attacker, target, .. } if (*attacker, *target) == (by, at))
    })
}

#[test]
fn lurking_a_hostile_stepping_up_takes_the_thiefs_blow_unawares_unless_it_hunts_them() {
    let mut w = world("thief");
    let player = w.state.player;
    let lurk = Ability::Class(ClassActive::Lurk);
    assert_eq!(own(&w, lurk), None, "from level 6");
    reach(&mut w, 6);
    assert_eq!(own(&w, lurk), Some(None));
    let here = w.player_pos();
    let far = here.step(Dir::E).step(Dir::E);
    let kobold = beside(&mut w, "kobold", 500, Dir::E);
    w.state.actors.get_mut(&kobold).expect("kobold").pos = far;
    // Nothing without the lurk: the thief is no gatekeeper.
    assert!(!struck(
        &step_to(&mut w, kobold, here.step(Dir::E)),
        player,
        kobold
    ));
    // Too late with a hostile beside: refused, no time.
    let turn = w.state.turn;
    run(&mut w, "use:lurk");
    assert_eq!(last(&w), "Too late to lurk.");
    assert_eq!(w.state.turn, turn);
    assert!(!suffers(&w, "lurking"));
    // From two cells off: a wait in ambush (the kobold comes on meanwhile; it is put back).
    let ready = |w: &mut World, hunting: bool| {
        let at = w.player_pos();
        let k = w.state.actors.get_mut(&kobold).expect("kobold");
        k.pos = far;
        k.effects = Default::default();
        k.mind = Default::default();
        k.mind.last_seen = hunting.then_some(at);
        // Hunting them, it has noticed them; else not (`notice.rs`).
        k.noticed.clear();
        if hunting {
            k.noticed.insert(PLAYER_KEY.to_string(), 0);
        }
        w.news.clear();
    };
    ready(&mut w, false);
    run(&mut w, "use:lurk");
    assert_eq!(w.state.turn, turn + 1, "a wait's time");
    assert!(said(&w).contains(&"You wait in ambush.".to_string()));
    assert!(suffers(&w, "lurking"));
    // A kobold that sees the thief but hunts nobody steps up: struck at once, unawares.
    ready(&mut w, false);
    let events = step_to(&mut w, kobold, here.step(Dir::E));
    assert!(struck(&events, player, kobold));
    let caught = |w: &World| {
        (spoken(w, &w.news).iter())
            .any(|m| m.contains("unsuspecting") || m.contains("whirls to face you"))
    };
    assert!(caught(&w), "{:?}", w.news);
    // One that hunts them is struck, but not caught unawares.
    ready(&mut w, true);
    let events = step_to(&mut w, kobold, here.step(Dir::E));
    assert!(struck(&events, player, kobold));
    assert!(!caught(&w), "{:?}", w.news);
    assert_eq!(
        w.technique,
        crate::world::combat::weapon_active::Technique::default()
    );
    // The next action ends it.
    ready(&mut w, false);
    w.state.actors.get_mut(&kobold).expect("kobold").pos = far.step(Dir::E);
    run(&mut w, "wait");
    assert!(!suffers(&w, "lurking"));
}

#[test]
fn vanishing_act_a_sneak_attack_that_kills_leaves_the_thief_light_footed() {
    let mut w = world("thief");
    let content = w.content().clone();
    reach(&mut w, 40);
    let mods = w.state.player().talent_mods(&content);
    assert_eq!(
        mods.stealth.sneak_kill_status,
        content.status_id("light_footed")
    );
    let kobold = beside(&mut w, "kobold", 1, Dir::E);
    // Asleep, it is unaware of the thief: every blow at it is a sneak attack.
    let asleep = content.sleep_status().expect("asleep");
    let def = content.status(asleep).clone();
    let them = w.state.actors.get_mut(&kobold).expect("kobold");
    them.effects.add(asleep, &def, 1, None);
    for _ in 0..30 {
        assert!(!suffers(&w, "light_footed"));
        run(&mut w, "move:E");
        if !w.state.actors.contains_key(&kobold) {
            assert!(
                suffers(&w, "light_footed"),
                "the kill leaves them light-footed"
            );
            return;
        }
    }
    panic!("no sneak attack killed the kobold");
}

#[test]
fn the_burden_line_fast_healer_and_jack_of_all_trades() {
    let mut t = world("thief");
    let content = t.content().clone();
    // The thief's 25 gives the burden line's first two steps (Uncanny dodge's place, #1198).
    reach(&mut t, 25);
    let me = t.state.player();
    assert!(me.talents.holds("pack_mule", None) && me.talents.holds("porter", None));
    assert_eq!(me.talent_mods(&content).movement.burden_dex, 2);
    let mut b = world("bard");
    // Fast healer, the Vigour talent the table gives (Song of rest before #790): resting's pace
    // half again (`healing_rate` reads it).
    reach(&mut b, 12);
    let after = b
        .state
        .player()
        .talent_mods(&content)
        .vigour
        .resting_percent;
    // Measured against a twin without it (the level's own pick may move the pace too).
    let mut twin = b.state().clone();
    let player = twin.player;
    (twin.actors.get_mut(&player).expect("player").talents).forget("fast_healer");
    let before = (twin.actors[&player].talent_mods(&content))
        .vigour
        .resting_percent;
    assert_eq!(after, before + 50, "Fast healer");
    // Jack of all trades: every trained skill's benefits read 5 higher.
    let id = content.skill_id("tumble").expect("tumble");
    let effect = content
        .skill(id)
        .benefits
        .first()
        .expect("a benefit")
        .effect;
    let raised = |w: &World| {
        let me = w.state.player();
        let bonus: Vec<_> = me.skills.iter().map(|(s, _)| (s, 5)).collect();
        me.skills.effect_with(&content, effect, &bonus)
    };
    // Jack of all trades (25) takes skills up and adds nothing to them; Master of none (50) does.
    reach(&mut b, 25);
    let plain = b.state.player().skills.effect(&content, effect);
    assert_eq!(b.state.player().skill_effect(&content, effect), plain);
    assert_eq!(
        b.state.player().talent_mods(&content).growth.trained_skills,
        0
    );
    reach(&mut b, 50);
    assert_eq!(b.state.player().skill_effect(&content, effect), raised(&b));
    assert_eq!(
        b.state.player().talent_mods(&content).growth.trained_skills,
        5
    );
}

/// The skills the player is trained in, by id, with their values.
fn skill_values(w: &World) -> Vec<(String, u16)> {
    (w.state.player().skills.iter())
        .map(|(id, t)| (w.content().skill(id).id.clone(), t.value))
        .collect()
}

#[test]
fn jack_of_all_trades_takes_up_every_skill_but_sneak_attack_then_master_of_none_raises_them() {
    let mut b = world("bard");
    reach(&mut b, 24);
    let before = skill_values(&b);
    assert!(!b.state.player().talents.has("jack_of_all_trades"));
    reach(&mut b, 25);
    assert!(b.state.player().talents.holds("jack_of_all_trades", None));
    let after = skill_values(&b);
    let content = b.content().clone();
    for (id, skill) in content.skill_ids() {
        let had = before.iter().find(|(s, _)| *s == skill.id);
        let now = after.iter().find(|(s, _)| *s == skill.id).map(|(_, v)| *v);
        match (skill.id.as_str(), had) {
            // The thief's alone (the surprise design's decision 7).
            ("sneak_attack", _) => assert_eq!(now, None, "never Sneak attack"),
            // A skill held already is not taken up again (the level's rolls may raise it).
            (_, Some((_, v))) => assert!(now >= Some(*v), "{}", skill.id),
            // Every other is taken up at 1d4+1 (the level's auto roll lands on the first skill
            // trained in file order, so that one may be raised past it).
            (_, None) => assert!(now.expect("taken up") >= 2, "{id:?}"),
        }
    }
    assert!(said(&b).contains(&"You gain Jack of all trades.".to_string()));
    assert!(said(&b).contains(&"You find you know a little of everything.".to_string()));
    let rows = dump::layer_rows(&b, Layer::Talents);
    assert!(
        rows.iter().any(|r| r == "Jack of all trades (class)"),
        "{rows:?}"
    );
    reach(&mut b, 49);
    let kept = skill_values(&b);
    reach(&mut b, 50);
    assert!(b.state.player().talents.holds("master_of_none", None));
    assert!(said(&b).contains(&"You gain Master of none.".to_string()));
    // Master of none takes nothing up: the skills only grow by the level's rolls.
    assert_eq!(skill_values(&b).len(), kept.len());
}

#[test]
fn a_restored_bard_past_50_is_given_both_and_a_skill_added_later_is_taken_up() {
    // A skill the content adds later is the bard's too: the hand-out reads the content.
    let mut files = ContentFiles::builtin();
    files.flatten_table("skills");
    files.edit_table("skills", |text| {
        format!(
            "{text}\n[[skill]]\nid = \"juggling\"\nname = \"Juggling\"\n\
             description = \"Keeping three things in the air.\"\nkind = \"action\"\n"
        )
    });
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut b = world("bard");
    reach(&mut b, 50);
    let mut state = b.state().clone();
    let player = state.player;
    let me = state.actors.get_mut(&player).expect("player");
    me.talents.forget("jack_of_all_trades");
    me.talents.forget("master_of_none");
    let skills = me.skills.clone();
    let restored = World::from_state(content.clone(), state).expect("restored");
    // Both talents, the first's skills taken up on the way (no news on a restore).
    let me = restored.state.player();
    assert!(me.talents.holds("jack_of_all_trades", None));
    assert!(me.talents.holds("master_of_none", None));
    assert_eq!(me.talent_mods(&content).growth.trained_skills, 5);
    let juggling = content.skill_id("juggling").expect("juggling");
    assert!((2..=5).contains(&me.skills.value(juggling).expect("taken up")));
    assert!(me.skills.iter().count() > skills.iter().count());
    // And it is the same run: restoring again takes nothing up twice.
    let again = World::from_state(content.clone(), restored.state().clone()).expect("again");
    assert_eq!(
        again.state().player().skills,
        restored.state().player().skills
    );
}

#[test]
fn inspire_costs_inspiration_and_virtuoso_sings_longer_for_none() {
    let mut w = world("bard");
    let inspire = Ability::Class(ClassActive::Inspire);
    assert_eq!(own(&w, inspire), None);
    reach(&mut w, 18);
    let pool = w.content().resource_id("inspiration").expect("inspiration");
    assert_eq!(own(&w, inspire), Some(Some(Unavailable::Short(pool))));
    run(&mut w, "use:inspire");
    assert_eq!(last(&w), "You have too little inspiration.");
    w.player_mut().resources.set(pool, 3);
    w.player_mut().mana = 10;
    let turn = w.state.turn;
    run(&mut w, "use:inspire");
    assert!(w.state.turn > turn, "a song's time");
    assert_eq!(w.state.player().mana, 10);
    assert!(suffers(&w, "inspired"));
    let content = w.content().clone();
    let me = w.state.player();
    let profile = me.melee(&content);
    assert_eq!(
        me.effects.sharpen(&content, profile.clone()).to_hit,
        profile.to_hit + 1
    );
    reach(&mut w, 60);
    w.player_mut().resources.set(pool, 0);
    assert_eq!(own(&w, inspire), Some(None), "Virtuoso: free");
    run(&mut w, "use:inspire");
    assert!(suffers(&w, "inspired_greatly"));
}

#[test]
fn throw_your_voice_is_the_bards_alone() {
    let mut w = world("warrior");
    assert_eq!(own(&w, Ability::ThrowVoice), None);
    let at = w.player_pos().step(Dir::E).step(Dir::E);
    run(&mut w, &format!("throw_voice:{},{}", at.x, at.y));
    assert_eq!(last(&w), "You do not know how to throw your voice.");
    let mut b = world("bard");
    reach(&mut b, 32);
    assert_eq!(own(&b, Ability::ThrowVoice), Some(None));
}

#[test]
fn a_volley_looses_three_shots_for_one_then_spends() {
    let mut w = world("ranger");
    let volley = Ability::Class(ClassActive::Volley);
    reach(&mut w, 50);
    assert_eq!(own(&w, volley), Some(None));
    let content = w.content().clone();
    let count = |w: &World| {
        let me = w.state.player();
        me.ammunition_item(&content)
            .map_or(0, |i| me.inventory[i].count)
    };
    let arrows = count(&w);
    let at = w.player_pos().step(Dir::E).step(Dir::E).step(Dir::E);
    let turn = w.state.turn;
    let out = w.apply(&Action::UseAt(ClassActive::Volley, at));
    assert_eq!(w.state.turn, turn + 1, "one shot's time");
    assert_eq!(count(&w), arrows - 3, "three arrows loosed");
    assert!(said(&w).contains(&"You loose a volley!".to_string()));
    // It costs Focus, not a cooldown: 6 of the 10, one back since.
    assert!(!out.events.is_empty());
    let focus = content.resource_id("focus").expect("focus");
    let held = w.state.player().resources.get(focus).map(|p| p.value);
    assert!(held.is_some_and(|v| (4..6).contains(&v)), "{held:?}");
    assert_eq!(own(&w, volley), Some(Some(Unavailable::Short(focus))));
    let turn = w.state.turn;
    run(&mut w, &format!("use:volley:{},{}", at.x, at.y));
    assert_eq!(last(&w), "You have too little focus.");
    assert_eq!(w.state.turn, turn, "refused, no time");
}

#[test]
fn the_new_actives_replay_and_parse() {
    let spec: CharacterSpec = "human,male,ranger".parse().expect("a character");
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
    let at = w.player_pos().step(Dir::E).step(Dir::E);
    let text = format!("xp:3000000 levelup:auto use:volley:{},{} wait", at.x, at.y);
    for action in parse_actions(&text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    assert_eq!(
        Action::UseAt(ClassActive::Volley, Pos::new(3, 4)).to_string(),
        "use:volley:3,4"
    );
    assert!(
        parse_actions("use:volley").is_err(),
        "a volley needs a cell"
    );
    assert_eq!(
        parse_actions("use:inspire").expect("parses"),
        [Action::Use(ClassActive::Inspire, None)]
    );
}

#[test]
fn the_thiefs_actives_replay_and_parse() {
    let spec: CharacterSpec = "human,male,thief".parse().expect("a character");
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
    let text = "xp:100000 levelup:auto use:lurk wait";
    for action in parse_actions(text).expect("actions") {
        w.apply(&action);
        replay.push(&action, &w);
    }
    let verified = Replay::from_json(&replay.to_json())
        .expect("json")
        .run(BUILTIN.clone())
        .expect("the replay verifies");
    assert_eq!(verified.state_hash(), w.state_hash());
    let action = Action::Use(ClassActive::Lurk, None);
    assert_eq!(
        parse_actions("use:lurk").expect("parses"),
        std::slice::from_ref(&action)
    );
    assert_eq!(action.to_string(), "use:lurk");
}

#[test]
fn a_master_thief_with_daggers_and_ambusher_sneaks_at_seven() {
    // Thief design §4.3: ×2 everyone's, +2 daggers at rank 8, +1 Ambusher, +1 Improved sneak
    // attack, +1 Master thief: ×7, and a ×2 dagger's sneak critical rolls 14 times.
    let mut w = world("thief");
    let content = w.content().clone();
    let player = w.state.player;
    let daggers = content.weapon_skills().id("daggers").expect("daggers");
    w.player_mut().weapon_skills.raise(daggers, 8);
    reach(&mut w, 59);
    if !w.state.player().talents.has("ambusher") {
        w.player_mut().talents.take("ambusher", None);
    }
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 6);
    reach(&mut w, 60);
    assert_eq!(w.sneak_multiplier(player, Some(daggers)), 7);
    let profile = w.state.player().melee(&content);
    assert_eq!(profile.crit, 2, "the dagger's ×2");
    let sneaking = w.sneak_profile(player, (Some(daggers), true), profile.clone());
    assert_eq!(u32::from(sneaking.crit) * sneaking.sneak, 14);
    assert_eq!(sneaking.threat, profile.threat - 2);
}

#[test]
fn the_thief_has_practised_feint_at_twelve() {
    let mut w = world("thief");
    let content = w.content().clone();
    assert_eq!(w.state.player().talent_mods(&content).stealth.feint, 0);
    reach(&mut w, 12);
    assert!(class_rows(&w).iter().any(|row| row == "Practised feint"));
    assert_eq!(w.state.player().talent_mods(&content).stealth.feint, 4);
}

#[test]
fn a_new_thief_spots_known_for_and_listens() {
    // Thief design §4.4: Spot 2d6+10 and known for, Listen 2d4+4 trained, Balance the one
    // optional skill.
    let w = world("thief");
    let content = w.content().clone();
    let thief = content.class("thief").expect("the thief");
    let skill = |name: &str| content.skill_id(name).expect(name);
    let dice = |name: &str| {
        (thief.skills.iter())
            .find(|(id, _)| *id == skill(name))
            .map(|(_, d)| d.to_string())
    };
    assert_eq!(dice("spot").as_deref(), Some("2d6+10"));
    assert_eq!(dice("listen").as_deref(), Some("2d4+4"));
    assert!(thief.known_for.contains(&skill("spot")));
    let optional: Vec<_> = thief.optional_skills.iter().map(|o| o.skill).collect();
    assert_eq!(optional, [skill("balance")]);
    for name in ["spot", "listen"] {
        assert!(
            w.state.player().skills.value(skill(name)).is_some(),
            "{name} trained"
        );
    }
}
