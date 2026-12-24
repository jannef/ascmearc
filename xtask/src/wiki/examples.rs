//! The worked examples on the wiki's pages (`> **Example: ...**` boxes on Combat, Stats, Burden,
//! Skills, Mana, Enchanting, Food, Piety, Fire, Spellcasting, Gems, Sneak attacks, Weapon skills,
//! Rage, Saving (the score), Spell types, and The overworld) are hand-written. These tests rebuild
//! each example's character through `ascmearc-simulation`, as `ascmearc-cli dump --character ...
//! --layers stats,attacks` does, or its hypothetical one through the same rules, and check that
//! every number the box states is the number the game computes: each check is a phrase the box must
//! contain with the computed number in it. Editing an example, or the rules or data under it,
//! without the other fails here.

use super::util::{exact_time_words, stat_name};
use std::sync::Arc;

use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::character::CharacterSpec;
use ascmearc_simulation::check;
use ascmearc_simulation::combat;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::mana;
use ascmearc_simulation::object::format_weight;
use ascmearc_simulation::skills::{Effect, MAX_ENCHANT_LEVEL};
use ascmearc_simulation::stats::{self, Stat};
use ascmearc_simulation::time::Duration;
use ascmearc_simulation::world::World;

use super::util::signed;
use crate::workspace_root;

/// The box on `page` whose title starts with `title`, as one line: the `> ` markers dropped,
/// the lines joined with spaces, wiki links as their text, and runs of spaces made one.
fn example(page: &str, title: &str) -> String {
    let path = workspace_root().join("wiki/src").join(page);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{page}: {e}"));
    let head = format!("> **Example: {title}");
    let lines: Vec<&str> = text.lines().collect();
    let start = (lines.iter().position(|l| l.starts_with(&head)))
        .unwrap_or_else(|| panic!("{page} has no example \"{title}\""));
    let body: Vec<&str> = (lines[start..].iter())
        .take_while(|l| l.starts_with('>'))
        .map(|l| l.trim_start_matches('>').trim())
        .collect();
    let joined = super::tests::unlink(&body.join(" "));
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Fails, showing the box, unless `block` says `phrase`.
#[track_caller]
fn says(block: &str, phrase: &str) {
    assert!(
        block.contains(phrase),
        "the example should say `{phrase}`; it reads:\n{block}"
    );
}

/// A chance of `part` in 144 as the examples write it: a tenth, `.0` left out (`85.4%`, `75%`).
fn pct(part: u32) -> String {
    let text = format!("{:.1}", f64::from(part) * 100.0 / 144.0);
    format!("{}%", text.trim_end_matches(".0"))
}

/// A small count in words, as prose writes it.
fn word(n: i32) -> String {
    ascmearc_simulation::text::number_word(usize::try_from(n).expect("a count"))
}

fn content() -> Arc<Content> {
    super::util::builtin().clone()
}

/// A fresh run of the first campaign's start as `character` with its starting kit, as
/// `ascmearc-cli dump --scenario ascmearc --character CHARACTER` starts it.
fn run(content: &Arc<Content>, character: &str) -> World {
    let spec: CharacterSpec = character.parse().expect("character");
    World::start_run(content.clone(), "ascmearc", None, Some(&spec), None, true)
        .unwrap_or_else(|e| panic!("cannot start as {character}: {e}"))
}

/// What skill `skill` gives of `effect` at value `value`.
fn skill_gives(content: &Content, skill: &str, effect: Effect, value: u16) -> i32 {
    let id = content.skill_id(skill).expect("skill");
    (content.skill(id).benefits.iter())
        .filter(|b| b.effect == effect)
        .map(|b| b.at(value))
        .sum()
}

/// The race's hit points and mana: a class adds none.
fn race_hp_mana(content: &Content, world: &World) -> (i32, i32) {
    let spec = &world.character().expect("a character").spec;
    let race = content.race(&spec.race).expect("race");
    (race.hp, race.mana)
}

#[test]
fn combat_a_dwarf_warrior_against_a_kobold() {
    let content = content();
    let block = example("combat.md", "a dwarf warrior against a kobold");
    let world = run(&content, "dwarf,warrior");
    let view = world.perception();
    let name = &world.character().expect("character").name;
    says(&block, &format!("{name}, a level 1 dwarf warrior"));

    let strength = view.own_scores()[Stat::Strength];
    let st_mod = stats::modifier(i32::from(strength));
    let skills = content.weapon_skills();
    let blades = skills.id("long_blades").expect("long blades");
    let value = view.own_weapon_skills().value(blades);
    let benefit = skills.benefit(blades, value);
    let sword = content.object(content.object_id("long_sword").expect("long sword"));
    let weapon = sword.attack.as_ref().expect("a weapon");
    says(
        &block,
        &format!("has Strength {strength} and {value} in Long blades"),
    );
    says(
        &block,
        &format!("swings a long sword ({}, no bonus", weapon.damage),
    );
    assert_eq!(
        weapon.to_hit, 0,
        "the long sword has a bonus to hit of its own"
    );

    // Her bonus, as the character screen shows it.
    let attacks = view.own_attacks();
    let blow = (attacks.iter())
        .find(|a| a.english_name(view.content()) == "long sword")
        .expect("a long sword in hand");
    assert_eq!(
        blow.to_hit,
        st_mod + benefit.to_hit,
        "the blow's bonus is not explained"
    );
    says(
        &block,
        &format!("{} for Strength {strength}", signed(st_mod)),
    );
    says(
        &block,
        &format!("{} for {value} in Long blades", signed(benefit.to_hit)),
    );
    says(&block, &format!("**{}**", signed(blow.to_hit)));
    says(
        &block,
        &format!(
            "\"{}\"",
            ascmearc_simulation::messages::english_msg(&content, &blow.summary(&content))
        ),
    );

    // The kobold: no gear, no armour.
    let kobold_id = content.creature_id("kobold").expect("kobold");
    let kobold = super::creatures::bare(&content, kobold_id);
    let def = content.creature(kobold_id);
    assert!(
        def.natural.as_ref().is_none_or(|h| h.protection == 0),
        "the kobold has armour now"
    );
    let dexterity = kobold.stats.score(Stat::Dexterity);
    let dex_mod = stats::modifier(i32::from(dexterity));
    let defence = kobold.defence(&content, Burden::Unburdened).total();
    assert_eq!(
        defence,
        10 + dex_mod,
        "the kobold's Defence is not 10 and its Dexterity"
    );
    says(
        &block,
        &format!(
            "Defence is {defence} (10, and {} for its Dexterity {dexterity})",
            signed(dex_mod)
        ),
    );
    let need = defence - blow.to_hit;
    says(
        &block,
        &format!("{defence} \u{2212} {} = **{need}**", blow.to_hit),
    );
    let hits = combat::hit_ways(blow.to_hit, defence);
    says(
        &block,
        &format!(
            "{hits} of the 144 rolls make {need} or more: **{}**",
            pct(hits)
        ),
    );

    // Her damage.
    let damage = &blow.damage;
    assert_eq!(damage.groups().len(), 1, "one die");
    let die = damage.groups()[0];
    let bonus = damage.bonus();
    assert_eq!(
        bonus,
        st_mod + benefit.damage,
        "the damage bonus is not explained"
    );
    says(
        &block,
        &format!(
            "{weapon_dice}, {} for Strength, {} for their skill: **{} to {}**",
            signed(st_mod),
            signed(benefit.damage),
            damage.min(),
            damage.max(),
            weapon_dice = weapon.damage,
        ),
    );
    let hp = kobold.max_hp();
    says(&block, &format!("kobold has {hp} hit points"));
    let sides = i32::try_from(die.sides()).expect("sides");
    let killing = (1..=sides).filter(|r| r + bonus >= hp).count() as i32;
    says(
        &block,
        &format!("{} hits in {} kill it outright", word(killing), word(sides)),
    );

    // A critical.
    let threat = weapon.threat.saturating_sub(benefit.threat);
    let threats: u32 = (i32::from(threat)..=combat::HIGHEST)
        .map(combat::ways)
        .sum();
    says(
        &block,
        &format!(
            "threatens on {threat} to {}, {threats} rolls in 144 ({})",
            combat::HIGHEST,
            pct(threats)
        ),
    );
    says(&block, &format!("{} of those threats confirm", pct(hits)));
    let crit = i32::from(weapon.crit + benefit.crit);
    let times = match crit {
        2 => "twice",
        3 => "three times",
        _ => panic!("say how often a ×{crit} critical rolls"),
    };
    says(
        &block,
        &format!(
            "rolled {times} and added: {}d{}+{}, {} to {}",
            crit,
            die.sides(),
            crit * bonus,
            crit * damage.min(),
            crit * damage.max()
        ),
    );
}

#[test]
fn sneak_attacks_a_dagger_sneak_critical() {
    let content = content();
    let block = example("sneak-attacks.md", "a dagger sneak critical");
    let dagger = content.object(content.object_id("dagger").expect("dagger"));
    let weapon = dagger.attack.as_ref().expect("a weapon");
    assert_eq!(weapon.damage.groups().len(), 1, "one die");
    let die = weapon.damage.groups()[0];
    let bonus = 2;
    says(&block, &format!("dagger blow does {die}+{bonus}"));
    let rules = content.surprise();
    let (crit, sneak) = (i32::from(weapon.crit), rules.multiplier);
    let sneak = i32::try_from(sneak).expect("small");
    says(
        &block,
        &format!("dagger's ×{crit} critical times the ×{sneak} sneak attack"),
    );
    let times = crit * sneak;
    let n = u32::try_from(times).expect("times");
    let rolled = ascmearc_simulation::dice::Dice::of(n * die.count(), die.sides());
    let (low, high) = (rolled.min() + times * bonus, rolled.max() + times * bonus);
    let words = match times {
        4 => "four times",
        _ => panic!("say how often ×{times} rolls"),
    };
    says(
        &block,
        &format!(
            "rolled {words} and added, {rolled}+{}, **{low} to {high}**",
            times * bonus
        ),
    );
    let pv = 4;
    says(&block, &format!("wears Protection {pv}"));
    let soak = combat::soaks(pv);
    says(
        &block,
        &format!(
            "takes {} to {} off, once: **{} to {}**",
            soak.start(),
            soak.end(),
            low - soak.end(),
            high - soak.start()
        ),
    );
    let crit_only = ascmearc_simulation::dice::Dice::of(
        u32::try_from(crit).expect("crit") * die.count(),
        die.sides(),
    );
    let (clow, chigh) = (
        crit_only.min() + crit * bonus,
        crit_only.max() + crit * bonus,
    );
    says(
        &block,
        &format!(
            "is {crit_only}+{}, {clow} to {chigh}, less {} to {}: {} to {}",
            crit * bonus,
            soak.start(),
            soak.end(),
            clow - soak.end(),
            chigh - soak.start()
        ),
    );
}

#[test]
fn stats_a_dwarf_warriors_stats() {
    let content = content();
    let block = example("stats.md", "a dwarf warrior's stats");
    let world = run(&content, "dwarf,warrior");
    let view = world.perception();
    let name = &world.character().expect("character").name;
    says(&block, &format!("{name}, a level 1 dwarf warrior"));
    let scores = view.own_scores();
    let cell = |stat: Stat| {
        let score = scores[stat];
        format!("{score} ({})", signed(stats::modifier(i32::from(score))))
    };
    let row: Vec<String> = Stat::ALL.iter().map(|&s| cell(s)).collect();
    says(&block, &format!("| {} |", row.join(" | ")));

    let st = scores[Stat::Strength];
    let to = scores[Stat::Toughness];
    let st_mod = stats::modifier(i32::from(st));
    says(
        &block,
        &format!(
            "Strength {}: {} to hit and {} damage",
            signed(st_mod),
            signed(st_mod),
            signed(st_mod)
        ),
    );
    let dx_mod = stats::modifier(i32::from(scores[Stat::Dexterity]));
    says(&block, &format!("Dexterity {}:", signed(dx_mod)));
    let (race_hp, _) = race_hp_mana(&content, &world);
    let (_, max_hp) = view.own_hp();
    assert_eq!(max_hp, i32::from(to) + race_hp);
    says(
        &block,
        &format!("Toughness {to}: {to} + {race_hp} (dwarf) = {max_hp} hit points"),
    );
    says(
        &block,
        &format!(
            "every 360 \u{2212} 12 × {to} = {} seconds",
            combat::regen_seconds(to)
        ),
    );
    let load = view.own_load();
    says(
        &block,
        &format!("1.5 kg × (2 × {st} + {to}) = {}", format_weight(load.limit)),
    );
    let pr_mod = stats::modifier(i32::from(scores[Stat::Presence]));
    let per_point = i32::from(content.shops().presence);
    let against = -pr_mod * per_point;
    assert!(against > 0, "her Presence no longer works against her");
    says(
        &block,
        &format!(
            "Presence {}: shop prices are {against}% against them",
            signed(pr_mod)
        ),
    );
}

#[test]
fn burden_a_dwarf_warriors_starting_load() {
    let content = content();
    let block = example("burden.md", "a dwarf warrior's starting load");
    let world = run(&content, "dwarf,warrior");
    let view = world.perception();
    let scores = view.own_scores();
    let (st, to) = (scores[Stat::Strength], scores[Stat::Toughness]);
    says(&block, &format!("has Strength {st} and Toughness {to}"));
    let spec = &world.character().expect("character").spec;
    let race = content.race(&spec.race).expect("race");
    let carry = content.size(race.size).carry;
    assert_eq!(carry % 100, 0, "a size that carries {carry}%");
    let load = view.own_load();
    let [(_, burdened), (_, strained), (_, overloaded)] = load.thresholds();
    says(
        &block,
        &format!(
            "1.5 kg × (2 × {st} + {to}) × {} = **{}**",
            carry / 100,
            format_weight(load.limit)
        ),
    );
    says(
        &block,
        &format!(
            "unburdened up to a third of it, {}, burdened up to {}, and strained up to {}",
            format_weight(burdened),
            format_weight(strained),
            format_weight(overloaded)
        ),
    );
    assert_eq!(
        load.burden(),
        Burden::Burdened,
        "she no longer starts burdened"
    );
    says(
        &block,
        &format!(
            "weighs {}, so they start just burdened",
            format_weight(load.carried)
        ),
    );
    assert!(load.ignores_burdened, "a dwarf feels Burdened now");
    assert_eq!(load.penalty(), Burden::Unburdened);
    says(
        &block,
        "Being a dwarf, that costs them nothing until they are strained",
    );
}

#[test]
fn overworld_a_road_and_a_swamp() {
    let content = content();
    let block = example("overworld.md", "a road and a swamp");
    let step = |id: &str| {
        let terrain = content.terrain(content.terrain_id(id).expect("terrain"));
        terrain.map_step.expect("a map step").as_seconds()
    };
    let time = |seconds| exact_time_words(Duration::seconds(seconds));
    let road = i64::try_from(step("road")).expect("seconds");
    let burdened = Burden::Burdened.slow(road).unsigned_abs();
    says(&block, &format!("a road takes {}", time(step("road"))));
    says(&block, &format!("a swamp takes {}", time(step("swamp"))));
    says(&block, &format!("the road takes {}", time(burdened)));
}

#[test]
fn skills_a_thief_disarms_an_arrow_trap() {
    let content = content();
    let block = example("skills.md", "a thief disarms an arrow trap");
    let (dexterity, value, best) = (14, 25, 100);
    let trap = content.trap(content.trap_id("arrow").expect("arrow trap"));
    let difficulty = i32::from(trap.difficulty);
    says(
        &block,
        &format!("Dexterity {dexterity} and Disable device {value}"),
    );
    says(&block, &format!("arrow trap of difficulty {difficulty}"));

    let dx_mod = stats::modifier(dexterity);
    let gives = |v| skill_gives(&content, "disable_device", Effect::Disarm, v);
    let (top, here) = (gives(best), gives(value));
    // Even growth: the page works it out as a fraction of the top.
    assert_eq!(gives(0), 0);
    assert_eq!(here, top * i32::from(value) / i32::from(best));
    says(
        &block,
        &format!("{} for Dexterity {dexterity}", signed(dx_mod)),
    );
    says(
        &block,
        &format!(
            "from +0 at 0 to {} at {best}, so {value} gives {top} × {value} ÷ {best} = {here}",
            signed(top)
        ),
    );
    let modifier = dx_mod + here;
    says(&block, &format!("In all, **{}**", signed(modifier)));
    let need = difficulty - modifier;
    let made = check::ways(modifier, difficulty);
    says(
        &block,
        &format!(
            "{difficulty} \u{2212} {modifier} = **{need}**: {made} of the 144 rolls, **{}**",
            pct(made)
        ),
    );
    let short = content.trap_disarm().springs_short_by;
    let springs = check::ways_short_by(modifier, difficulty, short);
    says(
        &block,
        &format!(
            "falling short by {short} or more (a total of {} or less, so dice of {} or less)",
            difficulty - short,
            need - short
        ),
    );
    says(
        &block,
        &format!(
            "sets the trap off at them: {springs} rolls in 144, **{}**",
            pct(springs)
        ),
    );

    let modifier = dx_mod + top;
    let fails = 144 - check::ways(modifier, difficulty);
    assert_eq!(check::ways_short_by(modifier, difficulty, short), 0);
    says(
        &block,
        &format!(
            "At Disable device {best} they add {} and the dice need {}: only {} rolls in 144 fail ({}), and none sets the trap off",
            signed(modifier),
            difficulty - modifier,
            fails,
            pct(fails)
        ),
    );
}

#[test]
fn skills_a_thiefs_stealth() {
    use ascmearc_simulation::skills::Trained;
    use ascmearc_simulation::world::{Affinity, SkillRef, affinity, skill_roll};
    let content = content();
    let block = example("skills.md", "a thief's stealth");
    let world = run(&content, "human,thief");
    let id = content.skill_id("stealth").expect("stealth");
    let mods = Default::default();
    let learns = affinity(
        &content,
        (
            crate::balance::rig::actor(&world, world.player_id()).expect("alive"),
            world.character(),
        ),
        &mods,
        SkillRef::Skill(id),
    );
    says(
        &block,
        &format!("+{}, and every human's +{}", learns.class, learns.race),
    );
    says(&block, &format!("makes +{}", learns.total()));
    let halving = i32::from(content.skill_rolls().halving) + learns.total();
    says(&block, &format!("every {halving} points halve the marks"));
    let roll = |trained| skill_roll(&content, learns, trained);
    let mut trained = Trained {
        value: 40,
        marks: 140,
    };
    says(
        &block,
        &format!("at {} and {} marks", trained.value, trained.marks),
    );
    let first = roll(trained);
    says(
        &block,
        &format!("{} marks count as {}", first.marks, first.counted),
    );
    let dice = first.dice;
    says(
        &block,
        &format!(
            "the ladder gives `{dice}`, {} to {}",
            dice.min(),
            dice.max()
        ),
    );
    let plain = skill_roll(&content, Affinity::default(), trained);
    says(
        &block,
        &format!(
            "they would count as {}, for `{}`",
            plain.counted, plain.dice
        ),
    );
    trained.grow(dice.min(), content.skill_rolls());
    let left = trained.marks;
    says(
        &block,
        &format!("spends {} marks and leaves {left}", first.marks - left),
    );
    let second = roll(trained).dice;
    says(&block, &format!("at {} rolls `{second}`", trained.value));
}

#[test]
fn skills_a_thief_creeps_up_on_a_goblin() {
    let content = content();
    let block = example("skill-uses.md", "a thief creeps up on a goblin");
    let rules = content.surprise().notice.expect("noticing");
    let (dexterity, stealth) = (12, 17);
    says(
        &block,
        &format!("Dexterity {dexterity} and Stealth {stealth}"),
    );
    let dx = stats::modifier(dexterity);
    let hide = skill_gives(&content, "stealth", Effect::Hide, stealth);
    let (near, dark) = (rules.distance(1, false), rules.light(0, 40, false));
    let passive = dx + hide + near + dark;
    says(
        &block,
        &format!(
            "{} for Dexterity, {} for Stealth, {} for being beside it, and {} for the dark: {}",
            signed(dx),
            signed(hide),
            signed(near),
            signed(dark),
            signed(passive)
        ),
    );
    let goblin = content.creature(content.creature_id("goblin").expect("goblin"));
    let willpower = goblin.stats.score(Stat::Willpower);
    let modifier = stats::modifier(i32::from(willpower));
    says(
        &block,
        &format!("Willpower {willpower} (a {} modifier)", signed(modifier)),
    );
    let dice = rules.base + passive - modifier;
    says(
        &block,
        &format!(
            "{} + {passive} + {} = {dice} or more",
            rules.base, -modifier
        ),
    );
    let made = check::ways(modifier, rules.base + passive);
    says(
        &block,
        &format!(
            "{made} of the 144 rolls, so it notices them **{}**",
            pct(made)
        ),
    );
}

#[test]
fn sneak_attacks_an_ambush_from_waiting() {
    let content = content();
    let block = example("sneak-attacks.md", "an ambush from waiting");
    let rules = content.surprise().notice.expect("noticing");
    let (dexterity, stealth) = (12, 17);
    says(
        &block,
        &format!("Dexterity {dexterity} and Stealth {stealth}"),
    );
    let lurk: i32 = (content
        .talents()
        .id("lurk")
        .map(|id| content.talents().get(id)))
    .into_iter()
    .flat_map(|def| def.effects.iter())
    .filter_map(|e| match e {
        ascmearc_simulation::content::TalentEffect::Stealth(
            ascmearc_simulation::talent::StealthEffect::Lurk { hide },
        ) => Some(*hide),
        _ => None,
    })
    .sum();
    let dx = stats::modifier(dexterity);
    let hide = skill_gives(&content, "stealth", Effect::Hide, stealth);
    let dark = rules.light(0, 40, false);
    let passive = |cells: i32| dx + hide + rules.distance(cells, false) + dark + rules.still + lurk;
    says(
        &block,
        &format!(
            "{} for Dexterity, {} for Stealth, {} for the distance, {} for the dark, {} for \
             stillness, and {} for Lurk: {}",
            signed(dx),
            signed(hide),
            signed(rules.distance(2, false)),
            signed(dark),
            signed(rules.still),
            signed(lurk),
            signed(passive(2))
        ),
    );
    let goblin = content.creature(content.creature_id("goblin").expect("goblin"));
    let willpower = goblin.stats.score(Stat::Willpower);
    let modifier = stats::modifier(i32::from(willpower));
    says(
        &block,
        &format!("Willpower {willpower}, a {} modifier", signed(modifier)),
    );
    let dice = rules.base + passive(2) - modifier;
    says(
        &block,
        &format!(
            "{} + {} + {} = {dice} or more",
            rules.base,
            passive(2),
            -modifier
        ),
    );
    let made = check::ways(modifier, rules.base + passive(2));
    let plural = if made == 1 { "" } else { "s" };
    says(&block, &format!("{made} of the 144 roll{plural}"));
    // Its looks from 3 to 5 cells (darkvision's reach) cannot notice her.
    for cells in 3..=5 {
        assert_eq!(
            check::ways(modifier, rules.base + passive(cells)),
            0,
            "{cells}"
        );
    }
    says(&block, &format!("**{}**", pct(144 - made)));
}

#[test]
fn hearing_a_goblin_hears_a_step() {
    let content = content();
    let block = example("hearing.md", "a goblin hears a step");
    let surprise = content.surprise();
    let rules = surprise.notice.expect("noticing");
    let heard = surprise.heard.expect("hearing");
    let step = content
        .creature(content.creature_id("player").expect("player"))
        .footsteps;
    let (distance, loudness) = (rules.distance(3, false), heard.loudness(i32::from(step)));
    let passive = distance + loudness;
    says(
        &block,
        &format!(
            "0 for Dexterity, 0 for Stealth, {distance} for the distance, and {loudness} for a step's loudness of {step}"
        ),
    );
    let goblin = content.creature(content.creature_id("goblin").expect("goblin"));
    let willpower = goblin.stats.score(Stat::Willpower);
    let ears = goblin.ears.expect("it hears");
    let modifier = stats::modifier(i32::from(willpower)) + ears;
    says(
        &block,
        &format!(
            "Willpower {willpower} (a {} modifier) and ears of {ears}",
            signed(stats::modifier(i32::from(willpower)))
        ),
    );
    let needed = rules.base + passive;
    says(
        &block,
        &format!(
            "{} + {passive} + {} = {} or more",
            rules.base,
            -modifier,
            needed - modifier
        ),
    );
    let made = check::ways(modifier, needed);
    says(
        &block,
        &format!(
            "{made} of the 144 rolls, so it hears the step **{}**",
            pct(made)
        ),
    );
    let loud = check::ways(modifier, needed + heard.loud);
    says(
        &block,
        &format!(
            "on a {} or more: {loud} rolls, **{}**",
            needed + heard.loud - modifier,
            pct(loud)
        ),
    );
}

#[test]
fn mana_an_elf_wizards_mana() {
    let content = content();
    let block = example("mana.md", "an elf wizard's mana");
    let world = run(&content, "elf,wizard");
    let view = world.perception();
    let name = &world.character().expect("character").name;
    says(&block, &format!("{name}, a level 1 elf wizard"));
    let scores = view.own_scores();
    let modifier = |s: Stat| stats::modifier(i32::from(scores[s]));
    let (int, wil, pre) = (
        modifier(Stat::Intelligence),
        modifier(Stat::Willpower),
        modifier(Stat::Presence),
    );
    says(
        &block,
        &format!(
            "Intelligence {} ({}), Willpower {} ({}), and Presence {} ({})",
            scores[Stat::Intelligence],
            signed(int),
            scores[Stat::Willpower],
            signed(wil),
            scores[Stat::Presence],
            signed(pre)
        ),
    );
    let (_, race_mana) = race_hp_mana(&content, &world);
    let (_, max) = view.own_mana();
    assert_eq!(max, race_mana + int + wil + pre);
    says(
        &block,
        &format!(
            "{race_mana} (elf) + {} + {} + {} = **{max} mana**",
            int.abs(),
            wil.abs(),
            pre.abs()
        ),
    );
    assert!(
        int >= 0 && wil >= 0 && pre >= 0,
        "write a negative modifier as one"
    );
    let burning = content.spell_id("burning_hands").expect("burning hands");
    let cost = view
        .own_spell_cost(burning)
        .expect("she knows Burning hands");
    says(
        &block,
        &format!(
            "{} casts of Burning hands at {cost} mana each",
            word(max / cost)
        ),
    );

    let level = mana::level_modifier(&stats::Stats::new(scores, scores));
    let more = race_mana / 2 + level;
    says(
        &block,
        &format!(
            "half the elf's {race_mana}, plus the best of their Intelligence, Willpower, and Presence modifiers: {} + {level} = **{more} more**",
            race_mana / 2
        ),
    );
    let willpower = scores[Stat::Willpower];
    let seconds = mana::regen_seconds(willpower);
    says(
        &block,
        &format!(
            "with Willpower {willpower}, a point every 360 \u{2212} 12 × {willpower} = {seconds} seconds ({} minutes and {} seconds)",
            seconds / 60,
            seconds % 60
        ),
    );
    let fill = u32::try_from(max).expect("mana") * seconds;
    assert_eq!(
        (fill + 1800) / 3600,
        1,
        "an empty pool no longer fills in about an hour"
    );
    says(&block, "an empty pool fills in about an hour");
}

#[test]
fn enchanting_kindling_a_long_sword() {
    let content = content();
    let block = example("enchanting.md", "kindling a long sword");
    let (willpower, value) = (14, 20);
    let rules = content.enchanting();
    assert_eq!(rules.stat, Stat::Willpower);
    let skill = content.skill(rules.skill.id()).id.clone();
    says(
        &block,
        &format!("Willpower {willpower} and Enchanting {value}"),
    );
    let reach =
        skill_gives(&content, &skill, Effect::EnchantLevel, value).clamp(1, MAX_ENCHANT_LEVEL);
    let craft = skill_gives(&content, &skill, Effect::Craft, value);
    let modifier = stats::modifier(willpower) + craft;
    let recipe = |id: &str| content.recipe(content.recipes().id(id).expect("recipe"));
    let step = i32::from(rules.level_step);

    // Kindle rolls at the reach: a plain item has no item level of its own. The difficulty is
    // the strongest tier rolled's item level, here one found from 4, at most the reach.
    let kindle = recipe("kindle");
    let tier = 4;
    assert!(
        tier <= reach,
        "a tier of item level {tier} is beyond her reach"
    );
    let against = |def, level: i32| {
        ascmearc_simulation::world::enchant_difficulty(
            &content,
            def,
            u8::try_from(level).unwrap_or(0),
        )
    };
    let difficulty = against(kindle, tier);
    assert_eq!(difficulty, kindle.difficulty + tier / step);
    says(
        &block,
        &format!("their reach at Enchanting {value}: **{reach}**"),
    );
    says(
        &block,
        &format!(
            "a tier found from item level {tier}: Kindle's {}, plus {tier} ÷ {step} = {}: **{difficulty}**",
            kindle.difficulty,
            tier / step
        ),
    );
    let first = against(kindle, 1);
    says(
        &block,
        &format!("adds 1 ÷ {step} = {}: **{first}**", 1 / step),
    );
    says(
        &block,
        &format!(
            "{} for Willpower {willpower} (modifiers), {} craft bonus from Enchanting {value}: **{}**",
            signed(stats::modifier(willpower)),
            signed(craft),
            signed(modifier)
        ),
    );
    let made = check::ways(modifier, difficulty);
    says(
        &block,
        &format!(
            "The dice must reach {}: **{}**",
            difficulty - modifier,
            pct(made)
        ),
    );
    says(
        &block,
        &format!(
            "For the first tier they must reach {}: **{}**",
            first - modifier,
            pct(check::ways(modifier, first))
        ),
    );
    // Warping is failing by `warps_by` or more: her worst roll, a 2, falls short of that.
    let worst = -check::margin(2, modifier, difficulty);
    assert!(
        worst < rules.warps_by,
        "her worst roll would warp the sword"
    );
    says(
        &block,
        &format!(
            "fails by {} or more warps the item. Their worst roll, a 2, fails by {worst}, so they never warp this sword",
            rules.warps_by
        ),
    );

    // Quicken on a magic sword of a higher item level rolls at the sword's.
    let quicken = recipe("quicken");
    assert!(
        quicken.from <= value,
        "she cannot quicken at Enchanting {value}"
    );
    let level = 6;
    assert!(level > reach);
    let difficulty = against(quicken, level);
    let made = check::ways(modifier, difficulty);
    says(
        &block,
        &format!(
            "of item level {level}, above their reach, rolls at its own {level}. If its new affix comes at a tier found from item level {level}: Quicken's {} plus {}, difficulty {difficulty}, and the dice need {}, {}",
            quicken.difficulty,
            level / step,
            difficulty - modifier,
            pct(made)
        ),
    );
}

/// Hunger: a tall, heavy-set human's body.
#[test]
fn hunger_a_tall_heavy_set_human() {
    use ascmearc_simulation::body;
    let block = example("hunger.md", "a tall, heavy-set human");
    let content = content();
    let human = content
        .race("human")
        .and_then(|r| r.body)
        .expect("a human's body");
    let st = 14 + 13;
    let bulk = body::bulk(&content.races().bulk, st);
    says(&block, &format!("{} points above 20", st - 20));
    says(
        &block,
        &format!("a bulk of ×{}", super::util::factor(i64::from(bulk) / 10)),
    );
    says(
        &block,
        &format!(
            "{} × 1.86²",
            super::util::factor(i64::from(human.shape) * 10)
        ),
    );
    let mass = body::mass(human.shape, 186, bulk);
    says(&block, &format!("= {}", format_weight(mass)));
    let reference = body::reference(&content);
    says(
        &block,
        &format!("{}% of an average human's", body::pace(mass, reference)),
    );
}

/// Hunger: a day's mixed work, the reference mix.
#[test]
fn hunger_a_days_mixed_work() {
    use ascmearc_simulation::content::{Activity, IDLE};
    let block = example("hunger.md", "a day's mixed work");
    let content = content();
    let def = content.hunger();
    let of = |a| f64::from(def.activity.of(a));
    let mix = (12.0 * of(Activity::Walk)
        + 5.0 * of(Activity::Fight)
        + 2.0 * f64::from(IDLE)
        + of(Activity::Swim))
        / 20.0;
    let short = |x: f64| {
        let text = format!("{x:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    says(&block, &format!("averages ×{}", short(mix / 100.0)));
    let per_action = 6.0 * mix / 100.0 / f64::from(def.burn_seconds);
    says(
        &block,
        &format!("burns {} points an action", short(per_action)),
    );
    let bread = content.object_id("bread").map(|b| content.object(b));
    let loaf = bread.and_then(|b| b.food).expect("bread feeds").nutrition;
    let tens =
        |points: f64| super::util::thousands(((points / per_action / 10.0).round() * 10.0) as u32);
    says(
        &block,
        &format!("({loaf} points)", loaf = super::util::thousands(loaf)),
    );
    says(
        &block,
        &format!("about {} such actions", tens(f64::from(loaf))),
    );
    says(
        &block,
        &format!("({} points)", super::util::thousands(def.start as u32)),
    );
    says(
        &block,
        &format!(
            "below {}",
            super::util::thousands(def.states.not_hungry as u32)
        ),
    );
    let to_hungry = f64::from(def.start - def.states.not_hungry + 1);
    says(&block, &format!("after about {}", tens(to_hungry)));
}

/// Food: a ratfolk at 100 sapients eaten who is Weak (the craving's hunger harm).
#[test]
fn food_a_ratfolk_at_100_who_is_weak() {
    use ascmearc_simulation::talent::TalentMods;
    let block = example("food.md", "a ratfolk at 100 who is Weak");
    let content = content();
    let hunger = content.hunger();
    let rules = content.craving();
    let row = (rules.thresholds.iter())
        .find(|t| t.eaten == 100)
        .expect("the 100 row");
    let book = content.talents();
    let def = book.get(row.talent);
    let mods = TalentMods::of(&content, def.effects.iter().cloned()).hunger;
    for stat in [Stat::Strength, Stat::Dexterity] {
        says(
            &block,
            &format!("{} {}", stat_name(stat), 14 + mods.harm(hunger.weak[stat])),
        );
        assert_eq!(hunger.weak[stat], -1, "a human loses 1");
    }
    says(&block, "would lose only 1 of each");
    says(
        &block,
        &format!(
            "faint on {}% of turns",
            mods.harm(i32::from(hunger.faint.chance))
        ),
    );
}

#[test]
fn piety_a_priest_of_the_mynster() {
    use ascmearc_simulation::content::Standing;
    use ascmearc_simulation::piety::Deed;
    let content = content();
    let block = example("piety.md", "a priest of the Mynster");
    let rules = content.piety();
    // Every score starts at 0 (no class starts with a vow).
    let start = 0;
    let favoured = rules.band(Standing::Favoured).from;
    let mynster = content.faiths().id("mynster").expect("the Mynster");
    let worth = (rules.table(mynster).expect("a table")).worth(Deed::Consecrated);
    let away = favoured - start;
    says(&block, &format!("starts at {start}"));
    says(&block, &format!("from {favoured}: {away} points away"));
    says(&block, &format!("is worth {worth} to the Mynster"));
    let n = away / worth;
    let n = if n <= 10 {
        word(n).to_string()
    } else {
        n.to_string()
    };
    says(&block, &format!("so {n} consecrations"));
}

#[test]
fn piety_a_warrior_who_sins() {
    use ascmearc_simulation::content::Standing;
    use ascmearc_simulation::piety::{Deed, Piety};
    let content = content();
    let block = example("piety.md", "a warrior who sins");
    let rules = content.piety();
    let start = 0;
    let mynster = rules.table(content.faiths().id("mynster").expect("the Mynster"));
    let table = mynster.expect("a table");
    let sin = table.worth(Deed::AteSapient);
    let good = table.worth(Deed::Consecrated);
    let fallen = rules.moved(Piety::new(start), sin);
    assert_eq!(rules.standing(fallen.value()), Standing::Unheard);
    let mut score = fallen;
    let mut times = 0;
    while rules.standing(score.value()) == Standing::Unheard {
        score = rules.moved(score, good);
        times += 1;
    }
    says(&block, &format!("starts at {start}"));
    says(&block, &format!("the Mynster counts {sin}"));
    says(
        &block,
        &format!(
            "{} consecrations",
            ascmearc_simulation::text::capitalized(&word(times))
        ),
    );
    says(&block, &format!("worth {good} each"));
    says(&block, &format!("bring them to {}", score.value()));
}

#[test]
fn piety_a_warrior_who_worships() {
    use ascmearc_simulation::content::Standing;
    use ascmearc_simulation::piety::{Deed, Piety};
    let content = content();
    let block = example("piety.md", "a warrior who worships");
    let rules = content.piety();
    let worship = rules.worship.expect("[worship]");
    let start = 0;
    let mynster = rules.table(content.faiths().id("mynster").expect("the Mynster"));
    let sin = mynster.expect("a table").worth(Deed::AteSapient);
    let mut score = rules.moved(Piety::new(start), sin);
    assert_eq!(rules.standing(score.value()), Standing::Unheard);
    let mut days = 0;
    while rules.standing(score.value()) == Standing::Unheard {
        let gain = worship.piety.min(worship.cap - score.value());
        score = rules.moved(score, gain);
        days += 1;
    }
    says(&block, &format!("starts at {start}"));
    says(&block, &format!("the Mynster counts {sin}"));
    says(&block, &format!("for {} each time", worship.piety));
    says(&block, &format!("After {} days", word(days)));
    says(&block, &format!("stand at {}", score.value()));
}

#[test]
fn altars_a_dwarfs_offering() {
    use ascmearc_simulation::object::Stack;
    let content = content();
    let block = example("altars-forges-springs.md", "a dwarf's offering");
    let rules = content.piety();
    let sacrifice = rules.sacrifice.as_ref().expect("[sacrifice]");
    let spark = rules.table(content.faiths().id("spark").expect("the Spark"));
    let offerings = &spark.expect("a table").offerings;
    let object = |id: &str| content.object_id(id).expect(id);
    let sword = Stack::new(object("long_sword"), 1);
    let copper = Stack::new(object("copper_coin"), 300);
    let rings = content.item_class_id("rings").expect("rings");
    let ring = (content.object_defs().iter().position(|o| o.class == rings))
        .map(|i| Stack::new(ascmearc_simulation::content::ObjectId(i as u16), 1))
        .expect("a ring");
    assert_eq!(
        offerings.for_stack(&content, &ring),
        None,
        "the ring is left"
    );
    let gold = |s: &Stack| sacrifice.worth(&content, s) / 100;
    let worth: u64 = [&sword, &copper]
        .iter()
        .map(|s| {
            sacrifice.worth(&content, s)
                * u64::from(offerings.for_stack(&content, s).expect("taken"))
        })
        .sum();
    let piety = sacrifice.piety(worth, rules.most);
    says(&block, &format!("the sword, worth {} gold", gold(&sword)));
    says(&block, &format!("the coins, worth {}", gold(&copper)));
    says(
        &block,
        &format!("The {} gold buys {piety} piety", worth / 10_000),
    );
    says(&block, &format!("eases {} strain", sacrifice.eased(piety)));
}

#[test]
fn altars_the_howls_due() {
    let content = content();
    let block = example("altars-forges-springs.md", "the Howl's due");
    let rules = content.piety();
    let sacrifice = rules.sacrifice.as_ref().expect("[sacrifice]");
    let howl = rules.table(content.faiths().id("howl").expect("the Howl"));
    let kobold = content.creature_id("kobold").expect("a kobold");
    let share = (howl.expect("a table").offerings)
        .for_living(&content, kobold)
        .expect("the Howl takes it");
    let alive = sacrifice.living_worth(content.creature(kobold).level);
    let worth = alive * u64::from(share);
    let piety = sacrifice.piety(worth, rules.most);
    says(
        &block,
        &format!("A kobold is level {}", content.creature(kobold).level),
    );
    says(&block, &format!("worth {} gold alive", alive / 100));
    says(&block, &format!("living at {share} %"));
    says(
        &block,
        &format!("{} gold, which buys {piety} piety", worth / 10_000),
    );
}

#[test]
fn prayer_a_new_converts_first_prayers() {
    use ascmearc_simulation::content::Standing;
    let content = content();
    let block = example("prayer.md", "a new convert's first prayers");
    let rules = content.prayer();
    let piety = content.piety();
    // A convert's score starts at 0 (no class starts with a vow).
    let start = 0;
    let price = rules.price.at(start);
    let after = start - price;
    assert_eq!(piety.standing(after), Standing::Unheard);
    let half = (price * i32::from(rules.place.own) + 99) / 100;
    says(&block, &format!("faith at {start} piety"));
    says(
        &block,
        &format!("costs {price}, so they stand at {}", signed(after)),
    );
    says(&block, "Unheard");
    says(
        &block,
        &format!(
            "would have cost {half}, leaving them at {}",
            signed(start - half)
        ),
    );
}

/// The percent of talent `id`'s faith effect that `pick` reads.
fn faith_percent(
    content: &Content,
    id: &str,
    pick: fn(&ascmearc_simulation::talent::FaithEffect) -> Option<u16>,
) -> i32 {
    let book = content.talents();
    let def = book.get(book.id(id).expect(id));
    (def.effects.iter())
        .find_map(|e| match e {
            ascmearc_simulation::content::TalentEffect::Faith(effect) => pick(effect),
            _ => None,
        })
        .map(i32::from)
        .expect("its percent")
}

#[test]
fn prayer_an_ordained_priests_first_prayer() {
    use ascmearc_simulation::talent::FaithEffect;
    let content = content();
    let block = example("prayer.md", "an ordained priest's first prayer");
    let rules = content.prayer();
    let ordained = faith_percent(&content, "ordained", |e| match e {
        FaithEffect::PrayerPrice { percent } => Some(*percent),
        _ => None,
    });
    let start = 0;
    let whole = rules.price.at(start);
    let price = |place: i32| (whole * place * ordained + 9_999) / 10_000;
    let (away, altar) = (price(100), price(i32::from(rules.place.own)));
    says(&block, &format!("faith at {start}"));
    says(
        &block,
        &format!(
            "costs {away}, not {whole}, so they stand at {}",
            signed(start - away)
        ),
    );
    says(
        &block,
        &format!(
            "would have cost {altar}, leaving them at {}",
            signed(start - altar)
        ),
    );
}

#[test]
fn piety_a_paladin_of_the_mynster() {
    use ascmearc_simulation::piety::Deed;
    use ascmearc_simulation::talent::FaithEffect;
    let content = content();
    let block = example("piety.md", "a paladin of the Mynster");
    let rules = content.piety();
    let anointed = faith_percent(&content, "anointed", |e| match e {
        FaithEffect::PietyGain { percent } => Some(*percent),
        _ => None,
    });
    let grown = |gain: i32| gain + gain * anointed / 100;
    let table = rules.table(content.faiths().id("mynster").expect("the Mynster"));
    let table = table.expect("a table");
    let consecrate = table.worth(Deed::Consecrated);
    let worship = rules.worship.expect("[worship]").piety;
    let sacrifice = rules.sacrifice.as_ref().expect("[sacrifice]");
    let offered = sacrifice.piety(100 * 100 * 100, rules.most);
    let peace = table.worth(Deed::MadePeace);
    assert_eq!(grown(peace), peace, "the story holds");
    says(&block, "starts at 0");
    says(
        &block,
        &format!(
            "worth {consecrate} to the Mynster, brings them {}",
            grown(consecrate)
        ),
    );
    says(
        &block,
        &format!("brings {} a day instead of {worship}", grown(worship)),
    );
    says(
        &block,
        &format!("which buy {offered} piety, bring them {}", grown(offered)),
    );
    says(
        &block,
        &format!("A deed worth {peace}, such as making peace"),
    );
    says(&block, &format!("still brings {peace}."));
}

#[test]
fn fire_a_tree_in_the_rain() {
    use ascmearc_simulation::weather::Weather;
    let content = content();
    let block = example("fire.md", "a tree in the rain");
    let burn = |id: &str| {
        let t = content.terrain_id(id).expect(id);
        content.terrain(t).burn.expect("burns")
    };
    let (grass, tree) = (burn("grass"), burn("tree"));
    let wait = grass.catch.under(Weather::Rain);
    assert!(wait <= tree.burns && wait > grass.burns, "the story holds");
    says(&block, &format!("needs {wait} seconds next to fire"));
    says(&block, &format!("the tree burns for {}", tree.burns));
    says(&block, &format!("catches after {wait} seconds"));
    says(&block, &format!("burns for {}.", grass.burns));
    says(
        &block,
        &format!("only those {} seconds, short of its {wait}", grass.burns),
    );
}

#[test]
fn weather_a_day_of_heavy_snow() {
    use ascmearc_simulation::snow::{self, Pack, TICKS_PER_HOUR};
    use ascmearc_simulation::temperature::Temperature;
    use ascmearc_simulation::weather::Weather;
    let content = content();
    let block = example("weather.md", "a day of heavy snow");
    let def = content.climate().snow().expect("snow");
    let fell = snow::falls(Weather::HeavyRain, def);
    let mut pack = Pack::default();
    for _ in 0..24 * TICKS_PER_HOUR {
        pack = snow::tick(pack, Temperature::degrees(-5), fell, def);
    }
    let tenths = |um: u32| format!("{}.{}", um / 1000, um % 1000 / 100);
    says(
        &block,
        &format!("It brings {} mm of water", tenths(pack.water)),
    );
    let as_fell = pack.water * 1000 / u32::from(def.fresh) / 10;
    says(
        &block,
        &format!("{} cm of snow as it falls", tenths(as_fell)),
    );
    says(
        &block,
        &format!(
            "by the end of the day it is {} cm deep",
            pack.depth() / 10_000
        ),
    );
}

#[test]
fn saving_a_score() {
    let content = content();
    let block = example("saving.md", "a score");
    let rules = content.experience().score();
    let ordgar = content.creature_id("ordgar").expect("Ordgar");
    let level = u32::from(content.creature(ordgar).level);
    let (danger, kinds, average, quests) = (20, 40, 8, 3);
    assert!(danger <= rules.danger_cap, "the story holds");
    says(&block, &format!("Ordgar (level {level}) among them"));
    let total = danger * rules.danger
        + level * rules.unique
        + kinds * average * rules.first_kill
        + quests * rules.quest;
    says(
        &block,
        &format!(
            "{danger} × {} + {level} × {} + {kinds} × {average} + {quests} × {} = {total}.",
            rules.danger, rules.unique, rules.quest
        ),
    );
    assert_eq!(rules.first_kill, 1, "the box leaves out a first kill's × 1");
}

#[test]
fn rage_a_berserker_takes_a_heavy_blow() {
    let content = content();
    let block = example("rage.md", "a berserker takes a heavy blow");
    let rules = content.rage_rules();
    let (max, willpower, blow) = (33, 12, 11);
    assert!(
        rules.big(blow, max) && !rules.big(blow - 1, max),
        "the story holds"
    );
    says(&block, &format!("with {max} hit points at most"));
    let modifier = stats::modifier(willpower);
    says(
        &block,
        &format!(
            "Willpower {willpower} ({}) is hit for {blow}",
            signed(modifier)
        ),
    );
    says(&block, &format!("a third of {max}"));
    let difficulty = rules.difficulty;
    let made = check::ways(modifier, difficulty);
    says(
        &block,
        &format!(
            "come to {} or more ({difficulty} \u{2212} {modifier}): {made} of the 144 rolls, **{}**",
            difficulty - modifier,
            pct(made)
        ),
    );
    says(
        &block,
        &format!("other {}, **{}**", 144 - made, pct(144 - made)),
    );
    says(&block, &format!("A blow of {} would", blow - 1));
}

#[test]
fn rage_a_berserker_the_howl_has_blessed() {
    use ascmearc_simulation::content::{PietyRules, Standing, TalentEffect};
    use ascmearc_simulation::talent::MartialEffect;
    let content = content();
    let block = example("rage.md", "a berserker the Howl has blessed");
    let talents = content.talents();
    let howl = content.faiths().id("howl").expect("the Howl");
    // Every Howl gift of Blessed or below, each by the stages of rage it carries.
    let stages: u16 = (content.faith(howl).gifts.iter())
        .filter(|g| !PietyRules::rises(Standing::Blessed, g.standing))
        .flat_map(|g| {
            let def = talents.get(talents.id(&g.talent).expect("a gift's talent"));
            def.effects.iter().filter_map(|e| match e {
                TalentEffect::Martial(MartialEffect::Rage { stages, .. }) => Some(*stages),
                _ => None,
            })
        })
        .sum();
    says(&block, &format!("rages with {stages} stages"));
    let raging = content.status(content.status_id("raging").expect("Raging"));
    let by = raging.penalty_at(1).expect("Raging raises");
    let times = raging.penalty_times(stages);
    let at = |stat: Stat| i32::from(by[stat]) * times;
    says(
        &block,
        &format!(
            "Strength {}, Toughness {} and Intelligence {}",
            signed(at(Stat::Strength)),
            signed(at(Stat::Toughness)),
            signed(at(Stat::Intelligence))
        ),
    );
}

#[test]
fn rage_a_berserker_in_the_bear_shirt() {
    use ascmearc_simulation::content::{Power, TalentEffect};
    use ascmearc_simulation::talent::MartialEffect;
    let content = content();
    let block = example("rage.md", "a berserker in the bear-shirt");
    let talents = content.talents();
    let rage = talents.get(talents.id("rage").expect("the Rage talent"));
    let own: u16 = (rage.effects.iter())
        .filter_map(|e| match e {
            TalentEffect::Martial(MartialEffect::Rage { stages, .. }) => Some(*stages),
            _ => None,
        })
        .sum();
    let cloak = match content.unique("beornhama").and_then(|u| u.power.as_ref()) {
        Some(Power::Wakes { stages, .. }) => *stages,
        _ => panic!("Beornhama's Wakes power"),
    };
    let stages = own + cloak;
    says(&block, &format!("flies into a rage with {stages} stages"));
    let raging = content.status(content.status_id("raging").expect("Raging"));
    let by = raging.penalty_at(1).expect("Raging raises");
    let times = raging.penalty_times(stages);
    let at = |stat: Stat| i32::from(by[stat]) * times;
    says(
        &block,
        &format!(
            "Strength {}, Toughness {} and Intelligence {}",
            signed(at(Stat::Strength)),
            signed(at(Stat::Toughness)),
            signed(at(Stat::Intelligence))
        ),
    );
    let more = content.blood().rage_stage * u32::from(stages);
    says(&block, &format!("spills {more}% more blood"));
}

#[test]
fn spellcasting_a_paladins_kit() {
    let content = content();
    let block = example("spellcasting.md", "a paladin's kit");
    let world = run(&content, "human,paladin");
    let view = world.perception();
    let rules = content.spell_rules().somatic.as_ref().expect("[somatic]");
    let table = content.weapon_skills();
    let mut tenths = 0;
    let mut eased = 0;
    let mut grams = 0;
    let mut hinders = Vec::new();
    for (object, said) in [
        ("leather_jerkin", "hardened leather jerkin"),
        ("iron_helm", "iron helm"),
        ("gauntlets", "gauntlets"),
        ("small_shield", "small shield"),
    ] {
        let id = content.object_id(object).expect(object);
        let worn = view
            .equipment()
            .items()
            .map(|(_, i)| &view.inventory()[i])
            .find(|s| s.object == id)
            .unwrap_or_else(|| panic!("the paladin wears a {object}"));
        assert!(rules.hinders(content.object(id)), "{object}");
        let weight = worn.weight(&content);
        grams += weight;
        tenths += rules.share(weight);
        // Its armour skill's ease at the paladin's start (`world/magic/hindrance.rs`).
        let skill = content.object(id).armour_skill.expect("an armour skill");
        let hinder = table
            .benefit(skill, view.own_weapon_skills().value(skill))
            .hinder;
        eased += rules.share(weight) * u64::from(100 - hinder);
        hinders.push((table.skill(skill).id.clone(), hinder));
        says(&block, &format!("{said} ({})", format_weight(weight)));
    }
    let hindrance = u32::try_from(tenths / 10).expect("a percent");
    says(
        &block,
        &format!("{}, a hindrance of {hindrance} %", format_weight(grams)),
    );
    let percent = |skill: &str| {
        let found = hinders.iter().find(|(id, _)| id == skill);
        found.map(|h| h.1).expect(skill)
    };
    let (light, heavy) = (percent("light_armour"), percent("heavy_armour"));
    let eased = u32::try_from(eased / 1000).expect("a percent");
    says(
        &block,
        &format!("take {light} % off the light pieces and {heavy} % off the gauntlets: {eased} %"),
    );
    says(&block, &format!("costs {eased} % more"));
    let spark = content.spell(content.spell_id("spark").expect("spark"));
    let miscast = content.miscast_rules();
    let harder =
        miscast.difficulty(spark.difficulty, eased, 1) - miscast.difficulty(spark.difficulty, 0, 1);
    says(&block, &format!("is {harder} harder to cast cleanly"));
    let blessing = content.spell(content.spell_id("blessing").expect("blessing"));
    assert!(
        !(blessing.components).contains(&ascmearc_simulation::content::Component::Somatic),
        "Blessing is words alone"
    );
    says(&block, "Blessing, words alone, costs the same");
    assert!(hindrance >= rules.grip_at);
    says(
        &block,
        &format!("At {hindrance} %, counted before the ease"),
    );
    let battle = (content.weapon_skills().id("battle_caster")).expect("Battle caster");
    assert!(view.own_styles_in_use().contains(&battle));
    says(&block, "is a Battle caster's");
}

#[test]
fn weapon_skills_a_warriors_long_blades() {
    use ascmearc_simulation::skills::Trained;
    use ascmearc_simulation::world::{SkillRef, affinity, skill_roll};
    let content = content();
    let block = example("weapon-skills.md", "a warrior's long blades");
    let table = content.weapon_skills();
    let id = table.id("long_blades").expect("long blades");
    let (value, marks) = (55, 200);
    says(&block, &format!("long blades at {value}"));
    says(&block, &format!("{marks} marks"));

    // A hit's marks.
    let (earned, worth) = (
        (table.marks().expect("marks")).earned(true, 5, u16::from(value)),
        table.worth(id),
    );
    says(&block, &format!("level 5 or more it earns {earned} marks"));
    let chance = earned * worth;
    assert!(chance < 100, "less than a mark for certain");
    says(
        &block,
        &format!("count at {worth}%: the hit is a {chance}% chance"),
    );

    // Their level's roll: the ladder's step of what the marks count as by their affinity.
    let world = run(&content, "human,warrior");
    let mods = Default::default();
    let learns = affinity(
        &content,
        (
            crate::balance::rig::actor(&world, world.player_id()).expect("alive"),
            world.character(),
        ),
        &mods,
        SkillRef::Weapon(id),
    );
    says(
        &block,
        &format!("+{}, a human's +{}", learns.class, learns.race),
    );
    says(&block, &format!("+{} in all", learns.total()));
    let halving = i32::from(content.skill_rolls().halving) + learns.total();
    says(&block, &format!("every {halving} points of value halve"));
    let roll = |value, marks| skill_roll(&content, learns, Trained { value, marks });
    let first = roll(value, marks);
    let (counted, dice) = (first.counted, first.dice);
    says(&block, &format!("their {marks} marks count as {counted}"));
    let ladder = content.ladder();
    let at = ladder.marks[ladder.step(counted)];
    says(&block, &format!("past the ladder's {at}"));
    says(
        &block,
        &format!(
            "the ladder gives `{dice}`, {} to {}",
            dice.min(),
            dice.max()
        ),
    );

    // Half of the marks are spent, and the next roll is smaller.
    let mut after = Trained { value, marks };
    after.grow(dice.min(), content.skill_rolls());
    says(&block, &format!("{} are left", after.marks));
    let second = roll(after.value, after.marks);
    says(
        &block,
        &format!("at {} rolls `{}`", after.value, second.dice),
    );
}

/// What a loose `gem` of `size` and `cut` is worth, and what spell `spell` asks a gem be worth.
fn gem_worth(content: &Content, gem: &str, size: &str, cut: &str) -> u32 {
    let gems = content.gems();
    let material = content.material(content.material_id(gem).expect(gem));
    let cutting = ascmearc_simulation::content::Cutting {
        size: gems.size_id(size).expect(size),
        cut: gems.cut_id(cut).expect(cut),
    };
    gems.value(material.gem.as_ref().expect("a gem"), cutting)
}

/// The least worth spell `spell` asks of a gem (its `material`).
fn gem_asked(content: &Content, spell: &str) -> u32 {
    let def = content.spell(content.spell_id(spell).expect(spell));
    match def.material {
        Some(ascmearc_simulation::content::SpellMaterial::Gem(worth)) => worth,
        other => panic!("{spell} asks for {other:?}"),
    }
}

#[test]
fn spellcasting_the_cheapest_gem_goes() {
    let content = content();
    let block = example("spellcasting.md", "the cheapest gem goes");
    let asked = gem_asked(&content, "sunfire");
    says(
        &block,
        &format!("Sunfire (a gem worth at least {asked} gold)"),
    );
    let ruby = gem_worth(&content, "ruby", "medium", "fair");
    let large = gem_worth(&content, "garnet", "large", "fair");
    let small = gem_worth(&content, "garnet", "small", "fair");
    says(&block, &format!("a medium ruby (300 × 4 = {ruby})"));
    says(&block, &format!("a large garnet (60 × 15 = {large})"));
    says(&block, &format!("a small garnet ({small})"));
    assert!(small < asked && asked <= large && large < ruby);
}

#[test]
fn gems_a_cut_that_makes_a_gem_worth_a_spell() {
    let content = content();
    let block = example("gems.md", "a cut that makes a gem worth a spell");
    let uncut = gem_worth(&content, "topaz", "small", "uncut");
    let fair = gem_worth(&content, "topaz", "small", "fair");
    let chain = gem_asked(&content, "chain_lightning");
    says(&block, &format!("120 × 1 × 0.25 = {uncut} gold"));
    says(
        &block,
        &format!("Cut fair it is worth {fair}, enough for Chain lightning ({chain})"),
    );
    assert!(fair >= chain && uncut < chain);
    let uncut = gem_worth(&content, "heliodor", "medium", "uncut");
    let fair = gem_worth(&content, "heliodor", "medium", "fair");
    let fine = gem_worth(&content, "heliodor", "medium", "fine");
    let elements = gem_asked(&content, "call_the_elements");
    let sunfire = gem_asked(&content, "sunfire");
    says(&block, &format!("(110 × 4 × 0.25 = {uncut})"));
    says(
        &block,
        &format!("cut fair is worth {fair}, enough for Call the elements ({elements})"),
    );
    says(
        &block,
        &format!("it is worth {fine}, enough for Sunfire ({sunfire})"),
    );
    assert!(fair >= elements && fair < sunfire && fine >= sunfire);
}

#[test]
fn spell_types_spark_in_a_pool() {
    let content = content();
    let block = example("spell-types.md", "Spark in a pool");
    let kind = content.damage_type_id("electricity");
    let rules = content.spell_type(kind).expect("electricity's rule");
    let reach = i32::from(rules.conducts.expect("water carries it"));
    let still = content.terrain_id("water").expect("still water");
    let cost = i32::from(content.terrain(still).conducts.expect("it conducts"));
    let (rolled, spent) = (5, 2 * cost);
    says(&block, &format!("{cost} + {cost} = {spent} of the {reach}"));
    says(
        &block,
        &format!(
            "{rolled} × ({reach} − {spent}) / {reach} = {}",
            rolled * (reach - spent) / reach
        ),
    );
}

#[test]
fn magic_landing_on_an_ogre() {
    let content = content();
    let block = example("magic.md", "landing on an ogre");
    let percent = content
        .tuning()
        .teleport
        .expect("the rule")
        .collision_percent;
    let lose = |max: i32| (max * i32::from(percent) + 99) / 100;
    says(&block, "You have 45 hit points at most");
    says(&block, "an ogre with 90 at most");
    says(
        &block,
        &format!("each of you loses {percent}% of its own maximum"),
    );
    says(
        &block,
        &format!("you lose {}, the ogre {}", lose(45), lose(90)),
    );
}
