//! Objects: the objects, their item classes, shops, equipment slots, materials, and the pack.

use super::creatures::bare;
use super::order;
use super::util::{
    Term, anchored, article, at_normal_pace, capital, damage_text, glyph, signed, table_text, yes,
};
use super::weapon_abilities::written_power;
use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::content::{BASE_TURN, Content, ItemClassId, ObjectDef, ObjectId, price};
use ascmearc_simulation::object::format_weight;
use ascmearc_simulation::text::and_list;
use ascmearc_simulation::world::keep_pace;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("objects.md", objects),
    ("object-powers.md", object_powers),
    ("item-classes.md", item_classes),
    ("shops.md", shops),
    ("shop-purses.md", shop_purses),
    ("restock.md", restock),
    ("shop-levels.md", shop_levels),
    ("keeper-growth.md", keeper_growth),
    ("keeper-arms.md", keeper_arms),
    ("magic-worth.md", magic_worth),
    ("equipment.md", equipment),
    ("pack.md", pack),
];

/// The equipment slots in the order the screen lists them, with their letters, what goes in
/// each, and how long putting a thing on there or taking it off takes. A class's own slot (the
/// aristocrat's extra rings) says whose it is, with its letter for them; every other slot has
/// the letter it has for everyone else.
pub(super) fn equipment(content: &Content) -> String {
    let mut out = String::from(
        "| Letter | Slot | What goes there | On or off takes |\n|:---:|---|---|---:|\n",
    );
    for (slot, def) in content.slot_ids() {
        // Its letter for whoever has it; for an ordinary slot also the letter of each class
        // whose own slots come before it ("`j`, an aristocrat's `m`").
        let letter_for = |class: Option<&str>| {
            let i = (content.slots_for(class))
                .position(|(s, _)| s == slot)
                .unwrap_or_default();
            char::from(b'a' + i as u8)
        };
        let mut letter = format!("`{}`", letter_for(def.class.as_deref()));
        if def.class.is_none() {
            let mut classes: Vec<&str> = (content.slots().iter())
                .filter_map(|s| s.class.as_deref())
                .collect();
            classes.dedup();
            for class in classes {
                let theirs = letter_for(Some(class));
                if theirs != letter_for(None) {
                    let name = content.class(class).map_or(class, |c| c.name.as_str());
                    let _ = write!(
                        letter,
                        ", {} {}'s `{theirs}`",
                        article(name),
                        name.to_lowercase()
                    );
                }
            }
        }
        let name = match &def.class {
            Some(class) => {
                let plural = content
                    .class(class)
                    .map_or(class.clone(), |c| format!("{}s", c.name.to_lowercase()));
                let page = super::character::class_page(class);
                format!("{} ([{plural}]({page}) only)", def.name)
            }
            None => def.name.clone(),
        };
        let fits: Vec<String> = (order::objects(content).into_iter())
            .filter(|&(id, _)| content.fits_properly(id, slot))
            .map(|(_, o)| {
                let mut name = o.name.clone();
                if o.two_handed {
                    name.push_str(" (both hands)");
                }
                if let Some(kind) = &o.launches {
                    let ammo =
                        (content.ammunition(kind)).map_or(kind.clone(), |a| a.plural.clone());
                    let _ = write!(name, " (shoots {ammo})");
                }
                name
            })
            .collect();
        let mut fits = if fits.is_empty() {
            "-".to_string()
        } else {
            capital(&fits.join(", "))
        };
        if def.takes_weapons {
            fits.push_str(", any other weapon, and anything made for throwing");
        }
        let cost = content.action_costs().cost(def.action);
        let _ = writeln!(
            out,
            "| {letter} | {name} | {fits} | {} |",
            at_normal_pace(price(cost, BASE_TURN))
        );
    }
    out
}

/// Where an object goes, if it can be worn or wielded: the slots that fit it.
pub(super) fn goes_on(content: &Content, id: ObjectId) -> String {
    // Where it belongs; else where it may be readied (rocks: the missile weapon slot).
    let names = |proper: bool| -> Vec<String> {
        // Everyone's slots: the extra rings of an aristocrat's are in the slot table.
        (content.slots_for(None))
            .filter(|&(s, _)| {
                if proper {
                    content.fits_properly(id, s)
                } else {
                    content.fits(id, s)
                }
            })
            .map(|(_, s)| s.name.to_lowercase())
            .collect()
    };
    let slots = Some(names(true))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| names(false));
    if slots.is_empty() {
        return "-".into();
    }
    let both = if content.object(id).two_handed {
        " (both hands)"
    } else {
        ""
    };
    format!("{}{both}", capital(&slots.join(" or ")))
}

/// The item classes in the order item lists group by, each with the objects of it (by name, in
/// the plural; corpses as one entry).
pub(super) fn item_classes(content: &Content) -> String {
    let mut out = String::from("| Class | Objects of it |\n|---|---|\n");
    for (i, class) in content.item_classes().iter().enumerate() {
        let of_it = |o: &&ObjectDef| usize::from(o.class.0) == i;
        let objects = content.object_defs().iter().filter(of_it);
        let mut named: Vec<&ObjectDef> = objects.clone().filter(|o| o.corpse.is_none()).collect();
        named.sort_by_cached_key(|o| o.name.to_lowercase());
        let mut names: Vec<String> = named.iter().map(|o| o.plural.clone()).collect();
        if objects.clone().any(|o| o.corpse.is_some()) {
            names.push("corpses".into());
        }
        let names = if names.is_empty() {
            "-".to_string()
        } else {
            capital(&names.join(", "))
        };
        let _ = writeln!(
            out,
            "| {} | {names} |",
            anchored(Term::ItemClass, &class.id, &class.name)
        );
    }
    out
}

/// The objects that do something in a fight by themselves, magic or not.
pub(super) fn object_powers(content: &Content) -> String {
    let mut out = String::from("| Object | Worn or wielded on | What it does |\n|---|---|---|\n");
    for (id, o) in order::objects(content) {
        if o.powers.is_empty() {
            continue;
        }
        let does: Vec<String> = (o.powers.iter())
            .map(|p| table_text(&written_power(content, p)))
            .collect();
        let (name, slot) = (capital(&o.name), goes_on(content, id));
        let _ = writeln!(out, "| {name} | {slot} | {} |", does.join("; "));
    }
    out
}

/// Every object but corpses (Food and corpses has those), by class, then name.
pub(super) fn objects(content: &Content) -> String {
    let mut out = String::from(
        "| Object | Glyph | Class | Made of | Weight (each) | Worth (each) | Stacks | Worn or wielded on |\n\
         |---|:---:|---|---|---:|---:|:---:|---|\n",
    );
    let gems = content.gems();
    for (id, o) in order::objects(content) {
        if o.corpse.is_some() {
            continue;
        }
        let worth = match o.value {
            0 => "nothing".to_string(),
            v => format!("{v} gold"),
        };
        // A loose gem is made of its gem, which weighs and prices it (Gems has the tables).
        let (made, weight, worth) = if gems.object == id {
            let grams =
                |s: Option<&ascmearc_simulation::content::GemSize>| s.map_or(0, |s| s.weight);
            let (least, most) = (grams(gems.sizes().first()), grams(gems.sizes().last()));
            (
                "its gem".to_string(),
                format!("{least}–{most} g"),
                "its gem's".to_string(),
            )
        } else {
            (
                content.describe_parts(&o.parts),
                format_weight(u64::from(o.weight)),
                worth,
            )
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {made} | {weight} | {worth} | {} | {} |",
            capital(&o.name),
            glyph(o.glyph),
            content.item_class(o.class).name.to_lowercase(),
            yes(o.stackable),
            goes_on(content, id)
        );
    }
    out
}

/// The shared shopkeeper, armed as the game arms it, at the player's highest level.
pub(super) fn keeper_growth(content: &Content) -> String {
    let mut out = String::from(
        "| Your highest level | Hit points | To hit | Damage | Defence |\n|---:|---:|---:|---:|---:|\n",
    );
    let keeper = &content.shops().keeper;
    for level in [1, 10, 20, 30, 40, 50, 60] {
        let mut actor = bare(content, keeper.creature);
        keep_pace(&mut actor, content, level);
        let blow = actor.melee(content);
        let _ = writeln!(
            out,
            "| {level} | {} | {} | {} | {} |",
            actor.max_hp(),
            signed(blow.to_hit),
            damage_text(blow.damage, blow.bonus),
            actor.defence(content, Burden::Unburdened).total(),
        );
    }
    out
}

/// What every shopkeeper wields and wears, from which of the player's levels.
fn keeper_arms(content: &Content) -> String {
    let mut out = String::from("| From your level | Wields and wears |\n|---:|---|\n");
    for (from, items) in content.shops().keeper.kits() {
        let items: Vec<String> = items.iter().map(|s| s.describe(content)).collect();
        let _ = writeln!(out, "| {from} | {} |", and_list(&items));
    }
    out
}

/// The kinds of shop: what each sells and buys, by class, and its prices in
/// words of the value (an object's worth, in the objects table).
pub(super) fn shops(content: &Content) -> String {
    let mut out =
        String::from("| Shop | Sign | Sells | Buys | Asks | Pays |\n|---|---|---|---|---:|---:|\n");
    let shops = content.shops();
    let classes = |list: &[ItemClassId]| {
        let names: Vec<String> = (list.iter())
            .map(|&c| content.item_class(c).name.to_lowercase())
            .collect();
        if names.is_empty() {
            return "nothing".to_string();
        }
        and_list(&names)
    };
    for def in shops.defs() {
        // What a generated one always has, first: "scrolls of identify always".
        let always: Vec<String> = (def.always.iter())
            .map(|&o| content.object(o).plural.clone())
            .collect();
        let stock = match always.as_slice() {
            [] => classes(&def.stock),
            _ => format!("{} ({} always)", classes(&def.stock), always.join(", ")),
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {}% of the worth | {}% of the worth |",
            capital(&def.name),
            ascmearc_simulation::messages::english_arg(content, &def.sign("Grimbold"), "bare"),
            stock,
            classes(&def.buys),
            def.markup,
            def.pays
        );
    }
    out
}

/// How much gold each kind of shop's keeper has to buy with, by the player's level.
pub(super) fn shop_purses(content: &Content) -> String {
    let levels = [1, 10, 25, 50];
    let mut out = String::from("| Shop |");
    for level in levels {
        let _ = write!(out, " Level {level} |");
    }
    out.push_str("\n|---|---:|---:|---:|---:|\n");
    for def in content.shops().defs() {
        let _ = write!(out, "| {} |", capital(&def.name));
        for level in levels {
            let _ = write!(out, " {} |", def.purse.at(level));
        }
        out.push('\n');
    }
    out
}

/// How shops restock as the player gains levels (`data/rules/restock.toml`): what goes and
/// comes, the item level of the new goods by the player's level, and each town's bonuses
/// (`data/towns/`, `[town.restock]`).
pub(super) fn restock(content: &Content) -> String {
    let rules = content.restock();
    let hundredths = |n: u32| {
        let whole = format!("{}.{:02}", n / 100, n % 100);
        whole
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    };
    let range = |(lo, hi): (u8, u8)| match lo == hi {
        true => lo.to_string(),
        false => format!("{lo} to {hi}"),
    };
    let mut out = String::from("| Each level you gain | How much |\n|---|---|\n");
    let _ = writeln!(out, "| Stacks of goods that go | {} |", range(rules.gone));
    let _ = writeln!(
        out,
        "| New stacks that come | {}, plus anything the shop always has that is gone |",
        range(rules.come)
    );
    let _ = writeln!(
        out,
        "| Item level of the new goods | 1, plus {} for each of your levels beyond the first |",
        hundredths(rules.per_level)
    );
    let _ = writeln!(
        out,
        "| A shop outside a town | plus {}% of its level's item level |",
        rules.danger
    );
    let scale = rules.invest;
    let _ = writeln!(
        out,
        "| Your stake with Factor Wulfrun | plus {} for each {} gold it is worth, at most {} |",
        hundredths(scale.step),
        scale.per,
        hundredths(scale.most)
    );
    out.push_str("\nThe item level of a town shop's new goods with no bonus, rounded down:\n\n");
    out.push_str("| Your level | Item level |\n|---:|---:|\n");
    for level in [1u8, 5, 10, 20, 30, 40, 50, 60] {
        let _ = writeln!(out, "| {level} | {} |", rules.item_level(level, 0, 0));
    }
    out.push_str("\nWhat raises a town's restocking, in item levels:\n\n");
    out.push_str("| Town | What | Item levels |\n|---|---|---|\n");
    for town in content.towns() {
        let Some(restock) = &town.restock else {
            continue;
        };
        for (quest, &bonus) in &restock.quests {
            let name = (content.quest_id(quest)).map_or(quest.as_str(), |q| &content.quest(q).name);
            let _ = writeln!(
                out,
                "| {} | {name} done | plus {} |",
                town.name,
                hundredths(bonus)
            );
        }
        if let Some(invest) = &restock.invest {
            let after = (invest.after.as_deref())
                .and_then(|q| content.quest_id(q))
                .map(|q| format!(", once {} is done", content.quest(q).name))
                .unwrap_or_default();
            let share = match invest.share {
                100 => "all of it".to_string(),
                50 => "half of it".to_string(),
                n => format!("{n}% of it"),
            };
            let _ = writeln!(
                out,
                "| {} | Your stake with Factor Wulfrun | {share}{after} |",
                town.name
            );
        }
    }
    out
}

/// The levels of the goods that are no base item a general store lays out, by its item level
/// (`data/shops.toml` `reach`, `floor`, `staples`): for each class whose goods have
/// levels, the least and the most, staples aside; then the staples.
pub(super) fn shop_levels(content: &Content) -> String {
    let shops = content.shops();
    let Some(store) = shops.id("general_store") else {
        return String::new();
    };
    let stock = &shops.get(store).stock;
    let graded = |class: ItemClassId| {
        (0..content.object_defs().len())
            .map(|o| ObjectId(o as u16))
            .filter(|&o| shops.stocks(content, store, o))
            .map(|o| content.object(o))
            .any(|d| d.class == class && d.kind.is_none() && d.level > 1)
    };
    let classes: Vec<ItemClassId> = stock.iter().copied().filter(|&c| graded(c)).collect();
    let mut out = String::from("| Item level |");
    for &c in &classes {
        let _ = write!(out, " {} |", content.item_class(c).name);
    }
    out.push_str("\n|---:|");
    out.push_str(&"---|".repeat(classes.len()));
    out.push('\n');
    for level in [1u8, 3, 6, 10, 15, 20, 30, 40] {
        let goods = shops.goods(content, store, level);
        let _ = write!(out, "| {level} |");
        for &c in &classes {
            let levels: Vec<u8> = (goods.iter())
                .map(|&(o, _)| (o, content.object(o)))
                .filter(|(o, d)| d.class == c && !shops.staples.contains(o))
                .map(|(_, d)| d.level.max(1))
                .collect();
            let (lo, hi) = (levels.iter().min(), levels.iter().max());
            let cell = match (lo, hi) {
                (Some(lo), Some(hi)) if lo == hi => lo.to_string(),
                (Some(lo), Some(hi)) => format!("{lo} to {hi}"),
                _ => "none".to_string(),
            };
            let _ = write!(out, " {cell} |");
        }
        out.push('\n');
    }
    let staples: Vec<String> = (shops.staples.iter())
        .map(|&o| content.object(o).plural.clone())
        .collect();
    if !staples.is_empty() {
        let _ = writeln!(
            out,
            "\nAt every item level, any shop that sells them: {}.",
            and_list(&staples)
        );
    }
    out
}

/// What magic adds to an item's worth (`data/rules/magic_worth.toml`): by rarity, then by each
/// identified affix's tier level (a unique's by its own), through item level 40.
pub(super) fn magic_worth(content: &Content) -> String {
    let mut out = String::from("| Rarity | Worth added |\n|---|---:|\n");
    let rules = content.magic_worth();
    let _ = writeln!(out, "| Magic | {}% |", rules.rarity.magic);
    let _ = writeln!(out, "| Rare or unique | {}% |", rules.rarity.rare);
    out.push_str("\n| Item level | Gold per affix |\n|---:|---:|\n");
    for level in [1u8, 2, 4, 6, 8, 10, 12, 16, 20, 24, 28, 32, 36, 40] {
        let _ = writeln!(out, "| {level} | {} |", rules.affix_worth(level));
    }
    out
}

/// The player's own weight (the pack holds any number of stacks: weight is its only limit).
pub(super) fn pack(content: &Content) -> String {
    let player = content
        .creature_id("player")
        .map_or(0, |id| content.creature(id).weight);
    format!(
        "| Fact | Value |\n|---|---|\n| Your own weight | {} |\n",
        format_weight(u64::from(player))
    )
}
