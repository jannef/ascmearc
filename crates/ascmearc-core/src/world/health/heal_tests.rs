//! Treating oneself with the Heal skill (#549): only those trained in Heal may
//! try, and only with something to treat; a try is an Intelligence check plus Heal against the
//! data's difficulty; bleeding stops and may be tried again after a failure; a poison eases a
//! degree and a disease is eased, each once only, the mark clearing as they end; refusals take
//! no time; marks; saves and replays.

use crate::ability::{Ability, Unavailable};
use crate::action::parse_actions;
use crate::content::{ContentFiles, DiseaseId, StatusId};
use crate::heal::Ailment;
use crate::skills::{Effect, SkillId, Trained};
use crate::stats::Stat;
use crate::test_support::english_of;
use crate::test_support::{last_text as last_message, texts as messages};
use crate::time::Duration;
use crate::world::*;

/// A lit room with nothing in it.
const ROOM: &str = r##"
name = "Room"
ambient = [255, 255, 255, 0]
map = '''
#####
#@..#
#...#
#####
'''
[legend]
"." = "floor"
"#" = "wall"
"@" = { terrain = "floor", spawn = "player" }
"##;

/// The built-in content plus the room, with scenarios `room` (average stats, untrained), `sage`
/// (Intelligence 18), and `priest` (a human priest: trained in Heal); with `eager`, Heal earns a
/// mark on every try.
fn files(eager: bool) -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.insert("levels/room.toml", ROOM);
    for (name, extra) in [
        ("room", "start_level = \"room\"\nhp = 1000\n"),
        (
            "sage",
            "start_level = \"room\"\nhp = 1000\nstats = { intelligence = 18 }\n",
        ),
        (
            "priest",
            "start_level = \"room\"\ncharacter = { race = \"human\", gender = \
             \"female\", class = \"priest\" }\n",
        ),
    ] {
        files.insert(
            &format!("scenarios/{name}.toml"),
            &format!("name = \"{name}\"\n{extra}"),
        );
    }
    if eager {
        files.replace_in_table(
            "skills",
            "mark = [{ on = \"heal\", chance = 30 }]",
            "mark = [{ on = \"heal\", chance = 100 }]",
        );
    }
    files
}

fn content(eager: bool) -> Arc<Content> {
    Arc::new(Content::load(&files(eager)).expect("test content is valid"))
}

fn world(scenario: &str) -> World {
    World::new(content(false), scenario, None).expect("world")
}

fn heal_skill(w: &World) -> SkillId {
    w.content().skill_id("heal").expect("Heal")
}

/// The player trained in Heal at `value`.
fn train(w: &mut World, value: u16) {
    let id = heal_skill(w);
    let player = w.state.player;
    let mut edit = w.edit_actor(player).expect("player");
    let skills = &mut edit.skills;
    let mut all: Vec<(SkillId, Trained)> = skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    *skills = all.into_iter().collect();
    drop(edit);
}

/// What the player adds to a try: the Intelligence modifier and what Heal gives.
fn modifier(w: &World) -> i32 {
    let me = w.state.player();
    me.effective_stats().modifier(Stat::Intelligence) + me.skill_effect(w.content(), Effect::Heal)
}

fn status(w: &World, id: &str) -> StatusId {
    w.content().status_id(id).expect(id)
}

/// The player suffers `severity` more degrees of status `id`.
fn afflict(w: &mut World, id: &str, severity: u16) {
    let (player, status) = (w.state.player, status(w, id));
    w.afflict(player, status, severity, None, &mut Vec::new());
}

fn severity(w: &World, id: &str) -> Option<u16> {
    let status = status(w, id);
    w.state.player().effects.get(status).map(|e| e.severity)
}

/// The player has caught disease `id`, and it shows (not yet known by name).
fn sicken(w: &mut World, id: &str) -> DiseaseId {
    let (player, disease) = (w.state.player, w.content().disease_id(id).expect(id));
    assert!(w.infect(player, disease, None));
    let actor = w.state.actors.get_mut(&player).expect("player");
    actor
        .rare_held_mut()
        .and_then(|r| r.diseases.get_mut(disease))
        .expect("caught")
        .left = 1;
    w.apply(&Action::Wait);
    assert!(
        w.state
            .player()
            .rare()
            .diseases
            .get(disease)
            .is_some_and(|i| i.shown)
    );
    disease
}

fn heal_in_menu(w: &World) -> Option<Option<Unavailable>> {
    (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Heal)
        .map(|a| a.unavailable)
}

/// Rigs the player's next try (`heal/player`, drawn as it is made) against `difficulty` to be
/// `made` at its edge or failed by one, with what the player adds now ([`modifier`]).
fn rig_try(w: &mut World, difficulty: i32, made: bool) {
    let plus = modifier(w);
    crate::test_support::rig_check(w, "heal/player", plus, difficulty, made);
}

#[test]
fn only_those_trained_in_heal_may_treat_and_only_with_something_to_treat() {
    let mut w = world("room");
    afflict(&mut w, "bleeding", 5);
    assert_eq!(heal_in_menu(&w), None, "untrained: not in the menu");
    let out = w.apply(&Action::Heal {
        what: None,
        ally: None,
    });
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last_message(&w), "You know nothing of healing.");
    assert_eq!(severity(&w, "bleeding"), Some(5));

    let mut w = world("room");
    train(&mut w, 0);
    assert_eq!(
        heal_in_menu(&w),
        Some(Some(Unavailable::NothingToTreat)),
        "trained, nothing to treat: greyed out"
    );
    assert_eq!(
        crate::test_support::english_of(
            w.content(),
            &Unavailable::NothingToTreat.reason(w.content())
        ),
        "nothing to treat"
    );
    for (action, said) in [
        ("heal", "There is nothing to treat."),
        ("heal:bleeding", "There is nothing like that to treat."),
        ("heal:filth_fever", "There is nothing like that to treat."),
        ("heal:nonsense", "There is nothing to treat."),
    ] {
        let action = action.parse().expect("action");
        let out = w.apply(&action);
        assert!(!out.took_turn && out.elapsed.is_zero(), "{action}");
        assert_eq!(last_message(&w), said, "{action}");
    }
    afflict(&mut w, "bleeding", 5);
    assert_eq!(heal_in_menu(&w), Some(None), "bleeding: usable");
    let heal = heal_skill(&w);
    assert!(
        !(w.perception().abilities().iter())
            .any(|a| matches!(a.ability, Ability::Skill(id) if id == heal)),
        "Heal is listed as its use, not as a skill"
    );
    assert_eq!(
        Ability::Heal.action(w.content(), None),
        Some(Action::Heal {
            what: None,
            ally: None
        })
    );
    assert_eq!(Ability::Heal.aim(w.content()), crate::ability::Aim::Ailment);
    // A priest is trained in it from the start.
    let mut priest = world("priest");
    afflict(&mut priest, "bleeding", 1);
    assert_eq!(heal_in_menu(&priest), Some(None));
}

/// Bleeding at five degrees: its treat's difficulty, 6 and 2 a degree.
const BLEEDING_AT_FIVE: i32 = 6 + 2 * 5;

#[test]
fn bleedings_difficulty_rises_with_its_degrees() {
    let w = world("room");
    let treat = (w.content().status(status(&w, "bleeding")).treat.clone()).expect("treat");
    assert_eq!(treat.difficulty_at(5), BLEEDING_AT_FIVE);
}

/// The sage (Intelligence 18) trained in Heal at 100, bleeding five degrees, the try rigged.
fn sage_bleeding(made: bool) -> (World, Outcome) {
    let mut w = world("sage");
    train(&mut w, 100);
    afflict(&mut w, "bleeding", 5);
    rig_try(&mut w, BLEEDING_AT_FIVE, made);
    let out = w.apply(&"heal:bleeding".parse().expect("action"));
    (w, out)
}

#[test]
fn a_try_takes_a_quarter_of_a_minute() {
    let (_, out) = sage_bleeding(true);
    assert!(out.took_turn);
    assert_eq!(out.elapsed, Duration::seconds(15));
}

/// Made at its edge with Intelligence and Heal added: neither may be left out of the check.
#[test]
fn a_made_try_stops_the_bleeding() {
    let (w, _) = sage_bleeding(true);
    assert_eq!(severity(&w, "bleeding"), None);
    assert!(messages(&w).ends_with(&[
        "You bind the wound.".to_string(),
        "The bleeding stops.".to_string(),
    ]));
}

#[test]
fn a_failed_try_leaves_the_blood_running_and_may_be_tried_again() {
    let (w, _) = sage_bleeding(false);
    assert_eq!(severity(&w, "bleeding"), Some(5));
    assert_eq!(last_message(&w), "The blood still runs.");
    assert_eq!(heal_in_menu(&w), Some(None));
}

/// The untrained-looking room, trained in Heal at 0, poisoned four degrees, its first try rigged
/// to be `made`: a poison's difficulty is 8 and a degree.
fn poisoned_after_a_try(made: bool) -> World {
    let mut w = world("room");
    train(&mut w, 0);
    afflict(&mut w, "poisoned", 4);
    rig_try(&mut w, 8 + 4, made);
    assert!(w.apply(&"heal:poisoned".parse().expect("action")).took_turn);
    w
}

#[test]
fn a_made_try_eases_a_poison_a_degree() {
    let w = poisoned_after_a_try(true);
    assert_eq!(severity(&w, "poisoned"), Some(3));
    assert_eq!(last_message(&w), "You draw out some of the poison.");
}

#[test]
fn a_failed_try_leaves_the_poison() {
    let w = poisoned_after_a_try(false);
    assert_eq!(severity(&w, "poisoned"), Some(4));
    assert_eq!(last_message(&w), "The poison will not come out.");
}

/// After a try that came out `made`, a second, made, eases the poison a degree more.
fn poison_tried_again_after(made: bool) {
    let mut w = poisoned_after_a_try(made);
    assert_eq!(heal_in_menu(&w), Some(None));
    let before = severity(&w, "poisoned").expect("still poisoned");
    rig_try(&mut w, 8 + i32::from(before), true);
    let out = w.apply(&"heal:poisoned".parse().expect("action"));
    assert!(out.took_turn && !out.elapsed.is_zero());
    assert_eq!(severity(&w, "poisoned"), Some(before - 1));
}

#[test]
fn a_poison_may_be_tried_again_after_a_failure() {
    poison_tried_again_after(false);
}

#[test]
fn a_poison_may_be_tried_again_after_a_success() {
    poison_tried_again_after(true);
}

#[test]
fn a_disease_not_known_by_name_is_offered_as_a_sickness() {
    let mut w = world("room");
    train(&mut w, 0);
    sicken(&mut w, "filth_fever");
    let own = w.perception().own_ailments();
    assert_eq!(own.len(), 1);
    assert_eq!(english_of(w.content(), &own[0].name), "Sickness");
    assert_eq!(own[0].action, "heal:filth_fever".parse().expect("action"));
}

/// The room's player, trained in Heal at 0, with filth fever showing, before and after a try
/// rigged to be `made`.
fn fever_tried(made: bool) -> (World, crate::disease::Infection, crate::disease::Infection) {
    let mut w = world("room");
    train(&mut w, 0);
    let fever = sicken(&mut w, "filth_fever");
    let before = *w.state.player().rare().diseases.get(fever).expect("it");
    let difficulty = w.content().disease(fever).difficulty;
    rig_try(&mut w, difficulty, made);
    let none = Action::Heal {
        what: None,
        ally: None,
    };
    assert!(w.apply(&none).took_turn);
    let after = *w
        .state
        .player()
        .rare()
        .diseases
        .get(fever)
        .expect("never cured outright");
    (w, before, after)
}

/// Filth fever is shaken off by two checks won in a row: a made try counts as one.
#[test]
fn a_made_try_eases_a_disease_as_a_check_won() {
    let (w, before, after) = fever_tried(true);
    assert_eq!(last_message(&w), "You ease the sickness somewhat.");
    assert_eq!(after.streak, before.streak + 1);
}

#[test]
fn a_failed_try_does_no_more_for_a_disease() {
    let (w, before, after) = fever_tried(false);
    assert_eq!(last_message(&w), "You can do no more for the sickness.");
    assert_eq!(after.streak, before.streak);
}

/// Made or failed, a disease may be tried again at once, and the try never cures it.
fn disease_tried_again_after(made: bool) {
    let (mut w, _, _) = fever_tried(made);
    assert_eq!(heal_in_menu(&w), Some(None));
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    let difficulty = w.content().disease(fever).difficulty;
    rig_try(&mut w, difficulty, true);
    let out = w.apply(&Action::Heal {
        what: Some("filth_fever".into()),
        ally: None,
    });
    assert!(out.took_turn);
    assert!(w.state.player().rare().diseases.get(fever).is_some());
}

#[test]
fn a_disease_may_be_tried_again_after_a_failure_and_is_never_cured() {
    disease_tried_again_after(false);
}

#[test]
fn a_disease_may_be_tried_again_after_a_success_and_is_never_cured() {
    disease_tried_again_after(true);
}

#[test]
fn a_disease_named_with_its_own_article_is_not_given_another() {
    // "the shakes", never "the the shakes" (#1944): the data writes its name with its article,
    // and `{disease:the}` adds none to it (`en::own_article`).
    let mut w = World::new(content(false), "room", Some(1)).expect("world");
    train(&mut w, 0);
    let shakes = sicken(&mut w, "the_shakes");
    let player = w.state.player;
    let actor = w.state.actors.get_mut(&player).expect("player");
    actor
        .rare_held_mut()
        .and_then(|r| r.diseases.get_mut(shakes))
        .expect("caught")
        .progressions = 1;
    w.apply(&Action::Heal {
        what: Some("the_shakes".into()),
        ally: None,
    });
    let said = last_message(&w);
    assert!(
        [
            "You ease the shakes somewhat.",
            "You can do no more for the shakes."
        ]
        .contains(&said.as_str()),
        "{said}"
    );
}

#[test]
fn the_treat_menu_names_a_known_disease_as_written() {
    // As main: "Filth fever", "The shakes" (`{disease:Bare}`), never "The filth fever".
    for (id, name) in [("filth_fever", "Filth fever"), ("the_shakes", "The shakes")] {
        let mut w = World::new(content(false), "room", Some(1)).expect("world");
        train(&mut w, 0);
        let d = sicken(&mut w, id);
        let player = w.state.player;
        let actor = w.state.actors.get_mut(&player).expect("player");
        actor
            .rare_held_mut()
            .and_then(|r| r.diseases.get_mut(d))
            .expect("caught")
            .progressions = 1;
        let own = w.perception().own_ailments();
        assert_eq!(english_of(w.content(), &own[0].name), name);
    }
}

#[test]
fn one_template_names_a_disease_with_or_without_its_own_article_and_agrees_with_it() {
    // A template's `{disease:The} {disease:is}`, through the shipped English and the data's
    // names: "the shakes" keeps its article and is plural, "mummy rot" takes the template's.
    let mut files = ContentFiles::builtin();
    files.insert(
        "lang/en/messages/test.toml",
        "cured = \"{disease:The} {disease:is} cured.\"\n",
    );
    let content = crate::content::Content::load(&files).expect("content");
    let said = |id: &str| {
        let d = content.disease_id(id).expect(id);
        let msg = crate::lang::Msg::new(crate::lang::MessageId::owned("test.cured"))
            .role("disease", crate::heal::phrase(&content, d));
        let entry = crate::lang::Entry::new(0, msg);
        crate::messages::english(&content, &entry, &crate::lang::written_key)
    };
    assert_eq!(said("the_shakes"), "The shakes are cured.");
    assert_eq!(said("mummy_rot"), "The mummy rot is cured.");
}

/// Disease `id` showing on the room's player, trained in Heal at 0, its `streak` of checks won set and
/// a hundred seconds to its next turn, after a try rigged made: its streak stays, and its next
/// turn is a full interval from the try (less the try's own seconds, which passed).
fn put_off(id: &str, streak: u8) {
    let mut w = world("room");
    train(&mut w, 0);
    let disease = sicken(&mut w, id);
    let player = w.state.player;
    let infection = (w.state.actors.get_mut(&player))
        .and_then(|a| a.rare_held_mut().and_then(|r| r.diseases.get_mut(disease)))
        .expect("it");
    infection.streak = streak;
    infection.left = 100;
    let difficulty = w.content().disease(disease).difficulty;
    rig_try(&mut w, difficulty, true);
    w.apply(&Action::Heal {
        what: Some(id.into()),
        ally: None,
    });
    assert!(
        last_message(&w).starts_with("You ease"),
        "{}",
        last_message(&w)
    );
    let after = *w
        .state
        .player()
        .rare()
        .diseases
        .get(disease)
        .expect("not cured");
    let interval = w.content().disease(disease).interval_seconds();
    assert_eq!(after.streak, streak);
    assert!(u64::from(after.left) > interval - 60, "{}", after.left);
}

#[test]
fn a_disease_that_never_recovers_has_its_next_turn_put_off() {
    put_off("grave_rot", 0);
}

#[test]
fn a_disease_one_check_from_recovering_has_its_next_turn_put_off() {
    put_off("filth_fever", 1);
}

#[test]
fn several_ailments_are_listed_bleeding_first() {
    let mut w = world("room");
    train(&mut w, 0);
    sicken(&mut w, "filth_fever");
    afflict(&mut w, "poisoned", 2);
    afflict(&mut w, "bleeding", 3);
    let names: Vec<String> = (w.perception().own_ailments().into_iter())
        .map(|a| english_of(w.content(), &a.name))
        .collect();
    assert_eq!(names, ["Bleeding", "Poisoned", "Sickness"]);
    let me = w.state.player();
    let first = crate::heal::treatable(me, w.content())[0];
    assert_eq!(first, Ailment::Status(status(&w, "bleeding")));
}

#[test]
fn a_try_may_earn_heal_a_mark() {
    let mut w = World::new(content(true), "room", None).expect("world");
    train(&mut w, 0);
    afflict(&mut w, "bleeding", 5);
    w.apply(&Action::Heal {
        what: None,
        ally: None,
    });
    let heal = heal_skill(&w);
    let marks = w.state.player().skills.get(heal).map(|t| t.marks);
    assert_eq!(marks, Some(1), "a try, whatever came of it");
}

/// The player's one ally beside them: its id and the way to it.
fn ally_beside(w: &World) -> Option<(ActorId, crate::geom::Dir)> {
    (crate::world::allies_beside(&w.state).first()).map(|&(d, a)| (a.id, d))
}

/// The room's player, trained in Heal at 0, with a wolf beside them bleeding two degrees: the world,
/// the wolf, and the way to it.
fn wolf_bleeding() -> (World, ActorId, crate::geom::Dir) {
    let mut w = world("room");
    train(&mut w, 0);
    w.apply(&parse_actions("ally:wolf").expect("action")[0]);
    let (wolf, dir) = ally_beside(&w).expect("the wolf beside the player");
    let bleeding = status(&w, "bleeding");
    w.afflict(wolf, bleeding, 2, None, &mut Vec::new());
    w.perceive(&mut Vec::new());
    (w, wolf, dir)
}

/// Design ranger-companion.md §9, "Tending": anyone trained in Heal, from the start.
#[test]
fn an_allys_ailment_beside_the_player_is_offered_by_name_and_way() {
    let (w, _, dir) = wolf_bleeding();
    // Offered though the player has nothing of their own to treat.
    let offered = w.perception().own_ailments();
    assert_eq!(offered.len(), 1, "{offered:?}");
    assert_eq!(
        english_of(w.content(), &offered[0].name),
        "Your wolf's bleeding"
    );
    assert_eq!(
        offered[0].action.to_string(),
        format!("heal:bleeding:{dir}")
    );
    assert_eq!(heal_in_menu(&w), Some(None), "usable for the ally's sake");
}

#[test]
fn a_bare_heal_is_the_players_own_and_leaves_the_ally() {
    let (mut w, _, _) = wolf_bleeding();
    let out = w.apply(&Action::Heal {
        what: None,
        ally: None,
    });
    assert!(!out.took_turn);
    assert_eq!(last_message(&w), "There is nothing to treat.");
}

#[test]
fn a_made_try_stops_an_allys_bleeding() {
    let (mut w, wolf, dir) = wolf_bleeding();
    rig_try(&mut w, 6 + 2 * 2, true);
    let out = w.apply(&parse_actions(&format!("heal:bleeding:{dir}")).expect("action")[0]);
    assert!(out.took_turn);
    assert!(!w.state.actors[&wolf].effects.has(status(&w, "bleeding")));
    assert!(messages(&w).iter().any(|m| m == "You bind the wound."));
}

#[test]
fn a_failed_try_leaves_an_allys_bleeding() {
    let (mut w, wolf, dir) = wolf_bleeding();
    rig_try(&mut w, 6 + 2 * 2, false);
    w.apply(&parse_actions(&format!("heal:bleeding:{dir}")).expect("action")[0]);
    assert!(w.state.actors[&wolf].effects.has(status(&w, "bleeding")));
}

#[test]
fn an_ally_two_cells_off_is_not_tended() {
    let (mut w, wolf, _) = wolf_bleeding();
    let me = w.state.player().pos;
    let far = Pos::new(me.x + 2, me.y);
    w.state.actors.get_mut(&wolf).expect("the wolf").pos = far;
    for action in parse_actions("order:stay wait").expect("actions") {
        w.apply(&action);
    }
    assert_eq!(w.state.actors[&wolf].pos, far, "it holds there");
    assert!(ally_beside(&w).is_none());
    assert!(w.perception().own_ailments().is_empty());
    assert_eq!(heal_in_menu(&w), Some(Some(Unavailable::NothingToTreat)));
    let out = w.apply(&parse_actions("heal:bleeding:E").expect("action")[0]);
    assert!(!out.took_turn && out.elapsed.is_zero());
    assert_eq!(last_message(&w), "You have no ally there.");
}

#[test]
fn an_allys_disease_is_named_as_theirs() {
    let mut w = world("sage");
    train(&mut w, 100);
    w.apply(&parse_actions("ally:wolf").expect("action")[0]);
    let (wolf, dir) = ally_beside(&w).expect("the wolf beside the player");
    let fever = w.content().disease_id("filth_fever").expect("filth fever");
    assert!(w.infect(wolf, fever, None));
    let infection = (w.state.actors.get_mut(&wolf).expect("wolf").rare_held_mut())
        .and_then(|r| r.diseases.get_mut(fever))
        .expect("caught");
    infection.shown = true;
    let text = format!("heal:filth_fever:{dir}");
    assert!(w.apply(&parse_actions(&text).expect("action")[0]).took_turn);
    let said = last_message(&w);
    assert!(
        said == "You ease your wolf's sickness somewhat."
            || said == "You can do no more for your wolf's sickness.",
        "{said}"
    );
}
