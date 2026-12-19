//! The mimics (`data/mimics.toml`; docs/design/chests-and-treasure.md §5.6):
//! one type a level, named by bands that match the chest bands, every level's slam holding, and
//! placed by nothing but a chest.

use crate::content::Trait;
use crate::test_support::builtin;

#[test]
fn one_mimic_a_level_whose_slam_holds() {
    let content = builtin();
    let mimics = content.mimics();
    assert_eq!(mimics.levels, [1, 60]);
    let vermin = content.factions().id("vermin");
    let guideline = content.experience().guideline();
    let first = content.creature_id("mimic_1").expect("mimic_1");
    for level in 1..=60u8 {
        let id = content.mimic_at(level).expect("a mimic");
        let def = content.creature(id);
        assert_eq!(def.id, format!("mimic_{level}"));
        assert_eq!(def.level, level);
        assert_eq!(content.family(id), first, "{}", def.id);
        assert_eq!(content.family_key(id), "mimic");
        assert_eq!(def.xp, guideline.xp(level), "{}: off the guideline", def.id);
        assert!(!def.stray && def.faction == vermin, "{}", def.id);
        assert!(def.traits.has(Trait::Mimic));
        assert_eq!(def.budge, super::Budge::Never);
        let attack = def.attack.as_ref().expect("a slam");
        let held = content.status_id("held").expect("held");
        assert!(
            (attack.on_hit.iter()).any(
                |h| matches!(h.what, super::Affliction::Hold { status, .. } if status == held)
            ),
            "{}: its slam holds",
            def.id
        );
    }
    // Beyond the family, the top; below it, the least.
    assert_eq!(content.mimic_at(99), content.creature_id("mimic_60"));
    assert_eq!(content.mimic_at(0), Some(first));
    assert_eq!(
        content.creature_id("mimic"),
        Some(first),
        "the family's name"
    );
}

#[test]
fn the_bands_are_the_chests_and_name_them() {
    let content = builtin();
    for (mimic, chest) in content.mimics().bands.iter().zip(&content.chests().bands) {
        assert_eq!(mimic.from, chest.from, "{}", mimic.id);
    }
    let bands = &content.mimics().bands;
    let name = |l| &content.creature(content.mimic_at(l).expect("a mimic")).name;
    assert_eq!(name(1), &bands[0].name);
    assert_eq!(name(60), &bands[bands.len() - 1].name);
}

#[test]
fn no_population_names_a_mimic() {
    let content = builtin();
    for def in content.dungeons() {
        let population = def.spawning.iter().flat_map(|s| &s.population);
        for &c in population {
            assert!(!content.is_mimic(c), "{}: names a mimic", def.id);
        }
    }
}
