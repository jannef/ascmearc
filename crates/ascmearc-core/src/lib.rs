// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! Ascmearc simulation core.
//!
//! Everything that decides gameplay outcomes lives here. The crate depends on no engine and no window, performs
//! no platform I/O inside the rules, and never reads wall-clock time, so it is deterministic and can
//! be tested and driven headlessly (see `ascmearc-cli`).
//!
//! Entry points: load [`content::Content`], create a [`World`], feed it [`Action`]s, and read what
//! the player perceives through [`World::perception`].
// `content!` (content/registry.rs) recurses once per line of its list.
#![recursion_limit = "256"]

pub mod ability;
pub mod action;
pub mod alignment;
pub mod animated;
pub mod background;
pub mod beside;
pub mod blood;
pub mod body;
pub mod burden;
pub mod character;
pub mod check;
pub mod chest;
pub mod chunk;
pub mod color;
pub mod combat;
pub mod content;
pub mod damage;
pub mod daylight;
pub mod dice;
pub mod disease;
pub mod door;
pub mod dump;
pub mod equipment;
pub mod fov;
pub mod gear;
pub mod gem;
pub mod geom;
pub mod grade;
pub mod grid;
pub mod ground;
pub mod heal;
pub mod hunger;
pub mod ice;
pub mod ident;
pub mod inventory;
pub mod item_list;
pub mod item_parts;
pub mod kit;
/// The languages (`docs/dev/localization.md`), for the app and xtask: `ascmearc-lang` (the
/// message model, the renderer, and the `en` helpers, which `text`, `content::the`, ...
/// re-export) and the game's layer over it.
pub mod lang;
pub mod leaves;
pub mod level_grid;
pub mod light;
pub mod magic;
pub mod mana;
pub mod mapgen;
pub mod messages;
pub mod msg;
pub mod noise;
pub mod object;
pub mod perception;
pub mod piece;
pub mod piety;
pub mod probe;
pub mod replay;
pub mod resource;
pub mod rng;
pub mod rot;
pub mod save;
pub mod scorch;
pub mod scrap;
pub mod scroll_label;
mod seen;
mod sight;
pub mod skills;
pub mod snow;
pub mod stats;
pub mod statue;
pub mod status;
pub mod talent;
pub mod temperature;
#[cfg(test)]
pub(crate) mod test_support;
pub mod text;
pub mod time;
mod unhashed;
pub mod variant;
pub mod wealth;
pub mod weapon_skills;
pub mod weather;
pub mod world;

pub use action::{
    Action, AttackKind, Breach, DiseaseNews, Event, Meal, MissileEnd, Outcome, Positions,
    ReadTarget, Rest, SpellCast, SpellShape,
};
pub use geom::{Dir, Pos};
pub use world::{World, WorldError, WorldState};

/// Game version embedded in saves, replays, and dumps.
pub const GAME_VERSION: &str = env!("CARGO_PKG_VERSION");
