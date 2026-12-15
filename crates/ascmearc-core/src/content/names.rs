//! Names for new characters (`assets/data/names.toml`): one list by race id. Character
//! creation's Name step offers one at random (`character::random_name`), and so does a run told
//! no name for a character that is not its scenario's own (`character::default_name`).
//!
//! Optional: without the file (or a race's list) there is no name to offer, and a character
//! without one is `character::NAMELESS`. Names are flavour: not in the content fingerprint.

use super::ContentError;
use crate::character::check_name;
use std::collections::BTreeMap;

/// Every race's names, by race id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    by_race: BTreeMap<String, Vec<String>>,
}

impl Names {
    /// Reads `text` (a list by race id); `is_race` tells known race ids.
    pub(super) fn parse(
        path: &str,
        text: &str,
        is_race: impl Fn(&str) -> bool,
    ) -> Result<Self, ContentError> {
        let err = |m: String| ContentError::new(path, m);
        let by_race: BTreeMap<String, Vec<String>> =
            toml::from_str(text).map_err(|e| err(e.to_string()))?;
        for (race, names) in &by_race {
            if !is_race(race) {
                return Err(err(format!("unknown race `{race}`")));
            }
            for name in names {
                match check_name(name) {
                    Ok(checked) if checked == name => {}
                    Ok(_) => return Err(err(format!("{race}: `{name}` has spaces around it"))),
                    Err(why) => return Err(err(format!("{race}: {why}"))),
                }
            }
        }
        Ok(Self { by_race })
    }

    /// The names offered to a character of `race`, in file order. Empty without any.
    pub fn offered(&self, race: &str) -> Vec<&str> {
        (self.by_race.get(race).into_iter().flatten())
            .map(String::as_str)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Names, ContentError> {
        Names::parse("data/names.toml", text, |id| ["dwarf", "elf"].contains(&id))
    }

    #[test]
    fn names_are_offered_by_race() {
        let names = parse("dwarf = [\"Borin\", \"Brakka\"]\n").expect("valid");
        assert_eq!(names.offered("dwarf"), ["Borin", "Brakka"]);
        assert!(names.offered("elf").is_empty());
        assert!(names.offered("gnome").is_empty());
    }

    #[test]
    fn bad_names_and_races_are_refused() {
        for (text, why) in [
            ("orc = [\"Grok\"]\n", "unknown race `orc`"),
            ("dwarf = [\"\"]\n", "cannot be empty"),
            ("dwarf = [\" Borin\"]\n", "spaces around it"),
            (
                "dwarf = [\"Brakka Stonefist Ironhand\"]\n",
                "longer than 20",
            ),
        ] {
            let err = parse(text).expect_err(text);
            assert!(err.message.contains(why), "{text}: {}", err.message);
        }
    }
}
