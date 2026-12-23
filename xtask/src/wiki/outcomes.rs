//! Outcome tables: what an old altar's prayer may bring, exactly,
//! and how often, per prayer and per altar, computed from `data/outcomes/dead_altar.toml`;
//! what a healing spring's drink may bring, per drink (`data/outcomes/spring.toml`); and what
//! each gamble potion may bring, per draught.

use super::talents::effects_text;
use super::util::{Term, anchored, capital, link, percent, stat_name};
use ascmearc_simulation::content::{
    Amount, Content, Draught, Near, OutcomeDef, OutcomeEffect, OutcomeKind, OutcomeTable,
    OutcomeTier,
};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("divine-wrath.md", divine_wrath),
    ("altar-bargains.md", altar_bargains),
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
    if effect.tithe {
        out.push(
            "the most valuable stack carried (worn and wielded too, never a quest's) gone".into(),
        );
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
    if effect.level_lost {
        out.push(
            "one experience level lost: experience to the threshold of the level below, its \
             hit points and mana taken back (never the last hit point); its choices, once \
             made, are kept, and the level gained again gives none"
                .into(),
        );
    }
    if let Some(bargain) = effect.bargain {
        let def = content.talents().get(bargain);
        let named = link(Term::Talent, &def.id, &def.name);
        out.push(format!(
            "the bargain {} for life",
            named.replace("talents.md", "")
        ));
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

/// The bargains an old altar strikes: each one's name, and what it does for life.
pub(super) fn altar_bargains(content: &Content) -> String {
    let bargains = altar(content).into_iter().flat_map(|t| &t.outcomes);
    let mut out = String::from("| Bargain | What it does, for life |\n|---|---|\n");
    for bargain in bargains.filter_map(|o| o.effect.bargain) {
        let def = content.talents().get(bargain);
        let _ = writeln!(
            out,
            "| {} | {} |",
            anchored(Term::Talent, &def.id, &def.name),
            effects_text(content, def)
        );
    }
    out
}

/// How often a prayer at an old altar brings each kind and bursts the altar, and what an altar
/// gives over its prayers, a row each. Then the facts the table gives.
pub(super) fn altar_shares(content: &Content) -> String {
    let Some(table) = altar(content) else {
        return String::new();
    };
    let all = f64::from(table.kinds.iter().sum::<u32>().max(1));
    let kind = |k| f64::from(table.weight(k)) / all;
    // The share of prayers whose outcome `is` so.
    let of = |is: fn(&OutcomeEffect) -> bool| -> f64 {
        (table.outcomes.iter().filter(|o| is(&o.effect)))
            .map(|o| kind(o.kind) * f64::from(o.weight) / f64::from(table.total(o.kind).max(1)))
            .sum()
    };
    let burst = of(|e| e.explode.is_some());
    // Each prayer goes on to another unless the altar changes for good or is spent.
    let go_on = (1.0 - of(|e| e.becomes.is_some())) * (1.0 - f64::from(table.exhaust) / 100.0);
    let prayers = 1.0 / (1.0 - go_on);
    let bargain = kind(OutcomeKind::Bargain);
    let rows = [
        (
            "Nothing happens, per prayer",
            share(kind(OutcomeKind::Nothing)),
        ),
        ("A small boon, per prayer", share(kind(OutcomeKind::Boon))),
        ("A bane, per prayer", share(kind(OutcomeKind::Bane))),
        ("A bargain, per prayer", share(bargain)),
        ("The altar bursts, per prayer", share(burst)),
        (
            "Prayers an altar takes, on average",
            format!("{prayers:.2}"),
        ),
        (
            "An altar strikes a bargain before it is spent",
            share(bargain * prayers),
        ),
        ("An altar bursts before it is spent", share(burst * prayers)),
    ];
    let mut out = String::from("| What | How often |\n|---|:---:|\n");
    for (what, how) in rows {
        let _ = writeln!(out, "| {what} | {how} |");
    }
    let _ = write!(
        out,
        "\nA prayer takes {} seconds. After a completed prayer the altar is spent with {}% \
         chance; a bargain always spends it.\n",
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
