//! Rods (the magic design §9): an object with an `[object.rod]`
//! table holds an effect no spell has, of the rod effects (`data/rod_effects/`, one
//! `[[rod_effect]]` a file), and costs its user mana for each use instead of charges; its reach
//! grows on a ladder of the user's stats as a spell's does (`grows.range`, the spell scaling
//! design §7.5); nothing of the user's level is read: a rod is the same in anyone's hands. It goes in the
//! missile weapon slot and is used as a missile weapon is (`t`, `fire:X,Y`), as a wand is.
//!
//! ```toml
//! [object.rod]
//! effect = "digging"   # an id of data/rod_effects/
//! mana = 6             # what a use costs its user, before their talents
//! ```
//!
//! A rod effect (`data/rod_effects/README.toml` has the format) is its shape, its reach, and what
//! it does, by `kind`, on existing code: `dig` (walls give way, as to digging), `teleport` (the
//! creature hit is moved, as by a teleport trap), `status` (a status on everyone in a burst, as a
//! hex's).

use super::spell_ladder::{Ladder, Unit};
use super::table::{Ref, Table};
use super::{Content, ContentError, Purpose, StatusDef, StatusId, Tags, TrapNoise};
use crate::noise::MAX_LOUDNESS;
use crate::stats::Stats;
use serde::Deserialize;

/// How a rod effect goes from its user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RodShape {
    /// Every cell of a straight line from the user toward the cell aimed at, as far as its reach,
    /// through what it breaks.
    Line,
    /// A bolt toward the cell aimed at, as far as its reach, that stops at the first creature (or
    /// the first wall) on its way.
    Bolt,
    /// A burst of its `radius` at the cell aimed at, within its reach (stopped short by a wall
    /// as a thrown burst is).
    Burst,
}

impl RodShape {
    pub const fn id(self) -> &'static str {
        match self {
            RodShape::Line => "line",
            RodShape::Bolt => "bolt",
            RodShape::Burst => "burst",
        }
    }
}

/// What a rod effect does where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RodDoes {
    /// Every wall on its line whose hardness is below `power` gives way at once, as dug through;
    /// the first that does not (or the level's edge) stops it.
    Dig { power: u16 },
    /// The creature its bolt hits is moved to a free cell of the level, as by a teleport trap.
    Teleport,
    /// Everyone in its burst but the user suffers `status` at `severity`; with `up_to_level`,
    /// only creatures whose level is at most it do (the others shrug it off). Fear (a status
    /// that flees) takes them by the fear rule, its Willpower check against `difficulty`.
    Status {
        status: StatusId,
        severity: u16,
        up_to_level: Option<u8>,
        difficulty: Option<i32>,
    },
}

impl RodDoes {
    /// Its kind's id, as data writes it.
    pub const fn kind(&self) -> &'static str {
        match self {
            RodDoes::Dig { .. } => "dig",
            RodDoes::Teleport => "teleport",
            RodDoes::Status { .. } => "status",
        }
    }
}

/// A rod effect (`data/rod_effects/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RodEffect {
    pub id: String,
    /// What the player calls it once they know the rod: "Digging".
    pub name: String,
    /// What it does, in words, for the item description.
    pub description: String,
    pub shape: RodShape,
    /// How far it reaches for anyone, in cells: the base.
    pub range: u8,
    /// Its reach's ladder (`grows.range`, cells), if it grows.
    pub grows: Option<Ladder>,
    /// A burst's radius (0 for the other shapes).
    pub radius: u8,
    /// The noise it makes where it goes off (a burst's centre, a line's or a bolt's user).
    pub noise: Option<TrapNoise>,
    pub does: RodDoes,
    /// What it is for, by which a creature that carries the rod chooses it
    /// (`world/creatures/carried.rs`).
    pub purpose: Purpose,
}

super::table::record!(RodEffect = "rod effect");

impl RodEffect {
    /// How far it reaches for a user of effective `stats`: the rung of its ladder their score
    /// in the ladder's stat reaches, its `range` below the first.
    pub fn reach(&self, stats: &Stats) -> i32 {
        let base = i32::from(self.range);
        let Some(ladder) = &self.grows else {
            return base;
        };
        let rung = ladder.rung_at(i32::from(stats.score(ladder.stat)));
        (ladder.value(rung))
            .and_then(|v| v.number())
            .unwrap_or(base)
    }
}

/// A rod (`[object.rod]`): the effect it holds and its cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rod {
    pub effect: Ref<RodEffect>,
    /// The mana a use costs its user, before their talents (Channeler, Frugal caster).
    pub mana: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RodEffectFile {
    #[serde(default)]
    rod_effect: Vec<RodEffectSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RodEffectSpec {
    id: String,
    name: String,
    description: String,
    shape: String,
    range: u8,
    grows: Option<GrowsSpec>,
    radius: Option<u8>,
    noise: Option<TrapNoise>,
    kind: String,
    power: Option<u16>,
    status: Option<Ref<StatusDef>>,
    severity: Option<u16>,
    up_to_level: Option<u8>,
    difficulty: Option<i32>,
    #[serde(default)]
    tags: Tags,
    player_only: Option<String>,
}

/// `[rod_effect.grows]` as written: the reach's ladder.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GrowsSpec {
    range: Option<String>,
}

/// Parses the rod effect files, in path order; statuses must be loaded.
pub(super) fn parse<'a>(
    files: impl Iterator<Item = (&'a str, &'a str)>,
    content: &Content,
) -> Result<Table<RodEffect>, ContentError> {
    let mut all: Table<RodEffect> = Table::default();
    for (path, text) in files {
        let file: RodEffectFile =
            toml::from_str(text).map_err(|e| ContentError::new(path, e.to_string()))?;
        for spec in file.rod_effect {
            let id = spec.id.clone();
            let effect = resolve(spec, content)
                .map_err(|m| ContentError::new(path, format!("rod effect `{id}`: {m}")))?;
            all.push(path, effect)?;
        }
    }
    Ok(all)
}

fn resolve(spec: RodEffectSpec, content: &Content) -> Result<RodEffect, String> {
    let shape = match spec.shape.as_str() {
        "line" => RodShape::Line,
        "bolt" => RodShape::Bolt,
        "burst" => RodShape::Burst,
        other => return Err(format!("unknown shape `{other}` (line, bolt, burst)")),
    };
    let grows = match spec.grows.and_then(|g| g.range) {
        Some(text) => Some(Ladder::parse(&text, Unit::Cells).map_err(|e| format!("grows: {e}"))?),
        None => None,
    };
    let radius = match (shape, spec.radius) {
        (RodShape::Burst, r) => r.unwrap_or(0),
        (_, Some(_)) => return Err("only a burst has a `radius`".into()),
        (_, None) => 0,
    };
    if let Some(noise) = spec.noise
        && noise.loudness > MAX_LOUDNESS
    {
        return Err(format!("`noise` loudness is at most {MAX_LOUDNESS}"));
    }
    // Only the fields its kind reads.
    let fields = [
        ("power", spec.power.is_some()),
        ("status", spec.status.is_some()),
        ("severity", spec.severity.is_some()),
        ("up_to_level", spec.up_to_level.is_some()),
        ("difficulty", spec.difficulty.is_some()),
    ];
    let (reads, wants): (&[&str], RodShape) = match spec.kind.as_str() {
        "dig" => (&["power"], RodShape::Line),
        "teleport" => (&[], RodShape::Bolt),
        "status" => (
            &["status", "severity", "up_to_level", "difficulty"],
            RodShape::Burst,
        ),
        other => return Err(format!("unknown kind `{other}` (dig, teleport, status)")),
    };
    if let Some((name, _)) = fields.iter().find(|(n, set)| *set && !reads.contains(n)) {
        return Err(format!("a `{}` effect has no `{name}`", spec.kind));
    }
    if shape != wants {
        return Err(format!("a `{}` effect is a `{}`", spec.kind, wants.id()));
    }
    let does = match spec.kind.as_str() {
        "dig" => {
            let power = spec.power.ok_or("a `dig` effect needs a `power`")?;
            RodDoes::Dig { power }
        }
        "teleport" => RodDoes::Teleport,
        _ => {
            let status = spec
                .status
                .ok_or("a `status` effect needs a `status`")?
                .id();
            let name = &content.status(status).id;
            // `Effects::add` clamps it to 1 to the status's max.
            let severity = spec.severity.unwrap_or(1);
            // Fear is the fear rule's: a Willpower difficulty, and only fear has one.
            match (content.status(status).flees, spec.difficulty) {
                (true, None) => return Err(format!("`{name}` is fear: it takes a `difficulty`")),
                (false, Some(_)) => return Err("only fear has a `difficulty`".into()),
                _ => {}
            }
            RodDoes::Status {
                status,
                severity,
                up_to_level: spec.up_to_level,
                difficulty: spec.difficulty,
            }
        }
    };
    let purpose = Purpose::new(spec.tags, spec.player_only)?;
    Ok(RodEffect {
        id: spec.id,
        name: spec.name,
        description: spec.description,
        shape,
        range: spec.range,
        grows,
        radius,
        noise: spec.noise,
        does,
        purpose,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::table::tests::read_table;

    fn read(file: &str) -> Result<Table<RodEffect>, ContentError> {
        read_table(file, |files, content| parse(files, content))
    }

    /// The reach is the effect's `range` below the ladder's first rung, then the value of the
    /// highest rung the user's score in the ladder's stat reaches.
    #[test]
    fn reach_is_the_range_below_the_ladder_then_the_rung_reached() {
        let effects = read(
            "[[rod_effect]]\nid = \"x\"\nname = \"X\"\ndescription = \"x\"\nshape = \"bolt\"\n\
             range = 3\ngrows.range = \"willpower 14 5, 18 9\"\nkind = \"teleport\"\n\
             tags = [\"flee\"]\n",
        )
        .expect("valid");
        let effect = &effects[0];
        let with = |willpower: u8| {
            let will = crate::stats::Stat::Willpower;
            let average = i32::from(Stats::default().score(will));
            let stats = Stats::default().raised(|s| {
                if s == will {
                    i32::from(willpower) - average
                } else {
                    0
                }
            });
            effect.reach(&stats)
        };
        assert_eq!([3, 13, 14, 17, 18, 40].map(with), [3, 3, 5, 5, 9, 9]);
    }

    #[test]
    fn malformed_effects_are_refused() {
        let base =
            "[[rod_effect]]\nid = \"x\"\nname = \"X\"\ndescription = \"x\"\ntags = [\"flee\"]\n";
        let cases = [
            (
                "shape = \"cone\"\nrange = 3\nkind = \"teleport\"",
                "unknown shape",
            ),
            (
                "shape = \"bolt\"\nrange = 3\nkind = \"fly\"",
                "unknown kind",
            ),
            (
                "shape = \"line\"\nrange = 3\nkind = \"teleport\"",
                "is a `bolt`",
            ),
            (
                "shape = \"bolt\"\nrange = 3\nkind = \"teleport\"\npower = 4",
                "has no `power`",
            ),
            (
                "shape = \"line\"\nrange = 3\nkind = \"dig\"",
                "needs a `power`",
            ),
            (
                "shape = \"burst\"\nrange = 3\nradius = 1\nkind = \"status\"\nstatus = \"nope\"",
                "unknown status",
            ),
            (
                "shape = \"bolt\"\nrange = 4\ngrows.range = \"cunning 14 5\"\nkind = \"teleport\"",
                "unknown stat",
            ),
            (
                "shape = \"bolt\"\nrange = 4\ngrows.radius = \"willpower 14 5\"\nkind = \"teleport\"",
                "unknown field",
            ),
            (
                "shape = \"bolt\"\nrange = 4\nkind = \"teleport\"\nup_to_level = 5",
                "has no `up_to_level`",
            ),
            (
                "shape = \"bolt\"\nrange = 3\nmax_range = 9\nkind = \"teleport\"",
                "unknown field `max_range`",
            ),
            (
                "shape = \"bolt\"\nrange = 3\nradius = 1\nkind = \"teleport\"",
                "only a burst has a `radius`",
            ),
        ];
        for (body, want) in cases {
            let err = read(&format!("{base}{body}\n"))
                .expect_err(body)
                .to_string();
            assert!(err.contains(want), "{body}: {err}");
        }
        // Ranges, severities, and reaches are the author's.
        for body in [
            "shape = \"burst\"\nrange = 0\nkind = \"status\"\nstatus = \"asleep\"\nseverity = 5",
            "shape = \"bolt\"\nrange = 4\ngrows.range = \"willpower 14 3, 18 40\"\nkind = \"teleport\"",
        ] {
            read(&format!("{base}{body}\n")).expect(body);
        }
    }
}
