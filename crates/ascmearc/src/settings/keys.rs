//! Rebindable commands and their text form in the settings file.
//!
//! A key is written as the character it produces (`"k"`, `">"`) or as a physical key name
//! (`"ArrowUp"`, `"Numpad8"`, `"Enter"`, `"F5"`), a play command's perhaps after modifiers
//! (`"Ctrl+r"`, `"Alt+ArrowUp"`, `"Super+s"`; `settings::mods`). Commands have stable ids (`"move_n"`,
//! `"wait"`, `"back"`), unique across contexts.
//!
//! No lockout: Esc cannot be bound (it always backs out, cancels, and opens the pause
//! menu), and the keys that reach the controls screen and its Reset all keys (the menu keys,
//! Enter among them) are fixed (`settings::fixed`).

use crate::frontend::{KeyCode, KeyInput};
use crate::input::{Bindings, Context, KeyBinding, KeyCommand};
use crate::settings::fixed;
use crate::settings::mods::{self, Mods, Platform};
use crate::ui::text::{UiText, settings as T, ui};
use ascmearc_simulation::Dir;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// A command the player may rebind.
struct KeyRow {
    command: KeyCommand,
    context: Context,
    /// Its name; its id in the settings file is the same one's, after [`TEXT_PREFIX`].
    text: UiText,
    /// Its default keys as the settings file spells them, primary first.
    keys: &'static [&'static str],
    /// Whether it uses one ability ([`ABILITY_KEYS`]).
    ability: bool,
}

/// What the text ids of the commands' names begin with.
const TEXT_PREFIX: &str = "ui.settings.command_";

const fn at(
    context: Context,
    command: KeyCommand,
    text: UiText,
    keys: &'static [&'static str],
) -> KeyRow {
    KeyRow {
        command,
        context,
        text,
        keys,
        ability: false,
    }
}

const fn play(command: KeyCommand, text: UiText, keys: &'static [&'static str]) -> KeyRow {
    at(Context::Play, command, text, keys)
}

const fn ability(command: KeyCommand, text: UiText) -> KeyRow {
    KeyRow {
        ability: true,
        ..play(command, text, &[])
    }
}

/// Every command the player may rebind, in the order the controls screen lists them within each
/// context (it groups them by context). `Cancel` (Esc) is fixed so a rebinding can always be
/// cancelled and every screen backed out of; so are the keys of menus, text fields, the dialog,
/// the info pages, the rest prompt, and aiming, but for their back-style commands
/// (`settings::fixed`).
///
/// The default keys are ADOM's where ADOM has the command (ADOM's manual, "Miscellaneous
/// commands"), else a key ADOM does not use.
static ROWS: &[KeyRow] = &{
    use Dir::*;
    use KeyCommand::*;
    [
        // Movement is ADOM's: the numpad and the arrows (its letters are other commands: `k` kick,
        // `l` look, `u` use a tool), and for the diagonals the numpad's with Num Lock off, as a
        // plain terminal sends them (NetHack's).
        play(Move(N), T::COMMAND_MOVE_N, &["Numpad8", "ArrowUp"]),
        play(Move(NE), T::COMMAND_MOVE_NE, &["Numpad9", "PageUp"]),
        play(Move(E), T::COMMAND_MOVE_E, &["Numpad6", "ArrowRight"]),
        play(Move(SE), T::COMMAND_MOVE_SE, &["Numpad3", "PageDown"]),
        play(Move(S), T::COMMAND_MOVE_S, &["Numpad2", "ArrowDown"]),
        play(Move(SW), T::COMMAND_MOVE_SW, &["Numpad1", "End"]),
        play(Move(W), T::COMMAND_MOVE_W, &["Numpad4", "ArrowLeft"]),
        play(Move(NW), T::COMMAND_MOVE_NW, &["Numpad7", "Home"]),
        // Alt with each movement key, not Ctrl: macOS keeps Ctrl+arrows for Spaces. Every default
        // modifier is Alt, on every platform.
        play(Run(N), T::COMMAND_RUN_N, &["Alt+Numpad8", "Alt+ArrowUp"]),
        play(Run(NE), T::COMMAND_RUN_NE, &["Alt+Numpad9", "Alt+PageUp"]),
        play(Run(E), T::COMMAND_RUN_E, &["Alt+Numpad6", "Alt+ArrowRight"]),
        play(Run(SE), T::COMMAND_RUN_SE, &["Alt+Numpad3", "Alt+PageDown"]),
        play(Run(S), T::COMMAND_RUN_S, &["Alt+Numpad2", "Alt+ArrowDown"]),
        play(Run(SW), T::COMMAND_RUN_SW, &["Alt+Numpad1", "Alt+End"]),
        play(Run(W), T::COMMAND_RUN_W, &["Alt+Numpad4", "Alt+ArrowLeft"]),
        play(Run(NW), T::COMMAND_RUN_NW, &["Alt+Numpad7", "Alt+Home"]),
        // ADOM's run prefix; the numpad's decimal key whatever it types.
        play(RunPrefix, T::COMMAND_RUN_PREFIX, &[".", "NumpadDecimal"]),
        play(Explore, T::COMMAND_EXPLORE, &["x"]),
        play(Wait, T::COMMAND_WAIT, &["Numpad5", "s"]),
        play(SearchLong, T::COMMAND_SEARCH_LONG, &["Alt+Numpad5", "S"]),
        play(Open, T::COMMAND_OPEN, &["o"]),
        play(Close, T::COMMAND_CLOSE, &["c"]),
        play(Kick, T::COMMAND_KICK, &["k"]),
        play(Descend, T::COMMAND_DESCEND, &[">"]),
        play(Ascend, T::COMMAND_ASCEND, &["<"]),
        play(PickUp, T::COMMAND_PICK_UP, &[",", ";"]),
        play(Drop, T::COMMAND_DROP, &["d"]),
        play(Inventory, T::COMMAND_INVENTORY, &["I"]),
        play(Equipment, T::COMMAND_EQUIPMENT, &["i"]),
        play(Character, T::COMMAND_CHARACTER, &["@"]),
        play(Skills, T::COMMAND_SKILLS, &["A"]),
        play(WeaponSkills, T::COMMAND_WEAPON_SKILLS, &["W"]),
        play(Quests, T::COMMAND_QUESTS, &["q"]),
        play(Talents, T::COMMAND_TALENTS, &["G"]),
        play(Messages, T::COMMAND_MESSAGES, &["v"]),
        play(Rest, T::COMMAND_REST, &["b"]),
        at(
            Context::More,
            MoreNext,
            T::COMMAND_MORE_NEXT,
            &["Space", "Enter", "NumpadEnter"],
        ),
        at(Context::More, MoreSkip, T::COMMAND_MORE_SKIP, &[]),
        play(Eat, T::COMMAND_EAT, &["e"]),
        play(Read, T::COMMAND_READ, &["r"]),
        play(Look, T::COMMAND_LOOK, &["l"]),
        play(Missile, T::COMMAND_MISSILE, &["t"]),
        play(Throw, T::COMMAND_THROW, &["T"]),
        play(MoreAggressive, T::COMMAND_MORE_AGGRESSIVE, &["+"]),
        play(MoreDefensive, T::COMMAND_MORE_DEFENSIVE, &["-"]),
        play(Stances, T::COMMAND_STANCES, &["="]),
        play(Abilities, T::COMMAND_ABILITIES, &["a"]),
        play(RepeatAbility, T::COMMAND_REPEAT_ABILITY, &["X"]),
        ability(ThrowVoice, T::COMMAND_THROW_VOICE),
        ability(Disarm, T::COMMAND_DISARM),
        ability(PickLock, T::COMMAND_PICK_LOCK),
        ability(Steal, T::COMMAND_STEAL),
        ability(Roundhouse, T::COMMAND_ROUNDHOUSE),
        play(Pay, T::COMMAND_PAY, &["p"]),
        at(Context::Aim, PrevTarget, T::COMMAND_PREV_TARGET, &[]),
        play(UseTool, T::COMMAND_USE_TOOL, &["u"]),
        play(Chat, T::COMMAND_CHAT, &["C"]),
        play(Help, T::COMMAND_HELP, &["?"]),
        play(Quit, T::COMMAND_QUIT, &[]),
        at(Context::Menu, Back, T::COMMAND_BACK, &[]),
        at(Context::Text, TextBack, T::COMMAND_TEXT_BACK, &[]),
        at(Context::Pages, PrevPage, T::COMMAND_PREV_PAGE, &[]),
    ]
};

/// The commands whose row `is` so, in the table's order.
fn commands(is: fn(&KeyRow) -> bool) -> Vec<KeyCommand> {
    (ROWS.iter().filter(|row| is(row)))
        .map(|row| row.command)
        .collect()
}

/// The commands the player may rebind.
pub static REBINDABLE: LazyLock<Vec<KeyCommand>> = LazyLock::new(|| commands(|_| true));

/// The abilities' own keys: play commands that each use one ability, as the abilities menu (`a`)
/// does, for a player who wants a key for one. Niche and unbound by default ([`UNBOUND`]), so
/// Controls and the `?` help list them last, under a heading of their own below every other
/// group (the owner).
pub static ABILITY_KEYS: LazyLock<Vec<KeyCommand>> = LazyLock::new(|| commands(|row| row.ability));

/// Rebindable commands with no key by default: abilities (`ascmearc_simulation::ability`), which
/// the abilities menu lists instead of a key each; save and quit, which the pause menu does;
/// the previous target and the previous info page, which Shift with the next one's key picks;
/// and Back (in menus and in text fields) and skipping the rest at `--more--`, which Esc always
/// does. The player may bind one in Controls.
pub static UNBOUND: LazyLock<Vec<KeyCommand>> =
    LazyLock::new(|| commands(|row| row.keys.is_empty()));

/// Physical keys a command may be bound to.
pub(crate) const CODES: &[KeyCode] = &[
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadDivide,
    KeyCode::NumpadDecimal,
    KeyCode::NumpadEnter,
    KeyCode::Enter,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::Space,
    KeyCode::Tab,
    KeyCode::Insert,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
];

impl KeyCommand {
    /// Its row; `None` for `Cancel`, which cannot be rebound.
    fn row(self) -> Option<&'static KeyRow> {
        ROWS.iter().find(|row| row.command == self)
    }

    /// Where it is read.
    pub fn context(self) -> Context {
        self.row().map_or(Context::Play, |row| row.context)
    }

    /// Its name in words, telling directions apart: `ui(KeyCommand::text())`, as
    /// [`KeyCommand::name`] gives it.
    pub fn text(self) -> UiText {
        self.row().map_or(T::COMMAND_CANCEL, |row| row.text)
    }

    /// Stable name in the settings file; `None` for commands that cannot be rebound.
    pub fn id(self) -> Option<&'static str> {
        self.row()?.text.id.strip_prefix(TEXT_PREFIX)
    }

    pub fn from_id(id: &str) -> Option<Self> {
        REBINDABLE.iter().copied().find(|c| c.id() == Some(id))
    }

    /// Name for the controls screen, `?`, and the messages that name a command
    /// ([`KeyCommand::text`] in the current language).
    pub fn name(self) -> String {
        ui(self.text())
    }
}

impl KeyBinding {
    /// The settings-file spelling: `"k"`, `"ArrowUp"`, `"Ctrl+r"` (`settings::mods`).
    pub fn to_text(&self) -> String {
        match self {
            KeyBinding::Char(s) => s.clone(),
            KeyBinding::Code(code) => format!("{code:?}"),
            KeyBinding::Chord(mods, key) => format!("{}{}", mods.to_text(), key.to_text()),
        }
    }

    /// Parses the settings-file spelling. Esc is reserved, so it cannot be bound, alone or with
    /// modifiers.
    pub fn from_text(text: &str) -> Option<Self> {
        let (mods, key) = Mods::split(text);
        let mut chars = key.chars();
        let key = match (chars.next(), chars.next()) {
            (Some(c), None) => {
                (!c.is_control() && !c.is_whitespace()).then(|| KeyBinding::Char(c.to_string()))
            }
            (Some(_), Some(_)) => CODES
                .iter()
                .find(|code| format!("{code:?}") == key)
                .map(|code| KeyBinding::Code(*code)),
            (None, _) => None,
        }?;
        Some(KeyBinding::chord(mods, key))
    }

    /// The binding a key press stands for, if it can be bound, `mods` the modifiers held.
    /// Printable keys bind by the character they produce; numpad keys (which also produce
    /// digits), arrows, and function keys bind by physical key; Ctrl, Alt, and Super make a
    /// chord (`settings::mods::press_binding`). Shift is left out: see [`Press::shift`].
    ///
    /// [`Press::shift`]: crate::ui::Press
    pub fn from_input(input: &KeyInput, mods: Mods) -> Option<Self> {
        mods::press_binding(input, mods, CODES)
    }

    /// Why this key may not be a key of `command` here, if it may not
    /// (`settings::mods::refusal`), or it is fixed where `command` is read
    /// (`settings::fixed::refusal`).
    pub fn refused_for(&self, command: KeyCommand) -> Option<String> {
        mods::refusal(self, command, Platform::current())
            .or_else(|| fixed::refusal(self, command.context()))
    }
}

/// Why a key could not be bound: it belongs to a fixed command (one the player cannot rebind,
/// such as Cancel, which opens the pause menu and backs out of screens).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub key: KeyBinding,
    /// The command that uses the key.
    pub owner: KeyCommand,
}

/// What binding a key did besides making it the command's primary key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    /// The key was free (or already the command's).
    Free,
    /// Another command of the same context had the key and lost it.
    Moved {
        key: KeyBinding,
        from: KeyCommand,
        /// `from` has no key left.
        keyless: bool,
    },
}

impl Default for Bindings {
    fn default() -> Self {
        let key = |text| KeyBinding::from_text(text).expect("a key's spelling");
        let keys = (ROWS.iter()).flat_map(|row| row.keys.iter().map(|k| (key(k), row.command)));
        let cancel = (KeyBinding::Code(KeyCode::Escape), KeyCommand::Cancel);
        Self(keys.chain([cancel]).collect())
    }
}

impl Bindings {
    /// The first command that uses `key` in play.
    pub fn owner(&self, key: &KeyBinding) -> Option<KeyCommand> {
        self.owner_in(Context::Play, key)
    }

    /// The first command that uses `key` in `context`.
    pub fn owner_in(&self, context: Context, key: &KeyBinding) -> Option<KeyCommand> {
        (self.0.iter())
            .find(|(k, c)| k == key && c.context() == context)
            .map(|(_, c)| *c)
    }

    /// Keys of `command`, primary first.
    pub fn keys_of(&self, command: KeyCommand) -> Vec<&KeyBinding> {
        self.0
            .iter()
            .filter(|(_, c)| *c == command)
            .map(|(k, _)| k)
            .collect()
    }

    /// The name of `command`'s primary key, as hints and prompts show it; `None` without one.
    pub fn key_name(&self, command: KeyCommand) -> Option<String> {
        self.keys_of(command).first().map(|k| k.display())
    }

    /// Whether `owner` may not give up `key`: a fixed command's (Esc).
    pub(super) fn keeps(&self, owner: KeyCommand) -> bool {
        !REBINDABLE.contains(&owner)
    }

    /// Every key bound to two different commands of one context: `(key, first, second)`.
    pub fn conflicts(&self) -> Vec<(KeyBinding, KeyCommand, KeyCommand)> {
        let mut found = Vec::new();
        for (i, (key, command)) in self.0.iter().enumerate() {
            if let Some((_, first)) = (self.0[..i].iter())
                .find(|(k, c)| k == key && c != command && c.context() == command.context())
            {
                found.push((key.clone(), *first, *command));
            }
        }
        found
    }

    /// Makes `key` the primary (first) key of `command`: [`Bindings::bind_at`] its first key. The
    /// tests' shorthand (Controls binds by place).
    #[cfg(test)]
    pub fn bind_primary(
        &mut self,
        command: KeyCommand,
        key: KeyBinding,
    ) -> Result<Bound, Conflict> {
        self.bind_at(command, key, Some(0))
    }

    /// Binds `key` to `command`: in place of its key number `at` (from 0, the primary), or
    /// after its last key for `None` (or an `at` past them). A key the command already has
    /// trades places with the one replaced (an added one stays where it is). A key another
    /// command of the same context uses is taken from it ([`Bound::Moved`]), unless that command
    /// is fixed (not in [`REBINDABLE`]): that is never touched, so the player cannot lock
    /// themselves out.
    pub fn bind_at(
        &mut self,
        command: KeyCommand,
        key: KeyBinding,
        at: Option<usize>,
    ) -> Result<Bound, Conflict> {
        let mut bound = Bound::Free;
        if let Some(owner) = self.owner_in(command.context(), &key)
            && owner != command
        {
            if self.keeps(owner) {
                return Err(Conflict { key, owner });
            }
            self.0.retain(|(k, c)| !(*c == owner && *k == key));
            bound = Bound::Moved {
                key: key.clone(),
                from: owner,
                keyless: self.keys_of(owner).is_empty(),
            };
        }
        let own: Vec<usize> = (self.0.iter().enumerate())
            .filter(|(_, (_, c))| *c == command)
            .map(|(i, _)| i)
            .collect();
        let same = self.0.iter().position(|(k, c)| *c == command && *k == key);
        match (at.and_then(|n| own.get(n).copied()), same) {
            (Some(target), Some(same)) => {
                let old = std::mem::replace(&mut self.0[target].0, key);
                self.0[same].0 = old;
            }
            (Some(target), None) => self.0[target].0 = key,
            (None, Some(_)) => {}
            (None, None) => {
                let after = own.last().map_or(self.0.len(), |last| last + 1);
                self.0.insert(after, (key, command));
            }
        }
        Ok(bound)
    }

    /// Takes key number `at` (from 0, the primary) from `command`, and returns it; `None` when it
    /// has no such key. Refused with [`Conflict`] for a fixed command's key.
    pub fn remove_key(
        &mut self,
        command: KeyCommand,
        at: usize,
    ) -> Option<Result<KeyBinding, Conflict>> {
        let key = self.keys_of(command).get(at).map(|k| (*k).clone())?;
        if self.keeps(command) {
            return Some(Err(Conflict {
                key,
                owner: command,
            }));
        }
        self.0.retain(|(k, c)| !(*c == command && *k == key));
        Some(Ok(key))
    }

    /// Replaces all keys of `command` with `keys`, at the place of its first entry.
    pub(super) fn set_keys(&mut self, command: KeyCommand, keys: Vec<KeyBinding>) {
        let at = self
            .0
            .iter()
            .position(|(_, c)| *c == command)
            .unwrap_or(self.0.len());
        self.0.retain(|(_, c)| *c != command);
        let entries = keys.into_iter().map(|k| (k, command));
        self.0.splice(at..at, entries);
    }

    /// Restores the default keys of `command`, except keys another command now uses.
    pub fn reset_command(&mut self, command: KeyCommand) {
        let defaults: Vec<KeyBinding> = Bindings::default()
            .0
            .into_iter()
            .filter(|(k, c)| {
                *c == command
                    && self
                        .owner_in(command.context(), k)
                        .is_none_or(|o| o == command)
            })
            .map(|(k, _)| k)
            .collect();
        self.set_keys(command, defaults);
    }

    /// Restores the default keys of every rebindable command.
    pub fn reset_all(&mut self) {
        // Twice, so keys that swapped between commands end up home.
        for _ in 0..2 {
            for &command in REBINDABLE.iter() {
                self.reset_command(command);
            }
        }
    }

    /// The settings-file form: command id to key spellings. A command with no key is an empty
    /// list, unless it has none by default ([`UNBOUND`]), when it is left out.
    pub fn to_map(&self) -> BTreeMap<String, Vec<String>> {
        REBINDABLE
            .iter()
            .copied()
            .filter_map(|c| {
                let id = c.id()?;
                let keys: Vec<String> = self.keys_of(c).iter().map(|k| k.to_text()).collect();
                (!keys.is_empty() || !UNBOUND.contains(&c)).then(|| (id.to_string(), keys))
            })
            .collect()
    }

    /// Starts from the defaults and applies the `[bindings]` table of a settings file. Anything
    /// invalid is skipped with a warning. An empty list leaves a command unbound; a command whose
    /// listed keys are all unusable gets its defaults back.
    pub fn from_table(table: &toml::Table, warnings: &mut Vec<String>) -> Self {
        let mut bindings = Bindings::default();
        for (id, value) in table.iter() {
            if KeyCommand::from_id(id).is_none() {
                warnings.push(format!(
                    "bindings: unknown command `{id}` = {value} ignored"
                ));
            }
        }
        let mut emptied: Vec<KeyCommand> = Vec::new();
        for &command in REBINDABLE.iter() {
            let Some(id) = command.id() else { continue };
            let Some(value) = table.get(id) else { continue };
            let Some(items) = value.as_array() else {
                warnings.push(format!(
                    "bindings.{id}: expected a list of keys, not {value}"
                ));
                continue;
            };
            let mut keys: Vec<KeyBinding> = Vec::new();
            for item in items {
                match item.as_str().and_then(KeyBinding::from_text) {
                    Some(key) if keys.contains(&key) => {}
                    Some(key) => match key.refused_for(command) {
                        Some(why) => warnings.push(format!("bindings.{id}: {why}")),
                        None => keys.push(key),
                    },
                    None => warnings.push(format!("bindings.{id}: invalid key {item}")),
                }
            }
            if keys.is_empty() {
                if items.is_empty() {
                    // Left without a key on purpose (its key was moved to another command).
                    bindings.set_keys(command, Vec::new());
                    emptied.push(command);
                } else {
                    warnings.push(format!("bindings.{id}: no usable keys; using the defaults"));
                }
            } else {
                bindings.set_keys(command, keys);
            }
        }
        // The file's keys win over the defaults of the commands it does not list (a command new
        // since it was written, or one given a default key since, as Search for a while got `S`): such a
        // command loses a default key a listed command of its context has. The file's own keys
        // are never rewritten.
        let listed = |c: &KeyCommand| c.id().is_some_and(|id| table.contains_key(id));
        let claimed: Vec<(Context, KeyBinding)> = (bindings.0.iter())
            .filter(|(_, c)| listed(c))
            .map(|(k, c)| (c.context(), k.clone()))
            .collect();
        bindings.0.retain(|(k, c)| {
            listed(c)
                || !REBINDABLE.contains(c)
                || !claimed.iter().any(|(cc, ck)| *cc == c.context() && ck == k)
        });
        // A key may belong to one command only: later users lose it.
        for (key, first, second) in bindings.conflicts() {
            warnings.push(format!(
                "bindings: `{}` is used by both `{}` and `{}`; kept for the first",
                key.to_text(),
                first.name(),
                second.name()
            ));
        }
        let mut seen: Vec<(Context, KeyBinding)> = Vec::new();
        bindings.0.retain(|(k, c)| {
            let fresh = !seen.iter().any(|(sc, sk)| *sc == c.context() && sk == k);
            seen.push((c.context(), k.clone()));
            fresh
        });
        for &command in REBINDABLE.iter() {
            if bindings.keys_of(command).is_empty() && !emptied.contains(&command) {
                bindings.reset_command(command);
            }
        }
        bindings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> KeyBinding {
        KeyBinding::Char(s.into())
    }

    /// A settings file written when other commands existed still loads: the ids no command has
    /// now are dropped (a log line each), and its other bindings apply as written.
    #[test]
    fn an_old_settings_file_with_removed_commands_loads() {
        let loaded = crate::settings::parse(
            r#"
            [bindings]
            confirm = ["Escape"]
            page_1 = ["w"]
            search = ["s", "f"]
            dev_snapshot = ["F5"]
            wait = ["."]
            "#,
        );
        assert!(!loaded.damaged);
        let without = crate::settings::parse("[bindings]\nwait = [\".\"]");
        assert_eq!(loaded.bindings.to_map(), without.bindings.to_map());
    }

    #[test]
    fn every_rebindable_command_has_a_unique_id_that_round_trips() {
        for &c in REBINDABLE.iter() {
            let id = c.id().expect("rebindable commands have ids");
            assert_eq!(KeyCommand::from_id(id), Some(c));
        }
        assert_eq!(KeyCommand::Cancel.id(), None);
    }

    /// The compiler does not ask for a new command's row: the enum's own source lists the variants.
    #[test]
    fn every_command_but_cancel_has_a_row() {
        let (_, variants) =
            (include_str!("bindings.rs").split_once("pub enum KeyCommand {")).expect("the enum");
        let rowless: Vec<&str> = (variants.lines().take_while(|line| *line != "}"))
            .map(|line| line.trim().trim_end_matches(',').trim_end_matches("(Dir)"))
            .filter(|name| name.starts_with(char::is_uppercase))
            .filter(|name| {
                (ROWS.iter()).all(|r| format!("{:?}", r.command).split('(').next() != Some(name))
            })
            .collect();
        assert_eq!(rowless, ["Cancel"]);
        for dir in Dir::ALL {
            assert!(KeyCommand::Move(dir).row().is_some(), "{dir:?}");
            assert!(KeyCommand::Run(dir).row().is_some(), "{dir:?}");
        }
    }

    #[test]
    fn key_text_round_trips() {
        for key in [
            ch("k"),
            ch(">"),
            ch("Q"),
            KeyBinding::Code(KeyCode::ArrowUp),
            KeyBinding::Code(KeyCode::Numpad8),
            KeyBinding::Code(KeyCode::F5),
        ] {
            assert_eq!(KeyBinding::from_text(&key.to_text()), Some(key));
        }
        // Esc is reserved; unknown names and blanks are not keys.
        assert_eq!(KeyBinding::from_text("Escape"), None);
        assert_eq!(KeyBinding::from_text("Banana"), None);
        assert_eq!(KeyBinding::from_text(""), None);
        assert_eq!(KeyBinding::from_text(" "), None);
    }

    #[test]
    fn default_bindings_have_no_conflicts() {
        assert!(Bindings::default().conflicts().is_empty());
    }

    #[test]
    fn a_key_is_added_replaced_at_its_place_and_removed() {
        let mut b = Bindings::default();
        let north = KeyCommand::Move(Dir::N);
        let shown = |b: &Bindings| -> Vec<String> {
            b.keys_of(north).iter().map(|k| k.to_text()).collect()
        };
        assert_eq!(shown(&b), ["Numpad8", "ArrowUp"]);
        // Added after the last key; a key it has already stays where it is.
        assert_eq!(b.bind_at(north, ch("w"), None), Ok(Bound::Free));
        assert_eq!(b.bind_at(north, ch("w"), None), Ok(Bound::Free));
        assert_eq!(shown(&b), ["Numpad8", "ArrowUp", "w"]);
        // The second key replaced; one of its own trades places.
        b.bind_at(north, ch("W"), Some(1)).unwrap();
        assert_eq!(shown(&b), ["Numpad8", "W", "w"]);
        b.bind_at(north, ch("w"), Some(0)).unwrap();
        assert_eq!(shown(&b), ["w", "W", "Numpad8"]);
        // Another command's key moves, as for the primary.
        let kick = b.keys_of(KeyCommand::Kick)[0].clone();
        let got = b.bind_at(north, kick.clone(), None).unwrap();
        assert!(matches!(got, Bound::Moved { keyless: true, .. }));
        assert_eq!(b.keys_of(north).last(), Some(&&kick));
        // Removed by place; none past the last.
        assert_eq!(b.remove_key(north, 1), Some(Ok(ch("W"))));
        assert_eq!(shown(&b).len(), 3);
        assert_eq!(b.remove_key(north, 3), None);
        assert!(b.conflicts().is_empty());
    }

    #[test]
    fn binding_a_used_key_moves_it_and_can_leave_the_old_command_keyless() {
        let mut b = Bindings::default();
        let kick = b.keys_of(KeyCommand::Kick)[0].clone();
        assert_eq!(b.keys_of(KeyCommand::Kick).len(), 1);
        let got = b.bind_primary(KeyCommand::Wait, kick.clone()).unwrap();
        assert_eq!(
            got,
            Bound::Moved {
                key: kick.clone(),
                from: KeyCommand::Kick,
                keyless: true
            }
        );
        assert!(b.keys_of(KeyCommand::Kick).is_empty());
        assert_eq!(b.keys_of(KeyCommand::Wait)[0], &kick);
        assert!(b.conflicts().is_empty());
    }

    #[test]
    fn moving_a_key_keeps_the_old_commands_other_keys() {
        let mut b = Bindings::default();
        let up = KeyBinding::Code(KeyCode::ArrowUp);
        let got = b.bind_primary(KeyCommand::Wait, up.clone()).unwrap();
        assert_eq!(
            got,
            Bound::Moved {
                key: up.clone(),
                from: KeyCommand::Move(Dir::N),
                keyless: false
            }
        );
        assert_eq!(b.keys_of(KeyCommand::Move(Dir::N)).len(), 1);
        assert_eq!(b.owner(&up), Some(KeyCommand::Wait));
        assert!(b.conflicts().is_empty());
    }

    #[test]
    fn moving_a_key_leaves_other_contexts_alone() {
        let mut b = Bindings::default();
        // `q` goes to Back on the screens; in play it is Quests' still.
        b.bind_primary(KeyCommand::Back, ch("q")).unwrap();
        assert_eq!(
            b.bind_primary(KeyCommand::Wait, ch("q")).unwrap(),
            Bound::Moved {
                key: ch("q"),
                from: KeyCommand::Quests,
                keyless: true
            }
        );
        assert_eq!(b.owner_in(Context::Menu, &ch("q")), Some(KeyCommand::Back));
        assert_eq!(b.owner(&ch("q")), Some(KeyCommand::Wait));
    }

    #[test]
    fn a_fixed_command_never_loses_its_key() {
        let mut b = Bindings::default();
        let before = b.0.clone();
        let esc = KeyBinding::Code(KeyCode::Escape);
        let err = b.bind_primary(KeyCommand::Wait, esc.clone()).unwrap_err();
        assert_eq!(
            err,
            Conflict {
                key: esc,
                owner: KeyCommand::Cancel
            }
        );
        assert_eq!(b.0, before);
    }

    #[test]
    fn a_keyless_command_survives_a_save_and_load() {
        let mut b = Bindings::default();
        b.bind_primary(KeyCommand::Wait, ch("k")).unwrap();
        assert!(b.keys_of(KeyCommand::Kick).is_empty());
        let text = toml::to_string(&b.to_map()).unwrap();
        let table: toml::Table = toml::from_str(&text).unwrap();
        let mut warnings = Vec::new();
        let back = Bindings::from_table(&table, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(back.keys_of(KeyCommand::Kick).is_empty());
        assert_eq!(back.to_map(), b.to_map());
        // Commands unbound by default stay out of the file.
        assert!(!b.to_map().contains_key("steal"));
    }

    #[test]
    fn binding_replaces_the_primary_key_and_keeps_alternates() {
        let mut b = Bindings::default();
        b.bind_primary(KeyCommand::Move(Dir::N), ch("w")).unwrap();
        let keys: Vec<String> = b
            .keys_of(KeyCommand::Move(Dir::N))
            .iter()
            .map(|k| k.to_text())
            .collect();
        assert_eq!(keys, ["w", "ArrowUp"]);
        assert!(b.conflicts().is_empty());
        // Choosing an alternate promotes it to primary.
        b.bind_primary(KeyCommand::Move(Dir::N), KeyBinding::Code(KeyCode::ArrowUp))
            .unwrap();
        assert_eq!(
            b.keys_of(KeyCommand::Move(Dir::N))[0],
            &KeyBinding::Code(KeyCode::ArrowUp)
        );
        assert_eq!(b.keys_of(KeyCommand::Move(Dir::N)).len(), 2);
    }

    #[test]
    fn reset_restores_defaults_in_place() {
        let mut b = Bindings::default();
        let before = b.to_map();
        b.bind_primary(KeyCommand::Wait, ch("w")).unwrap();
        b.bind_primary(KeyCommand::Open, ch("O")).unwrap();
        b.reset_command(KeyCommand::Wait);
        assert_eq!(b.keys_of(KeyCommand::Wait)[1], &ch("s"));
        b.reset_all();
        assert_eq!(b.to_map(), before);
    }

    #[test]
    fn table_applies_overrides_and_survives_garbage() {
        let table: toml::Table = toml::from_str(
            r#"
            wait = ["w", "Numpad5"]
            look = ["w"]
            close = ["Banana", 7]
            ghost = ["x"]
            help = "?"
            "#,
        )
        .unwrap();
        let mut warnings = Vec::new();
        let b = Bindings::from_table(&table, &mut warnings);
        assert_eq!(b.keys_of(KeyCommand::Wait)[0], &ch("w"));
        // `w` stays with Wait; Look falls back to its default.
        assert_eq!(b.owner(&ch("w")), Some(KeyCommand::Wait));
        assert_eq!(b.keys_of(KeyCommand::Look), vec![&ch("l")]);
        assert_eq!(b.keys_of(KeyCommand::Close), vec![&ch("c")]);
        assert_eq!(b.keys_of(KeyCommand::Help), vec![&ch("?")]);
        assert!(b.conflicts().is_empty());
        for needle in ["ghost", "used by both", "bindings.close", "bindings.help"] {
            assert!(warnings.iter().any(|w| w.contains(needle)), "{needle}");
        }
    }

    #[test]
    fn an_old_files_keys_win_over_new_defaults() {
        // A file written before: the old keys, and no `quit` (unbound then). Its keys stay
        // the player's own; Search for a while, unlisted, gives up its default `S` to Skills.
        let table: toml::Table = toml::from_str(
            r#"
            move_n = ["k", "Numpad8", "ArrowUp"]
            kick = ["K"]
            look = ["x"]
            skills = ["S", "Alt+s"]
            "#,
        )
        .unwrap();
        let mut warnings = Vec::new();
        let b = Bindings::from_table(&table, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(b.owner(&ch("k")), Some(KeyCommand::Move(Dir::N)));
        assert_eq!(b.keys_of(KeyCommand::Kick), vec![&ch("K")]);
        assert_eq!(b.keys_of(KeyCommand::Look), vec![&ch("x")]);
        let ctrl = |text| KeyBinding::from_text(text).unwrap();
        assert_eq!(
            b.keys_of(KeyCommand::Skills),
            vec![&ch("S"), &ctrl("Alt+s")]
        );
        assert_eq!(
            b.keys_of(KeyCommand::SearchLong),
            vec![&ctrl("Alt+Numpad5")]
        );
        // Commands it does not list and nobody took a key from have the new defaults.
        assert_eq!(b.keys_of(KeyCommand::Equipment), vec![&ch("i")]);
        assert!(b.conflicts().is_empty());
    }

    #[test]
    fn map_round_trips_through_the_table() {
        let mut b = Bindings::default();
        b.bind_primary(KeyCommand::Descend, ch("D")).unwrap();
        let chord = KeyBinding::from_text("Ctrl+Alt+ArrowUp").unwrap();
        b.bind_primary(KeyCommand::Look, chord).unwrap();
        let text = toml::to_string(&b.to_map()).unwrap();
        assert!(text.contains(r#"look = ["Ctrl+Alt+ArrowUp"]"#), "{text}");
        assert!(
            text.contains(r#"search_long = ["Alt+Numpad5", "S"]"#),
            "{text}"
        );
        let table: toml::Table = toml::from_str(&text).unwrap();
        let mut warnings = Vec::new();
        let back = Bindings::from_table(&table, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(back.to_map(), b.to_map());
    }

    /// Every key some command has by default, and a few more.
    fn some_keys() -> Vec<KeyBinding> {
        let mut keys: Vec<KeyBinding> = Vec::new();
        let defaults = Bindings::default().0.into_iter().map(|(k, _)| k);
        for key in defaults.chain(["w", "s", "x", "Q"].map(ch)) {
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        keys
    }

    #[test]
    fn no_binding_takes_esc_and_reset_all_keys_undoes_everything() {
        // Binding every key to every command, one after another, never takes Esc from Cancel.
        let keys = some_keys();
        let mut b = Bindings::default();
        for &command in REBINDABLE.iter() {
            for key in &keys {
                let _ = b.bind_primary(command, key.clone());
            }
        }
        let esc = KeyBinding::Code(KeyCode::Escape);
        assert_eq!(b.keys_of(KeyCommand::Cancel), vec![&esc]);
        assert!(b.conflicts().is_empty());
        // Reset all keys gets everything back.
        b.reset_all();
        assert_eq!(b.to_map(), Bindings::default().to_map());
    }

    #[test]
    fn a_back_style_command_never_takes_a_fixed_key() {
        let mut b = Bindings::default();
        let enter = KeyBinding::Code(KeyCode::Enter);
        let why = enter.refused_for(KeyCommand::Back);
        assert_eq!(why.as_deref(), Some("Enter is fixed in menus and screens"));
        let tab = KeyBinding::Code(KeyCode::Tab);
        assert!(tab.refused_for(KeyCommand::PrevTarget).is_some());
        assert!(tab.refused_for(KeyCommand::PrevPage).is_some());
        assert!(tab.refused_for(KeyCommand::TextBack).is_some());
        // A play key may be anything free in play.
        assert!(enter.refused_for(KeyCommand::Wait).is_none());
        b.bind_primary(KeyCommand::Back, ch("q")).unwrap();
        assert_eq!(b.keys_of(KeyCommand::Back), vec![&ch("q")]);
    }
}
