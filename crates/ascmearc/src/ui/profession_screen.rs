//! A profession's screen: what its row in the abilities menu ("Woodcraft…") opens. The recipes the
//! player sees (`PerceptionView::recipes`), in the one paged list grouped by the result's item
//! class, the built-in recipes (Cut, Set) first under "Work". A row is the recipe's name and what
//! it takes in words ("a cut gem, about 20 minutes"), never a difficulty or the odds; one that
//! cannot be made now is greyed with its reason in place of what it takes ("no knife"), which the
//! line under the list then gives in full. A letter on the page, or Enter on the `>` row, makes a
//! recipe that can be made: Cut opens its list over this screen, one with a choice the crafting
//! wizard, any other the dialog; a greyed one does nothing. The list keys turn the page; Esc
//! closes it. Every key is the list's own, fixed.

use super::TEXT_DIM;
use super::menu::{ESC_BACK, Panel, Press, truncated};
use super::paged_list::{PagedList, Pressed};
use super::screens::{ScreenAction, ScreenName};
use super::text::{label, profession_screen as T, ui, ui_msg, ui_with};
use crate::render::console::Console;
use ascmearc_simulation::Action;
use ascmearc_simulation::content::{RecipeId, RecipeUse};
use ascmearc_simulation::lang::{Arg, Msg};
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::skills::SkillId;

/// Panel width: room for a recipe's name with what it takes.
const WIDTH: i32 = 76;
/// The name column's least width, the letter included (wider for a longer name).
const NAME_W: i32 = 18;

/// One recipe as the list shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    id: RecipeId,
    /// The recipe's id: what the action names.
    key: String,
    name: String,
    /// What it takes, in words (core's message, rendered as the screen draws).
    takes: Msg,
    /// Why it cannot be made now, in words; `None` when it can.
    why: Option<String>,
    /// The built-in action it runs, if it is one.
    uses: Option<RecipeUse>,
    /// A generic recipe with choices to make: the crafting wizard asks them.
    wizard: bool,
    /// A generic recipe that chooses nothing (a brew) and can be made: the dialog confirms it.
    confirm: bool,
}

#[derive(Debug)]
pub struct ProfessionScreen {
    skill: Option<SkillId>,
    /// The panel's title: "Woodcraft".
    title: String,
    /// By the result's item class; `None` (the built-in recipes, "Work") first.
    recipes: PagedList<Entry>,
}

impl ProfessionScreen {
    /// The list of profession `skill`, read from the player's perception; `skill`
    /// `None` is the first profession there is (`--screen profession`).
    pub fn new(view: &PerceptionView<'_>, skill: Option<SkillId>) -> Self {
        let content = view.content();
        // `--screen profession`: the first profession the player sees recipes of (Jewelcraft's
        // are the trained's alone), else the first.
        let professions = content.recipes().professions();
        let skill = skill.or_else(|| {
            (professions.iter().copied())
                .find(|&s| !view.recipes(s).is_empty())
                .or_else(|| professions.first().copied())
        });
        let Some(skill) = skill else {
            return Self {
                skill,
                title: String::new(),
                recipes: PagedList::empty(),
            };
        };
        let rows = (view.recipes(skill).into_iter())
            .map(|row| {
                let def = content.recipe(row.id);
                let class = (def.result).map(|r| content.object(r.object).class);
                let wizard = !view.craft_steps(row.id).is_empty();
                let entry = Entry {
                    id: row.id,
                    key: def.id.clone(),
                    name: label(content.recipe_phrase(&def.id)),
                    takes: row.takes,
                    why: row.unavailable.map(|why| ui_msg(why.reason(content))),
                    uses: def.uses,
                    wizard,
                    confirm: !wizard && def.uses.is_none() && view.craft_plan(row.id, &[]).is_ok(),
                };
                (class, entry)
            })
            .collect();
        let recipes = PagedList::grouped(rows, |class| match class {
            None => ui(T::WORK),
            Some(class) => label(content.item_class_phrase(class)),
        });
        Self {
            skill: Some(skill),
            title: label(content.skill_phrase(skill)),
            recipes,
        }
    }

    /// The profession shown.
    pub fn skill(&self) -> Option<SkillId> {
        self.skill
    }

    /// The recipe on the `>` row when it chooses nothing and can be made (a brew), with its
    /// (empty) picks: what the confirming dialog asks about.
    pub fn chosen(&self) -> Option<(RecipeId, Vec<Option<usize>>)> {
        let entry = self.recipes.get(self.recipes.cursor())?;
        entry.confirm.then(|| (entry.id, Vec::new()))
    }

    /// The run changed (a recipe made): the rows read again, the cursor where it was.
    pub fn refresh(&mut self, view: &PerceptionView<'_>) {
        let cursor = self.recipes.cursor();
        *self = Self::new(view, self.skill);
        if cursor < self.recipes.iter().count() {
            self.recipes.select(cursor);
        }
    }

    /// Lays the list out for a console of `cols` by `rows`: a page takes the rows the frame, the
    /// margin, the line under the list, the gaps, and the footer leave.
    pub fn fit(&self, _cols: u32, rows: u32) {
        self.recipes.set_room((rows as i32 - 8).max(1) as usize);
    }

    /// Applies a key press: a letter on the page shown, or Enter on the `>` row, makes that
    /// recipe; the list keys move the cursor and turn the page; Esc goes back.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match self.recipes.press(press) {
            Pressed::Close => ScreenAction::Close,
            Pressed::Choose(row) => {
                self.recipes.select(row);
                self.choose(row)
            }
            Pressed::Other => ScreenAction::Stay,
        }
    }

    /// Makes the recipe of list item `row`, if it can be made now; a greyed one does nothing.
    fn choose(&self, row: usize) -> ScreenAction {
        let Some(entry) = self.recipes.get(row).filter(|e| e.why.is_none()) else {
            return ScreenAction::Stay;
        };
        match entry.uses {
            Some(RecipeUse::Cut) => ScreenAction::Open(ScreenName::Cut),
            // The wizard's two steps: the item, then the gem (`world/crafting/set.rs`).
            Some(RecipeUse::Set) => ScreenAction::Open(ScreenName::CraftPick(entry.id)),
            // The wizard asks for the picks, then the dialog; a recipe with none to make
            // is applied at once, the rules saying what comes of it.
            None if entry.wizard => ScreenAction::Open(ScreenName::CraftPick(entry.id)),
            // A brew chooses nothing: the dialog confirms what it uses.
            None if entry.confirm => ScreenAction::Open(ScreenName::CraftConfirm),
            None => ScreenAction::Act(Action::Craft {
                recipe: entry.key.clone(),
                picks: Vec::new(),
            }),
        }
    }

    pub fn draw(&self, console: &mut Console) {
        // Rows: margin, the list, a gap, the line under it, a gap, the footer, the frame.
        self.fit(console.cols(), console.rows());
        let count = self.recipes.tallest().max(1) as i32;
        let title = ui_with(T::TITLE, &[("profession", Arg::text(self.title.as_str()))]);
        let panel = Panel::new(console, &title, WIDTH, count + 7);
        let x = panel.inner_x();
        let right = panel.x + panel.w - 2;
        // The name column fits the longest name ("x - Greater potion of presence") and a gap.
        let longest = (self.recipes.iter())
            .map(|e| e.name.chars().count() as i32)
            .max()
            .unwrap_or(0);
        let name_w = NAME_W.max(longest + 5);
        let none = ui(T::NONE);
        (self.recipes).draw(console, &panel, panel.body(), &none, |console, row| {
            let (entry, y) = (row.item, row.y);
            // Greyed out when it cannot be made now; the reason in place of what it takes says
            // why, so it reads without color too.
            let color = match entry.why {
                Some(_) => TEXT_DIM,
                None => row.color(),
            };
            console.print(x + 2, y, &format!("{} - {}", row.letter, entry.name), color);
            let state_x = x + 2 + name_w;
            let state = (entry.why.clone()).unwrap_or_else(|| ui_msg(entry.takes.clone()));
            // Cut by design: the selected recipe's is in full under the list.
            let room = (right - state_x).max(0) as usize;
            console.print(state_x, y, &truncated(&state, room), TEXT_DIM);
        });
        // Under the list: what the selected recipe takes, in full.
        let under = panel.y + panel.h - 4;
        if let Some(entry) = self.recipes.selected().filter(|_| panel.fits(under)) {
            let text = ui_with(T::TAKES, &[("takes", entry.takes.clone().into())]);
            console.print_in(x, under, &text, TEXT_DIM, panel.inner_w());
        }
        panel.footer(console, &self.recipes.footer(T::VERB, ui(ESC_BACK)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::World;

    #[test]
    fn a_recipe_opens_its_own_screen_and_a_greyed_one_nothing() {
        let world = crate::test_support::jeweller();
        let content = world.content().clone();
        let jewel = content.skill_id("jewelcraft").expect("jewelcraft");
        let mut screen = ProfessionScreen::new(&world.perception(), Some(jewel));
        screen.fit(100, 60);
        let names: Vec<&str> = screen.recipes.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Cut", "Set"]);
        assert_eq!(
            screen.handle(&Press::typed('a')),
            ScreenAction::Open(ScreenName::Cut)
        );
        let set = content.recipes().id("set").expect("set");
        assert_eq!(
            screen.handle(&Press::typed('b')),
            ScreenAction::Open(ScreenName::CraftPick(set))
        );
        // A ranger's arrows, with neither knife nor billet carried.
        let wood = content.skill_id("woodcraft").expect("woodcraft");
        let ranger = "human,ranger".parse().expect("a character");
        let world = World::with_character(content, "showcase", None, Some(&ranger)).expect("world");
        let mut screen = ProfessionScreen::new(&world.perception(), Some(wood));
        screen.fit(100, 60);
        assert_eq!(
            screen.recipes.get(0).and_then(|e| e.why.as_deref()),
            Some("no knife")
        );
        assert_eq!(screen.handle(&Press::typed('a')), ScreenAction::Stay);
    }
}
