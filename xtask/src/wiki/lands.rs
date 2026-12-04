//! The lands of the overworld's local areas (`data/lands.toml`): per land, how often a spring
//! rises in its squares, and the chances of a pond and of ruins.

use super::util::{Term, anchored, per_mille, percent_of};
use ascmearc_core::content::{Content, Landscape};
use std::fmt::Write as _;

/// This topic's generated files: name and table (`super::generate`).
pub(super) const TABLES: &[(&str, super::Table)] = &[("overworld-lands.md", lands)];

/// The lands, in the order the overworld's terrain lists them, by their terrain's id and name.
const LANDS: [(Landscape, &str, &str); 6] = [
    (Landscape::Plains, "plains", "Plains"),
    (Landscape::Grassland, "grassland", "Grassland"),
    (Landscape::Forest, "forest", "Forest"),
    (Landscape::DenseForest, "dense_forest", "Dense forest"),
    (Landscape::Hills, "hills", "Hills"),
    (Landscape::Swamp, "swamp", "Swamp"),
];

/// A row per land: the chance a spring rises in one of its squares, of a pond, of ruins; then
/// the mountains, which have only springs.
pub(super) fn lands(content: &Content) -> String {
    let mut out = String::from(
        "| Land | A spring | A pond | Ruins |\n\
         |---|---:|---:|---:|\n",
    );
    for (landscape, id, name) in LANDS {
        let Some(land) = content.lands().get(landscape) else {
            continue;
        };
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} |",
            anchored(Term::Land, id, name),
            per_mille(land.springs),
            percent_of(land.pond, 100),
            percent_of(land.ruins, 100),
        );
    }
    let _ = writeln!(
        out,
        "| {} | {} | — | — |",
        anchored(Term::Land, "mountains", "Mountains and the volcano"),
        per_mille(content.lands().mountain_springs()),
    );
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
            "| <a id=\"land-hills\"></a>Hills | {} | {}% | {}% |",
            per_mille(hills.springs),
            hills.pond,
            hills.ruins
        );
        assert!(table.contains(&row), "{table}");
        assert!(table.contains("land-mountains"), "{table}");
    }
}
