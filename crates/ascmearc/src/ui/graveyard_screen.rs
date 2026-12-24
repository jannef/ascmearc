//! The Graveyard screen, from the main menu
//! once anyone has died: every fallen character of `graveyard.toml` (`crate::graveyard`), and
//! among them every departed one whose ending was a loss (`graveyard::losses`; winners are not
//! listed here), the highest score first (`graveyard::by_score`). Each takes a
//! few lines: the name, race and class, level, and score ("—" for an entry written before it); then what killed them and
//! where, or the ending's `record` line; then when, by the wall clock, and at what age.
//!
//! Read-only: nothing is chosen. The list is shown a page at a time, as many entries as fit
//! the console; the menu's up and down keys and the list page keys (`>`/PageDown, `<`/PageUp)
//! turn the page, Esc or Enter closes it.
//!
//! The words come from the content where its ids are known; an id another version wrote and
//! this one lacks falls back to the entry's own words (its `killer`) or to plain "Died".

use super::menu::{ESC_BACK, HINTS, Nav, Panel, Press, wrap};
use super::screens::ScreenAction;
use super::text::{data_line, graveyard_screen as T, label, ui, ui_with};
use super::{TEXT, TEXT_DIM};
use crate::graveyard::{Departed, Fallen, PROFANE, STONE};
use crate::render::console::Console;
use crate::save::played_text;
use crate::settings::Clock;
use ascmearc_simulation::character::MAX_NAME;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::content::data_line::status_death;
use ascmearc_simulation::lang::{Arg, Phrase};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The widest the panel gets.
const WIDTH: i32 = 80;
/// Rows of the panel besides the list: frame, margin, a gap and the footer, frame.
const EXTRA: i32 = 5;
/// Where the race and class column begins (from the panel's inner edge): clear of the longest
/// name.
const RACE_X: i32 = MAX_NAME as i32 + 2;
/// How wide the score column is, with the gap before it.
const SCORE_W: i32 = 14;
/// How far an entry's further lines are indented.
const INDENT: i32 = 2;

/// One of the fallen, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    name: String,
    /// Race and class: `Dwarf Warrior`, `Elf Bard`.
    what: String,
    level: u32,
    xp: u32,
    /// The run's score; `None` for an entry written before it.
    score: Option<u32>,
    /// What killed them and where: `Killed by a kobold in Fyrdelf 3, The Ascmearc.`
    death: String,
    age: u32,
    /// Wall-clock seconds since 1970 (UTC); 0 unknown.
    when: u64,
    /// They left by an ending rather than died: "Left ..." for "Died ...".
    left: bool,
}

impl Entry {
    fn new(fallen: &Fallen, content: &Content) -> Self {
        let death = ui_with(
            T::DEATH_LINE,
            &[("death", Arg::text(death_words(fallen, content)))],
        );
        let name = if fallen.name.is_empty() {
            ui(T::SOMEONE)
        } else {
            fallen.name.clone()
        };
        Self {
            name,
            what: what(content, &fallen.race, &fallen.class),
            level: fallen.level,
            xp: fallen.xp,
            score: fallen.score,
            death,
            age: fallen.age,
            when: fallen.when,
            left: false,
        }
    }

    /// One who left by an ending: the row's `record` line in place of a death.
    fn departed(departed: &Departed, content: &Content) -> Self {
        let death = match content.ending(&departed.ending) {
            Some(row) => data_line(row.line("record")),
            None => String::new(),
        };
        let name = if departed.name.is_empty() {
            ui(T::SOMEONE)
        } else {
            departed.name.clone()
        };
        Self {
            name,
            what: what(content, &departed.race, &departed.class),
            level: departed.level,
            xp: departed.xp,
            score: departed.score,
            death,
            age: departed.age,
            when: departed.when,
            left: true,
        }
    }

    /// When and how old: `Died 2026-10-21 14:32 UTC, aged 31.` (`Left ...` for one who left
    /// by an ending); none when neither is known.
    fn died(&self, clock: Clock) -> Option<String> {
        let [aged, at, at_aged] = match self.left {
            false => [T::DIED_AGED, T::DIED_WHEN, T::DIED_WHEN_AGED],
            true => [T::LEFT_AGED, T::LEFT_WHEN, T::LEFT_WHEN_AGED],
        };
        match (self.when, self.age) {
            (0, 0) => None,
            (0, age) => Some(ui_with(aged, &[age_arg(age)])),
            (when, 0) => Some(ui_with(at, &[when_arg(when, clock)])),
            (when, age) => Some(ui_with(at_aged, &[when_arg(when, clock), age_arg(age)])),
        }
    }

    /// The lines after the first for an inner width of `width`: the death wrapped, then when.
    fn more(&self, width: i32, clock: Clock) -> Vec<String> {
        let mut lines = wrap(&self.death, width - INDENT);
        lines.extend(self.died(clock));
        lines
    }
}

/// Race and class: `Dwarf Warrior`; a name the content has, as a label, else the id kept, as
/// written.
fn what(content: &Content, race: &str, class: &str) -> String {
    let named = |known: bool, phrase: Phrase, id: &str| match known {
        true => label(phrase),
        false => id.to_string(),
    };
    let race = named(content.is_species(race), content.species_phrase(race), race);
    let class = named(
        content.class(class).is_some(),
        content.class_phrase(class),
        class,
    );
    [race, class]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn age_arg(age: u32) -> (&'static str, Arg) {
    ("age", Arg::Number(i64::from(age)))
}

fn when_arg(when: u64, clock: Clock) -> (&'static str, Arg) {
    ("when", Arg::text(played_text(when, clock)))
}

/// What killed `fallen` and where, in words without a full stop: `Killed by a kobold in Fyrdelf
/// 3, The Ascmearc`; this screen's line, and a gravestone's (`graveyard::GraveyardStore::dead`).
pub(crate) fn death_words(fallen: &Fallen, content: &Content) -> String {
    let cause = cause_words(fallen, content);
    if fallen.place.is_empty() {
        cause
    } else {
        let args = [
            ("cause", Arg::text(cause)),
            // A proper name, so a sentence lowers its own article ("in the Hub").
            ("place", Phrase::literal(fallen.place.as_str()).into()),
        ];
        ui_with(T::DEATH_PLACE, &args)
    }
}

/// What killed `fallen`, in words: `Killed by a kobold`, `Turned to stone`, `Bled to death`.
fn cause_words(fallen: &Fallen, content: &Content) -> String {
    let killed_by = |who: Phrase| ui_with(T::CAUSE_KILLED_BY, &[("who", who.into())]);
    let cause = fallen.cause.as_str();
    match cause {
        STONE => return ui(T::CAUSE_STONE),
        "starved" => return ui(T::CAUSE_STARVED),
        // An old record's: the collapsed floor that wrote it is gone, the record stays.
        "fell" => return ui(T::CAUSE_FELL),
        "burned" => return ui(T::CAUSE_BURNED),
        "choked" => return ui(T::CAUSE_CHOKED),
        "drowning" => return ui(T::CAUSE_DROWNED),
        "altar" => return ui(T::CAUSE_ALTAR),
        "oath" => return ui(T::CAUSE_OATH),
        PROFANE => return ui(T::CAUSE_PROFANE),
        "own_spell" => return ui(T::CAUSE_OWN_SPELL),
        "miscast" => return ui(T::CAUSE_MISCAST),
        "teleport" => return ui(T::CAUSE_TELEPORT),
        "healing" => return ui(T::CAUSE_HEALING),
        "unseen" => return ui(T::CAUSE_UNSEEN),
        _ => {}
    }
    // A creature killed them: its type by its id, the record's `cause`; a type this content
    // lacks by the name the record keeps.
    if !fallen.killer.is_empty() {
        return killed_by(match content.creature_id(cause) {
            Some(creature) => Phrase::id(format!("creature:{}", content.creature(creature).id)),
            // lang: record a killer's name as the record keeps it
            None => Phrase::id(format!("word:{}", fallen.killer)),
        });
    }
    if let Some(status) = content.status_id(cause) {
        let def = content.status(status);
        return match def.death {
            Some(_) => data_line(status_death(&def.id)),
            None => ui_with(
                T::CAUSE_DIED_OF,
                &[("name", content.status_phrase(status).into())],
            ),
        };
    }
    if let Some(trap) = content.trap_id(cause) {
        return killed_by(content.trap_phrase(trap));
    }
    if let Some(creature) = content.creature_id(cause) {
        return killed_by(Phrase::id(format!(
            "creature:{}",
            content.creature(creature).id
        )));
    }
    if let Some(object) = content.object_id(cause) {
        let name = Phrase::id(format!("object:{}", content.object(object).id));
        return ui_with(T::CAUSE_OWN, &[("name", name.into())]);
    }
    ui(T::CAUSE_UNKNOWN)
}

/// The fallen, a page at a time.
#[derive(Debug)]
pub struct GraveyardScreen {
    entries: Vec<Entry>,
    /// The page shown.
    page: usize,
    /// How many pages there were, as last drawn (the console decides); `usize::MAX` before.
    pages: AtomicUsize,
}

impl GraveyardScreen {
    /// The list of `fallen`, in the order given (`graveyard::by_score`), with `departed`
    /// (`graveyard::losses`) sorted in among them the same way (`graveyard::rank`); ties keep
    /// the order given, the fallen first.
    pub fn new(fallen: &[Fallen], departed: &[Departed], content: &Content) -> Self {
        let mut entries: Vec<Entry> = (fallen.iter().map(|f| Entry::new(f, content)))
            .chain(departed.iter().map(|d| Entry::departed(d, content)))
            .collect();
        entries.sort_by_key(|e| crate::graveyard::rank(e.score, e.xp, e.level, e.when));
        Self {
            entries,
            page: 0,
            pages: AtomicUsize::new(usize::MAX),
        }
    }

    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        let last = self.pages.load(Ordering::Relaxed).saturating_sub(1);
        match press.nav {
            Nav::Back | Nav::Enter => return ScreenAction::Close,
            Nav::Down | Nav::NextPage => self.page = (self.page + 1).min(last),
            Nav::Up | Nav::PrevPage => self.page = self.page.saturating_sub(1),
            _ => {}
        }
        ScreenAction::Stay
    }

    /// Each entry's rows for an inner width of `width`, without the gap between entries.
    fn blocks(&self, width: i32, clock: Clock) -> Vec<usize> {
        (self.entries.iter())
            .map(|e| 1 + e.more(width, clock).len())
            .collect()
    }

    /// The pages, each the range of entries it shows, for `room` rows: as many entries as fit
    /// with a gap row between two entries on the same page (none after a page's last), at least
    /// one each. One empty page for no entries.
    fn pages(blocks: &[usize], room: usize) -> Vec<std::ops::Range<usize>> {
        let mut pages = Vec::new();
        let mut start = 0;
        while start < blocks.len() {
            let (mut end, mut rows) = (start + 1, blocks[start]);
            while end < blocks.len() && rows + 1 + blocks[end] <= room {
                rows += 1 + blocks[end];
                end += 1;
            }
            pages.push(start..end);
            start = end;
        }
        if pages.is_empty() {
            pages.push(0..0);
        }
        pages
    }

    pub fn draw(&self, console: &mut Console, clock: Clock) {
        let width = WIDTH.min(console.cols() as i32) - 4;
        let blocks = self.blocks(width, clock);
        let gaps = blocks.len().saturating_sub(1);
        let total = ((blocks.iter().sum::<usize>() + gaps) as i32).max(1);
        let rows = (total + EXTRA).min(console.rows() as i32);
        let room = (rows - EXTRA).max(1) as usize;
        let pages = Self::pages(&blocks, room);
        self.pages.store(pages.len(), Ordering::Relaxed);
        let page = self.page.min(pages.len() - 1);
        let panel = Panel::new(console, &ui(T::TITLE), WIDTH, rows);
        panel.glaze(console);
        let x = panel.inner_x();
        let right = x + panel.inner_w();
        console.hot.pages = pages.len() > 1;
        if pages.len() > 1 {
            let args = [
                ("page", Arg::Number(page as i64 + 1)),
                ("pages", Arg::Number(pages.len() as i64)),
            ];
            let label = format!(" {} ", ui_with(T::PAGE, &args));
            let lx = panel.x + panel.w - 2 - label.chars().count() as i32;
            console.print(lx, panel.y, &label, TEXT);
        }
        if self.entries.is_empty() {
            console.print(x, panel.y + 2, &ui(T::NOBODY), TEXT_DIM);
        }
        let mut y = panel.y + 2;
        for entry in &self.entries[pages[page].clone()] {
            console.print(x, y, &entry.name, TEXT);
            console.print(x + RACE_X, y, &entry.what, TEXT);
            let level = ui_with(T::LEVEL, &[("n", Arg::Number(i64::from(entry.level)))]);
            let score = match entry.score {
                Some(n) => ui_with(T::SCORE, &[("n", Arg::Number(i64::from(n)))]),
                None => ui(T::SCORE_UNKNOWN),
            };
            let level_x = right - SCORE_W - level.chars().count() as i32;
            console.print(level_x, y, &level, TEXT);
            console.print(right - score.chars().count() as i32, y, &score, TEXT);
            for line in entry.more(width, clock) {
                y += 1;
                console.print(x + INDENT, y, &line, TEXT_DIM);
            }
            y += 2;
        }
        let keys = HINTS;
        let footer = if pages.len() > 1 {
            let args = [
                ("up_down", Arg::text(keys.up_down())),
                ("next", Arg::text(keys.next_page)),
                ("prev", Arg::text(keys.prev_page)),
            ];
            ui_with(T::FOOTER_PAGES, &args)
        } else {
            ui(ESC_BACK)
        };
        panel.footer(console, &footer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graveyard::{by_score, parse};
    use crate::test_support::CONTENT;

    const FALLEN: &str = r#"
[[fallen]]
name = "Brakka"
race = "dwarf"
class = "warrior"
level = 7
xp = 2900
cause = "stone"
place = "Fyrdelf 3, The Ascmearc"
age = 31
when = 1793318400

[[fallen]]
name = "Tamsin"
race = "elf"
class = "bard"
prestige = "hunter"
level = 31
cause = "kobold"
killer = "kobold"
place = "the Hub, The Showcase"

[[fallen]]
name = "Wynn"
race = "human"
class = "thief"
level = 2
xp = 140
cause = "bleeding"
score = 300
"#;

    fn drawn(screen: &GraveyardScreen, cols: u32, rows: u32) -> String {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, Clock::H24);
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn screen() -> GraveyardScreen {
        GraveyardScreen::new(&by_score(parse(FALLEN)), &[], &CONTENT)
    }

    #[test]
    fn the_fallen_are_listed_by_score_the_unscored_after_with_their_deaths() {
        let text = drawn(&screen(), 100, 30);
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s}: {text}"));
        // Wynn has a score; Brakka and Tamsin, without one, go by experience.
        assert!(
            at("Wynn") < at("Brakka") && at("Brakka") < at("Tamsin"),
            "{text}"
        );
        assert!(text.contains("Dwarf Warrior"), "{text}");
        assert!(text.contains("Elf Bard"), "{text}");
        assert!(
            !text.contains("Hunter"),
            "an old entry's prestige class is passed over: {text}"
        );
        assert!(
            text.contains("level 7") && text.contains("score —") && text.contains("score 300"),
            "{text}"
        );
        assert!(
            text.contains("Turned to stone in Fyrdelf 3, The Ascmearc."),
            "{text}"
        );
        assert!(text.contains("Killed by a kobold in the Hub"), "{text}");
        assert!(text.contains("Bled to death."), "{text}");
        assert!(
            text.contains("Died 2026-10-30 00:00 UTC, aged 31."),
            "{text}"
        );
        assert!(text.contains("Esc back"), "{text}");
    }

    #[test]
    fn the_longest_name_stays_clear_of_the_race() {
        let name = "Brakka Stonefist of ";
        let name = name.replace(' ', "x");
        assert_eq!(
            name.chars().count(),
            ascmearc_simulation::character::MAX_NAME
        );
        let fallen = Fallen {
            name: name.clone(),
            race: "dwarf".into(),
            ..Fallen::default()
        };
        let text = drawn(&GraveyardScreen::new(&[fallen], &[], &CONTENT), 100, 30);
        assert!(text.contains(&format!("{name}  Dwarf")), "{text}");
    }

    #[test]
    fn none_fallen_says_so() {
        let empty = GraveyardScreen::new(&[], &[], &CONTENT);
        assert!(drawn(&empty, 100, 30).contains("No one lies here yet."));
    }

    #[test]
    fn a_short_console_pages_the_list() {
        let mut s = screen();
        let text = drawn(&s, 100, 9);
        assert!(text.contains("Page 1/3"), "{text}");
        assert!(text.contains("Wynn") && !text.contains("Brakka"), "{text}");
        assert_eq!(s.handle(&Press::nav(Nav::NextPage)), ScreenAction::Stay);
        s.handle(&Press::nav(Nav::Down));
        s.handle(&Press::nav(Nav::Down));
        let text = drawn(&s, 100, 9);
        assert!(
            text.contains("Page 3/3") && text.contains("Tamsin"),
            "{text}"
        );
        s.handle(&Press::nav(Nav::PrevPage));
        assert!(drawn(&s, 100, 9).contains("Brakka"));
        assert_eq!(s.handle(&Press::nav(Nav::Back)), ScreenAction::Close);
    }

    #[test]
    fn a_page_holds_entries_that_exactly_fill_it() {
        // Seven entries of three rows need 7 * 3 + 6 gaps = 27 rows: no gap after the last.
        let pages = GraveyardScreen::pages(&[3; 14], 27);
        assert_eq!(pages, vec![0..7, 7..14]);
    }

    #[test]
    fn a_page_one_row_short_holds_one_entry_fewer() {
        let pages = GraveyardScreen::pages(&[3; 14], 26);
        assert_eq!(pages, vec![0..6, 6..12, 12..14]);
    }

    #[test]
    fn an_entry_taller_than_the_room_gets_a_page_of_its_own() {
        assert_eq!(
            GraveyardScreen::pages(&[2, 9, 2], 5),
            vec![0..1, 1..2, 2..3]
        );
        assert_eq!(GraveyardScreen::pages(&[], 5), vec![0..0]);
    }

    #[test]
    fn an_unknown_cause_falls_back_to_its_killer_or_plain_words() {
        let content = CONTENT.clone();
        let unknown = |cause: &str, killer: &str| Fallen {
            cause: cause.into(),
            killer: killer.into(),
            ..Fallen::default()
        };
        assert_eq!(
            cause_words(&unknown("wyrm_of_later", "great wyrm"), &content),
            "Killed by a great wyrm"
        );
        assert_eq!(cause_words(&unknown("no_such", ""), &content), "Died");
        assert_eq!(
            cause_words(&unknown("starved", ""), &content),
            "Starved to death"
        );
    }
}
