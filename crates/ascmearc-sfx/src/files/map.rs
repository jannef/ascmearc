//! The event map (`data/sounds/map.toml`; docs/design/audio.md §5.1): which happening plays
//! which sound. A list of `[[on]]` rules, each a trigger (`event`), its selectors, and what it
//! plays. Every value is checked: a selector's against what the trigger can say (a fixed word, or
//! a name of the simulation's), a sound against the sounds, each number against its range here.
//!
//! Read in two steps: [`SoundMap::from_toml`] with the sounds (the file's shape, the fixed
//! words, the sounds, the numbers), and [`SoundMap::resolve`] once the content is loaded
//! (terrain, creature tags, damage types, effects, traps, statuses, message ids, and what is
//! heard and how loud), by whoever knows it: the client (`audio/files.rs`). The
//! triggers were built one at a time (§10): `ui`, the seen ones, and `heard`:
//! a sound the player hears from a source they do not see, by its kind and its volume.
//!
//! **The rule with the most selectors wins**; two rules of one trigger with as many selectors
//! that could both answer one happening fail the load, both named. A happening no rule matches
//! is silent, and that is not an error.

use serde::Deserialize;
use std::collections::BTreeMap;

/// What the interface does that a sound may answer (§5.2's `ui` trigger). The client raises
/// each at its choke points (the key router, the screen stack, the settings), never in a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UiAct {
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
    pub const ALL: [UiAct; 6] = [
        UiAct::Move,
        UiAct::Choose,
        UiAct::Back,
        UiAct::Open,
        UiAct::More,
        UiAct::Volume,
    ];

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        UI_ACTS[self as usize]
    }
}

/// The `ui` acts' names, in [`UiAct`]'s order.
const UI_ACTS: &[&str] = &["move", "choose", "back", "open", "more", "volume"];

/// A trigger (§5.2): a kind of happening the player perceives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    /// The interface: a list's cursor, a screen, a volume.
    Ui,
    /// An actor seen to step (`Event::ActorMoved`).
    Step,
    /// A door opened, closed, kicked, or broken.
    Door,
    /// A chest or a wall broken.
    Break,
    /// An attack seen (`Event::Attacked`).
    Attack,
    /// A missile loosed (`Event::Missile`).
    Launch,
    /// A death seen (`Event::Died`).
    Death,
    /// A spell's effect seen, at each of its phases (`Event::Spell`).
    Spell,
    /// A trap sprung (`Event::TrapSprung`).
    Trap,
    /// A status of the player's own began or ended (`Event::Status`).
    Status,
    /// The player went to another level (`Event::LevelChanged`).
    Level,
    /// Someone fell through the ice (`Event::FellThroughIce`).
    Fall,
    /// A line new in the message log, by its message id.
    Message,
    /// A sound heard from a source the player does not see (`PerceptionView::sounds`).
    Heard,
}

impl Trigger {
    /// Every trigger, in the order of §5.2.
    pub const ALL: &[Trigger] = &[
        Trigger::Ui,
        Trigger::Step,
        Trigger::Door,
        Trigger::Break,
        Trigger::Attack,
        Trigger::Launch,
        Trigger::Death,
        Trigger::Spell,
        Trigger::Trap,
        Trigger::Status,
        Trigger::Level,
        Trigger::Fall,
        Trigger::Message,
        Trigger::Heard,
    ];

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        match self {
            Trigger::Ui => "ui",
            Trigger::Step => "step",
            Trigger::Door => "door",
            Trigger::Break => "break",
            Trigger::Attack => "attack",
            Trigger::Launch => "launch",
            Trigger::Death => "death",
            Trigger::Spell => "spell",
            Trigger::Trap => "trap",
            Trigger::Status => "status",
            Trigger::Level => "level",
            Trigger::Fall => "fall",
            Trigger::Message => "message",
            Trigger::Heard => "heard",
        }
    }

    /// The selectors a rule of it may give.
    pub fn keys(self) -> &'static [Key] {
        match self {
            Trigger::Ui => &[Key::UiAct],
            Trigger::Step => &[Key::Who, Key::Terrain, Key::Creature],
            Trigger::Door => &[Key::DoorAct, Key::Terrain],
            Trigger::Break => &[Key::What],
            Trigger::Attack => &[
                Key::Kind,
                Key::Strike,
                Key::Damage,
                Key::Target,
                Key::Creature,
            ],
            Trigger::Launch | Trigger::Level | Trigger::Fall => &[],
            Trigger::Death => &[Key::Who, Key::Creature],
            Trigger::Spell => &[Key::Effect, Key::Shape, Key::Phase],
            Trigger::Trap => &[Key::Trap],
            Trigger::Status => &[Key::Status, Key::Began],
            Trigger::Message => &[Key::Id],
            Trigger::Heard => &[Key::Heard, Key::Volume],
        }
    }
}

/// A selector: what a happening of a trigger says of itself. Its values are a fixed list of
/// words ([`Key::words`]) or names of the simulation's, both held as numbers: a word's place in
/// its list, a name's number by [`SoundMap::resolve`] (a creature tag is the creature types that
/// carry it; a message id is its place in the map's own list, [`SoundMap::message`]). A
/// happening's `creature` is not a type but the map's creature tags the actor shows, a bit each
/// by its place in [`SoundMap::tags`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    /// `ui`'s `act`: a [`UiAct`].
    UiAct,
    /// `door`'s `act`: `open`, `close`, `kick`, `break`.
    DoorAct,
    /// Whose step or death: `player`, `other`.
    Who,
    /// The cell stepped onto, or the door's: a terrain id.
    Terrain,
    /// The mover's, the attacker's, or the dead one's type, as the player sees it: a creature
    /// tag. A happening says the tags it shows ([`SoundMap::tags`]).
    Creature,
    /// What broke: `chest`, `wall`.
    What,
    /// An attack's kind: `melee`, `ranged`, `thrown`, `spell`.
    Kind,
    /// What came of an attack: `hit`, `critical`, `missed`, `soaked`, `resisted`.
    Strike,
    /// The kind of damage an attack did: a damage type's id.
    Damage,
    /// Whom an attack was at: `player`, `other`.
    Target,
    /// A spell's effect: an id of `data/effects.toml`.
    Effect,
    /// A spell's shape: `burst`, `bolt`.
    Shape,
    /// A spell's phase: `cast`, `impact`, `linger`.
    Phase,
    /// The trap sprung: a trap's id.
    Trap,
    /// The status: a status's id.
    Status,
    /// Whether the status began (`true`) or ended (`false`).
    Began,
    /// A message's id (`items.pick_up`).
    Id,
    /// `heard`'s `kind`: what a heard sound sounds like, a `SoundKind`'s name (`footsteps`).
    Heard,
    /// How loud a heard sound is: `faint`, `clear`, `loud`.
    Volume,
}

/// How many keys there are: a happening's facts are an array of them.
const KEYS: usize = Key::Volume as usize + 1;

impl Key {
    /// Its name in the file.
    pub fn name(self) -> &'static str {
        match self {
            Key::UiAct | Key::DoorAct => "act",
            Key::Who => "who",
            Key::Terrain => "terrain",
            Key::Creature => "creature",
            Key::What => "what",
            Key::Kind | Key::Heard => "kind",
            Key::Strike => "strike",
            Key::Damage => "damage",
            Key::Target => "target",
            Key::Effect => "effect",
            Key::Shape => "shape",
            Key::Phase => "phase",
            Key::Trap => "trap",
            Key::Status => "status",
            Key::Began => "began",
            Key::Id => "id",
            Key::Volume => "volume",
        }
    }

    /// Its fixed words, if its values are words rather than names of the simulation's.
    pub fn words(self) -> Option<&'static [&'static str]> {
        Some(match self {
            Key::UiAct => UI_ACTS,
            Key::DoorAct => &["open", "close", "kick", "break"],
            Key::Who | Key::Target => &["player", "other"],
            Key::What => &["chest", "wall"],
            Key::Kind => &["melee", "ranged", "thrown", "spell"],
            Key::Strike => &["hit", "critical", "missed", "soaked", "resisted"],
            Key::Shape => &["burst", "bolt"],
            Key::Phase => &["cast", "impact", "linger"],
            Key::Began => &["false", "true"],
            Key::Terrain
            | Key::Creature
            | Key::Damage
            | Key::Effect
            | Key::Trap
            | Key::Status
            | Key::Id
            | Key::Heard
            | Key::Volume => return None,
        })
    }

    /// The value of its word `word`. A word not its own is a mistake of the code that says it,
    /// never of the file's: it panics.
    fn word(self, word: &str) -> u32 {
        let words = self.words().unwrap_or(&[]);
        let place = words.iter().position(|w| *w == word);
        place.unwrap_or_else(|| panic!("`{word}` is no word of `{}`", self.name())) as u32
    }
}

/// A happening as the client perceived it: its trigger and what it says of itself, each fact
/// a value of its key (a word's place, an id's index). A fact not said matches no selector of
/// its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Happening {
    pub trigger: Trigger,
    facts: [Option<u32>; KEYS],
}

impl Happening {
    /// A happening of `trigger` that says nothing yet.
    pub fn new(trigger: Trigger) -> Happening {
        Happening {
            trigger,
            facts: [None; KEYS],
        }
    }

    /// It says the word `word` of `key` (`Key::Strike`, `"critical"`).
    pub fn word(mut self, key: Key, word: &str) -> Happening {
        self.facts[key as usize] = Some(key.word(word));
        self
    }

    /// It says the id `index` of `key` (a terrain's, a creature type's, a status's, ...), if it
    /// knows one.
    pub fn id(mut self, key: Key, index: Option<u32>) -> Happening {
        self.facts[key as usize] = index;
        self
    }

    /// What it says of `key`.
    pub fn fact(&self, key: Key) -> Option<u32> {
        self.facts[key as usize]
    }
}

/// A rule's selector: a key and the values any one of which matches.
#[derive(Clone, Debug, PartialEq)]
pub struct Selector {
    pub key: Key,
    /// The values as written.
    pub names: Vec<String>,
    /// The values as numbers ([`Key`]); empty until resolved, for a key of the simulation's names.
    values: Vec<u32>,
    /// A `creature` selector's tags as bits of the map's list ([`SoundMap::tags`]): what it
    /// matches by. Its `values`, the types that carry them, tell only the clashes.
    tags: u32,
}

impl Selector {
    fn matches(&self, happening: &Happening) -> bool {
        (happening.fact(self.key)).is_some_and(|value| match self.key {
            Key::Creature => value & self.tags != 0,
            _ => self.values.contains(&value),
        })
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
    pub trigger: Trigger,
    pub selectors: Vec<Selector>,
    pub plays: Vec<Entry>,
}

impl Rule {
    /// Whether it answers `happening`: its trigger, and every selector matched.
    pub fn matches(&self, happening: &Happening) -> bool {
        self.trigger == happening.trigger && self.selectors.iter().all(|s| s.matches(happening))
    }

    /// Whether every selector has its values: a key of the simulation's names waits for
    /// [`SoundMap::resolve`].
    fn resolved(&self) -> bool {
        self.selectors.iter().all(|s| !s.values.is_empty())
    }

    /// Whether some happening could match both: the same trigger, and each key both give
    /// sharing a value (one given by one only is taken to be met).
    fn overlaps(&self, other: &Rule) -> bool {
        self.trigger == other.trigger
            && self.selectors.iter().all(|mine| {
                (other.selectors.iter().find(|theirs| theirs.key == mine.key))
                    .is_none_or(|theirs| mine.values.iter().any(|v| theirs.values.contains(v)))
            })
    }
}

/// The map's rules, in the file's order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundMap {
    rules: Vec<Rule>,
    /// The message ids the rules name, sorted: a message's value is its place here.
    messages: Vec<String>,
    /// The creature tags the rules name, sorted: a tag's bit in a happening's `creature` is its
    /// place here (at most 32).
    tags: Vec<String>,
}

/// The ranges of an entry's numbers, inclusive (§5.1).
mod range {
    pub(super) const DELAY: (f64, f64) = (0.0, 2.0);
    pub(super) const DELAY_PER_CELL: (f64, f64) = (0.0, 0.1);
    pub(super) const GAIN: (f64, f64) = (-24.0, 0.0);
}

/// A selector's values as written: a word, a boolean (`began`), or a list of words.
#[derive(Deserialize)]
#[serde(untagged)]
enum Words {
    Text(String),
    Flag(bool),
    List(Vec<String>),
}

impl Words {
    fn list(self) -> Vec<String> {
        match self {
            Words::Text(text) => vec![text],
            Words::Flag(flag) => vec![flag.to_string()],
            Words::List(list) => list,
        }
    }
}

/// A rule as written: the trigger, the sounds, and the rest are its selectors.
#[derive(Deserialize)]
struct RuleForm {
    event: Trigger,
    sound: Option<String>,
    play: Option<Vec<Entry>>,
    #[serde(flatten)]
    selectors: BTreeMap<String, Words>,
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
    /// The rule, if each selector is one its trigger has, each word one its key can say, and
    /// each sound is `known`. A key of the simulation's names keeps its names for
    /// [`SoundMap::resolve`].
    fn check(self, known: &dyn Fn(&str) -> bool) -> Result<Rule, String> {
        let trigger = self.event;
        let mut selectors = Vec::new();
        for (name, written) in self.selectors {
            let keys = trigger.keys();
            let Some(&key) = keys.iter().find(|key| key.name() == name) else {
                let names: Vec<&str> = keys.iter().map(|k| k.name()).collect();
                let has = if names.is_empty() {
                    "none".to_string()
                } else {
                    names.join(", ")
                };
                return Err(format!(
                    "`{name}` is no selector of `{}`: its selectors are {has}",
                    trigger.name()
                ));
            };
            let names: Vec<String> = written.list();
            if names.is_empty() {
                return Err(format!(
                    "`{name}` is empty: leave it out to match every one"
                ));
            }
            for (i, value) in names.iter().enumerate() {
                if names[..i].contains(value) {
                    return Err(format!("`{name}` names `{value}` twice"));
                }
            }
            let mut values = Vec::new();
            if let Some(words) = key.words() {
                for value in &names {
                    let Some(place) = words.iter().position(|w| w == value) else {
                        return Err(format!(
                            "`{name}` `{value}` is not one of {}",
                            words.join(", ")
                        ));
                    };
                    values.push(place as u32);
                }
            }
            selectors.push(Selector {
                key,
                names,
                values,
                tags: 0,
            });
        }
        selectors.sort_by_key(|s| s.key);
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
        Ok(Rule {
            trigger,
            selectors,
            plays,
        })
    }
}

impl SoundMap {
    /// The map of a file's text, if it reads, every selector and word is one its trigger has,
    /// every sound is `known`, and no two rules whose values are all known yet answer one
    /// happening alike. The simulation's names wait for [`SoundMap::resolve`].
    pub fn from_toml(text: &str, known: &dyn Fn(&str) -> bool) -> Result<SoundMap, String> {
        let file: MapFile = toml::from_str(text).map_err(|e| e.to_string())?;
        let mut rules: Vec<Rule> = Vec::with_capacity(file.on.len());
        for (index, form) in file.on.into_iter().enumerate() {
            let rule = form
                .check(known)
                .map_err(|e| format!("rule {}: {e}", index + 1))?;
            rules.push(rule);
        }
        let mut messages: Vec<String> = (rules.iter())
            .flat_map(|rule| &rule.selectors)
            .filter(|s| s.key == Key::Id)
            .flat_map(|s| s.names.iter().cloned())
            .collect();
        messages.sort();
        messages.dedup();
        let mut tags: Vec<String> = (rules.iter())
            .flat_map(|rule| &rule.selectors)
            .filter(|s| s.key == Key::Creature)
            .flat_map(|s| s.names.iter().cloned())
            .collect();
        tags.sort();
        tags.dedup();
        if tags.len() > u32::BITS as usize {
            return Err(format!(
                "the rules name {} creature tags: at most {}",
                tags.len(),
                u32::BITS
            ));
        }
        for selector in (rules.iter_mut()).flat_map(|rule| &mut rule.selectors) {
            if selector.key == Key::Creature {
                for name in &selector.names {
                    let place = tags.binary_search(name).unwrap_or_default();
                    selector.tags |= 1 << place;
                }
            }
        }
        let map = SoundMap {
            rules,
            messages,
            tags,
        };
        map.check_clashes()?;
        Ok(map)
    }

    /// Gives each selector of the simulation's names its values, once the content is loaded:
    /// `ids` says the numbers of a key's name (of a message id only that it is one), or why it
    /// has none. Then no two rules may answer one happening alike.
    pub fn resolve(
        &mut self,
        ids: impl Fn(Key, &str) -> Result<Vec<u32>, String>,
    ) -> Result<(), String> {
        for (index, rule) in self.rules.iter_mut().enumerate() {
            for selector in &mut rule.selectors {
                let key = selector.key;
                if key.words().is_some() {
                    continue;
                }
                selector.values.clear();
                for name in &selector.names {
                    let mut found = ids(key, name)
                        .map_err(|e| format!("rule {}: `{}`: {e}", index + 1, key.name()))?;
                    if key == Key::Id {
                        found = (self.messages.binary_search(name).into_iter())
                            .map(|i| i as u32)
                            .collect();
                    }
                    found.retain(|value| !selector.values.contains(value));
                    selector.values.extend(found);
                }
            }
        }
        self.check_clashes()
    }

    /// No two rules of one trigger with as many selectors that could answer one happening
    /// (only those whose values are all known).
    fn check_clashes(&self) -> Result<(), String> {
        for (index, rule) in self.rules.iter().enumerate() {
            if !rule.resolved() {
                continue;
            }
            if let Some(first) = self.rules[..index].iter().position(|other| {
                other.resolved()
                    && other.selectors.len() == rule.selectors.len()
                    && other.overlaps(rule)
            }) {
                return Err(format!(
                    "rules {} and {} answer the same happening with as many selectors: one \
                     must be more particular",
                    first + 1,
                    index + 1
                ));
            }
        }
        Ok(())
    }

    /// Every rule, in the file's order.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// What `happening` plays: the matching rule with the most selectors; nothing when none
    /// matches.
    pub fn plays(&self, happening: &Happening) -> &[Entry] {
        let matching = self.rules.iter().filter(|rule| rule.matches(happening));
        // `max_by_key` keeps the last of equals; the load allows no two equal that match.
        (matching.max_by_key(|rule| rule.selectors.len())).map_or(&[], |rule| &rule.plays)
    }

    /// What the interface's `act` plays.
    pub fn ui(&self, act: UiAct) -> &[Entry] {
        self.plays(&Happening::new(Trigger::Ui).word(Key::UiAct, act.name()))
    }

    /// The value of the message id `id` for a happening's [`Key::Id`]: `None` when no rule
    /// names it, so that no rule can answer it.
    pub fn message(&self, id: &str) -> Option<u32> {
        (self.messages.binary_search_by(|m| m.as_str().cmp(id)).ok()).map(|i| i as u32)
    }

    /// The creature tags the rules name: a happening's [`Key::Creature`] is those its actor
    /// shows, each the bit of its place here.
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    /// The sounds the `heard` rules play, each once, in the order the rules name them: the
    /// sounds that have muffled renderings (docs/design/audio.md §5.4).
    pub fn heard_sounds(&self) -> Vec<&str> {
        let mut sounds: Vec<&str> = Vec::new();
        let heard = self.rules.iter().filter(|r| r.trigger == Trigger::Heard);
        for entry in heard.flat_map(|rule| &rule.plays) {
            if !sounds.contains(&entry.sound.as_str()) {
                sounds.push(&entry.sound);
            }
        }
        sounds
    }

    /// Whether any rule answers `trigger`: the client reads nothing for a trigger no rule
    /// names.
    pub fn answers(&self, trigger: Trigger) -> bool {
        self.rules.iter().any(|rule| rule.trigger == trigger)
    }
}
