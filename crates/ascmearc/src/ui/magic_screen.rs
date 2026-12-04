//! The Magic page (page 6 of the info pages; the spell scaling design §11): what the
//! player has trained of magic and what they cast with it, read, never used. One column that
//! scrolls (↑↓) on every console, in order: their mana as the status bar shows it; the caster
//! styles (Sniper, Toucher, Battle caster), each with its value and the
//! faint bar of its marks toward the next step, as the Weapons page draws a skill, the one cast in now
//! marked; and the spells known, by level then name (the abilities
//! menu's order), each with its rank (`rank 3`) and the roll it makes
//! now and its mana as the menu's row says them ("4d6 fire, 26 mana, aimed"). Never what a rank
//! gives: perception has none of it, and the wiki documents the rules.
//!
//! A character with no mana and no spells sees no styles and "You know no spells." No key opens
//! it in play: it is reached by its number or Tab from any info page (the Weapons page's hint
//! line names it). Esc or Enter closes it. It is read from the perception
//! snapshot when it opens; no game time passes while it is open, so it cannot go stale.
//!
//! Its words are `assets/lang/en/ui/magic_screen.toml` (`T::…`, [`super::text`]); the styles'
//! and spells' names are their lexicon ids as labels (`text::label`).

use super::abilities_screen::{needs, spell_head};
use super::menu::{HINTS, Nav, Panel, Press};
use super::screens::ScreenAction;
use super::text::{label, magic_screen as T, ui, ui_with};
use super::weapon_skills_screen::{BAR, IN_USE, draw_bar};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_core::ability::Ability;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Width of the name column (a skill's, a spell's), where the panel has room for it: in a
/// narrower one it gives way to the spells' details, down to the longest name ([`name_width`]).
const NAME_W: i32 = 24;
/// Width of a spell's rank column (`rank 10`, a space).
const RANK_W: i32 = 8;
/// Width of a line: indent, name, and a spell's rank, roll, and mana; legends end at its right
/// edge.
const LINE_W: i32 = 2 + NAME_W + RANK_W + 36;
/// Width of the panel's own: the line in the frame and its margins.
const WIDTH: i32 = LINE_W + 6;

/// A row of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    /// The player's mana: `Mana 47/106`.
    Mana(String),
    /// A section's heading (`Schools`), with the legend of the mark while one is marked.
    Section { name: String, legend: bool },
    /// A caster style: its name, its value, how many of the bar's cells its marks fill (`None`
    /// past the last step), and whether it is the style cast in now.
    Skill {
        name: String,
        value: u16,
        filled: Option<u32>,
        in_use: bool,
    },
    /// A spell known: its name, its rank, and what the abilities menu says of it.
    Spell {
        name: String,
        rank: u8,
        detail: String,
    },
    /// A line of its own, dim ("You know no spells.").
    Note(String),
    /// A gap between sections.
    Gap,
}

#[derive(Debug)]
pub struct MagicScreen {
    rows: Vec<Row>,
    /// The first row shown, scrolled with ↑↓ when the rows do not fit.
    top: usize,
    /// How far the list could scroll when it was last drawn (0: it all fits), so ↓ stops at the
    /// end. Drawing knows the console; key presses do not.
    most: AtomicUsize,
}

impl MagicScreen {
    /// The page of what the player perceives of their magic (`None` outside a run: nothing).
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        Self {
            rows: view.map_or(Vec::new(), rows),
            top: 0,
            most: AtomicUsize::new(0),
        }
    }

    /// Applies a key press: ↑↓ scroll a page too long for the console; Esc or Enter closes it.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Up => self.top = self.top.saturating_sub(1),
            Nav::Down => self.top = (self.top + 1).min(self.most.load(Ordering::Relaxed)),
            _ => {}
        }
        ScreenAction::Stay
    }

    pub fn draw(&self, console: &mut Console) {
        // Rows: frame, margin, the rows, a gap, the footer, frame. In a console too short for
        // them all, the gaps between sections, the margin, and the gap above the footer give
        // way; then the rows scroll.
        let compact = self.rows.len() as i32 + 5 > console.rows() as i32;
        let around = if compact { 3 } else { 5 };
        let rows: Vec<&Row> = (self.rows.iter())
            .filter(|r| !(compact && **r == Row::Gap))
            .collect();
        let body = rows.len().max(1) as i32;
        let width = super::info_tabs::panel_width(WIDTH);
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, body + around);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::Magic);
        let room = (panel.h - around).max(0);
        let most = (body - room).max(0) as usize;
        self.most.store(most, Ordering::Relaxed);
        let first = self.top.min(most);
        let top = panel.y + if compact { 1 } else { 2 };
        let x = panel.inner_x();
        let inner = panel.inner_w();
        let name_w = name_width(&self.rows, inner);
        for (y, row) in (top..).zip(rows.iter().skip(first).take(room as usize)) {
            draw_row(console, (x, y), row, inner, name_w);
        }
        // Arrows on the frame where rows are hidden above or below.
        let edge = panel.x + panel.w - 1;
        if first > 0 && room > 0 {
            console.print(edge, top, "↑", TEXT_DIM);
        }
        if first < most && room > 0 {
            console.print(edge, top + room - 1, "↓", TEXT_DIM);
        }
        let close = ui(T::CLOSE);
        let footer = if most > 0 {
            let scroll = ui_with(T::SCROLL, &[("keys", Arg::text(HINTS.up_down()))]);
            format!("{scroll}   {close}")
        } else {
            close
        };
        panel.footer(console, &footer);
    }
}

/// The page's rows for what `view` shows of the player.
fn rows(view: &PerceptionView<'_>) -> Vec<Row> {
    let content = view.content();
    let table = content.weapon_skills();
    let own = view.own_weapon_skills();
    let in_use = view.own_styles_in_use();
    let skill = |id| Row::Skill {
        name: label(content.weapon_skill_phrase(id)),
        value: own.value(id),
        filled: (own.progress(table, id)).map(|(marks, need)| marks * BAR / need.max(1)),
        in_use: in_use.contains(&id),
    };
    let spells: Vec<Row> = (view.abilities().into_iter())
        .filter_map(|own| match own.ability {
            a @ Ability::Spell(spell) => {
                let head = spell_head(view, spell);
                let detail = if needs(a.aim(content)).is_empty() {
                    head
                } else {
                    ui_with(T::AIMED, &[("cost", Arg::text(head))])
                };
                Some(Row::Spell {
                    name: (content.spell_of(spell))
                        .map_or_else(String::new, |s| label(content.spell_phrase(s))),
                    rank: view.own_spell_rank(spell).unwrap_or(1),
                    detail,
                })
            }
            _ => None,
        })
        .collect();
    let mut rows = Vec::new();
    let (mana, max) = view.own_mana();
    if max > 0 {
        let args = [
            ("mana", Arg::Number(i64::from(mana))),
            ("max", Arg::Number(i64::from(max))),
        ];
        rows.extend([Row::Mana(ui_with(T::MANA, &args)), Row::Gap]);
    }
    // The caster styles, for a caster: one who knows a spell, or has marks or a value in one of
    // them (everyone has a little mana; a warrior is no caster).
    let casters: Vec<_> = (table.styles())
        .filter(|&(id, _, style)| style.grip.casts() && own.shows(table, id))
        .map(|(id, _, _)| id)
        .collect();
    let trained = (casters.iter()).any(|&id| {
        own.value(id) > 0 || own.progress(table, id).is_some_and(|(marks, _)| marks > 0)
    });
    let styles: Vec<Row> = casters.into_iter().map(skill).collect();
    if !spells.is_empty() || trained {
        let legend = (styles.iter()).any(|r| matches!(r, Row::Skill { in_use: true, .. }));
        rows.push(Row::Section {
            name: ui(T::CASTER_STYLES),
            legend,
        });
        rows.extend(styles);
        rows.push(Row::Gap);
    }
    rows.push(Row::Section {
        name: ui(T::SPELLS),
        legend: false,
    });
    if spells.is_empty() {
        rows.push(Row::Note(ui(T::NO_SPELLS)));
    }
    rows.extend(spells);
    rows
}

/// Width of the name column in a panel `inner` columns wide inside: [`NAME_W`] where the
/// longest spell's detail fits after it, else as narrow as that detail needs, but never
/// narrower than the longest name and a space (#1910). Every row has the same, so the ranks stay
/// in one column; a detail too long even then is cut by [`Console::print_in`].
fn name_width(rows: &[Row], inner: i32) -> i32 {
    let width = |text: &str| text.chars().count() as i32;
    let (mut name, mut detail) = (0, 0);
    for row in rows {
        match row {
            Row::Skill { name: n, .. } => name = name.max(width(n)),
            Row::Spell {
                name: n, detail: d, ..
            } => {
                name = name.max(width(n));
                detail = detail.max(width(d));
            }
            _ => {}
        }
    }
    (inner - 2 - RANK_W - detail).clamp(name + 1, NAME_W.max(name + 1))
}

/// One row at `(x, y)`, in a panel `inner` columns wide inside, its names `name_w` wide.
fn draw_row(console: &mut Console, (x, y): (i32, i32), row: &Row, inner: i32, name_w: i32) {
    match row {
        Row::Mana(text) => {
            console.print_in(x, y, text, TEXT, inner);
        }
        Row::Section { name, legend } => {
            console.print_in(x, y, name, TEXT_DIM, inner);
            if *legend {
                let legend = ui(T::LEGEND);
                let at = x + LINE_W - legend.chars().count() as i32 - 2;
                console.print(at, y, &IN_USE.to_string(), ACCENT);
                console.print_in(at + 2, y, &legend, TEXT_DIM, x + inner - at - 2);
            }
        }
        Row::Skill {
            name,
            value,
            filled,
            in_use,
        } => {
            // Untrained ones read dimmer, so what the player knows stands out.
            let fg = if *value == 0 { TEXT_DIM } else { TEXT };
            if *in_use {
                console.print(x, y, &IN_USE.to_string(), ACCENT);
            }
            console.print_in(x + 2, y, name, fg, name_w - 1);
            console.print(x + 1 + name_w, y, &format!("{value:>3}"), fg);
            if let Some(filled) = filled {
                draw_bar(console, x + name_w + 6, y, *filled);
            }
        }
        Row::Spell { name, rank, detail } => {
            console.print_in(x + 2, y, name, TEXT, name_w - 1);
            let rank = ui_with(T::RANK, &[("rank", Arg::Number(i64::from(*rank)))]);
            console.print_in(x + 2 + name_w, y, &rank, TEXT_DIM, RANK_W - 1);
            let at = 2 + name_w + RANK_W;
            console.print_in(x + at, y, detail, TEXT_DIM, inner - at);
        }
        Row::Note(text) => {
            console.print_in(x + 2, y, text, TEXT_DIM, inner - 2);
        }
        Row::Gap => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use ascmearc_core::character::CharacterSpec;
    use std::sync::Arc;

    /// A wizard of level 18: four spells.
    const LEVELLED: &str = "xp:200000 levelup:auto";

    fn world(scenario: &str, character: &str, actions: &str) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let spec: CharacterSpec = character.parse().expect("character");
        let mut world =
            World::start_run(content, scenario, None, Some(&spec), None, true).expect("world");
        for action in parse_actions(actions).expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn drawn(screen: &MagicScreen, cols: u32, rows: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console);
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect()
            })
            .collect()
    }

    fn find<'a>(text: &'a [String], needle: &str) -> &'a str {
        (text.iter().find(|l| l.contains(needle)))
            .unwrap_or_else(|| panic!("{needle} in {text:#?}"))
    }

    #[test]
    fn a_wizard_sees_mana_styles_and_spells_in_order() {
        let world = world("showcase", "human,female,wizard", LEVELLED);
        let screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 120, 50);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(find(&text, " Magic ").contains('─'));
        assert!(find(&text, "Mana ").contains('/'));
        assert!(at("Mana ") < at("Caster styles"));
        assert!(at("Caster styles") < at("Spells") && at("Spells") < at("Magic missile"));
        assert!(at("Evocation").is_none(), "no schools: {text:#?}");
        assert!(find(&text, "Sniper").contains("Sniper                  10"));
        // A spell's row is the abilities menu's: its roll, its mana, aimed.
        let missile = find(&text, "Magic missile");
        assert!(missile.contains(" mana, aimed"), "{missile}");
        assert!(find(&text, "Esc close").contains("Esc close"));
        assert!(at(&ui(T::NO_SPELLS)).is_none());
    }

    #[test]
    fn armour_that_hinders_casting_marks_battle_caster() {
        // A paladin out of their armour hinders nothing: no mark, no legend.
        let bare = world(
            "forge",
            "human,male,paladin",
            "remove:body remove:head remove:hands remove:off_hand",
        );
        let text = drawn(&MagicScreen::new(Some(&bare.perception())), 120, 50);
        find(&text, "Battle caster");
        assert!(!text.join("\n").contains(IN_USE));
        // In the paladin's kit, 9.5 kg, a hindrance of 19 % (#2820): Battle caster marked, and
        // the heading's legend.
        let mail = world("forge", "human,male,paladin", "");
        let text = drawn(&MagicScreen::new(Some(&mail.perception())), 120, 50);
        let marked = format!("{IN_USE} Battle caster");
        assert!(find(&text, "Battle caster").contains(&marked), "{text:#?}");
        let legend = format!("{IN_USE} {}", ui(T::LEGEND));
        assert!(find(&text, "Caster styles").contains(&legend));
        assert_eq!(text.iter().filter(|l| l.contains(IN_USE)).count(), 2);
    }

    #[test]
    fn a_warrior_sees_no_styles_and_no_spells() {
        let world = world("showcase", "human,male,warrior", "");
        let screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 120, 50);
        find(&text, &ui(T::NO_SPELLS));
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(at("Caster styles").is_none() && at("Sniper").is_none());
        for hidden in ["+", "%", "to-hit", "marks"] {
            assert!(!text.join("\n").contains(hidden), "{hidden:?}");
        }
    }

    #[test]
    fn at_80_columns_the_names_give_way_to_a_long_detail() {
        // #1910: Arcane bolt's detail was cut after a 24-column name column at 80 columns.
        let world = world("showcase", "human,female,wizard", LEVELLED);
        let screen = MagicScreen::new(Some(&world.perception()));
        let bolt = "6d6 force, shoves on a big hit, 11 mana, aimed";
        let wide = drawn(&screen, 120, 50);
        let row = find(&wide, "Arcane bolt");
        assert!(
            row.contains(&format!("Arcane bolt             rank 1  {bolt}")),
            "{row}"
        );
        let narrow = drawn(&screen, 80, 50);
        let row = find(&narrow, "Arcane bolt");
        assert!(row.contains(bolt) && !row.contains('…'), "{row}");
        // The styles' values end in the spells' rank column (Sniper 10).
        let rank = row.find("rank 1").expect("a rank") + 1;
        let sniper = find(&narrow, "Sniper").as_bytes();
        assert!(sniper[rank].is_ascii_digit() && sniper[rank - 1].is_ascii_digit());
        assert!(sniper[rank - 2] == b' ' && sniper[rank + 1] == b' ');
    }

    #[test]
    fn a_page_too_long_scrolls_and_closes_on_esc_or_enter() {
        let world = world("showcase", "human,female,wizard", LEVELLED);
        let mut screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 12);
        let has = |text: &[String], needle: &str| text.iter().any(|l| l.contains(needle));
        assert!(
            has(&text, "Caster styles") && !has(&text, "Shatter"),
            "{text:#?}"
        );
        assert!(has(&text, "↑↓ scroll"));
        for _ in 0..60 {
            assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        }
        let text = drawn(&screen, 80, 12);
        assert!(has(&text, "Shatter") && !has(&text, "Mana "), "{text:#?}");
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Close);
        assert_eq!(screen.handle(&Press::nav(Nav::Enter)), ScreenAction::Close);
        // Outside a run, and in tiny consoles, it draws without a panic.
        let empty = MagicScreen::new(None);
        for (cols, rows) in [(30, 8), (5, 3), (0, 0)] {
            assert_eq!(drawn(&empty, cols, rows).len(), rows as usize);
            assert_eq!(drawn(&screen, cols, rows).len(), rows as usize);
        }
    }
}
