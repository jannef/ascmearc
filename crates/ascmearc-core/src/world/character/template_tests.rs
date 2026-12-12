//! Templates (docs/design/polymorph.md §3, `world/character/template.rs`): given to any actor
//! whose body fits, and the half-elf, a human given the `half_elf` template.

use crate::character::CharacterSpec;
use crate::content::{Content, ContentFiles};
use crate::geom::Dir;
use crate::stats::Stat;
use crate::talent::{self, Candidate};
use crate::test_support::{CONTENT, run};
use crate::world::{ActorId, World};
use std::sync::{Arc, LazyLock};

/// A kitted run of the showcase as `character`.
fn start(character: &str) -> World {
    start_with(CONTENT.clone(), character)
}

fn start_with(content: Arc<Content>, character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("a character");
    World::start_run(content, "showcase", Some(3), Some(&spec), None, true).expect("starts")
}

/// A creature of `kind` summoned beside the player.
fn summon(w: &mut World, kind: &str) -> ActorId {
    let at = w.player_pos().step(Dir::E);
    run(w, &format!("summon:{kind}@{},{}", at.x, at.y));
    (w.state.actors.values())
        .find(|a| a.pos == at && a.id != w.state.player)
        .map(|a| a.id)
        .expect("summoned")
}

fn holds(w: &World, actor: ActorId, id: &str) -> bool {
    let me = &w.state.actors[&actor];
    me.rare().talents.has(id) && me.rare().boons.iter().any(|b| b.id == id)
}

/// The built-in content with three more templates: `stained` (a pull toward evil), `gilded`
/// (excluding `stained`), and `dark_eyed` (darkvision eyes).
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    let mut files = ContentFiles::builtin();
    files.insert(
        "data/templates/stained.toml",
        "[[template]]\nid = \"stained\"\nname = \"Stained\"\ndescription = \"Dark.\"\n\
         needs = []\nalignment = -300\n",
    );
    files.insert(
        "data/templates/gilded.toml",
        "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
         needs = []\nexcludes = [\"stained\"]\n",
    );
    files.insert(
        "data/templates/dark_eyed.toml",
        "[[template]]\nid = \"dark_eyed\"\nname = \"Dark-eyed\"\ndescription = \"Sees.\"\n\
         needs = []\neffects = [{ kind = \"vision\", profile = \"darkvision\" }]\n",
    );
    Arc::new(Content::load(&files).expect("content"))
});

#[test]
fn template_refused_without_needs() {
    let mut w = start("human,male,warrior");
    // A giant rat's body is no thinking people's: the half-elf template needs one.
    let rat = summon(&mut w, "rat");
    assert!(!w.bestow(rat, "half_elf", None));
    assert!(!holds(&w, rat, "half_elf"));
}

#[test]
fn template_on_a_kobold() {
    let mut w = start("human,male,warrior");
    let kobold = summon(&mut w, "kobold");
    let before = w.state.actors[&kobold].stats.score(Stat::Dexterity);
    assert!(w.bestow(kobold, "half_elf", None));
    assert!(holds(&w, kobold, "half_elf"));
    // Its hand-outs are the kobold's: the template's Dexterity.
    let template = w.content.talents().id("half_elf").expect("the template");
    let mods = talent::TalentMods::of(
        &w.content,
        w.content.talents().get(template).effects.clone(),
    );
    let by = u8::try_from(mods.vigour.stats[Stat::Dexterity]).expect("a rise");
    assert_eq!(
        w.state.actors[&kobold].stats.score(Stat::Dexterity),
        before + by
    );
}

#[test]
fn half_elf_is_a_human_with_the_template() {
    let w = start("half_elf,female,bard");
    let player = w.state.player;
    assert_eq!(
        w.state.character.as_ref().expect("a character").spec.race,
        "human"
    );
    assert!(holds(&w, player, "half_elf"));
}

#[test]
fn half_elf_template_survives_a_change_of_race() {
    let mut w = start("half_elf,female,bard");
    if let Some(c) = w.state.character.as_mut() {
        c.spec.race = "dwarf".into();
    }
    // A restored run gives the talents of its race and layers afresh (`stars::grant`).
    let w = World::from_state(CONTENT.clone(), (*w.state).clone()).expect("restores");
    assert!(holds(&w, w.state.player, "half_elf"));
}

#[test]
fn diplomat_needs_half_elf_lineage() {
    let w = start("half_elf,female,bard");
    let diplomat = w.content.talents().id("diplomat").expect("diplomat");
    let def = w.content.talents().get(diplomat);
    let who = Candidate::player(&w.content, w.state.player(), w.character(), 1);
    // The race need is the lineage's: a human who holds the half-elf template meets it.
    let race_needs: Vec<_> = (def.needs.iter())
        .filter(|n| matches!(n, crate::content::Need::Race(_)))
        .collect();
    assert!(!race_needs.is_empty());
    assert!(
        race_needs
            .iter()
            .all(|n| who.meets(&w.content, n, None, None))
    );
}

#[test]
fn template_pulls_alignment_once() {
    let mut w = start_with(FIXTURE.clone(), "human,male,warrior");
    let player = w.state.player;
    let before = w.state.player().rare().alignment.expect("a score");
    assert!(w.bestow(player, "stained", None));
    assert_eq!(
        w.state.player().rare().alignment,
        Some(before.shifted(-300))
    );
}

#[test]
fn template_refused_while_one_held_excludes_it() {
    let mut w = start_with(FIXTURE.clone(), "human,male,warrior");
    let player = w.state.player;
    assert!(w.bestow(player, "stained", None));
    assert!(!w.bestow(player, "gilded", None));
}

/// A half-elf is always trained in Spot: the template trains it as it is given (#3036).
#[test]
fn a_half_elf_is_always_trained_in_spot() {
    let spot = CONTENT.skill_id("spot").expect("the skill");
    for seed in 0..10 {
        let spec: CharacterSpec = "half_elf,male,warrior".parse().expect("a character");
        let w = World::start_run(
            CONTENT.clone(),
            "showcase",
            Some(seed),
            Some(&spec),
            None,
            true,
        )
        .expect("starts");
        assert!(w.state.player().skills.get(spot).is_some(), "seed {seed}");
    }
}

/// A skill a held template trains rolls +1 on a level-up roll, as a race's skill does (the
/// half-elf's Spot, which the warrior's class does not train).
#[test]
fn a_skill_a_template_trains_rolls_as_a_races() {
    let w = start("half_elf,male,warrior");
    let spot = w.content.skill_id("spot").expect("the skill");
    let roll = w.perception().skill_roll(spot).expect("trained");
    assert_eq!(roll.bonus, Some(crate::world::RollBonus::Race));
}

/// A creature sees with the eyes a template it holds gives it, as a character does (#3106: a
/// familiar's celestial darkvision).
#[test]
fn a_creature_sees_with_its_templates_eyes() {
    let mut w = start_with(FIXTURE.clone(), "human,male,warrior");
    // A hare sees by little light, never in the dark.
    let hare = summon(&mut w, "hare");
    let kind = w.content.creature(w.state.actors[&hare].creature);
    let base = w.content.vision_profiles()[kind.vision].clone();
    assert_eq!(base.darkvision, 0);
    assert!(w.bestow(hare, "dark_eyed", None));
    let dark = w
        .content
        .vision("darkvision")
        .expect("the profile")
        .darkvision;
    let eyes = w.state.actors[&hare].eyes(&w.content, &base).darkvision;
    assert_eq!(eyes, dark);
}
