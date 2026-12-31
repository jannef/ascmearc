//! The crafting wizard: what the row of a recipe with a choice opens on a profession's screen (the
//! arrows to set alight; the item and the gem to set in it). One paged list for each choice, in
//! the order the rules give them (`PerceptionView::craft_steps`); a row is a stack as the
//! inventory lists it. The header carries the recipe's name and the running choice ("Set — item:
//! long sword"). A letter on the page, or Enter on the `>` row, picks and goes to the next step.
//! Esc goes back a step, its pick kept (the list opens on it), and closes the wizard from the
//! first. The last pick opens the one dialog (`ScreenName::CraftConfirm`), which asks with what
//! the rules say of the picks; declined, it closes back to the last step; accepted, it applies
//! `Action::Craft` and closes the wizard and the profession's screen beneath, back to the map.
//! Every key is fixed.
//!
//! Its words are `assets/lang/en/ui/craft_pick_screen.toml` (`T::…`, [`super::text`]); the
//! recipe's, the steps', the stacks', and the plan's are core's.

use super::TEXT_DIM;
use super::dialog_screen::Dialog;
use super::menu::{ESC_BACK, Nav, Panel, Press};
use super::paged_list::{PagedList, Pressed};
use super::screens::{ScreenAction, ScreenName};
use super::text::{craft_pick_screen as T, label, ui, ui_msg, ui_with};
use crate::render::console::Console;
use ascmearc_simulation::Action;
use ascmearc_simulation::content::RecipeId;
use ascmearc_simulation::lang::Arg;
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::world::{CraftOption, CraftStep};

/// Panel width: room for a stack's listed name.
const WIDTH: i32 = 64;

/// The dialog the wizard's last pick opens (`ScreenName::CraftConfirm`): "Set a ruby-pommelled
/// long sword? It uses the ruby and takes about 20 minutes.", the profession's verb its title and
/// its yes; the rules' reason, and only Back, when the picks do not hold. Its no closes it, back
/// to the last step.
pub fn craft_dialog(
    view: &PerceptionView<'_>,
    craft: Option<(RecipeId, Vec<Option<usize>>)>,
) -> Dialog {
    let Some((recipe, picks)) = craft else {
        return Dialog::new(ui(T::DIALOG_TITLE), ui(T::DIALOG_NOTHING))
            .cancel(ui(T::DIALOG_BACK), ScreenAction::Close);
    };
    let plan = match view.craft_plan(recipe, &picks) {
        Ok(plan) => plan,
        Err(why) => {
            return Dialog::new(ui(T::DIALOG_TITLE), ui_msg(why))
                .cancel(ui(T::DIALOG_BACK), ScreenAction::Close);
        }
    };
    let verb = super::text::word(plan.verb.clone(), "bare");
    let mut args = vec![
        ("verb", plan.verb),
        ("name", plan.name.into()),
        ("time", plan.time.into()),
    ];
    // A work that uses nothing up (sling stones) says only its time.
    let text = match plan.uses {
        None => T::DIALOG_TAKES,
        Some(what) => {
            args.push(("uses", what.into()));
            T::DIALOG_USES
        }
    };
    let text = ui_with(text, &args);
    let action = Action::Craft {
        recipe: view.content().recipe(recipe).id.clone(),
        picks,
    };
    Dialog::yes_no(&verb, text, &verb, action, ui(T::DIALOG_NOT_NOW))
}

#[derive(Debug)]
pub struct CraftPickScreen {
    recipe: Option<RecipeId>,
    /// The recipe's name: "Flaming arrows".
    name: String,
    steps: Vec<CraftStep>,
    /// The step shown.
    step: usize,
    /// A pick for every step, kept when going back (`None`: not made).
    picks: Vec<Option<usize>>,
    /// Each step's stacks, grouped by item class.
    lists: Vec<PagedList<CraftOption>>,
}

impl CraftPickScreen {
    /// The wizard of `recipe`, read from the player's perception; `recipe`
    /// `None` is the first recipe with a choice (`--screen craft-pick`).
    pub fn new(view: &PerceptionView<'_>, recipe: Option<RecipeId>) -> Self {
        let mut screen = Self {
            recipe,
            name: String::new(),
            steps: Vec::new(),
            step: 0,
            picks: Vec::new(),
            lists: Vec::new(),
        };
        screen.read(view);
        screen
    }

    /// Reads the steps again from `view` (the first recipe with a choice when none is set): on
    /// the first step, no pick made.
    fn read(&mut self, view: &PerceptionView<'_>) {
        let content = view.content();
        let recipes = content.recipes();
        let recipe = self.recipe.or_else(|| {
            let generic = (recipes.list.iter().enumerate()).filter(|(_, r)| r.result.is_some());
            generic
                .map(|(i, _)| RecipeId(i as u16))
                .find(|&id| !view.craft_steps(id).is_empty())
        });
        let Some(recipe) = recipe else {
            return;
        };
        self.recipe = Some(recipe);
        self.name = label(content.recipe_phrase(&content.recipe(recipe).id));
        self.steps = view.craft_steps(recipe);
        self.picks = vec![None; self.steps.len()];
        self.step = 0;
        self.lists = (0..self.steps.len())
            .map(|i| self.list_of(view, i))
            .collect();
    }

    /// The pack changed (the work done): when the steps differ, the wizard starts over on them.
    pub fn refresh(&mut self, view: &PerceptionView<'_>) {
        let Some(recipe) = self.recipe else {
            return;
        };
        if view.craft_steps(recipe) != self.steps {
            self.read(view);
        }
    }

    /// The list of the step shown.
    fn list(&self) -> &PagedList<CraftOption> {
        &self.lists[self.step.min(self.lists.len().saturating_sub(1))]
    }

    /// The list of step `step`'s stacks, grouped by their item class.
    fn list_of(&self, view: &PerceptionView<'_>, step: usize) -> PagedList<CraftOption> {
        let Some(step) = self.steps.get(step) else {
            return PagedList::empty();
        };
        let content = view.content();
        let pack = view.inventory();
        let items = (step.options.iter())
            .filter_map(|o| Some((content.object(pack.get(o.at)?.object).class, o.clone())))
            .collect();
        PagedList::new(items, content)
    }

    /// The recipe the wizard makes, and the picks so far, in step order (the dialog's).
    pub fn chosen(&self) -> Option<(RecipeId, Vec<Option<usize>>)> {
        Some((self.recipe?, self.picks.clone()))
    }

    /// Lays the list out for a console of `cols` by `rows`: the frame, the margin, the header,
    /// the gaps, and the footer leave the rest to a page.
    pub fn fit(&self, _cols: u32, rows: u32) {
        for list in &self.lists {
            list.set_room((rows as i32 - 9).max(1) as usize);
        }
    }

    /// Applies a key press (the module docs).
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        if press.nav == Nav::Back {
            if self.step == 0 {
                return ScreenAction::Close;
            }
            self.go_to(self.step - 1);
            return ScreenAction::Stay;
        }
        if self.steps.is_empty() {
            return match press.nav {
                Nav::Enter => ScreenAction::Close,
                _ => ScreenAction::Stay,
            };
        }
        match self.lists[self.step].press(press) {
            Pressed::Choose(row) => self.pick(row),
            Pressed::Close | Pressed::Other => ScreenAction::Stay,
        }
    }

    /// Picks list item `row` and goes on: to the next step, or after the last to the dialog.
    fn pick(&mut self, row: usize) -> ScreenAction {
        let Some(at) = self.list().get(row).map(|o| o.at) else {
            return ScreenAction::Stay;
        };
        self.picks[self.step] = Some(at);
        if self.step + 1 < self.steps.len() {
            self.go_to(self.step + 1);
            return ScreenAction::Stay;
        }
        ScreenAction::Open(ScreenName::CraftConfirm)
    }

    /// Shows step `step`, the cursor on its pick if it has one.
    fn go_to(&mut self, step: usize) {
        self.step = step;
        let list = &mut self.lists[step];
        let row = (self.picks[step]).and_then(|at| list.iter().position(|o| o.at == at));
        if let Some(row) = row {
            list.select(row);
        }
    }

    pub fn draw(&self, console: &mut Console) {
        self.fit(console.cols(), console.rows());
        let count = self.list().tallest().max(1) as i32;
        let Some(step) = self.steps.get(self.step) else {
            let panel = Panel::new(console, &ui(T::TITLE_EMPTY), WIDTH, 6);
            let none = ui(T::NOTHING_TO_CHOOSE);
            console.print_in(
                panel.inner_x(),
                panel.y + 2,
                &none,
                TEXT_DIM,
                panel.inner_w(),
            );
            panel.footer(console, &ui(ESC_BACK));
            return;
        };
        let name = || ("name", Arg::text(self.name.clone()));
        let label = ("label", Arg::from(step.label.clone()));
        let title = ui_with(T::TITLE_STEP, &[name(), label]);
        let panel = Panel::new(console, &title, WIDTH, count + 8);
        let x = panel.inner_x();
        // The running choice: every step before the one shown.
        let chosen: Vec<String> = (self.steps.iter().zip(&self.picks))
            .take(self.step)
            .map(|(s, pick)| {
                let what = (pick.and_then(|at| s.options.iter().find(|o| o.at == at)))
                    .map_or("—".to_string(), |o| o.short.clone());
                let args = [("label", s.label.clone().into()), ("what", Arg::text(what))];
                ui_with(T::CHOSEN_STEP, &args)
            })
            .collect();
        let header = match chosen.is_empty() {
            true => self.name.clone(),
            false => ui_with(
                T::HEADER_CHOSEN,
                &[name(), ("chosen", Arg::text(chosen.join(", ")))],
            ),
        };
        let header: String = header
            .chars()
            .take(panel.inner_w().max(0) as usize)
            .collect();
        console.print(x, panel.y + 2, &header, TEXT_DIM);
        let (list, ys) = (self.list(), panel.y + 4..panel.body().end);
        list.draw_with(console, &panel, ys, &ui(T::EMPTY), true, |console, row| {
            let name = format!("{} - {}", row.letter, ui_msg(row.item.name.clone()));
            console.print_in(x + 2, row.y, &name, row.color(), panel.inner_w() - 2);
        });
        let hints = [list.choose(T::VERB), list.hint(), Some(ui(ESC_BACK))];
        let hints: Vec<String> = hints.into_iter().flatten().collect();
        panel.footer(console, &hints.join("   "));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::jeweller;

    #[test]
    fn letters_pick_esc_goes_back_keeping_the_pick_and_the_last_pick_asks() {
        let world = jeweller();
        let view = world.perception();
        let set = view.content().recipes().id("set").expect("set");
        let mut screen = CraftPickScreen::new(&view, Some(set));
        screen.fit(100, 60);
        let short = |s: &CraftPickScreen| s.list().selected().map(|o| o.short.clone());
        assert_eq!(screen.handle(&Press::typed('b')), ScreenAction::Stay);
        assert_eq!(screen.step, 1);
        // Back to the item, the cursor on the second sword; on again.
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Stay);
        assert_eq!(screen.step, 0);
        assert_eq!(
            short(&screen),
            screen.steps[0].options.get(1).map(|o| o.short.clone())
        );
        screen.handle(&Press::nav(Nav::Enter));
        assert_eq!(
            screen.handle(&Press::typed('a')),
            ScreenAction::Open(ScreenName::CraftConfirm)
        );
        let (recipe, picks) = screen.chosen().expect("chosen");
        assert_eq!((recipe, picks.iter().flatten().count()), (set, 2));
        // The dialog names what will be made and how.
        let dialog = craft_dialog(&view, screen.chosen());
        assert_eq!(dialog.title, "Set");
        assert!(
            dialog.text.ends_with("and takes about 20 minutes."),
            "{}",
            dialog.text
        );
        // Esc on the first step closes the wizard.
        let mut screen = CraftPickScreen::new(&view, Some(set));
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Close);
    }
}
