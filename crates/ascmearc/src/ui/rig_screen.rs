//! The rig list: what Rig a
//! trap (Disable device's) asks before it is used, opened from the abilities menu. The rigs
//! (`PerceptionView::rigs`), in the one paged list, each row the rig's name, what it takes, and
//! how long it takes at a normal pace in words; one the player lacks something for is greyed,
//! with what is lacking. A letter on the page, or Enter on the `>` row, picks it, and the
//! message line asks the way next ([`Action::Rig`] without a direction, which the input turns
//! into the direction prompt; `rig:tripwire:E`); the list keys turn the page; Esc closes it.
//! The keys are the list's own, fixed.

use super::TEXT_DIM;
use super::menu::{ESC_BACK, Panel, Press};
use super::paged_list::{PagedList, Pressed};
use super::screens::ScreenAction;
use super::text::{rig_screen as T, ui, ui_msg, ui_with};
use crate::render::console::Console;
use ascmearc_core::Action;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::world::RigRow;

/// Panel width: room for a name, what it takes, and the time, or what is lacking.
const WIDTH: i32 = 76;

#[derive(Debug)]
pub struct RigScreen {
    rigs: PagedList<RigRow, ()>,
}

impl RigScreen {
    /// The list, read from the player's perception (`None` outside a run: empty).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let rows = view.map_or_else(Vec::new, |view| {
            (view.rigs().into_iter()).map(|row| ((), row)).collect()
        });
        Self {
            rigs: PagedList::grouped(rows, |()| ui(T::GROUP_TRAPS)),
        }
    }

    /// Lays the list out for a console of `cols` by `rows`: a page takes the rows the frame, the
    /// margin, the gap, and the footer leave.
    pub fn fit(&self, _cols: u32, rows: u32) {
        self.rigs.set_room((rows as i32 - 5).max(1) as usize);
    }

    /// Applies a key press: a letter on the page shown, or Enter on the `>` row, picks that rig
    /// (one the player lacks something for stays greyed); the list keys move the cursor and
    /// turn the page; Esc goes back.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match self.rigs.press(press) {
            Pressed::Close => ScreenAction::Close,
            Pressed::Choose(row) => self.choose(row),
            Pressed::Other => ScreenAction::Stay,
        }
    }

    /// Picks the rig of list item `row`, if nothing is lacking for it.
    fn choose(&self, row: usize) -> ScreenAction {
        match self.rigs.get(row) {
            Some(rig) if rig.lacking.is_none() => ScreenAction::Act(Action::Rig {
                rig: rig.id.clone(),
                dir: None,
            }),
            _ => ScreenAction::Stay,
        }
    }

    pub fn draw(&self, console: &mut Console) {
        // Rows: margin, the list, a gap, the footer, the frame.
        self.fit(console.cols(), console.rows());
        let count = self.rigs.tallest().max(1) as i32;
        let panel = Panel::new(console, &ui(T::TITLE), WIDTH, count + 5);
        let x = panel.inner_x();
        let right = panel.x + panel.w - 3;
        let none = ui(T::NONE);
        (self.rigs).draw(console, &panel, panel.body(), &none, |console, row| {
            let (rig, y) = (row.item, row.y);
            let color = match rig.lacking {
                Some(_) if !row.selected => TEXT_DIM,
                _ => row.color(),
            };
            // `a - Tripwire   up to 3 arrows          about 5 minutes`, or greyed with what is
            // lacking in place of the time.
            console.print(x + 2, y, &format!("{} - {}", row.letter, rig.name), color);
            console.print(x + 18, y, &ui_msg(rig.takes.clone()), color);
            let tail = match &rig.lacking {
                Some(why) => ui_with(T::LACKING, &[("why", why.clone().into())]),
                None => ui_with(T::TIME, &[("time", rig.time.spoken().into())]),
            };
            let tail_x = right - tail.chars().count() as i32;
            console.print(tail_x, y, &tail, TEXT_DIM);
        });
        panel.footer(console, &self.rigs.footer(T::VERB, ui(ESC_BACK)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use ascmearc_core::character::CharacterSpec;

    #[test]
    fn a_letter_picks_its_rig_and_a_lacking_one_stays() {
        let content = crate::test_support::CONTENT.clone();
        let spec: CharacterSpec = "kobold,craftsperson".parse().expect("a character");
        let world = World::with_character(content, "showcase", None, Some(&spec)).expect("world");
        let mut screen = RigScreen::new(Some(&world.perception()));
        screen.fit(100, 60);
        let ids: Vec<&str> = screen.rigs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["tripwire", "stakes", "pitfall"]);
        // No arrows carried: the tripwire stays greyed.
        assert_eq!(screen.handle(&Press::typed('a')), ScreenAction::Stay);
        let nothing = RigScreen::new(None);
        assert!(nothing.rigs.is_empty());
    }
}
