//! Vision profiles and light presets, named as the player sees them.

use super::order;
use super::util::{article, capital, exact_time_words, yes};
use ascmearc_simulation::content::{AffixKind, Content, LightId, Power, TalentEffect};
use ascmearc_simulation::talent::SensesEffect;
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("vision.md", vision),
    ("lights.md", lights),
    ("fallen-torches.md", fallen_torches),
];

pub(super) fn vision(content: &Content) -> String {
    let mut out = String::from(
        "| Vision | Needs a cell lit to at least | Sees in the dark within | Sees UV light |\n\
         |---|---:|---:|:---:|\n",
    );
    for v in content.vision_profiles() {
        // Full light is 255 per channel.
        let percent = super::util::percent_of(u32::from(v.threshold), 255);
        let dark = if v.darkvision > 0 {
            format!("{} cells", v.darkvision)
        } else {
            "-".into()
        };
        let _ = writeln!(
            out,
            "| {} | {} of 255 ({percent} of full light) | {dark} | {} |",
            v.name,
            v.threshold,
            yes(v.sees_uv)
        );
    }
    out
}

pub(super) fn lights(content: &Content) -> String {
    let mut out = String::from(
        "| Light | Reaches | Kind | Colour (red, green, blue, UV) | Brightness |\n\
         |---|---:|---|---|---:|\n",
    );
    for (i, l) in content.light_presets().iter().enumerate() {
        let kind = if l.color.rgb == [0, 0, 0] {
            "UV only: invisible without UV sight"
        } else if l.color.uv > 0 {
            "visible and UV"
        } else {
            "visible"
        };
        let _ = writeln!(
            out,
            "| {} | {} {} | {kind} | {}, {}, {}, {} | {} |",
            light_name(content, LightId(i as u16)),
            l.radius,
            if l.radius == 1 { "cell" } else { "cells" },
            l.color.rgb[0],
            l.color.rgb[1],
            l.color.rgb[2],
            l.color.uv,
            l.color.luma(),
        );
    }
    out
}

/// The creatures whose torch falls burning where they die: how long it burns on the floor, and
/// its light there.
pub(super) fn fallen_torches(content: &Content) -> String {
    let mut out = String::from(
        "| Creature | Burns on the floor for | Reaches | Brightness |\n\
         |---|---|---:|---:|\n",
    );
    for (_, c) in order::creatures(content) {
        let Some(burning) = c.gear.torch.and_then(|t| content.object(t).burning) else {
            continue;
        };
        let light = content.light(burning.light);
        let _ = writeln!(
            out,
            "| {} | {} | {} cells | {} |",
            capital(&c.name),
            exact_time_words(burning.lasts),
            light.radius,
            light.color.luma(),
        );
    }
    out
}

/// What a player calls a light: the terrain that gives it ("Wall torch"), what carries it ("Torch
/// carried by a kobold"), their own lantern (a carried light ready in the Tool slot), a crystal by
/// its color ("Light crystal (red)" for the `crystal_red` the levels place on crystal pedestals),
/// else its id in words ("Lamp").
pub(super) fn light_name(content: &Content, id: LightId) -> String {
    let preset = &content.light_presets()[usize::from(id.0)];
    let words = |id: &str| id.replace('_', " ").replace("uv", "UV");
    let terrain: Vec<&str> = (content.terrain_defs().iter())
        .filter(|t| t.light == Some(id))
        .map(|t| t.name.as_str())
        .collect();
    if !terrain.is_empty() {
        return capital(&terrain.join(", "));
    }
    let carriers: Vec<String> = (order::creatures(content).into_iter())
        .map(|(_, c)| c)
        .filter(|c| c.light == Some(id))
        .map(|c| format!("{} {}", article(&c.name), c.name))
        .collect();
    if !carriers.is_empty() {
        return format!(
            "{} carried by {}",
            capital(&words(&preset.id)),
            carriers.join(" or ")
        );
    }
    if let Some(name) = your_light(content, id) {
        return name;
    }
    let statuses: Vec<&str> = (content.status_defs().iter())
        .filter(|s| s.light.map(|r| r.id()) == Some(id))
        .map(|s| s.name.as_str())
        .collect();
    if !statuses.is_empty() {
        return format!("You, while {}", statuses.join(" or "));
    }
    let affixes: Vec<&str> = (order::affixes(content, AffixKind::Prefix).into_iter())
        .chain(order::affixes(content, AffixKind::Suffix))
        .filter(|a| a.tiers.iter().any(|t| t.light == Some(id)))
        .map(|a| a.name.as_str())
        .collect();
    if !affixes.is_empty() {
        return format!(
            "{} magic item ({})",
            capital(glow_word(preset.radius)),
            affixes.join(", ")
        );
    }
    // A unique item's Light power: by the item's name.
    let uniques: Vec<String> = (content.uniques())
        .filter(|u| order::described(content, u.campaign.as_deref()))
        .filter(|u| u.power == Some(Power::Light(id)))
        .map(|u| capital(&u.name))
        .collect();
    if !uniques.is_empty() {
        return format!("{}, wielded (unique)", uniques.join(", "));
    }
    let pedestal = (content.terrain_defs().iter())
        .filter(|t| !t.walkable && t.light.is_none())
        .find_map(|t| Some((t, preset.id.strip_prefix(&format!("{}_", t.id))?)));
    match pedestal {
        Some((t, kind)) => format!("{} ({})", capital(&t.name), words(kind)),
        None => capital(&words(&preset.id)),
    }
}

/// How a light of `radius` glows, in words: `faintly glowing`, `glowing`, `brightly glowing`.
pub(super) fn glow_word(radius: i32) -> &'static str {
    match radius {
        ..=2 => "faintly glowing",
        3 => "glowing",
        _ => "brightly glowing",
    }
}

/// What a player calls a light of their own: their lantern (a carried light ready in the Tool
/// slot) by its object's name, lit or hooded, or as a talent makes it burn; `None` for any other.
pub(super) fn your_light(content: &Content, id: LightId) -> Option<String> {
    let preset = &content.light_presets()[usize::from(id.0)];
    // A carried light (a lantern ready in the Tool slot), lit or hooded: by its object's name.
    let carried = |hooded: bool| {
        (content.object_defs().iter()).find(|o| {
            o.carried_light.is_some_and(|l| match hooded {
                false => l == id,
                true => content.light(l).hooded.as_deref() == Some(preset.id.as_str()),
            })
        })
    };
    if let Some(object) = carried(false) {
        return Some(format!("Your {}", object.name));
    }
    if let Some(object) = carried(true) {
        return Some(format!("Your {}, hooded", object.name));
    }
    let tended: Vec<&str> = (content.talents().iter())
        .filter(|(_, t)| {
            (t.effects.iter())
                .any(|e| matches!(e, TalentEffect::Senses(SensesEffect::LanternLight { light }) if content.light(light.id()).id == preset.id))
        })
        .map(|(_, t)| t.name.as_str())
        .collect();
    if !tended.is_empty() {
        return Some(format!("Your lantern ({})", tended.join(", ")));
    }
    None
}
