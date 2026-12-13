//! Character creation's reveal: right after the race, *Born under the
//! stars* says when the character was born, how the moons stood that day and what the sky did
//! (#3381, `ascmearc_core::light::almanac::at_birth`), under which sign, what the animal and the element
//! are like, a lucky day's legend if the day is one, the sign's gifts and flaw in words, and the
//! sign's stat adjustments as written in data. Nothing is chosen on it: the stars decide, from
//! the race alone (the birth does not depend on the gender or the class), so going back and
//! choosing the same race shows the same stars. Enter goes on to the gender, Esc back to the
//! race; the summary's Sign row returns here.
//!
//! It never says a number the game hides, the word "seed", or that lucky days exist to anyone
//! not born on one. Like every screen it is a plain state machine, testable without a window.
//! Its words are `assets/lang/en/ui/sign_screen.toml`; the legends and the gifts are the data's.

use super::chargen_screen::{Draft, WIDTH, adjustments};
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::{ScreenAction, ScreenName};
use super::text::{label, sign_screen as T, ui, ui_with};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::render::console::Console;
use ascmearc_core::content::Content;
use ascmearc_core::lang::Arg;

/// Where a gift's words begin, from the panel's inner edge.
const WORDS_X: i32 = 20;

/// How a line of the panel looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Plain,
    Dim,
    Lucky,
}

impl Look {
    fn color(self) -> ascmearc_core::color::Rgb {
        match self {
            Look::Plain => TEXT,
            Look::Dim => TEXT_DIM,
            Look::Lucky => ACCENT,
        }
    }
}

/// One gift as the reveal lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Gift {
    /// "Brisk", "but Slight" for a flaw.
    name: String,
    /// What it does, in the game's words.
    words: String,
    look: Look,
}

/// The reveal.
#[derive(Debug)]
pub struct SignScreen {
    /// "You were born on 3 Seedtide 1419, in the year of the Metal Manticore. You are 25 years
    /// old."; or why there is no sign to show.
    born: String,
    /// The sky on the birth day, told after `born`: each moon's phase and the day's events; empty
    /// without moons.
    sky: String,
    /// The animal's and the element's lines of legend.
    legend: String,
    /// A lucky day's line; `None` for nearly everyone.
    lucky: Option<String>,
    gifts: Vec<Gift>,
    /// The animal's and the element's adjustments, as written in data.
    adjustments: String,
}

impl SignScreen {
    /// The reveal for the race chosen on the screens below.
    pub fn new(content: &Content, draft: &Draft) -> Self {
        let empty = |why: String| Self {
            born: why,
            sky: String::new(),
            legend: String::new(),
            lucky: None,
            gifts: Vec::new(),
            adjustments: String::new(),
        };
        let Some(spec) = draft.spec(content) else {
            return empty(ui(T::NO_RACES));
        };
        let start = match spec.start(content, draft.seed(), draft.start()) {
            Ok(start) => start,
            Err(why) => return empty(why),
        };
        let c = start.character;
        let sky = (ascmearc_core::light::almanac::at_birth(content, &c.born))
            .map_or(String::new(), |m| crate::ui::text::ui_msg_in(content, m));
        let parts = (content.horoscope())
            .zip(c.sign.as_ref())
            .and_then(|(h, s)| h.parts(s));
        let date = ("date", c.born.arg());
        let age = ("age", Arg::Number(c.age_on(draft.start()).into()));
        let Some((animal, element)) = parts else {
            return Self {
                sky,
                ..empty(ui_with(T::BORN, &[date, age]))
            };
        };
        let sign = (
            "sign",
            content.sign_phrase(c.sign.as_ref().expect("a sign")).into(),
        );
        let born = ui_with(T::BORN_SIGN, &[date, sign, age]);
        let legend = format!(
            "{} {}",
            crate::ui::text::data_line(ascmearc_core::content::data_line::description(
                "sign_animal",
                &animal.id
            )),
            crate::ui::text::data_line(ascmearc_core::content::data_line::description(
                "sign_element",
                &element.id
            ))
        );
        let lucky = c.lucky(content);
        let book = content.talents();
        let lucky_grants: Vec<&str> = lucky.map_or(Vec::new(), |l| {
            l.grants.iter().map(String::as_str).collect()
        });
        let gifts = (c.grants(content).into_iter())
            .filter_map(|id| book.id(id).map(|t| (id, t, book.get(t))))
            .map(|(id, talent, def)| {
                let look = if lucky_grants.contains(&id) {
                    Look::Lucky
                } else if def.flaw {
                    Look::Dim
                } else {
                    Look::Plain
                };
                let name = if def.flaw {
                    ui_with(T::FLAW, &[("name", content.talent_phrase(talent).into())])
                } else {
                    label(content.talent_phrase(talent))
                };
                Gift {
                    name,
                    words: crate::ui::text::data_line(
                        ascmearc_core::content::data_line::description("talent", &def.id),
                    ),
                    look,
                }
            })
            .collect();
        let adjustment = |name: Arg, stats: String| {
            ui_with(
                T::ADJUSTMENT,
                &[("name", name), ("stats", Arg::text(stats))],
            )
        };
        let adjustments = format!(
            "{}   {}",
            adjustment(
                content.sign_animal_arg(&animal.id),
                adjustments(&animal.stats)
            ),
            adjustment(
                content.sign_element_arg(&element.id),
                adjustments(&element.stats)
            )
        );
        Self {
            born,
            sky,
            legend,
            lucky: lucky.map(|l| {
                crate::ui::text::data_line(ascmearc_core::content::data_line::lucky_description(l))
            }),
            gifts,
            adjustments,
        }
    }

    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        match press.nav {
            Nav::Back => ScreenAction::Close,
            Nav::Enter => ScreenAction::Open(ScreenName::Gender),
            _ => ScreenAction::Stay,
        }
    }

    /// The panel's lines for text `width` cells wide, each with how it looks and where it
    /// begins (0, or the gifts' words column).
    fn lines(&self, width: i32) -> Vec<(String, Look, i32)> {
        let mut lines = Vec::new();
        let paragraph = |text: &str, look: Look, lines: &mut Vec<(String, Look, i32)>| {
            if text.is_empty() {
                return;
            }
            if !lines.is_empty() {
                lines.push((String::new(), Look::Plain, 0));
            }
            lines.extend(wrap(text, width).into_iter().map(|l| (l, look, 0)));
        };
        let born = match self.sky.is_empty() {
            true => self.born.clone(),
            false => format!("{} {}", self.born, self.sky),
        };
        paragraph(&born, Look::Plain, &mut lines);
        paragraph(&self.legend, Look::Dim, &mut lines);
        if let Some(lucky) = &self.lucky {
            paragraph(lucky, Look::Lucky, &mut lines);
        }
        if !self.gifts.is_empty() {
            lines.push((String::new(), Look::Plain, 0));
        }
        for gift in &self.gifts {
            let words = wrap(&gift.words, (width - WORDS_X).max(8));
            lines.push((gift.name.clone(), gift.look, 0));
            let at = lines.len() - 1;
            for (i, line) in words.into_iter().enumerate() {
                if i == 0 {
                    // The first line of the words beside the name.
                    let name = &lines[at].0;
                    let pad = (WORDS_X as usize)
                        .saturating_sub(name.chars().count())
                        .max(1);
                    lines[at].0 = format!("{name}{}{line}", " ".repeat(pad));
                } else {
                    lines.push((line, gift.look, WORDS_X));
                }
            }
        }
        if !self.adjustments.is_empty() {
            lines.push((String::new(), Look::Plain, 0));
            lines.push((self.adjustments.clone(), Look::Plain, 0));
        }
        lines
    }

    pub fn draw(&self, console: &mut Console) {
        // Rows: margin, the lines, a gap, the footer, the frame.
        let inner = WIDTH.min(console.cols() as i32) - 4;
        let lines = self.lines(inner - 2);
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, WIDTH, lines.len() as i32 + 5);
        panel.glaze(console);
        let x = panel.inner_x();
        let footer_y = panel.y + panel.h - 2;
        for (y, (line, look, at)) in (panel.y + 2..).zip(&lines) {
            if y < footer_y - 1 {
                console.print_in(x + 1 + at, y, line, look.color(), panel.inner_w() - 1 - at);
            }
        }
        let go_on = ui_with(T::CONTINUE, &[("confirm", Arg::text(HINTS.confirm))]);
        panel.footer(console, &format!("{go_on}   {}", ui(T::BACK)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::chargen_screen::{Picks, ScenarioPick, Step};
    use std::sync::LazyLock;

    static CONTENT: LazyLock<Content> =
        LazyLock::new(|| ascmearc_assets::content().expect("builtin content"));

    /// New run on the showcase with `seed`, the race `race` chosen.
    fn draft(seed: u64, race: &str) -> Draft {
        let showcase = CONTENT.scenario("showcase").expect("showcase");
        let mut chosen = Picks::default();
        chosen.set(Step::Race, race);
        Draft {
            scenario: Some(ScenarioPick {
                id: "showcase".into(),
                seed,
                shows_seed: true,
                character: showcase.character.clone(),
                start: showcase.start,
            }),
            chosen,
            ..Draft::default()
        }
    }

    fn text(screen: &SignScreen) -> String {
        let mut console = Console::default();
        console.resize(80, 30);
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

    /// Whether `race` is born on a lucky day at `seed`.
    fn lucky_at(seed: u64, race: &str) -> bool {
        let d = draft(seed, race);
        let spec = d.spec(&CONTENT).expect("a spec");
        let start = spec.start(&CONTENT, seed, d.start()).expect("starts");
        start.character.lucky(&CONTENT).is_some()
    }

    /// A seed whose human is born on no lucky day (#2931: the seed set, its premise checked,
    /// not hunted for).
    const PLAIN_HUMAN: u64 = 1;
    /// A seed whose half-orc is born on a lucky day (half-orcs reach three lucky signs at the
    /// showcase's start).
    const LUCKY_HALF_ORC: u64 = 223;
    /// A seed whose human is born in the year of the Salamander: Brisk, Slip away, but Slight.
    const SALAMANDER: u64 = 129;

    /// The reveal of the plain human.
    fn plain_reveal() -> (SignScreen, String) {
        assert!(!lucky_at(PLAIN_HUMAN, "human"), "the premise: no lucky day");
        let screen = SignScreen::new(&CONTENT, &draft(PLAIN_HUMAN, "human"));
        let shown = text(&screen);
        (screen, shown)
    }

    #[test]
    fn the_reveal_says_the_birth_and_the_sign() {
        let (_, shown) = plain_reveal();
        assert!(shown.contains("Born under the stars"), "{shown}");
        assert!(shown.contains("You were born on"), "{shown}");
        assert!(shown.contains("in the year of the"), "{shown}");
    }

    #[test]
    fn the_reveal_names_each_gift() {
        let (screen, shown) = plain_reveal();
        for gift in &screen.gifts {
            let name = gift.name.trim_start_matches("but ");
            assert!(shown.contains(name), "{name}: {shown}");
        }
    }

    #[test]
    fn a_plain_birth_shows_no_hint_of_lucky_days() {
        let (_, shown) = plain_reveal();
        assert!(!shown.contains("lucky"), "{shown}");
    }

    #[test]
    fn the_reveal_never_says_seed() {
        let (_, shown) = plain_reveal();
        assert!(!shown.to_lowercase().contains("seed"), "{shown}");
    }

    /// Gender and class never move the stars.
    #[test]
    fn gender_and_class_never_move_the_stars() {
        let d = draft(PLAIN_HUMAN, "human");
        let mut other = d.clone();
        other.chosen.set(Step::Gender, "other");
        other.chosen.set(Step::Class, "wizard");
        let born = |d: &Draft| SignScreen::new(&CONTENT, d).born;
        assert_eq!(born(&other), born(&d));
    }

    #[test]
    fn a_lucky_day_shows_its_legend() {
        assert!(
            lucky_at(LUCKY_HALF_ORC, "half_orc"),
            "the premise: a lucky day"
        );
        let screen = SignScreen::new(&CONTENT, &draft(LUCKY_HALF_ORC, "half_orc"));
        let lucky = screen.lucky.clone().expect("a lucky day");
        assert!(lucky.starts_with("A lucky day."), "{lucky}");
        let shown = text(&screen);
        assert!(shown.contains("A lucky day."), "{shown}");
    }

    /// The Salamander's gifts, its flaw last and dim.
    fn salamander() -> SignScreen {
        let d = draft(SALAMANDER, "human");
        let spec = d.spec(&CONTENT).expect("a spec");
        let start = spec.start(&CONTENT, SALAMANDER, d.start()).expect("starts");
        assert!(
            start.character.born_in_year_of("salamander"),
            "the premise: a Salamander"
        );
        SignScreen::new(&CONTENT, &d)
    }

    #[test]
    fn a_flaw_reads_but() {
        let screen = salamander();
        let names: Vec<&str> = screen.gifts.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(&names[..3], ["Brisk", "Slip away", "but Slight"]);
        assert_eq!(screen.gifts[2].look, Look::Dim);
    }

    #[test]
    fn enter_goes_on_to_the_gender() {
        let mut screen = salamander();
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter)),
            ScreenAction::Open(ScreenName::Gender)
        );
    }

    #[test]
    fn esc_goes_back() {
        let mut screen = salamander();
        assert_eq!(screen.handle(&Press::nav(Nav::Back)), ScreenAction::Close);
    }
}
