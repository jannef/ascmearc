//! The weapon skills screen (`W`): the player's weapon skills and fighting styles, ADOM-like: by
//! section (melee, missile and thrown, shields, fighting styles), each with its value, 0 to 999
//! (100 a master), and a faint bar of their marks toward the next step; the styles the player
//! fights in now are marked. Never what a value gives: perception has none of it, and the wiki
//! documents the rules. The caster
//! styles are on the Magic page (`magic_screen`), which the hint line names.
//!
//! Two columns where the console is wide enough (the weapons on the left, shields and styles on
//! the right), else one. In a console too short for every row the gaps and margins give way,
//! then the list scrolls (↑↓). Read-only: Esc, Enter, or its own key closes it. It is read from
//! the perception snapshot when it opens; no game time passes while it is open, so it cannot go
//! stale.
//!
//! Its words are `assets/lang/en/ui/weapon_skills_screen.toml` (`T::…`, [`super::text`]); the
//! skills' names are their lexicon ids as labels (`text::label`), the sections' core's words
//! (`Section::name`, a message id).

use super::menu::{HINTS, Nav, Panel, Press};
use super::screens::ScreenAction;
use super::text::{label, ui, ui_with, weapon_skills_screen as T};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::color::Rgb;
use ascmearc_core::content::{Content, Section, WeaponSkillDef, WeaponSkillId};
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::weapon_skills::WeaponSkills;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Cells of the marks bar.
pub const BAR: u32 = 10;
/// The bar's glyphs: marks earned, and still to earn.
pub const BAR_DONE: char = '━';
pub const BAR_LEFT: char = '─';
/// The bar's colors: a muted gold for marks earned, barely there for the rest (subtle on
/// purpose: it is a hint of progress, not a number).
const BAR_DONE_FG: Rgb = Rgb::new(0x9a, 0x80, 0x48);
const BAR_LEFT_FG: Rgb = Rgb::new(0x3c, 0x3a, 0x40);
/// The mark of a fighting style in use, before its name.
pub const IN_USE: char = '•';

/// Width of the name column.
const NAME_W: i32 = 24;
/// Width of a column of skills: indent, name, value, bar.
const COLUMN_W: i32 = 2 + NAME_W + 4 + BAR as i32;
/// Cells between the two columns.
const GUTTER: i32 = 4;
/// Width of the panel with one column of skills, and with two.
const WIDTH: i32 = COLUMN_W + 6;
const WIDTH_TWO: i32 = 2 * COLUMN_W + GUTTER + 4;

/// A row of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    /// A section's heading (`Melee`), and the legend of the in-use mark for the styles' while
    /// one is in use.
    Section { name: String, legend: bool },
    /// A skill: its name, its value, how many of the bar's cells its marks fill (`None` past
    /// the last step: nothing more to earn), and whether it is a fighting style in use.
    Skill {
        name: String,
        value: u16,
        filled: Option<u32>,
        in_use: bool,
    },
    /// A gap between sections.
    Gap,
}

#[derive(Debug)]
pub struct WeaponSkillsScreen {
    /// The rows of the left column (melee, missile and thrown) and of the right one (shields,
    /// fighting styles); one column stacks them.
    columns: [Vec<Row>; 2],
    /// The first row shown, scrolled with ↑↓ when the rows do not fit.
    top: usize,
    /// How far the list could scroll when it was last drawn (0: it all fits), so ↓ stops at the
    /// end. Drawing knows the console; key presses do not.
    most: AtomicUsize,
}

impl WeaponSkillsScreen {
    /// The screen for what the player perceives of their weapon skills (`None` outside a run:
    /// no skills).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        match view {
            Some(view) => Self::of(
                view.content(),
                view.own_weapon_skills(),
                &view.own_styles_in_use(),
            ),
            None => Self::with([Vec::new(), Vec::new()]),
        }
    }

    fn with(columns: [Vec<Row>; 2]) -> Self {
        Self {
            columns,
            top: 0,
            most: AtomicUsize::new(0),
        }
    }

    /// The screen for values and marks `own` in the skills of `content`'s table, the styles `in_use`
    /// marked.
    fn of(content: &Content, own: &WeaponSkills, in_use: &[WeaponSkillId]) -> Self {
        let table = content.weapon_skills();
        let mut columns: [Vec<Row>; 2] = [Vec::new(), Vec::new()];
        for section in Section::ALL {
            // The caster styles are where a spell is cast from: the Magic page's.
            let casts = |def: &WeaponSkillDef| def.style.as_ref().is_some_and(|s| s.grip.casts());
            let skills: Vec<Row> = (table.ids())
                .filter(|&(id, def)| def.role.section() == section && !casts(def) && own.holds(id))
                .map(|(id, _)| Row::Skill {
                    name: label(content.weapon_skill_phrase(id)),
                    value: own.value(id),
                    filled: (own.progress(table, id))
                        .map(|(marks, auto_at)| marks * BAR / auto_at.max(1)),
                    in_use: in_use.contains(&id),
                })
                .collect();
            if skills.is_empty() {
                continue;
            }
            let rows = &mut columns[usize::from(section >= Section::Shields)];
            if !rows.is_empty() {
                rows.push(Row::Gap);
            }
            let legend = (skills.iter()).any(|r| matches!(r, Row::Skill { in_use: true, .. }));
            rows.push(Row::Section {
                name: label(section.name()),
                legend,
            });
            rows.extend(skills);
        }
        Self::with(columns)
    }

    /// Applies a key press: ↑↓ scroll a list too long for the console; Esc, Enter, or the
    /// screen's own key closes it.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let own_key = press
            .binding
            .as_ref()
            .is_some_and(|key| bindings.owner(key) == Some(KeyCommand::WeaponSkills));
        match press.nav {
            _ if own_key => return ScreenAction::Close,
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.top = self.top.saturating_sub(1),
            Nav::Down => self.top = (self.top + 1).min(self.most.load(Ordering::Relaxed)),
            _ => {}
        }
        ScreenAction::Stay
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        // Two columns where they fit side by side, else one: the right column under the left.
        let [left, right] = &self.columns;
        let two = console.cols() as i32 >= WIDTH_TWO;
        let columns: Vec<Vec<&Row>> = if two {
            vec![left.iter().collect(), right.iter().collect()]
        } else {
            let gap = (!left.is_empty() && !right.is_empty()).then_some(&Row::Gap);
            vec![left.iter().chain(gap).chain(right).collect()]
        };
        // Rows: frame, margin, the rows (or a note when there are none), a gap, the footer,
        // frame. In a console too short for them all, the gaps between sections, the margin, and
        // the gap above the footer give way; then the rows scroll.
        let tallest = |columns: &[Vec<&Row>]| columns.iter().map(Vec::len).max().unwrap_or(0);
        let compact = tallest(&columns) as i32 + 5 > console.rows() as i32;
        let around = if compact { 3 } else { 5 };
        let columns: Vec<Vec<&Row>> = (columns.into_iter())
            .map(|rows| {
                (rows.into_iter())
                    .filter(|r| !(compact && **r == Row::Gap))
                    .collect()
            })
            .collect();
        let body = tallest(&columns).max(1) as i32;
        let width = super::info_tabs::panel_width(if two { WIDTH_TWO } else { WIDTH });
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, body + around);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::WeaponSkills);
        let room = (panel.h - around).max(0);
        let most = (body - room).max(0) as usize;
        self.most.store(most, Ordering::Relaxed);
        let first = self.top.min(most);
        let top = panel.y + if compact { 1 } else { 2 };
        if left.is_empty() && right.is_empty() && room > 0 {
            let none = ui(T::NONE);
            console.print_in(panel.inner_x(), top, &none, TEXT_DIM, panel.inner_w());
        }
        for (i, rows) in columns.iter().enumerate() {
            let x = panel.inner_x() + i as i32 * (COLUMN_W + GUTTER);
            for (y, row) in (top..).zip(rows.iter().skip(first).take(room as usize)) {
                draw_row(console, x, y, row);
            }
        }
        // Arrows on the frame where rows are hidden above or below.
        let edge = panel.x + panel.w - 1;
        if first > 0 && room > 0 {
            console.print(edge, top, "↑", TEXT_DIM);
        }
        if first < most && room > 0 {
            console.print(edge, top + room - 1, "↓", TEXT_DIM);
        }
        let mut close = match bindings.keys_of(KeyCommand::WeaponSkills).first() {
            Some(key) => ui_with(T::CLOSE_OWN, &[("own", Arg::text(key.display()))]),
            None => ui(T::CLOSE),
        };
        // The spells' skills and the caster styles are on the Magic page.
        if let Some(magic) = super::info_tabs::hint(super::ScreenName::Magic) {
            close = format!("{magic}   {close}");
        }
        let footer = if most > 0 {
            let scroll = ui_with(T::SCROLL, &[("keys", Arg::text(HINTS.up_down()))]);
            format!("{scroll}   {close}")
        } else {
            close
        };
        panel.footer(console, &footer);
    }
}

/// One row of a column at (`x`, `y`).
fn draw_row(console: &mut Console, x: i32, y: i32, row: &Row) {
    match row {
        Row::Section { name, legend } => {
            console.print_in(x, y, name, TEXT_DIM, COLUMN_W);
            if *legend {
                let text = ui(T::IN_USE);
                let at = x + COLUMN_W - text.chars().count() as i32 - 2;
                console.print(at, y, &IN_USE.to_string(), ACCENT);
                console.print_in(at + 2, y, &text, TEXT_DIM, x + COLUMN_W - at - 2);
            }
        }
        Row::Skill {
            name,
            value,
            filled,
            in_use,
        } => {
            // Untrained skills read dimmer, so what the player knows stands out.
            let fg = if *value == 0 { TEXT_DIM } else { TEXT };
            if *in_use {
                console.print(x, y, &IN_USE.to_string(), ACCENT);
            }
            console.print_in(x + 2, y, name, fg, NAME_W - 1);
            console.print(x + 1 + NAME_W, y, &format!("{value:>3}"), fg);
            if let Some(filled) = filled {
                draw_bar(console, x + NAME_W + 6, y, *filled);
            }
        }
        Row::Gap => {}
    }
}

/// The marks bar at (`x`, `y`): `filled` of [`BAR`] cells earned (the Magic page's too).
pub(super) fn draw_bar(console: &mut Console, x: i32, y: i32, filled: u32) {
    for i in 0..BAR {
        let (glyph, fg) = if i < filled {
            (BAR_DONE, BAR_DONE_FG)
        } else {
            (BAR_LEFT, BAR_LEFT_FG)
        };
        console.print(x + i as i32, y, &glyph.to_string(), fg);
    }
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

    /// The screen of one who holds every weapon skill and style at 10 but the hidden Two
    /// Shields (the caster styles are the Magic page's): every row the screen can list.
    fn everything() -> WeaponSkillsScreen {
        let content = ascmearc_assets::content().expect("content");
        let table = content.weapon_skills();
        let held = (table.ids())
            .filter(|(_, def)| !def.hidden)
            .map(|(id, _)| (id, 10));
        WeaponSkillsScreen::of(&content, &WeaponSkills::from_values(held), &[])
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

    fn drawn(screen: &WeaponSkillsScreen, cols: u32, rows: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        text(&console)
    }

    /// Every skill row of the screen, in both columns.
    fn skill_rows(screen: &WeaponSkillsScreen) -> usize {
        (screen.columns.iter().flatten())
            .filter(|r| matches!(r, Row::Skill { .. }))
            .count()
    }

    #[test]
    fn lists_every_skill_held_by_section_with_its_value_and_a_bar() {
        // The showcase thief: daggers 20 and thrown 10, and Duelist 10. In one column (80 wide).
        let world = showcase();
        let screen = WeaponSkillsScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 40);
        let row = |needle: &str| {
            text.iter()
                .find(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
                .clone()
        };
        assert!(row(" Weapon skills ").contains('─'));
        for heading in ["Melee", "Missile and thrown", "Fighting styles"] {
            row(heading);
        }
        assert!(row("Duelist").contains("Duelist                 10"));
        let daggers = row("Daggers and knives");
        assert!(daggers.contains("Daggers and knives      20"), "{daggers}");
        assert!(row("Thrown weapons").contains(" 10 "));
        // No marks yet: an empty bar of ten.
        assert!(daggers.contains(&BAR_LEFT.to_string().repeat(BAR as usize)));
        assert!(!daggers.contains(BAR_DONE));
        row("W or Esc close");
        // Only the skills held (#2840): no long blades, no shield section.
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Long blades").is_none() && at("Shields").is_none());
        assert_eq!(skill_rows(&screen), 3);
        row("6 Magic");
        // Sections in order, every skill held once, but the three caster styles, which are the
        // Magic page's.
        let screen = everything();
        let text = drawn(&screen, 80, 60);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Melee") < at("Missile and thrown") && at("Missile and thrown") < at("Shields"));
        assert!(at("Shields") < at("Fighting styles") && at("Fighting styles") < at("Duelist"));
        let skills = world.content().weapon_skills().skills().len();
        assert_eq!(
            skill_rows(&screen),
            skills - 1 - 3,
            "all but Two Shields and the casters"
        );
        assert!(at("Battle caster").is_none() && at("Sniper").is_none());
    }

    #[test]
    fn marks_the_fighting_styles_in_use() {
        // Bare hands: a brawler.
        let world = showcase();
        let content = world.content();
        let table = content.weapon_skills();
        let id = |name: &str| table.id(name).expect(name);
        let held = WeaponSkills::from_values([(id("brawler"), 1), (id("duelist"), 10)]);
        let screen = WeaponSkillsScreen::of(content, &held, &[id("brawler")]);
        let text = drawn(&screen, 80, 40);
        let row = |needle: &str| {
            text.iter()
                .find(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
                .clone()
        };
        assert!(row("Brawler").contains(&format!("{IN_USE} Brawler")));
        assert!(!row("Duelist").contains(IN_USE));
        assert!(row("Fighting styles").contains(&format!("{IN_USE} in use")));
        // Only styles are ever marked, and no heading but the styles' has the legend.
        let marked = text.iter().filter(|l| l.contains(IN_USE)).count();
        assert_eq!(marked, 2, "{text:#?}");
        // With none in use there is no legend.
        let none = WeaponSkillsScreen::of(content, &WeaponSkills::default(), &[]);
        let text = drawn(&none, 80, 40).join("\n");
        assert!(!text.contains(IN_USE), "{text}");
    }

    #[test]
    fn the_bar_fills_with_marks_toward_the_automatic_roll() {
        let content = ascmearc_assets::content().expect("content");
        let table = content.weapon_skills();
        let (daggers, bows) = (
            table.id("daggers").expect("daggers"),
            table.id("bows").expect("bows"),
        );
        let mut skills = WeaponSkills::from_values([(daggers, 20), (bows, 100)]);
        // Daggers 20 rolls by itself at 570 marks: 228 fill four cells of ten.
        skills.add_marks(daggers, 228);
        let screen = WeaponSkillsScreen::of(&content, &skills, &[]);
        let text = drawn(&screen, 80, 40).join("\n");
        let done = BAR_DONE.to_string().repeat(4);
        let left = BAR_LEFT.to_string().repeat(6);
        assert!(text.contains(&format!("{done}{left}")), "{text}");
        let bows_row = text.lines().find(|l| l.contains("Bows")).expect("bows");
        let empty = BAR_LEFT.to_string().repeat(10);
        assert!(
            bows_row.contains("100") && bows_row.contains(&empty),
            "{bows_row}"
        );
    }

    #[test]
    fn never_shows_what_a_value_gives() {
        let text = drawn(
            &WeaponSkillsScreen::new(Some(&showcase().perception())),
            80,
            40,
        )
        .join("\n");
        for hidden in ["+", "%", "to-hit", "damage", "Parry", "marks"] {
            assert!(!text.contains(hidden), "{hidden:?} in\n{text}");
        }
    }

    #[test]
    fn closes_on_its_key_esc_or_enter_and_draws_in_small_consoles() {
        let b = Bindings::default();
        let mut screen = WeaponSkillsScreen::new(None);
        assert_eq!(screen.handle(&Press::typed('a'), &b), ScreenAction::Stay);
        let own = Press {
            binding: KeyBinding::from_text("W"),
            ..Press::typed('W')
        };
        assert_eq!(screen.handle(&own, &b), ScreenAction::Close);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &b),
            ScreenAction::Close
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter), &b),
            ScreenAction::Close
        );
        let empty = drawn(&screen, 60, 12).join("\n");
        assert!(empty.contains("You know no weapon skills."), "{empty}");
        let screen = everything();
        for (cols, rows) in [(48, 15), (30, 8), (5, 3), (0, 0)] {
            assert_eq!(drawn(&screen, cols, rows).len(), rows as usize);
        }
        // 96 by 24: two columns, the weapons on the left, shields and styles on the right, and
        // everything fits, gaps and all.
        let text = drawn(&screen, 96, 24);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        for needle in ["Shield bashing", "Staff Fighter", "Slings"] {
            assert!(at(needle) < at("W or Esc close"), "{needle}: {text:#?}");
        }
        assert_eq!(at("Melee"), at("Shields"), "side by side");
        // A margin above the rows, a gap below them, then the footer.
        assert_eq!(at("Melee"), at(" Weapon skills ").map(|y| y + 2));
        assert_eq!(at("W or Esc close"), at("Thrown weapons").map(|y| y + 2));
        assert_eq!(at("Missile and thrown"), at("Unarmed").map(|y| y + 2));
        let (melee, shields) = (&text[at("Melee").expect("melee")], "Shields");
        assert!(melee.find("Melee") < melee.find(shields));
        // One column, tall enough: everything, the styles last.
        let text = drawn(&screen, 60, 40);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Shield bashing") < at("Fighting styles"));
        assert!(at("Staff Fighter") < at("W or Esc close"));
        // 64 by 32 (the default 1280×720 window at the default font): one column, the gaps and
        // margins give way (#571), and with the caster styles on the Magic page every row fits.
        let text = drawn(&screen, 64, 32);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert_eq!(at("Missile and thrown"), at("Unarmed").map(|y| y + 1));
        assert_eq!(at("Daggers and knives"), at("Melee").map(|y| y + 1));
        assert!(at("Staff Fighter") < at("W or Esc close"), "{text:#?}");
        assert!(!text.iter().any(|l| l.contains("scroll")), "{text:#?}");
    }

    #[test]
    fn a_list_too_long_for_the_console_scrolls() {
        // 48 by 24 (960×540): the list is longer than the panel.
        let b = Bindings::default();
        let mut screen = everything();
        let text = drawn(&screen, 48, 24);
        let has = |text: &[String], needle: &str| text.iter().any(|l| l.contains(needle));
        assert!(has(&text, "Melee") && !has(&text, "Staff Fighter"));
        assert!(has(&text, "↑↓ scroll") && has(&text, "↓") && has(&text, "Esc close"));
        // ↑ at the top stays; ↓ scrolls a row at a time, down to the last row and no further.
        assert_eq!(screen.handle(&Press::nav(Nav::Up), &b), ScreenAction::Stay);
        for _ in 0..40 {
            assert_eq!(
                screen.handle(&Press::nav(Nav::Down), &b),
                ScreenAction::Stay
            );
        }
        let text = drawn(&screen, 48, 24);
        assert!(
            has(&text, "Staff Fighter") && !has(&text, "Melee"),
            "{text:#?}"
        );
        let last = text.iter().position(|l| l.contains("Staff Fighter"));
        let footer = text.iter().position(|l| l.contains("Esc close"));
        assert_eq!(
            last.map(|y| y + 1),
            footer,
            "the last row right above the footer"
        );
        // One ↑ shows one row more at the top.
        screen.handle(&Press::nav(Nav::Up), &b);
        let up = drawn(&screen, 48, 24);
        assert!(!has(&up, "Staff Fighter"));
        let at = |text: &[String]| text.iter().position(|l| l.contains("Shield bashing"));
        assert_eq!(at(&up), at(&text).map(|y| y + 1));
    }
}
