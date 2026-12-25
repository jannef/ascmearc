//! Combat: weapons, missile weapons, ammunition, armour, stances, the 2d12
//! odds and what adds to them, Protection's soak, hit points, and regeneration.

use super::objects::goes_on;
use super::order;
use super::util::{Term, anchored, at_normal_pace, capital, percent_of, signed};
use super::util::{time_words, word};
use ascmearc_simulation::combat;
use ascmearc_simulation::content::{ActionKind, BASE_TURN, Content, Grip, ItemKind, Role, price};
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::item_parts::ItemPart;
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::talent::OffenceEffect;
use ascmearc_simulation::text::and_list;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("weapons.md", weapons),
    ("weapon-handling.md", weapon_handling),
    ("finesse-weapons.md", finesse_weapons),
    ("light-weapons.md", light_weapons),
    ("launchers.md", launchers),
    ("shot-distance.md", shot_distance),
    ("ammunition.md", ammunition),
    ("armour.md", armour),
    ("shield-slowness.md", shield_slowness),
    ("piercing.md", piercing),
    ("protection.md", protection),
    ("stances.md", stances),
    ("to-hit.md", to_hit),
    ("hit-chances.md", hit_chances),
    ("threats.md", threats),
    ("hit-points.md", hit_points),
    ("health.md", health),
    ("regeneration.md", regeneration),
];

/// The natural rolls of a threat range: `22–24`, or `24` alone.
pub(super) fn threat_range(threat: u8) -> String {
    if i32::from(threat) >= combat::HIGHEST {
        combat::HIGHEST.to_string()
    } else {
        format!("{threat}–{}", combat::HIGHEST)
    }
}

/// The weapons and missile weapons: their damage dice, critical (threat range and multiplier),
/// tier, and the time a blow or a shot takes, as made and the quickest and slowest of the
/// materials it may be made of; how they are held is [`weapon_handling`]. Rules from
/// data, nothing about who wields them.
pub(super) fn weapons(content: &Content) -> String {
    let mut out = String::from(
        "| Weapon | Damage | Critical | Tier | A blow or shot takes |\n\
         |---|:---:|:---:|---|---|\n",
    );
    for (id, o) in order::objects(content) {
        let Some(attack) = &o.attack else { continue };
        let tier = o.tier.map_or("-".to_string(), |t| capital(t.id()));
        let takes = |cost: u32| at_normal_pace(price(cost, BASE_TURN));
        let time = match o.attack_cost {
            Some(cost) => {
                let costs: Vec<u32> = (o.made_of(0).iter())
                    .filter_map(|&m| {
                        let made = ItemPart::material(content, None, m);
                        Stack::one(id).with_parts(vec![made]).attack_cost(content)
                    })
                    .collect();
                let (low, high) = (costs.iter().min(), costs.iter().max());
                match (low, high) {
                    (Some(&low), Some(&high)) if low != high => format!(
                        "{} ({} to {} by material)",
                        takes(cost),
                        takes(low).trim_end_matches(" seconds"),
                        takes(high)
                    ),
                    _ => takes(cost),
                }
            }
            None => "-".to_string(),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {}, ×{} | {tier} | {time} |",
            capital(&o.name),
            attack.damage,
            threat_range(attack.threat),
            attack.crit,
        );
    }
    // What bare hands, a throw, a bash, and a kick cost: their skill's own, else their action's.
    let skills = content.weapon_skills();
    let costs = content.action_costs();
    let own = |role, action| {
        (skills.of_role(role))
            .and_then(|id| skills.skill(id).attack_cost)
            .unwrap_or_else(|| costs.cost(action))
    };
    let takes = |cost: u32| at_normal_pace(price(cost, BASE_TURN));
    let _ = writeln!(
        out,
        "\nBare hands: {} (plus your Strength, as every blow), critical on {}, ×{}; a blow takes \
         {}, a kick {}.",
        bare_hands(content),
        threat_range(combat::DEFAULT_THREAT),
        combat::DEFAULT_CRIT,
        takes(own(Role::Unarmed, ActionKind::Melee)),
        takes(costs.cost(ActionKind::Kick)),
    );
    let _ = writeln!(
        out,
        "\nThrowing a weapon made for it (one with a range below) takes {}, whatever its tier; \
         throwing anything else takes {}. A shield bash takes {}.",
        takes(own(Role::Thrown, ActionKind::Throw)),
        takes(costs.cost(ActionKind::Throw)),
        takes(own(Role::ShieldBash, ActionKind::Melee)),
    );
    out
}

/// Each weapon's handling (apart from [`weapons`]' blows): its weapon skill, where it is
/// held (and whether it shoots), how far it is thrown, and the rarer extras, its parry bonus and
/// the Strength a bow needs.
pub(super) fn weapon_handling(content: &Content) -> String {
    let mut out = String::from(
        "| Weapon | Weapon skill | Held | Thrown | Parry, Strength needed |\n\
         |---|---|---|:---:|---|\n",
    );
    for (id, o) in order::objects(content) {
        let Some(attack) = &o.attack else { continue };
        let mut extras = Vec::new();
        if o.parry > 0 {
            extras.push(format!("parry +{}", o.parry));
        }
        if let Some(s) = attack.strength {
            extras.push(format!("needs Strength {s}"));
        }
        let extras = match extras.is_empty() {
            true => "-".to_string(),
            false => extras.join(", "),
        };
        let held = if o.launches.is_some() {
            format!("{}, shoots", goes_on(content, id).to_lowercase())
        } else {
            goes_on(content, id).to_lowercase()
        };
        let thrown = match o.range {
            Some(range) if o.is_thrown() => format!("{range} cells"),
            _ => "-".into(),
        };
        let skill = (o.skill).map_or("-".to_string(), |id| {
            content.weapon_skills().skill(id).name.clone()
        });
        let _ = writeln!(
            out,
            "| {} | {skill} | {held} | {thrown} | {extras} |",
            capital(&o.name),
        );
    }
    out
}

/// The light weapons, in name order, as a sentence: "The light weapons are the dagger, ... and
/// the stiletto." (`light_weapon`).
pub(super) fn light_weapons(content: &Content) -> String {
    let mut names: Vec<&str> = (order::objects(content).into_iter())
        .filter(|(_, o)| o.light_weapon)
        .map(|(_, o)| o.name.as_str())
        .collect();
    names.sort_unstable();
    let the: Vec<String> = names.iter().map(|n| format!("the {n}")).collect();
    match the.as_slice() {
        [] => "No weapon is light.\n".into(),
        [one] => format!("The one light weapon is {one}.\n"),
        many => format!("The light weapons are {}.\n", and_list(many)),
    }
}

/// The finesse weapons, in name order, as a sentence (`finesse`).
pub(super) fn finesse_weapons(content: &Content) -> String {
    let mut names: Vec<&str> = (order::objects(content).into_iter())
        .filter(|(_, o)| o.attack.is_some_and(|attack| attack.finesse))
        .map(|(_, o)| o.name.as_str())
        .collect();
    names.sort_unstable();
    let the: Vec<String> = names.iter().map(|n| format!("the {n}")).collect();
    match the.as_slice() {
        [] => "No weapon is a finesse weapon.\n".into(),
        [one] => format!("The one finesse weapon is {one}.\n"),
        many => format!("The finesse weapons are {}.\n", and_list(many)),
    }
}

/// Shots by distance (`data/ranged.toml`): each penalty, then where each missile weapon's bands
/// begin along a straight line.
pub(super) fn shot_distance(content: &Content) -> String {
    let rules = content.ranged();
    let mut out = String::from("| Target | To hit |\n|---|:---:|\n");
    let _ = writeln!(out, "| Beside the shooter | {:+} |", rules.adjacent);
    for band in &rules.bands {
        let _ = writeln!(
            out,
            "| Beyond {} % of the range | {:+} |",
            band.beyond, band.to_hit
        );
    }
    out.push_str("\n| Missile weapon | Range |");
    for band in &rules.bands {
        let _ = write!(out, " {:+} from |", band.to_hit);
    }
    out.push_str("\n|---|:---:|");
    out.push_str(&":---:|".repeat(rules.bands.len()));
    out.push('\n');
    let from = Pos::new(0, 0);
    for (_, o) in order::objects(content) {
        let (Some(range), Some(_)) = (o.range, &o.launches) else {
            continue;
        };
        let _ = write!(out, "| {} | {range} cells |", capital(&o.name));
        for band in &rules.bands {
            // The first cell along a row, past the neighbour, that pays this band.
            let first =
                (2..=range).find(|&d| rules.to_hit_at(range, from, Pos::new(d, 0)) == band.to_hit);
            let _ = write!(
                out,
                " {} |",
                first.map_or("-".to_string(), |d| format!("{d} cells"))
            );
        }
        out.push('\n');
    }
    out
}

/// What a launcher kind of ammunition is called: every object of that kind, in the plural, in
/// name order ("arrows, flaming arrows").
fn ammunition_of(content: &Content, kind: &str) -> String {
    let names: Vec<&str> = (order::objects(content).into_iter())
        .filter(|(_, o)| o.ammo.as_deref() == Some(kind))
        .map(|(_, o)| o.plural.as_str())
        .collect();
    names.join(", ")
}

/// The missile weapons (ranged combat): their damage dice, critical, the Strength a bow needs,
/// how far they shoot, what they shoot, and how long a shot takes.
pub(super) fn launchers(content: &Content) -> String {
    let mut out = String::from(
        "| Missile weapon | Damage | Critical on | Critical damage | Needs Strength | Range | \
         Shoots | A shot takes |\n|---|:---:|:---:|:---:|:---:|:---:|---|---:|\n",
    );
    let costs = content.action_costs();
    for (_, o) in order::objects(content) {
        let (Some(attack), Some(kind)) = (&o.attack, &o.launches) else {
            continue;
        };
        let strength = attack.strength.map_or("-".to_string(), |s| s.to_string());
        let mut cost = o
            .attack_cost
            .unwrap_or_else(|| costs.cost(ActionKind::Shoot));
        if o.reloads {
            cost += o
                .reload_cost
                .unwrap_or_else(|| costs.cost(ActionKind::Reload));
        }
        let takes = at_normal_pace(price(cost, BASE_TURN));
        let takes = if o.reloads {
            format!("{takes} (reloading)")
        } else {
            takes
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | ×{} | {strength} | {} cells | {} | {takes} |",
            capital(&o.name),
            attack.damage,
            threat_range(attack.threat),
            attack.crit,
            o.range.unwrap_or(0),
            capital(&ammunition_of(content, kind)),
        );
    }
    out
}

/// The ammunition (what shoots it, its chance to break on a hit, whether it burns where it
/// lands) and the throwing weapons (their damage, critical, and how far they are thrown).
pub(super) fn ammunition(content: &Content) -> String {
    let mut out = String::from(
        "| Ammunition | Shot from | Breaks on a hit | Where it lands |\n|---|---|:---:|---|\n",
    );
    let all = order::objects(content);
    for (_, o) in &all {
        let Some(kind) = &o.ammo else { continue };
        let from: Vec<&str> = (all.iter())
            .filter(|(_, l)| l.launches.as_ref() == Some(kind))
            .map(|(_, l)| l.name.as_str())
            .collect();
        let breaks = if o.breaks > 0 {
            format!("{}%", o.breaks)
        } else {
            "never".into()
        };
        let lands = match o.lit.map(|l| content.object(l)) {
            Some(lit) => match lit.burning {
                Some(burning) => format!(
                    "burns as {} for {}, lighting {} cells around",
                    lit.describe(1),
                    time_words(burning.lasts),
                    content.light(burning.light).radius
                ),
                None => "-".into(),
            },
            None => "lies there, to be picked up".into(),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {breaks} | {lands} |",
            capital(&o.name),
            capital(&from.join(", ")),
        );
    }
    out.push_str(
        "\n| Throwing weapon | Damage | Critical on | Critical damage | Range | Breaks on a hit \
         |\n|---|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for (_, o) in &all {
        let (Some(attack), Some(range), true) = (&o.attack, o.range, o.is_thrown()) else {
            continue;
        };
        let breaks = if o.breaks > 0 {
            format!("{}%", o.breaks)
        } else {
            "never".into()
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | ×{} | {range} cells | {breaks} |",
            capital(&o.name),
            attack.damage,
            threat_range(attack.threat),
            attack.crit,
        );
    }
    out
}

/// Armour and shields: what each adds to Defence, in which category, its Protection, and the
/// most Dexterity may add while it is worn. Body armour before shields before the other armour
/// (helmets, cloaks, gloves, boots: Protection only), the least Protection first, then the
/// least Defence, then by name.
pub(super) fn armour(content: &Content) -> String {
    let mut out = String::from(
        "| Armour or shield | Worn on | Defence | Category | Protection | Most Dexterity adds | \
         Bash |\n|---|---|:---:|---|:---:|:---:|:---:|\n",
    );
    let mut rows: Vec<_> = (order::objects(content).into_iter())
        .filter_map(|(id, o)| match (o.armour, o.shield, o.protection) {
            (0, 0, 0) => None,
            (0, 0, _) => Some((id, o, (2, 0), None)),
            (a, s, _) if a >= s => Some((id, o, (0, a), Some("Armour"))),
            (_, s, _) => Some((id, o, (1, s), Some("Shield"))),
        })
        .collect();
    rows.sort_by_key(|&(_, o, (group, defence), _)| {
        (group, o.protection, defence, o.name.to_lowercase())
    });
    let bonus = |n: i32| {
        if n > 0 { format!("+{n}") } else { "-".into() }
    };
    let number = |n: i32| {
        if n > 0 { n.to_string() } else { "-".into() }
    };
    for (id, o, (_, defence), category) in rows {
        let defence = if category.is_some() {
            bonus(defence)
        } else {
            "-".into()
        };
        let max_dex = o
            .max_dex
            .map_or("no limit".to_string(), |m| format!("+{m}"));
        let bash = (o.bash).map_or("-".to_string(), |a| a.damage.to_string());
        let _ = writeln!(
            out,
            "| {} | {} | {defence} | {} | {} | {max_dex} | {bash} |",
            capital(&o.name),
            goes_on(content, id).to_lowercase(),
            category.unwrap_or("-"),
            number(o.protection),
        );
    }
    out
}

/// How much each shield slows the blows and throws beside it (`[shields]`): a row per
/// shield and slowness, naming the materials that make it so, with their weight as made and the
/// slowness left at Sword and Board 0, 50, and 100. The shields by bulk, then name; the rows
/// least slow first.
pub(super) fn shield_slowness(content: &Content) -> String {
    let skills = content.weapon_skills();
    let style = skills.style_for(Grip::WeaponAndShield, &[]);
    let eases: Vec<u32> = [0, 50, 100]
        .iter()
        .map(|&v| style.map_or(0, |s| u32::from(skills.benefit(s, v).ease_shield.min(100))))
        .collect();
    let mut shields: Vec<_> = (order::objects(content).into_iter())
        .filter(|(_, o)| o.kind == Some(ItemKind::Shield))
        .collect();
    shields.sort_by_key(|(_, o)| (o.bulk, o.name.to_lowercase()));
    let kg = |grams: u32| format!("{:.1} kg", f64::from(grams) / 1000.0);
    let mut out = String::from(
        "| Shield | Made of | Weight | Slower at Sword and Board 0 / 50 / 100 |\n\
         |---|---|---|---|\n",
    );
    for (id, o) in shields {
        // Each slowness: the materials that give it and the weights they make.
        let mut rows: BTreeMap<u32, (Vec<String>, u32, u32)> = BTreeMap::new();
        for &m in o.made_of(0) {
            let stack = Stack::one(id).with_parts(vec![ItemPart::material(content, None, m)]);
            let Some(slow) = stack.shield_slow(content) else {
                continue;
            };
            let grams = u32::try_from(stack.weight(content)).unwrap_or(u32::MAX);
            let row = rows.entry(slow).or_insert((Vec::new(), u32::MAX, 0));
            row.0.push(content.material(m).name.clone());
            row.1 = row.1.min(grams);
            row.2 = row.2.max(grams);
        }
        for (slow, (mut names, low, high)) in rows {
            names.sort_unstable();
            let weight = match low == high {
                true => kg(low),
                false => format!("{} to {}", kg(low).trim_end_matches(" kg"), kg(high)),
            };
            let slower: Vec<String> = (eases.iter())
                .map(|ease| format!("{}%", slow * (100 - ease) / 100))
                .collect();
            let _ = writeln!(
                out,
                "| {} | {} | {weight} | {} |",
                capital(&o.name),
                names.join(", "),
                slower.join(" / "),
            );
        }
    }
    out
}

/// The weapons and missiles that pierce armour, with their `penetration` (how much of the
/// target's Protection each ignores), in name order, as a sentence.
pub(super) fn piercing(content: &Content) -> String {
    let mut names: Vec<(&str, i32)> = (order::objects(content).into_iter())
        .filter(|(_, o)| o.penetration > 0)
        .map(|(_, o)| (o.name.as_str(), o.penetration))
        .collect();
    names.sort_unstable();
    let the: Vec<String> = (names.iter())
        .map(|(n, p)| format!("the {n} ({p})"))
        .collect();
    let ignores = "ignoring that much of the Protection of whatever it hits";
    match the.as_slice() {
        [] => "Nothing pierces armour.\n".into(),
        [one] => format!("Only {one} pierces armour, {ignores}.\n"),
        [_, _] => format!("{} pierce armour, {ignores}.\n", capital(&and_list(&the))),
        many => format!(
            "{} pierce armour, each {ignores}.\n",
            capital(&and_list(many))
        ),
    }
}

/// What Protection takes off a hit that lands (one draw from ⌈Pv/2⌉ to Pv,
/// [`combat::soaks`]), and on average.
pub(super) fn protection(_content: &Content) -> String {
    let mut out = String::from("| Protection | A hit loses | On average |\n|:---:|:---:|:---:|\n");
    for pv in (1..=12).chain([15, 20]) {
        let soaks = combat::soaks(pv);
        let (lo, hi) = (*soaks.start(), *soaks.end());
        let range = if lo == hi {
            lo.to_string()
        } else {
            format!("{lo}–{hi}")
        };
        let average = if (lo + hi) % 2 == 0 {
            ((lo + hi) / 2).to_string()
        } else {
            format!("{}.5", (lo + hi) / 2)
        };
        let _ = writeln!(out, "| {pv} | {range} | {average} |");
    }
    out
}

/// How an attack roll works, exactly: 2d12 plus the to-hit against Defence,
/// the sure miss and hit, criticals and their limits, and every part of the to-hit and damage,
/// by kind of attack, from the rules' constants and the content.
pub(super) fn to_hit(content: &Content) -> String {
    let mut out = format!(
        "An attack rolls 2d{die} (its *natural roll*, {fumble} to {highest}) and adds its to-hit; \
         it hits when the sum is at least the target's Defence ({base} plus its bonuses). A \
         natural {fumble} always misses, a natural {sure} or better always hits ({sure_ways} of \
         the 144 rolls), however high the Defence. A natural roll in the attack's \
         threat range ({range} unless the weapon says otherwise) threatens a critical: a second \
         2d{die} plus the same to-hit against the same Defence confirms it, and the damage is \
         then rolled ×{crit} (unless the weapon says otherwise) and added up. Skill values and magic \
         widen a threat range, never past a natural {lowest}, and raise a multiplier, never past \
         ×{most}. A hit does at least 1 damage before Protection.\n\n",
        die = combat::DIE,
        fumble = combat::FUMBLE,
        highest = combat::HIGHEST,
        sure = combat::SURE_HIT,
        sure_ways = combat::hit_ways(0, 1000),
        base = combat::BASE_DEFENCE,
        range = threat_range(combat::DEFAULT_THREAT),
        crit = combat::DEFAULT_CRIT,
        lowest = combat::THREATS.start(),
        most = combat::CRITS.end(),
    );
    let two = content.weapon_skills().two_weapons();
    let stance = |what: &str| {
        let parts: Vec<String> = (content.stances().all().iter())
            .filter_map(|s| {
                let n = if what == "hit" { s.to_hit } else { s.damage };
                (n != 0).then(|| format!("{} {}", s.name, signed(n)))
            })
            .collect();
        parts.join(", ")
    };
    out.push_str(
        "| Part | A blow up close | A shot | A throw |\n|---|---|---|---|\n\
         | Stat ([Stats](stats.md)) | Strength modifier, to hit and to damage | Dexterity \
         modifier, to hit only | Dexterity modifier to hit, Strength modifier to damage |\n",
    );
    let _ = writeln!(
        out,
        "| The weapon ([below](#damage)) | its to-hit and damage dice; bare hands {} | the \
         missile weapon's to-hit and dice (its draw weight included) | the thrown weapon's |",
        bare_hands(content)
    );
    out.push_str(
        "| Strength below what a bow needs | - | \u{2212}1 to hit and \u{2212}1 damage for each \
         point short | - |\n",
    );
    let _ = writeln!(
        out,
        "| A weapon not made for throwing | - | - | {} to hit |",
        signed(combat::IMPROVISED_TO_HIT)
    );
    out.push_str(
        "| Value in the weapon skill ([table](weapon-skills.md#what-a-value-gives)) | to hit, \
         damage, critical range | the same | the same |\n\
         | Value in the fighting style ([table](fighting-styles.md#what-a-value-gives)) | the same, \
         and more | the same | the same |\n",
    );
    let _ = writeln!(
        out,
        "| A weapon in each hand | main hand {}, off hand {} to hit, less with Twin Blades | - \
         | - |",
        signed(two.main),
        signed(two.off)
    );
    out.push_str(
        "| Magic ([affixes](magic-items.md)) | the weapon's own, then what you wear and wield | \
         the bow's, the ammunition's, then what you wear | the thrown weapon's, then what you \
         wear |\n",
    );
    let _ = writeln!(
        out,
        "| Stance ([see Stances](stances.md#stances)) | to hit: {}; damage: {} | the same | the same |",
        stance("hit"),
        stance("damage")
    );
    out
}

/// The Gatekeeper gift's chance of a blow in a stance whose `gatekeeper` percent is `percent`:
/// "1 in 4", "always" (the talent's `one_in` scaled, at most always); "-" without the talent.
fn gatekeeper_chance(content: &Content, percent: u32) -> String {
    use ascmearc_simulation::content::{FreeBlowTrigger, TalentEffect};
    let book = content.talents();
    let one_in = (book.id("gatekeeper").map(|t| book.get(t).effects.iter()))
        .into_iter()
        .flatten()
        .find_map(|e| match e {
            TalentEffect::Offence(OffenceEffect::FreeBlow {
                trigger: FreeBlowTrigger::Gatekeeper,
                one_in,
            }) => *one_in,
            _ => None,
        });
    let Some(one_in) = one_in else {
        return "-".into();
    };
    let of = one_in * 100;
    if percent >= of {
        return "always".into();
    }
    let gcd = |mut a: u32, mut b: u32| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    };
    let g = gcd(percent, of);
    format!("{} in {}", percent / g, of / g)
}

/// The combat stances: what each does to the player's attacks, Defence, and speed (percent for
/// costs and noise; "-" for no change), and the Gatekeeper gift's chance in each.
pub(super) fn stances(content: &Content) -> String {
    let bonus = |n: i32| match n {
        0 => "-".to_string(),
        n if n > 0 => format!("+{n}"),
        n => format!("\u{2212}{}", -n),
    };
    let percent = |n: u32| {
        if n == 100 {
            "-".to_string()
        } else {
            format!("{n}%")
        }
    };
    let mut out = String::from(
        "| Stance | To hit | Damage | Dodge | Parry | Attacks cost | Fleeing steps cost | \
         Fleeing steps' noise | Weapon marks count | Gatekeeper's blow |\n\
         |---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|:---:|\n",
    );
    for s in content.stances().all() {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            anchored(Term::Stance, &s.name, &s.name),
            bonus(s.to_hit),
            bonus(s.damage),
            bonus(s.dodge),
            bonus(s.parry),
            percent(s.attack_cost),
            percent(s.flee_cost),
            percent(s.flee_noise),
            percent(s.weapon_mark),
            gatekeeper_chance(content, s.gatekeeper),
        );
    }
    out
}

/// How often an attack hits by what its roll needs (Defence minus to-hit): the 2d12 bell.
pub(super) fn hit_chances(_content: &Content) -> String {
    let mut out = String::from("| Defence minus your bonus | You hit |\n|:---:|:---:|\n");
    for needed in [4, 6, 8, 10, 11, 12, 13, 14, 15, 16, 18, 20, 21, 22, 24] {
        let _ = writeln!(
            out,
            "| {needed} | {} |",
            percent_of(combat::hit_ways(0, needed), 144)
        );
    }
    out
}

/// How often an attack roll threatens a critical, by threat range, and how often one confirms
/// against Defence 10 at +0.
pub(super) fn threats(_content: &Content) -> String {
    let mut out = String::from(
        "| Critical on | A roll threatens | Confirmed, with no bonus against Defence 10 | Same odds as a d20 roll of |\n\
         |:---:|:---:|:---:|:---:|\n",
    );
    for (threat, dnd) in [(22, "20"), (20, "19–20"), (19, "18–20")] {
        let threatens: u32 = (threat..=combat::HIGHEST).map(combat::ways).sum();
        let hit = combat::hit_ways(0, combat::BASE_DEFENCE);
        let confirmed: u32 = (threat..=combat::HIGHEST)
            .filter(|&n| combat::hits(n, 0, combat::BASE_DEFENCE))
            .map(combat::ways)
            .sum::<u32>()
            * hit;
        let _ = writeln!(
            out,
            "| {} | {} | {} | {dnd} |",
            threat_range(threat as u8),
            percent_of(threatens, 144),
            percent_of(confirmed, 144 * 144),
        );
    }
    out
}

/// How hurt a creature looks by the hit points it has left ([`combat::Health::of`]), for two
/// maximums: the hit points of each word.
pub(super) fn health(_content: &Content) -> String {
    const OF: [i32; 2] = [60, 12];
    let runs = |max: i32| {
        let mut runs: Vec<(combat::Health, i32, i32)> = Vec::new();
        for hp in (1..=max).rev() {
            let health = combat::Health::of(hp, max);
            match runs.last_mut() {
                Some((h, low, _)) if *h == health => *low = hp,
                _ => runs.push((health, hp, hp)),
            }
        }
        runs
    };
    let mut out = format!(
        "| Looks | Of {} hit points | Of {} hit points |\n|---|:---:|:---:|\n",
        OF[0], OF[1]
    );
    let (big, small) = (runs(OF[0]), runs(OF[1]));
    for ((health, low, high), (_, small_low, small_high)) in big.into_iter().zip(small) {
        let cell = |low: i32, high: i32| {
            if low == high {
                low.to_string()
            } else {
                format!("{low}–{high}")
            }
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            word(health.word(), "Bare"),
            cell(low, high),
            cell(small_low, small_high)
        );
    }
    out
}

/// What each race adds to the hit points, and what each level up to `hp_level` adds of it
/// (half, before the Toughness modifier).
pub(super) fn hit_points(content: &Content) -> String {
    let mut out = String::from("| Race | Hit points | Each level adds |\n|---|:---:|:---:|\n");
    for r in content.races().offered() {
        let _ = writeln!(out, "| {} | {} | {} |", r.name, r.hp, r.hp / 2);
    }
    out
}

/// How long a hit point takes to come back, by Toughness ([`combat::regen_seconds`]), with the
/// formula from its constants.
pub(super) fn regeneration(_content: &Content) -> String {
    // The lowest Toughness at which a hit point comes back as fast as it ever does.
    let fastest =
        (combat::REGEN_SLOWEST - combat::REGEN_FASTEST).div_ceil(combat::REGEN_PER_TOUGHNESS) as u8;
    let mut out = String::from("| Toughness | A hit point back every |\n|:---:|---|\n");
    for toughness in [3, 6, 8, 10, 12, 14, 16, 18, 20, 22, fastest] {
        let seconds = combat::regen_seconds(toughness);
        let (m, s) = (seconds / 60, seconds % 60);
        let minutes = if m == 1 {
            "1 minute".to_string()
        } else {
            format!("{m} minutes")
        };
        let text = match s {
            0 => minutes,
            s => format!("{minutes} and {s} seconds"),
        };
        let label = if toughness == fastest {
            format!("{fastest} or more")
        } else {
            toughness.to_string()
        };
        let _ = writeln!(out, "| {label} | {text} |");
    }
    let _ = writeln!(
        out,
        "\nExactly: a hit point every max({}, {} − {} × Toughness) seconds of game time, at the \
         normal pace.",
        combat::REGEN_FASTEST,
        combat::REGEN_SLOWEST,
        combat::REGEN_PER_TOUGHNESS
    );
    out
}

/// What bare hands roll: the Unarmed skill's die untrained, and how far it grows with the value
/// ([`Benefit::die`](ascmearc_simulation::content::Benefit)); 1d3 without the curve.
fn bare_hands(content: &Content) -> String {
    let skills = content.weapon_skills();
    let die = |value| {
        let sides = (skills.of_role(Role::Unarmed)).map_or(0, |id| skills.benefit(id, value).die);
        match sides {
            0 => combat::unarmed_dice(),
            sides => ascmearc_simulation::dice::Dice::of(1, u32::from(sides)),
        }
    };
    let (low, high) = (die(0), die(ascmearc_simulation::skills::MAX_VALUE));
    if low == high {
        return low.to_string();
    }
    format!(
        "{low}, a die that grows with your [Unarmed](weapon-skills.md#what-a-value-gives) value \
         to {high}"
    )
}
