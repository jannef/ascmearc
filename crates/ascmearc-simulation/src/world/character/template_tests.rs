//! Templates (`world/character/template.rs`): given to any actor
//! whose body fits, and the half-elf, a human given the `half_elf` template.

use crate::character::CharacterSpec;
use crate::content::Content;
use crate::geom::Dir;
use crate::stats::Stat;
use crate::talent::{self, Candidate};
use crate::test_support::{CONTENT, run, scene};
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
/// (of the same layer), and `dark_eyed` (darkvision eyes, of the other).
static FIXTURE: LazyLock<Arc<Content>> = LazyLock::new(|| {
    scene("")
        .file(
            "data/templates/stained.toml",
            "[[template]]\nid = \"stained\"\nname = \"Stained\"\ndescription = \"Dark.\"\n\
         layer = \"blood\"\nneeds = []\nalignment = -300\n",
        )
        .file(
            "data/templates/gilded.toml",
            "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
         layer = \"blood\"\nneeds = []\n",
        )
        .file(
            "data/templates/dark_eyed.toml",
            "[[template]]\nid = \"dark_eyed\"\nname = \"Dark-eyed\"\ndescription = \"Sees.\"\n\
         layer = \"undeath\"\nneeds = []\neffects = [{ kind = \"vision\", profile = \"darkvision\" }]\n",
        )
        .content()
});

#[test]
fn template_refused_without_needs() {
    let mut w = start("human,warrior");
    // A giant rat's body is no thinking people's: the half-elf template needs one.
    let rat = summon(&mut w, "rat");
    assert!(!w.bestow(rat, "half_elf", None));
    assert!(!holds(&w, rat, "half_elf"));
}

#[test]
fn template_on_a_kobold() {
    let mut w = start("human,warrior");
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
    let w = start("half_elf,bard");
    let player = w.state.player;
    assert_eq!(w.state.player().own_people(w.content()).id, "human");
    assert!(holds(&w, player, "half_elf"));
}

#[test]
fn half_elf_template_survives_a_change_of_race() {
    let mut w = start("half_elf,bard");
    w.edit_player().people = w.content().race_people("dwarf").expect("the dwarves");
    // The talents of its race and layers given afresh, as a change of race gives them.
    w.regrant();
    assert!(holds(&w, w.state.player, "half_elf"));
}

#[test]
fn diplomat_needs_half_elf_lineage() {
    let w = start("half_elf,bard");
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
    let mut w = start_with(FIXTURE.clone(), "human,warrior");
    let player = w.state.player;
    let before = w.state.player().rare().alignment.expect("a score");
    assert!(w.bestow(player, "stained", None));
    assert_eq!(
        w.state.player().rare().alignment,
        Some(before.shifted(-300))
    );
}

#[test]
fn one_template_of_each_layer_is_held() {
    let mut w = start_with(FIXTURE.clone(), "human,warrior");
    let player = w.state.player;
    assert!(w.bestow(player, "stained", None));
    assert!(!w.bestow(player, "gilded", None));
    assert!(w.bestow(player, "dark_eyed", None));
}

/// A skill a held template trains is an affinity with the race's (the half-elf's Spot).
#[test]
fn a_skill_a_template_trains_is_learnt_as_a_races() {
    let w = start("half_elf,warrior");
    let spot = w.content.skill_id("spot").expect("the skill");
    let race = |w: &World| (w.perception().skill_roll(spot)).map(|r| r.affinity.race);
    let mut human = start("human,warrior");
    human.edit_player().skills = w.state.player().skills.clone();
    let taught = w.content.skill_rolls().taught;
    assert_eq!(race(&w), race(&human).map(|n| n + taught));
}

/// A creature sees with the eyes a template it holds gives it, as a character does (a
/// familiar's celestial darkvision).
#[test]
fn a_creature_sees_with_its_templates_eyes() {
    let mut w = start_with(FIXTURE.clone(), "human,warrior");
    // A hare sees by little light, never in the dark.
    let hare = summon(&mut w, "hare");
    let sees = |w: &World| w.state.actors[&hare].eyes(&w.content).darkvision;
    assert_eq!(sees(&w), 0);
    assert!(w.bestow(hare, "dark_eyed", None));
    let dark = w
        .content
        .vision("darkvision")
        .expect("the profile")
        .darkvision;
    assert_eq!(sees(&w), dark);
}

/// Blood adds to the eyes a beast was born with (a familiar's celestial template): the hare's low
/// light and the dark too.
#[test]
fn a_celestial_beast_sees_in_the_dark_and_by_the_light_it_did() {
    for template in ["celestial", "infernal"] {
        let mut w = start("human,warrior");
        let hare = summon(&mut w, "hare");
        let eyes = |w: &World| w.state.actors[&hare].eyes(&w.content).into_owned();
        let born = eyes(&w);
        assert!(w.bestow(hare, template, None));
        assert_eq!(eyes(&w).threshold, born.threshold, "{template}");
        assert!(eyes(&w).darkvision > born.darkvision, "{template}");
    }
}

/// One made of a template holds it as any bearer does, its gifts in its scores, and no creature is
/// given what would make another kind of it.
#[test]
fn a_templated_creature_holds_its_template() {
    let mut w = start("human,warrior");
    let zombie = summon(&mut w, "wolf+skeleton");
    assert!(holds(&w, zombie, "skeleton"));
    let me = &w.state.actors[&zombie];
    let def = w.content.creature(me.creature);
    let base = w
        .content
        .creature(w.content.creature_id("wolf").expect("wolf"));
    assert_eq!(me.stats, w.content.born_stats(def));
    let dexterity = |s: &crate::stats::Stats| s.score(Stat::Dexterity);
    assert_eq!(dexterity(&me.stats), dexterity(&base.stats) + 1);
    let resists = me.resistances(&w.content);
    let of = |kind| resists.get(w.content.damage_type_id(kind));
    assert_eq!((of("piercing"), of("bludgeoning")), (50, -50));
    let player = w.state.player;
    assert!(!w.bestow(player, "zombie", None));
    // A saved run holds it as it is.
    let again = World::from_state(w.content().clone(), w.state().clone()).expect("restores");
    assert_eq!(
        again.state.actors[&zombie].creature,
        w.state.actors[&zombie].creature
    );
}
