//! Input: bindings, input modes, and the one router of key presses. The mouse presses keys
//! ([`mod@pointer`]).
//!
//! [`route_keys`] reads every key press exactly once. While a screen is open (the screen stack is
//! not empty) the press goes to the top screen, as a [`Press`] whose menu meaning comes from the
//! fixed menu keys (`settings::fixed`; Esc always backs out); otherwise it is a gameplay command,
//! read through the bindings of the current [`InputMode`]'s contexts. Prompts in the message line (the
//! direction for open/close/kick, for digging, for a chat, or for an ability, how long to rest,
//! look mode, aiming a shot or a throw, `--more--` when a turn says more than the message line
//! holds) are input modes, not screens.
//!
//! **Every key read in play is a [`KeyCommand`] in its [`Context`]**, rebindable in
//! Controls and listed by the `?` help, but for the developer keys F2 to F9 ([`dev`], fixed). The
//! keys of menus, text fields, the dialog, the info pages, the rest prompt, and aiming are fixed
//! (`settings::fixed`), but for the back-style commands, as are Esc (it always backs out and
//! cancels, so no binding can lock the player out) and the letters and digits that name the rows of
//! a list.
//!
//! Letter and symbol commands bind by *logical* key (the character the keyboard layout produces),
//! so `<`, `>`, and `?` work on any layout. Arrows and the numpad bind by physical key code.
//!
//! The key tables are `settings::bindings`; what a step asks first is `ui::step_dialogs`. A
//! press in play goes to its input mode's handler: [`play`] in plain play, [`prompts`] for the
//! rest.

mod dev;
mod play;
pub mod pointer;
mod prompts;

pub use self::prompts::Ask;
pub(crate) use self::prompts::next_of;
use crate::audio::Ui;
use crate::cli::Args;
use crate::client::queue::Queue;
use crate::client::watch::Tracked;
use crate::frontend::{ButtonState, InputEvent, KeyCode, KeyInput};
use crate::game::{Game, PlayerAction};
use crate::save::SaveCommand;
use crate::settings::Settings;
pub use crate::settings::bindings::{Bindings, Context, KeyBinding, KeyCommand};
use crate::settings::fixed::{self, AimKey, GoKey};
use crate::settings::mods::{self, Mods};
use crate::ui::step_dialogs::{
    burst_dialog, carried_out_dialog, rite_dialog, sale_dialog, step_asks, treat_dialog,
};
use crate::ui::{
    Aim, AimKind, DevOverlays, Dialog, IdentifyBy, LastTarget, MenuChoice, Nav, ObjectList, Press,
    ScreenAction, ScreenName, Screens, foe_at, interests,
};
use ascmearc_sfx::files::UiAct;
use ascmearc_simulation::ability::{self, Ability};
use ascmearc_simulation::beside::{Beside, Way};
use ascmearc_simulation::item_list::ItemList;
use ascmearc_simulation::perception::{Destination, PerceptionView};
use ascmearc_simulation::{Action, Dir, Pos};

/// Whether the developer keys work in this launch: always in debug builds, with `--dev` in
/// release builds. They are fixed keys (`input::dev`), never read where this is false.
/// It also gives New run
/// its seed field (`NewRunScreen`): elsewhere a new run's seed is no one's choice.
pub fn dev_keys(args: &Args) -> bool {
    cfg!(debug_assertions) || args.dev
}

/// What keys currently mean.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Normal,
    /// Waiting for a direction.
    Way(Ask),
    /// Asking how long to rest ([`REST`](crate::settings::fixed::REST)).
    Rest,
    /// The go menu (`.`): waiting for a direction, a stairs key, or one of its own
    /// ([`GoKey`]); the place picked, if one is.
    Go(Option<Destination>),
    /// Plain play with the mouse on this level position: what is there shows, as in look mode,
    /// until a key is pressed. Every key means what it does in [`InputMode::Normal`].
    Point(Pos),
    /// Look mode: a cursor at this level position.
    Look(Pos),
    /// Aiming a shot or a throw (`ui::target`).
    Aim(Aim),
    /// `--more--`: the message line shows page `n` of this turn's messages, and waits for
    /// [`KeyCommand::MoreNext`] (or [`KeyCommand::MoreSkip`], or Esc) before anything else
    /// (`ui::more`).
    More(usize),
}

/// The key events of the frame that no one has read yet, in order: [`Client::frame`] puts
/// them here and [`route_keys`], their one reader, takes them; and before them the level
/// position the mouse clicked at, if it did.
///
/// [`Client::frame`]: crate::client::Client::frame
#[derive(Debug, Default)]
pub struct FrameInput(pub Vec<KeyInput>, pub Option<Pos>);

/// The physical keys held down, as of the end of the frame's input: what [`Mods::held`] reads.
#[derive(Debug, Default)]
pub struct Held(Vec<KeyCode>);

impl Held {
    /// Takes a frame's events: each key down or up, then, if the keyboard was lost at any
    /// point of the frame, every key let go.
    pub fn read(&mut self, input: &[InputEvent]) {
        let mut lost = false;
        for event in input {
            match event {
                InputEvent::Key(key) if key.state == ButtonState::Pressed => {
                    self.press(key.key_code);
                }
                InputEvent::Key(key) => self.0.retain(|held| *held != key.key_code),
                InputEvent::FocusLost => lost = true,
                InputEvent::Resized { .. }
                | InputEvent::PointerMoved(_)
                | InputEvent::PointerLeft
                | InputEvent::PointerPressed(_)
                | InputEvent::Wheel(_)
                | InputEvent::SurfaceLost
                | InputEvent::CloseRequested
                | InputEvent::AudioOpened { .. }
                | InputEvent::AudioClosed
                | InputEvent::AudioStopped
                | InputEvent::Gpu(_)
                | InputEvent::FillMeasured(_) => {}
            }
        }
        if lost {
            self.release_all();
        }
    }

    pub fn press(&mut self, code: KeyCode) {
        if !self.pressed(code) {
            self.0.push(code);
        }
    }

    pub fn release_all(&mut self) {
        self.0.clear();
    }

    pub fn pressed(&self, code: KeyCode) -> bool {
        self.0.contains(&code)
    }
}

/// What a press did in its input mode: the mode next, and what it asks of the screens.
type Pressed = (InputMode, Option<ScreenAction>);

/// Whether `action` would ask first from where the player stands in `view`: a step or a run's
/// first step what [`step_asks`] says, anything else a debtor's question
/// ([`carried_out_dialog`]). An action queued behind another in one frame was asked
/// about from the state before (`game::apply_queued`).
pub(crate) fn asks_first(view: &PerceptionView<'_>, action: &Action) -> bool {
    match action {
        Action::Move(dir) | Action::Run(dir) => step_asks(view, *dir).is_some(),
        _ => view.owed_if_done(action).is_some(),
    }
}

/// The one reader of key presses, so each press has exactly one consumer. While a screen is
/// open, every press goes to the top screen and gameplay sees none; otherwise presses are
/// gameplay commands. Screens open and close at once, so the next press in the same frame
/// already goes to the new top. A menu choice (starting or leaving a run) is applied after this
/// step, so the rest of that frame's presses are dropped, and so are they after a screen's
/// gameplay action while an object list stays open. A step asked behind another in the
/// same frame is asked about again when it is applied (`game::apply_queued`).
///
/// What it asks of the run, the saves, and the menu goes into the client's queues (`play`
/// has the first two). `console` is the UI console's size (columns, rows), once there is one.
pub fn route_keys(
    keys: &mut FrameInput,
    screens: &mut Screens,
    settings: &mut Tracked<Settings>,
    bindings: &mut Tracked<Bindings>,
    play: &mut Gameplay,
    choices: &mut Queue<MenuChoice>,
) {
    // Item lists page by the console's size: the screens learn it before any press.
    if let Some(size) = play.console
        && !keys.0.is_empty()
        && screens.stack.console() != Some(size)
    {
        screens.stack.set_console(size);
    }
    let mut chosen = false;
    // The click (`Err`), then the keys (`Ok`).
    let click = keys.1.take().map(Err);
    for press in click
        .into_iter()
        .chain(std::mem::take(&mut keys.0).into_iter().map(Ok))
    {
        // A modifier alone means nothing anywhere (and never binds: Controls waits on for the
        // key it is held with).
        let idle =
            |key: &KeyInput| key.state != ButtonState::Pressed || mods::is_modifier(key.key_code);
        if chosen || press.as_ref().is_ok_and(idle) {
            continue;
        }
        let queued = play.actions.read().len();
        let action = if screens.stack.is_empty() {
            let last = screens.stack.last_ability();
            let asked = match &press {
                Ok(key) => play.press(key, bindings, last),
                Err(at) => play.click(*at),
            };
            asked.unwrap_or(ScreenAction::Stay)
        } else if let Ok(key) = &press {
            // Screens edit copies, so the settings and the keys only change (and are saved) when
            // a press changed them.
            let (mut new_settings, mut new_bindings) = (settings.clone(), bindings.clone());
            let press = Press::from_input(key, play.mods(), bindings);
            let limits = screens.content().3.particles.limits();
            let action =
                (screens.stack).handle(&press, &mut new_settings, &mut new_bindings, limits);
            // A list's cursor: the moving keys, where the screen stayed.
            let moving = [Nav::Up, Nav::Down, Nav::PrevPage, Nav::NextPage].contains(&press.nav);
            if action == ScreenAction::Stay && moving {
                play.ui.write(Ui::act(UiAct::Move));
            }
            if let Some(volume) = Ui::volume(&settings.audio, &new_settings.audio) {
                play.ui.write(volume);
            }
            // A pick in the forging wizard narrows its later steps: read before the next press.
            if let Some(game) = play.game.as_ref().filter(|_| screens.stack.is_stale()) {
                screens.stack.reread(&game.world.perception());
            }
            if new_settings != **settings {
                **settings = new_settings;
            }
            if new_bindings.0 != bindings.0 {
                **bindings = new_bindings;
            }
            action
        } else {
            continue;
        };
        if let Some(act) = act_of(&action) {
            play.ui.write(Ui::act(act));
        }
        let asked = matches!(action, ScreenAction::LeaveUnpaid(_));
        match action {
            ScreenAction::Stay => {}
            ScreenAction::Close => screens.stack.close(),
            ScreenAction::Act(action) | ScreenAction::LeaveUnpaid(action) => {
                screens.stack.close_acted();
                if let Some(dialog) = play.act(action) {
                    screens.ask(dialog);
                }
                // A screen's action is applied after this step, and the screens left open
                // read the run again after that (`screens::refresh`): until then an object list
                // left open names stacks by positions the action may have changed, so
                // while one is, the rest of this frame's presses are dropped.
                chosen |= screens.stack.shows_objects();
            }
            ScreenAction::Aim(kind) => {
                screens.stack.close();
                play.aim(kind);
            }
            ScreenAction::AimAgain(aim) => {
                screens.stack.close();
                **play.mode = InputMode::Aim(aim);
            }
            ScreenAction::UseAbility(ability) => {
                // From the abilities menu, or from play (its key, the quick repeat).
                screens.stack.close();
                screens.stack.remember_ability(ability);
                if let Some(by) = play.identify_by(ability) {
                    screens.open_identify(by);
                } else {
                    match play.use_ability(ability) {
                        Some(ScreenAction::Open(name)) => screens.open(name),
                        Some(ScreenAction::Dialog(dialog)) => screens.ask(*dialog),
                        _ => {}
                    }
                }
            }
            ScreenAction::Open(name) => screens.open(name),
            ScreenAction::Replace(name) => screens.replace(name),
            ScreenAction::Return(name) => screens.stack.return_to(name),
            ScreenAction::Dialog(dialog) => screens.ask(*dialog),
            ScreenAction::Choose(choice) => {
                choices.write(choice);
                chosen = true;
            }
        }
        // Whatever the press asked of the run, however it was chosen, comes by here.
        if !asked && let Some(dialog) = play.take_back_leaving(queued) {
            screens.ask(dialog);
        }
    }
}

/// What a screen's answer to a key did, as the interface's sounds know it: a screen opened, a
/// screen left, or a row chosen.
fn act_of(action: &ScreenAction) -> Option<UiAct> {
    match action {
        ScreenAction::Stay => None,
        ScreenAction::Close | ScreenAction::Return(_) => Some(UiAct::Back),
        ScreenAction::Open(_) | ScreenAction::Replace(_) | ScreenAction::Dialog(_) => {
            Some(UiAct::Open)
        }
        ScreenAction::Act(_)
        | ScreenAction::LeaveUnpaid(_)
        | ScreenAction::Aim(_)
        | ScreenAction::AimAgain(_)
        | ScreenAction::UseAbility(_)
        | ScreenAction::Choose(_) => Some(UiAct::Choose),
    }
}

/// What gameplay input reads and writes: fields of the client, borrowed for the frame's keys.
pub struct Gameplay<'a> {
    pub args: &'a Args,
    pub game: Option<&'a Tracked<Game>>,
    pub mode: &'a mut Tracked<InputMode>,
    pub last: &'a mut LastTarget,
    pub held: &'a Held,
    pub overlays: &'a mut Tracked<DevOverlays>,
    pub actions: &'a mut Queue<PlayerAction>,
    pub saves: &'a mut Queue<SaveCommand>,
    /// What the interface did, for its sounds.
    pub ui: &'a mut Queue<Ui>,
    /// The UI console's size (columns, rows), whose width lays out the message line's pages
    /// (`--more--`); none before there is a console.
    pub console: Option<(u32, u32)>,
}

impl Gameplay<'_> {
    /// The modifiers held.
    fn mods(&self) -> Mods {
        Mods::held(self.held)
    }

    /// Whether Shift is held.
    fn shift(&self) -> bool {
        self.mods().shift
    }

    /// Applies one key press in play, `last` the ability used last (for the quick repeat).
    /// Returns what it asks of the screens: one to open (`?` help, the pause menu on Esc when no
    /// prompt is open), a dialog, or an ability to use.
    fn press(
        &mut self,
        key: &KeyInput,
        bindings: &Bindings,
        last: Option<Ability>,
    ) -> Option<ScreenAction> {
        // No run, no play keys.
        self.game.as_ref()?;
        if !key.repeat
            && let Some(done) = self.fixed_key(key, bindings)
        {
            return done;
        }
        let mods = self.mods();
        let Some(command) = command_in(**self.mode, key, mods, bindings) else {
            // A key nothing took is silent.
            self.dev_key(key, mods);
            return None;
        };
        // Held keys repeat only for movement and waiting (searching), and the aiming cursor's
        // moves.
        let moves = matches!(command, KeyCommand::Move(_) | KeyCommand::Wait);
        if key.repeat && !moves {
            return None;
        }
        let (next, open) = match **self.mode {
            InputMode::Normal | InputMode::Point(_) => self.play(command, key.repeat, last)?,
            InputMode::More(page) => {
                let next = self.more(page, command, bindings)?;
                if next != InputMode::More(page) {
                    self.ui.write(Ui::act(UiAct::More));
                }
                (next, None)
            }
            InputMode::Aim(aim) => self.aiming(aim, command)?,
            InputMode::Look(at) => (self.looking(at, command)?, None),
            InputMode::Way(ask) => self.way(ask, command)?,
            InputMode::Go(_) => self.going(command)?,
            // Any other command (Esc, or `R` again) cancels the rest prompt.
            InputMode::Rest => (InputMode::Normal, None),
        };
        if **self.mode != next {
            **self.mode = next;
        }
        open
    }

    /// A click on the map at `at`: an aim looses there, a prompt for a way takes the way of a
    /// cell beside the player, and otherwise a cell beside them is a step and one further off is
    /// walked to, but for a foe's.
    fn click(&mut self, at: Pos) -> Option<ScreenAction> {
        let view = self.game?.world.perception();
        let me = view.viewer();
        let step = (Dir::ALL.into_iter().find(|&dir| me.step(dir) == at)).map(KeyCommand::Move);
        let (next, open) = match (**self.mode, step) {
            (InputMode::Aim(aim), _) => return self.release(Aim { at, ..aim }),
            (InputMode::Way(ask), Some(step)) => self.way(ask, step)?,
            (InputMode::Way(_) | InputMode::Rest | InputMode::More(_), _) => return None,
            (_, Some(step)) => self.play(step, false, None)?,
            (_, None) => {
                if at != me && !foe_at(&view, at) {
                    self.walk_to(at);
                }
                return None;
            }
        };
        **self.mode = next;
        open
    }

    /// The question before the action asked for behind the first `queued`, if there is one and it
    /// could carry the player out of a shop they owe ([`carried_out_dialog`]): the action is
    /// taken back until it is answered.
    fn take_back_leaving(&mut self, queued: usize) -> Option<Dialog> {
        let PlayerAction(action) = self.actions.read().nth(queued)?;
        let game = self.game.as_ref()?;
        let dialog = carried_out_dialog(&game.world.perception(), action)?;
        self.actions.truncate(queued);
        Some(dialog)
    }

    /// Asks the simulation to apply `action`, chosen on a screen. Dropping in a shop what it
    /// would buy asks first whether to sell: the dialog is returned instead.
    fn act(&mut self, action: Action) -> Option<Dialog> {
        if let (Action::Drop(letters), Some(game)) = (&action, &self.game)
            && let Some(dialog) = sale_dialog(&game.world.perception(), letters)
        {
            return Some(dialog);
        }
        // The stack is chosen; two kept beasts beside the player: on which is asked next.
        if let (Action::Give { item, ally: None }, Some(game)) = (&action, &self.game)
            && game.world.perception().kept_beside().len() > 1
        {
            **self.mode = InputMode::Way(Ask::Give(*item));
            return None;
        }
        // The rig is chosen (Rig a trap's list): the way is asked next.
        if let (Action::Rig { rig, dir: None }, Some(game)) = (&action, &self.game)
            && let Some(rig) = game.world.content().rigs().id(rig)
        {
            **self.mode = InputMode::Way(Ask::Rig(rig));
            return None;
        }
        self.actions.write(PlayerAction(action));
        None
    }

    /// What `ability` identifies with on a stack the player carries, when they can use it now
    /// (the Identify spell, Merchant's eye): the identify list asks which stack.
    fn identify_by(&self, ability: Ability) -> Option<IdentifyBy> {
        let game = self.game.as_ref()?;
        let by = match ability {
            Ability::Spell(spell) => IdentifyBy::Spell(spell),
            Ability::MerchantsEye => IdentifyBy::MerchantsEye,
            _ => return None,
        };
        let usable = (game.world.perception().abilities().iter())
            .any(|own| own.ability == ability && own.unavailable.is_none());
        let identifies =
            ability.aim(game.world.content()) == ability::Aim::Item(ItemList::Identify);
        (usable && identifies).then_some(by)
    }

    /// Uses `ability`: asks for what it needs (a direction in the message line, a cell in the
    /// aiming mode, an item from the list returned to open), then applies its action. One the
    /// player cannot use now is applied at once all the same, so the rules say why, taking no
    /// time (picking a lock with none beside them). One that treats an ailment (Heal) asks which in
    /// the dialog, returned to open, when there are several.
    fn use_ability(&mut self, ability: Ability) -> Option<ScreenAction> {
        let game = self.game.as_ref()?;
        let usable = (game.world.perception().abilities().iter())
            .any(|own| own.ability == ability && own.unavailable.is_none());
        let content = game.world.content().clone();
        match (usable, ability.aim(&content)) {
            (true, ability::Aim::Direction) => {
                **self.mode = self.beside(Beside::Use(ability));
            }
            (true, ability::Aim::Cell | ability::Aim::Corpse) => {
                self.aim(AimKind::Ability(ability));
            }
            // The list the ability names asks which stack (the identify list opens for the
            // ability used, `identify_by`, before this).
            (true, ability::Aim::Item(list)) => {
                return ObjectList::screen_of(list).map(ScreenAction::Open);
            }
            (true, ability::Aim::Nothing) => {
                // The rite that would turn a town asks first (`rite_dialog`).
                if let Some(dialog) = rite_dialog(&game.world.perception(), ability) {
                    return Some(dialog.into());
                }
                if let Some(action) = ability.action(&content, None) {
                    self.actions.write(PlayerAction(action));
                }
            }
            // The rig list asks which trap, then the way (Rig a trap).
            (true, ability::Aim::Rig) => return Some(ScreenAction::Open(ScreenName::Rig)),
            // The scribe list asks which spell (Scribe).
            (true, ability::Aim::Spell) => return Some(ScreenAction::Open(ScreenName::Scribe)),
            // A profession's row opens its recipes.
            (true, ability::Aim::Recipes) => {
                if let Ability::Profession(skill) = ability {
                    return Some(ScreenAction::Open(ScreenName::Profession(skill)));
                }
            }
            (true, ability::Aim::Ailment) => {
                let view = game.world.perception();
                let ailments = view.own_ailments();
                // Two kept beasts beside the player (a companion and a familiar), one of them in
                // need: which is asked first, by the way to it (the owner).
                if ability == Ability::Heal && tend_way(view.kept_beside(), &ailments) {
                    **self.mode = InputMode::Way(Ask::Tend);
                    return None;
                }
                if ailments.len() > 1 {
                    return Some(treat_dialog(&ailments).into());
                }
                let one = ailments.into_iter().next().map(|a| a.action);
                if let Some(action) = one.or_else(|| ability.action(&content, None)) {
                    self.actions.write(PlayerAction(action));
                }
            }
            // Toward a known wall, if any, so nobody unseen is struck by mistake.
            (false, _) => {
                let view = game.world.perception();
                let here = view.viewer();
                let action = (ability.action(&content, Some(view.blank_way())))
                    .or_else(|| ability.action_at(&content, here))
                    .or_else(|| ability.action_on(&content, 0));
                if let Some(action) = action {
                    self.actions.write(PlayerAction(action));
                }
            }
        }
        None
    }

    /// A command or an ability that acts on something beside the player (
    /// [`ascmearc_simulation::beside`]): with nothing there, its action toward a blank way, so the
    /// rules say why, taking no time; with one thing, its action toward it at once; with
    /// several, the mode that asks which way. Kick never comes here.
    fn beside(&mut self, what: Beside) -> InputMode {
        let Some(game) = &self.game else {
            return InputMode::Normal;
        };
        let view = game.world.perception();
        let dir = match view.way(what) {
            Some(Way::Refuse(dir) | Way::Act(dir)) => dir,
            Some(Way::Ask) | None => return InputMode::Way(Ask::Beside(what)),
        };
        if let Some(action) = what.action(game.world.content(), dir) {
            self.actions.write(PlayerAction(action));
        }
        InputMode::Normal
    }

    /// Heal on the patient the way `dir` (the player with none), once the way is asked
    /// ([`tend_way`]): its one ailment at once, the choice of several in the dialog (returned to
    /// open), or, with none, the bare action, so the rules say why.
    fn tend(&mut self, dir: Option<Dir>) -> Option<ScreenAction> {
        let game = self.game.as_ref()?;
        let ailments: Vec<_> = (game.world.perception().own_ailments().into_iter())
            .filter(|a| matches!(a.action, Action::Heal { ally, .. } if ally == dir))
            .collect();
        if ailments.len() > 1 {
            return Some(treat_dialog(&ailments).into());
        }
        let action = (ailments.into_iter().next()).map_or(
            Action::Heal {
                what: None,
                ally: dir,
            },
            |a| a.action,
        );
        self.actions.write(PlayerAction(action));
        None
    }

    /// Starts aiming `kind` (a throw or a scroll chosen on a screen).
    fn aim(&mut self, kind: AimKind) {
        if let Some(game) = &self.game {
            let aim = Aim::start(kind, &game.world.perception(), self.last);
            **self.mode = InputMode::Aim(aim);
        }
    }

    /// Looses what `aim` aims at its cursor; a burst that may catch the player (a scroll of
    /// fireball read too close) asks first, in the dialog, which is returned to open.
    fn release(&mut self, aim: Aim) -> Option<ScreenAction> {
        let dialog = (self.game.as_ref()).and_then(|g| burst_dialog(&g.world.perception(), aim));
        let Some(dialog) = dialog else {
            self.loose(aim);
            return None;
        };
        if let Some(game) = &self.game {
            self.last.remember(&game.world.perception(), aim);
        }
        **self.mode = InputMode::Normal;
        Some(dialog.into())
    }

    /// The fixed keys of the rest prompt, the go menu, look mode, and aiming
    /// (`settings::fixed`), read before the bindings: what the press did, if it was one of them
    /// (a key aiming's own rebindable command has goes on to the bindings, and so does a movement
    /// key in the go menu, `l` for one who moves by letters).
    fn fixed_key(&mut self, key: &KeyInput, bindings: &Bindings) -> Option<Option<ScreenAction>> {
        let mods = self.mods();
        match **self.mode {
            InputMode::Rest => {
                let rest = fixed::read(key, mods, |_| None, fixed::rest)?;
                self.actions.write(PlayerAction(Action::Rest(rest)));
                **self.mode = InputMode::Normal;
                Some(None)
            }
            InputMode::Aim(aim) => {
                let own = |k: &KeyBinding| bindings.owner_in(Context::Aim, k).map(|_| None);
                match fixed::read(key, mods, own, |k| fixed::aim(k).map(Some))?? {
                    AimKey::Loose => Some(self.release(aim)),
                    AimKey::NextTarget => {
                        let game = self.game.as_ref()?;
                        let next = aim.cycle(&game.world.perception(), !self.shift());
                        **self.mode = InputMode::Aim(next);
                        Some(None)
                    }
                }
            }
            InputMode::Go(place) => {
                let own = |k: &KeyBinding| {
                    (bindings.owner_in(Context::Play, k))
                        .filter(|c| matches!(c, KeyCommand::Move(_)))
                        .map(|_| None)
                };
                match fixed::read(key, mods, own, |k| fixed::go(k).map(Some))?? {
                    GoKey::Walk => self.walk_to(place?.at),
                    GoKey::NextPlace => {
                        let places = self.game.as_ref()?.world.perception().places();
                        **self.mode = InputMode::Go(next_of(&places, place, !self.shift()));
                    }
                    GoKey::Look => {
                        let here = self.game.as_ref()?.world.player_pos();
                        **self.mode = InputMode::Look(place.map_or(here, |place| place.at));
                    }
                }
                Some(None)
            }
            InputMode::Look(at) => {
                match fixed::read(key, mods, |_| None, fixed::go)? {
                    GoKey::Walk => self.walk_to(at),
                    GoKey::NextPlace => {
                        let all = interests(&self.game.as_ref()?.world.perception());
                        let next = next_of(&all, Some(at), !self.shift()).unwrap_or(at);
                        **self.mode = InputMode::Look(next);
                    }
                    // Its own key, as bound, leaves (`Gameplay::looking`).
                    GoKey::Look => return None,
                }
                Some(None)
            }
            _ => None,
        }
    }

    /// Asks the simulation to run to `at`, and goes back to play.
    fn walk_to(&mut self, at: Pos) {
        self.actions.write(PlayerAction(Action::RunTo(at)));
        **self.mode = InputMode::Normal;
    }

    /// Looses the missile `aim` aims, remembering its target for the next shot.
    fn loose(&mut self, aim: Aim) {
        let Some(game) = &self.game else { return };
        self.last.remember(&game.world.perception(), aim);
        if let Some(action) = aim.action(game.world.content()) {
            self.actions.write(PlayerAction(action));
        }
        **self.mode = InputMode::Normal;
    }
}

/// Dev (`--fire`): the mode a run starts in when the command line asks for one, aiming what is
/// ready, as `t` would (a shot of nothing, with nothing ready), so captures show the targeting
/// line; (`--look X,Y`) in look mode with the cursor there.
pub(crate) fn mode_at_startup(args: &Args, game: Option<&Game>) -> Option<InputMode> {
    let game = game?;
    if let Some(at) = args.look {
        return Some(InputMode::Look(at));
    }
    args.fire.then(|| {
        let view = game.world.perception();
        let kind = AimKind::readied(&view).unwrap_or(AimKind::Fire);
        InputMode::Aim(Aim::start(kind, &view, &LastTarget::default()))
    })
}

/// Dev (`--keys`): presses the keys as if typed, once the run (and the screens) have started, so
/// captures show what they open.
pub(crate) fn press_keys_at_startup(args: &Args, presses: &mut FrameInput) {
    let Some(keys) = &args.keys else {
        return;
    };
    presses
        .0
        .extend(keys.0.iter().filter_map(|key| pointer::key_named(key)));
}

/// The command a key press stands for in input mode `mode`: `--more--`'s keys and aiming's
/// before play's, which the other modes read alone. The fixed keys of the rest prompt and of
/// aiming are read before this, the developer keys after it ([`Gameplay::press`]).
fn command_in(
    mode: InputMode,
    key: &KeyInput,
    mods: Mods,
    bindings: &Bindings,
) -> Option<KeyCommand> {
    let own = match mode {
        InputMode::Aim(_) => Some(Context::Aim),
        InputMode::More(_) => Some(Context::More),
        InputMode::Rest
        | InputMode::Normal
        | InputMode::Point(_)
        | InputMode::Way(_)
        | InputMode::Go(_)
        | InputMode::Look(_) => None,
    };
    (own.and_then(|context| bindings.lookup_in(context, key, mods)))
        .or_else(|| bindings.lookup(key, mods))
}

/// Whether Heal asks which way first: more than one kept beast beside the player (`ways`), and
/// something to treat on one of them among `ailments` (the owner:
/// "need to select direction if both adjacent"). One kept beast beside needs no asking.
pub(crate) fn tend_way(ways: &[Dir], ailments: &[ascmearc_simulation::heal::OwnAilment]) -> bool {
    ways.len() > 1
        && (ailments.iter())
            .any(|a| matches!(a.action, Action::Heal { ally: Some(d), .. } if ways.contains(&d)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::Key;
    use ascmearc_simulation::Rest;

    fn ailment(ally: Option<Dir>) -> ascmearc_simulation::heal::OwnAilment {
        ascmearc_simulation::heal::OwnAilment {
            name: ascmearc_simulation::msg::health::TREAT_OWN.into(),
            action: Action::Heal { what: None, ally },
        }
    }

    #[test]
    fn heal_asks_the_way_only_with_two_kept_beasts_beside_and_something_to_treat_on_one() {
        let two = [Dir::E, Dir::S];
        // Two kept beasts, one hurt: asked.
        assert!(tend_way(&two, &[ailment(Some(Dir::E))]));
        // ... and with the player's own among the rows.
        assert!(tend_way(&two, &[ailment(None), ailment(Some(Dir::S))]));
        // One beside: no asking.
        assert!(!tend_way(&[Dir::E], &[ailment(Some(Dir::E))]));
        // Nothing on either (the player's own, a summon's the other way): no asking.
        assert!(!tend_way(&two, &[ailment(None)]));
        assert!(!tend_way(&two, &[ailment(Some(Dir::W))]));
        assert!(!tend_way(&[], &[]));
    }

    fn press(code: KeyCode, text: &str) -> KeyInput {
        KeyInput {
            key_code: code,
            logical_key: if text.is_empty() {
                Key::Unidentified
            } else {
                Key::Character(text.into())
            },
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
        }
    }

    #[test]
    fn modes_read_their_own_context_first() {
        let b = Bindings::default();
        let (d, tab, west) = (
            press(KeyCode::KeyD, "d"),
            press(KeyCode::Tab, ""),
            press(KeyCode::Numpad4, "4"),
        );
        let enter = KeyInput {
            logical_key: Key::Enter,
            ..press(KeyCode::Enter, "")
        };
        let aim = InputMode::Aim(Aim::start(
            AimKind::Fire,
            &ascmearc_simulation::World::new(
                crate::test_support::CONTENT.clone(),
                "showcase",
                None,
            )
            .unwrap()
            .perception(),
            &LastTarget::default(),
        ));
        let read = |mode, key: &KeyInput| command_in(mode, key, Mods::NONE, &b);
        assert_eq!(read(InputMode::Normal, &d), Some(KeyCommand::Drop));
        // The rest prompt's and aiming's fixed keys are read before this (`fixed_key`).
        let rest = fixed::read(&d, Mods::NONE, |_| None, fixed::rest);
        assert_eq!(rest, Some(Rest::Dawn));
        let next = fixed::read(&tab, Mods::NONE, |_| None, fixed::aim);
        assert_eq!(next, Some(AimKey::NextTarget));
        let loose = fixed::read(&enter, Mods::NONE, |_| None, fixed::aim);
        assert_eq!(loose, Some(AimKey::Loose));
        assert_eq!(read(aim, &west), Some(KeyCommand::Move(Dir::W)));
        assert_eq!(read(InputMode::Normal, &tab), None);
        assert_eq!(read(InputMode::Normal, &enter), None);
        // The developer keys are no command: fixed keys (`input::dev`), read after these.
        let f2 = press(KeyCode::F2, "");
        assert_eq!(read(InputMode::Normal, &f2), None);
        let dev = fixed::read(&f2, Mods::NONE, |_| None, fixed::dev);
        assert_eq!(dev, Some(fixed::DevKey::RevealMap));
    }
}
