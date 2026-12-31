//! The pick of what a scroll made of an item (`crate::ui::parting::on_parting` asks it; the rules
//! are the core's `world/magic/rework.rs`): while the world offers results
//! ([`PerceptionView::offered`]), the one dialog shows each by its name with its affixes beneath,
//! and choosing one keeps it (`Action::Keep`). It must be answered, and is asked again on load. Its
//! words are `assets/lang/en/ui/rework.toml`.

use super::dialog_screen::Dialog;
use super::text::{rework as T, ui, ui_msg, ui_with};
use ascmearc_simulation::action::Action;
use ascmearc_simulation::magic::describe::{self, LineKind};
use ascmearc_simulation::perception::PerceptionView;

/// The dialog asking which result to keep, if any wait.
pub(super) fn dialog(view: &PerceptionView<'_>) -> Option<Dialog> {
    let offered = view.offered()?;
    let what = view.lore().title_phrase(&view.inventory()[offered.item]);
    let ask = Dialog::new(ui(T::TITLE), ui_with(T::TEXT, &[("what", what.into())]));
    let asked = (1..).zip(&offered.made).fold(ask, |ask, (n, made)| {
        let affixes = (describe::lines(made, view.content()).into_iter())
            .filter(|l| matches!(l.kind, LineKind::Affix(_)))
            .map(|l| ui_msg(l.msg));
        let lines: Vec<String> = std::iter::once(ui_msg(view.lore().listed(made)))
            .chain(affixes)
            .collect();
        ask.plain(lines.join("\n"), Action::Keep(n))
    });
    Some(asked.required())
}
