//! The Skills screen (`A`, or `S` on the character screen; `W` opens it at its Weapons section):
//! every skill the player has, in one list of sections ([`super::skill_rows`], the level-up
//! screen's rolls too): the skills under their headings, a skill or a spell indented under the one
//! it stands under (a dim line if the player lacks it), then the weapon skills, the armour skills,
//! then the fighting styles, the caster styles among them, each with the weapon abilities it taught
//! that fire by themselves under it. Each row is a value and, dimmer, a short
//! meter of how practised it is (the step of its marks, as they count at its value, on the one skill ladder, in quarters:
//! `━━──`): how big its next level-up roll is. The
//! fighting styles the player fights or casts in now are marked `•` after the meter, and their
//! heading carries the legend. Skills not held are not there: they do not exist for the player.
//! Never a benefit's number, a mark, or a chance: perception has none of them. The selected
//! row's one-line description shows at the bottom, and under it a line saying what the
//! meter is and why it falls as a skill rises.
//!
//! Read-only: ↑↓ choose a row, across the sections (the list scrolls to keep it in view); Esc,
//! Enter, or either of its own keys closes it. It is read from the perception snapshot when it
//! opens; no game time passes while it is open, so it cannot go stale.

use super::cursor;
use super::menu::{HINTS, Nav, Panel, Press, close_hint, wrap};
use super::paged_list::{INDENT, headings};
use super::screens::ScreenAction;
use super::scroll::Scroll;
use super::skill_rows::{SkillRow, skill_rows};
use super::text::{UiText, label, skills_screen as T, ui, ui_msg_in, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::lang::Arg;
use ascmearc_simulation::perception::PerceptionView;
use ascmearc_simulation::skills::PROGRESS_STEPS;

/// Width of the panel.
const WIDTH: i32 = 52;
/// Width of a name column at least: room for the longest built-in skill name ("Decipher
/// script") and more; a longer name (a weapon skill's) widens it.
const NAME_W: i32 = 18;
/// The mark of a fighting style in use, after its meter.
pub const IN_USE: char = '•';

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line {
    /// A section's heading, or `depth` steps under it a skill the player lacks above one they
    /// have; and the legend of the in-use mark while a row of the section is marked.
    Heading {
        name: String,
        depth: usize,
        legend: bool,
    },
    Skill(SkillRow),
    /// Under a weapon skill or a fighting style, a weapon ability it taught that fires by itself.
    Triggered {
        name: String,
        description: String,
    },
}

#[derive(Debug)]
pub struct SkillsScreen {
    lines: Vec<Line>,
    /// The lines that are no headings, in order: what ↑↓ walk.
    skills: Vec<usize>,
    /// The chosen skill, an index into `skills`.
    selected: usize,
    /// Moved by drawing, so the chosen row stays in view.
    scroll: Scroll,
}

impl SkillsScreen {
    /// The screen for the player's own skills, the first chosen.
    pub fn new(view: &PerceptionView<'_>) -> Self {
        Self::of(lines(view), None)
    }

    /// The screen opened at its Weapons section (`W`): the first weapon skill chosen, else the
    /// first fighting style, else the first row.
    pub fn at_weapons(view: &PerceptionView<'_>) -> Self {
        let lines = lines(view);
        let heading = |name: UiText| {
            let name = ui(name);
            (lines.iter()).position(|l| matches!(l, Line::Heading { name: n, .. } if *n == name))
        };
        let at = heading(T::WEAPONS).or_else(|| heading(T::STYLES));
        Self::of(lines, at)
    }

    /// The screen of `lines`, opened at the section headed on line `at` (else at the top).
    fn of(lines: Vec<Line>, at: Option<usize>) -> Self {
        let skills: Vec<usize> = (lines.iter().enumerate())
            .filter(|(_, l)| !matches!(l, Line::Heading { .. }))
            .map(|(i, _)| i)
            .collect();
        let at = at.unwrap_or(0);
        let selected = skills.iter().position(|&i| i > at).unwrap_or(0);
        Self {
            lines,
            skills,
            selected,
            scroll: Scroll::at(at as i32),
        }
    }

    /// Applies a key press: ↑↓ choose; Esc, Enter, or one of the screen's own keys (`Skills`,
    /// `WeaponSkills`) closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let own_key =
            press.is(bindings, KeyCommand::Skills) || press.is(bindings, KeyCommand::WeaponSkills);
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

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        // Rows: frame, margin, the lines (or a line saying there are none), a gap, the
        // description (up to two lines), what the meter is, a gap, the footer, frame.
        let width = super::info_tabs::panel_width(WIDTH).min(console.cols() as i32);
        let inner = width - 4;
        let list = self.lines.len().max(1) as i32;
        let panel = Panel::new(console, &ui(T::TITLE), width, list + 9);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::Skills);
        let x = panel.inner_x();
        // A list taller than the panel scrolls to keep the chosen row in view, and up to a
        // section's first with its headings.
        let chosen = self.skills.get(self.selected).copied();
        let (room, len) = (panel.h - 9, self.lines.len());
        match chosen {
            Some(chosen) => (self.scroll).follow(chosen, room, len, |i| {
                !matches!(self.lines[i], Line::Heading { .. })
            }),
            None => self.scroll.fit(room.max(1), len as i32),
        }
        let top = panel.y + 2;
        if self.lines.is_empty() && panel.fits(top) {
            console.print_in(x, top, &ui(T::NONE), TEXT_DIM, inner);
        }
        let name_w = (self.lines.iter())
            .filter_map(|l| match l {
                Line::Skill(s) => Some((s.indent() + s.name().chars().count()) as i32 + 1),
                Line::Triggered { name, .. } => Some((INDENT + name.chars().count()) as i32 + 2),
                Line::Heading { .. } => None,
            })
            .fold(NAME_W, i32::max)
            .min((inner - 14).max(1));
        // The column of the in-use mark: after the value and the meter.
        let mark_x = x + 2 + name_w + 5 + i32::from(PROGRESS_STEPS) + 2;
        for (i, y) in self.scroll.rows().zip(top..) {
            let line = &self.lines[i];
            if !panel.fits(y) {
                break;
            }
            match line {
                Line::Heading {
                    name,
                    depth,
                    legend,
                } => {
                    let step = (INDENT * depth) as i32;
                    console.print_in(x + step, y, name, TEXT_DIM, inner - step);
                    if *legend {
                        console.print(mark_x, y, &IN_USE.to_string(), ACCENT);
                        let room = x + inner - mark_x - 2;
                        console.print_in(mark_x + 2, y, &ui(T::IN_USE), TEXT_DIM, room);
                    }
                }
                Line::Skill(skill) => {
                    let selected = chosen == Some(i);
                    let color = if selected { ACCENT } else { TEXT };
                    panel.mark(console, (x, y), selected, None);
                    let step = skill.indent() as i32;
                    console.print_in(x + 2 + step, y, skill.name(), color, name_w - 1 - step);
                    console.print(x + 2 + name_w, y, &format!("{:>3}", skill.value), color);
                    console.print(x + 2 + name_w + 5, y, &meter(skill.progress), TEXT_DIM);
                    if skill.in_use {
                        console.print(mark_x, y, &IN_USE.to_string(), ACCENT);
                    }
                }
                Line::Triggered { name, .. } => {
                    let selected = chosen == Some(i);
                    let color = if selected { ACCENT } else { TEXT };
                    panel.mark(console, (x, y), selected, None);
                    let step = INDENT as i32;
                    console.print_in(x + 2 + step, y, name, color, name_w - 1 - step);
                    let (at, room) = (x + 2 + name_w, inner - 2 - name_w);
                    console.print_in(at, y, &ui(T::FIRES_BY_ITSELF), TEXT_DIM, room);
                }
            }
        }
        // Arrows on the frame where lines are hidden above or below.
        let last = top + self.scroll.rows().len() as i32 - 1;
        (self.scroll).arrows(console, panel.x + panel.w - 1, top, last);
        let mut y = panel.y + panel.h - 6;
        let description = chosen.and_then(|i| match &self.lines[i] {
            Line::Skill(skill) => Some(&skill.description),
            Line::Triggered { description, .. } => Some(description),
            Line::Heading { .. } => None,
        });
        if let Some(description) = description {
            for line in wrap(description, inner).iter().take(2) {
                if panel.fits(y) && y > panel.y + 1 {
                    console.print(x, y, line, TEXT_DIM);
                }
                y += 1;
            }
            let y = panel.y + panel.h - 4;
            if panel.fits(y) {
                console.print_in(x, y, &ui(T::METER), TEXT_DIM, inner);
            }
        }
        let choose = ui_with(T::CHOOSE, &[("keys", Arg::text(HINTS.up_down()))]);
        let close = close_hint(bindings, KeyCommand::Skills);
        let footer = format!("{choose}   {close}");
        panel.footer(console, &footer);
    }
}

/// The lines of what `view` shows of the player's skills ([`skill_rows`]) under their headings.
fn lines(view: &PerceptionView<'_>) -> Vec<Line> {
    let content = view.content();
    let rows = skill_rows(view);
    let triggered = view.own_triggered();
    let mut lines = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| rows[i].path.as_slice());
        for depth in headings(before, &row.path) {
            let name = row.path[depth].clone();
            let marked = |r: &SkillRow| r.in_use && r.path[0] == name;
            lines.push(Line::Heading {
                depth,
                legend: depth == 0 && rows.iter().any(marked),
                name,
            });
        }
        lines.push(Line::Skill(row.clone()));
        for &(skill, id) in &triggered {
            if row.weapon_skill == Some(skill) {
                let ability = Ability::Weapon(skill, id);
                lines.push(Line::Triggered {
                    name: label(content.weapon_ability_phrase(id)),
                    description: ui_msg_in(content, ability.description(content)),
                });
            }
        }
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
    use ascmearc_simulation::World;

    fn showcase() -> World {
        let content = crate::test_support::CONTENT.clone();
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
        let screen = SkillsScreen::new(&world.perception());
        let text = drawn(&screen, 80, 40).join("\n");
        // The showcase's human thief: the class's skills, one of them raised by being human. The
        // name column is as wide as the longest name and a space ("Daggers and knives").
        for expected in [
            " Skills ",
            "  Bluff               11  ────",
            "  Detect traps        17  ────",
            "  Disable device      22  ────",
            "> Concentration       10  ────",
            "  Dodging             29  ────",
            "  Escape artist        6  ────",
            "  Listen               7  ────",
            "  Negotiation          8  ────",
            "  Open lock           17  ────",
            "  Search               6  ────",
            "  Spot                25  ────",
            "  Steal               12  ────",
            "  Stealth             15  ────",
            "Keeping your mind on the task",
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
        let mut screen = SkillsScreen::new(&world.perception());
        for _ in 0..10 {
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
        let none = SkillsScreen::of(Vec::new(), None);
        let text = drawn(&none, 80, 30).join("\n");
        assert!(text.contains("You are not trained in any skill."), "{text}");
        let world = showcase();
        let mut screen = SkillsScreen::new(&world.perception());
        for (cols, rows) in [(48, 12), (30, 8), (5, 3), (0, 0)] {
            assert_eq!(drawn(&screen, cols, rows).len(), rows as usize);
        }
        // In a short console the list scrolls to keep the selection in view.
        let b = Bindings::default();
        for _ in 0..10 {
            screen.handle(&Press::nav(Nav::Down), &b);
        }
        let text = drawn(&screen, 60, 13).join("\n");
        assert!(text.contains("> Stealth"), "{text}");
    }

    fn run(scenario: &str, character: &str, actions: &str) -> World {
        let content = crate::test_support::CONTENT.clone();
        let spec: ascmearc_simulation::character::CharacterSpec =
            character.parse().expect("character");
        let mut world =
            World::start_run(content, scenario, None, Some(&spec), None, true).expect("world");
        for action in ascmearc_simulation::action::parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn line<'a>(text: &'a [String], needle: &str) -> &'a str {
        (text.iter().find(|l| l.contains(needle)))
            .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
    }

    /// One Skills screen: the skills, then the weapon skills, then the fighting styles,
    /// each section headed, each row a value and a meter.
    #[test]
    fn lists_skills_then_weapons_then_fighting_styles() {
        let world = showcase();
        let screen = SkillsScreen::new(&world.perception());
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
        let screen = SkillsScreen::at_weapons(&world.perception());
        let text = drawn(&screen, 80, 40);
        assert!(line(&text, "Daggers and knives").contains("> Daggers"));
    }

    /// The caster styles are with the fighting styles, and the one cast in now is marked:
    /// a paladin in the forge's chain mail, which hinders casting, casts as a Battle caster.
    #[test]
    fn a_caster_style_in_use_is_marked_among_the_fighting_styles() {
        let world = run("forge", "human,paladin", "");
        let screen = SkillsScreen::new(&world.perception());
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
        let mut screen = SkillsScreen::new(&world.perception());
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
