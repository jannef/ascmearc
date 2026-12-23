//! Key presses in plain play (`Gameplay::press` with no prompt open): every play command. The
//! developer keys are `input::dev`.

use super::{Ask, Gameplay, InputMode, KeyCommand, Pressed};
use crate::game::PlayerAction;
use crate::ui::step_dialogs::{depart_dialog, step_asks};
use crate::ui::{Aim, AimKind, ScreenAction, ScreenName, quit_dialog};
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::beside::Beside;
use ascmearc_simulation::content::ClassActive;
use ascmearc_simulation::{Action, Dir, Positions};

impl KeyCommand {
    /// What a command that only opens a screen or uses an ability asks of the screens. An
    /// ability's own key (unbound by default) uses it as the menu does.
    fn opens(self) -> Option<ScreenAction> {
        let name = match self {
            KeyCommand::Quit => return Some(quit_dialog(true).into()),
            KeyCommand::ThrowVoice => return Some(ScreenAction::UseAbility(Ability::ThrowVoice)),
            KeyCommand::Disarm => return Some(ScreenAction::UseAbility(Ability::Disarm)),
            KeyCommand::PickLock => return Some(ScreenAction::UseAbility(Ability::PickLock)),
            KeyCommand::Steal => return Some(ScreenAction::UseAbility(Ability::Steal)),
            KeyCommand::Roundhouse => {
                let roundhouse = Ability::Class(ClassActive::Roundhouse);
                return Some(ScreenAction::UseAbility(roundhouse));
            }
            KeyCommand::Throw => ScreenName::Throw,
            KeyCommand::Inventory => ScreenName::Inventory,
            KeyCommand::Equipment => ScreenName::Equipment,
            KeyCommand::Character => ScreenName::Character,
            KeyCommand::Skills => ScreenName::Skills,
            KeyCommand::WeaponSkills => ScreenName::WeaponSkills,
            KeyCommand::Stances => ScreenName::Stances,
            KeyCommand::Talents => ScreenName::Talents,
            KeyCommand::Eat => ScreenName::Eat,
            KeyCommand::Read => ScreenName::Read,
            KeyCommand::Quests => ScreenName::Quests,
            KeyCommand::Messages => ScreenName::Messages,
            KeyCommand::Abilities => ScreenName::Abilities,
            KeyCommand::Help => ScreenName::Help,
            KeyCommand::Cancel => ScreenName::Pause,
            _ => return None,
        };
        Some(ScreenAction::Open(name))
    }
}

impl Gameplay<'_> {
    /// Applies `command` in plain play, `repeat` whether its key is held, `last` the ability
    /// used last (for the quick repeat): the mode next, and what it asks of the screens.
    pub(super) fn play(
        &mut self,
        command: KeyCommand,
        repeat: bool,
        last: Option<Ability>,
    ) -> Option<Pressed> {
        let open = |screen| Some((InputMode::Normal, Some(screen)));
        if let Some(screen) = command.opens() {
            return open(screen);
        }
        let game = self.game?;
        let view = game.world.perception();
        let action = match command {
            KeyCommand::Missile => {
                let kind = if let Some(item) = view.ready_wand().or(view.ready_rod()) {
                    Some(AimKind::Zap(item))
                } else if view.ready_to_fire().is_some() {
                    Some(AimKind::Fire)
                } else {
                    view.ready_to_throw().map(AimKind::Throw)
                };
                if let Some(kind) = kind {
                    return Some((InputMode::Aim(Aim::start(kind, &view, self.last)), None));
                }
                // Nothing ready (or no ammunition): the rules say so, and take no time.
                Action::Fire(view.viewer())
            }
            KeyCommand::Look => return Some((InputMode::Look(game.world.player_pos()), None)),
            KeyCommand::Rest => return Some((InputMode::Rest, None)),
            // What a step asks first, a run's first step asks too: the dialog's answer is a plain
            // step; with nothing to ask, the step or the run. A held key stops there (repeats
            // never open the dialog).
            KeyCommand::Move(dir) | KeyCommand::Run(dir) => match step_asks(&view, dir) {
                Some(_) if repeat => return Some((InputMode::Normal, None)),
                Some(screen) => return open(screen),
                None if command == KeyCommand::Run(dir) => Action::Run(dir),
                None => Action::Move(dir),
            },
            KeyCommand::Wait => Action::Wait,
            KeyCommand::SearchLong => Action::Search(view.content().search().turns),
            KeyCommand::Descend => Action::Descend,
            // On an ending's place, `<` asks first whether to leave the campaign (the dialog's
            // "leave" sends `Action::Depart`); elsewhere it climbs.
            KeyCommand::Ascend => match depart_dialog(&view) {
                Some(dialog) => return open(dialog.into()),
                None => Action::Ascend,
            },
            // One stack is picked up at once; several are chosen from on a screen, a shop's
            // goods left out: with nothing else here, the core opens the barter. With nothing at
            // all, it says so.
            KeyCommand::PickUp => match view.own_pile().as_slice() {
                [] => Action::PickUp(Positions::default()),
                [one] => Action::PickUp(Positions::of([*one])),
                _ => return open(ScreenAction::Open(ScreenName::PickUp)),
            },
            KeyCommand::Drop if view.inventory().is_empty() => Action::Drop(Positions::default()),
            KeyCommand::Drop => return open(ScreenAction::Open(ScreenName::Drop)),
            KeyCommand::MoreAggressive | KeyCommand::MoreDefensive => {
                let now = view.own_stance();
                let next = if command == KeyCommand::MoreAggressive {
                    now.more_aggressive()
                } else {
                    now.more_defensive()
                };
                Action::SetStance(view.content().stances().id(next).to_string())
            }
            // Kick asks always: any way may be kicked; so does the run prefix.
            KeyCommand::Kick => return Some((InputMode::Way(Ask::Kick), None)),
            KeyCommand::RunPrefix => return Some((InputMode::Way(Ask::Run), None)),
            KeyCommand::Open => return Some((self.beside(Beside::Open), None)),
            KeyCommand::Close => return Some((self.beside(Beside::Close), None)),
            // The one creature in view next to the player, at once; among several, ask which way.
            KeyCommand::Chat => return Some((self.beside(Beside::Chat), None)),
            // The ability used last, again; with none yet, the menu to choose one.
            KeyCommand::RepeatAbility => {
                return open(last.map_or(
                    ScreenAction::Open(ScreenName::Abilities),
                    ScreenAction::UseAbility,
                ));
            }
            // A pipe ready: smoked; a light ready (a lantern): its next mode, at once.
            KeyCommand::UseTool if view.ready_pipe().or(view.ready_light()).is_some() => {
                Action::UseTool
            }
            KeyCommand::UseTool if view.dig_refusal().is_none() => {
                return Some((self.beside(Beside::Dig), None));
            }
            // Nothing to dig with, or untrained in Mining: the rules say so ("You have no
            // digging tool ready.").
            KeyCommand::UseTool => Action::Dig(Dir::N),
            // The commands `opens` read, and other contexts' (aiming's, `--more--`'s, the
            // screens'), which `command_in` never finds here.
            _ => return Some((InputMode::Normal, None)),
        };
        self.actions.write(PlayerAction(action));
        Some((InputMode::Normal, None))
    }
}
