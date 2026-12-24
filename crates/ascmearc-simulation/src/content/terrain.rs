//! Terrain definitions (`assets/data/terrain/`).

use super::ContentError;
use super::action::{BASE_TURN, price};
use super::level::LevelKind;
use super::light::LightId;
use super::overworld::Landscape;
use super::table::{Ref, Table};
use crate::chunk::CHUNK;
use crate::color::Rgb;
use crate::dice::Dice;
use crate::geom::Pos;
use crate::time::Duration;
use crate::weather::Weather;
use serde::{Deserialize, Serialize};

/// Index of a terrain definition in [`super::Content::terrain`].
///
/// Ids are assigned in file order when content loads; saves must not assume they are stable
/// across content changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TerrainId(pub u16);

/// Which way a staircase leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StairsDir {
    Up,
    Down,
}

/// How a terrain's name is said in a sentence: with `a`/`an` and `is` (the default), as a plural
/// with `are`, or as a mass noun with `is` and no article.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Noun {
    #[default]
    One,
    Plural,
    Mass,
}

/// How a terrain's shadow from the sun or a moon is drawn (docs/dev/rendering.md "Sun
/// and moon shadows"). The game's light shades whole cells either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShadowShape {
    /// The cell's square: walls, rock, and what is set in them.
    Box,
    /// Its glyph's ink, a footprint stood up as tall as the thing, cast away from the sun: a
    /// statue, a fence post, a standing stone.
    Glyph,
    /// A plant's: its glyph's, joined with the plants beside it into one canopy's shadow, a
    /// forest's one skyline (the owner, 2026-12-20). Things and creatures side by side
    /// keep their own shapes.
    Canopy,
    /// A fence's, a drystone wall's, a closed gate's: its glyph's, joined with the runs beside it
    /// into one band, never with a plant's ragged one (the owner, 2026-12-21).
    Run,
}

/// What a terrain is, declared by every one (docs/dev/rendering.md "Features and their ground"):
/// plain ground, a feature on its ground, or what fills its whole cell. Only plain ground and a
/// form that fills its cell own a background.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    /// Plain ground, what a feature or a door stands on: walkable and open, and no door, stairs,
    /// or light (the loader checks it).
    Ground,
    /// A feature flat on its ground: an altar, a rune, an open door, stairs.
    #[serde(skip)]
    Lies,
    /// A feature standing up on its ground: a tree, a stone, a fence, a table, a bush.
    #[serde(skip)]
    Stands,
    /// A feature set in a wall beside it, drawn over that wall: a wall torch.
    #[serde(skip)]
    InWall,
    /// A wall or a piece of one: rock, a niche, a closed door, a window, a parapet.
    Wall,
    /// A liquid's surface nobody stands on: deep water, a basin of it, lava.
    Liquid,
    /// Its own light: fire, a portal of light.
    Glow,
    /// Land seen from afar: an overworld cell that is no plain ground, the way out of the land.
    Land,
    /// Nothing: the open air.
    Air,
}

/// A terrain's `form` as written: a feature names the plain ground it stands on where neither
/// its cell nor its level says (`form = { stands = "grass" }`).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FormSpec {
    Lies(Ref<TerrainDef>),
    Stands(Ref<TerrainDef>),
    InWall(Ref<TerrainDef>),
    #[serde(untagged)]
    Fills(Form),
}

/// A terrain type as written in content files.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TerrainSpec {
    pub id: String,
    pub name: String,
    /// What look mode adds after its name (an old altar's), if anything.
    #[serde(default)]
    pub description: Option<String>,
    /// A special feature of the ground (an altar, a statue): arriving on it, or beside it if it
    /// cannot be stood on, says so (`world/fixtures/feature.rs`).
    #[serde(default)]
    pub announce: bool,
    /// Its name's number, for look mode, an announced feature, and its verb: one thing
    /// ("A tree."), several ("Buttercups."), or a mass ("Grass.").
    #[serde(default)]
    pub noun: Noun,
    pub glyph: char,
    /// Presentation-only: glyphs the map draws instead of `glyph`, one per cell picked by its
    /// position (a space draws none), e.g. hairline cracks in thin ice.
    #[serde(default)]
    pub variants: String,
    /// Presentation-only: how the map varies its colours over the land, a [`GroundNoise`] of
    /// `data/ground_noise.toml` by name; none by default.
    #[serde(default)]
    pub noise: Option<Ref<GroundNoise>>,
    /// Presentation-only: its glyph keeps its hue under the noise, only lightening and
    /// darkening (a flower's petals); default false.
    #[serde(default)]
    pub petals: bool,
    /// Presentation-only: how shiny its glyph is, 0 (matte, the default) to 1.
    #[serde(default)]
    pub shine: f32,
    /// Presentation-only: how many surfaces of it catch the light apart; default 1.
    #[serde(default = "super::de::n_u8::<1>")]
    pub facets: u8,
    pub fg: Rgb,
    /// Its background; default black. A feature has none of its own.
    #[serde(default)]
    pub bg: Option<Rgb>,
    pub form: FormSpec,
    #[serde(default = "super::de::yes")]
    pub walkable: bool,
    #[serde(default = "super::de::yes")]
    pub transparent: bool,
    /// What a step onto this terrain costs, in percent of a normal step.
    #[serde(default = "super::de::n_u16::<100>")]
    pub move_cost: u16,
    /// Overworld terrain: how long walking its square takes, in percent of a square of open
    /// ground (`CHUNK` steps of 6 s); a map step onto it takes that, slowed by the map's percent.
    pub walk_percent: Option<u16>,
    /// Overworld terrain: the ground of the local area entered from it (`>` on the cell); none
    /// means the cell has no local area.
    pub local: Option<Ref<TerrainDef>>,
    /// Overworld terrain: what its land is like in local areas (the generator of its own local
    /// areas, or what it adds to its neighbors').
    pub landscape: Option<Landscape>,
    /// Overworld terrain with no local area that rises beside them (mountains, a volcano): the
    /// world-field levels a neighbouring local area blends towards on that side, as it does
    /// towards a neighbouring land's (`data/lands.toml`).
    pub levels: Option<super::FieldLevels>,
    /// Overworld terrain where a road crosses a river (a bridge, a ford): on the walk its square
    /// is the river with the road across it on this terrain.
    pub crossing: Option<Ref<TerrainDef>>,
    /// Overworld terrain that is a way through the mountains (the pass): on the walk its square
    /// is rock with a way of this ground cut through it.
    pub cut: Option<Ref<TerrainDef>>,
    /// For a closed door: the terrain it becomes when opened.
    pub opens_to: Option<Ref<TerrainDef>>,
    /// For an open door: the terrain it becomes when closed.
    pub closes_to: Option<Ref<TerrainDef>>,
    /// For a closed door that can be kicked in: a kick breaks it with a chance of the kicker's
    /// Strength in this, and the broken door is gone, its cell the ground it stood on. For a
    /// statue (`statue`): a kick breaks it as digging would, with the same chance.
    pub sturdiness: Option<u8>,
    /// For a closed door that breaks: the pieces of stock it leaves on its cell, broken.
    pub pieces: Option<PiecesSpec>,
    /// A chest: `"shut"`, `"open"`, or `"smashed"`; at most one terrain each.
    pub chest: Option<crate::chest::ChestState>,
    /// The statue a stoned creature leaves (`world/creatures/statue.rs`): at most one
    /// terrain, solid but seen past, breaking (`hardness`), with a `sturdiness`.
    #[serde(default)]
    pub statue: bool,
    /// A shop's glass case (`world/people/goods.rs`): not walkable, breaking (`hardness`).
    #[serde(default)]
    pub case: bool,
    /// A grave (`world/fixtures/graves.rs`): a gravestone, a sealed niche, a lidded
    /// tomb, whose inscription look mode reads.
    #[serde(default)]
    pub grave: bool,
    /// A place for one of the run's dead (`content/burial.rs`): the grave
    /// terrain it becomes when one is laid there.
    pub burial: Option<Ref<TerrainDef>>,
    /// Who a place with `burial` is for: `fallen` (the default, the dead) or `departed` (those
    /// who left by an ending that was a loss, `world/fixtures/graves.rs`).
    pub holds: Option<super::burial::Holds>,
    pub stairs: Option<StairsDir>,
    /// Its `stairs` are a portal, stepped through: said as one, whichever way they go.
    #[serde(default)]
    pub portal: bool,
    /// Light preset the terrain emits (torch sconce, glowing fungus, rune). Opaque terrain (a wall
    /// torch set in its wall) sheds it from its cell into the open cells beside it.
    pub light: Option<Ref<super::LightPreset>>,
    /// How tall it stands for sun shadows, in cells, to a quarter (`0.5`), at most 7.75; default
    /// 1 for opaque terrain, 0 for transparent terrain.
    pub height: Option<f64>,
    /// Presentation only: how its sun and moon shadow is drawn; default `glyph` for a
    /// feature on its `ground`, `box` for the rest.
    pub shadow: Option<ShadowShape>,
    /// Presentation only: by how many percent either way its drawn sun and moon shadow's height
    /// varies over the land, 0 to 100; default 0.
    #[serde(default)]
    pub height_noise: u8,
    /// Under a roof: never lit by the sun or the sky (indoor floors on outdoor levels).
    #[serde(default)]
    pub roofed: bool,
    /// How much of the open ground's snow it holds under the open sky, in percent (0 to 100;
    /// `world/levels/snow.rs`): default 100 for walkable terrain, 0 for the rest.
    pub snow: Option<u8>,
    /// Presentation only: the snow, in cm, that buries its glyph to a faint trace; none, it
    /// stands out of any snow with a little on top.
    pub snow_hides: Option<u8>,
    /// Whether blood stains it; water, lava, and fire do not hold it.
    #[serde(default = "super::de::yes")]
    pub stains: bool,
    /// Whether it is stone (dwarves notice what is hidden on stone).
    #[serde(default)]
    pub stone: bool,
    /// The station it serves as (a makeshift anvil works as an anvil):
    /// a terrain id, one that works as nothing itself.
    pub works_as: Option<Ref<TerrainDef>>,
    /// Whether things grow on it (Bramble calls them up).
    #[serde(default)]
    pub plants: bool,
    /// A plant that follows the leaves' year: the terrain it shows in each phase of it
    /// ([`crate::leaves`]).
    pub seasons: Option<SeasonsSpec>,
    /// How it burns (`world/levels/fire.rs`); none: fire never takes it.
    pub burn: Option<BurnSpec>,
    /// How loud steps onto it are, in percent of the walker's footsteps.
    #[serde(default = "super::de::n_u16::<100>")]
    pub step_noise: u16,
    /// For a door: how loud opening or closing it is; none: silent.
    #[serde(default)]
    pub toggle_noise: u16,
    /// Loudness a sound loses entering the cell; none: 0, or for solid terrain (neither walkable
    /// nor transparent) blocking sound.
    pub muffle: Option<u16>,
    /// Whether it blocks sound though light passes it (no built-in terrain does; there for mods).
    /// Never with `muffle`.
    #[serde(default)]
    pub blocks_sound: bool,
    /// How hard it is to break: a wall that can be dug through or blasted
    /// open, taking this much work; none: it never breaks. Goes with `becomes`.
    pub hardness: Option<u16>,
    /// What a broken wall becomes (rubble): a walkable, transparent terrain.
    pub becomes: Option<Ref<TerrainDef>>,
    /// Solid rock deep in the ground: the terrain it shows as once a cell next to it is broken
    /// open (its wall face).
    pub face: Option<Ref<TerrainDef>>,
    /// Deep water: not walkable, but the player may dive in, and a creature that swims (Swim).
    #[serde(default)]
    pub swim: bool,
    /// Not walkable, but nothing solid: lava, open air, a river, a lake (deep water is `swim`). A foe driven
    /// toward it stops at its brink, unhurt.
    #[serde(default)]
    pub brink: bool,
    /// Water: how ice grows on it.
    pub freeze: Option<FreezeSpec>,
    /// Water: what a cell of it costs electricity crossing it (`[types]` `conducts`); none: it
    /// carries none.
    pub conducts: Option<u16>,
    /// Ice: the thinnest ice that looks like this, in mm; it lies on water.
    pub ice: Option<u16>,
    #[serde(default)]
    pub flows: bool,
    #[serde(default)]
    pub glow: f32,
    #[serde(default)]
    pub haze: f32,
    #[serde(default, deserialize_with = "super::Ref::<super::EffectDef>::name")]
    pub flames: Option<String>,
}

/// How long a burnable terrain must stand beside fire, without a break, before it catches, in
/// seconds of game time, by the weather over its cell (`crate::weather::Weather`): `catch = {
/// clear, overcast, rain, heavy_rain }`. Under a roof and below ground it is `clear`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catch {
    pub clear: u32,
    pub overcast: u32,
    pub rain: u32,
    pub heavy_rain: u32,
}

impl Catch {
    /// Its time under `weather`.
    pub const fn under(&self, weather: Weather) -> u32 {
        match weather {
            Weather::Clear => self.clear,
            Weather::Overcast => self.overcast,
            Weather::Rain => self.rain,
            Weather::HeavyRain => self.heavy_rain,
        }
    }
}

/// The `burn` table of a terrain that burns, as data writes it: [`Burn`] with its terrains by
/// id.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurnSpec {
    pub burns: u32,
    pub catch: Catch,
    #[serde(default)]
    pub leaves: Option<Ref<TerrainDef>>,
    pub burning: Ref<TerrainDef>,
}

/// The `pieces` table of a breakable door as data writes it: its material by name.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PiecesSpec {
    pub material: Ref<super::MaterialDef>,
    pub count: Dice,
}

/// What a closed door leaves of itself on its cell when it breaks: `count` pieces of stock of
/// `material` (`crate::piece`; none when it rolls 0 or less).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pieces {
    pub material: super::MaterialId,
    pub count: Dice,
}

/// How a terrain burns (`world/levels/fire.rs`; docs/dev/world.md): set alight, it turns
/// `burning` for `burns` seconds of game time, then `leaves` (none: the ground it stood on); it
/// catches from a burning neighbour once it has stood beside fire for its `catch` time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Burn {
    /// How long it burns, in seconds of game time.
    pub burns: u32,
    /// How long it must stand beside fire before it catches, by the weather over it.
    pub catch: Catch,
    /// What it leaves once burnt out (scorched earth, a charred tree); none: a feature or a door
    /// that burns away to the ground its cell keeps (`crate::ground`; a web, furniture, a door).
    pub leaves: Option<TerrainId>,
    /// What it is while it burns: a terrain that sheds light, walkable as it is.
    pub burning: TerrainId,
}

/// The `freeze` table of a water terrain as data writes it: [`Freeze`] with
/// the kind of damage the plunge does by name (`damage_type = "cold"`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreezeSpec {
    pub below: i8,
    #[serde(default = "super::de::n_u8::<100>")]
    pub rate: u8,
    pub plunge: Dice,
    /// The kind of damage the plunge does (cold).
    pub damage_type: Option<Ref<super::DamageTypeDef>>,
}

impl FreezeSpec {
    /// The freeze it describes, its plunge of `kind`.
    pub(super) fn resolve(&self, kind: Option<super::DamageTypeId>) -> Freeze {
        Freeze {
            below: self.below,
            rate: self.rate,
            plunge: self.plunge,
            kind,
        }
    }
}

/// How water freezes: the `freeze` table of a water terrain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Freeze {
    /// Ice grows on it while the air is colder than this, in °C: still water at 0, running water
    /// only in a harder frost. It melts above 0.
    pub below: i8,
    /// How fast it grows, in percent of still water's pace (1 to 100).
    pub rate: u8,
    /// The hit points a fall through the ice into it takes (dice; it never takes the last one).
    pub plunge: Dice,
    /// The kind of damage the plunge does (cold), which the one who
    /// falls in resists; `None`: untyped.
    pub kind: Option<super::DamageTypeId>,
}

/// The most a terrain's `walk_percent` may be: a square ten times as slow as open ground.
pub const MOST_WALK_PERCENT: u16 = 1000;

/// How long a map step takes at a normal pace onto terrain whose square walks in `walk_percent`
/// of open ground's time (docs/design/continuous-world.md §9.7): the walk across it, [`CHUNK`]
/// steps of [`BASE_TURN`], scaled by `walk_percent` and then by the map's `map_percent`, to the
/// second.
pub fn map_step(walk_percent: u16, map_percent: u16) -> Duration {
    let walk = BASE_TURN.as_seconds() * CHUNK as u64;
    Duration::seconds(walk * u64::from(walk_percent) * u64::from(map_percent) / 10_000)
}

/// `[terrain.seasons]`: the terrain a plant shows in each phase of the leaves' year, by the
/// phase's id, and in `colours` the colours a phase moves through after its terrain's own (the
/// ruska's yellow, orange, and red).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeasonsSpec {
    pub bare: PhaseSpec,
    pub buds: PhaseSpec,
    pub mouse_ear: PhaseSpec,
    pub fresh: PhaseSpec,
    pub summer: PhaseSpec,
    pub ruska: PhaseSpec,
    pub thinning: PhaseSpec,
    /// More colours a phase moves through, by the phase's id, after its terrain's `fg`.
    #[serde(default)]
    pub colours: std::collections::BTreeMap<String, Vec<Rgb>>,
}

/// A phase's terrain in `[terrain.seasons]`: a terrain's id, or a terrain of its own written as
/// the fields it changes on the plant, its `id` among them (`bare = { id = "withered_grass",
/// glyph = ",", ... }`); a field given replaces the plant's whole.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum PhaseSpec {
    Named(Ref<TerrainDef>),
    Changed(toml::Table),
}

impl PhaseSpec {
    /// Its terrain; `None` for fields without an `id`.
    pub(super) fn id(&self, terrain: &Table<TerrainDef>) -> Option<TerrainId> {
        match self {
            PhaseSpec::Named(id) => Some(id.id()),
            PhaseSpec::Changed(fields) => {
                let id = fields.get("id").and_then(|v| v.as_str())?;
                Some(terrain.id(id).expect("named in the first pass"))
            }
        }
    }
}

impl SeasonsSpec {
    /// Its phases in [`crate::leaves::Phase::ALL`] order.
    pub(super) fn phases(&self) -> [&PhaseSpec; 7] {
        [
            &self.bare,
            &self.buds,
            &self.mouse_ear,
            &self.fresh,
            &self.summer,
            &self.ruska,
            &self.thinning,
        ]
    }
}

/// A deciduous plant's year ([`crate::leaves`]): the plant in leaf that declares it (what the
/// generators place), the terrain it shows in each phase, and the colours each phase moves
/// through.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seasons {
    /// The plant in leaf.
    pub own: TerrainId,
    /// The terrain of each phase, in [`crate::leaves::Phase::ALL`] order.
    pub phases: [TerrainId; 7],
    /// The colours each phase moves through, in the same order: its terrain's `fg` first (the
    /// client lerps them by the leaves' progress).
    pub stops: [Vec<Rgb>; 7],
}

impl Seasons {
    /// The terrain the plant shows in `phase`.
    pub fn look(&self, phase: crate::leaves::Phase) -> TerrainId {
        self.phases[phase as usize]
    }
}

/// Presentation-only (`data/ground_noise.toml`): a terrain's colours varied over the land by the map shader's noise
/// fields (`console.wgsl`'s `ground_noise`), keyed to level position: its background's linear
/// colour is multiplied by `low` where the noise is low, by `high` where it is high, and by a
/// blend between (dry and lush grass, dry and wet earth, clean and sooty stone); its glyph's by
/// the blend at its cell's middle, or by that blend's brightness only for petals. The noise is the broad field, with `fine` of the fine one
/// blended in.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundNoise {
    pub id: String,
    pub low: [f32; 3],
    pub high: [f32; 3],
    #[serde(default)]
    pub fine: f32,
    /// Whether the grounds that name it run into one another where two of them meet.
    #[serde(default)]
    pub blends: bool,
}

super::table::record!(GroundNoise = "ground noise");

/// Parses `data/ground_noise.toml`: each factor of `low` and `high` within 0 to 3, and `fine`
/// within 0 to 1.
pub(super) fn parse_noise(file: &str, text: &str) -> Result<Table<GroundNoise>, ContentError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NoiseFile {
        noise: Vec<GroundNoise>,
    }
    let err = |m: String| ContentError::new(file, m);
    let parsed: NoiseFile = toml::from_str(text).map_err(|e| err(e.to_string()))?;
    if let Some(n) = parsed.noise.iter().find(|n| {
        !(n.low.iter().chain(&n.high)).all(|f| (0.0..=3.0).contains(f))
            || !(0.0..=1.0).contains(&n.fine)
    }) {
        return Err(err(format!(
            "ground noise `{}`: factors must be between 0 and 3, `fine` between 0 and 1",
            n.id
        )));
    }
    Table::new(parsed.noise.into_iter().map(|n| (file, n)))
}

/// A resolved terrain definition.
#[derive(Clone, Debug)]
pub struct TerrainDef {
    pub id: String,
    pub name: String,
    /// What look mode says of it after its name, if anything (an old altar's).
    pub description: Option<String>,
    /// A special feature of the ground (an altar, a faint rune, a statue): arriving
    /// on it, or beside it if it is not walkable, says so (`world/fixtures/feature.rs`).
    pub announce: bool,
    /// Its name's number ([`Noun`]).
    pub noun: Noun,
    pub glyph: char,
    /// Presentation-only: glyphs the map draws in place of `glyph`, one per cell
    /// ([`TerrainDef::glyph_at`]); empty: always `glyph`.
    pub variants: Vec<char>,
    /// Presentation-only: how the map varies its colours over the land; `None` never.
    pub noise: Option<Ref<GroundNoise>>,
    /// Presentation-only: its glyph keeps its hue under the noise (a flower's petals).
    pub petals: bool,
    /// Presentation-only: how shiny its glyph is, 0 (matte) to 1 (ice, wet stone): the painted
    /// highlights on it (docs/dev/rendering.md "Painted highlights").
    pub shine: f32,
    /// Presentation-only: how many separate surfaces of it catch the light, each a highlight
    /// of its own: 1 smooth, more for crystal or broken ice.
    pub facets: u8,
    pub fg: Rgb,
    /// Its background. A feature's is its default ground's: the map draws a feature over the
    /// ground its cell knows ([`crate::perception::PerceptionView::ground`]).
    pub bg: Rgb,
    /// A feature's (its `form`'s) ground where neither its cell (`LevelState::ground`) nor its
    /// level (`LevelState::floor`) says; `None` for any other terrain.
    pub ground: Option<TerrainId>,
    pub form: Form,
    pub walkable: bool,
    /// Sight and light pass it: the one fact behind line of sight and light masks
    /// (`LevelState::is_opaque`).
    pub transparent: bool,
    /// What a step onto this terrain costs, in percent of a normal step (the `step` action's
    /// cost): 100 is a normal step, 200 (shallow water) takes twice as long. Always at least 1.
    /// Local levels only: on the overworld a step takes the terrain's [`TerrainDef::map_step`].
    pub move_cost: u16,
    /// Overworld terrain: how long walking its square on the walk takes, in percent of a square
    /// of open ground ([`CHUNK`] steps of [`BASE_TURN`]): 100 for a road and open land, more
    /// where trees and bog slow a crossing (1 to [`MOST_WALK_PERCENT`]). Every walkable terrain
    /// on the overworld has it.
    pub walk_percent: Option<u16>,
    /// Overworld terrain: how long a map step onto it takes at a normal pace ([`map_step`] of
    /// its `walk_percent` and the map's percent, `[map]` of `data/rules/tuning.toml`), filled in
    /// once the tuning loads.
    pub map_step: Option<Duration>,
    /// Overworld terrain: the ground of the local area entered from a cell of it; `None` if such
    /// cells have no local area (roads have one; bridges and locations do not).
    pub local: Option<TerrainId>,
    /// Overworld terrain: what its land is like in local areas. Every terrain with a `local`
    /// ground has a land or road landscape.
    pub landscape: Option<Landscape>,
    /// Overworld terrain with no local area: the world-field levels a neighbouring local area
    /// blends towards on the side facing it (mountains: a low rock level, so crags close most of
    /// that side; `mapgen/local/fields.rs`).
    pub levels: Option<super::FieldLevels>,
    /// Overworld terrain where a road crosses a river (a bridge, a ford): on the walk its square
    /// is the river with the road across it laid as this terrain where it is over the water
    /// (`mapgen/local/crossing.rs`).
    pub crossing: Option<TerrainId>,
    /// Overworld terrain that is a way through the mountains (the pass): on the walk its square
    /// is rock with a way of this ground cut through it (`mapgen/fill.rs`).
    pub cut: Option<TerrainId>,
    pub opens_to: Option<TerrainId>,
    pub closes_to: Option<TerrainId>,
    /// Gameplay: a closed door a kick can break, its sturdiness: a kick breaks it with a chance
    /// of the kicker's Strength score in this ([`crate::door::kick_breaks`]), and the broken door
    /// is gone, its cell the ground it stood on (`World::break_door`). `None`: kicks never break
    /// it. (Digging and blasts break walls, `breaks`, never doors.)
    pub kicked_in: Option<u8>,
    /// Gameplay: what a door that breaks leaves on its cell (`kicked_in`): pieces of its
    /// material's stock. `None`: nothing.
    pub pieces: Option<Pieces>,
    /// Gameplay: a chest's terrain, and in which state; its band, lock, and
    /// contents are per-cell state (`LevelState::chests`, `locks`).
    pub chest: Option<crate::chest::ChestState>,
    /// Gameplay: the statue a stoned creature leaves, with the sturdiness a
    /// kick breaks it against as digging would ([`crate::door::kick_breaks`]); what it held is
    /// per-cell state (`LevelState::statues`). `None`: no statue.
    pub statue: Option<u8>,
    /// Gameplay: a shop's glass case, which shows what it holds and any kick breaks.
    pub case: bool,
    /// Presentation-only: a grave, whose inscription (its legend's
    /// `epitaph`, or one of the run's dead laid there) look mode reads (`world/fixtures/graves.rs`).
    pub grave: bool,
    /// Presentation-only: a place for one of the run's dead (`content/burial.rs`), and the grave it
    /// becomes when one is laid there: the same in every rule (checked at load).
    pub burial: Option<TerrainId>,
    /// Presentation-only: who a place (`burial`) is for, the fallen or the departed.
    pub holds: super::burial::Holds,
    pub stairs: Option<StairsDir>,
    /// Whether its `stairs` are a portal: said as one, not as a staircase.
    pub portal: bool,
    /// Light this terrain emits, if any. From an opaque cell (a wall torch) it shines into the
    /// open cells beside it, never through the cell itself (`light::cache::Mask::compute`).
    pub light: Option<LightId>,
    /// Gameplay: how tall it stands, in quarter cells ([`crate::light::HEIGHT_ONE`]), for sun
    /// shadows ([`crate::light::Sun`]); 0 casts none; the tallest bounds how far a shadow can
    /// reach.
    pub height: u8,
    /// Presentation-only: how its sun and moon shadow is drawn.
    pub shadow: ShadowShape,
    /// Presentation-only: by how many percent either way its drawn sun and moon shadow's height
    /// varies over the land (`Solid::height_noise`).
    pub height_noise: u8,
    /// Gameplay: under a roof, so never lit by the sun or the sky.
    pub roofed: bool,
    /// Gameplay: how much of the open ground's snow it holds under the open sky, in percent
    /// (`world/levels/snow.rs`).
    pub snow: u8,
    /// Presentation-only: the snow, in cm, that buries its glyph to a trace; `None` stands out.
    pub snow_hides: Option<u8>,
    /// Presentation-only: whether blood stains it; water, lava, and fire do
    /// not hold it.
    pub stains: bool,
    /// Gameplay: stone, worked or not: dwarves notice the hidden features
    /// on it in passing (a secret door in a stone wall, a trap in a stone floor).
    pub stone: bool,
    /// Gameplay: the station it serves as, its own terrain otherwise (a makeshift anvil works
    /// as the anvil: every recipe's station test and the anvil's walk-in read it through
    /// [`crate::content::Content::works_as`], the one read).
    pub works_as: Option<TerrainId>,
    /// Gameplay: things grow on it: a spell with `only_terrain = "plants"`
    /// takes only those standing on it (Bramble).
    pub plants: bool,
    /// Gameplay: a deciduous plant's year, on every terrain of it ([`Seasons`]); `None`: it
    /// keeps one look all year.
    pub leaves: Option<std::sync::Arc<Seasons>>,
    /// Gameplay: how fire takes it ([`Burn`]); `None`: it never burns.
    pub burn: Option<Burn>,
    /// Derived, presentation: what a fire leaves (another terrain's `burn.leaves`: scorched
    /// earth, a charred tree), which shows the burn itself, so ground fire chars it no further
    /// ([`crate::scorch::burn_out`]).
    pub remains: bool,
    /// Gameplay: how loud steps onto it are, in percent of the walker's footsteps
    /// ([`crate::noise::noise`]): water splashes (200), grass is soft (70).
    pub step_noise: u16,
    /// Gameplay: for a door, how loud opening it (a closed door) or closing it (an open one) is;
    /// 0 is silent.
    pub toggle_noise: u16,
    /// Gameplay: the loudness a sound loses entering the cell ([`crate::noise::propagate`]);
    /// `None` blocks sound (solid terrain without a `muffle`: walls, rock, trees; and what has
    /// `blocks_sound`). A closed door muffles.
    pub muffle: Option<u16>,
    /// Gameplay: whether it breaks (dug through with a tool, blasted open by an explosion), how
    /// hard it is, and what it becomes; `None`: it never breaks (doors, trees, mountains). Cells
    /// on a level's edge never break, whatever their terrain.
    pub breaks: Option<Breakable>,
    /// Gameplay: solid rock that shows as this terrain once a cell next to it is broken open
    /// (rock bared by a dig shows its face, a wall), as generated levels turn rock that touches
    /// open ground into walls.
    pub face: Option<TerrainId>,
    /// Gameplay: deep water, which nothing walks but the player and a swimming creature may enter
    /// (`world/levels/swim.rs`); `walkable` is false, which keeps it out of everything else.
    pub swim: bool,
    /// Gameplay: not walkable, yet nothing solid to strike (lava, open air, a river, a lake): a knockback stops
    /// at its brink with no slam (`world/combat/knockback.rs`), as at deep water (`swim`).
    pub brink: bool,
    /// Gameplay: water that freezes, and how ([`crate::ice`]).
    pub freeze: Option<Freeze>,
    /// Gameplay: what a cell of it costs electricity the water carries
    /// (`world/magic/spell_arc.rs`), above 0; `None`: it carries none (dry ground, ice).
    pub conducts: Option<u16>,
    /// Gameplay: ice of at least this many mm looks like this terrain (thin ice, ice, thick ice),
    /// up to the next such terrain's; it covers water ([`crate::ice`]).
    pub ice: Option<u16>,
    /// Running water ([`TerrainDef::flows`]).
    pub(super) flows: bool,
    /// Presentation-only: how much the glyph glows (bloom), 0 to 1.
    pub glow: f32,
    /// Presentation-only: strength of the heat haze rising above the cell, 0 to 1.
    pub haze: f32,
    /// Presentation-only: the spell effect (`data/effects.toml`, a burst's) whose flames burn on
    /// every cell of it the player sees, for as long as it is this terrain (a burning web).
    pub flames: Option<String>,
}

super::table::record!(TerrainDef: TerrainId = "terrain");

/// How a wall breaks: dug through with a tool, or blasted open by an
/// explosion whose blast is greater than its hardness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Breakable {
    /// The work it takes to dig through ([`crate::world::dig_work`]: a pick-axe at Strength 10
    /// does 10 a dig), so a wall of hardness 600 takes a pick-axe 60 digs at Strength 10. An
    /// explosion breaks it when its blast is greater.
    pub hardness: u16,
    /// What it becomes: walkable, transparent rubble.
    pub becomes: TerrainId,
}

impl TerrainDef {
    /// The energy price of stepping onto this terrain on a level of `kind` for an actor whose
    /// step costs `step` (the rules ask through
    /// [`crate::world::LevelState::step_price`]): on the overworld the step's cost over the
    /// terrain's [`TerrainDef::map_step`]; elsewhere the step's cost scaled by its `move_cost` percent
    /// over the 6-second base ([`BASE_TURN`]). The actor's speed decides how long it takes.
    pub fn step_price(&self, step: u32, kind: LevelKind) -> i64 {
        match (kind, self.map_step) {
            (LevelKind::Overworld, Some(journey)) => price(step, journey),
            _ => (price(step, BASE_TURN) * i64::from(self.move_cost) / 100).max(1),
        }
    }

    /// Presentation-only: the glyph the map draws for this terrain at level cell `p`: one of its
    /// `variants` picked by a hash of the position (so neighbors differ, and a cell keeps its
    /// glyph), else its `glyph`. Look mode and dumps name it by `glyph`.
    pub fn glyph_at(&self, p: Pos) -> char {
        if self.variants.is_empty() {
            return self.glyph;
        }
        let h = (p.x as u32).wrapping_mul(0x9e37_79b1) ^ (p.y as u32).wrapping_mul(0x85eb_ca77);
        let h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
        self.variants[(h ^ (h >> 13)) as usize % self.variants.len()]
    }

    pub fn is_ground(&self) -> bool {
        self.form == Form::Ground
    }

    /// Stands on ground its cell keeps under it: a feature, or a door (a closed one has a
    /// background of its own, an open one is a feature).
    pub fn stands_on_ground(&self) -> bool {
        self.ground.is_some() || self.is_door()
    }

    /// Is on the ground its cell keeps under it, and so under that ground's roof: what
    /// [`Self::stands_on_ground`], and a fire or a light burning there.
    pub fn on_ground(&self) -> bool {
        self.stands_on_ground() || self.form == Form::Glow
    }

    /// Stands up on the ground of its cell (a tree, a table, a wall torch): the one answer the
    /// snow's cap, the drop shadows, and the light's objects in the open all ask.
    pub fn stands_up(&self) -> bool {
        matches!(self.form, Form::Stands | Form::InWall)
    }

    /// How tall it stands for the sky's shadows its glyph casts, in quarter cells: its height,
    /// the game's own; 0 for a box, whose shadow is the game's, whole cells.
    pub fn glyph_shadow_height(&self) -> u8 {
        match self.shadow {
            ShadowShape::Box => 0,
            ShadowShape::Glyph | ShadowShape::Canopy | ShadowShape::Run => self.height,
        }
    }

    /// The tallest its glyph's shadow may be drawn for, in quarter cells: that height with all of
    /// its `height_noise`.
    pub fn tallest_drawn(&self) -> u8 {
        let most = u32::from(self.glyph_shadow_height()) * (100 + u32::from(self.height_noise));
        most.div_ceil(100) as u8
    }

    pub fn is_closed_door(&self) -> bool {
        self.opens_to.is_some()
    }

    pub fn is_open_door(&self) -> bool {
        self.closes_to.is_some()
    }

    /// A shut chest: opened, kicked, picked, and knocked as a closed door is.
    pub fn is_shut_chest(&self) -> bool {
        self.chest == Some(crate::chest::ChestState::Shut)
    }

    /// A door, closed or open: what a trap on it belongs to.
    pub fn is_door(&self) -> bool {
        self.is_closed_door() || self.is_open_door()
    }

    /// Walkable, or a closed door one opens (a locked one too): the terrain of a way
    /// (`mapgen::connect::Ways`).
    pub fn is_way(&self) -> bool {
        self.walkable || self.is_closed_door()
    }

    /// Running water: every cell of it has a [`super::Flow`].
    pub fn flows(&self) -> bool {
        self.flows
    }

    /// Not walkable but nothing solid either: deep water, lava, open air, a river or a lake. A
    /// body driven toward it stops at its brink, unhurt (`World::drive_step`).
    pub fn is_soft_stop(&self) -> bool {
        !self.walkable && (self.swim || self.brink)
    }

    /// Ground one simply walks on: walkable, and neither stairs, a door, nor giving light (dev
    /// views mark such cells of a special room).
    pub fn is_plain_ground(&self) -> bool {
        self.walkable
            && self.stairs.is_none()
            && self.light.is_none()
            && !self.is_closed_door()
            && !self.is_open_door()
            && self.chest.is_none()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_noise_unknown_or_out_of_range_is_refused() {
        crate::test_support::refused(&[
            (
                "data/terrain/490-grass.toml",
                "noise = \"lush\"",
                "noise = \"nope\"",
                "unknown ground noise `nope`",
            ),
            (
                "data/ground_noise.toml",
                "low = [1.5, 0.7, 0.05]",
                "low = [3.5, 0.7, 0.05]",
                "ground noise `lush`: factors must be between 0 and 3",
            ),
            (
                "data/terrain/640-pine.toml",
                "height_noise = 40",
                "height_noise = 101",
                "data/terrain/640-pine.toml: terrain `pine`: `height_noise` must be 0 to 100",
            ),
        ]);
    }
}
