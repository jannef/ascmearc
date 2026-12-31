// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `sweep`: every branch floor (and, with `--areas`, some local areas) for some seeds, one line
//! each; with `--time`, instead a table of how long generation took per generator kind and
//! level size (docs/dev/cli.md "Probes"; the targets in docs/dev/mapgen.md "Generation
//! time"). Wall-clock time is read here, never in `ascmearc-simulation`.

use ascmearc_simulation::content::{Content, GeneratorKind, local_area_id};
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::magic::loot::Finder;
use ascmearc_simulation::mapgen::{self, Effort};
use ascmearc_simulation::probe;
use clap::Args;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

#[derive(Debug, Args)]
pub(crate) struct SweepArgs {
    /// Seeds 1 to N.
    #[arg(long, default_value_t = 3)]
    pub seeds: u64,
    /// Only these branches, by id, separated by commas (`depths,fyrdelf`); every one without it.
    #[arg(long)]
    pub branches: Option<String>,
    /// The floors of an endless branch generated (it has no last one).
    #[arg(long, default_value_t = 6)]
    pub endless_depth: u32,
    /// Also this many local areas of each campaign's overworld, spread evenly over its
    /// explorable cells.
    #[arg(long, default_value_t = 0)]
    pub areas: usize,
    /// The finder's talents, by id, separated by commas (`treasure_hunter,hoard_sense`): what
    /// the levels' loot rolls for.
    #[arg(long)]
    pub talents: Option<String>,
    /// Print how long generation took instead of the levels: per generator kind and size, the
    /// median and the worst time and the attempts used. A report: no time fails.
    #[arg(long)]
    pub time: bool,
    /// Make the local areas this size, `WxH` (`120x120`, the continuous world's square,
    /// docs/design/continuous-world.md §3.1) instead of the game's.
    #[arg(long, value_parser = parse_size)]
    pub area_size: Option<(i32, i32)>,
}

/// A size written `WxH`, each at least 10.
fn parse_size(text: &str) -> Result<(i32, i32), String> {
    let (w, h) = text.split_once('x').ok_or("a size is WxH, as 120x120")?;
    let n = |t: &str| t.trim().parse::<i32>().map_err(|e| format!("`{t}`: {e}"));
    let (w, h) = (n(w)?, n(h)?);
    match w >= 10 && h >= 10 {
        true => Ok((w, h)),
        false => Err("each side is at least 10".into()),
    }
}

/// The level `id` made for the run `at` with `finder`'s talents, a local area at `size` if
/// given, and what it took.
fn make(
    content: &Content,
    at: (&str, u64),
    id: &str,
    (finder, size): (Finder, Option<(i32, i32)>),
) -> (
    Result<ascmearc_simulation::content::LevelTemplate, mapgen::GenError>,
    Effort,
) {
    match size {
        Some(size) if content.local_area(at.0, id).is_some() => {
            mapgen::local::generate_sized(content, at, id, size, finder)
        }
        _ => mapgen::generate_measured(content, at, id, finder),
    }
}

/// One line per generated level of every branch (or `--branches`), per seed: floors 1 to its
/// depth (an endless branch's to `--endless-depth`; a branch of Pits its first Pit's), then
/// `--areas` local areas of each overworld; or, with `--time`, the timing table.
pub(crate) fn command(content: &Content, args: &SweepArgs) -> Result<(), String> {
    if args.time {
        print!("{}", time_table(content, args)?);
        return Ok(());
    }
    let finder = crate::finder(content, args.talents.as_deref())?;
    for (campaign, id) in levels(content, args)? {
        for seed in 1..=args.seeds {
            match make(content, (&campaign, seed), &id, (finder, args.area_size)).0 {
                Ok(level) => println!("seed {seed} {}", probe::level(&level)),
                Err(e) => println!("seed {seed} {id}: cannot generate: {e}"),
            }
        }
    }
    Ok(())
}

/// The levels swept, as `(campaign, level id)`: the branches' floors, then the local areas.
fn levels(content: &Content, args: &SweepArgs) -> Result<Vec<(String, String)>, String> {
    let wanted: Option<Vec<String>> = (args.branches.as_deref()).map(|list| {
        (list.split(',').map(str::trim))
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect()
    });
    if let Some(wanted) = &wanted
        && let Some(id) = wanted.iter().find(|id| content.dungeon(id).is_none())
    {
        return Err(format!("unknown branch `{id}`"));
    }
    let mut levels = Vec::new();
    for dungeon in content.dungeons() {
        if wanted.as_ref().is_some_and(|w| !w.contains(&dungeon.id)) {
            continue;
        }
        let campaign = dungeon.campaign.as_deref().unwrap_or("showcase");
        let depth = match dungeon.endless {
            Some(_) => args.endless_depth,
            None => dungeon.depth,
        };
        for floor in dungeon.first()..=depth {
            let id = match dungeon.portal {
                Some(_) => dungeon.pit_level_id(1, floor),
                None => dungeon.level_id(floor),
            };
            levels.push((campaign.to_string(), id));
        }
    }
    for campaign in content.campaigns() {
        levels.extend(areas(content, &campaign.id, args.areas).map(|id| (campaign.id.clone(), id)));
    }
    Ok(levels)
}

/// `count` local areas of `campaign`'s overworld, spread evenly over its explorable cells in
/// row order (all of them if it has fewer).
fn areas(content: &Content, campaign: &str, count: usize) -> impl Iterator<Item = String> {
    let all: Vec<String> = match content.overworld_of(campaign) {
        Some(map) if count > 0 => (0..map.terrain.height())
            .flat_map(|y| (0..map.terrain.width()).map(move |x| local_area_id(Pos { x, y })))
            .filter(|id| content.local_area(campaign, id).is_some())
            .collect(),
        _ => Vec::new(),
    };
    let take = count.min(all.len());
    (0..take).map(move |i| all[i * all.len() / take].clone())
}

/// What one kind and size took: every generation's time and attempts, and how many failed.
#[derive(Default)]
struct Row {
    times: Vec<Duration>,
    attempts: Vec<u32>,
    failed: usize,
}

/// The `--time` report, a Markdown table (the weekly run pastes it into its summary): per
/// generator kind and size, how many levels were made, the median and the worst time of the
/// whole `generate_measured` call (every attempt, the loot and the population), and the attempts
/// used, the mean and the most; then each level that could not be made, and each floor its own
/// generator failed.
fn time_table(content: &Content, args: &SweepArgs) -> Result<String, String> {
    let finder = crate::finder(content, args.talents.as_deref())?;
    let mut rows: BTreeMap<(Option<GeneratorKind>, (i32, i32)), Row> = BTreeMap::new();
    let (mut failures, mut fallbacks) = (Vec::new(), Vec::new());
    for (campaign, id) in levels(content, args)? {
        for seed in 1..=args.seeds {
            let how = (finder, args.area_size);
            let (made, effort, took) = timed(content, (&campaign, seed), &id, how);
            let row = rows.entry((effort.kind, effort.size)).or_default();
            row.times.push(took);
            row.attempts.push(effort.attempts);
            match made {
                Err(e) => {
                    row.failed += 1;
                    failures.push(format!("- seed {seed} {id}: {e}"));
                }
                Ok(_) if effort.fell_back() => fallbacks.push(format!("- seed {seed} {id}")),
                Ok(_) => {}
            }
        }
    }
    let mut out = String::new();
    let build = match cfg!(debug_assertions) {
        true => "a debug build: the targets are for a release build",
        false => "a release build",
    };
    let _ = writeln!(
        out,
        "Generation times, {build}, seeds 1 to {}:\n",
        args.seeds
    );
    out.push_str("| Kind | Size | Levels | Median | Worst | Attempts |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for ((kind, (w, h)), row) in &mut rows {
        row.times.sort();
        let n = row.times.len();
        let mean = row.attempts.iter().map(|&a| f64::from(a)).sum::<f64>() / n as f64;
        let most = row.attempts.iter().max().copied().unwrap_or(0);
        let failed = match row.failed {
            0 => String::new(),
            f => format!(", {f} failed"),
        };
        let _ = writeln!(
            out,
            "| {} | {w}×{h} | {n} | {} | {} | mean {mean:.2}, most {most}{failed} |",
            kind_name(*kind),
            ms(row.times[n / 2]),
            ms(row.times[n - 1]),
        );
    }
    let lists = [
        ("Could not be made", failures),
        ("Fell back to a plain cave", fallbacks),
    ];
    for (what, list) in lists.iter().filter(|(_, list)| !list.is_empty()) {
        let _ = writeln!(out, "\n{what}:\n\n{}", list.join("\n"));
    }
    Ok(out)
}

/// One generation and how long it took.
fn timed(
    content: &Content,
    at: (&str, u64),
    id: &str,
    how: (Finder, Option<(i32, i32)>),
) -> (Result<(), mapgen::GenError>, Effort, Duration) {
    let start = Instant::now();
    let (made, effort) = make(content, at, id, how);
    let took = start.elapsed();
    (made.map(|_| ()), effort, took)
}

/// A generator kind's name as its dungeon file writes it; a local area has none.
fn kind_name(kind: Option<GeneratorKind>) -> String {
    match kind {
        Some(kind) => format!("{kind:?}").to_lowercase(),
        None => "local area".into(),
    }
}

/// A time in milliseconds.
fn ms(d: Duration) -> String {
    format!("{:.2} ms", d.as_secs_f64() * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `--time` prints one row per kind and size the swept levels were made by, each with its
    /// attempts; no time is asserted (a report, not a test: docs/dev/mapgen.md).
    #[test]
    fn the_time_table_has_a_row_per_kind_with_attempts() {
        let content = crate::load_content(None, &[]).expect("content");
        let args = SweepArgs {
            seeds: 1,
            branches: Some("depths".into()),
            endless_depth: 1,
            areas: 2,
            talents: None,
            time: true,
            area_size: None,
        };
        let table = time_table(&content, &args).expect("runs");
        let rows: Vec<&str> = (table.lines())
            .filter(|l| l.starts_with("| ") && !l.starts_with("| Kind"))
            .collect();
        let mut kinds = std::collections::BTreeSet::new();
        for (campaign, id) in levels(&content, &args).expect("levels") {
            let (made, effort, _) = timed(&content, (&campaign, 1), &id, (Finder::NONE, None));
            assert!(made.is_ok(), "{id}");
            assert!(effort.attempts >= 1, "{id}");
            kinds.insert((kind_name(effort.kind), effort.size));
        }
        assert_eq!(rows.len(), kinds.len(), "{table}");
        assert!(kinds.iter().any(|(k, _)| k == "local area"), "{table}");
        for (kind, (w, h)) in &kinds {
            let row = (rows.iter())
                .find(|r| r.starts_with(&format!("| {kind} | {w}×{h} | ")))
                .unwrap_or_else(|| panic!("no row for {kind} {w}×{h}:\n{table}"));
            assert!(row.contains("| mean ") && row.contains(", most "), "{row}");
        }
    }
}
