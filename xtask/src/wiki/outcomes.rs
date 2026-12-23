//! Outcome tables: what an old altar's prayer may bring, exactly,
//! and how often, per prayer and per altar, computed from `data/outcomes/dead_altar.toml`;
//! what a healing spring's drink may bring, per drink (`data/outcomes/spring.toml`); and what
//! each gamble potion may bring, per draught.

use super::util::stat_name;
use super::util::{capital, percent};
use ascmearc_simulation::content::{
    Amount, Content, Draught, Near, OutcomeDef, OutcomeEffect, OutcomeKind, OutcomeTable,
    OutcomeTier,
};
use ascmearc_simulation::magic::loot::LootGrade;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("divine-wrath.md", divine_wrath),
    ("altar-outcomes.md", altar_outcomes),
    ("altar-shares.md", altar_shares),
    ("spring-outcomes.md", spring_outcomes),
    ("potion-gambles.md", gamble_outcomes),
];

/// The old altars' table, if the content has it.
fn altar(content: &Content) -> Option<&OutcomeTable> {
    content.outcomes().get("dead_altar")
}

/// A share in percent, to two decimals.
fn share(p: f64) -> String {
    percent(p * 100.0)
}

/// What `effect` does, exactly, in words.
fn does(content: &Content, effect: &OutcomeEffect) -> String {
    let amount = |a: Amount| match a {
        Amount::Dice(d) => d.to_string(),
        Amount::Half => "half the maximum of".to_string(),
        Amount::Full => "all".to_string(),
    };
    let damage = |kind: Option<ascmearc_simulation::content::DamageTypeId>| {
        kind.map_or(String::new(), |k| format!(" {}", content.damage_type(k).id))
    };
    let mut out: Vec<String> = Vec::new();
    if let Some(heal) = effect.heal {
        out.push(format!("{} hit points back", amount(heal)));
    }
    if !effect.cure.is_empty() {
        let names: Vec<String> = (effect.cure.iter())
            .map(|&s| content.status(s).name.to_lowercase())
            .collect();
        out.push(format!("{} cured", names.join(" and ")));
    }
    if let Some(means) = &effect.cure_by {
        out.push(format!(
            "every disease (and status) cured by `{means}` cured"
        ));
    }
    if effect.mend {
        out.push("all stat damage mended, and drained points restored".into());
    }
    if let Some(mana) = effect.mana {
        out.push(format!("{} mana back", amount(mana)));
    }
    if let Some(drain) = effect.drain {
        out.push(format!("{drain} mana lost (never below 0)"));
    }
    for &(status, degrees) in &effect.status {
        let def = content.status(status);
        let lasts = def
            .eases
            .map_or(String::new(), |e| format!(", easing a degree every {e} s"));
        out.push(format!(
            "{} ({degrees} degree{}{lasts})",
            def.name,
            if degrees == 1 { "" } else { "s" }
        ));
    }
    match effect.hunger {
        0 => {}
        n if n > 0 => out.push(format!("{n} hunger state better (never past Satiated)")),
        n => out.push(format!("{} hunger state worse (never into Starving)", -n)),
    }
    if !effect.objects.is_empty() {
        let total: u32 = effect.objects.iter().map(|o| o.2).sum();
        let each: Vec<String> = (effect.objects.iter())
            .map(|&(o, count, w)| {
                let share = w * 100 / total.max(1);
                match (count.min(), count.max()) {
                    (1, 1) => format!("{} ({share}%)", content.object(o).describe(1)),
                    _ => format!("{count} {} ({share}%)", content.object(o).plural),
                }
            })
            .collect();
        out.push(format!("at the altar's foot: {}", each.join(" or ")));
    }
    if let Some(bonus) = effect.loot {
        let level = if bonus == 0 {
            "the floor's item level".to_string()
        } else {
            format!("the floor's item level + {bonus}")
        };
        let floor = match effect.rarity {
            LootGrade::Any => "",
            LootGrade::Magic => ", magic at least",
            LootGrade::Rare => ", rare (the top rarity its base allows)",
        };
        out.push(format!(
            "an item of loot at {level}{floor} at the altar's foot"
        ));
        if let Some(purse) = &effect.purse {
            out.push(format!("beside it {}", super::purses::purse_words(purse)));
        }
    }
    if let Some(reach) = effect.know_traps {
        out.push(format!("every trap within {reach} cells known"));
    }
    if effect.identify {
        out.push("one unidentified item carried identified".into());
    }
    if effect.forget {
        out.push("one identified magic item carried unidentified again".into());
    }
    if let Some(burn) = effect.burn {
        out.push(format!(
            "{}{} damage, never the last hit point (resistance counts)",
            burn.damage,
            damage(burn.kind)
        ));
    }
    if let Some(smite) = effect.smite {
        out.push(format!(
            "{}{} damage from above, which can kill (resistance counts)",
            smite.damage,
            damage(smite.kind)
        ));
    }
    if effect.lose_coins > 0 {
        out.push(format!(
            "{}% of every stack of coins carried lost",
            effect.lose_coins
        ));
    }
    if effect.snuff {
        out.push("your lantern goes out".into());
    }
    if let Some(summon) = effect.summon {
        let danger = if summon.danger == 0 {
            "the floor's danger".to_string()
        } else {
            format!("the floor's danger + {}", summon.danger)
        };
        let where_ = match summon.near {
            Near::Edge => "at the room's edge, out of view if it can be",
            Near::Feature => "beside the altar",
        };
        out.push(format!(
            "{} hostile creature(s) of {danger}, awake, {where_} (none on a level without a danger)",
            summon.count
        ));
    }
    if effect.disease {
        out.push("a random disease, the deadly ones too".into());
    }
    if let Some(disease) = effect.catch {
        out.push(format!("{} caught", content.disease(disease).name));
    }
    if let Some(wither) = effect.wither {
        out.push(format!("{wither} stat damage to a random stat"));
    }
    if let Some((stat, points)) = effect.drain_stat {
        out.push(format!(
            "{points} {} [drained](stats.md#drained-stats) for good, with no check (never below \
             the drain's floor)",
            stat_name(stat)
        ));
    }
    if effect.xp > 0 {
        out.push(format!(
            "{}% of the experience to your next level",
            effect.xp
        ));
    }
    if effect.tithe {
        out.push(
            "the most valuable stack carried (worn and wielded too, never a quest's) gone".into(),
        );
    }
    if effect.teleport {
        out.push("teleported to a random cell of the level".into());
    }
    if let Some(x) = &effect.explode {
        out.push(format!(
            "a {} of radius {} on the altar ({}{}, half at the edge) hurting everyone in it, you \
             too, which can kill",
            x.burst.spell,
            x.burst.radius,
            x.burst.damage,
            damage(x.burst.kind)
        ));
    }
    if let Some(t) = effect.becomes {
        out.push(format!("the altar becomes {}", content.terrain(t).name));
    }
    if let Some(gift) = effect.gift {
        out.push(format!(
            "+{gift} to a random stat's score and potential, for good"
        ));
    }
    if let Some(wrath) = effect.wrath {
        out.push(format!(
            "−{wrath} to a random stat's potential and score, for good, never below 3"
        ));
    }
    match effect.levels {
        0 => {}
        1 => out.push("experience to the next level's threshold: a whole level".into()),
        -1 => out.push(
            "one experience level lost: experience to the threshold of the level below, its \
             hit points and mana taken back (never the last hit point); its choices, once \
             made, are kept, and the level gained again gives none"
                .into(),
        ),
        n if n > 0 => out.push(format!("{n} experience levels gained")),
        n => out.push(format!("{} experience levels lost", -n)),
    }
    if effect.talent {
        out.push(
            "a talent you may take and do not hold, drawn, given free and kept for life (never \
             one of your picks)"
                .into(),
        );
    }
    if effect.flaw {
        out.push("a flaw talent of the birth signs you lack, drawn, kept for life".into());
    }
    if out.is_empty() {
        return "nothing".into();
    }
    capital(&out.join("; "))
}

/// The lines an outcome says: its one line, or its lines (one drawn).
fn lines(o: &OutcomeDef) -> String {
    let quoted: Vec<String> = o.messages.iter().map(|m| format!("\"{m}\"")).collect();
    let mut text = quoted.join(" or ");
    if let Some(otherwise) = &o.otherwise {
        let _ = write!(text, " (when it finds nothing to do: \"{otherwise}\")");
    }
    text
}

/// Every outcome of the altars' table: its kind, tier, weight within its kind, share
/// of its kind, what it does exactly, and what it says.
pub(super) fn altar_outcomes(content: &Content) -> String {
    let Some(table) = altar(content) else {
        return String::new();
    };
    let mut out = String::from(
        "| Kind | Tier | Outcome | Weight | Of its kind | What it does | Message |\n\
         |---|---|---|:---:|:---:|---|---|\n",
    );
    for kind in OutcomeKind::ALL {
        let total = table.total(kind);
        let mut rows: Vec<&OutcomeDef> = table.of(kind).collect();
        rows.sort_by_key(|o| (o.tier, o.id.clone()));
        for o in rows {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} |",
                capital(kind.id()),
                o.tier.id(),
                capital(&o.id.replace('_', " ")),
                o.weight,
                share(f64::from(o.weight) / f64::from(total.max(1))),
                does(content, &o.effect),
                lines(o),
            );
        }
    }
    out
}

/// Every outcome of divine wrath (`data/outcomes/divine_wrath.toml`), by tier: its chance within
/// its tier (the strain picks the tier, `prayer.toml`'s `[wrath]`), what it does exactly, and
/// what it says.
pub(super) fn divine_wrath(content: &Content) -> String {
    let Some(table) = content.divine_wrath() else {
        return "There is no divine wrath.\n".into();
    };
    let mut out = String::from(
        "| Tier | Outcome | Chance in its tier | What it does | Message |\n\
         |---|---|:---:|---|---|\n",
    );
    for tier in OutcomeTier::ALL {
        let rows: Vec<&OutcomeDef> = (table.outcomes.iter()).filter(|o| o.tier == tier).collect();
        let total: u32 = rows.iter().map(|o| o.weight).sum();
        for o in rows {
            let _ = writeln!(
                out,
                "| {} | <a id=\"wrath-{}\"></a>{} | {} | {} | {} |",
                capital(tier.id()),
                o.id.replace('_', "-"),
                capital(&o.id.replace('_', " ")),
                share(f64::from(o.weight) / f64::from(total.max(1))),
                does(content, &o.effect),
                lines(o),
            );
        }
    }
    out
}

/// How often a prayer at an old altar brings each tier, and what an altar gives over its
/// prayers: the kinds' weights, the shares per prayer of nothing, minor, moderate, and great
/// outcomes and of the altar exploding, and per altar the prayers it takes on average and the
/// chance it explodes, a row each. Then the facts the table gives.
pub(super) fn altar_shares(content: &Content) -> String {
    let Some(table) = altar(content) else {
        return String::new();
    };
    let e = f64::from(table.exhaust) / 100.0;
    let mut out = String::from("| What | How often |\n|---|:---:|\n");
    {
        let kinds = table.kinds;
        let sum = f64::from(kinds.iter().sum::<u32>().max(1));
        let mut tiers = [0.0f64; 3];
        let mut nothing = 0.0;
        let mut burst = 0.0;
        for (kind, w) in OutcomeKind::ALL.into_iter().zip(kinds) {
            let total = f64::from(table.total(kind).max(1));
            for o in table.of(kind) {
                let p = f64::from(w) / sum * f64::from(o.weight) / total;
                if kind == OutcomeKind::Nothing {
                    nothing += p;
                } else {
                    tiers[o.tier as usize] += p;
                }
                if o.effect.explode.is_some() {
                    burst += p;
                }
            }
        }
        // Each prayer goes on to another unless the altar explodes or is spent.
        let go_on = (1.0 - burst) * (1.0 - e);
        let prayers = 1.0 / (1.0 - go_on);
        let explodes = burst / (1.0 - go_on);
        let rows = [
            (
                "Boon, nothing, or bane (weights)",
                format!("{} / {} / {}", kinds[0], kinds[1], kinds[2]),
            ),
            ("Nothing happens, per prayer", share(nothing)),
            (
                "A minor outcome, per prayer",
                share(tiers[OutcomeTier::Minor as usize]),
            ),
            (
                "A moderate outcome, per prayer",
                share(tiers[OutcomeTier::Moderate as usize]),
            ),
            (
                "A great outcome, per prayer",
                share(tiers[OutcomeTier::Great as usize]),
            ),
            ("The altar explodes, per prayer", share(burst)),
            (
                "Prayers an altar takes, on average",
                format!("{prayers:.2}"),
            ),
            ("An altar explodes before it is spent", share(explodes)),
        ];
        for (what, how) in rows {
            let _ = writeln!(out, "| {what} | {how} |");
        }
    }
    let _ = write!(
        out,
        "\nA prayer takes {} seconds. After a completed prayer the altar is spent with {}% \
         chance, whatever the prayer gave, unless it exploded.\n",
        table.seconds, table.exhaust,
    );
    out
}

/// Every outcome of the healing spring's table: its kind, tier, chance per drink, what it does
/// exactly, and what it says; then how long a drink takes.
pub(super) fn spring_outcomes(content: &Content) -> String {
    let Some(table) = content.outcomes().get("spring") else {
        return String::new();
    };
    let mut out = per_draw(content, table, "drink");
    let dry = if table.exhaust == 0 {
        "A spring never runs dry: drink as often as you like.".to_string()
    } else {
        format!(
            "After a drink the spring runs dry with {}% chance.",
            table.exhaust
        )
    };
    let _ = write!(out, "\nA drink takes {} seconds. {dry}\n", table.seconds);
    out
}

/// Every gamble potion's table (a `gamble` draught draws one outcome), by the
/// potion's name: a heading anchored for links, then each outcome's kind, tier, chance per
/// draught, what it does exactly, and what it says.
pub(super) fn gamble_outcomes(content: &Content) -> String {
    let mut gambles: Vec<_> = (content.object_defs().iter())
        .filter_map(|o| match o.drink.as_ref().map(|d| &d.does) {
            Some(Draught::Gamble { outcomes }) => Some((o, content.outcomes().get(outcomes)?)),
            _ => None,
        })
        .collect();
    gambles.sort_by_key(|(o, _)| o.name.to_lowercase());
    let mut out = String::new();
    for (o, table) in gambles {
        let _ = writeln!(
            out,
            "### <a id=\"gamble-{}\"></a>{}\n",
            o.id.replace('_', "-"),
            capital(&o.name)
        );
        out.push_str(&per_draw(content, table, "draught"));
        out.push('\n');
    }
    out
}

/// `table`'s outcomes, each with its chance per `draw` (a drink, a draught).
fn per_draw(content: &Content, table: &OutcomeTable, draw: &str) -> String {
    let sum = f64::from(table.kinds.iter().sum::<u32>().max(1));
    let mut out = format!(
        "| Kind | Tier | Outcome | Per {draw} | What it does | Message |\n\
         |---|---|---|:---:|---|---|\n"
    );
    for (kind, w) in OutcomeKind::ALL.into_iter().zip(table.kinds) {
        let total = f64::from(table.total(kind).max(1));
        let mut rows: Vec<&OutcomeDef> = table.of(kind).collect();
        rows.sort_by_key(|o| (o.tier, o.id.clone()));
        for o in rows {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} |",
                capital(kind.id()),
                o.tier.id(),
                capital(&o.id.replace('_', " ")),
                share(f64::from(w) / sum * f64::from(o.weight) / total),
                does(content, &o.effect),
                lines(o),
            );
        }
    }
    out
}
