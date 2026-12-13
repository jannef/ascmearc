//! Knowledge (Knowledge; #667): know your enemy. It adds to the player's
//! check against a creature's drain, disease, or hold only above the creature's level, a little
//! and capped; it earns marks from discovery experience and from every such check; creatures
//! get nothing of it.

use crate::content::{Affliction, Drain};
use crate::skills::SkillId;
use crate::stats::{PerStat, Stat, Stats};
use crate::test_support::CONTENT as BUILTIN;
use crate::test_support::draws;
use crate::test_support::plain_marks;
use crate::world::*;

fn knowledge() -> SkillId {
    BUILTIN.skill_id("knowledge").expect("knowledge")
}

/// The showcase with average stats and nothing trained, and a creature on its level.
fn world(seed: u64) -> (World, ActorId) {
    let mut w = World::new(BUILTIN.clone(), "showcase", Some(seed)).expect("world");
    let content = w.content.clone();
    let player = w.player_id();
    let me = w.player_mut();
    me.edit(&content).stats = Stats::new(PerStat::splat(10), PerStat::splat(10));
    me.edit(&content).skills = Default::default();
    let creature = (w.state.actors.keys().copied())
        .find(|&id| id != player)
        .expect("a creature on the showcase's level");
    (w, creature)
}

/// The level of actor `id`'s type.
fn level(w: &World, id: ActorId) -> u16 {
    u16::from(BUILTIN.creature(w.state.actors[&id].creature).level)
}

/// The pale drinker's drain (a Willpower check).
fn drain() -> Drain {
    let creature = BUILTIN.creature_id("pale_drinker").expect("pale drinker");
    let attack = BUILTIN.creature(creature).attack.as_ref().expect("attack");
    (attack.on_hit.iter())
        .find_map(|o| match o.what {
            Affliction::Drain(d) => Some(d),
            _ => None,
        })
        .expect("a drain")
}

#[test]
fn knowledge_adds_only_above_the_creatures_level_a_little() {
    let content = crate::test_support::builtin();
    let (mut w, creature) = world(1);
    let at = level(&w, creature);
    let bonus = |w: &World, margin: Option<i32>| {
        let mut me = w.state.player().clone();
        if let Some(margin) = margin {
            me.edit(&content)
                .skills
                .add(knowledge(), i32::from(at) + margin);
        }
        super::knowledge::resist_bonus(&BUILTIN, &me, at)
    };
    assert_eq!(bonus(&w, None), 0, "untrained gives nothing");
    for (margin, expected) in [
        (-5, 0),
        (0, 0),
        (2, 0),
        (3, 1),
        (4, 1),
        (5, 2),
        (40, 6),
        (300, 6),
    ] {
        assert_eq!(bonus(&w, Some(margin)), expected, "{margin} above");
    }
    // A rank of 0 stands above no creature of level 1 or more.
    w.edit_player().skills.add(knowledge(), 0);
    assert!(at >= 1);
    assert_eq!(
        super::knowledge::resist_bonus(&BUILTIN, w.state.player(), at),
        0
    );
}

/// The showcase with the player's Knowledge 40 above its creature's level, the next drain check
/// (`drain/resist/player`) rigged to be made at the edge of the modifier with Knowledge's bonus
/// against that creature: the world, the creature, and the drain.
fn drain_at_the_edge() -> (World, ActorId, Drain) {
    let drain = drain();
    let (mut w, creature) = world(1);
    let at = level(&w, creature);
    w.edit_player().skills.add(knowledge(), i32::from(at) + 40);
    let bonus = super::knowledge::resist_bonus(&BUILTIN, w.state.player(), at);
    assert!(bonus > 0, "Knowledge adds above the level");
    // What the rules add besides: the check's own modifier (its stat's, its talents') and a
    // drain's (`World::drain`).
    let me = w.state.player();
    let base =
        me.check_modifier(&BUILTIN, drain.check) + me.talent_mods(&BUILTIN).vigour.drain_checks;
    let label = "drain/resist/player";
    crate::test_support::rig_check(&mut w, label, base + bonus, drain.difficulty, true);
    (w, creature, drain)
}

/// Whether the player kept their Strength through the drain, by `by`.
fn kept_through(w: &mut World, drain: Drain, by: Option<ActorId>) -> bool {
    let player = w.player_id();
    w.drain(player, drain, by, &mut Vec::new());
    w.state.player().stats.score(Stat::Strength) == 10
}

#[test]
fn knowledge_resists_a_creatures_drain_on_a_roll_short_by_its_bonus() {
    let (mut w, creature, drain) = drain_at_the_edge();
    assert!(kept_through(&mut w, drain, Some(creature)));
}

#[test]
fn against_no_creature_the_same_roll_is_drained() {
    // A scroll's backlash: no creature, no Knowledge.
    let (mut w, _, drain) = drain_at_the_edge();
    assert!(!kept_through(&mut w, drain, None));
}

#[test]
fn resisting_a_creatures_drain_is_the_checks_one_draw() {
    let (mut w, creature, drain) = drain_at_the_edge();
    let before = draws(&w);
    kept_through(&mut w, drain, Some(creature));
    assert_eq!(draws(&w), before + 1);
}

#[test]
fn an_untrained_player_resisting_gets_nothing_and_draws_no_mark() {
    let (mut w, creature) = world(1);
    let player = w.player_id();
    let training = w.state.training.clone();
    assert_eq!(w.resisting(player, Some(creature)), 0);
    assert_eq!(w.state.training, training);
}

/// [`world`] with the player's Knowledge at 200.
fn knowing() -> (World, ActorId) {
    let (mut w, creature) = world(1);
    w.edit_player().skills.add(knowledge(), 200);
    (w, creature)
}

#[test]
fn a_creature_resisting_gets_nothing_of_the_players_knowledge_and_draws_nothing() {
    let (mut w, creature) = knowing();
    let player = w.player_id();
    let training = w.state.training.clone();
    assert_eq!(w.resisting(creature, Some(player)), 0);
    assert_eq!(w.state.training, training);
}

#[test]
fn a_check_no_creature_asked_for_gets_nothing_and_draws_nothing() {
    let (mut w, _) = knowing();
    let player = w.player_id();
    let training = w.state.training.clone();
    assert_eq!(w.resisting(player, None), 0);
    assert_eq!(w.state.training, training);
}

#[test]
fn resisting_a_creature_gives_the_bonus_above_its_level() {
    let (mut w, creature) = knowing();
    let player = w.player_id();
    let bonus = super::knowledge::resist_bonus(&BUILTIN, w.state.player(), level(&w, creature));
    assert!(bonus > 0);
    assert_eq!(w.resisting(player, Some(creature)), bonus);
}

#[test]
fn resisting_never_draws_from_the_gameplay_stream() {
    let (mut w, creature) = knowing();
    let player = w.player_id();
    let rng = draws(&w);
    w.resisting(player, Some(creature));
    assert_eq!(draws(&w), rng);
}

/// The Knowledge marks after the player resists the showcase's creature once, the training
/// stream rigged so that every chance drawn there is `each`'s.
fn resisting_marks(each: fn(u32) -> bool) -> u8 {
    let (mut w, creature) = knowing();
    plain_marks(&mut w);
    let player = w.player_id();
    crate::test_support::rig_training(
        &mut w,
        |w| {
            w.resisting(player, Some(creature));
        },
        each,
    );
    w.resisting(player, Some(creature));
    (w.state.player().skills.get(knowledge()).expect("trained")).marks
}

#[test]
fn resisting_marks_knowledge_on_a_training_draw_that_comes_up() {
    assert_eq!(resisting_marks(|d| d == 0), 1);
}

#[test]
fn resisting_marks_no_knowledge_on_a_training_draw_that_fails() {
    assert_eq!(resisting_marks(|d| d == 99), 0);
}

#[test]
fn discovery_experience_marks_knowledge() {
    let (mut w, creature) = world(1);
    plain_marks(&mut w);
    w.edit_player().skills.add(knowledge(), 10);
    let kind = w.state.actors[&creature].creature;
    let marks = |w: &World| {
        w.state
            .player()
            .skills
            .get(knowledge())
            .expect("trained")
            .marks
    };
    w.earn_kill(kind);
    assert_eq!(marks(&w), 1, "a first kill of a kind");
    w.earn_kill(kind);
    assert_eq!(marks(&w), 1, "the second pays no discovery");
}

/// A room of a skeleton (level 3; immune to poison, resistant to piercing, vulnerable to
/// bludgeoning), a kobold (no resistance), and the player, with no Knowledge.
fn lore_room() -> (World, Pos, Pos) {
    let mut files = crate::content::ContentFiles::builtin();
    files.insert(
        "levels/know_room.toml",
        "name = \"Room\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
         #####\n#s.k#\n#@..#\n#####\n'''\n[legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
         \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
         \"s\" = { terrain = \"floor\", creature = \"skeleton\" }\n\
         \"k\" = { terrain = \"floor\", creature = \"kobold\" }\n",
    );
    files.insert(
        "scenarios/know_room.toml",
        "name = \"R\"\nstart_level = \"know_room\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("content"));
    let mut w = World::new(content, "know_room", None).expect("world");
    w.edit_player().skills = Default::default();
    (w, Pos::new(1, 1), Pos::new(3, 1))
}

/// What the player's view says of whoever is seen at `at`, in the words' ids.
fn known_at(w: &World, at: Pos) -> Vec<(String, String)> {
    let view = w.perception();
    let actor = view.actor_at(at).expect("seen");
    (view.known_resistances(actor).into_iter())
        .map(|(kind, word)| {
            let content = w.content();
            (
                content.damage_type(kind).id.clone(),
                content.english_word(word.word(), "bare"),
            )
        })
        .collect()
}

fn train_knowledge(w: &mut World, value: i32) {
    let id = w.content().skill_id("knowledge").expect("knowledge");
    w.edit_player().skills.add(id, value);
}

fn resist_bonus_against(w: &World, at: Pos) -> i32 {
    let view = w.perception();
    let creature = view.actor_at(at).expect("seen").creature;
    let level = u16::from(w.content().creature(creature).level);
    super::knowledge::resist_bonus(w.content(), w.state.player(), level)
}

#[test]
fn knowledge_above_a_creatures_level_tells_what_it_resists_and_at_it_nothing() {
    let (mut w, skeleton, _) = lore_room();
    assert!(known_at(&w, skeleton).is_empty(), "untrained");
    train_knowledge(&mut w, 3);
    assert!(known_at(&w, skeleton).is_empty(), "at its level");
    // One above is enough, though the check's curve gives nothing yet.
    train_knowledge(&mut w, 1);
    assert_eq!(resist_bonus_against(&w, skeleton), 0);
    let known = known_at(&w, skeleton);
    let told: Vec<(&str, &str)> = (known.iter())
        .map(|(kind, word)| (kind.as_str(), word.as_str()))
        .collect();
    assert!(told.contains(&("piercing", "resistant")), "{told:?}");
    assert!(told.contains(&("bludgeoning", "vulnerable")), "{told:?}");
    assert!(told.contains(&("poison", "immune")), "{told:?}");
    assert!(told.contains(&("necrotic", "immune")), "{told:?}");
    assert_eq!(told.len(), 4, "{told:?}");
}

#[test]
fn knowledge_tells_nothing_of_a_creature_with_no_resistance_nor_of_the_player() {
    let (mut w, _, kobold) = lore_room();
    train_knowledge(&mut w, 200);
    assert!(known_at(&w, kobold).is_empty());
    assert!(known_at(&w, w.player_pos()).is_empty(), "the stats' say");
}

#[test]
fn knowledge_tells_the_kind_never_what_this_one_has_on_it() {
    let (mut w, skeleton, _) = lore_room();
    train_knowledge(&mut w, 200);
    let before = known_at(&w, skeleton);
    let id = w.perception().actor_at(skeleton).expect("seen").id;
    let warmed = w.content().status_id("warmed").expect("warmed");
    w.afflict(id, warmed, 1, None, &mut Vec::new());
    let fire = w.content().damage_type_id("fire").expect("fire");
    assert_eq!(
        w.resistances_of(id).get(Some(fire)),
        50,
        "it does resist now"
    );
    assert_eq!(known_at(&w, skeleton), before);
}

#[test]
fn knowing_is_not_practising_and_reading_it_changes_no_state() {
    let (mut w, skeleton, _) = lore_room();
    train_knowledge(&mut w, 200);
    let hash = w.state_hash();
    assert!(!known_at(&w, skeleton).is_empty());
    assert_eq!(w.state_hash(), hash);
}
