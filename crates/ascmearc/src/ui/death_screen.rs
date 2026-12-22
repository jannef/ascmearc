//! The death screen: the run is over. Who died ("Here lies Brakka,"), where,
//! when, and what killed them, as far as the player knows it; the character's save is already
//! gone (permadeath).
//!
//! It opens by itself when the player dies (`screens::on_death`), over the run as it ended, and
//! takes every key press: Enter or Esc returns to the main menu. It is read from the perception
//! snapshot, which carries the death once it has happened.

use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{MenuChoice, ScreenAction};
use super::scroll::Scroll;
use super::text::{death_screen as T, ui, ui_msg_in, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use crate::settings::Clock;
use ascmearc_core::content::data_line::status_death;
use ascmearc_core::lang::Arg;
use ascmearc_core::lang::Phrase;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::time::GameTime;

/// The date of death, the month's name a line of data: `11 Darkening, Year 1444`, "11.
/// hämäräkuuta 1444".
pub(super) fn date(time: GameTime) -> String {
    let month = ascmearc_core::content::data_line::month(time.month());
    let args = [
        ("day", Arg::Number(i64::from(time.day()))),
        ("month", Arg::said(month)),
        ("year", Arg::Number(time.year() as i64)),
    ];
    ui_with(T::DATE, &args)
}

#[derive(Debug)]
pub struct DeathScreen {
    /// The lines of the epitaph, in order; the empty one is the date and time of death.
    lines: Vec<String>,
    /// The time of death (the clock setting decides how the time is written).
    when: Option<GameTime>,
    /// The character went into the graveyard (`graveyard.rs`, written by `screens::on_death`):
    /// "Remembered in the graveyard."
    pub remembered: bool,
    scroll: Scroll,
}

impl DeathScreen {
    /// The screen for the run's death; `None` (a run still going, or none) shows that nothing
    /// has died.
    pub fn new(view: Option<&PerceptionView<'_>>) -> Self {
        let Some((view, death)) = view.and_then(|v| v.death().map(|d| (v, d))) else {
            return Self {
                lines: vec![ui(T::NOTHING)],
                when: None,
                remembered: false,
                scroll: Scroll::default(),
            };
        };
        let content = view.content();
        let by = match (death.of, death.cause, death.by) {
            // A status effect killed them: "Bled to death".
            (Some(status), _, _) => {
                let def = content.status(status);
                match def.death {
                    Some(_) => ui_msg_in(
                        content,
                        ascmearc_core::lang::data_line(Arg::said(status_death(&def.id))),
                    ),
                    None => ui_with(
                        T::DIED_OF,
                        &[("status", content.status_phrase(status).into())],
                    ),
                }
            }
            // Hunger, overeating, or a trap: "Killed by a fireball trap".
            (None, Some(cause), _) => ui_msg_in(content, cause.epitaph(content)),
            (None, None, Some(creature)) => {
                let who = Phrase::id(format!("creature:{}", content.creature(creature).id));
                ui_with(T::KILLED_BY, &[("who", who.into())])
            }
            (None, None, None) => ui(T::KILLED_UNSEEN),
        };
        let turns = ui_with(T::EPITAPH_TURNS, &[("n", Arg::Number(death.turn as i64))]);
        // "Here lies Brakka, killed by a kobold, ...": the epitaph names the character.
        let mut lines = Vec::new();
        let by = match view.character() {
            Some(c) => {
                let name = c.titled_name(view.content());
                lines.push(ui_with(T::EPITAPH_HERE_LIES, &[("name", Arg::text(name))]));
                // "a bard,".
                let class = ("class", view.content().class_phrase(&c.spec.class).into());
                lines.push(ui_with(T::EPITAPH_CLASS, &[class]));
                let mut chars = by.chars();
                chars
                    .next()
                    .map_or_else(String::new, |c| c.to_lowercase().chain(chars).collect())
            }
            None => by,
        };
        lines.extend([
            ui_with(T::EPITAPH_BY, &[("by", Arg::text(by))]),
            // The place as a word, so a language can put it in a case ("Cēaptūnissa").
            ui_with(T::EPITAPH_PLACE, &[("place", death.place.clone())]),
            String::new(),
            turns,
            ui_with(
                T::EPITAPH_LEVEL,
                &[("level", Arg::Number(i64::from(view.own_experience().level)))],
            ),
        ]);
        if let Some(score) = view.own_score() {
            let score = Arg::Number(i64::from(score));
            lines.push(ui_with(T::EPITAPH_SCORE, &[("score", score)]));
        }
        Self {
            lines,
            when: Some(death.time),
            remembered: false,
            scroll: Scroll::default(),
        }
    }

    /// Applies a key press: Enter or Esc leaves the run for the main menu; ↑↓ scroll.
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Enter | Nav::Back => ScreenAction::Choose(MenuChoice::LeaveRun),
            Nav::Up | Nav::Down => self.scroll.press(press.nav),
            _ => ScreenAction::Stay,
        }
    }

    pub fn draw(&self, console: &mut Console, clock: Clock) {
        let w = 52;
        let lines = self.lines.iter().map(|line| match &self.when {
            Some(time) if line.is_empty() => {
                let args = [
                    ("date", Arg::text(date(*time))),
                    ("time", Arg::text(clock.format(*time))),
                ];
                ui_with(T::EPITAPH_WHEN, &args)
            }
            _ => line.clone(),
        });
        let text: Vec<String> = lines.flat_map(|l| wrap(&l, 44)).collect();
        // Rows: margin, the title and its rule, a gap, the epitaph, a gap, the save's fate, a
        // gap, the footer, frame; the graveyard's line under the save's fate if it remembers them.
        let h = 10 + text.len() as i32 + i32::from(self.remembered);
        let panel = Panel::new(console, "", w, h);
        // Frosted glass over the world where the run ended (`frosted.rs`).
        panel.glaze(console);
        let cx = |text: &str| panel.x + (panel.w - text.chars().count() as i32) / 2;
        let title = &ui(T::TITLE);
        let mut y = panel.body_top(console, &self.scroll);
        if panel.fits(y) {
            console.print(cx(title), y, title, ACCENT);
        }
        y += 1;
        if panel.fits(y) {
            let rule = "═".repeat(title.chars().count());
            console.print(cx(&rule), y, &rule, TEXT_DIM);
        }
        y += 2;
        for line in &text {
            if panel.fits(y) {
                console.print(cx(line), y, line, TEXT);
            }
            y += 1;
        }
        y += 1;
        let gone = &ui(T::RUN_OVER);
        if panel.fits(y) {
            console.print(cx(gone), y, gone, TEXT_DIM);
        }
        let remembered = &ui(T::REMEMBERED);
        if self.remembered && panel.fits(y + 1) {
            console.print(cx(remembered), y + 1, remembered, TEXT_DIM);
        }
        let footer = ui_with(T::FOOTER, &[("confirm", Arg::text(HINTS.confirm))]);
        panel.footer(console, &self.scroll.footer(false, footer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_core::content::Content;
    use ascmearc_core::{Action, World};
    use std::sync::Arc;

    #[test]
    fn the_date_of_death_reads_in_the_language_shown() {
        let at = GameTime::from_calendar(1444, 11, 11, 10, 27).expect("valid");
        assert_eq!(date(at), "11 Darkening, Year 1444");
        crate::ui::text::use_language("fi");
        let fi = date(at);
        crate::ui::text::use_language("en");
        assert_eq!(fi, "11. hämäräkuuta 1444");
    }

    fn text(console: &Console) -> String {
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_death_by_a_status_effect_says_so() {
        // One hit point (Toughness 1), and a bad wound.
        let mut files = ascmearc_assets::files();
        files.insert(
            "scenarios/frail.toml",
            "name = \"Frail\"\nstart_level = \"hub\"\nstats = { toughness = 1 }\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::new(content, "frail", None).expect("world");
        for _ in 0..5 {
            w.apply(&Action::Afflict("bleeding".into()));
        }
        while w.death().is_none() {
            w.apply(&Action::Wait);
        }
        let screen = DeathScreen::new(Some(&w.perception()));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console, Clock::H24);
        let shown = text(&console);
        assert!(shown.contains("Bled to death,"), "{shown}");
        assert!(!shown.contains("Killed by"), "{shown}");
    }

    /// The content with the arena made a pit: a player of one hit point (Toughness 1; a
    /// scenario's own, with no character) beside a kobold placed with `status`, awake and
    /// hostile, whose first blow that lands kills them (no arena fight waited out on a
    /// hunted seed).
    fn pit_with(status: &str) -> Arc<Content> {
        let pit = r##"
name = "Pit"
ambient = [255, 255, 255, 0]
map = '''
#####
#@k.#
#####
'''
[legend]
"@" = { terrain = "floor", spawn = "player" }
"k" = { terrain = "floor", creature = "kobold", status = [STATUS] }
"##
        .replace("STATUS", status);
        let mut files = ascmearc_assets::files();
        files.insert("campaigns/showcase/levels/arena.toml", &pit);
        files.insert(
            "scenarios/pit.toml",
            "name = \"Pit\"\nstart_level = \"arena\"\nstats = { toughness = 1 }\n",
        );
        Arc::new(Content::load(&files).expect("content"))
    }

    /// The pit's player, waited on until the kobold's blow lands (its landing is what kills);
    /// an invisible kobold, unseen.
    fn killed_unseen() -> World {
        killed_in(pit_with("\"invisible\""))
    }

    /// The pit of `content`'s player, waited on until the kobold's blow lands.
    fn killed_in(content: Arc<Content>) -> World {
        let mut w = World::new(content, "pit", None).expect("world");
        for _ in 0..100 {
            if w.death().is_some() {
                break;
            }
            w.apply(&Action::Wait);
        }
        assert!(w.death().is_some(), "killed");
        w
    }

    /// Pip, the arena's thief, bled out unseen in its dark corner (no lantern lit).
    fn pip_bled_out() -> World {
        let content = crate::test_support::CONTENT.clone();
        let mut w = World::new(content, "arena", None).expect("world");
        for _ in 0..5 {
            w.apply(&Action::Afflict("bleeding".into()));
        }
        for _ in 0..100 {
            if w.death().is_some() {
                break;
            }
            w.apply(&Action::Wait);
        }
        assert!(w.death().is_some(), "bled out");
        w
    }

    /// The death screen over `w`, drawn at 80 by 30.
    fn shown(w: &World) -> String {
        let screen = DeathScreen::new(Some(&w.perception()));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console, Clock::H24);
        text(&console)
    }

    #[test]
    fn it_says_you_died() {
        let shown = shown(&killed_unseen());
        assert!(shown.contains("Y O U   D I E D"), "{shown}");
    }

    /// The epitaph names the character.
    #[test]
    fn it_says_who_died() {
        let shown = shown(&pip_bled_out());
        assert!(shown.contains("Here lies Pip,"), "{shown}");
    }

    #[test]
    fn it_says_where() {
        let shown = shown(&killed_unseen());
        assert!(shown.contains("in the Arena,"), "{shown}");
    }

    #[test]
    fn it_says_when() {
        let shown = shown(&killed_unseen());
        assert!(shown.contains("Darkening, Year 1444, at 08:"), "{shown}");
    }

    #[test]
    fn it_says_after_how_many_turns() {
        let w = killed_unseen();
        let turns = match w.turn() {
            1 => "after 1 turn.".to_string(),
            n => format!("after {n} turns."),
        };
        let shown = shown(&w);
        assert!(shown.contains(&turns), "{turns:?} in {shown}");
    }

    #[test]
    fn it_says_the_level_reached() {
        let shown = shown(&killed_unseen());
        assert!(shown.contains("You had reached level 1."), "{shown}");
    }

    /// The kobold was invisible: the player never saw it. With no character's epitaph, the
    /// cause starts the line.
    #[test]
    fn a_killer_never_seen_is_something_you_did_not_see() {
        let shown = shown(&killed_unseen());
        assert!(
            shown.contains("Killed by something you did not see,"),
            "{shown}"
        );
    }

    /// The other side: a kobold seen is named.
    #[test]
    fn a_killer_seen_is_named() {
        let shown = shown(&killed_in(pit_with("")));
        assert!(shown.contains("Killed by a kobold,"), "{shown}");
    }

    /// Enter or Esc leaves the run; nothing else does.
    #[test]
    fn enter_or_esc_leave_the_run_and_nothing_else_does() {
        let w = killed_unseen();
        let mut screen = DeathScreen::new(Some(&w.perception()));
        assert_eq!(screen.handle(&Press::nav(Nav::Down)), ScreenAction::Stay);
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter)),
            ScreenAction::Choose(MenuChoice::LeaveRun)
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back)),
            ScreenAction::Choose(MenuChoice::LeaveRun)
        );
    }

    #[test]
    fn it_says_when_hunger_killed_the_player() {
        // Starting with nothing to eat, never fainting, starving a hit point a second, with one
        // hit point (dies in a rest or two, not a hundred).
        let mut files = ascmearc_assets::files();
        let hunger = include_str!("../../../../assets/data/hunger.toml")
            .replace("start = 3600", "start = 0")
            .replace("chance = 5", "chance = 0")
            .replace("seconds = 600", "seconds = 1");
        files.insert("data/hunger.toml", &hunger);
        files.insert(
            "scenarios/frail.toml",
            "name = \"Frail\"\nstart_level = \"hub\"\nstats = { toughness = 1 }\n",
        );
        let content = Arc::new(Content::load(&files).expect("content"));
        let mut w = World::with_character_named(content, "frail", None, None, Some("Tamsin"))
            .expect("world");
        // Starving stops the first rest, and the hit point it costs ends the next.
        for _ in 0..3 {
            w.apply(&Action::Rest(ascmearc_core::Rest::Dusk));
        }
        assert!(w.death().is_some(), "starved");
        // No character's epitaph (a scenario with no character): the cause starts the line.
        let shown = shown(&w);
        assert!(shown.contains("Starved to death,"), "{shown}");
    }
}
