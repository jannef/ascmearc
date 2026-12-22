use super::*;
use crate::content::Trait;
use crate::test_support::builtin;

/// The built-in content with `edit` made to its files.
fn with(edit: impl FnOnce(&mut ContentFiles)) -> Result<Content, String> {
    let mut files = ContentFiles::builtin();
    edit(&mut files);
    Content::load(&files).map_err(|e| e.to_string())
}

#[test]
fn a_bad_registry_or_an_undeclared_word_is_refused() {
    let file =
        |text: &'static str| move |f: &mut ContentFiles| f.insert("data/traits/zz.toml", text);
    let ghost = |from: &'static str, to: &'static str| {
        with(move |f| f.replace_in_table("creatures", from, to))
    };
    let many: String = (0..MOST)
        .map(|i| format!("[[trait]]\nid = \"zz{i}\"\n"))
        .collect();
    for (error, needle) in [
        (
            with(file("[[trait]]\nid = \"goblin\"\n")),
            "duplicate trait id `goblin`",
        ),
        (
            with(file("[[trait]]\nid = \"incorporeal\"\n")),
            "duplicate trait id `incorporeal`",
        ),
        (
            with(file("[[trait]]\nid = \"gob lin\"\n")),
            "a word without",
        ),
        (
            with(file("[[trait]]\nid = \"zz\"\nimplies = [\"nope\"]\n")),
            "unknown trait `nope`",
        ),
        (
            with(file(
                "[[trait]]\nid = \"zz\"\nimplies = [\"zy\"]\n[[trait]]\nid = \"zy\"\nimplies = [\"zz\"]\n",
            )),
            "come back to it",
        ),
        (
            with(|f| f.insert("data/traits/zz.toml", &many)),
            "at most 256",
        ),
        (
            with(|f| f.remove("data/traits/airborne.toml")),
            "`airborne` has no file",
        ),
        (
            ghost("\"spirit\", \"incorporeal\"", "\"spirit\", \"incorporal\""),
            "unknown trait `incorporal`",
        ),
        (
            ghost("lacks = [\"mindless\"]", "lacks = [\"airborne\"]"),
            "`airborne` is not implied",
        ),
        (
            ghost("\"spirit\", \"incorporeal\"", "\"spirit\""),
            "`wall_defence` is an `incorporeal` type's",
        ),
    ] {
        let error = error.map(|_| ()).expect_err(needle);
        assert!(error.contains(needle), "{error}");
    }
}

/// A trait brings what it implies, however far, but for what the type `lacks`.
#[test]
fn a_types_set_is_closed_over_implications_less_what_it_lacks() {
    let content = builtin();
    let ghost = content.creature_id("ghost").expect("ghost");
    let has = |t| content.kind_has(ghost, t);
    assert!(has(Trait::Incorporeal) && has(Trait::Weightless) && has(Trait::NoVitals));
    assert!(has(Trait::Undead) && has(Trait::Lifeless) && has(Trait::Unholy));
    assert!(!has(Trait::Mindless), "it lacks it");
    assert!(!has(Trait::Airborne), "implied by nothing it has");
}

/// A trait nothing has is a typo or a leftover: each is some type's, some source's grant, or
/// implied by one that is.
#[test]
fn every_built_in_trait_is_borne_granted_or_implied() {
    let content = builtin();
    let mut used = TraitSet::NONE;
    content
        .creature_defs()
        .iter()
        .for_each(|c| used.add(c.traits));
    content
        .status_defs()
        .iter()
        .for_each(|s| used.add(s.grants));
    content.uniques().for_each(|u| used.add(u.grants));
    for (_, talent) in content.talents().iter() {
        let mut mods = crate::talent::MovementMods::default();
        for effect in talent.all_effects() {
            if let crate::content::TalentEffect::Movement(m) = effect {
                mods.add(&content, m.clone());
            }
        }
        used.add(mods.traits);
    }
    for def in content.traits() {
        let id = content.trait_id(&def.id).expect("declared");
        assert!(used.has(id), "nothing has the trait `{}`", def.id);
    }
}

/// New creatures cannot forget it: `breathing` (their breath mists in the cold,
/// `data/looks/particles/breath.toml`) is on every type with vitals that is not undead, a gate, or a
/// mimic, but for the two things of light and fire alone, and on nothing else.
#[test]
fn every_living_thing_that_breathes_is_breathing() {
    let content = builtin();
    let kinds = ["undead", "gate", "mimic"].map(|t| content.trait_id(t).expect(t));
    for (i, def) in content.creature_defs().iter().enumerate() {
        let living = !def.traits.has(Trait::NoVitals)
            && !kinds.iter().any(|&t| def.traits.has(t))
            && !["magma_crawler", "will_o_wisp"].contains(&def.id.as_str());
        let breathes = content.kind_has(CreatureId(i as u16), Trait::Breathing);
        assert_eq!(breathes, living, "`{}`", def.id);
    }
}

/// Later undead batches cannot forget it.
#[test]
fn every_creature_of_the_undead_faction_is_undead() {
    let content = builtin();
    let undead = content.factions().id("undead").expect("undead faction");
    for def in content
        .creature_defs()
        .iter()
        .filter(|d| d.faction == Some(undead))
    {
        assert!(
            def.traits.has(Trait::Undead),
            "`{}`: give it the trait `undead`",
            def.id
        );
    }
}

/// A reader outside every campaign meets the shared types alone, one inside meets its own too.
#[test]
fn a_campaigns_types_are_met_in_it_alone() {
    let c = builtin();
    let owners = |campaign| -> Vec<Option<&str>> {
        let ids = c.traits().iter().map(|t| t.id.as_str());
        ids.flat_map(|id| c.kinds_in(id, campaign))
            .map(|k| c.creature(k).campaign.as_deref())
            .collect()
    };
    for campaign in [None, Some("showcase")] {
        let owners = owners(campaign);
        assert!(owners.contains(&None) && owners.contains(&campaign));
        assert!(owners.iter().all(|o| o.is_none() || *o == campaign));
    }
}
