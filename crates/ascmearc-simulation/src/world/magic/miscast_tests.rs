//! Miscasts (`miscast.rs`): every cast with one's own mana
//! makes a Spellcraft check after it has gone off in full; the 1 and 1 always fails; a failure
//! rolls on the one ordered table, and each entry does what it says. The check and the total of
//! the miscasts design: the spell's value eases the check, the miss carries the total, and the
//! protected half cannot kill.

use super::miscast::{entry_for, miscast_total};
use crate::action::ReadTarget;
use crate::content::{ContentFiles, Miscast, MishapEffect, ZoneKind};
use crate::test_support::{
    CONTENT as BUILTIN, builtin, every_spell_at, kobold_at, last, refused_files, replays_and_saves,
    run, said, said_in_order, scene, showcase_caster, status, times_said_part, train,
};
use crate::world::*;

/// The text of the built-in file at `path`, one of the miscasts'.
pub(super) fn builtin_text(path: &str) -> String {
    let files = ContentFiles::builtin();
    let text = files.table("miscasts").find(|(at, _)| *at == path);
    text.expect(path).1.to_string()
}

/// The built-in content with every spell at `difficulty` ([`every_spell_at`]: 1, no cast ever
/// fails; 78, every cast fails, by far), and, with `only`, the table cut to that one entry
/// covering every total.
pub(in crate::world) fn content(difficulty: u8, only: Option<&str>) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/miscast.toml",
        "stat = \"intelligence\"\narmour_percent = 10\nrank_ease = 1\ndie = \"2d12\"\n\
         per_margin = 5\nsafe_below = 75\nnear = 6\nbackfire = { from = 8, every = 3 }\n\
         backfire_full = { from = 8, every = 2 }\n",
    );
    every_spell_at(&mut files, difficulty);
    if let Some(only) = only {
        let builtin = builtin();
        for m in builtin.miscasts() {
            files.remove(&format!("data/miscasts/{}.toml", m.id));
        }
        let path = format!("data/miscasts/{only}.toml");
        let text = builtin_text(&path);
        let covers = |l: &&str| !l.starts_with("from = ") && !l.starts_with("to = ");
        let text: Vec<&str> = text.lines().filter(covers).collect();
        let text = (text.join("\n")).replace("[[miscast]]", "[[miscast]]\nfrom = 1");
        files.insert(&path, &text);
    }
    Arc::new(Content::load(&files).expect("the content loads"))
}

/// A wizard (Spark, level 1) with `content`, mana topped up, a kobold `dx` east.
pub(super) fn wizard(content: Arc<Content>) -> (World, ActorId) {
    let mut w = showcase_caster(content, "wizard");
    let spark = w.content.spell_id("spark").expect("spark");
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(10));
    let k = kobold_at(&mut w, (2, 0), 10_000);
    (w, k)
}

/// The player casts Spark at the kobold `k`, mana and hit points topped up first; the messages
/// it brought.
pub(super) fn spark(w: &mut World, k: ActorId) -> Vec<String> {
    w.player_mut().mana = 40;
    let max = w.state.player().max_hp();
    w.player_mut().hp = max;
    let here = w.player_pos();
    let kobold = w.state.actors.get_mut(&k).expect("the kobold");
    kobold.pos = Pos::new(here.x + 2, here.y);
    kobold.hp = 10_000;
    *w.perception = w.computed_perception();
    let before = said(w).len();
    let at = Pos::new(here.x + 2, here.y);
    w.apply(&Action::Cast("spark".into(), Some(at)));
    said(w)[before..].to_vec()
}

/// Whether `lines` hold a miscast's message.
fn miscast(lines: &[String]) -> bool {
    (BUILTIN.miscasts().iter()).any(|m| lines.contains(&m.message))
}

/// The built-in entry `id`.
pub(super) fn entry(id: &str) -> Miscast {
    let entry = BUILTIN.miscasts().iter().find(|m| m.id == id);
    entry.expect(id).clone()
}

/// An entry that does `effect`, in the protected half or not, told as the first built-in one.
pub(super) fn does(effect: MishapEffect, protected: bool) -> Miscast {
    Miscast {
        from: 1,
        to: protected.then_some(2),
        fizzle: false,
        effect,
        ..BUILTIN.miscasts()[0].clone()
    }
}

/// `entry` befalls `caster` (a creature casting at the player) after a cast of `spell`.
pub(super) fn befalls(w: &mut World, caster: ActorId, spell: &str, entry: &Miscast) -> Vec<Event> {
    let c = w.content.clone();
    let spell = c.spell_id(spell).expect(spell);
    let me = w.state.actors[&caster].clone();
    let cast = super::cast::Cast::echo(&me, &c, (spell, c.spell(spell)));
    let at = ReadTarget::Cell(w.player_pos());
    let mut events = Vec::new();
    w.miscast(caster, &cast, at, entry, &mut events);
    events
}

#[test]
fn a_miscasts_total_is_its_die_and_margin_less_its_ward_and_at_least_1() {
    for (rolled, margin, ward, total) in [(2, 0, 0, 2), (13, 50, 20, 43), (13, 0, 10_000, 1)] {
        assert_eq!(miscast_total(rolled, margin, ward), total);
    }
}

/// The table's bargain with its rules: a near miss lands low, and one of 10 still in the
/// protected half, whatever the die.
#[test]
fn a_miss_of_ten_or_less_is_protected() {
    let c = builtin();
    let rules = c.miscast_rules();
    for by in [0, 10] {
        let worst = miscast_total(rules.die.max(), rules.per_margin * by, 0);
        let hit = entry_for(c.miscasts(), worst).expect("an entry");
        assert!(rules.protects(hit), "a miss of {by}");
    }
}

#[test]
fn each_rank_above_the_first_eases_the_check() {
    let content = builtin();
    let mut w = showcase_caster(content.clone(), "wizard");
    let spark = content.spell_id("spark").expect("spark");
    let def = content.spell(spark);
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(10));
    let first = w.state.player().cast_difficulty(&content, (spark, def));
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(50));
    let fifth = w.state.player().cast_difficulty(&content, (spark, def));
    assert_eq!(first - fifth, 4, "four tens above 10, four easier");
    // A creature without the spell casts it as one at value 10.
    let k = kobold_at(&mut w, (2, 0), 10);
    let kobold = &w.state.actors[&k];
    assert_eq!(kobold.cast_difficulty(&content, (spark, def)), first);
}

#[test]
fn a_spell_of_difficulty_30_is_cast_against_30() {
    let content = builtin();
    let mut w = showcase_caster(content.clone(), "wizard");
    let spark = content.spell_id("spark").expect("spark");
    let mut def = content.spell(spark).clone();
    def.difficulty = 30;
    w.player_mut()
        .spells
        .insert(spark, crate::skills::Trained::at(10));
    let me = w.state.player();
    assert_eq!(me.cast_difficulty(&content, (spark, &def)), 30);
}

/// No sure ends: a check made on a 1 and 1 never fails.
#[test]
fn a_master_far_above_the_difficulty_never_miscasts() {
    let (mut w, k) = wizard(content(1, None));
    crate::test_support::rig(&mut w, "miscast/check/player", |rng| {
        crate::combat::roll_natural(rng) == crate::combat::FUMBLE
    });
    let lines = spark(&mut w, k);
    assert!(!miscast(&lines), "{lines:?}");
}

#[test]
fn every_entry_is_reached_by_its_totals() {
    let c = builtin();
    let table = c.miscasts();
    for m in table {
        assert_eq!(entry_for(table, m.from).map(|e| &e.id), Some(&m.id));
        if let Some(to) = m.to {
            assert_eq!(entry_for(table, to).map(|e| &e.id), Some(&m.id));
        }
    }
}

/// Harm of at least 20 to a caster with `hp` hit points and the bargain that doubles it.
fn harmed(hp: i32, protected: bool) -> World {
    let (mut w, _) = wizard(builtin());
    run(&mut w, "gift:glass_saint");
    w.player_mut().hp = hp;
    let dice = "20d6".parse().expect("dice");
    let harm = does(MishapEffect::Harm { dice, damage: None }, protected);
    let player = w.state.player;
    befalls(&mut w, player, "spark", &harm);
    w
}

#[test]
fn a_protected_harm_leaves_one_hit_point() {
    for hp in [1, 5] {
        let w = harmed(hp, true);
        assert_eq!(w.state.player().hp, 1, "from {hp}");
        assert!(w.state.death.is_none());
    }
}

/// Said though its event was dropped with the rest.
#[test]
fn an_unprotected_harm_can_kill() {
    let mut w = harmed(5, false);
    assert!(w.state.death.is_some());
    w.perceive(&mut Vec::new());
    assert_eq!(crate::test_support::last(&w), "You die...");
}

/// A miscast file whose one entry, of the protected half, does `effect`.
fn protected_file(effect: &str) -> String {
    format!(
        "[[miscast]]\nid = \"glimmer\"\nfrom = 1\nto = 2\nmessage = \"x\"\n\
         seen = \"{{who:The}}\"\neffect = {{ {effect} }}\n"
    )
}

/// What could kill, last, or not be won back; and what each effect must say.
#[test]
fn a_miscast_that_does_what_it_may_not_is_refused() {
    let drain = "kind = \"drain\", stat = \"random\", points = 1, difficulty = 16";
    let rows = [
        ("kind = \"backfire\"", "it does `backfire`"),
        (drain, "it does `drain`"),
        (
            "kind = \"summon\", creature = \"kobold\"",
            "it does `summon`",
        ),
        ("kind = \"portal\", gate = \"rift\"", "it does `portal`"),
        ("kind = \"forget\", spells = 1", "it does `forget`"),
        ("kind = \"forget\", all = true", "it does `forget`"),
        (
            "kind = \"zone\", zone = \"fire\", radius = 1, turns = 5",
            "it lays a fire zone",
        ),
        (
            "kind = \"status\", status = \"bleeding\"",
            "`bleeding` ticks",
        ),
        (
            "kind = \"forget\", spells = 0",
            "needs `spells`, at least 1, or",
        ),
        (
            "kind = \"forget\", all = false",
            "needs `spells`, at least 1, or",
        ),
        (
            "kind = \"forget\", spells = 1, all = true",
            "needs `spells`, at least 1, or",
        ),
        (
            "kind = \"value_loss\", points = 0",
            "needs `points`, at least 1",
        ),
        ("kind = \"value_loss\"", "needs `points`, at least 1"),
        (
            "kind = \"stat_damage\", stat = \"random\", points = 0",
            "needs `points`, at least 1",
        ),
        (
            "kind = \"stat_damage\", stat = \"random\"",
            "needs `points`, at least 1",
        ),
        (
            "kind = \"stat_damage\", points = 1, times = 2",
            "has no `times`",
        ),
    ];
    let path = "data/miscasts/glimmer.toml";
    refused_files(&rows.map(|(effect, why)| (path, protected_file(effect), why)));
}

#[test]
fn a_protected_miscast_may_do_what_passes() {
    for effect in [
        "kind = \"zone\", zone = \"smoke\", radius = 1, turns = 5",
        "kind = \"noise\", loudness = 30",
        "kind = \"status\", status = \"staggered\"",
        "kind = \"harm\", dice = \"3d6\"",
        "kind = \"value_loss\", points = 20",
        "kind = \"stat_damage\", stat = \"random\", points = 2",
        "kind = \"stat_damage\", stat = \"strength\", points = 1",
    ] {
        let file = scene("").file("data/miscasts/glimmer.toml", &protected_file(effect));
        assert!(file.load().is_ok(), "{effect}");
    }
}

#[test]
fn a_failed_study_loses_no_value_and_damages_no_stat() {
    let path = "data/mishaps/zz.toml";
    let rows = [
        ("value_loss", "points = 10"),
        ("stat_damage", "stat = \"random\", points = 1"),
    ];
    refused_files(&rows.map(|(kind, fields)| {
        let text = format!(
            "[[mishap]]\nid = \"zz\"\nband = \"bad\"\nweight = 1\nmessage = \"x\"\n\
             effect = {{ kind = \"{kind}\", {fields} }}\n"
        );
        (path, text, "effect is a miscast's only")
    }));
}

#[test]
fn a_miscasts_noise_is_heard() {
    let (mut w, k) = wizard(builtin());
    // Sharp of ear: it hears the thunder on any roll.
    train(&mut w, k, "listen", Some(200));
    w.state
        .actors
        .get_mut(&k)
        .expect("the kobold")
        .heard
        .clear();
    let player = w.state.player;
    befalls(
        &mut w,
        player,
        "spark",
        &does(MishapEffect::Noise { loudness: 100 }, true),
    );
    assert!(!w.state.actors[&k].heard.is_empty());
}

#[test]
fn a_miscasts_zone_is_laid_around_the_caster() {
    let (mut w, _) = wizard(builtin());
    let fog = MishapEffect::Zone {
        kind: ZoneKind::Smoke,
        radius: 1,
        turns: 5,
    };
    let player = w.state.player;
    befalls(&mut w, player, "spark", &does(fog, true));
    let zones = &w.state.current().zones;
    assert_eq!((zones.len(), zones[0].kind()), (1, ZoneKind::Smoke));
    assert!(zones[0].cells().any(|p| p == w.player_pos()));
}

/// A wizard with the kobold alone near, and where each stands.
fn alone_with_the_kobold() -> (World, ActorId, [Pos; 2]) {
    let (mut w, k) = wizard(builtin());
    let player = w.state.player;
    w.state.actors.retain(|&id, _| id == player || id == k);
    let stand = [w.player_pos(), w.state.actors[&k].pos];
    (w, k, stand)
}

#[test]
fn a_creatures_swap_never_takes_the_player() {
    let (mut w, k, stand) = alone_with_the_kobold();
    befalls(&mut w, k, "spark", &does(MishapEffect::Swap, true));
    assert_eq!([w.player_pos(), w.state.actors[&k].pos], stand);
}

/// Every cast fails by far, and the table is one harm.
#[test]
fn the_spell_goes_off_in_full_before_the_rider() {
    let (mut w, k) = wizard(content(78, Some("sparks")));
    spark(&mut w, k);
    said_in_order(&w, "kobold", "Sparks leap from your fingers");
    assert!(w.state.actors[&k].hp < 10_000, "the spark struck in full");
    let max = w.state.player().max_hp();
    assert!(w.state.player().hp < max, "and then the sparks bit");
}

#[test]
fn a_deadly_miscast_can_kill_and_is_put_down_to_it() {
    // At 1 hit point: the first seed under which unravelling kills.
    let (mut w, k) = wizard(content(78, Some("unravelling")));
    w.player_mut().hp = 1;
    w.player_mut().mana = 40;
    let at = w.state.actors[&k].pos;
    let cast = move |w: &mut World| {
        w.apply(&Action::Cast("spark".into(), Some(at)));
    };
    crate::test_support::rig_trial(&mut w, cast, |w, ()| w.state.death.is_some());
    cast(&mut w);
    let death = w.state.death.as_ref().expect("the raw magic killed them");
    let spark = w.content.spell_id("spark").expect("spark");
    assert_eq!(death.cause, Some(Cause::Miscast(spark)));
}

#[test]
fn a_miscast_deaths_epitaph_names_the_spell() {
    let content = builtin();
    let spark = content.spell_id("spark").expect("spark");
    assert_eq!(
        crate::test_support::epitaph(&content, Cause::Miscast(spark)),
        "Killed by their own miscast spark"
    );
}

#[test]
fn the_echo_casts_again_free_with_no_check_of_its_own() {
    let (mut w, k) = wizard(content(78, Some("echo")));
    spark(&mut w, k);
    assert!(w.state.actors[&k].hp < 10_000);
    assert_eq!(times_said_part(&w, "sounds twice"), 1);
}

#[test]
fn the_echo_aims_as_the_spell_did() {
    let (w, _) = wizard(BUILTIN.clone());
    let (c, me) = (&BUILTIN, w.state.player());
    let spark = c.spell_id("spark").expect("spark");
    let echo = super::cast::Cast::echo(me, c, (spark, c.spell(spark)));
    let own = me.spell_skills(c, c.spell(spark));
    assert_eq!(echo.own_skills(), Some(own), "not as an item, by Dexterity");
}

/// A creature's too: at the cell, whoever has left it.
#[test]
fn a_creatures_echo_falls_where_the_spell_was_aimed() {
    let (mut w, k, [here, there]) = alone_with_the_kobold();
    let hp = w.state.player().hp;
    let c = w.content.clone();
    let spark = c.spell_id("spark").expect("spark");
    let cast = super::cast::Cast::echo(&w.state.actors[&k], &c, (spark, c.spell(spark)));
    let past = Pos::new(2 * there.x - here.x, 2 * there.y - here.y);
    let mut events = Vec::new();
    let echo = does(MishapEffect::Twice, true);
    w.miscast(k, &cast, ReadTarget::Cell(past), &echo, &mut events);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Spell { origin, .. } if *origin == there))
    );
    assert_eq!(w.state.player().hp, hp, "the player stands elsewhere");
}

#[test]
fn the_refund_gives_the_spent_mana_back() {
    let (mut w, k) = wizard(content(78, Some("refund")));
    let lines = spark(&mut w, k);
    assert!(miscast(&lines));
    assert_eq!(w.state.player().mana, 40, "the spent mana flows back");
}

#[test]
fn a_swap_trades_places_with_someone_near() {
    let (mut w, k, [here, there]) = alone_with_the_kobold();
    let player = w.state.player;
    befalls(&mut w, player, "spark", &does(MishapEffect::Swap, true));
    assert_eq!([w.player_pos(), w.state.actors[&k].pos], [there, here]);
}

/// Among the caster and the kobold, the draw rigged to the kobold.
#[test]
fn a_boon_reaches_the_one_near_its_draw_names() {
    let (mut w, k, _) = alone_with_the_kobold();
    let (blessed, player) = (status(&w, "blessed"), w.state.player);
    let boon = MishapEffect::Boon {
        status: blessed,
        severity: 1,
    };
    crate::test_support::rig(&mut w, "miscast/boon/player", |rng| rng.below(2) == 1);
    befalls(&mut w, player, "spark", &does(boon, true));
    let has = |id| w.state.actors[&id].effects.has(blessed);
    assert_eq!((has(k), has(player)), (true, false));
}

#[test]
fn a_creature_miscasts_too_and_is_told_when_seen() {
    let (mut w, k) = wizard(builtin());
    *w.perception = w.computed_perception();
    befalls(&mut w, k, "spark", &entry("wobble"));
    assert!(w.state.actors[&k].effects.has(status(&w, "staggered")));
    assert_eq!(last(&w), "The kobold reels.");
}

#[test]
fn a_seen_line_names_the_caster_in_lower_case_inside_it() {
    let (mut w, k) = wizard(builtin());
    *w.perception = w.computed_perception();
    befalls(&mut w, k, "spark", &entry("sparks"));
    assert_eq!(last(&w), "Sparks bite the kobold's fingers.");
}

#[test]
fn miscasts_replay_and_save() {
    // The buffs hall's caster knows every buff and hex but is no master of Spellcraft.
    let w = World::new(builtin(), "glow", None).expect("world");
    let actions = "use:haste use:fire_cloak use:renewal use:haste use:fire_cloak use:renewal";
    let (w, _) = replays_and_saves(w, actions);
    assert!(miscast(&said(&w)), "{:?}", said(&w));
}
