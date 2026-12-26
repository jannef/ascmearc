//! A caster's spells as its type writes them:
//! `spells = ["spark", "hex_of_weakness"]`, ids in `data/spells/`, in the order it prefers
//! them. Resolved when the creature types load (spells load first); `world/creatures/creature_cast.rs`
//! casts them.
//!
//! Checks: a `combat = "caster"` type names at least one spell, and no other type names any;
//! every id is a spell; and each is one a creature can cast: a damage spell (no zone, no corpse,
//! no open sky), a hex that lays a plain status (no zone, no push, no charm, no ground it needs)
//! or webs (Web: `world/levels/web.rs`), a heal by touch, or a buff that lays a status. Summons, cleansing, and utilities are the
//! player's (a summoner has its own `[creature.summon]`). What a spell uses up (`material`: a gem)
//! its gear gives it for certain ([`check_materials`]).
//!
//! **Area cooldown**: a caster's harmful area spells ([`harms_an_area`]) are limited by
//! a cooldown, its type's `area_cooldown` in seconds (default [`DEFAULT_AREA_COOLDOWN`]), a
//! status as every ability limit's (`ability.rs`): [`AREA_STATUS`], given `ceil(cooldown /
//! eases)` degrees, as a spinning's (`spin.rs`). Only a caster has one.

use super::creature::{Combat, CreatureDef, CreatureSpec};
use super::gear::Gear;
use super::status::StatusId;
use super::{Content, Resolution, Shape, SpellData, SpellId, SpellMaterial, SpellPurpose};

/// The cooldown status a caster's harmful area spell gives (`data/status/`).
pub const AREA_STATUS: &str = "area_spell";

/// A caster's area cooldown unless its type says otherwise, in seconds: three turns at a normal
/// pace.
pub const DEFAULT_AREA_COOLDOWN: u32 = 18;

/// Whether `def` harms more than one: a damage spell that strikes everyone in its shape (a burst,
/// a cone, a line) or leaps from one to the next (Chain lightning's arcs).
pub fn harms_an_area(def: &SpellData) -> bool {
    def.kind == SpellPurpose::Damage
        && (def.resolution == Resolution::Area || def.effect.arcs.is_some_and(|a| a > 0))
}

/// The area cooldown of `spec` (module docs): `None` for a type with no spells; the seconds, the
/// status, and the degrees of it an area spell gives.
pub(super) fn area_cooldown(
    content: &Content,
    spec: &CreatureSpec,
) -> Result<Option<(u32, StatusId, u16)>, String> {
    let id = &spec.id;
    if spec.spells.is_empty() {
        return match spec.area_cooldown {
            Some(_) => Err(format!("creature `{id}`: `area_cooldown` needs `spells`")),
            None => Ok(None),
        };
    }
    let seconds = spec.area_cooldown.unwrap_or(DEFAULT_AREA_COOLDOWN);
    let (status, degrees) = super::theft::cooldown(content, "area_cooldown", AREA_STATUS, seconds)
        .map_err(|m| format!("creature `{id}`: {m}"))?;
    Ok(Some((seconds, status, degrees)))
}

/// The spells `spec` names, resolved, or what is wrong with them (module docs).
pub(super) fn resolve(content: &Content, spec: &CreatureSpec) -> Result<Vec<SpellId>, String> {
    let id = &spec.id;
    match (spec.combat, spec.spells.is_empty()) {
        (Combat::Caster, true) => {
            return Err(format!("creature `{id}`: a `caster` needs `spells`"));
        }
        (Combat::Melee | Combat::Ranged | Combat::Dragon, false) => {
            return Err(format!(
                "creature `{id}`: only a `combat = \"caster\"` creature has `spells`"
            ));
        }
        _ => {}
    }
    for spell in spec.spells.iter().map(|s| content.spell(s.id())) {
        castable(spell).map_err(|why| format!("creature `{id}`: spells: `{}` {why}", spell.id))?;
    }
    Ok(spec.spells.iter().map(|s| s.id()).collect())
}

/// Whether `creature`, as it is composed, carries what each of its spells uses up, by its `gear`.
pub(super) fn check_materials(
    content: &Content,
    creature: &CreatureDef,
    gear: &Gear,
) -> Result<(), String> {
    for spell in creature.spells.iter().map(|&s| content.spell(s)) {
        let Some(material) = spell.material.filter(|&m| !gear.surely_holds(content, m)) else {
            continue;
        };
        let what = match material {
            SpellMaterial::Gem(worth) => format!("a gem worth {worth} or more"),
            SpellMaterial::Herbs(count) => format!("{count} herbs"),
        };
        return Err(format!(
            "`{}` uses up {what}, which a `[[creature.gear]]` line must give it \
             for certain (`chance = 100`)",
            spell.id
        ));
    }
    Ok(())
}

/// Whether a creature can cast `def` (module docs), else why it is `player_only`.
pub fn castable(def: &SpellData) -> Result<(), &'static str> {
    let e = &def.effect;
    let plain = e.zone.is_none() && e.corpse.is_none() && !def.open_sky;
    match def.kind {
        SpellPurpose::Damage if plain => Ok(()),
        SpellPurpose::Damage => Err("lays a zone, needs a corpse or the open sky"),
        SpellPurpose::Hex if plain && e.web => Ok(()),
        SpellPurpose::Hex
            if plain
                && e.status.is_some()
                && e.push.is_none()
                && e.charm.is_none()
                && e.only_terrain.is_none()
                && e.only_tags.is_empty() =>
        {
            Ok(())
        }
        SpellPurpose::Hex => Err("is a hex that lays no plain status"),
        SpellPurpose::Heal if def.shape == Shape::Touch && e.heal.is_some() && plain => Ok(()),
        SpellPurpose::Heal => Err("is a heal not by touch"),
        SpellPurpose::Buff if e.status.is_some() => Ok(()),
        SpellPurpose::Buff => Err("is a buff that lays no status"),
        SpellPurpose::Summon | SpellPurpose::Cleanse | SpellPurpose::Utility => {
            Err("is a summon, a cleansing, or a utility: no creature casts one")
        }
    }
}
