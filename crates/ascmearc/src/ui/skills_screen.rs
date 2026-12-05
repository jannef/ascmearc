//! The Skills screen (`A`, or `S` on the character screen; `W` opens it at its Weapons section):
//! every skill the player has, in one list of sections (the skill scale design §11, #2841): the
//! regular skills in skill order, then the weapon skills, the armour skills (#2821), then the
//! fighting styles, the caster styles among them (`docs/design/skill-scale.md`). Each row is a value and, dimmer, a short
//! meter of how practised it is (its training marks' step on the skill ladder, in quarters,
//! read in percent of the skill's `auto_at`: `━━──`): how big its next level-up roll is. The
//! fighting styles the player fights or casts in now are marked `•` after the meter, and their
//! heading carries the legend. Skills not held are not there: they do not exist for the player.
//! Never a benefit's number, a mark, or a chance: perception has none of them. The selected
//! regular skill's one-line description shows at the bottom.
//!
//! Read-only: ↑↓ choose a row, across the sections (the list scrolls to keep it in view); Esc,
//! Enter, or either of its own keys closes it. It is read from the perception snapshot when it
//! opens; no game time passes while it is open, so it cannot go stale.

use super::character_screen::fit_joined;
use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press};
use super::screens::ScreenAction;
use super::text::{label, skills_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::content::Section;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::skills::PROGRESS_STEPS;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Width of the panel.
const WIDTH: i32 = 52;
/// Width of a name column at least: room for the longest built-in skill name ("Decipher
/// script") and more; a longer name (a weapon skill's) widens it.
const NAME_W: i32 = 18;
/// The mark of a fighting style in use, after its meter.
pub const IN_USE: char = '•';

/// A held skill as shown.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Skill {
    name: String,
    value: u16,
    /// How practised it is, in quarters (0 to 4).
    progress: u8,
    /// A fighting style the player fights or casts in now.
    in_use: bool,
    /// A regular skill's one-line description (empty for a weapon skill or style).
    description: String,
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    /// A section's heading, and the legend of the in-use mark while a row under it is marked.
    Heading {
        name: String,
        legend: bool,
    },
    Skill(Skill),
    /// A gap between sections.
    Gap,
}

/// The sections, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Skills,
    Weapons,
    Armour,
    Styles,
}

#[derive(Debug)]
pub struct SkillsScreen {
    lines: Vec<Line>,
    /// The lines that are skills, in order: what ↑↓ walk.
    skills: Vec<usize>,
    /// The chosen skill, an index into `skills`.
    selected: usize,
    /// The first line shown, kept by drawing so the chosen row stays in view (drawing knows the
    /// console; key presses do not).
    top: AtomicUsize,
}

impl SkillsScreen {
    /// The screen for the player's own skills (`None` outside a run: none), the first chosen.
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        Self::of(view.map_or(Vec::new(), lines), None)
    }

    /// The screen opened at its Weapons section (`W`): the first weapon skill chosen, else the
    /// first fighting style, else the first row.
    pub fn at_weapons(view: Option<&PerceptionView<'_>>) -> Self {
        let lines = view.map_or(Vec::new(), lines);
        let heading = |part: Part| {
            let name = heading(part);
            (lines.iter()).position(|l| matches!(l, Line::Heading { name: n, .. } if *n == name))
        };
        let at = heading(Part::Weapons).or_else(|| heading(Part::Styles));
        Self::of(lines, at)
    }

    /// The screen of `lines`, opened at the section headed on line `at` (else at the top).
    fn of(lines: Vec<Line>, at: Option<usize>) -> Self {
        let skills: Vec<usize> = (lines.iter().enumerate())
            .filter(|(_, l)| matches!(l, Line::Skill(_)))
            .map(|(i, _)| i)
            .collect();
        let at = at.unwrap_or(0);
        let selected = skills.iter().position(|&i| i > at).unwrap_or(0);
        Self {
            lines,
            skills,
            selected,
            top: AtomicUsize::new(at),
        }
    }

    /// Applies a key press: ↑↓ choose; Esc, Enter, or one of the screen's own keys (`Skills`,
    /// `WeaponSkills`) closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let own_key = press.binding.as_ref().is_some_and(|key| {
            matches!(
                bindings.owner(key),
                Some(KeyCommand::Skills | KeyCommand::WeaponSkills)
            )
        });
        let n = self.skills.len().max(1);
        match press.nav {
            _ if own_key => return ScreenAction::Close,
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.selected = cursor::up(self.selected, n),
            Nav::Down => self.selected = cursor::down(self.selected, n),
            _ => {}
        }
        ScreenAction::Stay
    }

    /// The first line to show in `room` lines: the kept one, moved just enough to show the
    /// chosen row (with its section's heading when it is the section's first), and no further
    /// than the end.
    fn first(&self, room: usize) -> usize {
        let room = room.max(1);
        let mut top = self.top.load(Ordering::Relaxed);
        if let Some(&chosen) = self.skills.get(self.selected) {
            if chosen < top {
                top = chosen;
                if top > 0 && matches!(self.lines[top - 1], Line::Heading { .. }) {
                    top -= 1;
                }
            } else if chosen >= top + room {
                top = chosen + 1 - room;
            }
        }
        let top = top.min(self.lines.len().saturating_sub(room));
        self.top.store(top, Ordering::Relaxed);
        top
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        // Rows: frame, margin, the lines (or a line saying there are none), a gap, the
        // description (up to two lines), a gap, the footer, frame.
        let width = super::info_tabs::panel_width(WIDTH).min(console.cols() as i32);
        let inner = width - 4;
        let list = self.lines.len().max(1) as i32;
        let panel = Panel::new(console, &format!(" {} ", ui(T::TITLE)), width, list + 8);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::Skills);
        let x = panel.inner_x();
        let fits = |y: i32| y < panel.y + panel.h - 2;
        // A list taller than the panel scrolls to keep the chosen row in view.
        let room = (panel.h - 8).max(1);
        let first = self.first(room as usize);
        let top = panel.y + 2;
        if self.lines.is_empty() && fits(top) {
            console.print_in(x, top, &ui(T::NONE), TEXT_DIM, inner);
        }
        let name_w = (self.lines.iter())
            .filter_map(|l| match l {
                Line::Skill(s) => Some(s.name.chars().count() as i32 + 1),
                _ => None,
            })
            .fold(NAME_W, i32::max)
            .min((inner - 14).max(1));
        // The column of the in-use mark: after the value and the meter.
        let mark_x = x + 2 + name_w + 5 + i32::from(PROGRESS_STEPS) + 2;
        let chosen = self.skills.get(self.selected).copied();
        let shown = self.lines.iter().enumerate().skip(first);
        for ((i, line), y) in shown.zip(top..).take(room as usize) {
            if !fits(y) {
                break;
            }
            match line {
                Line::Heading { name, legend } => {
                    console.print_in(x, y, name, TEXT_DIM, inner);
                    if *legend {
                        console.print(mark_x, y, &IN_USE.to_string(), ACCENT);
                        let room = x + inner - mark_x - 2;
                        console.print_in(mark_x + 2, y, &ui(T::IN_USE), TEXT_DIM, room);
                    }
                }
                Line::Skill(skill) => {
                    let selected = chosen == Some(i);
                    let color = if selected { ACCENT } else { TEXT };
                    console.print(x, y, if selected { ">" } else { " " }, ACCENT);
                    console.print_in(x + 2, y, &skill.name, color, name_w - 1);
                    console.print(x + 2 + name_w, y, &format!("{:>3}", skill.value), color);
                    console.print(x + 2 + name_w + 5, y, &meter(skill.progress), TEXT_DIM);
                    if skill.in_use {
                        console.print(mark_x, y, &IN_USE.to_string(), ACCENT);
                    }
                }
                Line::Gap => {}
            }
        }
        // Arrows on the frame where lines are hidden above or below.
        let edge = panel.x + panel.w - 1;
        let shown = (self.lines.len()).min(first + room as usize);
        if first > 0 {
            console.print(edge, top, "↑", TEXT_DIM);
        }
        if shown < self.lines.len() {
            console.print(edge, top + room - 1, "↓", TEXT_DIM);
        }
        let mut y = panel.y + panel.h - 5;
        if let Some(Line::Skill(skill)) = chosen.map(|i| &self.lines[i]) {
            let words: Vec<String> = skill.description.split(' ').map(String::from).collect();
            for line in fit_joined(&words, " ", inner).iter().take(2) {
                if fits(y) && y > panel.y + 1 {
                    console.print(x, y, line, TEXT_DIM);
                }
                y += 1;
            }
        }
        let choose = ui_with(T::CHOOSE, &[("keys", Arg::text(HINTS.up_down()))]);
        let close = match bindings.keys_of(KeyCommand::Skills).first() {
            Some(key) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(key.display()))]),
            None => ui(T::CLOSE),
        };
        let footer = format!("{choose}   {close}");
        panel.footer(console, &footer);
    }
}

/// A section's heading.
fn heading(part: Part) -> String {
    ui(match part {
        Part::Skills => T::SKILLS,
        Part::Weapons => T::WEAPONS,
        Part::Armour => T::ARMOUR,
        Part::Styles => T::STYLES,
    })
}

/// The lines of what `view` shows of the player's skills: each section that has a row, headed,
/// a gap between sections.
fn lines(view: &PerceptionView<'_>) -> Vec<Line> {
    let content = view.content();
    let table = content.weapon_skills();
    let in_use = view.own_styles_in_use();
    let skills: Vec<Skill> = (view.own_skills().iter())
        .map(|s| Skill {
            name: label(content.skill_phrase(s.skill)),
            value: s.value,
            progress: s.progress,
            in_use: false,
            description: crate::ui::text::data_line(
                ascmearc_core::content::data_line::description("skill", &content.skill(s.skill).id),
            ),
        })
        .collect();
    let held = view.own_weapon_skills_held();
    let weapons = |section: Section| -> Vec<Skill> {
        (held.iter())
            .filter(|s| table.skill(s.skill).role.section() == section)
            .map(|s| Skill {
                name: label(content.weapon_skill_phrase(s.skill)),
                value: s.value,
                progress: s.progress,
                in_use: in_use.contains(&s.skill),
                description: String::new(),
            })
            .collect()
    };
    let mut lines = Vec::new();
    for (part, rows) in [
        (Part::Skills, skills),
        (Part::Weapons, weapons(Section::Weapons)),
        (Part::Armour, weapons(Section::Armour)),
        (Part::Styles, weapons(Section::Styles)),
    ] {
        if rows.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(Line::Gap);
        }
        lines.push(Line::Heading {
            name: heading(part),
            legend: rows.iter().any(|s| s.in_use),
        });
        lines.extend(rows.into_iter().map(Line::Skill));
    }
    lines
}

/// How practised a skill is, `progress` quarters of the ladder, as a short meter:
/// `━` for each quarter reached, `─` for the rest (`━━──`). Shape, not color, tells them apart.
pub fn meter(progress: u8) -> String {
    let filled = usize::from(progress.min(PROGRESS_STEPS));
    let rest = usize::from(PROGRESS_STEPS) - filled;
    format!("{}{}", "━".repeat(filled), "─".repeat(rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyBinding;
    use ascmearc_core::World;
    use std::sync::Arc;

    fn showcase() -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        World::new(content, "showcase", None).expect("world")
    }

    fn text(console: &Console) -> Vec<String> {
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect()
            })
            .collect()
    }

    fn drawn(screen: &SkillsScreen, cols: u32, rows: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        text(&console)
    }

    #[test]
    fn lists_the_trained_skills_with_their_values() {
        let world = showcase();
        let screen = SkillsScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 40).join("\n");
        // The showcase's human thief: the class's skills, one of them raised by being human. The
        // name column is as wide as the longest name and a space ("Daggers and knives").
        for expected in [
            " Skills ",
            "> Appraise            11  ────",
            "  Bluff                7  ────",
            "  Detect traps        14  ────",
            "  Disable device      18  ────",
            "  Dodging             18  ────",
            "  Escape artist       10  ────",
            "  Listen               9  ────",
            "  Negotiation          9  ────",
            "  Open lock           25  ────",
            "  Search              11  ────",
            "  Spot                12  ────",
            "  Steal               16  ────",
            "  Stealth             15  ────",
            "Judging what a thing is worth and what it is",
            "made of.",
            "↑↓ choose   A or Esc close",
        ] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
        // Untrained skills are not there; neither is a number but the values.
        for hidden in ["Balance", "Athletics", "Swim", "marks", "%", "+"] {
            assert!(!text.contains(hidden), "{hidden:?} in\n{text}");
        }
    }

    #[test]
    fn the_meter_shows_quarters_by_shape() {
        assert_eq!(meter(0), "────");
        assert_eq!(meter(1), "━───");
        assert_eq!(meter(3), "━━━─");
        assert_eq!(meter(9), "━━━━");
    }

    #[test]
    fn choosing_shows_each_description_and_keys_close() {
        let world = showcase();
        let b = Bindings::default();
        let mut screen = SkillsScreen::new(Some(&world.perception()));
        for _ in 0..12 {
            assert_eq!(
                screen.handle(&Press::nav(Nav::Down), &b),
                ScreenAction::Stay
            );
        }
        let text = drawn(&screen, 80, 40).join("\n");
        assert!(text.contains("> Stealth"), "{text}");
        assert!(text.contains("Moving unheard and unseen"), "{text}");
        assert_eq!(screen.handle(&Press::typed('a'), &b), ScreenAction::Stay);
        let s = Press {
            binding: KeyBinding::from_text("A"),
            ..Press::typed('A')
        };
        assert_eq!(screen.handle(&s, &b), ScreenAction::Close);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &b),
            ScreenAction::Close
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter), &b),
            ScreenAction::Close
        );
    }

    #[test]
    fn says_so_without_skills_and_draws_in_small_consoles() {
        let none = SkillsScreen::new(None);
        let text = drawn(&none, 80, 30).join("\n");
        assert!(text.contains("You are not trained in any skill."), "{text}");
        let world = showcase();
        let mut screen = SkillsScreen::new(Some(&world.perception()));
        for (cols, rows) in [(48, 12), (30, 8), (5, 3), (0, 0)] {
            assert_eq!(drawn(&screen, cols, rows).len(), rows as usize);
        }
        // In a short console the list scrolls to keep the selection in view.
        let b = Bindings::default();
        for _ in 0..12 {
            screen.handle(&Press::nav(Nav::Down), &b);
        }
        let text = drawn(&screen, 60, 13).join("\n");
        assert!(text.contains("> Stealth"), "{text}");
    }

    fn run(scenario: &str, character: &str, actions: &str) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let spec: ascmearc_core::character::CharacterSpec = character.parse().expect("character");
        let mut world =
            World::start_run(content, scenario, None, Some(&spec), None, true).expect("world");
        for action in ascmearc_core::action::parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn line<'a>(text: &'a [String], needle: &str) -> &'a str {
        (text.iter().find(|l| l.contains(needle)))
            .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
    }

    /// One Skills screen (#2841): the skills, then the weapon skills, then the fighting styles,
    /// each section headed, each row a value and a meter.
    #[test]
    fn lists_skills_then_weapons_then_fighting_styles() {
        let world = showcase();
        let screen = SkillsScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 40);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Stealth") < at("Weapons") && at("Weapons") < at("Daggers and knives"));
        assert!(at("Thrown weapons") < at("Fighting styles"));
        assert!(at("Fighting styles") < at("Duelist"));
        assert!(line(&text, "Daggers and knives").contains("Daggers and knives  20  ────"));
    }

    /// `W` opens the same screen at the Weapons section: its first row chosen.
    #[test]
    fn at_weapons_chooses_the_first_weapon_skill() {
        let world = showcase();
        let screen = SkillsScreen::at_weapons(Some(&world.perception()));
        let text = drawn(&screen, 80, 40);
        assert!(line(&text, "Daggers and knives").contains("> Daggers"));
    }

    /// The caster styles are with the fighting styles, and the one cast in now is marked:
    /// a paladin in the forge's chain mail, which hinders casting, casts as a Battle caster.
    #[test]
    fn a_caster_style_in_use_is_marked_among_the_fighting_styles() {
        let world = run("forge", "human,male,paladin", "");
        let screen = SkillsScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 50);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Fighting styles") < at("Battle caster"));
        assert!(line(&text, "Battle caster").contains(IN_USE));
        assert!(line(&text, "Fighting styles").contains(&format!("{IN_USE} in use")));
    }

    /// ↑↓ walk every row across the sections, wrapping; both of its keys close it.
    #[test]
    fn the_choice_walks_across_sections_and_w_closes_it_too() {
        let world = showcase();
        let b = Bindings::default();
        let mut screen = SkillsScreen::new(Some(&world.perception()));
        screen.handle(&Press::nav(Nav::Up), &b);
        let text = drawn(&screen, 80, 40);
        assert!(
            line(&text, "Duelist").contains("> Duelist"),
            "the last row: {text:#?}"
        );
        let w = Press {
            binding: KeyBinding::from_text("W"),
            ..Press::typed('W')
        };
        assert_eq!(screen.handle(&w, &b), ScreenAction::Close);
    }
}
