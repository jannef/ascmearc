//! The level-up screen (#236): it opens by itself at the end
//! of the turn in which a level came (`screens::on_level_up`; the death screen wins) and walks
//! that level's choices, one step at a time, skipping steps with nothing to choose: the **skill
//! rolls** (the trained skills, then the weapon skills and fighting styles held, under the Skills
//! screen's headings, then the spells known below the top value under the Magic page's "Spells"
//! (#3359), each with its value and its meter), then a **free pick** of the
//! level's free talent (a dwarf's Sworn foe, `PerceptionView::free_talents`), then a **bonus
//! pick** of the class's trees, then the level's **talent** (the talents that may be taken now, grouped by
//! tree). Each step is the one paged list (`paged_list`); a letter, or Enter on the `>` row, is
//! the choice's action (`advance:stealth`, `talent:hardy`), applied at once: the screen closes
//! to apply it and opens again on what is left, so the rules, replays, and dumps see the same
//! steps. A talent with several choices (Weapon focus) lists them in its place first; Esc there
//! returns to the talents.
//!
//! **Nothing is banked**: while a choice is due the screen cannot be left. Esc only says what is
//! left to choose; when the last choice is made it is gone. Several levels gained in one turn
//! are one sequence: the frame names the level whose choices are shown, and the levels after it.
//!
//! **Numbers on the skill-roll step** (the owner, 2026-10-27; #543): each skill shows the dice a
//! roll on it adds (`2d4+1`; `(1d5+1)/2` from the soft cap on), the description below explains
//! them (the marks, the die they give, the class's step, the +1 and why), and a line names where
//! the level's rolls come from (class, race, Intelligence, talents). The dice are the rule's own
//! (`ascmearc_core::world::skill_roll`), never pre-rolled: the roll is drawn when the skill is
//! chosen. The talent steps stay words. It reads the perception snapshot.

use super::character_screen::fit_joined;
use super::menu::{HINTS, Nav, Panel, Press, truncated};
use super::paged_list::{PagedList, Row, draw_header};
use super::screens::ScreenAction;
use super::skills_screen::meter;
use super::text::{label, level_up_screen as T, magic_screen, ui, ui_with, word};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_core::Action;
use ascmearc_core::content::{Section, TreeId};
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::skills::MAX_VALUE;
use ascmearc_core::world::{RollBonus, RollCount, SkillRoll};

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
    /// A bonus pick, of the class's trees.
    Bonus,
    /// The level's talent pick.
    Talent,
}

/// How the list groups its rows: the skills, the weapon skills, and the fighting styles each
/// under a header (the Skills screen's sections, #2841), the spells under the Magic page's
/// (#3359), talents by tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Skills,
    Weapons,
    Armour,
    Styles,
    Spells,
    Tree(TreeId),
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
    entries: PagedList<Entry, Group>,
    /// A talent's choices, listed in the talents' place: its name and the list.
    choosing: Option<(String, PagedList<Entry, Group>)>,
    /// Why the screen stays: shown in place of the description until the next press.
    notice: Option<String>,
}

impl LevelUpScreen {
    /// The screen for the choices due now (`None` outside a run, or with nothing due: empty;
    /// the stack does not open it then).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let mut screen = Self {
            title: format!(" {} ", ui(T::TITLE)),
            after: None,
            step: Step::Talent,
            left: String::new(),
            sources: None,
            entries: PagedList::empty(),
            choosing: None,
            notice: None,
        };
        let Some(view) = view else {
            return screen;
        };
        let Some(due) = view.due() else {
            return screen;
        };
        let content = view.content();
        let skills = !view.own_skills().is_empty() || !view.own_weapon_skills_held().is_empty();
        screen.step = match () {
            () if due.rolls > 0 && skills => Step::Rolls,
            () if due.free > 0 => Step::Free,
            () if due.bonus > 0 => Step::Bonus,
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
        if due.bonus > 0 {
            parts.push(ui_with(T::TITLE_BONUS, &count(due.bonus)));
        }
        if due.talents > 0 {
            parts.push(ui_with(T::TITLE_TALENT, &count(due.talents)));
        }
        screen.title = format!(" {} ", parts.join(" · "));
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
            Step::Free | Step::Bonus | Step::Talent => ui(T::LEFT_TALENT),
        };
        if screen.step == Step::Rolls {
            screen.sources = roll_sources(view.roll_count());
        }
        let book = content.talents();
        let items: Vec<(Group, Entry)> = match screen.step {
            Step::Rolls => (view.own_skills().iter())
                .map(|s| {
                    let def = content.skill(s.skill);
                    let roll = view.skill_roll(s.skill);
                    let dice = roll.map_or_else(String::new, |r| roll_dice(&r));
                    let explained = roll.map_or_else(String::new, |r| explain_roll(&r));
                    let entry = Entry {
                        name: label(content.skill_phrase(s.skill)),
                        detail: format!("{:>3}  {}  {dice}", s.value, meter(s.progress)),
                        description: format!(
                            "{explained} {}",
                            crate::ui::text::data_line(
                                ascmearc_core::content::data_line::description("skill", &def.id)
                            )
                        )
                        .trim()
                        .to_string(),
                        action: Some(Action::Advance(def.id.clone())),
                        choices: Vec::new(),
                    };
                    (Group::Skills, entry)
                })
                .chain(weapon_rolls(view))
                .chain(spell_rolls(view))
                .collect(),
            Step::Free | Step::Bonus | Step::Talent => {
                let trees = (screen.step == Step::Bonus)
                    .then(|| view.bonus_trees())
                    .flatten();
                let free = (screen.step == Step::Free).then(|| view.free_talents());
                (view.talents().into_iter())
                    .filter(|t| !t.openings.is_empty())
                    .filter(|t| trees.as_ref().is_none_or(|trees| trees.contains(&t.tree)))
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
                            description: crate::ui::text::data_line(
                                ascmearc_core::content::data_line::description("talent", &def.id),
                            ),
                            action,
                            choices,
                        };
                        (Group::Tree(t.tree), entry)
                    })
                    .collect()
            }
        };
        screen.entries = PagedList::grouped(items, |group| match group {
            Group::Skills => ui(T::SKILLS),
            Group::Weapons => ui(T::WEAPONS),
            Group::Armour => ui(T::ARMOUR),
            Group::Styles => ui(T::STYLES),
            Group::Spells => ui(magic_screen::SPELLS),
            Group::Tree(tree) => label(content.tree_phrase(tree)),
        });
        screen
    }

    /// The list shown: a talent's choices while they are listed, else the step's.
    fn list(&self) -> &PagedList<Entry, Group> {
        self.choosing
            .as_ref()
            .map_or(&self.entries, |(_, list)| list)
    }

    fn list_mut(&mut self) -> &mut PagedList<Entry, Group> {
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
        if let Some(c) = press.text.filter(char::is_ascii_lowercase) {
            return match self.list().at_letter(c) {
                Some(index) => self.choose(index),
                None => ScreenAction::Stay,
            };
        }
        match press.nav {
            Nav::Enter if self.list().is_empty() => ScreenAction::Stay,
            Nav::Enter => self.choose(self.list().cursor()),
            nav => {
                self.list_mut().navigate(nav);
                ScreenAction::Stay
            }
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
        let group = Group::Skills;
        let items = (entry.choices.iter())
            .map(|(name, action)| {
                let choice = Entry {
                    name: name.clone(),
                    detail: String::new(),
                    description: entry.description.clone(),
                    action: Some(action.clone()),
                    choices: Vec::new(),
                };
                (group, choice)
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
        list.draw_label(console, &panel);
        let (x, top) = (panel.inner_x(), panel.y + 2);
        let fits = |y: i32| y < panel.y + panel.h - 2;
        if list.is_empty() && fits(top) {
            console.print(x + 2, top, &ui(T::NOTHING), TEXT_DIM);
        }
        let name_w = (list.iter().map(|e| e.name.chars().count()).max()).unwrap_or(0) as i32;
        let cursor = list.cursor();
        let visible = (panel.h - extra).max(1) as usize;
        for (row, y) in list.rows().into_iter().take(visible).zip(top..) {
            if !fits(y) {
                break;
            }
            let (index, letter) = match row {
                Row::Header(name) => {
                    draw_header(console, x, y, name);
                    continue;
                }
                Row::Item { index, letter } => (index, letter),
            };
            let Some(entry) = list.get(index) else {
                continue;
            };
            let selected = index == cursor;
            let color = if selected { ACCENT } else { TEXT };
            if selected {
                console.print(x, y, ">", ACCENT);
            }
            console.print(x + 2, y, &format!("{letter}  {}", entry.name), color);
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
        }
        // Below the list: why the screen stays, else what the selected row is.
        let (text, color) = match (&self.notice, list.selected()) {
            (Some(notice), _) => (notice.clone(), ACCENT),
            (None, Some(entry)) => (entry.description.clone(), TEXT_DIM),
            (None, None) => (String::new(), TEXT_DIM),
        };
        let words: Vec<String> = text.split(' ').map(String::from).collect();
        let lines = fit_joined(&words, " ", panel.inner_w());
        // The skill-roll step: where the rolls came from, and a fourth line of description.
        let (shown, first) = match self.step {
            Step::Rolls => (4, panel.y + panel.h - 7),
            _ => (3, panel.y + panel.h - 6),
        };
        if let Some(sources) = &self.sources {
            let y = first - 2;
            if fits(y) && y >= top + count {
                console.print(x, y, sources, TEXT);
            }
        }
        for (line, y) in lines.iter().take(shown).zip(first..) {
            if fits(y) && y >= top + count {
                console.print(x, y, line, color);
            }
        }
        panel.footer(console, &self.footer());
    }

    /// The footer: the letters of the page shown and Enter, the page keys while there are
    /// pages, the levels still to come, and Esc's meaning on a talent's choices.
    fn footer(&self) -> String {
        let keys = HINTS;
        let list = self.list();
        let rolling = self.step == Step::Rolls;
        let confirm = ("confirm", Arg::text(keys.confirm));
        let letters = match list.last_letter() {
            Some('a') => {
                let id = if rolling {
                    T::ROLL_SINGLE
                } else {
                    T::CHOOSE_SINGLE
                };
                ui_with(id, &[confirm])
            }
            Some(last) => {
                let id = if rolling {
                    T::ROLL_RANGE
                } else {
                    T::CHOOSE_RANGE
                };
                ui_with(id, &[("last", Arg::text(last.to_string())), confirm])
            }
            None => String::new(),
        };
        let mut parts = vec![letters];
        if let Some(hint) = list.hint(&keys) {
            parts.push(hint);
        }
        if self.choosing.is_some() {
            parts.push(ui(T::BACK));
        } else if let Some(after) = &self.after {
            parts.push(after.clone());
        }
        parts.retain(|p| !p.is_empty());
        parts.join("   ")
    }
}

/// The roll-step rows of the weapon skills and fighting styles the player holds (#2841), in the
/// table's order: each with its value, meter, and dice, as a skill's; a letter spends a roll on
/// it (`advance:long_blades`).
fn weapon_rolls(view: &PerceptionView<'_>) -> Vec<(Group, Entry)> {
    let content = view.content();
    let table = content.weapon_skills();
    (view.own_weapon_skills_held().iter())
        .map(|s| {
            let def = table.skill(s.skill);
            let roll = view.weapon_skill_roll(s.skill);
            let dice = roll.map_or_else(String::new, |r| roll_dice(&r));
            let group = match def.role.section() {
                Section::Styles => Group::Styles,
                Section::Armour => Group::Armour,
                Section::Weapons => Group::Weapons,
            };
            let entry = Entry {
                name: label(content.weapon_skill_phrase(s.skill)),
                detail: format!("{:>3}  {}  {dice}", s.value, meter(s.progress)),
                description: roll.map_or_else(String::new, |r| explain_roll(&r)),
                action: Some(Action::Advance(def.id.clone())),
                choices: Vec::new(),
            };
            (group, entry)
        })
        .collect()
}

/// The roll-step rows of the spells the player knows below the top value (#3359), in the Magic
/// page's order: each with its value, meter, and dice, as a skill's; a letter spends a roll on
/// it (`advance:fireball`).
fn spell_rolls(view: &PerceptionView<'_>) -> Vec<(Group, Entry)> {
    let content = view.content();
    (view.own_spells().into_iter())
        .filter_map(|spell| {
            let def = content.spell_of(spell)?;
            let known = view.own_spell(spell)?;
            if u16::from(known.value) >= MAX_VALUE {
                return None;
            }
            let roll = view.spell_roll(spell);
            let dice = roll.map_or_else(String::new, |r| roll_dice(&r));
            let progress = view.own_spell_progress(spell).unwrap_or(0);
            let entry = Entry {
                name: label(content.spell_phrase(def)),
                detail: format!("{:>3}  {}  {dice}", known.value, meter(progress)),
                description: roll.map_or_else(String::new, |r| explain_roll(&r)),
                action: Some(Action::Advance(def.id.clone())),
                choices: Vec::new(),
            };
            Some((Group::Spells, entry))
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

/// What a roll adds to the skill, as dice: `2d4+1`, or `(1d5+1)/2` where `gain` divides it.
fn roll_dice(roll: &SkillRoll) -> String {
    let dice = roll.dice();
    match roll.divisor {
        1 => dice.to_string(),
        d => format!("({dice})/{d}"),
    }
}

/// The dice explained, before the skill's own description: "Rolls 2d4+1: practice (25 marks)
/// gives 1d5, one die up to 2d4 as your class's own skill, +1 as your race trains it."
fn explain_roll(roll: &SkillRoll) -> String {
    let marks = match roll.marks {
        0 => ui(T::MARKS_NONE),
        n => ui_with(T::MARKS, &[("n", Arg::Number(i64::from(n)))]),
    };
    // The clauses that apply, each empty when it does not: the sentence is one entry.
    let die = [("die", Arg::text(roll.die.to_string()))];
    let known = match (roll.known, roll.trade) {
        (false, _) => String::new(),
        (true, true) => ui_with(T::EXPLAIN_TRADE, &die),
        (true, false) => ui_with(T::EXPLAIN_OWN, &die),
    };
    let trained = match roll.bonus {
        Some(RollBonus::Class) => ui(T::EXPLAIN_CLASS),
        Some(RollBonus::Race) => ui(T::EXPLAIN_RACE),
        None => String::new(),
    };
    let cap = ("cap", Arg::Number(i64::from(roll.divided_from)));
    let halved = match roll.divisor {
        1 => String::new(),
        2 => ui_with(T::EXPLAIN_HALVED, &[cap]),
        d => ui_with(
            T::EXPLAIN_DIVIDED,
            &[cap, ("by", Arg::Number(i64::from(d)))],
        ),
    };
    ui_with(
        T::EXPLAIN,
        &[
            ("dice", Arg::text(roll.dice().to_string())),
            ("marks", Arg::text(marks)),
            ("practice", Arg::text(roll.practice.to_string())),
            ("known", Arg::text(known)),
            ("trained", Arg::text(trained)),
            ("halved", Arg::text(halved)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use std::sync::Arc;

    /// A human warrior of the showcase brought to level 3 (skill rolls and a talent due).
    fn levelled() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let spec = "human,male,warrior".parse().expect("a character");
        let mut world =
            World::start_run(content, "showcase", Some(1), Some(&spec), None, true).expect("world");
        for action in parse_actions("xp:691").expect("actions") {
            world.apply(&action);
        }
        world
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
        let mut screen = LevelUpScreen::new(Some(&world.perception()));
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
        let screen = LevelUpScreen::new(Some(&world.perception()));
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

    #[test]
    fn a_talent_with_choices_lists_them_in_its_place() {
        let mut world = levelled();
        let roll = Action::Advance("athletics".into());
        spend_rolls(&mut world, &roll);
        spend_rolls(&mut world, &roll);
        let mut screen = LevelUpScreen::new(Some(&world.perception()));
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

    /// The level's rolls may be spent on a weapon skill or style (#2841): listed under their
    /// own headings after the skills, each with its value, meter, and dice; a letter rolls on it.
    #[test]
    fn weapon_skills_and_styles_are_rolled_from_their_own_sections() {
        let world = levelled();
        let mut screen = LevelUpScreen::new(Some(&world.perception()));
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
