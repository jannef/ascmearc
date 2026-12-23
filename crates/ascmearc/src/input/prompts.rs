//! The prompts' key presses (`Gameplay::press`): `--more--`, aiming, look mode, the go menu, and
//! the way a command or an ability asks for ([`Ask`]). The rest prompt and the others' fixed keys
//! are read before these (`Gameplay::fixed_key`).

use super::{Bindings, Gameplay, InputMode, KeyCommand, Pressed};
use crate::game::PlayerAction;
use crate::ui::text::{r#mod as T, ui, ui_with};
use crate::ui::{Aim, more};
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::beside::Beside;
use ascmearc_simulation::content::{Content, RigId, StairsDir};
use ascmearc_simulation::lang::Arg;
use ascmearc_simulation::perception::Destination;
use ascmearc_simulation::{Action, Dir, Pos};

/// What waits for a way ([`InputMode::Way`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// A command or an ability with several things beside the player to act on.
    Beside(Beside),
    Kick,
    /// Heal, with several kept beasts beside the player (`tend_way`): the one that way, or, at the
    /// wait key, the player themselves.
    Tend,
    /// Give: the way to the kept beast this stack goes on, with more than one beside the player
    /// (the owner; `PerceptionView::kept_beside`).
    Give(usize),
    /// Rig a trap, after the rig list.
    Rig(RigId),
}

impl Ask {
    /// What the message line asks.
    pub(crate) fn prompt(self, bindings: &Bindings) -> String {
        ui(match self {
            Ask::Beside(Beside::Dig) => T::DIG_WAY,
            Ask::Beside(Beside::Chat) => T::TALK_WAY,
            Ask::Beside(Beside::Use(Ability::Disarm)) => T::DISARM_WAY,
            Ask::Beside(Beside::Use(Ability::Listen)) => T::LISTEN_DOOR,
            Ask::Beside(Beside::Use(Ability::Wedge)) => T::WEDGE_DOOR,
            Ask::Beside(_) | Ask::Kick => T::WAY,
            Ask::Tend => match bindings.key_name(KeyCommand::Wait) {
                Some(key) => return ui_with(T::TEND_WAY, &[("own", Arg::text(key))]),
                None => T::TEND_WAY_ESC,
            },
            Ask::Give(_) => T::GIVE_WAY,
            Ask::Rig(_) => T::RIG_WAY,
        })
    }

    /// The action toward `dir`; none for Heal, which may ask on (`Gameplay::way`).
    fn action(self, content: &Content, dir: Dir) -> Option<Action> {
        Some(match self {
            Ask::Beside(what) => return what.action(content, dir),
            Ask::Kick => Action::Kick(dir),
            Ask::Give(item) => Action::Give {
                item,
                ally: Some(dir),
            },
            Ask::Rig(rig) => Action::Rig {
                rig: content.rigs().rig(rig).id.clone(),
                dir: Some(dir),
            },
            Ask::Tend => return None,
        })
    }
}

impl Gameplay<'_> {
    /// `--more--`: the next page of this turn's messages, then play once the last shows;
    /// skipping goes to play at once (the last page shows). Nothing else acts meanwhile.
    pub(super) fn more(
        &self,
        page: usize,
        command: KeyCommand,
        bindings: &Bindings,
    ) -> Option<InputMode> {
        let game = self.game.as_ref()?;
        Some(match command {
            KeyCommand::MoreNext => {
                let cols = self.console.map_or(0, |c| c.0);
                more::advance(page, more::stops(game, cols, bindings))
            }
            KeyCommand::MoreSkip | KeyCommand::Cancel => InputMode::Normal,
            _ => InputMode::More(page),
        })
    }

    /// Aiming `aim`: the cursor's moves and the previous target. The key that started the aim
    /// confirms it, as Enter does (the owner).
    pub(super) fn aiming(&mut self, aim: Aim, command: KeyCommand) -> Option<Pressed> {
        let game = self.game.as_ref()?;
        let next = match command {
            KeyCommand::Move(dir) => InputMode::Aim(aim.step(dir, &game.world.perception())),
            KeyCommand::PrevTarget => InputMode::Aim(aim.cycle(&game.world.perception(), false)),
            _ if aim.confirmed_by(command) => {
                let open = self.release(aim);
                return Some((**self.mode, open));
            }
            KeyCommand::Cancel | KeyCommand::Look => InputMode::Normal,
            _ => InputMode::Aim(aim),
        };
        Some((next, None))
    }

    /// Look mode, the cursor at `at`: moving it, within the level.
    pub(super) fn looking(&self, at: Pos, command: KeyCommand) -> Option<InputMode> {
        let game = self.game.as_ref()?;
        Some(match command {
            KeyCommand::Look | KeyCommand::Cancel => InputMode::Normal,
            KeyCommand::Move(dir) => {
                let view = game.world.perception();
                let to = at.step(dir);
                InputMode::Look(Pos::new(
                    to.x.clamp(0, view.width() - 1),
                    to.y.clamp(0, view.height() - 1),
                ))
            }
            _ => InputMode::Look(at),
        })
    }

    /// The go menu's bound keys (its own are read before, `Gameplay::fixed_key`): a direction or
    /// a stairs key runs at once, any other cancels.
    pub(super) fn going(&mut self, command: KeyCommand) -> Option<Pressed> {
        let way = match command {
            // As `Run(dir)`'s own key would, its first step's dialog and all.
            KeyCommand::Move(dir) => return self.play(KeyCommand::Run(dir), false, None),
            KeyCommand::Ascend => StairsDir::Up,
            KeyCommand::Descend => StairsDir::Down,
            _ => return Some((InputMode::Normal, None)),
        };
        self.actions.write(PlayerAction(Action::RunToStairs(way)));
        Some((InputMode::Normal, None))
    }

    /// The way `ask` waits for: any other key cancels it.
    pub(super) fn way(&mut self, ask: Ask, command: KeyCommand) -> Option<Pressed> {
        let game = self.game.as_ref()?;
        let action = match (ask, command) {
            (Ask::Tend, KeyCommand::Move(dir)) => {
                return Some((InputMode::Normal, self.tend(Some(dir))));
            }
            (Ask::Tend, KeyCommand::Wait) => return Some((InputMode::Normal, self.tend(None))),
            (ask, KeyCommand::Move(dir)) => ask.action(game.world.content(), dir),
            _ => None,
        };
        if let Some(action) = action {
            self.actions.write(PlayerAction(action));
        }
        Some((InputMode::Normal, None))
    }
}

/// The place after `picked` in `places` (before it, not `forward`), round from the last to the
/// first; the first (the last) with none picked, none where there are none.
pub(super) fn next_place(
    places: &[Destination],
    picked: Option<Destination>,
    forward: bool,
) -> Option<Destination> {
    let at = picked.and_then(|picked| places.iter().position(|place| *place == picked));
    let next = match (at, forward) {
        (Some(at), true) => (at + 1) % places.len(),
        (None, true) => 0,
        (Some(at), false) if at > 0 => at - 1,
        (_, false) => places.len().checked_sub(1)?,
    };
    places.get(next).copied()
}
