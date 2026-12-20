//! Vitals (the trait `no-vitals`, `ambush.rs`): against what has none the critical and the
//! sneak multipliers are each one less, never below ×1 (a threat still confirmed), but it is
//! sneak-attacked like anyone; without the surprise rules everything has them.

use crate::action::{AttackKind, Event};
use crate::combat::Strike;
use crate::content::{ContentFiles, Trait};
use crate::skills::Trained;
use crate::world::*;

/// A creature that says it has no vitals (the trait `no-vitals`), of no kind that implies it.
const STONE: &str = r##"
[[creature]]
id = "vt_stone"
name = "stone man"
glyph = "o"
fg = "#808080"
weight = 60000
faction = "vermin"
speed = 100
base_hp = 1000
traits = ["no-vitals"]
"##;

/// A lit hall: the player, then a goblin, a skeleton, a ghost, a draugr, a mud golem, and a
/// stone man in a row, each a cell apart, nobody acting.
const HALL: &str = "\
################
#@.g.s.G.d.m.o.#
#..............#
################
";

/// The built-in content with [`HALL`], with the surprise rules or (`rules` false) without.
pub(super) fn world(rules: bool) -> World {
    let mut files = ContentFiles::builtin();
    if !rules {
        files.remove("data/surprise.toml");
    }
    files.insert("data/creatures/zz_vt_test.toml", STONE);
    files.insert(
        "levels/test_vitals.toml",
        &format!(
            "name = \"Test\"\nambient = [255, 255, 255, 0]\nmap = '''\n{HALL}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"g\" = {{ terrain = \"floor\", creature = \"goblin\" }}\n\
             \"s\" = {{ terrain = \"floor\", creature = \"skeleton\" }}\n\
             \"G\" = {{ terrain = \"floor\", creature = \"ghost\" }}\n\
             \"d\" = {{ terrain = \"floor\", creature = \"draugr\" }}\n\
             \"m\" = {{ terrain = \"floor\", creature = \"mud_golem\" }}\n\
             \"o\" = {{ terrain = \"floor\", creature = \"vt_stone\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_vitals.toml",
        "name = \"T\"\nstart_level = \"test_vitals\"\nhp = 1000\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_vitals", None).expect("world");
    crate::test_support::noticed(&mut w);
    let player = w.state.player;
    for actor in w.state.actors.values_mut() {
        if actor.id != player {
            actor.energy = -1_000_000_000;
            actor.hp = 10_000;
        }
    }
    w
}

/// The creature of type `id`.
pub(super) fn one(w: &World, id: &str) -> ActorId {
    let creature = w.content.creature_id(id).expect("a creature type");
    (w.state.actors.values())
        .find(|a| a.kind == ActorKind::Creature && a.creature == creature)
        .expect("one in the hall")
        .id
}

/// Puts `id` to sleep: it has seen no one.
pub(super) fn lull(w: &mut World, id: ActorId) {
    let content = w.content.clone();
    let asleep = w.content.sleep_status().expect("asleep");
    let def = w.content.status(asleep).clone();
    let actor = w.state.actors.get_mut(&id).expect("actor");
    actor.edit(&content).effects.add(asleep, &def, 1, None);
}

/// The player trained in `skill` to `value`.
pub(in crate::world) fn train(w: &mut World, skill: &str, value: u16) {
    let id = w.content().skill_id(skill).expect("skill");
    let mut edit = w.edit_player();
    let skills = &mut edit.skills;
    let mut all: Vec<(crate::skills::SkillId, Trained)> =
        skills.iter().filter(|(s, _)| *s != id).collect();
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

/// The player's blow at `target` with a ×`crit` critical, as sure to hit as it can be and a
/// critical whenever it hits (`sure`) or threatening on every hit (not `sure`): how it struck.
fn blow(w: &mut World, target: ActorId, sure: bool, crit: u8) -> Strike {
    let player = w.state.player;
    let mut profile = w.state.player().melee(w.content());
    profile.to_hit += 40;
    profile.sure_critical = sure;
    profile.threat = 2;
    profile.crit = crit;
    let mut events = Vec::new();
    w.attack_with(
        player,
        target,
        AttackKind::Melee,
        Some(profile),
        &mut events,
    );
    w.state.actors.get_mut(&target).expect("still there").hp = 10_000;
    (events.iter())
        .find_map(|e| match e {
            Event::Attacked { strike, .. } => *strike,
            _ => None,
        })
        .expect("rolled")
}

#[test]
fn what_has_no_vitals_by_rule_and_by_data() {
    let w = world(true);
    let content = w.content();
    for (id, vitals) in [
        ("goblin", true),
        ("draugr", true),
        ("skeleton", false),
        ("ghost", false),
        ("mud_golem", false),
        ("vt_stone", false),
        ("air_elemental", false),
    ] {
        let creature = content.creature_id(id).expect(id);
        assert_eq!(!content.kind_has(creature, Trait::NoVitals), vitals, "{id}");
    }
    // Animated objects have none.
    let animated = (content.creature_defs().iter())
        .find(|c| c.animated.is_some())
        .and_then(|c| content.creature_id(&c.id))
        .expect("an animated object");
    assert!(content.kind_has(animated, Trait::NoVitals));
    // The sides the blows strike say so: one less.
    for (id, less) in [("goblin", 0), ("skeleton", 1), ("draugr", 0)] {
        assert_eq!(w.target_of(one(&w, id)).vitals_less, less, "{id}");
    }
    // Without the surprise rules everything has vitals.
    let plain = world(false);
    for id in ["skeleton", "ghost", "mud_golem", "vt_stone"] {
        assert_eq!(plain.target_of(one(&plain, id)).vitals_less, 0, "{id}");
    }
}

#[test]
fn a_critical_on_a_thing_without_vitals_is_one_less() {
    // A ×2 critical comes to ×1 on the skeleton: a plain hit; a ×3 one to ×2, still a critical;
    // the goblin has vitals. Sure criticals and confirmed ones alike (the roll and its
    // confirmation both 12).
    let w = world(true);
    let (goblin, skeleton) = (one(&w, "goblin"), one(&w, "skeleton"));
    let struck = |target: ActorId, sure: bool, crit: u8| {
        let mut w = w.clone();
        let label = format!(
            "fight/strike/{}/{}",
            w.state.actors.key(w.state.player),
            w.state.actors.key(target)
        );
        crate::test_support::rig(&mut w, &label, |r| {
            crate::combat::roll_natural(r) == 12 && crate::combat::roll_natural(r) == 12
        });
        blow(&mut w, target, sure, crit)
    };
    for sure in [true, false] {
        assert_eq!(
            struck(skeleton, sure, 2),
            Strike::Hit { critical: false },
            "a plain hit"
        );
        assert_eq!(
            struck(skeleton, sure, 3),
            Strike::Hit { critical: true },
            "×2 on bone"
        );
        assert_eq!(
            struck(goblin, sure, 2),
            Strike::Hit { critical: true },
            "vitals"
        );
    }
}

#[test]
fn a_thing_without_vitals_is_sneak_attacked_like_anyone() {
    // It is a sneak attack all the same: its multiplier is one less (`combat.rs`).
    let mut w = world(true);
    let player = w.state.player;
    for id in ["goblin", "skeleton", "ghost", "draugr", "mud_golem"] {
        let them = one(&w, id);
        lull(&mut w, them);
        assert!(w.sneaking(player, them, false), "{id}");
    }
}
