//! The generators of dungeon branch levels and their parameters: `data/generators.toml`
//! gives every kind's configured defaults, one table per kind, and a dungeon file's
//! `generator = { kind = "caves", rock = 50 }` ([`GeneratorSpec`], a `[dungeon.level]` template's
//! or a `[[dungeon.levels]]` row's) picks the kind and overrides any of its parameters, just
//! those. A row's `generator` of the template's kind layers over the template's field by field;
//! one of another kind starts from that kind's defaults. The resolved [`Generator`] holds every
//! parameter its kind's builder (`mapgen/`) reads.
//!
//! ```toml
//! # data/generators.toml: every parameter of every kind (the loader refuses one left out)
//! [caves]
//! rock = 45
//! smoothing = 5
//! # ...
//!
//! # a dungeon file
//! [dungeon.level]
//! generator = { kind = "mines", lava = 0 }   # the kind's defaults, but no lava
//! ```
//!
//! The mines' and the minster's leading parameters are [`ParamRamp`]s: `openness = [0, 100]` runs
//! from the branch's first floor of that kind to its last, so a floor's value depends on its
//! place in the branch; a row pins one with a plain number (`lava = 40`).

use super::table::Ref;
use crate::rng::weight_sum;
use serde::Deserialize;

/// A kind of generator: which builder (`mapgen/`) makes a level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeneratorKind {
    /// Rooms joined by corridors, with doors at room entrances (ADOM-like).
    Rooms,
    /// Rooms pushed apart round stairs they are given, joined side to side
    /// (`mapgen/voronoi/`); it replaces `rooms`, dungeon by dungeon (#3962).
    Voronoi,
    /// Cellular-automata caverns.
    Caves,
    /// Natural caverns of varied size joined by narrow winding tunnels (`mapgen/tunnels/`).
    Tunnels,
    /// One long hewn way from the stairs up at one end to the stairs down at the other, with no
    /// second route: the tunnels' linear mode, for shortcuts (`mapgen/tunnels/passage.rs`).
    Passage,
    /// Cellars and crypts built round a central room, drowning deeper (`mapgen/minster.rs`).
    Minster,
    /// A worked mine that opens up and grows lava the deeper it lies (`mapgen/mines.rs`).
    Mines,
    /// A tower's floor: a ring wall with windows round a winding hall (`mapgen/tower.rs`); only
    /// a tower's ([`super::tower`]).
    Tower,
    /// A castle built from the outside in: its curtain and towers the same on every floor, the
    /// great hall and the ward in the middle, ranges of rooms round them (`mapgen/castle/`).
    Castle,
}

impl GeneratorKind {
    /// Smallest and largest supported `[width, height]`.
    pub fn size_limits(self) -> ([i32; 2], [i32; 2]) {
        match self {
            GeneratorKind::Rooms | GeneratorKind::Voronoi => ([40, 15], [200, 100]),
            GeneratorKind::Caves => ([40, 30], [400, 300]),
            GeneratorKind::Tunnels => ([40, 20], [400, 300]),
            GeneratorKind::Passage => ([40, 15], [400, 300]),
            GeneratorKind::Minster => ([90, 36], [200, 100]),
            GeneratorKind::Mines => ([40, 20], [400, 300]),
            // A tower's floors are its clearing's size, which a hand-made level may have.
            GeneratorKind::Tower => ([1, 1], [400, 300]),
            // The curtain, its towers, two ranges, and the great spaces between them; never
            // taller than wide, so the long axis runs east and west.
            GeneratorKind::Castle => ([100, 40], [200, 100]),
        }
    }

    /// Whether `[w, h]` is a size this kind builds.
    pub(super) fn check_size(self, [w, h]: [i32; 2]) -> Result<(), String> {
        let (min, max) = self.size_limits();
        if (min[0]..=max[0]).contains(&w) && (min[1]..=max[1]).contains(&h) {
            Ok(())
        } else {
            Err(format!(
                "size {w}x{h} is outside {}x{} to {}x{} for {self:?}",
                min[0], min[1], max[0], max[1]
            ))
        }
    }

    /// The kind's name in data (`kind = "..."`).
    pub fn name(self) -> &'static str {
        match self {
            GeneratorKind::Rooms => "rooms",
            GeneratorKind::Voronoi => "voronoi",
            GeneratorKind::Caves => "caves",
            GeneratorKind::Tunnels => "tunnels",
            GeneratorKind::Passage => "passage",
            GeneratorKind::Minster => "minster",
            GeneratorKind::Mines => "mines",
            GeneratorKind::Tower => "tower",
            GeneratorKind::Castle => "castle",
        }
    }
}

/// Which generator builds a level, with every parameter its builder reads, resolved for one
/// depth of a branch ([`super::LevelPlan::generator`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Generator {
    Rooms(RoomsParams),
    Voronoi(VoronoiParams),
    Caves(CavesParams),
    Tunnels(TunnelsParams),
    Passage(PassageParams),
    Minster(MinsterParams),
    Mines(MinesParams),
    Tower(TowerParams),
    Castle(CastleParams),
}

impl Generator {
    /// What its parameters must agree on: a range's least at most its most, a drawn list not
    /// empty, and no 0 where the builder divides or steps by it or needs one to start from.
    pub(super) fn check(&self) -> Result<(), String> {
        let zero = match self {
            Generator::Caves(p) => vec![
                ("seeds", p.seeds < 1),
                ("tip_weight", p.tip_weight < 1),
                ("lamp_block", p.lamp_block < 1),
            ],
            Generator::Tunnels(p) => vec![
                (
                    "cavern_kinds",
                    (p.cavern_kinds.iter()).any(|(_, x, y)| x.0.min(y.0) < 1),
                ),
                ("zone", p.zone.0.min(p.zone.1) < 1),
                ("fill_per", p.fill_per < 1),
                ("min_cavern", p.min_cavern < 1),
                ("min_caverns", p.min_caverns < 1),
                ("bend_segment", p.bend_segment < 1),
                ("lamp_block", p.lamp_block < 1),
            ],
            Generator::Passage(p) => {
                vec![("leg", p.leg.0 < 1), ("lamp_block", p.lamp_block < 1)]
            }
            Generator::Mines(p) => vec![
                ("chamber_area", p.chamber_area < 1),
                ("hollow_area", p.hollow_area < 1),
                ("lamp_every", p.lamp_every < 1),
                ("lava_share", p.lava_share < 1),
            ],
            Generator::Tower(p) => vec![("least_side", p.least_side < 1)],
            Generator::Voronoi(p) => vec![("fill", p.fill < 1)],
            _ => vec![],
        };
        if let Some((field, _)) = zero.iter().find(|(_, zero)| *zero) {
            return Err(format!("`{field}` is at least 1"));
        }
        match self {
            Generator::Passage(p) if p.random_vaults[0] > p.random_vaults[1] => {
                Err("`random_vaults` is [fewest, most]".into())
            }
            Generator::Tunnels(p) if p.cavern_kinds.is_empty() => {
                Err("`cavern_kinds` names at least one kind".into())
            }
            // Past about 86 the halves of a bent tunnel can be longer than the whole, without end.
            Generator::Tunnels(p) if !(0..=65).contains(&p.bend) => Err("`bend` is 0 to 65".into()),
            Generator::Minster(p) if p.grains.is_empty() || p.grains.iter().any(|g| g[0] < 1) => {
                Err("`grains` gives at least one range, each from 1 or more".into())
            }
            Generator::Caves(p)
                if p.growth == Growth::Branching && p.cover > MAX_BRANCHING_COVER =>
            {
                Err(format!(
                    "a branching cave's `cover` is at most {MAX_BRANCHING_COVER}: the growth never fills more"
                ))
            }
            Generator::Caves(p) if p.growth == Growth::Regions => p.check_regions(),
            Generator::Caves(p) if p.outline.check().is_err() => p.outline.check(),
            Generator::Castle(p) => p.spec.check(),
            Generator::Voronoi(p) => p.check(),
            _ => self.hidden_caves().map_or(Ok(()), HiddenCaves::check),
        }
    }

    /// Whether its floors are given their stairs (`mapgen/stairs.rs`) and never place them.
    pub(crate) fn is_given_stairs(&self) -> bool {
        match self {
            Generator::Voronoi(_) => true,
            Generator::Caves(p) => p.growth == Growth::Regions,
            _ => false,
        }
    }

    /// Its hidden caves' parameters, on a kind that has them (caves, tunnels, mines).
    pub fn hidden_caves(&self) -> Option<&HiddenCaves> {
        match self {
            Generator::Caves(p) => Some(&p.hidden_caves),
            Generator::Tunnels(p) => Some(&p.hidden_caves),
            Generator::Mines(p) => Some(&p.hidden_caves),
            _ => None,
        }
    }

    pub fn kind(&self) -> GeneratorKind {
        match self {
            Generator::Rooms(_) => GeneratorKind::Rooms,
            Generator::Voronoi(_) => GeneratorKind::Voronoi,
            Generator::Caves(_) => GeneratorKind::Caves,
            Generator::Tunnels(_) => GeneratorKind::Tunnels,
            Generator::Passage(_) => GeneratorKind::Passage,
            Generator::Minster(_) => GeneratorKind::Minster,
            Generator::Mines(_) => GeneratorKind::Mines,
            Generator::Tower(_) => GeneratorKind::Tower,
            Generator::Castle(_) => GeneratorKind::Castle,
        }
    }
}

/// A generator as a dungeon file gives it: its `kind` and any of its parameters.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum GeneratorSpec {
    Rooms(RoomsOver),
    Voronoi(VoronoiOver),
    Caves(CavesOver),
    Tunnels(TunnelsOver),
    Passage(PassageOver),
    Minster(MinsterOver),
    Mines(MinesOver),
    Tower(TowerOver),
    Castle(CastleOver),
}

impl GeneratorSpec {
    pub(super) fn kind(&self) -> GeneratorKind {
        match self {
            GeneratorSpec::Rooms(_) => GeneratorKind::Rooms,
            GeneratorSpec::Voronoi(_) => GeneratorKind::Voronoi,
            GeneratorSpec::Caves(_) => GeneratorKind::Caves,
            GeneratorSpec::Tunnels(_) => GeneratorKind::Tunnels,
            GeneratorSpec::Passage(_) => GeneratorKind::Passage,
            GeneratorSpec::Minster(_) => GeneratorKind::Minster,
            GeneratorSpec::Mines(_) => GeneratorKind::Mines,
            GeneratorSpec::Tower(_) => GeneratorKind::Tower,
            GeneratorSpec::Castle(_) => GeneratorKind::Castle,
        }
    }

    /// `self` (a row's) layered over `under` (the template's): of the same kind, field by field;
    /// of another kind, `self` alone (its kind's defaults fill the rest).
    pub(super) fn over(&self, under: &Self) -> Self {
        use GeneratorSpec::*;
        match (self, under) {
            (Rooms(a), Rooms(b)) => Rooms(a.over(b)),
            (Voronoi(a), Voronoi(b)) => Voronoi(a.over(b)),
            (Caves(a), Caves(b)) => Caves(a.over(b)),
            (Tunnels(a), Tunnels(b)) => Tunnels(a.over(b)),
            (Passage(a), Passage(b)) => Passage(a.over(b)),
            (Minster(a), Minster(b)) => Minster(a.over(b)),
            (Mines(a), Mines(b)) => Mines(a.over(b)),
            (Tower(a), Tower(b)) => Tower(a.over(b)),
            (Castle(a), Castle(b)) => Castle(a.over(b)),
            (a, _) => a.clone(),
        }
    }

    /// The generator with every parameter: the given ones, `defaults`' for the rest; `place` is
    /// the floor's place among the branch's floors of this kind, `(along, span)`, which the
    /// [`ParamRamp`]s read.
    pub(super) fn resolve(&self, defaults: &GeneratorDefaults, place: (u32, u32)) -> Generator {
        match self {
            GeneratorSpec::Rooms(o) => Generator::Rooms(o.resolve(&defaults.rooms)),
            GeneratorSpec::Voronoi(o) => Generator::Voronoi(o.resolve(&defaults.voronoi)),
            GeneratorSpec::Caves(o) => Generator::Caves(o.resolve(&defaults.caves)),
            GeneratorSpec::Tunnels(o) => Generator::Tunnels(o.resolve(&defaults.tunnels)),
            GeneratorSpec::Passage(o) => Generator::Passage(o.resolve(&defaults.passage)),
            GeneratorSpec::Minster(o) => Generator::Minster(o.resolve(&defaults.minster).at(place)),
            GeneratorSpec::Mines(o) => Generator::Mines(o.resolve(&defaults.mines).at(place)),
            GeneratorSpec::Tower(o) => Generator::Tower(o.resolve(&defaults.tower)),
            GeneratorSpec::Castle(o) => Generator::Castle(o.resolve(&defaults.castle).at(place)),
        }
    }
}

/// `data/generators.toml`: every kind's configured parameters, all of them.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorDefaults {
    /// What a branch keeps to when it places its floors' stairs (`mapgen/stairs.rs`).
    pub stairs: StairsParams,
    pub rooms: RoomsParams,
    pub voronoi: VoronoiParams,
    pub caves: CavesParams,
    pub tunnels: TunnelsParams,
    pub passage: PassageParams,
    pub minster: MinsterSpec,
    pub mines: MinesSpec,
    pub tower: TowerParams,
    pub castle: CastleSpec,
}

impl GeneratorDefaults {
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let defaults: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for (kind, ramps) in [
            (
                "mines",
                vec![
                    ("openness", defaults.mines.openness),
                    ("lava", defaults.mines.lava),
                    ("worked", defaults.mines.worked),
                ],
            ),
            (
                "minster",
                vec![
                    ("flood", defaults.minster.flood),
                    ("ruin", defaults.minster.ruin),
                ],
            ),
            ("castle", vec![("ruin", defaults.castle.ruin)]),
        ] {
            for (field, ramp) in ramps {
                ramp.check_percent()
                    .map_err(|m| format!("[{kind}] {field}: {m}"))?;
            }
        }
        // Checked here too, so the error names this file and not the branch that reads it.
        for spec in [
            GeneratorSpec::Rooms(RoomsOver::default()),
            GeneratorSpec::Voronoi(VoronoiOver::default()),
            GeneratorSpec::Caves(CavesOver::default()),
            GeneratorSpec::Tunnels(TunnelsOver::default()),
            GeneratorSpec::Passage(PassageOver::default()),
            GeneratorSpec::Minster(MinsterOver::default()),
            GeneratorSpec::Mines(MinesOver::default()),
            GeneratorSpec::Tower(TowerOver::default()),
            GeneratorSpec::Castle(CastleOver::default()),
        ] {
            (spec.resolve(&defaults, (0, 0)).check())
                .map_err(|m| format!("[{}] {m}", spec.kind().name()))?;
        }
        Ok(defaults)
    }
}

/// A parameter that may run from a branch's first floor of its generator's kind to its last: a
/// number pins it on every floor, `[first, last]` runs it on a line between them, `[first,
/// middle, last]` on two lines meeting at the middle floor, and `{ from, to, curve = "square" }`
/// by the square of the way down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ParamRamp {
    /// The same on every floor.
    Pinned(i32),
    /// On a line from the first floor's to the last's (exact: `first + (last − first) × along /
    /// span`, rounded toward zero).
    Line([i32; 2]),
    /// On a line from the first floor's to the middle one's (`along × 2` reaching `span`), then on
    /// another to the last's: a rise and a fall, each exact as [`ParamRamp::Line`].
    Arch([i32; 3]),
    Curve(RampCurve),
}

/// [`ParamRamp`]'s table form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RampCurve {
    pub from: i32,
    pub to: i32,
    pub curve: Curve,
}

/// How a [`ParamRamp`] runs from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Curve {
    /// As `[from, to]`.
    Linear,
    /// By the square of the way down, in whole percent: `t = along × 100 / span` (rounded toward
    /// zero), then `from + (to − from) × (t² / 100) / 100`, so it comes late and grows fast.
    Square,
}

impl ParamRamp {
    /// Its value `along` floors down a run of `span` (both 0 on a lone floor, which gets `from`).
    pub fn at(self, (along, span): (u32, u32)) -> i32 {
        let (along, span) = (i64::from(along), i64::from(span));
        let line = |from: i32, to: i32| {
            let (from, to) = (i64::from(from), i64::from(to));
            let v = if span == 0 {
                from
            } else {
                from + (to - from) * along / span
            };
            v as i32
        };
        match self {
            ParamRamp::Pinned(v) => v,
            ParamRamp::Line([from, to]) => line(from, to),
            ParamRamp::Arch([first, middle, last]) => {
                let (first, middle, last) = (i64::from(first), i64::from(middle), i64::from(last));
                let v = if span == 0 {
                    first
                } else if along * 2 <= span {
                    first + (middle - first) * along * 2 / span
                } else {
                    middle + (last - middle) * (along * 2 - span) / span
                };
                v as i32
            }
            ParamRamp::Curve(RampCurve {
                from,
                to,
                curve: Curve::Linear,
            }) => line(from, to),
            ParamRamp::Curve(RampCurve {
                from,
                to,
                curve: Curve::Square,
            }) => {
                let t = if span == 0 { 0 } else { along * 100 / span };
                let (from, to) = (i64::from(from), i64::from(to));
                (from + (to - from) * (t * t / 100) / 100) as i32
            }
        }
    }

    /// Both ends within 0 to 100.
    fn check_percent(self) -> Result<(), String> {
        let ends = match self {
            ParamRamp::Pinned(v) => vec![v],
            ParamRamp::Line(ends) => ends.to_vec(),
            ParamRamp::Arch(points) => points.to_vec(),
            ParamRamp::Curve(c) => vec![c.from, c.to],
        };
        if ends.iter().all(|v| (0..=100).contains(v)) {
            Ok(())
        } else {
            Err("0 to 100".into())
        }
    }
}

/// A kind's parameters twice: `$name`, every field given (the resolved parameters, and
/// `data/generators.toml`'s table), and `$over`, every field optional (a dungeon file's), with
/// `over` (layering one over another) and `resolve` (the defaults filling what is left out).
macro_rules! params {
    (
        $(#[$meta:meta])*
        $name:ident / $over:ident {
            $( $(#[$fmeta:meta])* $field:ident : $ty:ty, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $ty, )*
        }

        #[doc = concat!("[`", stringify!($name), "`] as a dungeon file gives it: each field optional.")]
        #[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $over {
            $( pub $field: Option<$ty>, )*
        }

        impl $over {
            /// `self`'s fields where given, else `under`'s.
            pub(super) fn over(&self, under: &Self) -> Self {
                Self {
                    $( $field: self.$field.clone().or_else(|| under.$field.clone()), )*
                }
            }

            /// The parameters: `self`'s fields where given, else `defaults`'.
            pub(super) fn resolve(&self, defaults: &$name) -> $name {
                $name {
                    $( $field: self.$field.clone().unwrap_or_else(|| defaults.$field.clone()), )*
                }
            }
        }
    };
}

params! {
    /// The rooms generator's (`mapgen/rooms.rs`).
    RoomsParams / RoomsOver {
        /// Rock between rooms, so walls are never shared and corridors fit between them.
        gap: i32,
        /// The most rooms a level locks (with the branch's key).
        max_locked: usize,
        /// Chance (percent) that a level gets a vault.
        vault_chance: u32,
        /// Chance (percent) that a room other than the arrival room has torches.
        lit_chance: u32,
        /// Doors cut where they save a long walk (`mapgen/loops.rs`).
        loops: Loops,
        /// On a floor with seals, the chance (percent) that a gate's stone stands in an earlier
        /// region than the one just before the gate (`mapgen/seals.rs`).
        backtrack: u32,
    }
}

/// `[stairs]`: how a branch places the stairs of the floors that are given them
/// (`mapgen/stairs.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StairsParams {
    /// The least distance (the longer of across and down) between two stairs of a floor.
    pub apart: i32,
}

params! {
    /// The voronoi generator's (`mapgen/voronoi/`): what makes one dungeon's floors look unlike
    /// another's. A range is `[least, most]`.
    VoronoiParams / VoronoiOver {
        /// The weight of each shape a room may ask for.
        shapes: RoomShapes,
        /// The sizes a room may ask for, each `[weight, width range, height range]`, inside its
        /// walls.
        sizes: Vec<(u32, (i32, i32), (i32, i32))>,
        /// Percent of the free ground the rooms ask for, walls and the rock round them counted:
        /// how many rooms there are.
        fill: i32,
        /// Rounds of evening the regions out before the rooms are fitted: none leaves them as
        /// they fell, in clusters and gaps; ten spread them evenly.
        even: u32,
        /// As the rooms generator's; none leaves a tree, full of dead ends.
        loops: Loops,
        /// What a bend of a corridor costs, and the most a cell of rock costs beyond its price,
        /// drawn cell by cell: dear bends run straight, uneven rock winds.
        bend: u32,
        wander: u32,
        /// As the rooms generator's.
        max_locked: usize,
        vault_chance: u32,
        lit_chance: u32,
        backtrack: u32,
    }
}

/// The shapes of rooms, inside their walls (`mapgen/voronoi/`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomShape {
    Rectangle,
    Oval,
    Circle,
    Octagon,
    Cross,
}

/// The weight of each [`RoomShape`]; one left out never comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoomShapes {
    rectangle: u32,
    oval: u32,
    circle: u32,
    octagon: u32,
    cross: u32,
}

impl RoomShapes {
    pub fn weights(&self) -> [(RoomShape, u32); 5] {
        [
            (RoomShape::Rectangle, self.rectangle),
            (RoomShape::Oval, self.oval),
            (RoomShape::Circle, self.circle),
            (RoomShape::Octagon, self.octagon),
            (RoomShape::Cross, self.cross),
        ]
    }
}

impl VoronoiParams {
    /// What its numbers must agree on.
    fn check(&self) -> Result<(), String> {
        let drawn = |sum: Option<u32>| sum.is_some_and(|s| s > 0);
        let range = |(least, most): (i32, i32)| (3..=most).contains(&least);
        if !drawn(weight_sum(self.shapes.weights().map(|(_, w)| w))) {
            Err("`shapes`: the weights sum to 1 at least".into())
        } else if !drawn(weight_sum(self.sizes.iter().map(|(w, ..)| *w))) {
            Err("`sizes`: the weights sum to 1 at least".into())
        } else if !self.sizes.iter().all(|(_, w, h)| range(*w) && range(*h)) {
            Err("`sizes`: each range is [least, most], from 3".into())
        } else {
            Ok(())
        }
    }
}

params! {
    /// The caves generator's (`mapgen/caves.rs`).
    CavesParams / CavesOver {
        /// How the cave grows: the automata's rounded halls, or thin forking branches.
        growth: Growth,
        /// Percent of inner cells that start as rock (automata).
        rock: u32,
        /// Smoothing passes with the 4-5 rule (automata).
        smoothing: usize,
        /// The kept cave must cover at least this percent of the inner area (automata).
        min_cave: i32,
        /// The percent of the inner area a branching cave grows to, at most
        /// [`MAX_BRANCHING_COVER`], and what the caves of a regions' floor ask for together.
        cover: i32,
        /// The cells a branching cave starts from.
        seeds: usize,
        /// The weight of the cell straight ahead of a branch's tip, against 1 where it turns or
        /// forks (branching).
        tip_weight: u32,
        /// The cells a cave asks for, each `[weight, [least, most]]` (regions).
        sizes: Vec<(u32, (i32, i32))>,
        /// How much softer (percent) the rock is straight towards a cave it is linked with
        /// (regions).
        pull: u32,
        /// Chance (percent) of a loop between two regions that meet and are far apart by the
        /// links (regions).
        loops: u32,
        /// The styles of its caves, each `[weight, style]`: one is drawn for every region
        /// (regions).
        styles: Vec<(u32, Ref<super::CaveStyle>)>,
        /// Side of the blocks lamps are scattered over.
        lamp_block: i32,
        /// Chance (percent) that a cave level gets a vault (besides the ones its branch level
        /// names).
        vault_chance: u32,
        /// Chance (percent) that a cave level with a vault gets a second.
        second_vault_chance: u32,
        /// Longest tunnel from a vault entrance to the cave.
        max_tunnel: usize,
        /// Its hidden caves (`mapgen/hidden_cave.rs`).
        hidden_caves: HiddenCaves,
        /// The shape each floor grows inside (`mapgen/outline.rs`).
        outline: Outline,
    }
}

impl CavesParams {
    /// What the numbers of a cave grown from regions must agree on.
    fn check_regions(&self) -> Result<(), String> {
        let range = |(least, most): (i32, i32)| (12..=most).contains(&least) && most <= 10_000;
        let drawn = |sum: Option<u32>| sum.is_some_and(|sum| sum > 0);
        if !drawn(weight_sum(self.sizes.iter().map(|s| s.0)))
            || !drawn(weight_sum(self.styles.iter().map(|s| s.0)))
        {
            Err("`sizes`, `styles`: the weights of each sum to 1 at least".into())
        } else if !self.sizes.iter().all(|(_, cells)| range(*cells)) {
            Err("`sizes`: each range is [least, most], from 12 to 10000".into())
        } else if self.pull > 90 || self.cover > 70 {
            Err("a cave grown from regions: `pull` is at most 90, `cover` at most 70".into())
        } else if self.outline.round > 0 {
            Err("a cave grown from regions has the outline they give it: `round = 0`".into())
        } else {
            self.outline.check()?;
            self.hidden_caves.check()
        }
    }
}

/// The shapes a caves floor grows inside and their weights (`mapgen/outline.rs`):
/// `outline = { box = 70, round = 15 }`, one drawn per floor; a branch that gives the table gives
/// all of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outline {
    /// The weight of the floor's box: today's floor, every inner cell.
    #[serde(rename = "box")]
    pub boxed: u32,
    /// The weight of the round: the ellipse filling the box.
    pub round: u32,
}

impl Outline {
    /// What its numbers must agree on.
    fn check(&self) -> Result<(), String> {
        let total = u64::from(self.boxed) + u64::from(self.round);
        if total == 0 || total > u64::from(u32::MAX) {
            Err("`outline`: the weights of `box` and `round` sum to 1 at least".into())
        } else {
            Ok(())
        }
    }
}

/// The most a branching cave's `cover` may be, five ninths of the inner area rounded
/// down: no 3×3 square holds more than five grown cells, as the last of them to grow saw at most
/// four others in its 5×5 block (`mapgen/growth.rs`), so away from the edges the growth covers no
/// more. That is the bound on a large floor only: the 3×3 squares cut by the edges loosen it a
/// little on paper (a 58×28 inner area tiles into 200 squares, at most 1000 of its 1624 cells),
/// as do its few seeds and the tunnels joining its pieces. In practice it stalls between a
/// quarter and two fifths, far below either.
pub const MAX_BRANCHING_COVER: i32 = 55;

/// How a cave grows (`mapgen/caves.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Growth {
    /// Noise smoothed by the 4-5 rule: rounded halls.
    Automata,
    /// A few seeds grown one cell at a time, tips before flanks (`mapgen/growth.rs`): thin,
    /// forking passages with many dead ends.
    Branching,
    /// Caves of the sizes asked for, each grown in a region of its own round the stairs the floor
    /// is given (`mapgen/voronoi/caves.rs`); it replaces the others, dungeon by dungeon (#4061).
    Regions,
}

/// A floor's hidden caves (`mapgen/hidden_cave.rs`): small
/// caves sealed in the rock, made after the floor is valid. `hidden_caves = { chance = 30, count
/// = [1, 2], size = [12, 60], system = 25, tip_weight = 3 }`; a branch that gives the table gives
/// all of it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenCaves {
    /// Chance (percent) that a floor has any.
    pub chance: u32,
    /// How many a floor that has them tries for, `[least, most]`.
    pub count: (i32, i32),
    /// The cells a pocket grows to, `[least, most]`: one that cannot grow to the least is not
    /// placed.
    pub size: (i32, i32),
    /// Chance (percent) that a cave is a system: one to three more pockets behind the first.
    pub system: u32,
    /// The weight of the cell straight ahead of a pocket's branch tip, against 1 where it turns
    /// or forks (as the caves' branching growth, `mapgen/growth.rs`).
    pub tip_weight: u32,
    /// The dead it holds, `[[creature, weight], ...]`, in place of the hidden cave effect's own
    /// `dwellers` list (a dwarven branch's skeletons); empty: the effect's.
    #[serde(default)]
    pub dead: Vec<(Ref<super::CreatureDef>, u32)>,
}

impl HiddenCaves {
    /// What its numbers must agree on.
    fn check(&self) -> Result<(), String> {
        let (least, most) = self.size;
        if self.chance > 100 || self.system > 100 {
            Err("`hidden_caves`: `chance` and `system` are percents".into())
        } else if self.count.0 > self.count.1 || self.count.0 < 0 {
            Err("`hidden_caves`: `count` is [least, most]".into())
        } else if least > most || least < 4 {
            Err("`hidden_caves`: `size` is [least, most], 4 cells at least".into())
        } else if self.tip_weight == 0 {
            Err("`hidden_caves`: `tip_weight` is at least 1".into())
        } else {
            Ok(())
        }
    }
}

/// How a tunnel is carved along its line (`mapgen/tunnels/`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bore {
    /// Its widths, each `[weight, width]`, 1 to 3.
    pub widths: [(u32, i32); 3],
    /// Cells a width holds before the next is drawn, and a squeeze (width 1) holds: two at
    /// least, as the first cell after a 3-wide stretch has floor beside it.
    pub stretch: (i32, i32),
    pub squeeze: (i32, i32),
    /// Stretches at most between two squeezes: the next one is a squeeze for certain.
    pub squeeze_within: u32,
    /// Chance (percent) that a cell of a stretch 2 or 3 wide gets one more cell of floor beside
    /// it, for a rougher wall.
    pub nibble: u32,
}

/// Loops that cut a detour (`mapgen/loops.rs`): a wall is
/// opened where two places are close through it and far apart on foot.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loops {
    /// The most loops a floor opens.
    pub most: u32,
    /// A loop opens only where it cuts at least this percent of the floor's longest walk from a
    /// walk between its two sides.
    pub min_detour: u32,
    /// Steps on foot at least from the loop opened before.
    pub gap: u32,
    /// The most rock cells in a row an opening crosses (room walls included).
    pub reach: u32,
}

params! {
    /// The tunnels generator's (`mapgen/tunnels/mod.rs`). A range is `[least, most]`, inclusive.
    TunnelsParams / TunnelsOver {
        /// The kinds of cavern, each `[weight, half-width range, half-height range]`: small
        /// chambers, caverns, and a few large halls.
        cavern_kinds: Vec<(u32, (i32, i32), (i32, i32))>,
        /// The map is cut into zones about this big, `[width, height]`, and a cavern is tried
        /// for in each but about `zone_skip` percent of them.
        zone: (i32, i32),
        zone_skip: u32,
        /// Then a small chamber is tried for anywhere per this many zones, to fill the gaps.
        fill_per: i32,
        /// Rock kept between the boxes of two caverns.
        cavern_gap: i32,
        /// Spots tried for a cavern before it is given up.
        place_tries: u32,
        /// A cavern is this many overlapping ellipses, each but the first at least `lobe_least`
        /// percent of the cavern's size.
        lobes: (i32, i32),
        lobe_least: i32,
        /// Percent of a cavern's cells that start as rock at its middle, and at its rim.
        rock_middle: i32,
        rock_rim: i32,
        /// Smoothing passes over each cavern.
        cavern_smoothing: usize,
        /// A cavern's kept piece must have at least this many cells; it is drawn `carve_tries`
        /// times.
        min_cavern: usize,
        carve_tries: usize,
        /// Fewest caverns a level needs.
        min_caverns: usize,
        /// Squeezes bored where they save a long walk (`mapgen/loops.rs`).
        loops: Loops,
        /// How far (percent of a stretch's length) a tunnel's midpoint is pushed aside.
        bend: i32,
        /// Stretches no longer than this are not bent further.
        bend_segment: i32,
        /// How the tunnels are carved: mostly 2 wide, now and then 3, now and then a 1-wide
        /// squeeze.
        bore: Bore,
        /// Dead-end spurs a level gets, and how far one runs.
        spurs: (i32, i32),
        spur_reach: (i32, i32),
        /// The kept cave must cover at least this percent of the inner area.
        min_floor: i32,
        /// Chance (percent) that a level gets a random vault, and that one with a vault gets a
        /// second.
        vault_chance: u32,
        second_vault_chance: u32,
        /// Longest tunnel from a vault entrance to the cave (as the caves').
        max_tunnel: usize,
        /// Side of the blocks lamps are scattered over (as the caves').
        lamp_block: i32,
        /// Its hidden caves (`mapgen/hidden_cave.rs`).
        hidden_caves: HiddenCaves,
    }
}

params! {
    /// The passage generator's (`mapgen/tunnels/passage.rs`). A range is `[least, most]`.
    PassageParams / PassageOver {
        /// How the way is carved: steadier than the tunnels'.
        bore: Bore,
        /// How far from the map's side the first and last waypoints stand.
        end: i32,
        /// How far along the width each waypoint is from the last.
        leg: (i32, i32),
        /// Chance (percent) that a waypoint between the ends gets a hall.
        hall_chance: u32,
        /// A hall's half-width and half-height.
        hall_x: (i32, i32),
        hall_y: (i32, i32),
        /// Chance (percent) that each corner of a hall is left as rock.
        chip: u32,
        /// Dead-end pockets tried for, and how far one runs.
        pockets: (i32, i32),
        pocket_len: (i32, i32),
        /// Tries at each pocket before it is given up.
        pocket_tries: u32,
        /// The most rock the way may ring round (a pillar a hall or a wide stretch leaves); more
        /// is a second route, and the attempt fails.
        pillar: usize,
        /// The kept way must cover at least this percent of the inner area.
        min_floor: i32,
        /// Random vaults a floor stamps, `[fewest, most]`, only those with one entrance (two would
        /// open a second route), each dug to by a cut of its own; `[0, 0]`: none.
        random_vaults: [u8; 2],
        /// Longest tunnel from a vault entrance to the way (as the caves').
        max_tunnel: usize,
        /// Side of the blocks lamps are scattered over (as the caves').
        lamp_block: i32,
    }
}

params! {
    /// The mines generator's (`mapgen/mines.rs`) as data gives them: `openness` and `lava` are
    /// [`ParamRamp`]s over the branch's mines floors; [`MinesSpec::at`] gives a floor its
    /// [`MinesParams`].
    MinesSpec / MinesOver {
        /// How open a floor is, 0 to 100: tight galleries and small worked chambers at 0; wide
        /// galleries, wide stopes, and big natural hollows at 100.
        openness: ParamRamp,
        /// How much lava, 0 to 100: none at 0; pools, then channels, more and wider, up to 100.
        lava: ParamRamp,
        /// How much of each lode is worked into stopes, percent of its length: the rest stays in
        /// the rock as veins.
        worked: ParamRamp,
        /// The branch's lodes, `[fewest, most]`, and a lode's width in cells (odd).
        lodes: (i32, i32),
        lode_width: (i32, i32),
        /// The most cells a lode moves across itself per floor down.
        lean: i32,
        /// The shaft station's floor, `[width, height]`: the `<` stands in its middle.
        station: (i32, i32),
        /// The most of a floor's width and of its height (percent) the plot for the branch's named
        /// vaults takes: a named vault wider or taller than that, its ring of rock round it
        /// counted, is refused at load.
        plot: i32,
        /// The haulage's width at openness 0 and at 100.
        haulage: (i32, i32),
        /// Cross-cuts between two neighbouring lodes, `[fewest, most]`.
        cross_cuts: (i32, i32),
        /// A pillar of rock stands about every this many cells along a stope three or more wide.
        pillar_every: i32,
        /// The dearness of a bend in a gallery (a cell of rock costs 3): galleries run straight.
        turn: u32,
        /// Cells of level per worked chamber tried for (more, less this per point of openness).
        chamber_area: i32,
        /// Cells of level per hollow at openness 100 (fewer, the less open).
        hollow_area: i32,
        /// Percent of cells that start as rock in a hollow's caverns, and the smoothing passes.
        hollow_rock: u32,
        smoothing: usize,
        /// A pocket cut off with fewer cells than this is filled in rather than tunnelled to.
        min_pocket: usize,
        /// Chance (percent) of a random vault, and then of a second.
        vault_chance: u32,
        second_vault_chance: u32,
        /// The most chambers a level locks (with the branch's key).
        max_locked: usize,
        /// Chance (percent) that a chamber other than the arrival's has torches.
        lit_chance: u32,
        /// A lamp hangs on about every this many cells of gallery, with one chance in two.
        lamp_every: usize,
        /// Walkable cells per cell of lava at `lava` 100 (more, the less lava).
        lava_share: i64,
        /// The smallest pool of lava.
        min_pool: i32,
        /// Lava keeps this far (Chebyshev) from a staircase.
        lava_stairs: i32,
        /// Features of lava a level tries.
        lava_tries: usize,
        /// Its hidden caves, in the rock round its hollows (`mapgen/hidden_cave.rs`).
        hidden_caves: HiddenCaves,
    }
}

/// A mines floor's parameters: [`MinesSpec`] with its ramps read at the floor's place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinesParams {
    /// How open it is, 0 to 100 ([`MinesSpec::openness`]).
    pub openness: u8,
    /// How much lava, 0 to 100 ([`MinesSpec::lava`]).
    pub lava: u8,
    /// How much of a lode is worked, 0 to 100 ([`MinesSpec::worked`]).
    pub worked: u8,
    pub lodes: (i32, i32),
    pub lode_width: (i32, i32),
    pub lean: i32,
    pub station: (i32, i32),
    pub plot: i32,
    pub haulage: (i32, i32),
    pub cross_cuts: (i32, i32),
    pub pillar_every: i32,
    pub turn: u32,
    pub chamber_area: i32,
    pub hollow_area: i32,
    pub hollow_rock: u32,
    pub smoothing: usize,
    pub min_pocket: usize,
    pub vault_chance: u32,
    pub second_vault_chance: u32,
    pub max_locked: usize,
    pub lit_chance: u32,
    pub lamp_every: usize,
    pub lava_share: i64,
    pub min_pool: i32,
    pub lava_stairs: i32,
    pub lava_tries: usize,
    pub hidden_caves: HiddenCaves,
}

impl MinesParams {
    /// Rock round a named vault in the plot (`mapgen/site.rs`): its ring, and a cell for the
    /// tunnel from its entrance.
    pub const PLOT_RING: i32 = 2;

    /// Whether the plot of a floor of `size` may hold a named vault of `vault`'s size, its rock
    /// round it counted: at most [`MinesParams::plot`] percent of the floor's width and height.
    pub fn plot_holds(&self, vault: (i32, i32), (w, h): (i32, i32)) -> bool {
        let fits = |v: i32, side: i32| (v + 2 * Self::PLOT_RING) * 100 <= side * self.plot;
        fits(vault.0, w) && fits(vault.1, h)
    }
}

impl MinesSpec {
    /// The parameters of the floor at `place` among the branch's mines floors.
    pub fn at(&self, place: (u32, u32)) -> MinesParams {
        MinesParams {
            openness: percent(self.openness.at(place)),
            lava: percent(self.lava.at(place)),
            worked: percent(self.worked.at(place)),
            lodes: self.lodes,
            lode_width: self.lode_width,
            lean: self.lean,
            station: self.station,
            plot: self.plot,
            haulage: self.haulage,
            cross_cuts: self.cross_cuts,
            pillar_every: self.pillar_every,
            turn: self.turn,
            chamber_area: self.chamber_area,
            hollow_area: self.hollow_area,
            hollow_rock: self.hollow_rock,
            smoothing: self.smoothing,
            min_pocket: self.min_pocket,
            vault_chance: self.vault_chance,
            second_vault_chance: self.second_vault_chance,
            max_locked: self.max_locked,
            lit_chance: self.lit_chance,
            lamp_every: self.lamp_every,
            lava_share: self.lava_share,
            min_pool: self.min_pool,
            lava_stairs: self.lava_stairs,
            lava_tries: self.lava_tries,
            hidden_caves: self.hidden_caves.clone(),
        }
    }
}

/// `v` as a percentage, clamped.
fn percent(v: i32) -> u8 {
    u8::try_from(v.clamp(0, 100)).unwrap_or(100)
}

params! {
    /// The minster generator's (`mapgen/minster.rs`) as data gives them: `flood` and `ruin` are
    /// [`ParamRamp`]s over the branch's minster floors; [`MinsterSpec::at`] gives a floor its
    /// [`MinsterParams`].
    MinsterSpec / MinsterOver {
        /// How high the water stands, 0 to 100: low, only the low points hold shallow water;
        /// high, whole rooms stand in it, with deep water in the low chapels and tombs and the
        /// drains.
        flood: ParamRamp,
        /// How far the plan has fallen, 0 to 100: rubble, fallen pillars and walls, the fen
        /// pushing in (`mapgen/ruin.rs`).
        ruin: ParamRamp,
        /// Chance (percent) that a floor gets a random vault, as on a rooms floor.
        vault_chance: u32,
        /// Chance (percent) of a door between two neighbouring rooms that have none, for loops.
        loop_chance: u32,
        /// Chance (percent) that the central room holds the floor's altar (its side and church
        /// the level's `altars` and `altar_faith`).
        altar_chance: u32,
        /// The central room's half-height in rows, least and most; its half-width is twice
        /// that and one more.
        centre: [i32; 2],
        /// How far the central room may lie from the middle: columns, rows.
        centre_offset: [i32; 2],
        /// The quarters' grains: the least and most width of a room, in columns (heights are
        /// about half, at least three rows). Each quarter draws one.
        grains: Vec<[i32; 2]>,
        /// Chance (percent) that a quarter large enough has a garth: an open court with a
        /// cloister walk round it.
        garth_chance: u32,
        /// Chance (percent) that a side room is lit, less a third of the flood.
        lit_chance: i32,
        /// The most stores and tombs a floor locks (with the branch's key).
        max_locked: usize,
        /// Water stands deep where the floor lies this much lower than where it stands shallow.
        deep_margin: i32,
        /// The culvert down the east–west corridor runs from this flood up; the sunk drain at
        /// its end and the broken drains from `drain_flood`.
        culvert_flood: i32,
        drain_flood: i32,
    }
}

/// A minster floor's parameters: [`MinsterSpec`] with its ramps read at the floor's place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MinsterParams {
    /// 0–100: how high the water stands ([`MinsterSpec::flood`]).
    pub flood: i32,
    /// 0–100: how far the plan has fallen ([`MinsterSpec::ruin`]).
    pub ruin: i32,
    pub vault_chance: u32,
    pub loop_chance: u32,
    pub altar_chance: u32,
    pub centre: [i32; 2],
    pub centre_offset: [i32; 2],
    pub grains: Vec<[i32; 2]>,
    pub garth_chance: u32,
    pub lit_chance: i32,
    pub max_locked: usize,
    pub deep_margin: i32,
    pub culvert_flood: i32,
    pub drain_flood: i32,
}

impl MinsterSpec {
    /// The parameters of the floor at `place` among the branch's minster floors.
    pub fn at(&self, place: (u32, u32)) -> MinsterParams {
        MinsterParams {
            flood: self.flood.at(place).clamp(0, 100),
            ruin: self.ruin.at(place).clamp(0, 100),
            vault_chance: self.vault_chance,
            loop_chance: self.loop_chance,
            altar_chance: self.altar_chance,
            centre: self.centre,
            centre_offset: self.centre_offset,
            grains: self.grains.clone(),
            garth_chance: self.garth_chance,
            lit_chance: self.lit_chance,
            max_locked: self.max_locked,
            deep_margin: self.deep_margin,
            culvert_flood: self.culvert_flood,
            drain_flood: self.drain_flood,
        }
    }
}

params! {
    /// The tower generator's (`mapgen/tower.rs`).
    TowerParams / TowerOver {
        /// The least a room is across, each way: a wall leaves this much floor on each side.
        least_side: i32,
        /// A stretch whose sides are both at most this is a room, never divided.
        room_side: i32,
        /// A stretch with a side longer than this is always divided; between the two, by
        /// `split_odds`.
        hall_side: i32,
        /// Percent a stretch between `room_side` and `hall_side` is divided (else a hall).
        split_odds: u32,
        /// A wall at least this long gets a second doorway by `second_door_odds` percent.
        long_wall: i32,
        second_door_odds: u32,
        /// Of the doorways, percent closed doors and open doors; the rest are open gaps.
        closed_door_odds: u32,
        open_door_odds: u32,
        /// Every room has a sconce; one of this many cells or more a second, and one with a side
        /// `lit_side` long or longer one more (in its corners, then the middles of its long
        /// sides): the halls are lit, their middles and the doorways in shadow.
        lit_area: i32,
        lit_side: i32,
    }
}

params! {
    /// The castle generator's (`mapgen/castle/`) as data gives them: `ruin` is a [`ParamRamp`]
    /// over the branch's castle floors; [`CastleSpec::at`] gives a floor its [`CastleParams`].
    /// A range is `[least, most]`, inclusive; a chance is in percent.
    CastleSpec / CastleOver {
        /// How far the castle has fallen, 0 to 100: walls between rooms fallen to rubble, heaps,
        /// the wall passage blocked in places (`mapgen/ruin.rs`).
        ruin: ParamRamp,
        /// Chance that the curtain has one or two corners cut, and how far a cut reaches along
        /// each side, in cells.
        cut_chance: u32,
        cut: [i32; 2],
        /// Chance (of the rest) that one long side is bowed out, and how far, in cells.
        bow_chance: u32,
        bow: [i32; 2],
        /// A long side gets one more tower per this many cells of it, besides its corners'.
        tower_every: i32,
        /// Chance that the towers are round (else square): one draw for the castle.
        round_chance: u32,
        /// How deep a range of rooms is, in cells.
        range_depth: [i32; 2],
        /// The fewest rows the great hall and the ward have.
        great_least: i32,
        /// The share of the great spaces' length the hall takes, in percent.
        hall_share: [i32; 2],
        /// A range is cut by cross walls into rooms (`mapgen/tower.rs`'s rule, one way): a room
        /// is at least `room_least` cells long; a stretch longer than `room_side` is cut by
        /// `split_odds` percent, one longer than `hall_side` always.
        room_least: i32,
        room_side: i32,
        hall_side: i32,
        split_odds: u32,
        /// Doors from each run of a range onto its great space.
        great_doors: [i32; 2],
        /// Doors from the wall passage into the rooms behind it.
        wall_doors: [i32; 2],
        /// Of the doors between rooms, percent closed and open; the rest are bare doorways.
        closed_door_odds: u32,
        open_door_odds: u32,
        /// The ward is pillared past the first floor: a pillar every this many cells each way.
        pillar_every: i32,
        /// Chance that a room other than the arrival's has sconces.
        lit_chance: u32,
        /// One block in the wall passage per this much ruin.
        block_per_ruin: i32,
        /// The most rooms a floor locks (with the branch's key).
        max_locked: usize,
        /// Doors cut where they save a long walk, after the castle's own (`mapgen/loops.rs`).
        loops: Loops,
        /// What the rooms of the ranges are, by how many doors they lie from the way in.
        roles: Vec<CastleRole>,
    }
}

/// A room's role in a castle: where it may lie, how big,
/// what it needs beside it, and how it is dressed.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CastleRole {
    /// Its name in `ascmearc-cli gen` (no player sees it).
    pub id: String,
    /// The band of depth it takes, in percent of the floor's deepest range room (doors from the
    /// way in), inclusive.
    pub depth: [u32; 2],
    /// The fewest floor cells its room has.
    pub least: usize,
    /// How many rooms take it, fewest and most (fewer if too few rooms suit).
    pub count: [usize; 2],
    /// A door must join its room to a room of this: `"hall"`, `"ward"`, or another role's id.
    #[serde(default)]
    pub beside: Option<String>,
    /// The room effect it is made, where one fits (`room_effects/`).
    #[serde(default)]
    pub effect: Option<Ref<super::RoomEffectDef>>,
    /// Else (or with no effect) the furniture stood along its walls (`mapgen/dress.rs`).
    #[serde(default)]
    pub furniture: Option<super::Dressing>,
}

/// A castle floor's parameters: [`CastleSpec`] with its ramp read at the floor's place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CastleParams {
    /// 0–100: how far the castle has fallen ([`CastleSpec::ruin`]).
    pub ruin: i32,
    pub spec: CastleSpec,
}

impl CastleSpec {
    /// What its numbers must agree on: each range in order, the sizes it cuts with sound.
    fn check(&self) -> Result<(), String> {
        let ranges = [
            ("cut", self.cut),
            ("bow", self.bow),
            ("range_depth", self.range_depth),
            ("hall_share", self.hall_share),
            ("great_doors", self.great_doors),
            ("wall_doors", self.wall_doors),
        ];
        if let Some((name, _)) = ranges.iter().find(|(_, [a, b])| a > b || *a < 0) {
            return Err(format!("`{name}` is [least, most], from 0"));
        }
        if self.range_depth[0] < 3 || self.room_least < 3 || self.great_least < 3 {
            return Err("`range_depth`, `room_least`, and `great_least` are at least 3".into());
        }
        if self.tower_every < 10 || self.pillar_every < 2 || self.block_per_ruin < 1 {
            return Err(
                "`tower_every` is at least 10, `pillar_every` 2, `block_per_ruin` 1".into(),
            );
        }
        for r in &self.roles {
            if r.count[0] > r.count[1] || r.depth[0] > r.depth[1] || r.depth[1] > 100 {
                return Err(format!(
                    "role `{}`: `count` and `depth` are [least, most], `depth` to 100",
                    r.id
                ));
            }
            if let Some(furniture) = &r.furniture {
                (furniture.check()).map_err(|m| format!("role `{}`: furniture: {m}", r.id))?;
            }
        }
        Ok(())
    }

    /// The parameters of the floor at `place` among the branch's castle floors.
    pub fn at(&self, place: (u32, u32)) -> CastleParams {
        CastleParams {
            ruin: self.ruin.at(place).clamp(0, 100),
            spec: self.clone(),
        }
    }
}

impl CastleParams {
    /// Whether the plot of a castle floor of `size` holds named vaults of `vault`'s size (side
    /// by side, a cell of rock between them): no wider than a third of the floor, and leaving a
    /// range of the least depth, the great spaces, and their walls in the rows inside the
    /// curtain (`mapgen/castle/site.rs`).
    pub fn plot_holds(&self, (vw, vh): (i32, i32), (w, h): (i32, i32)) -> bool {
        let s = &self.spec;
        let rows = h - 2 * CASTLE_INSET - 6;
        vw + 2 <= w / 3 && vh.max(s.range_depth[0]) + s.great_least + s.range_depth[0] + 2 <= rows
    }
}

/// Cells from a castle floor's edge to its curtain's outer wall: room for a tower outside it.
pub const CASTLE_INSET: i32 = 5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_run_pinned_on_a_line_or_by_the_square() {
        let line = ParamRamp::Line([10, 85]);
        // Fennmynster's eight floors.
        let flood: Vec<i32> = (0..8).map(|d| line.at((d, 7))).collect();
        assert_eq!(flood, [10, 20, 31, 42, 52, 63, 74, 85]);
        assert_eq!(line.at((0, 0)), 10, "a lone floor gets the first value");
        assert_eq!(ParamRamp::Pinned(40).at((3, 7)), 40);
        let square = ParamRamp::Curve(RampCurve {
            from: 0,
            to: 100,
            curve: Curve::Square,
        });
        // Fyrdelf's twelve mines floors (docs/dev/mapgen.md "Mines").
        let lava: Vec<i32> = (0..12).map(|d| square.at((d, 11))).collect();
        assert_eq!(lava, [0, 0, 3, 7, 12, 20, 29, 39, 51, 65, 81, 100]);
        let openness: Vec<i32> = (0..12)
            .map(|d| ParamRamp::Line([0, 100]).at((d, 11)))
            .collect();
        assert_eq!(openness, [0, 9, 18, 27, 36, 45, 54, 63, 72, 81, 90, 100]);
        // Fyrdelf's worked lodes: up to the middle floors, less at the bottom.
        let arch = ParamRamp::Arch([30, 80, 40]);
        let worked: Vec<i32> = (0..12).map(|d| arch.at((d, 11))).collect();
        assert_eq!(worked, [30, 39, 48, 57, 66, 75, 77, 70, 62, 55, 48, 40]);
        assert_eq!(arch.at((0, 0)), 30, "a lone floor gets the first value");
    }

    #[test]
    fn a_rows_generator_layers_over_the_templates_of_its_kind_only() {
        let spec = |text: &str| -> GeneratorSpec {
            toml::from_str::<toml::Table>(&format!("g = {text}"))
                .unwrap()
                .remove("g")
                .unwrap()
                .try_into()
                .unwrap()
        };
        let template = spec("{ kind = \"caves\", rock = 50, smoothing = 3 }");
        let same = spec("{ kind = \"caves\", smoothing = 7 }");
        assert_eq!(
            same.over(&template),
            spec("{ kind = \"caves\", rock = 50, smoothing = 7 }")
        );
        let other = spec("{ kind = \"rooms\", gap = 3 }");
        assert_eq!(other.over(&template), other);
        for bad in [
            "{ kind = \"caves\", gap = 3 }",
            "{ kind = \"lava\" }",
            "{ rock = 50 }",
            "\"caves\"",
        ] {
            let parsed = toml::from_str::<toml::Table>(&format!("g = {bad}"))
                .unwrap()
                .remove("g")
                .unwrap()
                .try_into::<GeneratorSpec>();
            assert!(parsed.is_err(), "{bad}");
        }
    }

    #[test]
    fn the_built_in_defaults_give_every_kind_its_parameters() {
        let files = crate::content::ContentFiles::builtin();
        let text = files.get("data/generators.toml").expect("the file");
        let parse =
            |text: &str| super::super::table::tests::in_builtin(|| GeneratorDefaults::parse(text));
        parse(text).expect("parses");
        let bad = text.replace("rock = 45", "rock = 45\nfill = 3");
        assert!(parse(&bad).is_err(), "an unknown field");
        let bad = text.replace("flood = [10, 85]", "flood = [10, 185]");
        let err = parse(&bad).unwrap_err();
        assert!(err.contains("[minster] flood: 0 to 100"), "{err}");
    }

    #[test]
    fn a_number_its_builder_cannot_build_with_is_refused() {
        use crate::test_support::refused;
        let least = |field: &str| format!("`{field}` is at least 1");
        for (field, given, zero) in [
            ("lamp_block", "16", "0"),
            ("cavern_kinds", "[[40, [3, 5]", "[[40, [0, 5]"),
            ("zone", "[14, 9]", "[14, 0]"),
            ("fill_per", "2", "0"),
            ("min_cavern", "8", "0"),
            ("min_caverns", "3", "0"),
            ("bend_segment", "5", "0"),
            ("leg", "[7, 14]", "[0, 0]"),
            ("chamber_area", "80", "0"),
            ("hollow_area", "300", "0"),
            ("lamp_every", "12", "0"),
            ("lava_share", "5", "0"),
            ("least_side", "3", "-1"),
        ] {
            let [from, to] = [given, zero].map(|v| format!("\n{field} = {v}"));
            refused(&[("generators", &from, &to, &least(field))]);
        }
        let grains = "grains = [[3, 6], [4, 9], [6, 14]]";
        let dressing = "furniture: per_cells and most are at least 1";
        refused(&[
            ("generators", grains, "grains = []", "`grains`"),
            ("generators", grains, "grains = [[-9, 6]]", "`grains`"),
            ("generators", "bend = 50", "bend = 100", "`bend`"),
            ("generators", "per_cells = 14", "per_cells = 0", dressing),
            ("generators", "14, most = 2", "14, most = 0", dressing),
        ]);
        let branch = "campaigns/showcase/data/dungeons/showcase.toml";
        let (sizes, styles) = ("[8, [22, 42]]", "styles = [[1, \"worms\"]]");
        let boxed = format!("{styles}, outline = {{ box = 1, round = 0 }}");
        let unshaped = boxed.replace("box = 1", "box = 0");
        for (from, to, said) in [
            (
                "cover = 35",
                "cover = 35, lamp_block = 0",
                &*least("lamp_block"),
            ),
            (&boxed, styles, "`round = 0`"),
            (
                "[[1, [80, 140]], [8, [22, 42]]]",
                "[]",
                "the weights of each",
            ),
            (sizes, "[8, [11, 42]]", "from 12"),
            (sizes, "[8, [12, 10001]]", "to 10000"),
            (&boxed, &unshaped, "sum to 1 at least"),
            ("cover = 35", "cover = 71", "`cover` at most 70"),
            (styles, "styles = [[1, \"x\"]]", "cave style"),
            (styles, "styles = []", "the weights of each"),
        ] {
            refused(&[(branch, from, to, said)]);
        }
        refused(&[(
            "rules/cave_styles",
            "weights = [",
            "weights = [7,",
            "63 weights, not 62",
        )]);
        let rough = "`rough` is at most 1000";
        refused(&[("rules/cave_styles", "rough = 160", "rough = 1001", rough)]);
    }
}
