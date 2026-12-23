//! The caster fixtures many of the world's tests share, named from `crate::test_support`: a
//! caster ready to cast, someone to cast at, and content whose spells never miscast.

use super::*;
use crate::action::Event;
use crate::character::CharacterSpec;
use crate::combat::Strike;
use crate::content::SpellId;
use crate::skills::Trained;
use crate::stats::{PerStat, Stats};
use crate::test_support::{Noticed, Scene, born_under, profess, scene, spawn_at};
use std::sync::LazyLock;

/// The built-in content without the miscast table (`data/miscasts/`): a failed Spellcraft check
/// befalls nothing, so a test of a cast's own draws and effects reads the cast alone (miscasts
/// are `miscast_tests.rs`').
pub(crate) fn no_miscasts() -> Arc<Content> {
    static CONTENT: LazyLock<Arc<Content>> =
        LazyLock::new(|| scene("").without_miscasts().content());
    CONTENT.clone()
}

/// A human of `class` in `content`'s showcase (seed 7), with their kit, born under no sign,
/// professing the Mynster, every score 14, and with mana to spare (40 of it).
pub(crate) fn showcase_caster(content: Arc<Content>, class: &str) -> World {
    let spec: CharacterSpec = format!("human,{class}").parse().expect("a character");
    // Creation picks that no test here reads (a human's three: Versatile adds one).
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "pious".into()]);
    showcase_caster_of(content, &spec)
}

/// [`showcase_caster`] as the character `spec`.
pub(crate) fn showcase_caster_of(content: Arc<Content>, spec: &CharacterSpec) -> World {
    let mut w =
        World::start_run(content, "showcase", Some(7), Some(spec), None, true).expect("world");
    born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    w.player_mut().hp = w.state.player().max_hp();
    w.edit_player().mana_base = 60;
    w.player_mut().mana = 40;
    // Everyone starts faithless; the priest's rite is held for a faith's side.
    profess(&mut w, "mynster");
    w
}

/// The shipped spell `name`.
pub(crate) fn spell_id(name: &str) -> SpellId {
    crate::test_support::CONTENT.spell_id(name).expect(name)
}

/// The player knows `spell` of their world's content, at 10.
pub(crate) fn learn(w: &mut World, spell: &str) {
    let id = w.content.spell_id(spell).expect(spell);
    w.player_mut().spells.insert(id, Trained::at(10));
}

/// Content without miscasts whose Arcane bolt (difficulty 14) does harm of damage type `kind` as
/// `body` says: its shape, resolution, dice, and tables.
pub(crate) fn bolt_of(kind: &str, body: &str) -> Scene {
    let text = format!(
        "[[spell]]\ncomponents = [\"verbal\", \"somatic\"]\nid = \"arcane_bolt\"\nname = \"Arcane bolt\"\n\
         description = \"x\"\ndifficulty = 14\nschool = \"evocation\"\nkind = \"damage\"\n\
         damage_type = \"{kind}\"\n{body}\n"
    );
    let content = scene("").without_miscasts();
    content.file("data/spells/arcane_bolt.toml", &text)
}

/// A kobold `(dx, dy)` from the player with `hp` hit points, they and everyone else aware of each
/// other ([`spawn_at`], [`Noticed::Each`]); its id.
pub(crate) fn kobold_at(w: &mut World, (dx, dy): (i32, i32), hp: i32) -> ActorId {
    let here = w.player_pos();
    let at = Pos::new(here.x + dx, here.y + dy);
    spawn_at(w, "kobold", at, hp, Noticed::Each)
}

/// A lit hall with a pond (x 5 to 7, y 2 to 4), the player at (2, 3), and a kobold walled up in a
/// closet; no cast miscasts.
pub(crate) fn pond_hall() -> Scene {
    scene(
        "
######################
#..................#K#
#....~~~...........###
#.@..~~~...........#
#....~~~...........#
#..................#
####################",
    )
    .legend('~', "terrain = \"water\"")
    .legend('K', "creature = \"kobold\"")
    .without_miscasts()
}

/// A run of `hall` on `seed`: a human wizard with their kit, born under no sign, every score 14,
/// knowing a spell of each damage type ([`learn`]).
pub(crate) fn wizard_in(hall: Scene, seed: u64) -> World {
    let spec: CharacterSpec = "human,wizard".parse().expect("a character");
    // Not Keen ears: a Griffin (some seeds' sign) holds it from birth.
    let spec = spec.with_talents(vec!["deep_lungs".into(), "lean".into(), "pious".into()]);
    let mut w = World::start_run(hall.content(), "scene", Some(seed), Some(&spec), None, true)
        .expect("world");
    born_under(&mut w, None);
    w.edit_player().stats = Stats::new(PerStat::splat(14), PerStat::splat(40));
    for spell in ["fireball", "frost", "scorching_ray", "ray_of_frost"]
        .into_iter()
        .chain(["magic_missile", "blight", "grave_breath"])
    {
        learn(&mut w, spell);
    }
    w
}

/// `target` stands at `at` again, whole and untouched by any status.
pub(crate) fn put_back(w: &mut World, target: ActorId, at: Pos) {
    let content = w.content.clone();
    let actor = w.state.actors.get_mut(&target).expect("there");
    actor.pos = at;
    actor.hp = 10_000;
    actor.edit(&content).effects = Default::default();
}

/// The player, whole and with mana, untrained so no rank grows the dice, casts `spell` at `at`:
/// what the cast did to `target`.
pub(crate) fn cast_untrained(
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

/// Sets every spell of `files` to `difficulty` (the miscast tests: 1, a cast that never fails;
/// 78, one that always fails, by far), each at its built-in cost (its `mana` given outright, as
/// the difficulty would move it), and the kits' random scrolls drawn below 79 so that some spell
/// is still below their bound.
pub(crate) fn every_spell_at(files: &mut crate::content::ContentFiles, difficulty: u8) {
    let builtin = crate::test_support::builtin();
    let rules = builtin.spell_rules();
    files.edit_table("classes", |text| {
        text.replace("below_difficulty = 18", "below_difficulty = 79")
    });
    files.edit_table("spells", |text| {
        let id = (text.lines())
            .find_map(|l| l.strip_prefix("id = \""))
            .map(|l| l.trim_end_matches('"').to_string());
        let cost = (id.as_deref())
            .and_then(|id| builtin.spell_id(id))
            .filter(|&s| builtin.spell(s).mana.is_none())
            .map(|s| rules.mana(builtin.spell(s), 0));
        let lines = text.lines().map(|l| match l.starts_with("difficulty = ") {
            true => match cost {
                Some(cost) => format!("difficulty = {difficulty}\nmana = {cost}"),
                None => format!("difficulty = {difficulty}"),
            },
            false => l.to_string(),
        });
        lines.collect::<Vec<_>>().join("\n") + "\n"
    });
}
