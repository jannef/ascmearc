//! The dialogue screen: chatting (`C`) with someone who has topics opens it
//! over the run. It shows who the player talks to, what they said last, and the topics to ask
//! about, the first nine numbered: a digit (or the arrows and Enter) asks, which takes no time;
//! Esc (or the chat key) leaves.
//!
//! It is built from the last conversation the rules report ([`Event::Talked`]), so it never
//! shows more than the player was told. Asking closes it and hands the question to the
//! simulation ([`ScreenAction::Act`]); the answer reopens it (`screens::converse`) with the
//! reply, on the topic just asked. A service paid per thing (an identification) asks
//! first, in the one dialog, with the total it would cost now; with nothing to pay for it asks
//! straight away (the speaker says there is nothing to do). A topic that asks first asks in the
//! dialog over the screen, which stays beneath it: after the dialog's action the stack reads
//! the run again ([`DialogueScreen::refresh`]), so the screen shows the answer and the topics as
//! they are now (a ware bought is for sale no more).
//!
//! Its words, and its dialogs', are `assets/lang/en/ui/dialogue_screen.toml`: the speaker's
//! title, the topics the rules make ([`TopicName`]) and their prices, the footer. What is said is
//! the speaker's line of data.

use super::cursor;
use super::dialog_screen::Dialog;
use super::menu::{HINTS, Nav, Panel, Press, wrap};
use super::screens::ScreenAction;
use super::scroll::Scroll;
use super::text::{dialogue_screen as T, ui, ui_with};
use super::{ACCENT, TEXT};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::content::ServiceKind;
use ascmearc_core::lang::{Arg, Phrase};
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::world::{ActorId, Conversation, TopicName};
use ascmearc_core::{Action, Dir, Event, Outcome};

/// The panel's width.
const WIDTH: i32 = 64;

#[derive(Debug)]
pub struct DialogueScreen {
    /// Whom the player talks to; `None` when there is no one to talk to.
    with: Option<ActorId>,
    /// Whom the player talks to, as a title: "The old hermit".
    name: String,
    /// The way to them from the player; `None` when there is no one to talk to.
    toward: Option<Dir>,
    /// What they said last.
    line: String,
    /// Topic ids and names, in order.
    topics: Vec<(String, String)>,
    /// Per topic, for a service paid per thing: its price per thing and how many things now.
    per_item: Vec<Option<(u32, u32)>>,
    /// Per topic, whether the things it is paid per are cursed things worn (a temple's
    /// decursing, `world/items/curse.rs`), not things the player does not know.
    per_cursed: Vec<bool>,
    /// Per topic, for a trader's offer for sale: its price and the item in words.
    wares: Vec<Option<(u32, String)>>,
    /// The gold the player carries.
    gold: u32,
    /// The selected topic.
    selected: usize,
    scroll: Scroll,
}

impl DialogueScreen {
    /// The screen for `talk` (the run's last conversation, if any) as the player perceives the
    /// run: the speaker must be in view, next to them.
    pub fn new(talk: Option<&Conversation>, view: Option<&PerceptionView<'_>>) -> Self {
        let nobody = || Self {
            with: None,
            name: String::new(),
            toward: None,
            line: ui(T::NOBODY),
            topics: Vec::new(),
            per_item: Vec::new(),
            per_cursed: Vec::new(),
            wares: Vec::new(),
            gold: 0,
            selected: 0,
            scroll: Scroll::default(),
        };
        let (Some(talk), Some(view)) = (talk, view) else {
            return nobody();
        };
        let Some(actor) = view.actors().iter().find(|a| a.id == talk.with) else {
            return nobody();
        };
        let me = view.viewer();
        let toward = Dir::from_delta(actor.pos.x - me.x, actor.pos.y - me.y);
        // A unique character by its proper name ("Sister Hild"), anyone else by its type.
        let content = view.content();
        let who = match (actor.dialogue).and_then(|d| content.proper_name_phrase(d)) {
            Some(proper) => proper,
            None => Phrase::id(format!("creature:{}", content.creature(actor.creature).id)),
        };
        let topics: Vec<(String, String)> = (talk.topics.iter())
            .map(|t| {
                let topic = ("topic", Arg::text(topic_name(&t.name)));
                let name = match (t.price, t.items) {
                    // A service (`world/people/service.rs`) with its price, per thing or once;
                    // free for a town's goodwill (`world/people/goodwill.rs`).
                    (Some(0), _) => ui_with(T::TOPIC_FREE, &[topic]),
                    (Some(price), Some(_)) => ui_with(T::TOPIC_EACH, &[topic, gold(price)]),
                    (Some(price), None) => ui_with(T::TOPIC_PRICE, &[topic, gold(price)]),
                    (None, _) => topic_name(&t.name),
                };
                (t.id.clone(), name)
            })
            .collect();
        let per_item = (talk.topics.iter()).map(|t| t.price.zip(t.items)).collect();
        let services = (actor.dialogue).map(|d| &content.dialogue(d).services);
        let per_cursed = (talk.topics.iter())
            .map(|t| {
                (services.into_iter().flatten())
                    .any(|s| s.id == t.id && s.does == ServiceKind::Decurse)
            })
            .collect();
        let wares = (talk.topics.iter())
            .map(|t| {
                t.price.zip(
                    t.ware
                        .clone()
                        .map(|w| super::text::word_in(content, w, "bare")),
                )
            })
            .collect();
        let selected = (talk.asked.as_ref())
            .and_then(|asked| topics.iter().position(|(id, _)| id == asked))
            .unwrap_or(0);
        Self {
            with: Some(talk.with),
            name: ui_with(T::TITLE, &[("who", who.into())]),
            toward,
            line: super::text::speech(content, &talk.line),
            topics,
            per_item,
            per_cursed,
            wares,
            gold: view.own_gold(),
            selected,
            scroll: Scroll::default(),
        }
    }

    /// Reads the run again ([`crate::ui::modal::ModalScreen::refresh`]): `talk`, the run's last
    /// conversation, with the one talked to here, rebuilds what they said and the topics (a
    /// ware bought is for sale no more), keeping the selection while the topics are the same;
    /// with no new word from them, only the gold carried is read again.
    pub fn refresh(&mut self, view: &PerceptionView<'_>, talk: Option<&Conversation>) {
        let ours = talk.filter(|t| self.with == Some(t.with));
        let Some(talk) = ours else {
            self.gold = view.own_gold();
            return;
        };
        let fresh = Self::new(Some(talk), Some(view));
        let selected = match fresh.topics == self.topics {
            true => self.selected,
            false => fresh.selected,
        };
        *self = Self { selected, ..fresh };
    }

    /// Applies a key press: a topic's number (or Enter on the selected one) asks about it, the
    /// arrows move the selection, Esc or the chat key leaves.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        let own_key = (press.binding.as_ref())
            .is_some_and(|key| bindings.owner(key) == Some(KeyCommand::Chat));
        if own_key || press.nav == Nav::Back {
            return ScreenAction::Close;
        }
        let n = self.topics.len();
        // The numpad moves the selection; only the top row's digits name topics.
        let number = (press.text.filter(|_| !press.is_numpad()))
            .and_then(|c| c.to_digit(10))
            .and_then(|d| (d as usize).checked_sub(1))
            .filter(|&i| i < n);
        match (number, press.nav) {
            (Some(i), _) => self.ask(i),
            (None, Nav::Up | Nav::Down) if n > 0 => {
                let up = press.nav == Nav::Up;
                let step = if up { cursor::up } else { cursor::down };
                self.selected = step(self.selected, n);
                self.show_selected();
                ScreenAction::Stay
            }
            (None, Nav::Enter) if self.selected < n => self.ask(self.selected),
            (None, Nav::Enter) => ScreenAction::Close,
            _ => self.scroll.press(press.nav),
        }
    }

    /// Scrolls to the selected topic, and returns whether it was shown already.
    fn show_selected(&mut self) -> bool {
        // The topics are the page's last rows.
        let first = self.scroll.len() - self.topics.len() as i32;
        self.scroll.show(first + self.selected as i32)
    }

    /// Asks about topic `i`, or only shows it if it was out of sight: the screen closes, the rules answer, and the answer reopens it. A
    /// service paid per thing, with things to pay for, asks first ([`Self::pay_dialog`]).
    fn ask(&mut self, i: usize) -> ScreenAction {
        self.selected = i;
        if !self.show_selected() {
            return ScreenAction::Stay;
        }
        let Some(dir) = self.toward else {
            return ScreenAction::Close;
        };
        let ask = Action::Ask {
            dir,
            topic: self.topics[i].0.clone(),
        };
        if let Some((price, ware)) = self.wares.get(i).cloned().flatten() {
            return ScreenAction::Dialog(Box::new(self.offer_dialog(price, &ware, ask)));
        }
        match self.per_item.get(i).copied().flatten() {
            Some((price, items)) if items > 0 && price > 0 => {
                let cursed = self.per_cursed.get(i).copied().unwrap_or(false);
                ScreenAction::Dialog(Box::new(self.pay_dialog(price, (items, cursed), ask)))
            }
            _ => ScreenAction::Act(ask),
        }
    }

    /// The dialog a service paid per thing opens: what it costs in all for the `items` things at
    /// `price` each, and pay (`ask`) or not; without the gold, only going back.
    /// The things are cursed things worn with `cursed`.
    fn pay_dialog(&self, price: u32, (items, cursed): (u32, bool), ask: Action) -> Dialog {
        let total = price.saturating_mul(items);
        let args = [
            ("price", Arg::Number(price.into())),
            ("count", Arg::Number(items.into())),
            ("total", Arg::Number(total.into())),
        ];
        let text = ui_with(
            if cursed {
                T::PER_CURSED
            } else {
                T::PER_UNKNOWN
            },
            &args,
        );
        let title = &self.name;
        if self.gold >= total {
            let pay = ui_with(T::PAY, &[("total", Arg::Number(total.into()))]);
            Dialog::new(title.clone(), text)
                .accept(pay, ask)
                .cancel(ui(T::NOT_NOW), ScreenAction::Close)
        } else {
            Dialog::new(title.clone(), self.too_little(text))
                .cancel(ui(T::GO_BACK), ScreenAction::Close)
        }
    }

    /// The question `asked`, and the gold the player has, too little.
    fn too_little(&self, asked: String) -> String {
        let have = match self.gold {
            0 => ui(T::HAVE_NONE),
            n => ui_with(T::HAVE_ONLY, &[("gold", Arg::Number(n.into()))]),
        };
        ui_with(
            T::HAVE,
            &[("asked", Arg::text(asked)), ("have", Arg::text(have))],
        )
    }

    /// The dialog a trader's offer opens (`world/people/wares.rs`): the item in words and its fixed
    /// price, "Buy it" (`ask`) or "Leave it"; without the gold, only leaving it.
    fn offer_dialog(&self, price: u32, ware: &str, ask: Action) -> Dialog {
        let args = [("ware", Arg::text(ware)), gold(price)];
        let text = ui_with(T::WARE, &args);
        let title = &self.name;
        if self.gold >= price {
            Dialog::new(title.clone(), text)
                .accept(ui(T::BUY_IT), ask)
                .cancel(ui(T::LEAVE_IT), ScreenAction::Close)
        } else {
            Dialog::new(title.clone(), self.too_little(text))
                .cancel(ui(T::LEAVE_IT), ScreenAction::Close)
        }
    }

    pub fn draw(&self, console: &mut Console) {
        let width = WIDTH.min(console.cols() as i32) - 4;
        let said = wrap(
            &ui_with(T::SAID, &[("line", Arg::text(self.line.as_str()))]),
            width,
        );
        // Rows: margin, what was said, a gap, the topics (and a gap), the footer, the frame.
        let topic_rows = match self.topics.len() {
            0 => 0,
            n => n as i32 + 1,
        };
        let h = said.len() as i32 + topic_rows + 5;
        let title = if self.name.is_empty() {
            String::new()
        } else {
            format!(" {} ", self.name)
        };
        let panel = Panel::new(console, &title, WIDTH, h);
        let x = panel.inner_x();
        let mut y = panel.body_top(console, &self.scroll);
        for line in &said {
            if panel.fits(y) {
                console.print_in(x, y, line, TEXT, panel.inner_w());
            }
            y += 1;
        }
        y += 1;
        let rows = (self.topics.iter().enumerate()).map(|(i, (_, name))| match i + 1 {
            n @ 1..=9 => format!("{n}  {name}"),
            _ => format!("   {name}"),
        });
        for (i, row) in rows.enumerate() {
            if panel.fits(y) {
                let selected = i == self.selected;
                let color = if selected { ACCENT } else { TEXT };
                if selected {
                    console.print(x, y, ">", ACCENT);
                }
                console.print_in(x + 2, y, &row, color, panel.inner_w() - 2);
            }
            y += 1;
        }
        let confirm = ("confirm", Arg::text(HINTS.confirm));
        let leave = ui(T::LEAVE);
        let footer = match self.topics.len() {
            0 => leave,
            1 => format!("{}    {leave}", ui_with(T::ASK_ONE, &[confirm])),
            n => {
                let last = ("last", Arg::Number(n.min(9) as i64));
                format!("{}    {leave}", ui_with(T::ASK_MANY, &[last, confirm]))
            }
        };
        let footer = self.scroll.footer(!self.topics.is_empty(), footer);
        panel.footer(console, &footer);
    }
}

/// A price's role: `price`, in gold.
fn gold(price: u32) -> (&'static str, Arg) {
    ("price", Arg::Number(price.into()))
}

/// A topic's name as the player picks it: the data's words, or the screen's for a topic the
/// rules make.
fn topic_name(name: &TopicName) -> String {
    let gold = |n: u32| [("gold", Arg::Number(n.into()))];
    match name {
        TopicName::Line(key) => super::text::data_line(key.clone()),
        TopicName::Side(who) => ui_with(T::SIDE, &[("who", who.clone().into())]),
        TopicName::Refuse(who) => ui_with(T::REFUSE, &[("who", who.clone().into())]),
        TopicName::Invest(n) => ui_with(T::INVEST, &gold(*n)),
        TopicName::InvestAll(n) => ui_with(T::INVEST_ALL, &gold(*n)),
        TopicName::Withdraw(n) => ui_with(T::WITHDRAW, &gold(*n)),
        TopicName::WithdrawAll(n) => ui_with(T::WITHDRAW_ALL, &gold(*n)),
    }
}

/// The run's last conversation, if its last action was talk.
pub fn last_talk(outcome: &Outcome) -> Option<&Conversation> {
    outcome.events.iter().rev().find_map(|e| match e {
        Event::Talked(talk) => Some(talk),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::dialog_screen::DialogScreen;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;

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

    /// The showcase, next to the old hermit in the stairs nook (put there), having
    /// chatted with him.
    fn at_the_hermit() -> (World, Outcome) {
        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "showcase", None).expect("run");
        let walk = "goto:77,17";
        for action in parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        let outcome = world.apply(&Action::Chat(Dir::SE));
        (world, outcome)
    }

    #[test]
    fn it_shows_who_talks_what_they_said_and_the_topics() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let screen = DialogueScreen::new(last_talk(&outcome), Some(&view));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(shown.contains(" The old hermit "), "{shown}");
        assert!(shown.contains("\"Hm? A visitor."), "{shown}");
        // His quest first, then his own topics.
        assert!(shown.contains("> 1  Rats in the arena"), "{shown}");
        assert!(shown.contains("  2  This hall"), "{shown}");
        assert!(shown.contains("  6  These stairs"), "{shown}");
        assert!(shown.contains("1-6 or Enter  ask"), "{shown}");
    }

    #[test]
    fn a_service_shows_its_price() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics.push(ascmearc_core::world::TopicView {
            id: "cure".into(),
            name: TopicName::Line("dialogue:ascmearc.hild.service_name.cure".into()),
            price: Some(60),
            items: None,
            ware: None,
        });
        let screen = DialogueScreen::new(Some(&talk), Some(&view));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(shown.contains("  6  These stairs"), "{shown}");
        assert!(
            shown.contains("  7  A cure for what ails you (60 gold)"),
            "{shown}"
        );
    }

    #[test]
    fn topics_past_the_ninth_have_no_number() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics = vec![talk.topics[0].clone(); 11];
        let screen = DialogueScreen::new(Some(&talk), Some(&view));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(shown.contains("  9  Rats in the arena"), "{shown}");
        assert_eq!(
            shown.matches("     Rats in the arena").count(),
            2,
            "{shown}"
        );
        assert!(shown.contains("1-9 or Enter  ask"), "{shown}");
    }

    /// A service a town's goodwill made free (`world/people/goodwill.rs`) says so, and an appraisal at
    /// no price asks straight away, with nothing to pay for.
    #[test]
    fn a_free_service_says_so_and_asks_at_once() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics.push(ascmearc_core::world::TopicView {
            id: "identify".into(),
            name: TopicName::Line("dialogue:ascmearc.wulfrun.service_name.identify".into()),
            price: Some(0),
            items: Some(3),
            ware: None,
        });
        let mut screen = DialogueScreen::new(Some(&talk), Some(&view));
        let mut console = Console::default();
        console.resize(80, 30);
        let bindings = Bindings::default();
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(
            shown.contains("  7  An appraisal of your goods (free)"),
            "{shown}"
        );
        let ask = Action::Ask {
            dir: Dir::SE,
            topic: "identify".into(),
        };
        assert_eq!(
            screen.handle(&Press::typed('7'), &bindings),
            ScreenAction::Act(ask)
        );
    }

    /// The dialog an appraisal of `items` things at 100 gold each opens, as text, for a player
    /// with `gold`; or what asking does when it opens none.
    fn appraisal(items: u32, gold: u32) -> Result<String, Box<ScreenAction>> {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics.push(ascmearc_core::world::TopicView {
            id: "identify".into(),
            name: TopicName::Line("dialogue:ascmearc.wulfrun.service_name.identify".into()),
            price: Some(100),
            items: Some(items),
            ware: None,
        });
        let mut screen = DialogueScreen::new(Some(&talk), Some(&view));
        screen.gold = gold;
        let mut console = Console::default();
        console.resize(80, 30);
        let bindings = Bindings::default();
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(
            shown.contains("  7  An appraisal of your goods (100 gold each)"),
            "{shown}"
        );
        match screen.handle(&Press::typed('7'), &bindings) {
            ScreenAction::Dialog(dialog) => {
                let mut console = Console::default();
                console.resize(80, 30);
                DialogScreen::new(*dialog).draw(&mut console);
                Ok(text(&console))
            }
            other => Err(Box::new(other)),
        }
    }

    #[test]
    fn an_appraisal_asks_first_with_the_total() {
        insta::assert_snapshot!("appraisal-pay", appraisal(3, 500).expect("a dialog"));
        insta::assert_snapshot!("appraisal-short", appraisal(3, 120).expect("a dialog"));
        // With nothing to pay for, it asks straight away (and is told so, for nothing).
        let ask = Action::Ask {
            dir: Dir::SE,
            topic: "identify".into(),
        };
        assert_eq!(appraisal(0, 500), Err(Box::new(ScreenAction::Act(ask))));
    }

    /// A temple's decursing asks first too, by the cursed things worn.
    #[test]
    fn a_decursing_asks_first_with_the_total_by_slots() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics.push(ascmearc_core::world::TopicView {
            id: "decurse".into(),
            name: TopicName::Line("dialogue:ascmearc.hild.service_name.decurse".into()),
            price: Some(500),
            items: Some(2),
            ware: None,
        });
        let mut screen = DialogueScreen::new(Some(&talk), Some(&view));
        screen.gold = 1200;
        // The hermit sells no decursing: say the topic is one, as a temple's is.
        if let Some(last) = screen.per_cursed.last_mut() {
            *last = true;
        }
        let ScreenAction::Dialog(dialog) = screen.handle(&Press::typed('7'), &Bindings::default())
        else {
            panic!("it asks first");
        };
        let mut console = Console::default();
        console.resize(80, 30);
        DialogScreen::new(*dialog).draw(&mut console);
        insta::assert_snapshot!("decurse-pay", text(&console));
    }

    /// The dialog a trader's offer at 340 gold opens, as text, for a player with `gold`, and
    /// what its first row does.
    fn offer(gold: u32) -> (String, ScreenAction) {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut talk = last_talk(&outcome).expect("talked").clone();
        talk.topics.push(ascmearc_core::world::TopicView {
            id: "wares".into(),
            name: TopicName::Line("dialogue:ascmearc.pedlar.offer_name".into()),
            price: Some(340),
            items: None,
            ware: Some(Arg::text(
                "Hex Loop, gold ring. Mystic: +9 to maximum mana. of Clarity: mana comes back \
                 35% faster",
            )),
        });
        let mut screen = DialogueScreen::new(Some(&talk), Some(&view));
        screen.gold = gold;
        let mut console = Console::default();
        console.resize(80, 30);
        let bindings = Bindings::default();
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(shown.contains("  7  Your wares (340 gold)"), "{shown}");
        let ScreenAction::Dialog(dialog) = screen.handle(&Press::typed('7'), &bindings) else {
            panic!("the offer opens the dialog");
        };
        let mut dialog = DialogScreen::new(*dialog);
        let mut console = Console::default();
        console.resize(80, 30);
        dialog.draw(&mut console);
        // The first row: up from Leave it, which is selected first, then Enter.
        dialog.handle(&Press::nav(Nav::Up));
        let first = dialog.handle(&Press::nav(Nav::Enter));
        (text(&console), first)
    }

    #[test]
    fn an_offer_asks_buy_it_or_leave_it() {
        let (shown, first) = offer(500);
        insta::assert_snapshot!("offer-buy", shown);
        let buy = Action::Ask {
            dir: Dir::SE,
            topic: "wares".into(),
        };
        assert_eq!(first, ScreenAction::Act(buy));
        // Without the gold only leaving it: the first row goes back.
        let (shown, first) = offer(120);
        insta::assert_snapshot!("offer-short", shown);
        assert_eq!(first, ScreenAction::Close);
    }

    #[test]
    fn numbers_and_enter_ask_arrows_choose_and_esc_leaves() {
        let (world, outcome) = at_the_hermit();
        let view = world.perception();
        let mut screen = DialogueScreen::new(last_talk(&outcome), Some(&view));
        let bindings = Bindings::default();
        let ask = |topic: &str| {
            ScreenAction::Act(Action::Ask {
                dir: Dir::SE,
                topic: topic.into(),
            })
        };
        let mut press = |p: Press| screen.handle(&p, &bindings);
        assert_eq!(press(Press::typed('3')), ask("dark"));
        assert_eq!(press(Press::typed('9')), ScreenAction::Stay);
        assert_eq!(press(Press::nav(Nav::Up)), ScreenAction::Stay);
        assert_eq!(press(Press::nav(Nav::Enter)), ask("rooms"));
        assert_eq!(press(Press::nav(Nav::Up)), ScreenAction::Stay);
        assert_eq!(press(Press::nav(Nav::Enter)), ask("quest-rats"));
        // Up from the top wraps to the last topic.
        assert_eq!(press(Press::nav(Nav::Up)), ScreenAction::Stay);
        assert_eq!(press(Press::nav(Nav::Enter)), ask("stairs"));
        // The numpad moves the selection, whatever digit it types with Num Lock on: 2 wraps
        // down to the first topic rather than asking the second.
        let pad = Press::from_input(
            &crate::frontend::KeyInput {
                key_code: crate::frontend::KeyCode::Numpad2,
                logical_key: crate::frontend::Key::Character("2".into()),
                state: crate::frontend::ButtonState::Pressed,
                text: Some("2".into()),
                repeat: false,
            },
            crate::settings::mods::Mods::NONE,
            &bindings,
        );
        assert_eq!(press(pad), ScreenAction::Stay);
        assert_eq!(press(Press::nav(Nav::Enter)), ask("quest-rats"));
        assert_eq!(press(Press::nav(Nav::Back)), ScreenAction::Close);
    }

    #[test]
    fn the_answer_reopens_it_on_the_topic_asked() {
        let (mut world, _) = at_the_hermit();
        let outcome = world.apply(&Action::Ask {
            dir: Dir::SE,
            topic: "water".into(),
        });
        let view = world.perception();
        let screen = DialogueScreen::new(last_talk(&outcome), Some(&view));
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console);
        let shown = text(&console);
        assert!(
            shown.contains("\"A spring runs out of the east wall"),
            "{shown}"
        );
        assert!(shown.contains("> 5  The water garden"), "{shown}");
    }

    #[test]
    fn without_a_conversation_there_is_no_one_to_talk_to() {
        let mut screen = DialogueScreen::new(None, None);
        let mut console = Console::default();
        console.resize(80, 30);
        screen.draw(&mut console);
        assert!(text(&console).contains("There is no one to talk to."));
        let bindings = Bindings::default();
        let action = screen.handle(&Press::nav(Nav::Enter), &bindings);
        assert_eq!(action, ScreenAction::Close);
    }
}
