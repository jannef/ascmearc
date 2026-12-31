//! The wizards' quarrel's parting (`docs/dev/world.md` "The quarrel"): while the world
//! holds one pending ([`ascmearc_simulation::perception::PerceptionView::parting`]), the one dialog
//! asks it: the wizard's name, their words, and the rows Leave and Betray `<name>`, each sending
//! `Action::Parting(choice)`. It opens once no screen is up, so the dialogue screen with the
//! wizard's thanks is read and closed first, and on load. It must be answered: Esc does nothing
//! and no info screen opens over it ([`Dialog::required`]). Its words are
//! `assets/lang/en/ui/parting.toml`; the wizard's are the quest's.

use super::dialog_screen::Dialog;
use super::screens::Screens;
use super::text::{parting as T, ui, ui_with};
use crate::client::watch::Seen;
use ascmearc_simulation::action::Action;
use ascmearc_simulation::world::{PartingChoice, PartingView};

/// The dialog asking `view`: its title, its text, and a plain row per choice.
pub(super) fn dialog(view: PartingView) -> Dialog {
    let who = [("who", view.who.into())];
    let ask = Dialog::new(ui_with(T::TITLE, &who), view.text);
    (view.choices.into_iter())
        .fold(ask, |ask, choice| {
            let label = match choice {
                PartingChoice::Leave => ui(T::LEAVE),
                PartingChoice::Betray => ui_with(T::BETRAY, &who),
            };
            ask.plain(label, Action::Parting(choice))
        })
        .required()
}

/// Opens the dialog when a parting is pending, or a scroll's results wait for the pick of one
/// ([`super::rework`]), and no screen is up (the run or the screens just changed); the death screen
/// wins.
pub(crate) fn on_parting(screens: &mut Screens, watch: &mut [Seen; 2]) {
    let Some(game) = screens.game() else { return };
    let run_changed = watch[0].changed(game.revision());
    let screens_changed = watch[1].changed(screens.stack.revision());
    if !(run_changed || screens_changed) {
        return;
    }
    if game.world.run_over() || !screens.stack.is_empty() {
        return;
    }
    let view = game.world.perception();
    let asked = (view.parting().map(dialog)).or_else(|| super::rework::dialog(&view));
    if let Some(asked) = asked {
        screens.ask(asked);
    }
}
