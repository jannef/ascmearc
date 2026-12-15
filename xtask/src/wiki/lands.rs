//! The lands of the overworld's local areas (`data/lands.toml`): per land, how often a spring
//! rises in its squares, and the chances of a pond and of ruins; how far it gives in at a border
//! with another land; open country's bands (the
//! plains and the grassland, `generator = { kind = "open", ... }`); the terraces' numbers (the
//! hills, `generator = { kind = "terraces", ... }`); what grows in a swamp; and what farmland's
//! fields are used for and fenced with (`generator = { kind = "fields", ... }`).

use super::util::{Term, anchored, per_mille, percent_of};
use ascmearc_core::content::{Content, LandKind, Landscape};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[
    ("overworld-lands.md", lands),
    ("overworld-borders.md", borders),
    ("overworld-open.md", open_country),
    ("overworld-terraces.md", terraces),
    ("overworld-swamp.md", swamp),
    ("overworld-farmland.md", farmland),
];

/// The lands, in the order the overworld's terrain lists them, by their terrain's id and name.
const LANDS: [(Landscape, &str, &str); 7] = [
    (Landscape::Plains, "plains", "Plains"),
    (Landscape::Grassland, "grassland", "Grassland"),
    (Landscape::Forest, "forest", "Forest"),
    (Landscape::DenseForest, "dense_forest", "Dense forest"),
    (Landscape::Hills, "hills", "Hills"),
    (Landscape::Swamp, "swamp", "Swamp"),
    (Landscape::Farmland, "farmland", "Farmland"),
];

/// A row per land: its cells' height (elevation, water 0), the chance a spring rises in one of
/// its squares, of a pond, of ruins; then the mountains, which have only a height and springs.
pub(super) fn lands(content: &Content) -> String {
    let mut out = String::from(
        "| Land | Height | A spring | A pond | Ruins |\n\
         |---|---|---:|---:|---:|\n",
    );
    for (landscape, id, name) in LANDS {
        let Some(land) = content.lands().get(landscape) else {
            continue;
        };
        let _ = writeln!(
            out,
            "| {} | {} to {} | {} | {} | {} |",
            anchored(Term::Land, id, name),
            land.elevation.0,
            land.elevation.1,
            per_mille(land.springs),
            percent_of(land.pond, 100),
            percent_of(land.ruins, 100),
        );
    }
    let mountains = content.lands().mountains();
    let _ = writeln!(
        out,
        "| {} | {} at the foot, {} more each cell further in | {} | — | — |",
        anchored(Term::Land, "mountains", "Mountains and the volcano"),
        mountains.elevation,
        mountains.rise,
        per_mille(mountains.springs),
    );
    out
}

/// A row per land: how far it gives in to another land where their areas meet, in cells across
/// (`give`); then the mountains, whose rock is never entered.
pub(super) fn borders(content: &Content) -> String {
    let mut out = String::from("| Land | Gives, cells across |\n|---|---:|\n");
    for (landscape, _, name) in LANDS {
        if let Some(land) = content.lands().get(landscape) {
            let _ = writeln!(out, "| {name} | {} |", land.give);
        }
    }
    let mountains = content.lands().mountains();
    let _ = writeln!(out, "| Mountains and the volcano | {} |", mountains.give);
    out
}

/// A row per land grown as open country: the heights (0 to 1000) below which its hollows hold
/// still water and green grass, above which its crests begin, and how often a crest cell has a
/// boulder.
pub(super) fn open_country(content: &Content) -> String {
    let mut out = String::from(
        "| Land | Still water below | Hollows below | Crests above | A boulder on a crest |\n\
         |---|---:|---:|---:|---:|\n",
    );
    for (landscape, _, name) in LANDS {
        let Some(LandKind::Open(open)) = content.lands().get(landscape).map(|l| l.kind) else {
            continue;
        };
        let boulders = per_mille(open.boulders.max(0) as u32);
        let _ = writeln!(
            out,
            "| {name} | {} | {} | {} | {boulders} |",
            open.water, open.hollow, open.crest,
        );
    }
    out
}

/// A row per land grown as terraces: the heights (0 to 1000) where its upper shelves begin, and
/// how often a cell of scree has a boulder, of a shelf's back a pine, of the top shelf a standing
/// stone.
pub(super) fn terraces(content: &Content) -> String {
    let mut out = String::from(
        "| Land | Shelves begin at | A boulder in the scree | A pine on a shelf's back | \
         A standing stone on the top shelf |\n\
         |---|---|---:|---:|---:|\n",
    );
    for (landscape, _, name) in LANDS {
        let Some(LandKind::Terraces(t)) = content.lands().get(landscape).map(|l| l.kind) else {
            continue;
        };
        let [a, b, c] = t.shelves;
        let rate = |n: i32| per_mille(n.max(0) as u32);
        let _ = writeln!(
            out,
            "| {name} | {a}, {b}, {c} | {} | {} | {} |",
            rate(t.scree),
            rate(t.pines),
            rate(t.stones),
        );
    }
    out
}

/// How often reeds, trees, and dead trees grow in a swamp (a fen, `mapgen/local/fen.rs`).
pub(super) fn swamp(content: &Content) -> String {
    let mut out = String::from("| What grows | Where | How often |\n|---|---|---:|\n");
    let Some(LandKind::Fen(fen)) = content.lands().get(Landscape::Swamp).map(|l| l.kind) else {
        return out;
    };
    for (what, place, n) in [
        ("Reeds", "On the marsh just above the water", fen.reeds),
        ("A tree", "On a hummock where the woods reach", fen.trees),
        ("A dead tree", "On a hummock", fen.dead_trees),
    ] {
        let _ = writeln!(out, "| {what} | {place} | {} |", per_mille(n));
    }
    out
}

/// What a field of farmland is used for and what stands round it, each with its chance
/// (`mapgen/local/farm.rs`).
pub(super) fn farmland(content: &Content) -> String {
    let mut out = String::from("| A field | How often |\n|---|---:|\n");
    let Some(LandKind::Fields(f)) = content.lands().get(Landscape::Farmland).map(|l| l.kind) else {
        return out;
    };
    let u = f.uses;
    let uses = [
        (
            "Ploughland, stubble, and barley, in strips",
            u.plough + u.stubble + u.crop,
        ),
        ("Pasture: grass", u.pasture),
        ("Fallow: tall grass and flowers", u.fallow),
        ("An orchard: trees in rows", u.orchard),
    ];
    let all: u32 = uses.iter().map(|(_, n)| n).sum();
    for (what, n) in uses {
        let _ = writeln!(out, "| {what} | {} |", percent_of(n, all));
    }
    let arable = u.plough + u.stubble + u.crop;
    for (what, n) in [
        ("A strip of those: ploughland", u.plough),
        ("A strip of those: stubble", u.stubble),
        ("A strip of those: barley", u.crop),
    ] {
        let _ = writeln!(out, "| {what} | {} |", percent_of(n, arable));
    }
    let b = f.bounds;
    let bounds = [
        ("Fenced", b.fence),
        ("Walled with drystone", b.wall),
        ("Hedged", b.hedge),
    ];
    let all: u32 = bounds.iter().map(|(_, n)| n).sum();
    for (what, n) in bounds {
        let _ = writeln!(out, "| {what} | {} |", percent_of(n, all));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_a_row_with_its_numbers() {
        let content = ascmearc_assets::content().expect("content");
        let table = lands(&content);
        assert_eq!(table.lines().count(), 2 + LANDS.len() + 1, "{table}");
        let hills = content.lands().get(Landscape::Hills).expect("hills");
        let row = format!(
            "| <a id=\"land-hills\"></a>Hills | {} to {} | {} | {}% | {}% |",
            hills.elevation.0,
            hills.elevation.1,
            per_mille(hills.springs),
            hills.pond,
            hills.ruins
        );
        assert!(table.contains(&row), "{table}");
        assert!(table.contains("land-mountains"), "{table}");
    }
}
