//! What `data/looks/spell_glow.toml` says, read as it is written: its loader is the client's, which
//! xtask builds without.

use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::School;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct SpellGlow {
    school: Vec<SchoolRow>,
    status: Vec<StatusRow>,
}

#[derive(Deserialize)]
struct SchoolRow {
    id: School,
    color: Rgb,
}

#[derive(Deserialize)]
struct StatusRow {
    status: String,
    school: School,
}

impl SpellGlow {
    /// The built-in file's.
    pub fn built_in() -> Self {
        let text = include_str!("../../assets/data/looks/spell_glow.toml");
        toml::from_str(text).expect("the client's loader reads more of it")
    }

    /// The school the status `id` glows in, and its colour, if it glows.
    pub fn of(&self, id: &str) -> Option<(School, Rgb)> {
        let school = self.status.iter().find(|r| r.status == id)?.school;
        let row = self.school.iter().find(|r| r.id == school)?;
        Some((school, row.color))
    }
}
