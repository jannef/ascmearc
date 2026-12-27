//! Creatures made of a creature and templates (`content/layered.rs`), over every base a template
//! fits.

use crate::content::{
    BodyKind, Combat, Component, Content, CreatureDef, CreatureId, Hide, Layer, MonsterPool,
    PowerDef, SpellId, Trait,
};
use crate::lang::Phrase;
use crate::object::Stack;
use crate::rot::Stage;
use crate::stats::Stat;
use crate::test_support::{actor_at, builtin, object, outfit, run, said, scene};
use crate::time::{Duration, GameTime};

fn id(content: &Content, name: &str) -> CreatureId {
    content.creature_id(name).expect(name)
}

fn def<'a>(content: &'a Content, name: &str) -> &'a CreatureDef {
    content.creature(id(content, name))
}

/// Every fitting pair is a type, its body's own attack the base's. A template with an attack struck
/// beside a weapon fits no body with one of its own, which would never bite (a drow's blade).
#[test]
fn every_creature_a_template_fits_makes_a_type_with_its_own_attack() {
    let content = builtin();
    let (mut met, mut minds) = (0, 0);
    for template in content.templates().iter() {
        let Some(changes) = &template.creature else {
            continue;
        };
        // A calling is its people's to take, and changes what they know (`rise_tests.rs`).
        if template.layer == Layer::Calling {
            continue;
        }
        let bites = changes.bare_attack.as_ref().is_some_and(|b| b.armed);
        for base in content.creature_defs() {
            let at = id(&content, &base.id);
            let made = content.with_template(at, &template.id);
            let named = base.unique || base.training.is_some() || base.id == "player";
            let taken = bites && base.attack.is_some();
            if named || taken || !template.fits(|t| base.traits.has(t)) {
                assert_eq!(made, None, "{}", base.id);
                continue;
            }
            let Some(made) = made else {
                assert!(crate::content::is_proper(&base.name), "{}", base.id);
                continue;
            };
            met += 1;
            let made = content.creature(made);
            assert_eq!((made.level, made.xp), (base.level, base.xp), "{}", made.id);
            let dead = made.traits.has(Trait::Undead);
            assert_eq!(dead, template.layer == Layer::Undeath, "{}", made.id);
            assert!(made.attack.is_some(), "{}", made.id);
            for (own, now) in base.natural_attacks().zip(made.natural_attacks()) {
                assert_eq!(
                    (&own.attack, own.share),
                    (&now.attack, now.share),
                    "{}",
                    made.id
                );
            }
            // The mind goes whole or stays whole.
            if made.traits.has(Trait::Mindless) {
                assert!(!made.traits.has(Trait::Sapient), "{}", made.id);
                assert!(made.spells.is_empty(), "{}", made.id);
                assert!(made.gear.is_empty(), "{}", made.id);
            } else {
                assert_eq!(mind(made), mind(base), "{}", made.id);
                minds += 1;
            }
        }
    }
    assert!(met > 200 && minds > 50, "{met} pairs, {minds} with a mind");
}

/// What a creature type knows, carries, and does by its wits.
fn mind(def: &CreatureDef) -> String {
    let fights = (def.combat, def.range, def.base_mana, &def.skills);
    // A power's id is its type's.
    let power = |p: &PowerDef| (p.when, p.how, p.chance, p.effect);
    let powers: Vec<_> = def.powers.iter().map(power).collect();
    let does = (&def.spells, &def.weapon_skills, &def.gear, powers);
    let tricks = (&def.summon, &def.fades, &def.steals, &def.throw);
    let is = [Trait::Sapient, Trait::OpensDoors].map(|t| def.traits.has(t));
    format!("{fights:?} {does:?} {tricks:?} {is:?}")
}

/// A wight's cold is in its blow, whatever it holds or with nothing in hand.
#[test]
fn a_wights_blow_is_cold_armed_or_not() {
    let mut w = scene("#####\n#@.w#\n#####\n")
        .legend('w', "creature = \"duergar+veteran+wight\"")
        .world();
    let foe = actor_at(&w, 3, 1);
    let cold = w.content().damage_type_id("cold").expect("cold");
    for weapon in [None, Some("dagger")] {
        let held = weapon.map(|id| Stack::one(object(&w, id)));
        outfit(&mut w, foe, held);
        let blow = w.state().actors[&foe].melee(w.content());
        assert_eq!(
            blow.riders.iter().filter(|r| r.kind == cold).count(),
            1,
            "{weapon:?}"
        );
    }
}

/// A vampire keeps its wits and gains a gaze and speed.
#[test]
fn a_vampire_holds_eyes_still_and_is_seldom_met() {
    let content = builtin();
    let (living, dead) = ("hobgoblin+sergeant", "hobgoblin+sergeant+vampire");
    let (living, dead) = (def(&content, living), def(&content, dead));
    assert_eq!(mind(living), mind(dead));
    assert!(living.gaze.is_none() && dead.gaze.is_some());
    assert!(!living.dread && dead.dread);
    assert_eq!((living.glyph, dead.glyph), ('g', 'V'));
    assert_eq!(dead.speed, living.speed * 120 / 100);
    let rarity = |def: &CreatureDef| {
        content
            .creature_rarities()
            .get(def.rarity)
            .map(|t| t.id.as_str())
    };
    assert_eq!(
        (rarity(living), rarity(dead)),
        (Some("uncommon"), Some("rare"))
    );
}

/// The template's own first-sight line is said, not the base's.
#[test]
fn a_vampire_seen_is_named_by_its_templates_line() {
    let mut w = scene("#####\n#@.v#\n#####\n")
        .legend('v', "creature = \"hobgoblin+sergeant+vampire\"")
        .world();
    run(&mut w, "wait");
    let said = said(&w).join("\n");
    assert!(
        said.contains("A vampire. Mind its bite, and mind its eyes."),
        "{said}"
    );
}

/// Each is named in both languages by its base's name in its template's pattern, inflected.
#[test]
fn a_templated_creature_is_named_by_its_base_and_its_template() {
    let content = builtin();
    let finnish = content.shown_language("fi").expect("fi");
    for (_, made) in content.layered_creatures() {
        let base = content.creature(made.layered.as_ref().expect("layered").base);
        assert!(made.name.contains(&base.name), "{}", made.name);
        let phrase = Phrase::id(format!("creature:{}", made.id));
        let said = finnish.phrase(&phrase, "gen", content.lexicon());
        let ends = [
            "luurangon",
            "zombin",
            "kalmon",
            "vampyyrin",
            "jousimiehen",
            "linkomiehen",
            "kapteenin",
            "jaarlin",
            "legioonalaisen",
            "kersantin",
            "sotaloitsijan",
            "sotaherran",
            "ampujan",
            "berserkin",
            "päällikön",
            "ryöstäjän",
            "tietäjän",
            "veteraanin",
            "pommittajan",
            "alkemistin",
            "kuninkaan",
            "papin",
            "papittaren",
            "sepän",
            "ylimyksen",
            "maagin",
            "velhon",
            "vaanijan",
            "salamurhaajan",
            "diabolistin",
            "manaajan",
            "soturin",
            "varkaan",
        ];
        let ends = ends.iter().any(|w| said.ends_with(w));
        let starts = ["hornan ", "taivaan "].iter().any(|w| said.starts_with(w));
        assert!(
            (ends || starts) && !said.contains(['|', '/', '*']),
            "{}: {said}",
            made.id
        );
    }
    let said = |name: &str, form: &str| {
        let phrase = Phrase::id(format!("creature:{name}"));
        finnish.phrase(&phrase, form, content.lexicon())
    };
    assert_eq!(said("wolf+skeleton", "nom"), "susiluuranko");
    assert_eq!(said("hobgoblin+archer", "gen"), "isohiisijousimiehen");
    assert_eq!(said("orc+war_chief", "gen"), "örkkisotapäällikön");
    assert_eq!(
        said("hobgoblin+captain+wight", "nom"),
        "isohiisikapteenikalmo"
    );
    assert_eq!(said("drow+archmage", "gen"), "tummahaltia-arkkivelhon");
    assert_eq!(said("kobold+zombie", "par"), "kärmäläiszombia");
    assert_eq!(
        said("cultist+diabolist+wight", "nom"),
        "lahkolaisdiabolistikalmo"
    );
    assert_eq!(said("warg+infernal", "gen"), "hornan hukan");
    assert_eq!(said("black_hound+infernal", "gen"), "hornan mustan hurtan");
    assert_eq!(said("warg+infernal+zombie", "par"), "hornan hukkazombia");
    assert_eq!(def(&content, "wolf+skeleton").name, "wolf skeleton");
}

/// A mindless body keeps none of what the mind knew, and is what the template says.
#[test]
fn a_mindless_template_takes_the_mind_and_leaves_the_body() {
    let content = builtin();
    let (shaman, dead) = (
        def(&content, "kobold+shaman"),
        def(&content, "kobold+shaman+zombie"),
    );
    assert!(!shaman.spells.is_empty() && dead.spells.is_empty());
    assert_eq!((dead.combat, dead.base_mana), (Combat::Melee, 0));
    assert_eq!(dead.stats.score(Stat::Intelligence), 2);
    for (named, has) in [("sapient", false), ("caster", false), ("kobold", true)] {
        let t = content.trait_id(named).expect(named);
        assert_eq!(dead.traits.has(t), has, "{named}");
    }
    assert_eq!(dead.speed, 800);
    // Of a bomber too: with its mind it throws on, in its calling's words.
    let bomber = |dead: &str| def(&content, &format!("goblin+firebomber+{dead}"));
    assert!(bomber("zombie").throw.is_none() && bomber("wight").throw.is_some());
    assert_eq!(bomber("wight").throw_words(), "template.firebomber");
    let summoner = def(&content, "cultist+necromancer+wight");
    assert!(summoner.summon.is_some());
    assert_eq!(summoner.summon_words(), "template.necromancer");
    // Nothing mindless is faster than it was.
    let slow = def(&content, "zombie").speed;
    assert!(content.layered_creatures().all(|(_, c)| {
        let (base, _) = c.id.rsplit_once('+').expect("layered");
        (c.speed <= def(&content, base).speed || !c.traits.has(Trait::Mindless))
            && (!c.id.ends_with("+zombie") || c.speed <= slow)
    }));
}

/// What has no bones makes no skeleton, and the dead are not raised twice.
#[test]
fn a_template_is_refused_by_a_body_that_does_not_fit() {
    let content = builtin();
    for (base, template) in [
        ("large_spider", "skeleton"),
        ("skeleton", "zombie"),
        ("rat+skeleton", "zombie"),
        ("rat+zombie", "zombie"),
        ("animated_blade", "zombie"),
        ("rat", "half_elf"),
    ] {
        assert_eq!(
            content.with_template(id(&content, base), template),
            None,
            "{base}"
        );
    }
    let zombie = content.with_template(id(&content, "large_spider"), "zombie");
    assert_eq!(zombie, content.creature_id("large_spider+zombie"));
}

/// A template of the blood that leaves the mind.
const MARKED: &str = "[[template]]\nid = \"marked\"\nlayer = \"blood\"\nname = \"Marked\"\n\
     description = \"Marks.\"\nneeds = []\n\
     effects = [{ kind = \"stat\", stat = \"strength\", value = 1 }]\n\
     [template.creature]\nname = \"marked {}\"\nfg = \"#ff0000\"\n";

/// A body that keeps its mind keeps its summoning, its splitting, and its lines (#4313).
#[test]
fn a_template_that_leaves_the_mind_keeps_what_the_base_does_and_says() {
    let caller = "[[creature]]\nid = \"caller\"\nname = \"caller\"\nglyph = \"N\"\n\
        fg = \"#7ab05a\"\nweight = 70000\nfaction = \"undead\"\ntraits = [\"summoner\"]\n\
        sight = 20\nbase_hp = 1000\nmana = 100\nfirst_sight = \"It whistles.\"\n\
        music = { when_engaged = { pieces = [\"theme\"] } }\n\
        splits = { on = [\"slashing\"], least = 8 }\n\
        dies_into = { creatures = [\"rat\"], count = \"1\" }\n\
        [creature.summon]\ncreatures = [\"rat+zombie\"]\ncount = \"1\"\ncooldown = 30\n\
        mana = 8\nverb = \"whistles up\"\n";
    let mut w = scene("##########\n#@.....N.#\n#........#\n##########\n")
        .legend('N', "creature = \"caller+marked\"")
        .file("data/templates/marked.toml", MARKED)
        .file("data/creatures/zz_caller.toml", caller)
        .world();
    run(&mut w, "wait");
    let said = said(&w).join("\n");
    assert!(said.contains("It whistles."), "{said}");
    let line = "The marked caller whistles up a giant rat zombie!";
    assert!(said.contains(line), "{said}");
    let made = def(w.content(), "caller+marked");
    assert!(made.splits.is_some() && made.dies_into.is_some() && made.music.is_some());
}

/// Bones have no armour of flesh and keep a stone one; a zombie keeps either.
#[test]
fn bones_keep_no_armour_of_flesh() {
    let content = builtin();
    let (mut bare, mut kept) = (0, 0);
    for (_, made) in content.layered_creatures() {
        let base = content.creature(made.layered.as_ref().expect("layered").base);
        let stone = |h: &&Hide| matches!(h.body, BodyKind::Armoured | BodyKind::None);
        let left = match made.id.ends_with("+skeleton") {
            true => base.natural.as_ref().filter(stone),
            false => base.natural.as_ref(),
        };
        assert_eq!(made.natural.as_ref(), left, "{}", made.id);
        bare += usize::from(base.natural.is_some() && left.is_none());
        kept += usize::from(left.is_some());
    }
    assert!(bare > 10 && kept > 10, "{bare} bare, {kept} kept");
}

/// The layers are laid in one order, whichever template a creature was given first.
#[test]
fn templates_of_two_layers_make_one_type_in_either_order() {
    let content = scene("")
        .file("data/templates/marked.toml", MARKED)
        .content();
    let rat = id(&content, "rat");
    let with = |c, t| content.with_template(c, t).expect(t);
    let both = with(with(rat, "marked"), "zombie");
    assert_eq!(both, with(with(rat, "zombie"), "marked"));
    let made = content.creature(both);
    assert_eq!(made.id, "rat+marked+zombie");
    assert_eq!(
        made.name,
        "marked giant rat zombie".replace("giant rat", &def(&content, "rat").name)
    );
    // The later layer's colour covers the earlier's; the gifts add up.
    assert_eq!(made.fg, def(&content, "rat+zombie").fg);
    let born = |c| {
        content
            .born_stats(content.creature(c))
            .score(Stat::Strength)
    };
    assert_eq!(born(both), born(rat) + 3);
}

/// What it leaves is its base's corpse, long rotten; bones leave none.
#[test]
fn a_zombie_leaves_its_bases_corpse_rotten() {
    let content = builtin();
    let now = GameTime::default() + Duration::hours(24 * 365);
    let left = |name| crate::rot::corpse_left(&content, id(&content, name), now);
    let stage = |name| {
        let stack = left(name).expect("a corpse");
        crate::rot::stage(&content, &stack, now)
    };
    assert_eq!(stage("ogre"), Some(Stage::Fresh));
    assert_eq!(stage("ogre+zombie"), Some(Stage::Rotten));
    assert_eq!(
        content.corpse_of(id(&content, "ogre+zombie")),
        content.corpse_of(id(&content, "ogre"))
    );
    assert!(left("wolf+skeleton").is_none());
}

/// A people that never strays is kept out of a vault's pool alive, not dead.
#[test]
fn a_pool_of_the_undead_draws_a_vampire_whose_people_never_stray() {
    let content = builtin();
    let pool =
        |tag: &str| MonsterPool::Tags(vec![tag.to_string()]).types(&content, Some("ascmearc"));
    for vampire in ["human+thane+vampire", "human+king+vampire"] {
        assert!(pool("undead").contains(&id(&content, vampire)), "{vampire}");
    }
    assert!(!pool("outlaw").contains(&id(&content, "human+thane")));
}

/// One that lives in a branch is hunted there as any type is, one nothing names never.
#[test]
fn a_guild_sends_after_a_templated_creature_that_lives_there() {
    let content = builtin();
    let quarry = content.quest(content.quest_id("guild_quarry").expect("the quest"));
    let pool = quarry.candidates(&content, &|_| true);
    let has = |id: &str| pool.iter().any(|c| c.target == id);
    assert!(has("wolf+skeleton") && !has("wolf+zombie"));
    // A quest for a trait names those that count and can be met.
    let dead: Vec<_> = (content.kinds_in("skeleton", quarry.campaign.as_deref()))
        .map(|c| content.creature(c).id.as_str())
        .collect();
    assert!(dead.contains(&"wolf+skeleton") && !dead.contains(&"ogre+skeleton"));
    // One of a calling is met as a written type is, though no branch names it.
    let captain = id(&content, "hobgoblin+captain");
    let has = |tag: &str| content.drawn_by(tag, None).any(|c| c == captain);
    assert!(has("hobgoblin") && !has("undead"));
}

/// A caster's people may arm it so that no hand is free to sign with (an ogre's maul): it would
/// carry its spells and never cast one.
#[test]
fn no_casters_weapon_keeps_it_from_casting() {
    let content = builtin();
    let signed = |&spell: &SpellId| (content.spell(spell).components).contains(&Component::Somatic);
    for def in (content.every_creature()).filter(|def| def.spells.iter().any(signed)) {
        if let Some(weapon) = def.gear.racial_weapon.map(|w| content.object(w)) {
            assert!(
                weapon.spell_hand || !weapon.two_handed,
                "{}: {}",
                def.id,
                weapon.id
            );
        }
    }
}
