//! The Magic page (page 5 of the info pages; the spell scaling design §11): what the player
//! casts, read, never used. One column that scrolls (↑↓) on every console, in order: their mana
//! as the status bar shows it, and the spells known, by level then name (the abilities menu's
//! order), each as the Skills screen shows a skill (#3359): its value and, dimmer, the short
//! meter of how practised it is (`10  ━───`), then the roll it makes now and its mana as the
//! menu's row says them ("4d6 fire, 26 mana, aimed"), a detail too long for its row going on
//! under itself (#3144). Never what a value gives or a mark: perception has none of it,
//! and the wiki documents the rules. The caster styles (Sniper, Toucher, Battle caster) are on
//! the Skills screen with the other fighting styles (the skill scale design §11, #2841).
//!
//! A character with no mana and no spells sees "You know no spells." No key opens it in play: it
//! is reached by its number or Tab from any info page. Esc or Enter closes it. It is read from
//! the perception snapshot when it opens; no game time passes while it is open, so it cannot go
//! stale.
//!
//! Its words are `assets/lang/en/ui/magic_screen.toml` (`T::…`, [`super::text`]); the spells'
//! names are their lexicon ids as labels (`text::label`).

use super::abilities_screen::{needs, spell_head};
use super::menu::{HINTS, Nav, Panel, Press};
use super::screens::ScreenAction;
use super::skills_screen::meter;
use super::text::{label, magic_screen as T, ui, ui_with};
use super::{TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_core::ability::Ability;
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Width of the name column (a spell's), where the panel has room for it: in a
/// narrower one it gives way to the spells' details, down to the longest name ([`name_width`]).
const NAME_W: i32 = 24;
/// Width of a spell's value column (`255  ━━──`, two spaces).
const VALUE_W: i32 = 11;
/// Width of a line: indent, name, and a spell's value, roll, and mana.
const LINE_W: i32 = 2 + NAME_W + VALUE_W + 36;
/// Width of the panel's own: the line in the frame and its margins.
const WIDTH: i32 = LINE_W + 6;

/// A row of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Row {
    /// The player's mana: `Mana 47/106`.
    Mana(String),
    /// A section's heading (`Spells`).
    Section(String),
    /// A spell known: its name, its value and how practised it is (in quarters), and what the
    /// abilities menu says of it.
    Spell {
        name: String,
        value: u8,
        progress: u8,
        detail: String,
    },
    /// A line of its own, dim ("You know no spells.").
    Note(String),
    /// More of the spell detail above it, where its row had no room for the rest (#3144).
    More(String),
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
        let width = super::info_tabs::panel_width(WIDTH);
        let inner = (width.min(console.cols() as i32) - 4).max(1);
        let name_w = name_width(&self.rows, inner);
        let lines = lines(&self.rows, inner - 2 - name_w - VALUE_W);
        let compact = lines.len() as i32 + 5 > console.rows() as i32;
        let around = if compact { 3 } else { 5 };
        let rows: Vec<&Row> = (lines.iter())
            .filter(|r| !(compact && **r == Row::Gap))
            .collect();
        let body = rows.len().max(1) as i32;
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, body + around);
        super::info_tabs::draw_tabs(console, &panel, super::ScreenName::Magic);
        let room = (panel.h - around).max(0);
        let most = (body - room).max(0) as usize;
        self.most.store(most, Ordering::Relaxed);
        let first = self.top.min(most);
        let top = panel.y + if compact { 1 } else { 2 };
        let x = panel.inner_x();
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
                    value: view.own_spell(spell).map_or(0, |t| t.value),
                    progress: view.own_spell_progress(spell).unwrap_or(0),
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
    rows.push(Row::Section(ui(T::SPELLS)));
    if spells.is_empty() {
        rows.push(Row::Note(ui(T::NO_SPELLS)));
    }
    rows.extend(spells);
    rows
}

/// `rows` as drawn, a spell's detail wider than `room` broken at its words onto [`Row::More`]
/// lines under it (#3144); a single word wider than the room is still cut by
/// [`Console::print_in`].
fn lines(rows: &[Row], room: i32) -> Vec<Row> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        match row {
            Row::Spell {
                name,
                value,
                progress,
                detail,
            } if detail.chars().count() as i32 > room => {
                let mut parts = super::menu::wrap(detail, room).into_iter();
                out.push(Row::Spell {
                    name: name.clone(),
                    value: *value,
                    progress: *progress,
                    detail: parts.next().unwrap_or_default(),
                });
                out.extend(parts.map(Row::More));
            }
            _ => out.push(row.clone()),
        }
    }
    out
}

/// Width of the name column in a panel `inner` columns wide inside: [`NAME_W`] where the
/// longest spell's detail fits after it, else as narrow as that detail needs, but never
/// narrower than the longest name and a space (#1910). Every row has the same, so the values
/// stay in one column; a detail too long even then goes on under itself ([`lines`]).
fn name_width(rows: &[Row], inner: i32) -> i32 {
    let width = |text: &str| text.chars().count() as i32;
    let (mut name, mut detail) = (0, 0);
    for row in rows {
        if let Row::Spell {
            name: n, detail: d, ..
        } = row
        {
            name = name.max(width(n));
            detail = detail.max(width(d));
        }
    }
    (inner - 2 - VALUE_W - detail).clamp(name + 1, NAME_W.max(name + 1))
}

/// One row at `(x, y)`, in a panel `inner` columns wide inside, its names `name_w` wide.
fn draw_row(console: &mut Console, (x, y): (i32, i32), row: &Row, inner: i32, name_w: i32) {
    match row {
        Row::Mana(text) => {
            console.print_in(x, y, text, TEXT, inner);
        }
        Row::Section(name) => {
            console.print_in(x, y, name, TEXT_DIM, inner);
        }
        Row::Spell {
            name,
            value,
            progress,
            detail,
        } => {
            console.print_in(x + 2, y, name, TEXT, name_w - 1);
            console.print_in(x + 2 + name_w, y, &format!("{value:>3}"), TEXT, 3);
            console.print_in(x + 2 + name_w + 5, y, &meter(*progress), TEXT_DIM, 4);
            let at = 2 + name_w + VALUE_W;
            console.print_in(x + at, y, detail, TEXT_DIM, inner - at);
        }
        Row::More(detail) => {
            let at = 2 + name_w + VALUE_W;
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

    /// A witch of level 18: eight spells (a wizard learns no more past level 1, #3112).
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
    fn a_caster_sees_mana_styles_and_spells_in_order() {
        let world = world("showcase", "human,female,witch", LEVELLED);
        let screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 120, 50);
        let at = |needle: &str| text.iter().position(|l| l.contains(needle));
        assert!(find(&text, " Magic ").contains('─'));
        assert!(find(&text, "Mana ").contains('/'));
        assert!(at("Mana ") < at("Spells") && at("Spells") < at("Flay"));
        assert!(at("Necromancy").is_none(), "no schools: {text:#?}");
        assert!(
            at("Sniper").is_none(),
            "the caster styles are the Skills screen's"
        );
        // A spell's row is the abilities menu's: its roll, its mana, aimed.
        let flay = find(&text, "Flay");
        assert!(flay.contains(" mana, aimed"), "{flay}");
        assert!(find(&text, "Esc close").contains("Esc close"));
        assert!(at(&ui(T::NO_SPELLS)).is_none());
    }

    #[test]
    fn a_warrior_sees_no_spells() {
        let world = world("showcase", "human,male,warrior", "");
        let screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 120, 50);
        find(&text, &ui(T::NO_SPELLS));
        for hidden in ["+", "%", "to-hit", "marks"] {
            assert!(!text.join("\n").contains(hidden), "{hidden:?}");
        }
    }

    #[test]
    fn at_80_columns_the_names_give_way_to_a_long_detail() {
        // #1910: a long detail was cut after a 24-column name column at 80 columns.
        let world = world("showcase", "human,female,witch", LEVELLED);
        let screen = MagicScreen::new(Some(&world.perception()));
        let burst = "6d6 necrotic, bites the wounded, 16 mana, aimed";
        let wide = drawn(&screen, 120, 50);
        let row = find(&wide, "Charnel burst");
        assert!(
            row.contains(&format!("Charnel burst            10  ────  {burst}")),
            "{row}"
        );
        let narrow = drawn(&screen, 80, 50);
        let row = find(&narrow, "Charnel burst");
        assert!(row.contains(burst) && !row.contains('…'), "{row}");
    }

    #[test]
    fn a_detail_too_long_for_its_row_goes_on_under_itself() {
        // #3144: a detail with no room left after the narrowest names was cut with `…`.
        let world = world("showcase", "human,female,witch", LEVELLED);
        let screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 60, 50);
        let at = (text.iter().position(|l| l.contains("Charnel burst"))).expect("Charnel burst");
        let (row, more) = (&text[at], &text[at + 1]);
        let column =
            |line: &str, needle: &str| line.find(needle).map(|i| line[..i].chars().count());
        assert!(row.contains("6d6 necrotic,") && !row.contains('…'), "{row}");
        assert!(more.contains("16 mana, aimed"), "{more}");
        assert_eq!(column(row, "6d6"), column(more, "wounded"), "{row}\n{more}");
    }

    #[test]
    fn a_page_too_long_scrolls_and_closes_on_esc_or_enter() {
        let world = world("showcase", "human,female,witch", LEVELLED);
        let mut screen = MagicScreen::new(Some(&world.perception()));
        let text = drawn(&screen, 80, 8);
        let has = |text: &[String], needle: &str| text.iter().any(|l| l.contains(needle));
        assert!(has(&text, "Mana ") && !has(&text, "Soulglass"), "{text:#?}");
        assert!(has(&text, "↑↓ scroll"));
        for _ in 0..60 {
            assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        }
        let text = drawn(&screen, 80, 8);
        assert!(has(&text, "Soulglass") && !has(&text, "Mana "), "{text:#?}");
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
