//! The templates' loader (`content/template.rs`).

use crate::content::Role;
use crate::stats::Stat;

/// A people's entry of level 1, with `more` of its fields.
fn folk(more: &str) -> String {
    format!(
        "[[creature]]\nid = \"folk\"\nname = \"folk\"\nglyph = \"F\"\nfg = \"#7ab05a\"\n\
         weight = 70000\nfaction = \"goblins\"\ntraits = [\"sapient\"]\nbase_hp = 10\n{more}\n"
    )
}

/// A people's own class, levels, scores, bulk, spells, weapon, and gear stand in place of the
/// template's; what the calling knows of its `attack` is of the weapon it has then, and of bare
/// hands with none. Its people's torch goes with their arms.
#[test]
fn a_people_ranks_and_arms_a_calling_its_own_way() {
    let hewer = "id = \"hewer\"\nname = \"Hewer\"\ndescription = \"Hews.\"\n";
    let with = |more: &str| {
        let class = format!(
            "[[class]]\n{hewer}weapon_skills = {{ attack = 40 }}\nstats = {{ toughness = -2 }}\n\
             [[class]]\nid = \"brute\"\nname = \"Brute\"\ndescription = \"Hews harder.\"\n\
             weapon_skills = {{ attack = 60 }}\n"
        );
        let template = format!(
            "[[template]]\n{hewer}layer = \"calling\"\nneeds = []\n[template.creature]\n\
             name = \"{{}} hewer\"\nclass = \"hewer\"\nlevels = 3\ncombat = \"caster\"\nrange = 5\nspells = [\"spark\"]\n\
             gear = [{{ chance = 100, one_of = [\"club\"] }}]\n"
        );
        crate::test_support::scene("")
            .file("data/callings/zz_hewer.toml", &class)
            .file("data/templates/zz_hewer.toml", &template)
            .file("data/creatures/zz_folk.toml", &folk(more))
            .load()
    };
    let own = "{ id = \"hewer\", class = \"brute\", levels = 5, scores = { toughness = 3 }, \
               weight_percent = 150, spells = [\"mend\"], \
               racial_weapon = \"battle_axe\", gear = [] }";
    // The racial weapon is a line of its own.
    for (called, class, level, skill, value, lines, toughness, weight, spell) in [
        ("\"hewer\"", "hewer", 4, "spears", 40, 2, 9, 70_000, "spark"),
        (own, "brute", 6, "axes", 60, 1, 3, 105_000, "mend"),
    ] {
        let content = with(&format!(
            "racial_weapon = \"spear\"\nlight = \"torch\"\ntorch = \"burning_torch\"\n\
             stats = {{ toughness = 11 }}\ncallings = [{called}]"
        ));
        let content = content.expect("it loads");
        let def = content.creature(content.creature_id("folk+hewer").expect("made"));
        assert_eq!((def.level, def.gear.lines.len()), (level, lines));
        let bulk = (def.stats.score(Stat::Toughness), def.weight);
        assert_eq!((bulk, def.light), ((toughness, weight), None));
        assert_eq!(def.spells, [content.spell_id(spell).expect(spell)]);
        let calling = content.calling_of(def).map(|c| c.id.as_str());
        assert_eq!(calling, Some(class));
        let skill = content.weapon_skills().id(skill).expect(skill);
        assert_eq!(def.weapon_skills.trained().count(), 1);
        assert_eq!(def.weapon_skills.value(skill), value);
    }
    // A people without a weapon of its own strikes unarmed.
    let content = with("callings = [\"hewer\"]").expect("it loads");
    let def = content.creature(content.creature_id("folk+hewer").expect("made"));
    let unarmed = (content.weapon_skills().of_role(Role::Unarmed)).expect("unarmed fighting");
    assert_eq!(def.weapon_skills.value(unarmed), 40);
}

#[test]
fn the_loader_refuses_templates_that_leave_a_rule_unsaid() {
    let head = "[[template]]\nid = \"gilded\"\nname = \"Gilded\"\ndescription = \"Bright.\"\n\
                needs = []\n";
    let file = "data/templates/zz_extra.toml";
    crate::test_support::refused_files(&[
        (
            file,
            format!("{head}layer = \"blood\"\nreplaces = [\"half_elf\"]\n"),
            "which has no `undone` line",
        ),
        (
            file,
            format!(
                "{head}layer = \"undeath\"\n[template.creature]\nname = \"{{}}\"\n\
                 raised_from = \"bones\"\n"
            ),
            "`skeleton` rises from the same remains",
        ),
        (
            file,
            format!("{head}layer = \"calling\"\n[template.creature]\nname = \"{{}}\"\nlevels = 1\n"),
            "a `calling` has a `class` and `levels`",
        ),
        (
            file,
            format!(
                "{head}layer = \"calling\"\n[template.creature]\nname = \"{{}}\"\nlevels = 1\n\
                 class = \"warrior\"\n"
            ),
            "no calling `warrior`",
        ),
        (
            "data/callings/zz_extra.toml",
            "[[class]]\nid = \"idler\"\nname = \"Idler\"\ndescription = \"Idles.\"\nkit = [\"dagger\"]\n"
                .to_string(),
            "`kit` is a player's class's",
        ),
        (
            "data/callings/zz_extra.toml",
            "[[class]]\nid = \"idler\"\nname = \"Idler\"\ndescription = \"Idles.\"\npractises = [\"naps\"]\n"
                .to_string(),
            "practises: no skill `naps`",
        ),
        (
            "data/classes/zz_extra.toml",
            "[[class]]\nid = \"idler\"\nname = \"Idler\"\ndescription = \"Idles.\"\n\
             weapon_skills = { attack = 20 }\n"
                .to_string(),
            "`attack` and `practises` are a calling's",
        ),
        (
            "data/creatures/zz_folk.toml",
            folk("racial_weapon = \"spear\"\ncallings = [{ id = \"archer\", rank = 2 }]"),
            "unknown field `rank`",
        ),
        (
            "data/creatures/zz_folk.toml",
            folk("racial_weapon = \"spear\"\ncallings = [{ id = \"archer\", levels = 0 }]"),
            "nonzero",
        ),
        (
            "data/creatures/zz_folk.toml",
            folk("class = \"warrior\""),
            "no calling `warrior`",
        ),
    ]);
}
