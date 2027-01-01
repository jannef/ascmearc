//! The level-up screen: it opens by itself at the end of the turn in which a level came
//! (`screens::on_level_up`; the death screen wins) and walks that level's choices, one step at a
//! time, skipping steps with nothing to choose: the **skill rolls** (the Skills screen's
//! rows, [`super::skill_rows`], but one at the cap, each with its value and its meter),
//! then a **free pick** of the level's free talent (a dwarf's Sworn foe,
//! `PerceptionView::free_talents`), then the level's
//! **talent** (the talents that may be taken now, grouped by tree). Each step is the one paged list
//! (`paged_list`); a letter, or Enter on the `>` row, is the choice's action (`advance:stealth`,
//! `talent:hardy`), applied at once: the screen closes to apply it and opens again on what is left,
//! so the rules, replays, and dumps see the same steps. A talent with several choices (Weapon
//! focus) lists them in its place first; Esc there returns to the talents.
//!
//! **Nothing is banked**: while a choice is due the screen cannot be left. Esc only says what is
//! left to choose; when the last choice is made it is gone. Several levels gained in one turn
//! are one sequence: the frame names the level whose choices are shown, and the levels after it.
//!
//! **Numbers on the skill-roll step** (the owner, 2026-10-27): each skill shows the dice a
//! roll on it adds (`2d4`; `+1` with no marks), the description below explains
//! them (the marks, what they count for at the value, and the character's affinity for the skill
//! with what gives it), and a line names where the level's rolls come from (class, race, Intelligence, talents). The dice are the rule's own
//! (`ascmearc_simulation::world::skill_roll`), never pre-rolled: the roll is drawn when the skill
//! is chosen. The talent steps stay words. It reads the perception snapshot.

use super::menu::{ESC_BACK, Nav, Panel, Press, truncated, wrap};
use super::paged_list::{PagedList, Pressed};
use super::screens::ScreenAction;
use super::skill_rows::skill_rows;
use super::skills_screen::meter;
use super::text::{label, level_up_screen as T, ui, ui_msg_in, ui_with, word};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_simulation::Action;
use ascmearc_simulation::lang::Arg;
use ascmearc_simulation::msg::character::ROLLS_PASSED_OVER;
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::world::{Affinity, RollCount, SkillRoll};

/// Width of the panel.
const WIDTH: i32 = 76;
/// Rows besides the list: the frame, a margin, a gap, the description (three lines), a gap, the
/// footer, the frame.
const EXTRA: i32 = 9;
/// What the skill-roll step adds: the line naming where the rolls came from and its gap, and a
/// fourth line of description (the dice explained before the skill's own text).
const ROLLS_EXTRA: i32 = 3;

/// What a step chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Skill rolls: a letter rolls one on that skill.
    Rolls,
    /// A free pick, of the level's free talent (a dwarf's Sworn foe).
    Free,
    /// The level's talent pick.
    Talent,
}

/// One row: a skill to roll, a talent to take, or one of a talent's choices.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    name: String,
    /// Beside the name: a skill's value and meter.
    detail: String,
    description: String,
    /// What choosing it does; `None` for a talent whose choices are listed next.
    action: Option<Action>,
    /// A talent's choices (name, action) when it has more than one way to be taken.
    choices: Vec<(String, Action)>,
}

#[derive(Debug)]
pub struct LevelUpScreen {
    /// The frame's title: the level, and what is left of its choices.
    title: String,
    /// The levels after this one that have choices too, in words ("Level 5 next").
    after: Option<String>,
    step: Step,
    /// What is left to choose, in the words Esc says.
    left: String,
    /// On the skill-roll step: where a level's rolls come from ("Each level gives you 3 skill
    /// rolls: 2 from your class, 1 from Intelligence.").
    sources: Option<String>,
    entries: PagedList<Entry>,
    /// A talent's choices, listed in the talents' place: its name and the list.
    choosing: Option<(String, PagedList<Entry>)>,
    /// Why the screen stays: shown in place of the description until the next press.
    notice: Option<String>,
}

impl LevelUpScreen {
    /// The screen for the choices due now (empty with nothing due: the stack does not open it
    /// then).
    pub fn new(view: &PerceptionView<'_>) -> Self {
        let mut screen = Self {
            title: ui(T::TITLE),
            after: None,
            step: Step::Talent,
            left: String::new(),
            sources: None,
            entries: PagedList::empty(),
            choosing: None,
            notice: None,
        };
        let Some(due) = view.due() else {
            return screen;
        };
        let content = view.content();
        screen.step = match () {
            () if due.rolls > 0 => Step::Rolls,
            () if due.free > 0 => Step::Free,
            () => Step::Talent,
        };
        let count = |n: u8| [("n", Arg::Number(i64::from(n)))];
        let mut parts = vec![ui_with(
            T::TITLE_LEVEL,
            &[("level", Arg::Number(i64::from(due.level)))],
        )];
        if due.rolls > 0 {
            parts.push(ui_with(T::TITLE_ROLLS, &count(due.rolls)));
        }
        if due.free > 0 {
            parts.push(ui_with(T::TITLE_FREE, &count(due.free)));
        }
        if due.talents > 0 {
            parts.push(ui_with(T::TITLE_TALENT, &count(due.talents)));
        }
        screen.title = parts.join(" · ");
        let later: Vec<String> = (view.dues().iter().skip(1))
            .map(|d| d.level.to_string())
            .collect();
        screen.after = match later.len() {
            0 => None,
            1 => Some(ui_with(
                T::AFTER_ONE,
                &[("level", Arg::text(later[0].as_str()))],
            )),
            // Many levels at once: the first and the last, so the footer fits.
            n if n > 3 => Some(ui_with(
                T::AFTER_MANY,
                &[
                    ("first", Arg::text(later[0].as_str())),
                    ("last", Arg::text(later[n - 1].as_str())),
                ],
            )),
            _ => Some(ui_with(
                T::AFTER_LIST,
                &[("levels", Arg::text(later.join(", ")))],
            )),
        };
        screen.left = match screen.step {
            Step::Rolls => ui_with(T::LEFT_ROLLS, &count(due.rolls)),
            Step::Free | Step::Talent => ui(T::LEFT_TALENT),
        };
        if screen.step == Step::Rolls {
            screen.sources = roll_sources(view.roll_count());
        } else if due.passed {
            screen.notice = Some(ui_msg_in(content, ROLLS_PASSED_OVER.into()));
        }
        let book = content.talents();
        screen.entries = match screen.step {
            Step::Rolls => PagedList::nested(rolls(view)),
            Step::Free | Step::Talent => {
                let free = (screen.step == Step::Free).then(|| view.free_talents());
                let items = (view.talents().into_iter())
                    .filter(|t| !t.openings.is_empty())
                    .filter(|t| free.as_ref().is_none_or(|free| free.contains(&t.id)))
                    .map(|t| {
                        let def = book.get(t.id);
                        let take = |choice: &Option<String>| Action::Talent {
                            id: def.id.clone(),
                            choice: choice.clone(),
                        };
                        let choices: Vec<(String, Action)> = match t.choice {
                            Some(kind) => (t.openings.iter())
                                .map(|c| {
                                    let id = c.as_deref().unwrap_or_default();
                                    let name = content.choice_phrase(kind, id);
                                    (word(name, kind.listed_form()), take(c))
                                })
                                .collect(),
                            None => Vec::new(),
                        };
                        let (action, choices) = match (choices.len(), t.choice) {
                            (1, _) => (Some(choices[0].1.clone()), Vec::new()),
                            (_, Some(_)) => (None, choices),
                            (_, None) => (Some(take(&None)), Vec::new()),
                        };
                        let name = match &action {
                            Some(Action::Talent {
                                choice: Some(c), ..
                            }) => label(content.talent_arg(t.id, Some(c.as_str()))),
                            _ => label(content.talent_phrase(t.id)),
                        };
                        let entry = Entry {
                            name,
                            detail: String::new(),
                            description: super::text::description("talent", &def.id),
                            action,
                            choices,
                        };
                        (t.tree, entry)
                    })
                    .collect();
                PagedList::grouped(items, |tree| label(content.tree_phrase(tree)))
            }
        };
        screen
    }

    /// The list shown: a talent's choices while they are listed, else the step's.
    fn list(&self) -> &PagedList<Entry> {
        self.choosing
            .as_ref()
            .map_or(&self.entries, |(_, list)| list)
    }

    fn list_mut(&mut self) -> &mut PagedList<Entry> {
        match &mut self.choosing {
            Some((_, list)) => list,
            None => &mut self.entries,
        }
    }

    /// Applies a key press: a letter on the page shown, or Enter on the `>` row, makes that
    /// choice; ↑↓ and the list keys move; Esc leaves a talent's choices, and otherwise only says
    /// what must be chosen first (nothing is banked).
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        self.notice = None;
        if press.nav == Nav::Back {
            match self.choosing.take() {
                Some(_) => {}
                None => self.notice = Some(self.left.clone()),
            }
            return ScreenAction::Stay;
        }
        match self.list_mut().press(press) {
            Pressed::Choose(index) => self.choose(index),
            Pressed::Close | Pressed::Other => ScreenAction::Stay,
        }
    }

    /// Chooses row `index`: its action, or the talent's choices in the talents' place.
    fn choose(&mut self, index: usize) -> ScreenAction {
        self.list_mut().select(index);
        let Some(entry) = self.list().get(index).cloned() else {
            return ScreenAction::Stay;
        };
        if let Some(action) = entry.action {
            return ScreenAction::Act(action);
        }
        // One group, headed by the talent's name.
        let items = (entry.choices.iter())
            .map(|(name, action)| {
                let choice = Entry {
                    name: name.clone(),
                    detail: String::new(),
                    description: entry.description.clone(),
                    action: Some(action.clone()),
                    choices: Vec::new(),
                };
                ((), choice)
            })
            .collect();
        let title = entry.name.clone();
        let list = PagedList::grouped(items, move |_| title.clone());
        self.choosing = Some((entry.name, list));
        ScreenAction::Stay
    }

    /// Rows besides the list ([`EXTRA`], and [`ROLLS_EXTRA`] on the skill-roll step).
    fn extra(&self) -> i32 {
        match self.step {
            Step::Rolls => EXTRA + ROLLS_EXTRA,
            _ => EXTRA,
        }
    }

    /// Lays the list out for a console of `cols` by `rows` (drawing calls it, and the stack
    /// before a press, so a letter names what is drawn).
    pub fn fit(&self, _cols: u32, rows: u32) {
        let room = (rows as i32 - self.extra()).max(1) as usize;
        self.entries.set_room(room);
        if let Some((_, list)) = &self.choosing {
            list.set_room(room);
        }
    }

    pub fn draw(&self, console: &mut Console) {
        self.fit(console.cols(), console.rows());
        let list = self.list();
        let count = list.tallest().max(1) as i32;
        let extra = self.extra();
        let panel = Panel::new(console, &self.title, WIDTH, count + extra);
        let (x, top) = (panel.inner_x(), panel.y + 2);
        let name_w = (list.iter().map(|e| e.name.chars().count()).max()).unwrap_or(0) as i32;
        let none = ui(T::NOTHING);
        list.draw(console, &panel, panel.body(), &none, |console, row| {
            let (entry, y) = (row.item, row.y);
            let name = format!("{}  {}", row.letter, entry.name);
            console.print(x + 2, y, &name, row.color());
            let detail_x = x + 5 + name_w + 2;
            let room = (panel.x + panel.w - 2 - detail_x).max(0) as usize;
            // The start of what a talent does, as room allows.
            let detail = match self.step {
                Step::Rolls => entry.detail.clone(),
                _ if self.choosing.is_some() => String::new(),
                _ => entry.description.clone(),
            };
            let detail = truncated(&detail, room);
            console.print(detail_x, y, detail.trim_end(), TEXT_DIM);
        });
        // Below the list: why the screen stays, else what the selected row is.
        let (text, color) = match (&self.notice, list.selected()) {
            (Some(notice), _) => (notice.clone(), ACCENT),
            (None, Some(entry)) => (entry.description.clone(), TEXT_DIM),
            (None, None) => (String::new(), TEXT_DIM),
        };
        let lines = wrap(&text, panel.inner_w());
        // The skill-roll step: where the rolls came from, and a fourth line of description.
        let (shown, first) = match self.step {
            Step::Rolls => (4, panel.y + panel.h - 7),
            _ => (3, panel.y + panel.h - 6),
        };
        if let Some(sources) = &self.sources {
            let y = first - 2;
            if panel.fits(y) && y >= top + count {
                console.print(x, y, sources, TEXT);
            }
        }
        for (line, y) in lines.iter().take(shown).zip(first..) {
            if panel.fits(y) && y >= top + count {
                console.print(x, y, line, color);
            }
        }
        // Esc's meaning on a talent's choices, else the levels still to come.
        let verb = match self.step {
            Step::Rolls => T::VERB_ROLL,
            _ => T::VERB_CHOOSE,
        };
        let tail = match self.choosing {
            Some(_) => Some(ui(ESC_BACK)),
            None => self.after.clone(),
        };
        panel.footer(console, &list.footer(verb, tail));
    }
}

/// The roll step's rows, each with its path: every skill, weapon skill, style, and spell a roll may
/// go to ([`skill_rows`]), with its value, meter, and dice; a letter spends a roll on it
/// (`advance:stealth`).
fn rolls(view: &PerceptionView<'_>) -> Vec<(Vec<String>, Entry)> {
    (skill_rows(view).into_iter())
        .filter_map(|row| {
            let roll = row.roll?;
            let (value, meter) = (row.value, meter(row.progress));
            let entry = Entry {
                name: format!("{:indent$}{}", "", row.name(), indent = row.indent()),
                detail: format!("{value:>3}  {meter}  {}", roll.dice),
                description: format!("{} {}", explain_roll(&roll), row.description)
                    .trim()
                    .to_string(),
                action: Some(Action::Advance(row.id)),
                choices: Vec::new(),
            };
            Some((row.path, entry))
        })
        .collect()
}

/// The line naming where a level's skill rolls come from: "3 skill rolls a level: base 2,
/// Intelligence 1"; `None` when a level gives none.
fn roll_sources(count: RollCount) -> Option<String> {
    let total = count.total();
    if total == 0 {
        return None;
    }
    let parts: Vec<String> = [
        (T::SOURCE_BASE, count.base),
        (T::SOURCE_RACE, count.race),
        (T::SOURCE_INTELLIGENCE, count.intelligence),
        (T::SOURCE_TALENTS, count.talents),
    ]
    .into_iter()
    .filter(|&(_, n)| n > 0)
    .map(|(from, n)| {
        let args = [
            ("source", Arg::text(ui(from))),
            ("n", Arg::Number(i64::from(n))),
        ];
        ui_with(T::SOURCE, &args)
    })
    .collect();
    let args = [
        ("total", Arg::Number(i64::from(total))),
        ("from", Arg::text(parts.join(", "))),
    ];
    Some(ui_with(T::SOURCES, &args))
}

/// The dice explained, before the skill's own description: "Rolls 2d4: its 37 marks count as 28 at
/// this value. Affinity +5 (class +4, race +1)."
fn explain_roll(roll: &SkillRoll) -> String {
    let args = [
        ("dice", Arg::text(roll.dice.to_string())),
        ("counted", Arg::Number(i64::from(roll.counted))),
        ("marks", Arg::Number(i64::from(roll.marks))),
    ];
    let rolls = match roll.marks {
        0 => ui(T::EXPLAIN_ONE),
        _ => ui_with(T::EXPLAIN, &args),
    };
    match explain_affinity(&roll.affinity) {
        Some(affinity) => format!("{rolls} {affinity}"),
        None => rolls,
    }
}

/// How easily the skill is learnt, and what makes it so; `None` where nothing does.
fn explain_affinity(affinity: &Affinity) -> Option<String> {
    let signed = |n: i32| Arg::text(format!("{n:+}").replace('-', "\u{2212}"));
    let parts: Vec<String> = [
        (T::AFFINITY_CLASS, affinity.class),
        (T::AFFINITY_RACE, affinity.race),
        (T::AFFINITY_SIGN, affinity.sign),
    ]
    .into_iter()
    .filter(|&(_, n)| n != 0)
    .map(|(from, n)| ui_with(from, &[("n", signed(n))]))
    .collect();
    let text = match affinity.total() == affinity.sum() {
        true => T::AFFINITY,
        false => T::AFFINITY_HELD,
    };
    let args = [
        ("total", signed(affinity.total())),
        ("from", Arg::text(parts.join(", "))),
    ];
    (!parts.is_empty()).then(|| ui_with(text, &args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::World;
    use ascmearc_simulation::action::parse_actions;

    /// A human warrior of the showcase brought to level 3 (skill rolls and a talent due).
    fn start() -> World {
        let content = crate::test_support::CONTENT.clone();
        let spec = "human,warrior".parse().expect("a character");
        World::start_run(content, "showcase", Some(1), Some(&spec), None, true).expect("world")
    }

    /// `world` with the experience of level 3.
    fn risen(mut world: World) -> World {
        for action in parse_actions("xp:691").expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn levelled() -> World {
        risen(start())
    }

    fn text(screen: &LevelUpScreen) -> String {
        let mut console = Console::default();
        console.resize(80, 40);
        screen.draw(&mut console);
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Spends the rolls due now with `action`.
    fn spend_rolls(world: &mut World, action: &Action) {
        while world.due().is_some_and(|d| d.rolls > 0) {
            world.apply(action);
        }
    }

    #[test]
    fn rolls_come_first_then_the_talent_and_esc_never_leaves() {
        let mut world = levelled();
        // Levels 2 and 3 at once: level 2's rolls first, level 3 named as next.
        let due = world.due().expect("choices due");
        assert_eq!((due.level, due.talents), (2, 0), "{due:?}");
        assert!(due.rolls > 0);
        let mut screen = LevelUpScreen::new(&world.perception());
        assert_eq!(screen.step, Step::Rolls);
        assert_eq!(screen.after.as_deref(), Some("Level 3 next"));
        let drawn = text(&screen);
        assert!(drawn.contains("Level 2 · Skill rolls"), "{drawn}");
        assert!(drawn.contains("Athletics"), "{drawn}");
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Stay);
        assert!(text(&screen).contains("skill rolls to spend"));
        // A letter rolls on its skill: the action, which the stack closes the screen to apply.
        let ScreenAction::Act(action) = screen.handle(&Press::typed('a')) else {
            panic!("a roll");
        };
        assert!(matches!(action, Action::Advance(_)), "{action:?}");
        spend_rolls(&mut world, &action);
        assert_eq!(world.due().map(|d| d.level), Some(3));
        spend_rolls(&mut world, &action);
        let screen = LevelUpScreen::new(&world.perception());
        assert_eq!(screen.step, Step::Talent);
        assert_eq!(screen.after, None);
        let drawn = text(&screen);
        assert!(drawn.contains("Level 3 · Talent 1"), "{drawn}");
        assert!(drawn.contains("Vigour"), "{drawn}");
        assert!(
            !drawn.contains("Fast healer"),
            "not met, so not listed: {drawn}"
        );
    }

    /// A warrior risen to levels 2 and 3 with all they have at the cap, but Athletics `below` it.
    fn mastered(below: u8) -> World {
        let world = start();
        let content = world.content().clone();
        let athletics = content
            .skill_id("athletics")
            .expect("athletics")
            .0
            .to_string();
        let mut state = serde_json::to_value(world.state()).expect("the state");
        let player = world.player_id().0.to_string();
        let me = &mut state["actors"][player.as_str()];
        let most = content.skill_rolls().most;
        for (id, skill) in me["inputs"]["skills"].as_object_mut().expect("skills") {
            let value = if *id == athletics { most - below } else { most };
            *skill = serde_json::json!({ "value": value, "marks": 0 });
        }
        me["weapon_skills"] = serde_json::json!([]);
        me["spells"] = serde_json::json!({});
        let state = serde_json::from_value(state).expect("the state");
        risen(World::from_state(content, state).expect("loads"))
    }

    /// Rolls nothing can take are passed over, and the talent step says so; it says nothing when
    /// every roll was used, though the last one took the last skill to the cap.
    #[test]
    fn only_rolls_passed_over_are_said_to_be() {
        let two_levels = 2 * start().perception().roll_count().total();
        // Without marks a roll gives 1.
        for (below, passed) in [(0, true), (1, true), (two_levels, false)] {
            let mut world = mastered(below);
            spend_rolls(&mut world, &Action::Advance("athletics".into()));
            let screen = LevelUpScreen::new(&world.perception());
            assert_eq!(screen.step, Step::Talent);
            let drawn = text(&screen);
            let said = drawn.contains("the skill rolls pass unused");
            assert_eq!(said, passed, "{below} below the cap: {drawn}");
        }
    }

    #[test]
    fn a_talent_with_choices_lists_them_in_its_place() {
        let mut world = levelled();
        let roll = Action::Advance("athletics".into());
        spend_rolls(&mut world, &roll);
        spend_rolls(&mut world, &roll);
        let mut screen = LevelUpScreen::new(&world.perception());
        let focus = (screen.entries.iter())
            .position(|e| e.name == "Skill focus")
            .expect("Skill focus is listed");
        assert_eq!(screen.choose(focus), ScreenAction::Stay);
        let drawn = text(&screen);
        assert!(drawn.contains("Athletics"), "the trained skills: {drawn}");
        assert!(!drawn.contains("Stealth"), "no untrained skill: {drawn}");
        let ScreenAction::Act(Action::Talent { id, choice }) = screen.handle(&Press::typed('a'))
        else {
            panic!("a choice");
        };
        assert_eq!(id, "skill_focus");
        assert!(choice.is_some());
        screen.choose(focus);
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Stay);
        assert!(screen.choosing.is_none(), "Esc returns to the talents");
    }

    /// The level's rolls may be spent on a weapon skill or style: listed under their
    /// own headings after the skills, each with its value, meter, and dice; a letter rolls on it.
    #[test]
    fn weapon_skills_and_styles_are_rolled_from_their_own_sections() {
        let world = levelled();
        let mut screen = LevelUpScreen::new(&world.perception());
        let drawn = text(&screen);
        let at = |needle: &str| drawn.find(needle);
        assert!(
            at("Swim") < at("Weapons") && at("Weapons") < at("Long blades"),
            "{drawn}"
        );
        assert!(at("Fighting styles") < at("Sword and Board"), "{drawn}");
        let long = (screen.entries.iter())
            .position(|e| e.name == "Long blades")
            .expect("Long blades is listed");
        let ScreenAction::Act(action) = screen.choose(long) else {
            panic!("a roll");
        };
        assert_eq!(action, Action::Advance("long_blades".into()));
    }
}
