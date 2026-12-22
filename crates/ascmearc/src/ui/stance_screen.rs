//! The stance menu (`=` in play, `KeyCommand::Stances`): every stance the player knows
//! (`PerceptionView::stances`), in the one paged list: the chosen four (and the frenzy while it
//! holds them), then the martial stances under a header of their own. The one held says so; one
//! that cannot be taken now is greyed, with why beside it (`StanceRefusal::reason`), as the
//! abilities menu greys an ability. A letter on the page, or Enter on the `>` row, takes that
//! stance (`Action::SetStance`); the list keys move the cursor and turn the page; Esc closes it.
//! The keys are the list's own, fixed. `+` and `-` in play stay the quick steps.

use super::TEXT_DIM;
use super::menu::{ESC_BACK, Panel, Press};
use super::paged_list::{PagedList, Pressed};
use super::screens::ScreenAction;
use super::text::{label_in, stance_screen as T, ui, ui_msg_in};
use crate::render::console::Console;
use ascmearc_core::Action;
use ascmearc_core::content::CombatStance;
use ascmearc_core::perception::PerceptionView;

/// Panel width: room for a stance's name and why it cannot be taken.
const WIDTH: i32 = 60;
/// The name column's width.
const NAME: i32 = 20;

/// A stance as the menu shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// Its id: what the action names (`stance:wind`).
    id: String,
    name: String,
    held: bool,
    /// Why it cannot be taken now, if it cannot.
    refused: Option<String>,
}

#[derive(Debug)]
pub struct StanceScreen {
    /// The stances, the martial ones grouped apart (`true`).
    entries: PagedList<Entry, bool>,
}

impl StanceScreen {
    /// The menu, read from the player's perception (`None` outside a run: empty), the cursor
    /// on the stance held.
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let rows = view.map_or_else(Vec::new, |view| {
            let content = view.content();
            (view.stances().into_iter())
                .map(|row| {
                    let martial = matches!(row.stance, CombatStance::Martial(_));
                    let entry = Entry {
                        id: content.stances().id(row.stance).to_string(),
                        name: label_in(content, content.stance_phrase(row.stance)),
                        held: row.held,
                        refused: (row.refused).map(|why| ui_msg_in(content, why.reason())),
                    };
                    (martial, entry)
                })
                .collect()
        });
        let mut entries = PagedList::grouped(rows, |martial| match martial {
            true => ui(T::GROUP_MARTIAL),
            false => ui(T::GROUP_STANCES),
        });
        let held = entries.iter().position(|e| e.held);
        if let Some(held) = held {
            entries.select(held);
        }
        Self { entries }
    }

    /// Lays the list out for a console of `cols` by `rows`: a page takes the rows the frame, the
    /// margin, the gap, and the footer leave.
    pub fn fit(&self, _cols: u32, rows: u32) {
        self.entries.set_room((rows as i32 - 5).max(1) as usize);
    }

    /// Applies a key press: a letter on the page shown, or Enter on the `>` row, takes that
    /// stance (a greyed one stays, the held one closes the menu); the list keys move the cursor
    /// and turn the page; Esc closes it.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match self.entries.press(press) {
            Pressed::Close => ScreenAction::Close,
            Pressed::Choose(row) => self.choose(row),
            Pressed::Other => ScreenAction::Stay,
        }
    }

    /// Takes the stance of list item `row`, unless it is greyed.
    fn choose(&mut self, row: usize) -> ScreenAction {
        self.entries.select(row);
        match self.entries.get(row) {
            Some(entry) if entry.held => ScreenAction::Close,
            Some(entry) if entry.refused.is_none() => {
                ScreenAction::Act(Action::SetStance(entry.id.clone()))
            }
            _ => ScreenAction::Stay,
        }
    }

    pub fn draw(&self, console: &mut Console) {
        // Rows: margin, the list, a gap, the footer, the frame.
        self.fit(console.cols(), console.rows());
        let count = self.entries.tallest().max(1) as i32;
        let panel = Panel::new(console, &ui(T::TITLE), WIDTH, count + 5);
        let x = panel.inner_x();
        (self.entries).draw(console, &panel, panel.body(), "", |console, row| {
            let (entry, y) = (row.item, row.y);
            // Greyed when it cannot be taken; the reason beside it says why, so it reads
            // without color too.
            let color = match entry.refused {
                Some(_) => TEXT_DIM,
                None => row.color(),
            };
            console.print(x + 2, y, &format!("{}  {}", row.letter, entry.name), color);
            let state = match (entry.held, &entry.refused) {
                (true, _) => ui(T::HELD),
                (false, Some(why)) => why.clone(),
                (false, None) => String::new(),
            };
            let state_x = x + 5 + NAME + 2;
            let room = panel.x + panel.w - 2 - state_x;
            console.print_in(state_x, y, &state, TEXT_DIM, room);
        });
        panel.footer(console, &self.entries.footer(T::VERB, ui(ESC_BACK)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::menu::Nav;

    #[test]
    fn outside_a_run_the_menu_is_empty_and_enter_closes_it() {
        let mut screen = StanceScreen::new(None);
        assert!(screen.entries.is_empty());
        let enter = Press {
            nav: Nav::Enter,
            ..Press::typed('\n')
        };
        assert_eq!(screen.handle(&enter), ScreenAction::Close);
    }
}
