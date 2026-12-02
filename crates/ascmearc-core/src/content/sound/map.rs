//! The event map (`data/sounds/map.toml`; docs/design/audio.md §5.1): which happening plays
//! which sound. A list of `[[on]]` rules, each a trigger (`event`), its selectors, and what it
//! plays. Every value is checked at load: a selector's against what the trigger can say, a
//! sound against the content's sounds, each number against its range here.
//!
//! The triggers are built one at a time (§10): the interface's (`ui`, PR 6b) first. A trigger
//! not yet built is refused by name, as any unknown field is.
//!
//! **The rule with the most selectors wins**; two rules of one trigger that have the same
//! selectors and could both answer one happening fail the load, both named. A happening no rule
//! matches is silent, and that is not an error.

use serde::{Deserialize, Deserializer};

/// What the interface does that a sound may answer (§5.2's `ui` trigger). The client raises
/// each at its choke points (the key router, the screen stack, the settings), never in a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiAct {
    /// A key that did nothing: the system beep (§5.2).
    Refused,
    /// A list's cursor moved.
    Move,
    /// A row chosen.
    Choose,
    /// A screen left.
    Back,
    /// A screen opened.
    Open,
    /// The message line's `--more--` answered.
    More,
    /// A volume row changed: its sound plays at the new level, on that row's own bus (§7).
    Volume,
}

impl UiAct {
    /// Every act, in the order the file's errors list them.
    pub const ALL: [UiAct; 7] = [
        UiAct::Refused,
        UiAct::Move,
        UiAct::Choose,
        UiAct::Back,
        UiAct::Open,
        UiAct::More,
        UiAct::Volume,
    ];

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        match self {
            UiAct::Refused => "refused",
            UiAct::Move => "move",
            UiAct::Choose => "choose",
            UiAct::Back => "back",
            UiAct::Open => "open",
            UiAct::More => "more",
            UiAct::Volume => "volume",
        }
    }

    fn named(name: &str) -> Option<UiAct> {
        UiAct::ALL.into_iter().find(|act| act.name() == name)
    }
}

/// A trigger with its selectors. A selector is the values any one of which matches; none
/// (an empty list) matches every happening of the trigger.
#[derive(Clone, Debug, PartialEq)]
pub enum On {
    /// The interface (`event = "ui"`).
    Ui { act: Vec<UiAct> },
}

impl On {
    /// How many selectors it gives: the more, the more particular, and the rule wins.
    fn selectors(&self) -> usize {
        match self {
            On::Ui { act } => usize::from(!act.is_empty()),
        }
    }

    /// Whether some happening could match both: the same trigger, and each selector either
    /// given by neither or sharing a value.
    fn overlaps(&self, other: &On) -> bool {
        let shared = |a: &[UiAct], b: &[UiAct]| match (a.is_empty(), b.is_empty()) {
            (true, true) => true,
            (false, false) => a.iter().any(|value| b.contains(value)),
            _ => false,
        };
        match (self, other) {
            (On::Ui { act: a }, On::Ui { act: b }) => shared(a, b),
        }
    }
}

/// One sound a rule plays.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The sound's id.
    pub sound: String,
    /// Seconds after the happening's moment.
    #[serde(default)]
    pub delay: f64,
    /// Seconds more for each cell between the player and the place (thunder after lightning);
    /// a happening with no place is no cells away.
    #[serde(default)]
    pub delay_per_cell: f64,
    /// dB.
    #[serde(default)]
    pub gain: f64,
}

/// A rule: a trigger with its selectors, and the sounds it plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub on: On,
    pub plays: Vec<Entry>,
}

/// The map's rules, in the file's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundMap {
    rules: Vec<Rule>,
}

/// The ranges of an entry's numbers, inclusive (§5.1).
mod range {
    pub(super) const DELAY: (f64, f64) = (0.0, 2.0);
    pub(super) const DELAY_PER_CELL: (f64, f64) = (0.0, 0.1);
    pub(super) const GAIN: (f64, f64) = (-24.0, 0.0);
}

/// A trigger's name in the file.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Event {
    Ui,
}

/// A selector as written: one value or a list of them.
fn one_or_many<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Form {
        One(String),
        Many(Vec<String>),
    }
    let form = Option::<Form>::deserialize(d)?;
    Ok(form.map(|form| match form {
        Form::One(one) => vec![one],
        Form::Many(many) => many,
    }))
}

/// A rule as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleForm {
    event: Event,
    #[serde(default, deserialize_with = "one_or_many")]
    act: Option<Vec<String>>,
    sound: Option<String>,
    play: Option<Vec<Entry>>,
}

/// The file as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFile {
    #[serde(default)]
    on: Vec<RuleForm>,
}

/// `value` of the field `name`, if it is in `(min, max)`. A NaN is in no range.
fn within(name: &str, value: f64, (min, max): (f64, f64)) -> Result<(), String> {
    if value >= min && value <= max {
        Ok(())
    } else {
        Err(format!("`{name}` is {value}: it goes from {min} to {max}"))
    }
}

impl RuleForm {
    /// The rule, if each value is one its trigger can say and each sound is `known`.
    fn check(self, known: &dyn Fn(&str) -> bool) -> Result<Rule, String> {
        let on = match self.event {
            Event::Ui => {
                if self.act.as_ref().is_some_and(Vec::is_empty) {
                    return Err("`act` is empty: leave it out to match every act".into());
                }
                let mut act = Vec::new();
                for name in self.act.unwrap_or_default().iter() {
                    let Some(value) = UiAct::named(name) else {
                        let names: Vec<&str> = UiAct::ALL.iter().map(|a| a.name()).collect();
                        return Err(format!("`act` `{name}` is not one of {}", names.join(", ")));
                    };
                    if act.contains(&value) {
                        return Err(format!("`act` names `{name}` twice"));
                    }
                    act.push(value);
                }
                On::Ui { act }
            }
        };
        let plays = match (self.sound, self.play) {
            (Some(sound), None) => vec![Entry {
                sound,
                delay: 0.0,
                delay_per_cell: 0.0,
                gain: 0.0,
            }],
            (None, Some(plays)) if !plays.is_empty() => plays,
            (None, Some(_)) => return Err("`play` is empty".into()),
            _ => return Err("a rule has `sound` or `play`, one of the two".into()),
        };
        for entry in &plays {
            if !known(&entry.sound) {
                return Err(format!("no sound is `{}`", entry.sound));
            }
            within("delay", entry.delay, range::DELAY)?;
            within(
                "delay_per_cell",
                entry.delay_per_cell,
                range::DELAY_PER_CELL,
            )?;
            within("gain", entry.gain, range::GAIN)?;
        }
        Ok(Rule { on, plays })
    }
}

impl SoundMap {
    /// The map of a file's text, if it reads, every value is one its trigger can say, every
    /// sound is `known`, and no two rules answer one happening alike.
    pub fn from_toml(text: &str, known: &dyn Fn(&str) -> bool) -> Result<SoundMap, String> {
        let file: MapFile = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut rules: Vec<Rule> = Vec::with_capacity(file.on.len());
        for (index, form) in file.on.into_iter().enumerate() {
            let rule = form
                .check(known)
                .map_err(|e| format!("rule {}: {e}", index + 1))?;
            if let Some(first) = rules.iter().position(|other| {
                other.on.selectors() == rule.on.selectors() && other.on.overlaps(&rule.on)
            }) {
                return Err(format!(
                    "rules {} and {} answer the same happening with as many selectors: one \
                     must be more particular",
                    first + 1,
                    index + 1
                ));
            }
            rules.push(rule);
        }
        Ok(SoundMap { rules })
    }

    /// Every rule, in the file's order.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// What the interface's `act` plays: the matching rule with the most selectors; nothing
    /// when none matches.
    pub fn ui(&self, act: UiAct) -> &[Entry] {
        let matching = self.rules.iter().filter(|rule| match &rule.on {
            On::Ui { act: acts } => acts.is_empty() || acts.contains(&act),
        });
        // `max_by_key` keeps the last of equals; the load allows no two equal that match.
        (matching.max_by_key(|rule| rule.on.selectors())).map_or(&[], |rule| &rule.plays)
    }
}
