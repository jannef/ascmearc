//! The key commands (a row each in `keys`): what a key does ([`KeyCommand`]), where it is read
//! ([`Context`]), a key it is bound to ([`KeyBinding`]), and the binding table ([`Bindings`]).
//! `input::route_keys` reads presses through it; the settings file (`keys`, `keymap`) and Controls
//! write it.

use crate::frontend::{KeyCode, KeyInput};
use crate::settings::mods::{self, Mods, Platform};
use crate::ui::text::{settings as T, ui};
use ascmearc_simulation::Dir;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyCommand {
    Move(Dir),
    /// Run in a direction: step after step until something worth stopping for (
    /// `Action::Run`). Alt with a movement key by default.
    Run(Dir),
    /// The go menu (`InputMode::Go`; ADOM's run prefix): `.` then a movement key runs as
    /// `Run(dir)` would, for a numpad on its own device too, whose keys never carry the Alt held
    /// on another keyboard; then a stairs key, a place, or look mode.
    RunPrefix,
    /// Explore (`Action::Explore`).
    Explore,
    /// Wait a turn, which is searching the cells around the player for secret doors and hidden
    /// traps (one action, `Action::Wait`).
    Wait,
    /// Search turn after turn, up to `data/rules/search.toml`'s `turns`, stopping when something is
    /// found or something interrupts, like a rest.
    SearchLong,
    Open,
    Close,
    /// Kick in a direction: a door (to break it in), or a creature.
    Kick,
    Descend,
    Ascend,
    /// Pick up what lies here: a single stack at once, a choice of several on a screen.
    PickUp,
    /// Choose what to drop from the inventory.
    Drop,
    /// Show what the player carries and weighs (no time passes).
    Inventory,
    /// Show what the player wears and wields, slot by slot, to change it.
    Equipment,
    /// Show the player's name, stats, and weight (no time passes).
    Character,
    /// Show the player's trained skills and their values (no time passes).
    Skills,
    /// Show the player's weapon skills: ranks and marks (no time passes).
    WeaponSkills,
    /// Show the player's quests, active and done (no time passes).
    Quests,
    /// Show the player's talents, and every other with what it needs (no time passes). `G`, a
    /// key ADOM leaves free (ADOM has no talents command).
    Talents,
    /// Show the messages so far, the newest at the bottom (no time passes).
    Messages,
    /// Ask how long to rest (an hour, until dawn, until dusk).
    Rest,
    /// At `--more--`: show the next of this turn's messages.
    MoreNext,
    /// At `--more--`: skip the rest of this turn's messages (Esc always does it; no default key
    /// of its own).
    MoreSkip,
    /// Choose something to consume (eat), from the floor or the pack.
    Eat,
    /// Choose a scroll or grimoire to read: a spell is aimed next (a cursor on the map), the
    /// scroll of identify asks what to read it on, a grimoire asks whether to learn its spell.
    Read,
    /// Move a cursor over the map to read what is there (no time passes).
    Look,
    /// Shoot or throw what is in the missile weapon slot (a cursor on the map): a launcher
    /// shoots its ammunition, anything else is thrown.
    Missile,
    /// Choose something to throw from the pack, aim it, then throw.
    Throw,
    /// Open the abilities menu: racial, class, skill, weapon skill, and item abilities, to
    /// choose one to use.
    Abilities,
    /// Use the ability used last again (else open the abilities menu).
    RepeatAbility,
    /// Throw your voice to a place you see (aimed with a cursor on the map). An ability
    /// (`ascmearc_simulation::ability`): unbound by default, as the abilities menu lists it.
    ThrowVoice,
    /// Disarm a trap the player knows of, in a direction (asked for in the message line). An
    /// ability: unbound by default, as the abilities menu lists it.
    Disarm,
    /// Pick the lock of a door, in a direction (asked for in the message line). An ability
    /// (`ascmearc_simulation::ability`, the Open lock skill's use): unbound by default, as the
    /// abilities menu lists it.
    PickLock,
    /// Steal from someone in a direction (asked for in the message line).
    /// An ability: unbound by default, as the abilities menu lists it.
    Steal,
    /// The ascetic's Roundhouse: a kick at every foe beside the player. An ability:
    /// unbound by default, as the abilities menu lists it.
    Roundhouse,
    /// While aiming: the cursor to the creature in view before (no default key: Shift with
    /// the fixed Tab does it, `settings::fixed`).
    PrevTarget,
    /// Take a more aggressive combat stance (Coward, Defensive, Neutral, Aggressive; no time
    /// passes).
    MoreAggressive,
    /// Take a more defensive combat stance (the other way).
    MoreDefensive,
    /// The stance menu: every stance the player knows, to take one (its own keys are
    /// fixed, `ui/stance_screen.rs`).
    Stances,
    /// Use the tool the player has ready (ADOM's `U`): toward a direction, dig into a wall with
    /// a pick-axe; a light (a lantern) at once, from unlit to lit to hooded and back. An item's
    /// use, not an ability (abilities get a menu of their own).
    UseTool,
    /// Chat with someone next to you: the one in view if there is only one, else in a
    /// direction.
    Chat,
    /// Pay for what the player took in the shop they stand in (no time passes).
    Pay,
    /// On a menu or screen: back out, as Esc always does (no default key of its own). The
    /// other menu keys are fixed (`settings::fixed`).
    Back,
    /// In a text field: back out, as Esc always does (no default key of its own). The other
    /// text field keys are fixed.
    TextBack,
    Help,
    Cancel,
    Quit,
    /// On an info screen: the previous page (no default key: Shift with the fixed Tab does
    /// it; the digits and Tab are fixed).
    PrevPage,
}

/// Where a command is read. Keys must be unique within a context, not across contexts, so a key
/// can mean one thing in play and another on a screen (Tab: next target while aiming, next page
/// on an info screen; `y` and `n`: moving in play, yes and no in the dialog). A mode or screen
/// with a context of its own reads it first: the rest prompt and aiming before play's keys, an
/// info screen's page keys and the dialog's answers before the menu keys. A text field reads
/// only its own: every other key types what it types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Context {
    /// In play: the map, the direction prompts, and look mode.
    Play,
    /// While aiming a shot or a throw (`ui::target`).
    Aim,
    /// At `--more--`, when this turn's messages need more than one look at the message line.
    More,
    /// On every menu and screen: moving the selection, choosing, backing out.
    Menu,
    /// In a text field (the character's name, `ui/name_screen.rs`): accepting, erasing, a random
    /// value, backing out. Keys bound to nothing here type.
    Text,
    /// On an info screen ([`crate::ui`]'s numbered pages).
    Pages,
}

impl Context {
    /// Every context, in the order the controls screen and the keymap file list them.
    pub const ALL: &[Context] = &[
        Context::Play,
        Context::Aim,
        Context::More,
        Context::Menu,
        Context::Text,
        Context::Pages,
    ];

    /// The heading of its group on the controls screen.
    pub fn title(self) -> String {
        ui(match self {
            Context::Play => T::CONTEXT_PLAY,
            Context::Aim => T::CONTEXT_AIM,
            Context::More => T::CONTEXT_MORE,
            Context::Menu => T::CONTEXT_MENU,
            Context::Text => T::CONTEXT_TEXT,
            Context::Pages => T::CONTEXT_PAGES,
        })
    }

    /// Its table in the keymap file (`settings::keymap`).
    pub fn id(self) -> &'static str {
        match self {
            Context::Play => "play",
            Context::Aim => "aim",
            Context::More => "more",
            Context::Menu => "menu",
            Context::Text => "text",
            Context::Pages => "pages",
        }
    }
}

/// A key a command can be bound to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyBinding {
    /// The character produced by the active layout (case-sensitive).
    Char(String),
    /// A physical key (arrows, numpad, function keys).
    Code(KeyCode),
    /// A key held with modifiers, `Ctrl+r` (play commands only; `settings::mods`). Made by
    /// [`KeyBinding::chord`]: the modifiers are never none, the key never a chord, and Shift
    /// only with a physical key.
    Chord(Mods, Box<KeyBinding>),
}

impl KeyBinding {
    /// `key` held with `mods`: the plain key without modifiers.
    pub fn chord(mods: Mods, key: KeyBinding) -> Self {
        let mods = mods.union(key.mods());
        let base = key.base().clone();
        let mods = match base {
            KeyBinding::Code(_) => mods,
            _ => mods.without_shift(),
        };
        if mods.is_empty() {
            base
        } else {
            KeyBinding::Chord(mods, Box::new(base))
        }
    }

    /// The modifiers held with the key (none for a plain key).
    pub fn mods(&self) -> Mods {
        match self {
            KeyBinding::Chord(mods, _) => *mods,
            _ => Mods::NONE,
        }
    }

    /// The key without its modifiers.
    pub fn base(&self) -> &KeyBinding {
        match self {
            KeyBinding::Chord(_, key) => key,
            plain => plain,
        }
    }

    /// Human-readable key name for the controls screen and help, the modifiers named as this
    /// platform names them (`Cmd+s` on macOS).
    pub fn display(&self) -> String {
        self.display_on(Platform::current())
    }

    /// The key's name as `platform` names its modifiers.
    pub fn display_on(&self, platform: Platform) -> String {
        match self {
            KeyBinding::Char(s) => s.clone(),
            KeyBinding::Chord(mods, key) => {
                format!("{}{}", mods.display_on(platform), key.display())
            }
            KeyBinding::Code(code) => match code {
                KeyCode::ArrowUp => "↑".into(),
                KeyCode::ArrowDown => "↓".into(),
                KeyCode::ArrowLeft => "←".into(),
                KeyCode::ArrowRight => "→".into(),
                KeyCode::Escape => "Esc".into(),
                KeyCode::Numpad1 => "Num1".into(),
                KeyCode::Numpad2 => "Num2".into(),
                KeyCode::Numpad3 => "Num3".into(),
                KeyCode::Numpad4 => "Num4".into(),
                KeyCode::Numpad5 => "Num5".into(),
                KeyCode::Numpad6 => "Num6".into(),
                KeyCode::Numpad7 => "Num7".into(),
                KeyCode::Numpad8 => "Num8".into(),
                KeyCode::Numpad9 => "Num9".into(),
                KeyCode::NumpadEnter => "NumEnter".into(),
                KeyCode::NumpadDecimal => "Num.".into(),
                KeyCode::Delete => "Del".into(),
                other => format!("{other:?}"),
            },
        }
    }
}

/// The binding table. The controls screen and `?` help are generated from it, so they are always
/// accurate.
#[derive(Debug, Clone)]
pub struct Bindings(pub Vec<(KeyBinding, KeyCommand)>);

impl Bindings {
    /// The command a key press stands for in play, `mods` the modifiers held.
    pub fn lookup(&self, input: &KeyInput, mods: Mods) -> Option<KeyCommand> {
        self.lookup_in(Context::Play, input, mods)
    }

    /// The command a key press stands for in `context`, `mods` the modifiers held: the first
    /// of the bindings the press may stand for that a command of `context` has
    /// ([`mods::press_candidates`]; matching is exact, so `Ctrl+r` never fires `r`).
    pub fn lookup_in(&self, context: Context, input: &KeyInput, mods: Mods) -> Option<KeyCommand> {
        (mods::press_candidates(input, mods, crate::settings::keys::CODES).iter())
            .find_map(|key| self.owner_in(context, key))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(b: &Bindings, command: KeyCommand) -> Vec<String> {
        b.keys_of(command).iter().map(|k| k.display()).collect()
    }

    #[test]
    fn default_keys_are_adoms_numpad_and_arrows() {
        let b = Bindings::default();
        assert_eq!(keys(&b, KeyCommand::Move(Dir::N)), ["Num8", "↑"]);
        // The numpad's diagonals with Num Lock off, which is what a plain terminal sends.
        assert_eq!(keys(&b, KeyCommand::Move(Dir::NE)), ["Num9", "PageUp"]);
        assert_eq!(keys(&b, KeyCommand::Move(Dir::SE)), ["Num3", "PageDown"]);
        assert_eq!(keys(&b, KeyCommand::Move(Dir::SW)), ["Num1", "End"]);
        assert_eq!(keys(&b, KeyCommand::Move(Dir::NW)), ["Num7", "Home"]);
        assert_eq!(keys(&b, KeyCommand::Run(Dir::N)), ["Alt+Num8", "Alt+↑"]);
        assert_eq!(
            keys(&b, KeyCommand::Run(Dir::NE)),
            ["Alt+Num9", "Alt+PageUp"]
        );
        assert_eq!(keys(&b, KeyCommand::Descend), [">"]);
        assert!(keys(&b, KeyCommand::Quit).is_empty(), "the menu quits");
        assert_eq!(keys(&b, KeyCommand::Kick), ["k"]);
        assert_eq!(keys(&b, KeyCommand::Help), ["?"]);
        assert_eq!(keys(&b, KeyCommand::Cancel), ["Esc"]);
        assert_eq!(keys(&b, KeyCommand::Rest), ["b"]);
        assert_eq!(keys(&b, KeyCommand::Wait), ["Num5", "s"]);
        assert_eq!(keys(&b, KeyCommand::SearchLong), ["Alt+Num5", "S"]);
        assert_eq!(keys(&b, KeyCommand::RunPrefix), [".", "Num."]);
        assert_eq!(keys(&b, KeyCommand::PickUp), [",", ";"]);
        assert_eq!(keys(&b, KeyCommand::Drop), ["d"]);
        assert_eq!(keys(&b, KeyCommand::Inventory), ["I"]);
        assert_eq!(keys(&b, KeyCommand::Equipment), ["i"]);
        assert_eq!(keys(&b, KeyCommand::Skills), ["A"]);
        assert_eq!(keys(&b, KeyCommand::Look), ["l"]);
        assert_eq!(keys(&b, KeyCommand::Messages), ["v"]);
        assert_eq!(keys(&b, KeyCommand::Character), ["@"]);
        assert_eq!(keys(&b, KeyCommand::Missile), ["t"]);
        assert_eq!(keys(&b, KeyCommand::Throw), ["T"]);
        assert_eq!(keys(&b, KeyCommand::WeaponSkills), ["W"]);
        assert_eq!(keys(&b, KeyCommand::Talents), ["G"]);
        assert!(
            keys(&b, KeyCommand::Disarm).is_empty(),
            "an ability: unbound"
        );
        assert!(
            keys(&b, KeyCommand::PickLock).is_empty(),
            "an ability: unbound"
        );
        assert!(
            keys(&b, KeyCommand::Steal).is_empty(),
            "an ability: unbound"
        );
        assert_eq!(keys(&b, KeyCommand::Abilities), ["a"]);
        assert_eq!(keys(&b, KeyCommand::RepeatAbility), ["X"]);
        assert_eq!(keys(&b, KeyCommand::MoreAggressive), ["+"]);
        assert_eq!(keys(&b, KeyCommand::MoreDefensive), ["-"]);
        assert_eq!(keys(&b, KeyCommand::Eat), ["e"]);
        assert_eq!(keys(&b, KeyCommand::UseTool), ["u"]);
        assert_eq!(keys(&b, KeyCommand::Chat), ["C"]);
        assert_eq!(keys(&b, KeyCommand::Pay), ["p"]);
    }

    #[test]
    fn every_context_has_its_own_keys() {
        let b = Bindings::default();
        // Aiming's and the screens' back-style commands are rebindable, unbound by default
        // (their other keys are fixed, `settings::fixed`); `--more--` has keys of its own.
        assert!(
            keys(&b, KeyCommand::PrevTarget).is_empty(),
            "Shift+Tab does it"
        );
        assert!(
            keys(&b, KeyCommand::Back).is_empty(),
            "Esc always backs out"
        );
        assert_eq!(
            keys(&b, KeyCommand::MoreNext),
            ["Space", "Enter", "NumEnter"]
        );
        // Every command but Cancel belongs to one context, listed in `Context::ALL`.
        for (_, command) in &b.0 {
            assert!(Context::ALL.contains(&command.context()), "{command:?}");
        }
    }
}
