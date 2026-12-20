//! The lands of the overworld's local areas (`assets/data/lands.toml`; docs/dev/overworld.md):
//! for each [`Landscape`] with a local area of its own, the generator that grows it and its
//! numbers: its levels of the world fields (where woods, pines, rock, and pools stand), its
//! springs, the chances of a pond and ruins, the deer, the wild beast, and the glade kept clear
//! around the middle. `mapgen/local/` builds by them.
//!
//! Every land has a table, and only lands: a road cell is made as the land of most of its
//! neighbors, and river and lake cells have no local area. One more table, `[mountains]`, holds
//! the springs and the elevation of the cells that are neither walkable nor water (mountains, the
//! volcano), which have no local area but where streams rise (`mapgen/local/fall.rs`), and
//! `[rivers]` the bands rivers and brooks run in. Without the file the lands are
//! [`Lands::default`], the numbers the file held when it was made.

use super::{ContentError, Landscape};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The landscapes that are land, each with its table.
const LANDS: [Landscape; 7] = [
    Landscape::Plains,
    Landscape::Grassland,
    Landscape::Forest,
    Landscape::DenseForest,
    Landscape::Hills,
    Landscape::Swamp,
    Landscape::Farmland,
];

/// The mountains without the file.
const MOUNTAINS: Mountains = Mountains {
    springs: 40,
    elevation: 600,
    rise: 50,
    give: 24,
};

/// The rivers without the file.
const RIVERS: Rivers = Rivers {
    speed: 100,
    river: RiverBand::new((9, 14), 3, (30, 15)),
    brook: RiverBand::new((3, 3), 0, (12, 6)),
    calm: 40,
    lead: 8,
};

/// The most a land gives in to another, in columns: a square (no square is entered past its
/// middle).
const MOST_GIVE: i32 = 120;

/// The landscapes that are not land: they get no table.
const NOT_LANDS: [Landscape; 3] = [Landscape::Road, Landscape::River, Landscape::Lake];

/// How a land's local areas are grown (`lands.toml`'s `generator`): a kind and its numbers
/// (`cover.rs`, and a module per kind built since docs/design/level-generators.md §6: `open.rs`,
/// `woods.rs`, `terraces.rs`, `fen.rs`, `farm.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LandKind {
    /// Open country (plains, grassland; design §6.2): everything placed by the lie of the land.
    Open(Open),
    /// Stands by age, crossed by trails worn between the places animals go (forest and dense
    /// forest; design §6.1, `mapgen/local/woods.rs`).
    Woods(Woods),
    /// Terraces (hills; design §6.3): the lie of the land cut into shelves, crags between them.
    Terraces(Terraces),
    /// A fen (swamp; design §6.4): pools, deep in the middle, joined by channels, with reeds on
    /// the shores and trees on the hummocks.
    Fen(Fen),
    /// Fields (farmland; design §6.5, `mapgen/local/farm.rs`): a world-wide grid of field blocks
    /// behind fences, walls, and hedges, with lanes between them.
    Fields(FieldBlocks),
}

/// The numbers of the `fields` kind (`mapgen/local/farm.rs`): how far apart the block grid's
/// lines lie, and how likely each use and each boundary of a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBlocks {
    /// Columns between the north–south lines and rows between the east–west ones, before each
    /// line is shifted by up to a third of that.
    pub block: (i32, i32),
    /// The weight of each use of a block.
    pub uses: FieldUses,
    /// The weight of each boundary of a block.
    pub bounds: FieldBounds,
}

/// What a block of farmland is used for, each as likely as its weight. A ploughed, stubbled, or
/// cropped block is cut into strips, each strip one of the three by the same weights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldUses {
    pub plough: u32,
    pub stubble: u32,
    pub crop: u32,
    /// Grass.
    pub pasture: u32,
    /// Tall grass and flowers.
    pub fallow: u32,
    /// Trees in rows.
    pub orchard: u32,
}

/// What stands on a block's lines, each as likely as its weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldBounds {
    pub fence: u32,
    /// A drystone wall.
    pub wall: u32,
    /// A hedge of bushes.
    pub hedge: u32,
}

/// A fen's numbers (`mapgen/local/fen.rs`): bands of the wetness field measured from the land's
/// water level (`levels.wetness`), in the field's points (0 to 1000), and shares per thousand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fen {
    /// Deep water where the wetness rises this far above the water level (and still water lies
    /// all around).
    pub deep: i32,
    /// The shore: marsh this far below the water level, with reeds.
    pub shore: i32,
    /// Reeds per thousand cells of the shore.
    pub reeds: u32,
    /// The hummocks: grass from this far below the water level on (channels never cross them).
    pub hummock: i32,
    /// Trees per thousand hummock cells where the canopy rises above its level.
    pub trees: u32,
    /// Dead trees per thousand hummock cells.
    pub dead_trees: u32,
}

/// Open country's numbers (`mapgen/local/open.rs`): levels of its own world fields, 0 to 1000
/// (shaped as the others, so the shares in `lands.toml`'s comment hold), and how often a crest
/// has a boulder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// Still water in the lowest hollows, where the lie of the land is below it.
    pub water: i32,
    /// The hollows, below it: green grass, flowers, copses.
    pub hollow: i32,
    /// The crests, above it: dry grass, a boulder, a lone tree on the highest point in sight.
    /// Between the hollows and the crests lie the slopes, with tall grass.
    pub crest: i32,
    /// Flowers in the hollows where the blooms field rises above it.
    pub flowers: i32,
    /// Boulders per thousand crest cells.
    pub boulders: i32,
    /// The copses' woods: permille of the cells deep in them that hold a tree.
    pub trees: i32,
    /// Percent of the other open cells in the copses that are bushes.
    pub undergrowth: i32,
    /// Percent of the copses' trees that are leafy; the rest are conifers (#3543).
    pub leafy: i32,
}

/// The numbers of the `woods` kind (docs/design/level-generators.md §6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Woods {
    /// The most clearings whose middles the trails lead to (per 80 × 40 cells), largest first.
    pub clearings: u32,
    /// The most trails added beyond the spanning tree, each between two places far apart along
    /// the trails and near through the wood.
    pub loops: u32,
    /// Percent of the trees inside the woods' edge that are leafy in an old or middle stand
    /// (#3543); the rest are conifers. The woods' edge grows leafy trees.
    pub leafy: u32,
    /// The same in a young stand, where birch springs up first.
    pub young: u32,
    /// Percent of the conifers that are spruces, by a hash of the place; the rest are pines.
    pub spruce: u32,
}

/// The terraces' numbers (`mapgen/local/terraces.rs`): where the shelves begin on the lie of the
/// land (0 to 1000, a world field shaped as the others, so the shares in `lands.toml`'s comment
/// hold), and how often the scree, the shelves' backs, and the top shelf hold something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terraces {
    /// The lie where each shelf above the lowest begins, rising: four shelves.
    pub shelves: [i32; 3],
    /// Boulders per thousand cells of scree, at the foot of a crag.
    pub scree: i32,
    /// Pines per thousand cells of a shelf's back, just beyond its scree.
    pub pines: i32,
    /// Standing stones per thousand cells of the top shelf.
    pub stones: i32,
    /// The hills' woods: permille of the cells deep in them that hold a tree.
    pub trees: i32,
    /// Percent of the other open cells in the hills' woods that are bushes.
    pub undergrowth: i32,
    /// Percent of the hills' woods' trees that are leafy; the rest are conifers (#3543).
    pub leafy: i32,
}

/// A land's wild beast and how many roam (as the deer graze).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beast {
    /// The creature's id (checked against `data/creatures/` when the file loads).
    pub creature: String,
    /// How many, least and most.
    pub count: (i32, i32),
}

/// A land's level of each world field (`mapgen/local/noise.rs`, docs/design/level-generators.md
/// §7.2), from 0 to 1000: where the field rises above it, the class it stands for (1000: never).
/// Near a side the levels blend halfway towards the neighbor's, so the classes run on across.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldLevels {
    /// Woods above it.
    pub canopy: i32,
    /// Young stands above it (old below; what each grows is its kind's: the woods' young stands
    /// are leafy, their old ones pines).
    pub age: i32,
    /// Rock (crags) above it.
    pub height: i32,
    /// Standing water (pools) above it.
    pub wetness: i32,
}

impl FieldLevels {
    /// Each level `f` of `self` and `other`'s together, in a field-by-field fold.
    pub fn zip(self, other: Self, f: impl Fn(i32, i32) -> i32) -> Self {
        Self {
            canopy: f(self.canopy, other.canopy),
            age: f(self.age, other.age),
            height: f(self.height, other.height),
            wetness: f(self.wetness, other.wetness),
        }
    }
}

/// One land: its generator and its numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandDef {
    pub kind: LandKind,
    /// Its levels of the world fields.
    pub levels: FieldLevels,
    /// Percent chance of a pond.
    pub pond: u32,
    /// Springs per thousand cells (`mapgen/local/fall.rs`): each a stream that runs down to the
    /// water.
    pub springs: u32,
    /// The elevation of its overworld cells, lowest and highest (`mapgen/local/fall.rs`): water
    /// runs downhill. A river or a lake is 0.
    pub elevation: (i32, i32),
    /// Percent chance of ruins (an outdoor vault).
    pub ruins: u32,
    /// How many deer graze, least and most.
    pub deer: (i32, i32),
    pub beast: Option<Beast>,
    /// Half-width of the glade kept clear around the middle, in columns, least and most.
    pub glade: (i32, i32),
    /// How far it gives in to another land at a border, in columns (`mapgen/local/borders.rs`).
    pub give: i32,
}

/// Every land's [`LandDef`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lands {
    lands: BTreeMap<Landscape, LandDef>,
    mountains: Mountains,
    borders: Borders,
    rivers: Rivers,
}

/// The noise the borders between lands are shaped by (`[borders]`, `mapgen/local/borders.rs`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Borders {
    /// The octaves of the world field a border wanders by: lattice steps (rows) and weights.
    pub octaves: Vec<(i32, i32)>,
    /// Percent the field is spread about its middle before it is read, folded back where it
    /// overshoots, so it wanders across the band.
    pub spread: i32,
    /// The most a hash of a cell moves its place in the band, in the field's points, where the
    /// two lands give alike (less as the harder gives less).
    pub jitter: i32,
}

impl Default for Borders {
    fn default() -> Self {
        Self {
            octaves: vec![(60, 3), (20, 1)],
            spread: 200,
            jitter: 300,
        }
    }
}

/// The cells that are neither walkable nor water (mountains, the volcano): their springs and
/// their elevation, above every land's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mountains {
    /// Springs per thousand cells.
    pub springs: u32,
    /// The elevation of a cell at the foot (beside land or water).
    pub elevation: i32,
    /// How much higher each cell further in stands.
    pub rise: i32,
    /// How far its rock reaches into the land beside it, in columns (`mapgen/local/borders.rs`).
    pub give: i32,
}

/// The bands rivers and brooks run in on the walk (`[rivers]`, its fields told in the file;
/// `mapgen/local/water.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rivers {
    pub speed: u16,
    pub river: RiverBand,
    pub brook: RiverBand,
    pub calm: u16,
    pub lead: u8,
}

/// A river's or a brook's band (`[rivers]`' `river`, `brook`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RiverBand {
    pub half: (u8, u8),
    pub bend: u8,
    pub wind: (u8, u8),
}

impl RiverBand {
    const fn new(half: (u8, u8), bend: u8, wind: (u8, u8)) -> Self {
        Self { half, bend, wind }
    }
}

impl Lands {
    /// The land of `landscape`; `None` for a road, a river, or a lake.
    pub fn get(&self, landscape: Landscape) -> Option<&LandDef> {
        self.lands.get(&landscape)
    }

    /// The cells that are neither walkable nor water (mountains, the volcano).
    pub fn mountains(&self) -> &Mountains {
        &self.mountains
    }

    /// The noise the borders between lands are shaped by.
    pub fn borders(&self) -> &Borders {
        &self.borders
    }

    pub fn rivers(&self) -> &Rivers {
        &self.rivers
    }
}

impl Default for Lands {
    fn default() -> Self {
        let open = |water, hollow, crest, flowers, boulders| {
            LandKind::Open(Open {
                water,
                hollow,
                crest,
                flowers,
                boulders,
                trees: 700,
                undergrowth: 20,
                leafy: 30,
            })
        };
        let terraces = |shelves, scree, pines, stones| {
            LandKind::Terraces(Terraces {
                shelves,
                scree,
                pines,
                stones,
                trees: 600,
                undergrowth: 10,
                leafy: 30,
            })
        };
        let land = |kind,
                    [canopy, age, height, wetness]: [i32; 4],
                    (pond, springs, ruins),
                    elevation,
                    (deer, glade, give)| {
            LandDef {
                kind,
                levels: FieldLevels {
                    canopy,
                    age,
                    height,
                    wetness,
                },
                pond,
                springs,
                elevation,
                ruins,
                deer,
                beast: None,
                glade,
                give,
            }
        };
        let beast = |creature: &str| {
            Some(Beast {
                creature: creature.to_string(),
                count: (0, 1),
            })
        };
        let lands = [
            land(
                open(140, 380, 560, 780, 6),
                [760, 675, 880, 1000],
                (25, 8, 15),
                (200, 260),
                ((0, 1), (4, 6), 64),
            ),
            land(
                open(190, 440, 660, 700, 3),
                [680, 715, 920, 1000],
                (45, 12, 15),
                (220, 280),
                ((1, 2), (4, 6), 64),
            ),
            LandDef {
                beast: beast("boar"),
                ..land(
                    LandKind::Woods(Woods {
                        clearings: 6,
                        loops: 2,
                        leafy: 10,
                        young: 40,
                        spruce: 50,
                    }),
                    [405, 590, 900, 1000],
                    (25, 15, 15),
                    (260, 330),
                    ((0, 2), (7, 10), 80),
                )
            },
            LandDef {
                beast: beast("lynx"),
                ..land(
                    LandKind::Woods(Woods {
                        clearings: 2,
                        loops: 1,
                        leafy: 5,
                        young: 30,
                        spruce: 65,
                    }),
                    [320, 445, 900, 1000],
                    (15, 15, 10),
                    (300, 370),
                    ((0, 1), (6, 8), 80),
                )
            },
            LandDef {
                beast: beast("badger"),
                ..land(
                    terraces([380, 500, 620], 150, 120, 1),
                    [770, 410, 880, 1000],
                    (15, 30, 30),
                    (380, 480),
                    ((0, 0), (4, 6), 56),
                )
            },
            land(
                LandKind::Fen(Fen {
                    deep: 140,
                    shore: 60,
                    reeds: 450,
                    hummock: 250,
                    trees: 600,
                    dead_trees: 40,
                }),
                [740, 1000, 1000, 605],
                (0, 0, 10),
                (100, 140),
                ((0, 0), (4, 6), 64),
            ),
            land(
                LandKind::Fields(FieldBlocks {
                    block: (18, 9),
                    uses: FieldUses {
                        plough: 3,
                        stubble: 2,
                        crop: 3,
                        pasture: 3,
                        fallow: 1,
                        orchard: 1,
                    },
                    bounds: FieldBounds {
                        fence: 3,
                        wall: 2,
                        hedge: 3,
                    },
                }),
                [880, 600, 1000, 1000],
                (10, 8, 35),
                (210, 270),
                ((0, 0), (2, 3), 24),
            ),
        ];
        Self {
            lands: LANDS.into_iter().zip(lands).collect(),
            mountains: MOUNTAINS,
            borders: Borders::default(),
            rivers: RIVERS,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LandSpec {
    generator: LandKind,
    levels: FieldLevels,
    pond: u32,
    springs: u32,
    elevation: (i32, i32),
    ruins: u32,
    deer: (i32, i32),
    #[serde(default)]
    beast: Option<BeastSpec>,
    glade: (i32, i32),
    give: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeastSpec {
    creature: String,
    count: (i32, i32),
}

impl Lands {
    /// Parses `data/lands.toml`: a table for every land and none for a road, a river, or a lake;
    /// shares in permille and chances in percent; ranges least first; beasts that are known
    /// creatures.
    fn parse(file: &str, text: &str, content: &super::Content) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(file, m);
        let mut parsed: BTreeMap<String, toml::Value> =
            toml::from_str(text).map_err(|e| err(e.to_string()))?;
        let mountains = match parsed.remove("mountains") {
            Some(table) => {
                let spec = Mountains::deserialize(table)
                    .map_err(|e| err(format!("`[mountains]`: {e}")))?;
                if spec.springs > 1000 {
                    let n = spec.springs;
                    return Err(err(format!(
                        "`mountains.springs`: {n} is over 1000 per thousand"
                    )));
                }
                if spec.rise < 1 {
                    let n = spec.rise;
                    return Err(err(format!(
                        "`mountains.rise`: {n} must be 1 or more: a range rises inwards"
                    )));
                }
                spec
            }
            None => MOUNTAINS,
        };
        let give = |key: &str, n: i32| match n {
            0..=MOST_GIVE => Ok(n),
            _ => Err(err(format!("`{key}`: {n} is not from 0 to {MOST_GIVE}"))),
        };
        give("mountains.give", mountains.give)?;
        let borders = match parsed.remove("borders") {
            Some(table) => {
                let spec =
                    Borders::deserialize(table).map_err(|e| err(format!("`[borders]`: {e}")))?;
                if spec.octaves.is_empty() || spec.octaves.iter().any(|&(s, w)| s < 1 || w < 0) {
                    return Err(err(
                        "`borders.octaves`: at least one, each a step of 1 or more and a weight \
                         from 0"
                            .to_string(),
                    ));
                }
                if !(0..=1000).contains(&spec.spread) {
                    let n = spec.spread;
                    return Err(err(format!("`borders.spread`: {n} is not from 0 to 1000")));
                }
                if !(0..=1000).contains(&spec.jitter) {
                    let n = spec.jitter;
                    return Err(err(format!("`borders.jitter`: {n} is not from 0 to 1000")));
                }
                spec
            }
            None => Borders::default(),
        };
        let rivers = (parsed.remove("rivers").map(Rivers::deserialize).transpose())
            .map_err(|e| err(format!("`[rivers]`: {e}")))?
            .unwrap_or(RIVERS);
        let deep = crate::mapgen::local::DEEP;
        if i32::from(rivers.brook.half.1) + i32::from(rivers.brook.bend) > deep {
            return Err(err(format!(
                "`rivers.brook`: its half and bend reach past {deep} columns: a brook is \
                 wadeable all the way"
            )));
        }
        let mut lands = BTreeMap::new();
        for (id, spec) in parsed {
            let spec = LandSpec::deserialize(spec).map_err(|e| err(format!("`[{id}]`: {e}")))?;
            if let Some(not) = NOT_LANDS.iter().find(|l| l.id() == id) {
                return Err(err(format!(
                    "`[{id}]`: a {} has no local area of its own, so no table",
                    not.id()
                )));
            }
            let Some(landscape) = LANDS.into_iter().find(|l| l.id() == id) else {
                return Err(err(format!("`[{id}]`: no such landscape")));
            };
            let range = |key: &str, (lo, hi): (i32, i32)| {
                if lo < 0 || lo > hi {
                    return Err(err(format!(
                        "`{id}.{key}`: [{lo}, {hi}] must be least then most, from 0"
                    )));
                }
                Ok((lo, hi))
            };
            let percent = |key: &str, n: u32| {
                if n > 100 {
                    return Err(err(format!("`{id}.{key}`: {n} is over 100 percent")));
                }
                Ok(n)
            };
            let permille = |key: &str, n: u32| {
                if n > 1000 {
                    return Err(err(format!("`{id}.{key}`: {n} is over 1000 per thousand")));
                }
                Ok(n)
            };
            let l = spec.levels;
            for (key, n) in [
                ("canopy", l.canopy),
                ("age", l.age),
                ("height", l.height),
                ("wetness", l.wetness),
            ] {
                if !(0..=1000).contains(&n) {
                    return Err(err(format!(
                        "`{id}.levels.{key}`: {n} is not a level from 0 to 1000"
                    )));
                }
            }
            if let LandKind::Open(o) = spec.generator {
                if !(0 <= o.water && o.water <= o.hollow && o.hollow <= o.crest && o.crest <= 1000)
                {
                    return Err(err(format!(
                        "`{id}.generator`: the levels must rise from `water` to `hollow` to \
                         `crest`, from 0 to 1000"
                    )));
                }
                if !(0..=1000).contains(&o.flowers) {
                    let n = o.flowers;
                    return Err(err(format!(
                        "`{id}.generator.flowers`: {n} is not a level from 0 to 1000"
                    )));
                }
                permille("generator.boulders", o.boulders.max(0) as u32)?;
                permille("generator.trees", o.trees.max(0) as u32)?;
                percent("generator.undergrowth", o.undergrowth.max(0) as u32)?;
                percent("generator.leafy", o.leafy.max(0) as u32)?;
            }
            if let LandKind::Terraces(t) = spec.generator {
                let [a, b, c] = t.shelves;
                if !(0 < a && a < b && b < c && c < 1000) {
                    return Err(err(format!(
                        "`{id}.generator.shelves`: [{a}, {b}, {c}] must rise, between 0 and 1000"
                    )));
                }
                for (key, n) in [
                    ("scree", t.scree),
                    ("pines", t.pines),
                    ("stones", t.stones),
                    ("trees", t.trees),
                ] {
                    permille(&format!("generator.{key}"), n.max(0) as u32)?;
                }
                percent("generator.undergrowth", t.undergrowth.max(0) as u32)?;
                percent("generator.leafy", t.leafy.max(0) as u32)?;
            }
            if let LandKind::Fen(f) = spec.generator {
                if !(0 <= f.shore && f.shore <= f.hummock && f.hummock <= 1000)
                    || !(0..=1000).contains(&f.deep)
                {
                    return Err(err(format!(
                        "`{id}.generator`: `deep` is from 0 to 1000, and `shore` is from 0 to \
                         `hummock`, at most 1000"
                    )));
                }
                permille("generator.reeds", f.reeds)?;
                permille("generator.trees", f.trees)?;
                permille("generator.dead_trees", f.dead_trees)?;
            }
            if let LandKind::Fields(f) = spec.generator {
                let (cols, rows) = f.block;
                if cols < 8 || rows < 5 {
                    return Err(err(format!(
                        "`{id}.generator.block`: [{cols}, {rows}] leaves no room inside a block; \
                         at least [8, 5]"
                    )));
                }
                let u = f.uses;
                if u.plough + u.stubble + u.crop + u.pasture + u.fallow + u.orchard == 0 {
                    return Err(err(format!("`{id}.generator.uses`: every weight is 0")));
                }
                let b = f.bounds;
                if b.fence + b.wall + b.hedge == 0 {
                    return Err(err(format!("`{id}.generator.bounds`: every weight is 0")));
                }
            }
            let beast = match spec.beast {
                Some(b) => {
                    if content.creature_id(&b.creature).is_none() {
                        let c = &b.creature;
                        return Err(err(format!(
                            "`{id}.beast.creature`: unknown creature `{c}`"
                        )));
                    }
                    Some(Beast {
                        count: range("beast.count", b.count)?,
                        creature: b.creature,
                    })
                }
                None => None,
            };
            let def = LandDef {
                kind: spec.generator,
                levels: spec.levels,
                pond: percent("pond", spec.pond)?,
                springs: permille("springs", spec.springs)?,
                elevation: range("elevation", spec.elevation).and_then(|e| match e {
                    (0, _) => Err(err(format!(
                        "`{id}.elevation`: 0 is water's; land stands higher"
                    ))),
                    _ => Ok(e),
                })?,
                ruins: percent("ruins", spec.ruins)?,
                deer: range("deer", spec.deer)?,
                beast,
                glade: range("glade", spec.glade)?,
                give: give(&format!("{id}.give"), spec.give)?,
            };
            lands.insert(landscape, def);
        }
        if let Some(missing) = LANDS.iter().find(|l| !lands.contains_key(l)) {
            let id = missing.id();
            return Err(err(format!(
                "`[{id}]` is missing: every land needs a table"
            )));
        }
        let foot = mountains.elevation;
        if let Some((l, d)) = lands.iter().find(|(_, d)| d.elevation.1 >= foot) {
            let (id, top) = (l.id(), d.elevation.1);
            return Err(err(format!(
                "`{id}.elevation`: {top} is not below the mountains' {foot}: water would run up \
                 into them"
            )));
        }
        Ok(Self {
            lands,
            mountains,
            borders,
            rivers,
        })
    }
}

impl super::RulesFile for Lands {
    const PATH: &'static str = "data/lands.toml";

    fn parse(path: &str, text: &str, content: &super::Content) -> Result<Self, ContentError> {
        Self::parse(path, text, content)
    }
}

#[cfg(test)]
mod tests {
    use super::Lands;
    use crate::content::{Content, ContentFiles};

    #[test]
    fn bad_files_are_refused_and_the_file_is_optional() {
        let builtin = ContentFiles::builtin();
        let text = builtin
            .get("data/lands.toml")
            .expect("lands.toml")
            .to_string();
        let road = "[road]\ngenerator = { kind = \"woods\", clearings = 0, loops = 0, leafy = 0, young = 0, spruce = 0 }\n\
                    pond = 0\n\
                    springs = 0\nelevation = [1, 2]\nruins = 0\ndeer = [0, 0]\nglade = [4, 6]\n\
                    give = 0\nlevels = { canopy = 0, age = 0, height = 0, wetness = 0 }\n";
        let cut = |land: &str| {
            let start = text.find(&format!("\n[{land}]\n")).expect(land);
            let end = text[start + 2..]
                .find("\n[")
                .map_or(text.len(), |i| start + 2 + i);
            format!("{}{}", &text[..start], &text[end..])
        };
        for (bad, why) in [
            (cut("hills"), "`[hills]` is missing"),
            (
                format!("{text}\n{road}"),
                "`[road]`: a road has no local area",
            ),
            (
                format!("{text}\n{}", road.replace("[road]", "[river]")),
                "`[river]`: a river",
            ),
            (
                format!("{text}\n{}", road.replace("[road]", "[lake]")),
                "`[lake]`: a lake",
            ),
            (
                text.replacen("pond = 25", "pond = 250", 1),
                "`plains.pond`: 250 is over 100",
            ),
            (
                text.replacen("creature = \"boar\"", "creature = \"nobody\"", 1),
                "`forest.beast.creature`: unknown creature `nobody`",
            ),
            (
                text.replacen("springs = 8", "springs = 1008", 1),
                "`plains.springs`: 1008 is over 1000",
            ),
            (
                text.replacen("springs = 40", "springs = 4000", 1),
                "`mountains.springs`: 4000 is over 1000",
            ),
            (
                text.replacen("rise = 50", "rise = 0", 1),
                "`mountains.rise`: 0 must be 1 or more",
            ),
            (
                text.replacen("elevation = [380, 480]", "elevation = [380, 600]", 1),
                "`hills.elevation`: 600 is not below the mountains' 600",
            ),
            (
                text.replacen("elevation = [100, 140]", "elevation = [0, 140]", 1),
                "`swamp.elevation`: 0 is water's",
            ),
            (
                text.replacen("elevation = [100, 140]", "elevation = [140, 100]", 1),
                "`swamp.elevation`: [140, 100] must be least then most",
            ),
            (
                text.replacen("springs = 40", "springs = 4\nwells = 1", 1),
                "`[mountains]`: unknown field `wells`",
            ),
            (
                text.replacen("give = 24", "give = 121", 1),
                "`farmland.give`: 121 is not from 0 to 120",
            ),
            (
                text.replacen("half = [3, 3], bend = 0", "half = [3, 3], bend = 1", 1),
                "`rivers.brook`: its half and bend reach past 3 columns",
            ),
            (
                text.replacen("jitter = 300", "jitter = -1", 1),
                "`borders.jitter`: -1 is not from 0 to 1000",
            ),
            (
                text.replacen("glade = [4, 6]", "glade = [6, 4]", 1),
                "`plains.glade`",
            ),
            (
                text.replacen("canopy = 760", "canopy = 1760", 1),
                "`plains.levels.canopy`: 1760 is not a level",
            ),
            (
                text.replacen("canopy = 760", "canopy = 1001", 1),
                "`plains.levels.canopy`: 1001 is not a level from 0 to 1000",
            ),
            (
                text.replacen("canopy = 760", "canopy = -1", 1),
                "`plains.levels.canopy`: -1 is not a level from 0 to 1000",
            ),
            (
                text.replacen("hollow = 380", "hollow = 980", 1),
                "`plains.generator`: the levels must rise from `water` to `hollow` to `crest`",
            ),
            (
                text.replacen("boulders = 6", "boulders = 1006", 1),
                "`plains.generator.boulders`: 1006 is over 1000 per thousand",
            ),
            (
                text.replacen("shelves = [380, 500, 620]", "shelves = [380, 620, 500]", 1),
                "`hills.generator.shelves`: [380, 620, 500] must rise",
            ),
            (
                text.replacen("leafy = 30", "leafy = 130", 1),
                "`plains.generator.leafy`: 130 is over 100 percent",
            ),
            (
                text.replacen("undergrowth = 10", "undergrowth = 110", 1),
                "`hills.generator.undergrowth`: 110 is over 100 percent",
            ),
            (
                text.replacen("trees = 700", "trees = 1700", 1),
                "`plains.generator.trees`: 1700 is over 1000 per thousand",
            ),
            (
                text.replacen("scree = 150", "scree = 1150", 1),
                "`hills.generator.scree`: 1150 is over 1000 per thousand",
            ),
            (
                text.replacen("shore = 60", "shore = 600", 1),
                "`swamp.generator`: `deep` is from 0 to 1000, and `shore` is from 0 to `hummock`",
            ),
            (
                text.replacen("dead_trees = 40", "dead_trees = 1040", 1),
                "`swamp.generator.dead_trees`: 1040 is over 1000 per thousand",
            ),
            (
                text.replacen("block = [18, 9]", "block = [18, 4]", 1),
                "`farmland.generator.block`: [18, 4] leaves no room inside a block",
            ),
            (
                text.replacen(
                    "fence = 3, wall = 2, hedge = 3",
                    "fence = 0, wall = 0, hedge = 0",
                    1,
                ),
                "`farmland.generator.bounds`: every weight is 0",
            ),
        ] {
            let mut files = ContentFiles::builtin();
            files.insert("data/lands.toml", &bad);
            let err = Content::load(&files).expect_err(why);
            assert!(err.message.contains(why), "{why}: {}", err.message);
            assert!(err.file.contains("data/lands.toml"), "{}", err.file);
        }
        let shipped = Content::load(&ContentFiles::builtin()).expect("the built-in content");
        assert_eq!(
            shipped.lands(),
            &Lands::default(),
            "the default is the file"
        );
        let mut files = ContentFiles::builtin();
        files.remove("data/lands.toml");
        let content = Content::load(&files).expect("the lands' file is optional");
        assert_eq!(content.lands(), &Lands::default());
    }

    /// A terrain's `levels` (the mountains' side) are levels too: each from 0 to 1000.
    #[test]
    fn terrain_levels_outside_0_to_1000_are_refused() {
        let terrain = ContentFiles::builtin().table_text("terrain");
        let levels = "levels = { canopy = 600, age = 300, height = 0, wetness = 1000 }";
        assert!(terrain.contains(levels), "{levels}");
        for to in ["height = -1", "height = 1001"] {
            let mut files = ContentFiles::builtin();
            let bad = levels.replace("height = 0", to);
            files.replace_table("terrain", &terrain.replacen(levels, &bad, 1));
            let err = Content::load(&files).expect_err(to).message;
            let why = "terrain `mountains`: its `levels` run from 0 to 1000";
            assert!(err.contains(why), "{err}");
        }
    }
}
