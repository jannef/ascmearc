//! The Shadow and Wayfarer talents (#239): effective eyes (Night eyes, Dark
//! adaptation, which took in Owl eyes, #817), Blood scent, Lamplighter, Ambusher, and the land's: Swimmer, Marsh
//! walker, Beast-friend. Each changes the one rule it names.

use crate::action::AttackKind;
use crate::content::{ContentFiles, Stance};
use crate::light::Light;
use crate::skills::{SkillId, Trained};
use crate::talent::{Candidate, Refusal, may_take};
use crate::test_support::draws;
use crate::test_support::run;
use crate::world::*;
use std::sync::LazyLock;

/// A pitch-dark corridor: the player at its west end, a giant rat seven cells east.
const DEN: &str = r#"
name = "Den"
ambient = [0, 0, 0, 0]
map = '''
##########
#@......r#
##########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"r" = { terrain = "floor", creature = "rat" }
"#;

/// A lit fen below freezing: still water (~), marsh (m), reeds (r), ice 5 cm thick (i), and
/// thin ice (t), the player on the floor west of them.
const FEN: &str = r#"
name = "Fen"
temperature = -5
ambient = [255, 255, 255, 0]
map = '''
#########
#@~mrit.#
#########
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"~" = "water"
"m" = "marsh"
"r" = "reeds"
"i" = { terrain = "water", ice = 50 }
"t" = { terrain = "water", ice = 20 }
"#;

static CONTENT: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    for (name, level) in [("den", DEN), ("fen", FEN)] {
        files.insert(&format!("levels/{name}.toml"), level);
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!(
                "name = \"{name}\"\nstart_level = \"{name}\"\nhp = 20\n\
                 stats = {{ strength = 40, toughness = 40 }}\n"
            ),
        );
    }
    // A warrior in the den, for the Wayfarer picks a class does not give.
    files.insert(
        "scenarios/warrior.toml",
        "name = \"warrior\"\nstart_level = \"den\"\n\
         character = { race = \"human\", gender = \"male\", class = \"warrior\" }\n",
    );
    Arc::new(Content::load(&files).expect("test content is valid"))
});

fn world(scenario: &str) -> World {
    World::new(CONTENT.clone(), scenario, None).expect("scenario starts")
}

/// The player takes talent `id` (one rank more), without a level to pick it at, and looks
/// again.
fn give(world: &mut World, id: &str) {
    assert!(CONTENT.talents().id(id).is_some(), "{id}");
    world.player_mut().talents.take(id, None);
    world.perceive(&mut Vec::new());
}

fn look(world: &mut World) {
    world.perceive(&mut Vec::new());
}

/// The first creature on the player's level.
fn creature(world: &World) -> ActorId {
    let level = world.state.current().id.clone();
    (world.state.actors.values())
        .find(|a| a.id != world.state.player && a.level == level)
        .map(|a| a.id)
        .expect("a creature")
}

fn sees(world: &World, id: ActorId) -> bool {
    world.perception().actors().iter().any(|a| a.id == id)
}

fn terrain<'a>(world: &'a World, id: &str) -> &'a crate::content::TerrainDef {
    world
        .content()
        .terrain(world.content().terrain_id(id).expect("terrain"))
}

#[test]
fn the_eyes_are_the_profile_as_the_talents_change_it() {
    let mut w = world("den");
    assert_eq!(w.eyes().threshold, 40);
    give(&mut w, "night_eyes");
    assert_eq!(w.eyes().threshold, 20, "half the light");
    assert_eq!(
        w.perception().vision().threshold,
        20,
        "perception reads the eyes"
    );
    assert_eq!(
        w.perception().vision().id,
        "normal",
        "named as the base profile"
    );
    // Dark adaptation gives low-light eyes darkvision of their own.
    let mut w = world("den");
    w.state.vision = "low_light".into();
    give(&mut w, "dark_adaptation");
    assert_eq!((w.eyes().threshold, w.eyes().darkvision), (12, 2));
}

#[test]
fn dark_adaptation_is_for_darkvision_or_low_light_eyes() {
    let w = world("den");
    let book = CONTENT.talents();
    let def = book.get(book.id("dark_adaptation").expect("the talent"));
    let player = w.state.player();
    let who = |eyes| crate::talent::Candidate {
        eyes,
        ..crate::talent::Candidate::player(&CONTENT, player, None, 3)
    };
    for eyes in ["darkvision", "low_light"] {
        let may = crate::talent::may_take(&CONTENT, &who(Some(eyes)), def, None);
        assert_eq!(may, Ok(()), "{eyes}");
    }
    let refused = crate::talent::may_take(&CONTENT, &who(Some("normal")), def, None);
    let Err(refusal) = refused else {
        panic!("normal eyes may not take it");
    };
    assert_eq!(
        crate::test_support::english_of(
            &CONTENT,
            &refusal.words(&CONTENT, crate::lang::Arg::text(def.name.as_str()))
        ),
        "You cannot take Dark adaptation: you need darkvision or low-light eyes."
    );
}

#[test]
fn dark_adaptation_sees_farther_in_the_dark() {
    let mut w = world("den");
    let rat = creature(&w);
    w.state.vision = "darkvision".into();
    // The player has noticed it (`notice.rs`): what is asked here is whether their eyes reach it.
    crate::test_support::noticed(&mut w);
    look(&mut w);
    assert!(!sees(&w, rat), "seven cells off, beyond darkvision");
    give(&mut w, "dark_adaptation");
    assert_eq!(w.eyes().darkvision, 7);
    assert!(sees(&w, rat));
    assert!(
        w.perception()
            .light(w.state.actors[&rat].pos)
            .is_some_and(|l| l.darkvision)
    );
}

#[test]
fn blood_scent_sees_a_bleeding_creature_in_the_dark() {
    let mut w = world("den");
    let rat = creature(&w);
    w.state.vision = "darkvision".into();
    give(&mut w, "blood_scent");
    assert!(!sees(&w, rat), "not bleeding");
    let bleeding = CONTENT.status_id("bleeding").expect("bleeding");
    w.afflict(rat, bleeding, 1, None, &mut Vec::new());
    look(&mut w);
    assert!(sees(&w, rat), "bleeding, within the scent's reach");
    // Without the talent, the same rat stays unseen.
    w.player_mut().talents = Default::default();
    look(&mut w);
    assert!(!sees(&w, rat));
}

#[test]
fn a_full_moon_lets_hounds_nose_smell_blood_two_cells_farther() {
    // Hound's nose reaches six cells: the rat bleeds seven off. The built-in moon is full at
    // the start of the 16th (the flavour; underground all the same).
    let mut w = world("den");
    let rat = creature(&w);
    w.state.vision = "darkvision".into();
    give(&mut w, "hounds_nose");
    let bleeding = CONTENT.status_id("bleeding").expect("bleeding");
    w.afflict(rat, bleeding, 1, None, &mut Vec::new());
    let at = |day: u32| crate::time::GameTime::from_calendar(1444, 11, day, 0, 0).expect("a date");
    w.state.time = at(12);
    look(&mut w);
    assert!(!sees(&w, rat), "a waxing moon: out of reach");
    w.state.time = at(16);
    look(&mut w);
    assert!(sees(&w, rat), "the full moon: two cells more");
    // Blood scent is no gift: the moon does not lengthen it.
    w.player_mut().talents = Default::default();
    give(&mut w, "blood_scent");
    let reach = w.state.player().talent_mods(&CONTENT).senses.scent[0].1;
    if reach < 7 {
        assert!(!sees(&w, rat), "Blood scent's {reach} cells");
    }
}

#[test]
fn lamplighter_burns_the_lantern_brighter() {
    let mut w = world("showcase");
    run(&mut w, "use_tool");
    let preset = |w: &World, id: &str| {
        let light = CONTENT.light_id(id).expect("preset");
        w.perception()
            .light_sources()
            .iter()
            .any(|s| s.preset() == Some(light))
    };
    assert!(preset(&w, "lantern"));
    give(&mut w, "lamplighter");
    assert!(preset(&w, "lantern_bright"));
    assert!(!preset(&w, "lantern"));
    // Hooded, it burns as the hooded light, talent or not.
    w.apply(&Action::UseTool);
    assert!(preset(&w, "lantern_hooded"));
    assert!(!preset(&w, "lantern_bright"));
    // Doused and lit again, it burns bright.
    w.apply(&Action::UseTool);
    w.apply(&Action::UseTool);
    assert!(preset(&w, "lantern_bright"));
    assert!(
        CONTENT
            .light(CONTENT.light_id("lantern_bright").expect("bright"))
            .radius
            == CONTENT
                .light(CONTENT.light_id("lantern").expect("lantern"))
                .radius
                + 1
    );
}

#[test]
fn ambusher_steps_up_the_sneak_attack_on_a_creature_that_has_not_seen_you() {
    let mut w = world("den");
    let (player, rat) = (w.player_id(), creature(&w));
    assert!(
        w.unaware(rat, player),
        "in the dark, it does not see the player"
    );
    assert!(w.sneaking(player, rat, false), "everyone sneak-attacks");
    assert_eq!(w.sneak_multiplier(player, None), 2, "without the talent");
    give(&mut w, "ambusher");
    assert_eq!(w.sneak_multiplier(player, None), 3);
    // A creature hunting someone it has lost sight of is unaware of them all the same (#2656).
    w.state.actors.get_mut(&rat).expect("rat").mind.last_seen = Some(Pos::new(1, 1));
    assert!(w.unaware(rat, player));
    assert!(w.sneaking(player, rat, false));
    // Nor is one that sees the player, in the light.
    let mut lit = world("den");
    give(&mut lit, "ambusher");
    let rat = creature(&lit);
    lit.state.current_mut().ambient = Light::new(255, 255, 255, 0);
    // It has looked and noticed the player (`notice.rs`).
    crate::test_support::noticed(&mut lit);
    assert!(!lit.unaware(rat, player));
    assert!(!lit.sneaking(player, rat, false));
}

#[test]
fn a_swimmer_wades_as_they_walk() {
    let mut w = world("fen");
    let player = w.player_id();
    let price = |w: &World, id: &str| w.step_price(player, terrain(w, id), false);
    let floor = price(&w, "floor");
    for id in ["water", "running_water", "shallow_water", "marsh", "reeds"] {
        assert!(price(&w, id) > floor, "{id}");
    }
    give(&mut w, "swimmer");
    for id in ["water", "running_water", "shallow_water"] {
        assert_eq!(price(&w, id), floor, "{id}");
    }
    assert!(price(&w, "marsh") > floor);
    // Through the turn: the wade east takes a plain step.
    let out = run(&mut w, "move:E");
    assert_eq!(out[0].elapsed, Duration::seconds(6));
}

#[test]
fn a_swimmer_takes_no_harm_from_a_plunge() {
    let plunge = |swimmer: bool| {
        let mut w = world("fen");
        if swimmer {
            give(&mut w, "swimmer");
        }
        let hp = w.perception().own_hp().0;
        run(&mut w, "move:E*5");
        assert_eq!(w.player_pos(), Pos::new(6, 1));
        let fell = w.messages().iter().any(|m| m.text.contains("plunge"));
        assert!(fell, "thin ice gives way under a person");
        hp - w.perception().own_hp().0
    };
    assert!(plunge(false) > 0);
    assert_eq!(plunge(true), 0);
}

#[test]
fn natures_ward_never_catches_a_disease_wading() {
    let mut w = world("fen");
    let marsh = CONTENT.terrain_id("marsh").expect("marsh");
    give(&mut w, "natures_ward");
    let rng = draws(&w);
    // A hundred hours in the marsh: a sure catch for anyone else.
    w.wade(marsh, 360_000);
    assert_eq!(draws(&w), rng, "nothing drawn");
    assert!(w.state.player().diseases.is_empty());
    let mut other = world("fen");
    other.wade(marsh, 360_000);
    assert_ne!(draws(&other), rng, "exposed, they check");
}

/// Whether a level-1 warrior with Survival trained at `survival` may pick Nature's ward.
fn warrior_may_take_natures_ward(survival: u16) -> Result<(), Refusal> {
    let mut w = world("warrior");
    let skill = CONTENT.skill_id("survival").expect("Survival");
    let me = w.player_mut();
    let mut all: Vec<(SkillId, Trained)> = me.skills.iter().filter(|(s, _)| *s != skill).collect();
    all.push((
        skill,
        Trained {
            value: survival,
            marks: 0,
        },
    ));
    me.skills = all.into_iter().collect();
    let book = CONTENT.talents();
    let def = book.get(book.id("natures_ward").expect("shipped"));
    let who = Candidate::player(&CONTENT, w.state.player(), w.state.character.as_ref(), 1);
    may_take(&CONTENT, &who, def, None)
}

#[test]
fn natures_ward_is_taken_by_a_warrior_with_survival_20() {
    assert_eq!(warrior_may_take_natures_ward(20), Ok(()));
}

#[test]
fn natures_ward_is_unmet_below_survival_20() {
    assert!(matches!(
        warrior_may_take_natures_ward(19),
        Err(Refusal::Unmet(_))
    ));
}

#[test]
fn a_beast_friend_is_left_be_by_animals_until_they_attack_one() {
    let mut w = world("den");
    let (player, rat) = (w.player_id(), creature(&w));
    assert_eq!(w.stance(player, rat), Stance::Hostile);
    give(&mut w, "beast_friend");
    assert_eq!(w.stance(player, rat), Stance::Neutral);
    assert_eq!(w.stance(rat, player), Stance::Neutral);
    // An attack (here only its intent) ends it for the type, and it is saved.
    w.attack_with(player, rat, AttackKind::Melee, None, &mut Vec::new());
    assert_eq!(w.stance(player, rat), Stance::Hostile);
    assert!(w.state.progress.empathy_broken.contains("rat"));
    let json = serde_json::to_string(&w.state).expect("serializes");
    let back: WorldState = serde_json::from_str(&json).expect("loads");
    assert_eq!(back.progress, w.state.progress);
}

#[test]
fn a_beast_friend_sees_animals_as_neutral() {
    let mut w = world("den");
    w.state.current_mut().ambient = Light::new(255, 255, 255, 0);
    look(&mut w);
    let hostile = |w: &World| {
        let view = w.perception();
        (view.actors().iter()).any(|a| view.stance(a) == Stance::Hostile)
    };
    assert!(hostile(&w), "the rat, seen in the light");
    give(&mut w, "beast_friend");
    assert!(!hostile(&w));
    let view = w.perception();
    let vermin = CONTENT.factions().id("vermin").expect("vermin");
    let rats: Vec<_> = (view.actors().iter())
        .filter(|a| a.faction == Some(vermin))
        .collect();
    assert!(!rats.is_empty(), "the rat is in sight");
    for seen in rats {
        assert_eq!(view.stance(seen), Stance::Neutral);
    }
}
