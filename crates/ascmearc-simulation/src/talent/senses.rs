//! The senses talents: what a talent does to the holder's senses: Notice, Listen, sight,
//! darkvision, scent, and the lights it sheds. [`SensesEffect`] is the data (a talent's
//! `[[effect]]`), [`SensesMods`] the sum every rule reads (`TalentMods::senses`). A new effect of
//! the area is a variant here, its field and its arm in [`SensesMods::add`] here, its wiki text in
//! `xtask/src/wiki/talents/senses.rs`, and its one read.

use crate::content::{Content, LightId, LightPreset, Ref, StatusDef, StatusId};
use serde::Deserialize;

/// What a talent of the area does, one typed effect, read by one rule each.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SensesEffect {
    /// Points added to its Notice, on its side of every noticing check it makes (Sharp-eyed,
    /// Tracker; `Actor::notice`, `world/combat/notice.rs`).
    Notice { value: i32 },
    /// Points added to its Listen, on its side of every hearing check it makes (Keen ears,
    /// Tracker; `Actor::listen`, `world/turn/hearing.rs`).
    Listen { value: i32 },
    /// Its eyes need this percent more light to see by (negative: less; Night eyes), on the
    /// vision profile's threshold ([`crate::world::Actor::eyes`]).
    ThresholdPercent { value: i32 },
    /// Its darkvision reaches this many cells farther (from none: this far).
    Darkvision { value: i32 },
    /// It sees creatures suffering `status` (an id in `data/status/`) in its line of sight
    /// within `radius` cells however dark it is (Blood scent).
    Scent { status: Ref<StatusDef>, radius: i32 },
    /// Its overworld sight at night reaches this many cells farther.
    NightSight { value: i32 },
    /// It sees this percent farther, on every level (The given eye: less far).
    SightPercent { value: i32 },
    /// Its overworld sight by day reaches this many cells farther (Eyes of the heights).
    DaySight { value: i32 },
    /// The lit light it has ready in the Tool slot (a lantern) burns as the light preset `light`
    /// (an id in `data/lights.toml`; Lamplighter), not while hooded.
    LanternLight { light: Ref<LightPreset> },
    /// It sheds light `light` (an id in `data/lights.toml`) wherever it is, always (Inner
    /// light): it sees by it, and so does everything else.
    InnerLight { light: Ref<LightPreset> },
    /// Its eyes are vision profile `profile` (an id in `data/vision.toml`), not its race's
    /// (Deep-eyed; [`crate::world::WorldState::eyes`]); the first such talent's.
    Vision { profile: String },
    /// Blind: it sees nothing, and feels the cells beside it; every living thing within `senses`
    /// cells shows through any wall, and what is not alive never does, until it touches it (Blind
    /// prophet; `perception/seeing.rs`, `world/creatures/unseen.rs`).
    Blind { senses: i32 },
    /// Every living thing in the land now loaded shows through any wall (on a dungeon's floor,
    /// the whole floor's; Hound's blood), what is not alive never; it sees as ever besides
    /// (`perception/seeing.rs`).
    SensesLiving,
    /// It forgets the map of every floor it leaves (Forgetful draught;
    /// `world/levels/travel.rs`).
    ForgetsFloors,
}

/// What an actor's talents of the area do, summed: one field per effect kind, read by one
/// rule each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SensesMods {
    /// Points added to its Notice.
    pub notice: i32,
    /// Points added to its Listen.
    pub listen: i32,
    /// Percent more light its eyes need (negative: less).
    pub threshold_percent: i32,
    /// Cells farther its darkvision reaches.
    pub darkvision: i32,
    /// Statuses whose sufferers it sees in the dark, each within a radius: `(status, radius)`.
    pub scent: Vec<(StatusId, i32)>,
    /// Cells farther it sees on the overworld at night.
    pub night_sight: i32,
    /// Cells farther it sees on the overworld by day.
    pub day_sight: i32,
    /// How much farther it sees, in percent ([`SensesEffect::SightPercent`]).
    pub sight_percent: i32,
    /// The light preset the lit light it has ready (a lantern) burns as, if not its own
    /// (`WorldState::carried_light`; not while hooded).
    pub lantern_light: Option<LightId>,
    /// The light it sheds wherever it is, if any.
    pub inner_light: Option<LightId>,
    /// The vision profile its eyes are, if not its race's (an index into
    /// `Content::vision_profiles`).
    pub vision: Option<usize>,
    /// How far it senses the living, if it is blind.
    pub blind: Option<i32>,
    /// Whether it senses every living thing in the land loaded.
    pub living: bool,
    /// Whether it forgets each floor it leaves.
    pub forgets_floors: bool,
}

impl SensesMods {
    /// Adds what `effect` does.
    pub(crate) fn add(&mut self, content: &Content, effect: SensesEffect) {
        match effect {
            SensesEffect::Notice { value } => self.notice += value,
            SensesEffect::Listen { value } => self.listen += value,
            SensesEffect::ThresholdPercent { value } => self.threshold_percent += value,
            SensesEffect::Darkvision { value } => self.darkvision += value,
            SensesEffect::Scent { status, radius } => {
                self.scent.push((status.id(), radius));
            }
            SensesEffect::NightSight { value } => self.night_sight += value,
            SensesEffect::DaySight { value } => self.day_sight += value,
            SensesEffect::SightPercent { value } => self.sight_percent += value,
            SensesEffect::LanternLight { light } => {
                self.lantern_light = Some(light.id());
            }
            SensesEffect::InnerLight { light } => {
                self.inner_light = Some(light.id());
            }
            SensesEffect::Vision { profile } => {
                self.vision = self.vision.or(content.vision_index(&profile));
            }
            SensesEffect::Blind { senses } => self.blind = self.blind.max(Some(senses)),
            SensesEffect::SensesLiving => self.living = true,
            SensesEffect::ForgetsFloors => self.forgets_floors = true,
        }
    }
}
