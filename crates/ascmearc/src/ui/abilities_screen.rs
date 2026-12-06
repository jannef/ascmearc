//! The abilities menu (#156; `a` in play): everything the player can do
//! because of who they are — racial, class, skill, weapon skill and fighting style, and item
//! abilities — in one menu, unlike ADOM's key for each. It lists
//! `PerceptionView::abilities` (the one registry, `ascmearc_core::ability`) as the one paged list
//! (`paged_list`), grouped by where each comes from under a header per source, lettered down each
//! page from `a`. Each row has the ability's name and what it asks for ("in a direction"); a
//! spell's name has its components after it, dim ("VS": words and a gesture; the spell
//! components design §12), and its state says the roll it makes now and what it costs the
//! player first, as the character
//! screen says a weapon's ("4d6 fire, 26 mana, aimed"; the spell scaling design decision 11),
//! an active weapon ability its stamina ("3 stamina, in a direction"; never its time). One that
//! cannot be used now is greyed out with why ("you hold no shield"), and choosing it says so
//! instead. The selected ability's description shows whole below the list; a spell's adds its
//! reach now ("Range 11, radius 2.") and a reroll ("Your 1s are rolled again.").
//!
//! A letter, or Enter on the `>` row, uses an ability: the menu closes and the ability asks for
//! what it needs, as its action would (a direction in the message line), then is applied as that
//! action ([`ScreenAction::UseAbility`]). The menu opens on the ability used last, so Enter
//! repeats it (and so does the quick-repeat key, `A`, in play). Esc closes it, and so does its
//! own key when it names no row. Read from the perception snapshot when it opens; no game time
//! passes while it is open.
//!
//! Its words are `assets/lang/en/ui/abilities_screen.toml` (`T::…`, [`super::text`]): the worked
//! example of the UI text path (docs/dev/localization.md "UI text").

use super::character_screen::fit_joined;
use super::menu::{HINTS, Nav, Panel, Press};
use super::paged_list::{PagedList, Row, draw_header};
use super::screens::ScreenAction;
use super::text::{abilities_screen as T, label, ui, ui_msg, ui_msg_in, ui_with, word};
use super::{ACCENT, TEXT, TEXT_DIM};
use crate::input::{Bindings, KeyCommand};
use crate::render::console::Console;
use ascmearc_core::ability::{Ability, Aim, Source, Unavailable};
use ascmearc_core::content::{ClassActive, SpellId};
use ascmearc_core::lang::Arg;
use ascmearc_core::perception::PerceptionView;
use ascmearc_core::world::{reach_words, reroll_words};

/// Width of the panel, at least: wider while a row needs it (a weapon ability's name after its
/// skill's, "Sword and Board: Staggering block"), as the console allows.
const WIDTH: i32 = 60;
/// Columns of a row besides its name and its state: the frame, the margins, the cursor, the
/// letter, and the gaps.
const ROW_EXTRA: i32 = 11;
/// Lines of the selected ability's description, at least: three, for a spell's reach and
/// reroll after its words; more while any description (or the notice) needs them, so none is
/// cut (#2219: Pray's band with its clauses).
const DESCRIPTION: i32 = 3;
/// Rows besides the list and the description: the frame, a margin, a gap, a gap, the footer,
/// the frame.
const FRAME: i32 = 6;
/// Console rows the panel leaves free: the message line above it and the status bar below it
/// (#1369), so a tall list pages instead of drawing over them.
const OUTSIDE: i32 = 2;

/// One ability as the menu shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    ability: Ability,
    name: String,
    /// A spell's components ("VS"), shown dim after its name; empty for any other ability.
    tag: String,
    /// Its name as a sentence says it: `ability:<id>`, or Pray's by its band of favour's title
    /// (`prayer_title:<standing>.<face>`, `PerceptionView::ability_phrase`).
    said: Arg,
    description: String,
    /// What it asks for if it can be used now ("in a direction"), else why not.
    state: String,
    available: bool,
}

#[derive(Debug)]
pub struct AbilitiesScreen {
    /// The abilities, grouped by source and paged; its cursor is the `>` row.
    entries: PagedList<Entry, Source>,
    /// Why the ability just chosen cannot be used now, shown in place of the description until
    /// the next press.
    notice: Option<String>,
}

impl AbilitiesScreen {
    /// The menu of the player's abilities (`None` outside a run: none), the cursor on `last`
    /// (the ability used last) if it is listed, else on the first that can be used now.
    pub fn new(view: Option<&PerceptionView<'_>>, last: Option<Ability>) -> Self {
        let entries = view.map_or(Vec::new(), |view| {
            let content = view.content();
            (view.abilities().into_iter())
                .map(|own| {
                    let a = own.ability;
                    let state = match own.unavailable {
                        Some(why) => ui_msg(why.reason(content)),
                        None => needs(a.aim(content)),
                    };
                    // What it costs, then why it cannot be used now, or what it asks for.
                    let why = |cost: String| {
                        let args = [
                            ("cost", Arg::text(cost)),
                            ("why", Arg::text(state.as_str())),
                        ];
                        ui_with(T::COST_WHY, &args)
                    };
                    let aim = |cost: String| {
                        let args = [
                            ("cost", Arg::text(cost)),
                            ("aim", Arg::text(state.as_str())),
                        ];
                        ui_with(T::COST_AIM, &args)
                    };
                    // A spell says the roll it makes now with its type, as the character
                    // screen says a weapon's (the spell scaling design decision 11), and what
                    // it costs the player, first; short of mana, what they have; one cast at a
                    // place, that it is aimed (the row has no room for more).
                    let state = match a {
                        Ability::Spell(spell) => {
                            let head = spell_head(view, spell);
                            match own.unavailable {
                                Some(Unavailable::NoMana) => {
                                    let mana = Arg::Number(i64::from(view.own_mana().0));
                                    let args = [("cost", Arg::text(head)), ("mana", mana)];
                                    ui_with(T::SHORT_OF_MANA, &args)
                                }
                                Some(_) => why(head),
                                None if state.is_empty() => head,
                                None => ui_with(T::AIMED, &[("cost", Arg::text(head))]),
                            }
                        }
                        // An active weapon ability says what it costs the player in
                        // stamina, first (never its time).
                        Ability::Weapon(_, id) if content.weapon_ability(id).active.is_some() => {
                            let stamina = Arg::Number(i64::from(view.own_weapon_stamina(id)));
                            let head = ui_with(T::STAMINA, &[("stamina", stamina)]);
                            match own.unavailable {
                                Some(_) => why(head),
                                None if state.is_empty() => head,
                                None => aim(head),
                            }
                        }
                        // Charge says its stamina, a point and 1, 2, 3, ... for the paces
                        // (#2108); nothing with Onrǣs worn (#2123).
                        Ability::Class(ClassActive::Charge) => {
                            let (base, per) = content.charge_cost().unwrap_or((0, 0));
                            let pace = |n: u16| Arg::Number(i64::from(per) * i64::from(n));
                            let args = [
                                ("base", Arg::Number(i64::from(base))),
                                ("first", pace(1)),
                                ("second", pace(2)),
                                ("third", pace(3)),
                            ];
                            let head = match view.own_charge_free() {
                                true => ui_with(T::CHARGE_FREE, &[]),
                                false => ui_with(T::CHARGE_STAMINA, &args),
                            };
                            match own.unavailable {
                                Some(_) => why(head),
                                None => aim(head),
                            }
                        }
                        _ => state.clone(),
                    };
                    let said: Arg = view.ability_phrase(a).into();
                    let entry = Entry {
                        ability: a,
                        name: label(said.clone()),
                        tag: components(view, a),
                        said,
                        description: describe(view, a),
                        state,
                        available: own.unavailable.is_none(),
                    };
                    (own.source, entry)
                })
                .collect()
        });
        let mut entries = PagedList::grouped(entries, |source| word(source.name(), "Bare"));
        let start = (entries.iter().position(|e| Some(e.ability) == last))
            .or_else(|| entries.iter().position(|e| e.available));
        if let Some(start) = start {
            entries.select(start);
        }
        Self {
            entries,
            notice: None,
        }
    }

    /// The ability on the `>` row, if any.
    #[cfg(test)]
    fn selected(&self) -> Option<Ability> {
        self.entries.selected().map(|e| e.ability)
    }

    /// Applies a key press: a letter on the page shown, or Enter on the `>` row, uses its
    /// ability (or says why it cannot be used now); ↑↓ move the cursor and the list keys turn
    /// the page; Esc closes the menu, and so does its own key when that names no row.
    pub fn handle(&mut self, press: &Press, bindings: &Bindings) -> ScreenAction {
        self.notice = None;
        let own_key = (press.binding.as_ref())
            .is_some_and(|key| bindings.owner(key) == Some(KeyCommand::Abilities));
        if press.nav == Nav::Back {
            return ScreenAction::Close;
        }
        // Letters name the page's abilities (even `j` and `k`, which move selections elsewhere).
        if let Some(c) = press.text.filter(char::is_ascii_lowercase) {
            return match self.entries.at_letter(c) {
                Some(index) => self.choose(index),
                None if own_key => ScreenAction::Close,
                None => ScreenAction::Stay,
            };
        }
        match press.nav {
            _ if own_key => return ScreenAction::Close,
            Nav::Enter if self.entries.is_empty() => return ScreenAction::Close,
            Nav::Enter => return self.choose(self.entries.cursor()),
            nav => {
                self.entries.navigate(nav);
            }
        }
        ScreenAction::Stay
    }

    /// Chooses entry `index`: uses its ability, or says why it cannot be used now.
    fn choose(&mut self, index: usize) -> ScreenAction {
        self.entries.select(index);
        match self.entries.get(index) {
            Some(entry) if entry.available => ScreenAction::UseAbility(entry.ability),
            Some(entry) => {
                let args = [
                    ("ability", entry.said.clone()),
                    ("why", Arg::text(entry.state.as_str())),
                ];
                self.notice = Some(ui_with(T::NOTICE, &args));
                ScreenAction::Stay
            }
            None => ScreenAction::Stay,
        }
    }

    /// Lays the list out for a console of `cols` by `rows`: how many rows a page may take (the
    /// panel keeps off the message line and the status bar).
    /// Drawing calls it, and so does the screen stack before a press, so a letter names what is
    /// drawn.
    pub fn fit(&self, cols: u32, rows: u32) {
        // At least a header and a row, the description then cut on a console too short.
        let extra = FRAME + self.description_lines(cols);
        self.entries
            .set_room((rows as i32 - OUTSIDE - extra).max(2) as usize);
    }

    /// The panel's width on a console of `cols` columns: wider while a row needs it.
    fn width(&self, cols: u32) -> i32 {
        let longest = |f: fn(&Entry) -> &str| {
            (self.entries.iter())
                .map(|e| f(e).chars().count())
                .max()
                .unwrap_or(0) as i32
        };
        let named = (self.entries.iter().map(Entry::named_len))
            .max()
            .unwrap_or(0) as i32;
        let wide = named + longest(|e| &e.state) + ROW_EXTRA;
        wide.clamp(WIDTH, (cols as i32).max(WIDTH))
    }

    /// Lines the description takes on a console of `cols` columns: the most any ability's
    /// description (or the notice) wraps to, at least [`DESCRIPTION`]. The same on every row,
    /// so the panel keeps its height as the cursor moves, and no description is cut (#2219).
    fn description_lines(&self, cols: u32) -> i32 {
        // The panel's inner width (`Panel::new` keeps the panel on the console, `inner_w`).
        let inner = (self.width(cols).min(cols as i32) - 4).max(1);
        let texts =
            (self.entries.iter().map(|e| e.description.as_str())).chain(self.notice.as_deref());
        (texts.map(|text| wrap(text, inner).len() as i32)).fold(DESCRIPTION, i32::max)
    }

    pub fn draw(&self, console: &mut Console, bindings: &Bindings) {
        self.fit(console.cols(), console.rows());
        let count = self.entries.tallest().max(1) as i32;
        let width = self.width(console.cols());
        let description = self.description_lines(console.cols());
        let height = (count + FRAME + description).min(console.rows() as i32 - OUTSIDE);
        let title = format!(" {} ", ui(T::TITLE));
        let panel = Panel::new(console, &title, width, height);
        // On a console too short for the whole panel the list comes first: the description
        // has the lines left.
        let description = description.min(panel.h - FRAME - count).max(0);
        self.entries.draw_label(console, &panel);
        let (x, top) = (panel.inner_x(), panel.y + 2);
        let fits = |y: i32| y < panel.y + panel.h - 2;
        if self.entries.is_empty() && fits(top) {
            console.print_in(x + 2, top, &ui(T::NONE), TEXT_DIM, panel.inner_w() - 2);
        }
        // The name column: the longest name (with its tag) on any page, so turning the page
        // keeps it.
        let name_w = (self.entries.iter().map(Entry::named_len))
            .max()
            .unwrap_or(0) as i32;
        let cursor = self.entries.cursor();
        let visible = (panel.h - FRAME).max(1) as usize;
        for (row, y) in self.entries.rows().into_iter().take(visible).zip(top..) {
            if !fits(y) {
                break;
            }
            let (index, letter) = match row {
                Row::Header(name) => {
                    draw_header(console, x, y, name);
                    continue;
                }
                Row::Item { index, letter } => (index, letter),
            };
            let Some(entry) = self.entries.get(index) else {
                continue;
            };
            let selected = index == cursor;
            // Greyed out when it cannot be used now; the reason beside it says why, so it reads
            // without color too.
            let color = match (entry.available, selected) {
                (false, _) => TEXT_DIM,
                (true, true) => ACCENT,
                (true, false) => TEXT,
            };
            if selected {
                console.print(x, y, ">", ACCENT);
            }
            console.print(x + 2, y, &format!("{letter}  {}", entry.name), color);
            if !entry.tag.is_empty() {
                let tag_x = x + 5 + entry.name.chars().count() as i32 + 1;
                console.print(tag_x, y, &entry.tag, TEXT_DIM);
            }
            let state_x = x + 5 + name_w + 2;
            let room = panel.x + panel.w - 2 - state_x;
            console.print_in(state_x, y, &entry.state, TEXT_DIM, room);
        }
        // Below the list: why the ability just chosen cannot be used, else what the selected
        // one does.
        let (text, color) = match (&self.notice, self.entries.selected()) {
            (Some(notice), _) => (notice.as_str(), ACCENT),
            (None, Some(entry)) => (entry.description.as_str(), TEXT_DIM),
            (None, None) => ("", TEXT_DIM),
        };
        let lines = wrap(text, panel.inner_w());
        // In a panel cut short, never over the list. Words past its lines (only on a console
        // too short for the whole panel) go on the last one, which the panel then cuts.
        let first = panel.y + panel.h - 3 - description;
        let shown = lines.len().min(description as usize);
        for (i, y) in (0..shown).zip(first..) {
            let line = if i + 1 == shown {
                lines[i..].join(" ")
            } else {
                lines[i].clone()
            };
            if fits(y) && y >= top + count {
                console.print_in(x, y, &line, color, panel.inner_w());
            }
        }
        panel.footer(console, &self.footer(bindings));
    }

    /// The footer: the letters of the page shown and Enter to use, the page keys while there are
    /// pages, and how to leave, keys as bound.
    fn footer(&self, bindings: &Bindings) -> String {
        let keys = HINTS;
        let page = (self.entries.hint(&keys)).map_or(String::new(), |hint| format!("{hint}   "));
        let confirm = ("confirm", Arg::text(keys.confirm));
        let close = match bindings.keys_of(KeyCommand::Abilities).first() {
            Some(key) if self.entries.is_empty() => {
                ui_with(T::CLOSE_OWN, &[("own", Arg::text(key.display()))])
            }
            _ => ui(T::CLOSE),
        };
        let used = match self.entries.last_letter() {
            Some('a') => ui_with(T::USE_A, &[confirm]),
            Some(last) => ui_with(
                T::USE_LETTERS,
                &[("last", Arg::text(last.to_string())), confirm],
            ),
            None => return close,
        };
        format!("{used}   {page}{close}")
    }
}

impl Entry {
    /// Columns its name and its tag take.
    fn named_len(&self) -> usize {
        let tag = self.tag.chars().count();
        self.name.chars().count() + if tag > 0 { tag + 1 } else { 0 }
    }
}

/// A spell's components as its row's tag, a letter each in the order V, S, M ("VS"; the spell
/// components design §12): spell data the player sees. A `material` (a gem, herbs) is its M, and
/// so is a corpse spell's corpse. Empty for any other ability.
fn components(view: &PerceptionView<'_>, ability: Ability) -> String {
    use ascmearc_core::content::Component;
    let Ability::Spell(spell) = ability else {
        return String::new();
    };
    let Some(def) = view.content().spell_of(spell) else {
        return String::new();
    };
    let letters = (def.components.iter()).map(|c| match c {
        Component::Verbal => ui(T::COMPONENT_VERBAL),
        Component::Somatic => ui(T::COMPONENT_SOMATIC),
    });
    let material = (def.aims_corpse() || def.material.is_some()).then(|| ui(T::COMPONENT_MATERIAL));
    letters.chain(material).collect()
}

/// `text` in lines of at most `width` characters, broken between words.
fn wrap(text: &str, width: i32) -> Vec<String> {
    let words: Vec<String> = text.split(' ').map(String::from).collect();
    fit_joined(&words, " ", width)
}

/// The one-line description of `ability`; a spell's says how far it reaches now, in cells
/// ("Range 11, radius 2."), and which faces of its dice the player rolls again ("Your 1s are
/// rolled again.").
fn describe(view: &PerceptionView<'_>, ability: Ability) -> String {
    let content = view.content();
    // Its line in the player's language; Pray's its band of favour's (`ability_description`).
    let mut text = ui_msg_in(content, view.ability_description(ability));
    // Pray ends with where the player stands with their god, when not heard.
    if let (Ability::Pray, Some(clause)) = (ability, view.pray_clause()) {
        text += &format!(" {}", ui_msg(clause));
    }
    // Beside an altar of the player's own faith, with their god's nearness (at the other side's,
    // heresy's warning is the description itself, `pray_description`).
    let place = view
        .pray_place()
        .filter(|p| view.pray_description().as_ref() != Some(p));
    if let (Ability::Pray, Some(place)) = (ability, place) {
        text += &format!(" {}", ui_msg(place));
    }
    // And with its tiring of being asked, while it is.
    if let (Ability::Pray, Some(tired)) = (ability, view.pray_tired()) {
        text += &format!(" {}", ui_msg(tired));
    }
    let Ability::Spell(spell) = ability else {
        return text;
    };
    let reach = (content.spell_of(spell).zip(view.own_spell_reach(spell)))
        .and_then(|(def, reach)| reach_words(def.shape, reach));
    if let Some(reach) = reach {
        text += &format!(" {}", ui_with(T::REACH, &[("reach", reach.into())]));
    }
    if let Some(reroll) = reroll_words(view.own_spell_reroll(spell)) {
        text += &format!(" {}", ui_msg(reroll));
    }
    if let Some(material) = material_words(view, spell) {
        text += &format!(" {material}");
    }
    text
}

/// What a spell's material is and how many casts the pack holds it for ("Uses up a gem worth at
/// least 300 gold (you carry enough for 2)."; the spell components design §12): the count only
/// where the player can tell (a gem's worth needs Gem lore). `None` for a spell with none.
fn material_words(view: &PerceptionView<'_>, spell: SpellId) -> Option<String> {
    use ascmearc_core::content::SpellMaterial;
    let (material, casts) = view.own_spell_material(spell)?;
    use ascmearc_core::lang::{MessageId, Msg};
    // What it uses up, a clause nested in the line (rendered in the line's language).
    let need: Arg = match material {
        SpellMaterial::Gem(worth) => Msg::new(MessageId::new(T::MATERIAL_GEM.id))
            .role("worth", Arg::Number(i64::from(worth))),
        SpellMaterial::Herbs(count) => Msg::new(MessageId::new(T::MATERIAL_HERBS.id))
            .role("count", Arg::Number(i64::from(count))),
    }
    .into();
    Some(match casts {
        Some(casts) => ui_with(
            T::MATERIAL_CASTS,
            &[("need", need), ("casts", Arg::Number(i64::from(casts)))],
        ),
        None => ui_with(T::MATERIAL, &[("need", need)]),
    })
}

/// What a spell's row says first, here and on the Magic page: the roll the player would make
/// now with its type, and what it costs them ("4d6 fire, 26 mana"; "3 mana" for one that rolls
/// nothing).
pub(super) fn spell_head(view: &PerceptionView<'_>, spell: SpellId) -> String {
    let cost = (
        "cost",
        Arg::Number(i64::from(view.own_spell_cost(spell).unwrap_or(0))),
    );
    match view.own_spell_roll(spell) {
        Some(roll) => ui_with(T::ROLL_MANA, &[("roll", roll.text.into()), cost]),
        None => ui_with(T::MANA, &[cost]),
    }
}

/// What an ability that can be used now asks for, as its row says it.
pub(super) fn needs(aim: Aim) -> String {
    let text = match aim {
        Aim::Nothing => return String::new(),
        Aim::Direction => T::AIM_DIRECTION,
        Aim::Cell => T::AIM_CELL,
        Aim::Corpse => T::AIM_CORPSE,
        Aim::Ailment => T::AIM_AILMENT,
        Aim::Item(_) => T::AIM_ITEM,
        Aim::Rig => T::AIM_RIG,
        Aim::Spell => T::AIM_SPELL,
        // It opens the profession's list, as the ellipsis in its name says.
        Aim::Recipes => return String::new(),
    };
    ui(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::KeyBinding;
    use ascmearc_core::World;
    use ascmearc_core::action::parse_actions;
    use std::sync::Arc;

    /// The showcase's thief, with the storeroom's small shield in hand if `shield`: its door
    /// opened, then the shield picked up where it lies (#2931: put there, no walk).
    fn thief(shield: bool) -> World {
        let walk = "goto:23,14 open:W goto:21,13 pickup:a equip:off_hand:b";
        thief_after(if shield { walk } else { "" })
    }

    /// The showcase's thief after `walk`.
    fn thief_after(walk: &str) -> World {
        let content = Arc::new(ascmearc_assets::content().expect("content"));
        let mut world = World::new(content, "showcase", None).expect("world");
        for action in parse_actions(walk).expect("actions") {
            world.apply(&action);
        }
        world
    }

    fn drawn(screen: &AbilitiesScreen, cols: u32, rows: u32) -> Vec<String> {
        let mut console = Console::default();
        console.resize(cols, rows);
        screen.draw(&mut console, &Bindings::default());
        (0..console.rows() as i32)
            .map(|y| {
                (0..console.cols() as i32)
                    .map(|x| console.get(x, y).map_or(' ', |c| c.ch))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn lists_the_abilities_by_source_greying_out_what_cannot_be_used() {
        // Away from a door, Listen is left out, and what acts on something beside the player is
        // greyed with nothing there (#1327).
        let world = thief(false);
        let screen = AbilitiesScreen::new(Some(&world.perception()), None);
        let text = drawn(&screen, 80, 30).join("\n");
        for expected in [
            " Abilities ",
            "Birth sign",
            "> a  Transfixing stare  at a place you see",
            "Faith",
            // Everyone starts faithless (#2810): Pray is greyed with why.
            "  b  Pray",
            "Skills",
            // Bluff's use (#3132): the thief is trained in Bluff.
            "  c  Throw your voice   at a place you see",
            "  d  Disarm a trap      no known trap beside you",
            "  e  Pick lock          no lock beside you",
            "  f  Steal              no one beside you to rob",
            "  g  Rig a trap         a trap beside you",
            "  h  Salvage            on something you carry",
            "Weapon skills",
            "  i  Shield bash        you hold no shield",
            "a-i or Enter use   Esc close",
        ] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
        assert!(!text.contains("Listen at a door"), "{text}");
        // Untrained in Metalcraft and Woodcraft, the thief has no profession rows (#1387).
        assert!(
            !text.contains("Metalcraft…") && !text.contains("Woodcraft…"),
            "{text}"
        );
        // The cursor starts on the first that can be used: the thief's birth sign's stare (a
        // Basilisk's).
        let stare = Ability::Sign(ascmearc_core::content::SignActive::TransfixingStare);
        assert_eq!(screen.selected(), Some(stare));
        assert_eq!(screen.selected().map(|a| a.source()), Some(Source::Sign));
        // Below the hall's door, Pick lock may be used, and Listen: every thief is trained in
        // it (the thief design §4.4).
        let world = thief_after("move:N*3");
        let screen = AbilitiesScreen::new(Some(&world.perception()), None);
        let text = drawn(&screen, 80, 30).join("\n");
        for expected in [
            "  e  Listen at a door   in a direction",
            "  f  Pick lock          in a direction",
        ] {
            assert!(text.contains(expected), "{expected:?} in\n{text}");
        }
    }

    #[test]
    fn a_letter_uses_an_ability_that_can_be_used_and_says_why_not_otherwise() {
        let b = Bindings::default();
        let world = thief(false);
        let mut screen = AbilitiesScreen::new(Some(&world.perception()), None);
        assert_eq!(screen.handle(&Press::typed('i'), &b), ScreenAction::Stay);
        assert_eq!(screen.selected(), Some(Ability::ShieldBash));
        let text = drawn(&screen, 80, 30).join("\n");
        assert!(text.contains("Shield bash: you hold no shield."), "{text}");
        // The next press clears the notice; the description shows again.
        screen.handle(&Press::nav(Nav::Down), &b);
        let text = drawn(&screen, 80, 30).join("\n");
        assert!(!text.contains("you hold no shield."), "{text}");
        // With a shield in hand but no foe beside, it says so (#1327).
        let world = thief(true);
        let mut screen = AbilitiesScreen::new(Some(&world.perception()), None);
        assert_eq!(screen.handle(&Press::typed('i'), &b), ScreenAction::Stay);
        let text = drawn(&screen, 80, 30).join("\n");
        assert!(text.contains("Shield bash: no foe within reach."), "{text}");
        // Someone beside to rob (an ally): Steal can be used; the cursor starts on the first that
        // can be used (the birth sign's stare) unless another was used last.
        let world = thief_after("ally:panther");
        let mut screen = AbilitiesScreen::new(Some(&world.perception()), None);
        let stare = Ability::Sign(ascmearc_core::content::SignActive::TransfixingStare);
        assert_eq!(screen.selected(), Some(stare));
        assert_eq!(
            screen.handle(&Press::typed('f'), &b),
            ScreenAction::UseAbility(Ability::Steal)
        );
        let last = Some(Ability::Steal);
        let mut screen = AbilitiesScreen::new(Some(&world.perception()), last);
        assert_eq!(screen.selected(), Some(Ability::Steal));
        let text = drawn(&screen, 80, 30).join("\n");
        assert!(
            text.contains("> f  Steal              in a direction"),
            "{text}"
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Enter), &b),
            ScreenAction::UseAbility(Ability::Steal)
        );
        // `a` names the first row here (the stare), so it does not close the menu; Esc does.
        assert_eq!(
            screen.handle(&Press::typed('a'), &b),
            ScreenAction::UseAbility(stare)
        );
        assert_eq!(
            screen.handle(&Press::nav(Nav::Back), &b),
            ScreenAction::Close
        );
    }

    #[test]
    fn a_tall_list_pages_and_never_covers_the_first_or_last_console_row() {
        let world = thief(false);
        let screen = AbilitiesScreen::new(Some(&world.perception()), None);
        // Room for five rows of list only, beside Salvage's description of five lines: the
        // thief's rows make three pages.
        let lines = drawn(&screen, 80, 18);
        assert!(lines[0].trim().is_empty(), "{lines:?}");
        assert!(lines[17].trim().is_empty(), "{lines:?}");
        assert!(lines.join("\n").contains("Page 1/3"), "{lines:?}");
    }

    #[test]
    fn every_description_shows_whole() {
        // Exalted and the god tired: the prayer's description is the longest there is (#2219).
        let world = thief_after(
            "profess:mynster piety:1000 afflict:poisoned pray afflict:poisoned pray afflict:poisoned pray \
             piety:2000",
        );
        let mut screen = AbilitiesScreen::new(Some(&world.perception()), None);
        let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let count = screen.entries.iter().count();
        for (cols, rows) in [(80, 30), (100, 30), (80, 24)] {
            screen.entries.select(0);
            for _ in 0..count {
                let entry = screen.entries.selected().expect("an entry").clone();
                let drawn = drawn(&screen, cols, rows).join(" ").replace('│', " ");
                let shown = flat(&entry.description);
                assert!(flat(&drawn).contains(&shown), "{shown:?} in\n{drawn}");
                screen.handle(&Press::nav(Nav::Down), &Bindings::default());
            }
        }
        let pray = (screen.entries.iter()).find(|e| e.ability == Ability::Pray);
        let pray = pray.expect("Pray").description.clone();
        assert!(
            pray.ends_with("Your god has heard much from you of late."),
            "{pray}"
        );
    }

    #[test]
    fn the_prayer_is_named_by_its_title_in_the_language_shown() {
        // #3195: a Mynster thief is heard, so Pray is named by the holy face's lowest title,
        // which a Finnish menu says in Finnish ("Bede" in English).
        let world = thief_after("profess:mynster");
        crate::ui::text::use_language("fi");
        let screen = AbilitiesScreen::new(Some(&world.perception()), None);
        crate::ui::text::use_language("en");
        let pray = (screen.entries.iter())
            .find(|e| e.ability == Ability::Pray)
            .expect("Pray is listed");
        assert_eq!(pray.name, "Anomus");
    }

    #[test]
    fn it_opens_on_the_ability_used_last() {
        let world = thief(false);
        let view = world.perception();
        let last = view.abilities()[2].ability;
        let screen = AbilitiesScreen::new(Some(&view), Some(last));
        assert_eq!(screen.selected(), Some(last));
    }

    #[test]
    fn empty_and_tiny_consoles() {
        let b = Bindings::default();
        let mut none = AbilitiesScreen::new(None, None);
        let text = drawn(&none, 80, 30).join("\n");
        assert!(text.contains("You have no abilities."), "{text}");
        assert!(text.contains("a or Esc close"), "{text}");
        let a = Press {
            binding: KeyBinding::from_text("a"),
            ..Press::typed('a')
        };
        assert_eq!(none.handle(&a, &b), ScreenAction::Close);
        let world = thief(true);
        let last = Some(Ability::ShieldBash);
        let screen = AbilitiesScreen::new(Some(&world.perception()), last);
        for (cols, rows) in [(48, 12), (30, 8), (5, 3), (0, 0)] {
            assert_eq!(drawn(&screen, cols, rows).len(), rows as usize);
        }
        // A short console pages the list, showing the cursor's page: letters restart on it.
        let last = Some(Ability::ShieldBash);
        let screen = AbilitiesScreen::new(Some(&world.perception()), last);
        let text = drawn(&screen, 80, 13).join("\n");
        assert!(text.contains("Page 9/9"), "{text}");
        assert!(text.contains("> a  Shield bash"), "{text}");
    }
}
