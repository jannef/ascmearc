//! The barter with someone who trades (a shop's keeper): the player's things on the left, the
//! goods on the right, what is marked on each side changes hands, and gold makes up the
//! difference. It opens on [`Event::Barter`](ascmearc_simulation::Event) (`screens::converse`).
//!
//! What may be marked and at what price is the player's [`Barter`], and what the marks come to is
//! the rules' own [`settle`]; Enter hands the marks on as one [`Action::Deal`]. The side with the
//! cursor takes the keys; its letters mark whole stacks, `+` and `-` one more or one less. Its
//! words are `assets/lang/en/ui/barter_screen.toml`.

use super::menu::{ESC_CLOSE, HINTS, Nav, Panel, Press, truncated};
use super::paged_list::{PagedList, Pressed};
use super::screens::ScreenAction;
use super::text::{UiText, barter_screen as T, label, object_screen, ui, ui_msg, ui_with, word};
use super::{ACCENT, TEXT, TEXT_DIM, rarity_color};
use crate::render::console::Console;
use ascmearc_simulation::action::Deal;
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::content::Rarity;
use ascmearc_simulation::geom::Pos;
use ascmearc_simulation::lang::{Arg, Phrase};
use ascmearc_simulation::object::Stack;
use ascmearc_simulation::perception::{Barter, PerceptionView};
use ascmearc_simulation::world::{Place, Terms, part_of, settle};
use ascmearc_simulation::{Action, equipment};

/// The panel's width, and each side's.
const WIDTH: i32 = 78;
const SIDE: i32 = 37;

/// The rows besides the lists: the frame, the heads, a gap, the three lines, a gap, the footer.
const EXTRA: i32 = 9;

/// A stack on one side.
#[derive(Debug)]
struct Entry {
    /// Its place in the deal's side ([`Deal`]).
    at: usize,
    glyph: char,
    fg: Rgb,
    /// Its rarity, and whether it is known cursed: the colour of its name.
    look: (Rarity, bool),
    /// Its name in the row, its whole name, and its price by count, from one to all of it.
    counts: Vec<(String, String, u32)>,
    /// How many are marked.
    marked: usize,
    /// The shop does not deal in it, so it fetches less.
    outside: bool,
}

impl Entry {
    /// The names and the price shown: of what is marked, or of the whole stack.
    fn shown(&self) -> &(String, String, u32) {
        let count = match self.marked {
            0 => self.counts.len(),
            n => n,
        };
        &self.counts[count - 1]
    }
}

/// The barter window.
#[derive(Debug)]
pub struct BarterScreen {
    /// The keeper's name and the shop's sign; none where nobody trades.
    with: Option<(Arg, String)>,
    /// The player's things, then the goods.
    sides: [PagedList<Entry>; 2],
    /// The side with the cursor.
    side: usize,
    /// The gold the player carries, and the keeper's purse.
    gold: [u32; 2],
    /// What the `*` of what the shop does not deal in says, where there is any.
    outside: Option<UiText>,
}

impl BarterScreen {
    /// The barter where the player stands, with the goods lying on `here` marked.
    pub fn new(view: &PerceptionView<'_>, here: Option<Pos>) -> Self {
        let content = view.content();
        let Some(barter) = view.barter() else {
            return Self {
                with: None,
                sides: [PagedList::empty(), PagedList::empty()],
                side: 0,
                gold: [0, 0],
                outside: None,
            };
        };
        let Barter { shop, pack, .. } = &barter;
        let entry = |at: usize,
                     stack: &Stack,
                     worn: Option<String>,
                     price: &dyn Fn(&Stack) -> Option<u32>| {
            let named = |n| {
                let part = part_of(stack, n);
                let row = word(view.lore().phrase(&part), "counted");
                let name = ui_msg(view.lore().listed(&part));
                let name = match &worn {
                    Some(mark) => {
                        let args = [("name", Arg::text(name)), ("mark", Arg::text(mark.clone()))];
                        ui_with(object_screen::NAME_MARKED, &args)
                    }
                    None => name,
                };
                (row, name, price(&part).unwrap_or(0))
            };
            let entry = Entry {
                at,
                glyph: content.object(stack.object).glyph,
                fg: view.lore().fg(stack),
                look: (stack.rarity(), stack.known_cursed(content)),
                counts: (1..=stack.count).map(named).collect(),
                marked: 0,
                outside: false,
            };
            (view.item_class(stack), entry)
        };
        let own = barter.own.iter().map(|&i| {
            let worn = equipment::mark(content, view.equipment(), i).map(|m| word(m, "bare"));
            let (class, own) = entry(i, &pack[i], worn, &|s| shop.offer(s));
            (
                class,
                Entry {
                    outside: !shop.deals_in(&pack[i]),
                    ..own
                },
            )
        });
        let own: Vec<_> = own.collect();
        let goods = barter.goods.iter().enumerate().map(|(i, place)| {
            let stack = barter.good(i).expect("goods lie there");
            let (class, mut good) = entry(i, stack, None, &|s| shop.price(s));
            if matches!(place, Place::Lies(p, _) if Some(*p) == here) {
                good.marked = good.counts.len();
            }
            (class, good)
        });
        let goods = goods.collect();
        let outside = own.iter().any(|(_, e)| e.outside);
        let mut sides = [PagedList::new(own, content), PagedList::new(goods, content)];
        // The cursor starts on what is marked.
        let first = sides[1].iter().position(|e| e.marked > 0);
        sides[1].select(first.unwrap_or(0));
        Self {
            with: Some((Phrase::literal(shop.keeper()).into(), label(shop.sign()))),
            side: usize::from(here.is_some() || sides[0].is_empty()),
            sides,
            gold: [barter.gold, barter.purse],
            outside: outside.then_some(match shop.dealing() {
                true => T::OUTSIDE_DEALING,
                false => T::OUTSIDE,
            }),
        }
    }

    /// The deal marked, and its terms; none with nothing marked.
    fn deal(&self) -> Option<(Deal, Terms)> {
        let marked = |side: usize| self.sides[side].iter().filter(|e| e.marked > 0);
        let worth = |side| {
            marked(side)
                .map(|e| e.shown().2)
                .fold(0, u32::saturating_add)
        };
        let named = |side| marked(side).map(|e| (e.at, e.marked as u32)).collect();
        let (give, take) = (named(0), named(1));
        let deal = Deal { give, take };
        let some = !deal.give.is_empty() || !deal.take.is_empty();
        some.then(|| (deal, settle(worth(0), worth(1), self.gold[0], self.gold[1])))
    }

    /// Marks as many of the entry at the cursor as `count` says of how many are and how many
    /// there are.
    fn mark(&mut self, count: impl Fn(usize, usize) -> usize) {
        if let Some(e) = self.sides[self.side].selected_mut() {
            e.marked = count(e.marked, e.counts.len());
        }
    }

    /// Applies a key press (the module docs).
    pub fn handle(&mut self, press: &Press) -> ScreenAction {
        let whole = |marked, all| if marked == 0 { all } else { 0 };
        match (press.text, press.nav) {
            (Some('+'), _) => self.mark(|marked, all| (marked + 1).min(all)),
            (Some('-'), _) => self.mark(|marked, _| marked.saturating_sub(1)),
            (_, Nav::Mark) => self.mark(whole),
            (_, Nav::Enter) => {
                return match self.deal() {
                    None | Some((_, Terms::Short(_))) => ScreenAction::Stay,
                    Some((deal, _)) => ScreenAction::Act(Action::Deal(deal)),
                };
            }
            (text, Nav::Left | Nav::Right) if !text.is_some_and(|c| c.is_ascii_lowercase()) => {
                self.side = 1 - self.side;
            }
            _ => match self.sides[self.side].press(press) {
                Pressed::Close => return ScreenAction::Close,
                Pressed::Choose(i) => {
                    self.sides[self.side].select(i);
                    self.mark(whole);
                }
                Pressed::Other => {}
            },
        }
        ScreenAction::Stay
    }

    /// Lays both lists out for a console `rows` high.
    pub fn fit(&self, _cols: u32, rows: u32) {
        for list in &self.sides {
            list.set_room((rows as i32 - EXTRA).max(1) as usize);
        }
    }

    pub fn draw(&self, console: &mut Console) {
        self.fit(console.cols(), console.rows());
        let Some((keeper, sign)) = &self.with else {
            let panel = Panel::new(console, "", WIDTH, 5);
            console.print(panel.inner_x(), panel.y + 1, &ui(T::NOBODY), TEXT_DIM);
            panel.footer(console, &ui(ESC_CLOSE));
            return;
        };
        let rows = self.sides.iter().map(PagedList::tallest).max();
        let rows = rows.unwrap_or(0).max(1) as i32;
        let panel = Panel::new(console, sign, WIDTH, rows + EXTRA);
        let keeper = ("keeper", keeper.clone());
        let gold = |n: u32| ("gold", Arg::Number(n.into()));
        let heads = [(T::YOURS, T::NO_OWN), (T::THEIRS, T::NO_GOODS)];
        for (i, (list, (head, none))) in self.sides.iter().zip(heads).enumerate() {
            let here = i == self.side;
            let (x, y) = (panel.x + 1 + (SIDE + 1) * i as i32, panel.y + 1);
            let column = Panel {
                x,
                y,
                w: SIDE,
                h: rows,
                ..panel
            };
            let color = if here { ACCENT } else { TEXT };
            let head = ui_with(head, &[keeper.clone(), gold(self.gold[i])]);
            console.print_in(x + 1, y, &head, color, SIDE - 13);
            let noted = console.hot.rows.len();
            let ys = y + 1..(y + 1 + rows).min(panel.y + panel.h - 6);
            list.draw_with(console, &column, ys, &ui(none), here, |console, row| {
                let (e, color) = (row.item, row.color());
                let mark = if e.marked > 0 { '+' } else { '-' };
                let x = column.inner_x() + 2;
                console.print(x, row.y, &format!("{} {mark}", row.letter), color);
                console.print(x + 4, row.y, &e.glyph.to_string(), e.fg);
                let (name, _, price) = e.shown();
                let price = format!("{price}{}", if e.outside { '*' } else { ' ' });
                let price_x = column.x + SIDE - price.chars().count() as i32;
                let look = rarity_color(e.look.0, e.look.1, color);
                let name = truncated(name, (price_x - x - 7).max(0) as usize);
                console.print(x + 6, row.y, &name, look);
                console.print(price_x, row.y, &price, color);
            });
            if !here {
                let over = [HINTS.left, HINTS.right][i];
                (console.hot).beside(noted, over, list.at_on_page());
            }
        }
        let (x, y) = (panel.inner_x(), panel.y + panel.h - 6);
        if let Some(e) = self.sides[self.side].selected() {
            let (name, all) = (e.shown().1.clone(), e.counts.len());
            let line = match e.marked == 0 || e.marked == all {
                true => name,
                false => {
                    let count = ("count", Arg::Number(all as i64));
                    ui_with(T::OF, &[("name", Arg::text(name)), count])
                }
            };
            console.print_in(x, y, &line, TEXT, panel.inner_w());
        }
        if let Some(outside) = self.outside {
            let line = ui_with(outside, std::slice::from_ref(&keeper));
            console.print_in(x, y + 1, &line, TEXT_DIM, panel.inner_w());
        }
        let line = match self.deal().map(|(_, terms)| terms) {
            None => ui(T::NOTHING),
            Some(Terms::Short(n)) => ui_with(T::SHORT, &[gold(n)]),
            Some(Terms::Pays(0) | Terms::Gets { gold: 0, lost: 0 }) => {
                ui_with(T::AGREE_EVEN, &[keeper])
            }
            Some(Terms::Pays(n)) => ui_with(T::AGREE_PAY, &[gold(n), keeper]),
            Some(Terms::Gets { gold: n, lost }) => {
                let text = match (n, lost) {
                    (_, 0) => T::AGREE_GETS,
                    (0, _) => T::AGREE_GIFT,
                    _ => T::AGREE_LESS,
                };
                ui_with(text, &[gold(n), ("lost", Arg::Number(lost.into())), keeper])
            }
        };
        console.print_in(x, y + 2, &line, ACCENT, panel.inner_w());
        let letters = self.sides[self.side].letters().unwrap_or_default();
        let mut footer = ui_with(
            T::FOOTER,
            &[
                ("turn", Arg::text(HINTS.left_right())),
                ("letters", Arg::text(letters)),
                ("confirm", Arg::text(HINTS.confirm)),
            ],
        );
        if let Some(pages) = self.sides[self.side].hint() {
            footer = format!("{footer}   {pages}");
        }
        panel.footer(console, &footer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::CONTENT;
    use ascmearc_simulation::{World, action::parse_actions};

    /// The keys mark the sides apart, a whole stack or a part of one, and Enter sends them as one
    /// deal: not with nothing marked, nor what the player cannot pay.
    #[test]
    fn the_marks_are_one_deal() {
        let mut world = World::new(CONTENT.clone(), "courtyard", None).expect("a run");
        for action in parse_actions("wish:arrow:12 goto:58,13").expect("actions") {
            world.apply(&action);
        }
        let view = world.perception();
        let mut screen = BarterScreen::new(&view, Some(view.viewer()));
        let mut press = |keys: &[Press]| keys.iter().map(|k| screen.handle(k)).last();
        let (enter, right, less) = (
            Press::nav(Nav::Enter),
            Press::nav(Nav::Right),
            Press::typed('-'),
        );
        assert_eq!(
            press(std::slice::from_ref(&enter)),
            Some(ScreenAction::Stay),
            "the sword is too dear"
        );
        assert_eq!(
            press(&[less.clone(), enter.clone()]),
            Some(ScreenAction::Stay),
            "nothing"
        );
        // The arrows, all but two.
        let arrows = view.barter().expect("a keeper").own.len() - 1;
        let rows: Vec<Press> = vec![Press::nav(Nav::Mark), less.clone(), less, enter];
        press(&[right]);
        while screen.sides[0]
            .selected()
            .is_some_and(|e| e.counts.len() < 12)
        {
            screen.handle(&Press::nav(Nav::Down));
        }
        let sent = rows.iter().map(|k| screen.handle(k)).last();
        let at = view.barter().expect("a keeper").own[arrows];
        let give = [(at, 10)].into();
        let take = [].into();
        assert_eq!(
            sent,
            Some(ScreenAction::Act(Action::Deal(Deal { give, take })))
        );
    }
}
