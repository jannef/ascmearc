//! The dialogs and screens input opens before an action: what a step asks first
//! (deep water, leaving a shop owing, a known trap, a hungry journey, an offer, an anvil's
//! screen), selling what is dropped in a shop, the Heal ability's choice, a burst that may
//! catch the reader, the rite on a priced altar, and leaving the campaign by an ending.
//! `input` decides when to ask; these say what, in the words of
//! `assets/lang/en/ui/step_dialogs.toml`.

use super::text::{label, step_dialogs as T, ui, ui_msg, ui_with, word};
use crate::ui::{Aim, AimKind, Dialog, ScreenAction, ScreenName};
use ascmearc_simulation::ability::Ability;
use ascmearc_simulation::content::{LevelKind, Offer, RecipeUse, TerrainId};
use ascmearc_simulation::hunger::Hunger;
use ascmearc_simulation::lang::{Arg, Phrase};
use ascmearc_simulation::perception::{CellView, PerceptionView, ShopView};
use ascmearc_simulation::{Action, Dir, Positions};

/// What a step in `dir` asks first, if anything: a dialog ([`step_dialog`]) or the screen it opens
/// instead ([`step_screen`]).
pub(crate) fn step_asks(view: &PerceptionView<'_>, dir: Dir) -> Option<ScreenAction> {
    (step_dialog(view, dir).map(ScreenAction::from))
        .or_else(|| step_screen(view, dir).map(ScreenAction::Open))
}

/// The dialog a step in `dir` asks first, if any: diving into deep water, leaving a shop owing,
/// stepping onto a known trap, setting out hungry on the overworld, an offer, or going out
/// where an ending is offered. One dialog a step, the first that applies: the dive comes first
/// because it always asks, and any other dialog's "go on" would step in unasked; its own "Dive in"
/// is a plain move, which the rules still judge (the keeper turns back one who owes).
fn step_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    (deep_water_dialog(view, dir))
        .or_else(|| leaving_dialog(view, dir))
        .or_else(|| trap_dialog(view, dir))
        .or_else(|| hunger_dialog(view, dir))
        .or_else(|| offer_dialog(view, dir))
        .or_else(|| going_out_dialog(view, dir))
}

/// The dialog a step in `dir` asks first where an ending is offered and the step goes no further
/// on the land (onto ground seen to be no way to walk: Beorggeat's way out at the pass's far end
/// on the walk, the mountains around it on the map): [`depart_dialog`], the one `<` asks there.
fn going_out_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    let walkable = match view.cell(view.viewer().step(dir)) {
        CellView::Visible(t) | CellView::Remembered(t) => view.content().terrain(t).walkable,
        CellView::Unknown => true,
    };
    if walkable {
        return None;
    }
    depart_dialog(view)
}

/// The dialog `<` asks where an ending is offered ([`PerceptionView::departure`]): titled by the
/// place's name, asking the row's `ask` (in the words of the run's motive, where the row has them);
/// leave (`y`: `Action::Depart`, which ends the run) or stay (`n`, Esc; selected first). None
/// where no ending is offered: `<` is a plain ascent there.
pub(crate) fn depart_dialog(view: &PerceptionView<'_>) -> Option<Dialog> {
    let row = view.departure()?;
    let content = view.content();
    let code = super::text::language_code();
    let title =
        ascmearc_simulation::messages::arg_in(content, &code, &row.place.clone().into(), "Bare");
    let leave = ui(T::DEPART_LEAVE);
    let ask = super::text::data_line(row.ask(view.motive()));
    let stay = ui(T::DEPART_STAY);
    Some(Dialog::yes_no(title, ask, leave, Action::Depart, stay))
}

/// A shop's sign, its dialogs' title, in the language shown: "Grimbold's General Store".
fn sign(view: &PerceptionView<'_>, shop: &ShopView<'_>) -> String {
    let code = super::text::language_code();
    ascmearc_simulation::messages::arg_in(view.content(), &code, &shop.sign(), "bare")
}

/// The dialog a step in `dir` opens first, if it leaves the shop the player stands in owing
/// anything. Out of its door: pay and leave in one action (offered only with
/// the gold; else the dialog says what they owe and have), or not, and the keeper turns them
/// back one step (declining and Esc send the step, which the rules turn back). Any other way
/// out (a wall dug open), or the door once the keeper has warned a player short of gold
/// ([`ShopView::warned`]): pay and leave, leave without paying (theft), or stay.
fn leaving_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    let to = view.viewer().step(dir);
    let (shop, owed) = view.owed_on_leaving(to)?;
    let gold = view.own_gold();
    let (keeper, owed_arg) = (
        ("keeper", Arg::text(shop.keeper())),
        ("owed", Arg::Number(owed.into())),
    );
    let owing = [keeper.clone(), owed_arg.clone()];
    let pay = ui_with(T::PAY_LEAVE, std::slice::from_ref(&owed_arg));
    let turned_back = gold >= owed || !shop.warned();
    let dialog = if shop.is_exit(to) && turned_back {
        if gold >= owed {
            Dialog::new(sign(view, &shop), ui_with(T::OWE, &owing))
                .accept(pay, Action::Pay(Some(dir)))
                .decline(ui(T::DONT_PAY), Action::Move(dir))
        } else {
            let text = match gold {
                0 => ui_with(T::OWE_NONE, &owing),
                n => {
                    let have = ("gold", Arg::Number(n.into()));
                    ui_with(T::OWE_ONLY, &[keeper, owed_arg, have])
                }
            };
            Dialog::new(sign(view, &shop), text).decline(ui(T::GO_BACK), Action::Move(dir))
        }
    } else {
        let pay = (pay, Action::Pay(Some(dir)));
        theft_dialog(view, (&shop, owed), pay, Action::Move(dir))
    };
    Some(dialog)
}

/// The question before the player leaves `shop` owing it `owed` by a way its keeper does not
/// stand in: `pay` (its label and its action; only with the gold), `leave` without paying
/// (theft), or stay.
fn theft_dialog(
    view: &PerceptionView<'_>,
    (shop, owed): (&ShopView<'_>, u32),
    (pay, paying): (String, Action),
    leave: Action,
) -> Dialog {
    let owing = [
        ("keeper", Arg::text(shop.keeper())),
        ("owed", Arg::Number(owed.into())),
    ];
    let dialog = Dialog::new(sign(view, shop), ui_with(T::THEFT, &owing));
    let dialog = match view.own_gold() >= owed {
        true => dialog.accept(pay, paying),
        false => dialog,
    };
    dialog
        .plain(ui(T::LEAVE_UNPAID), ScreenAction::LeaveUnpaid(leave))
        .cancel(ui(T::STAY), ScreenAction::Close)
}

/// The dialog `action`, any but a step, asks first if it could carry the player out of a shop
/// they owe ([`PerceptionView::owed_if_done`]: the stairs, a blink, a charge).
pub(crate) fn carried_out_dialog(view: &PerceptionView<'_>, action: &Action) -> Option<Dialog> {
    let (shop, owed) = view.owed_if_done(action)?;
    let pay = ui_with(T::PAY, &[("owed", Arg::Number(owed.into()))]);
    let pay = (pay, Action::Pay(None));
    Some(theft_dialog(view, (&shop, owed), pay, action.clone()))
}

/// The dialog dropping the inventory stacks `letters` opens first, if the shop the player stands
/// in would buy some of them: sell them, or keep them (nothing is dropped).
pub(crate) fn sale_dialog(view: &PerceptionView<'_>, letters: &Positions) -> Option<Dialog> {
    let sale = view.sale(letters)?;
    let shop = view.shop_here()?;
    let what = ascmearc_simulation::object::phrase(&sale.stacks, view.lore());
    let offer = ("offer", Arg::Number(sale.offer.into()));
    let args = [
        ("keeper", Arg::text(shop.keeper())),
        offer.clone(),
        ("what", Arg::text(what)),
    ];
    let sell = ui_with(T::SELL, &[offer]);
    Some(
        Dialog::new(sign(view, &shop), ui_with(T::SALE, &args))
            .accept(sell, Action::Sell(letters.clone()))
            .cancel(ui(T::KEEP_IT), ScreenAction::Close),
    )
}

/// The Heal ability's choice when the player may treat several things: one
/// option for each, in the order the rules list them, and a way out.
pub(crate) fn treat_dialog(ailments: &[ascmearc_simulation::heal::OwnAilment]) -> Dialog {
    let dialog = Dialog::new(ui(T::HEAL_TITLE), ui(T::HEAL_ASK));
    (ailments.iter())
        .fold(dialog, |d, a| {
            d.plain(ui_msg(a.name.clone()), a.action.clone())
        })
        .cancel(ui(T::NEVER_MIND), ScreenAction::Close)
}

/// The question before the rite (Consecrate, Defile) turns a town: an altar made old, or ground
/// cursed, on a town's level ([`PerceptionView::rite_turns_town`]): the town's line; go on, or
/// leave it (nothing spent). Its title is the rite's name.
pub(crate) fn rite_dialog(view: &PerceptionView<'_>, ability: Ability) -> Option<Dialog> {
    if !view.rite_turns_town(ability) {
        return None;
    }
    let action = ability.action(view.content(), None)?;
    let code = super::text::language_code();
    let name = view.content().ability_phrase(ability).into();
    let title = ascmearc_simulation::messages::arg_in(view.content(), &code, &name, "Bare");
    Some(asked(title, action))
}

/// The rite's question, titled `title`, going on with `action`.
fn asked(title: String, action: Action) -> Dialog {
    Dialog::new(title, ui(T::RITE_TOWN))
        .accept(ui(T::GO_ON), action)
        .cancel(ui(T::LEAVE_IT), ScreenAction::Close)
}

/// The question before `aim` looses a burst that may catch the player too (a scroll read, a flask
/// thrown, a wand zapped, a spell cast), as far as they know ([`Aim::catches_reader`]): loose it
/// anyway, aim again (back at the same cell), or not.
pub(crate) fn burst_dialog(view: &PerceptionView<'_>, aim: Aim) -> Option<Dialog> {
    // The burst's noun ("fireball"), `spell_noun:<id>`.
    let noun = ("noun", aim.catches_reader(view)?.into());
    let action = aim.action(view.content())?;
    let mut args = vec![noun];
    let (ask, yes, no) = match aim.kind {
        AimKind::Read(_) => (T::BURST_READ, T::READ_IT, T::DONT_READ),
        AimKind::Throw(_) => (T::BURST_THROW, T::THROW_IT, T::DONT_THROW),
        AimKind::Zap(_) => (T::BURST_ZAP, T::ZAP_IT, T::DONT_ZAP),
        AimKind::Fire | AimKind::Ability(_) => (T::BURST_CAST, T::CAST_IT, T::DONT_CAST),
    };
    if let AimKind::Read(item) | AimKind::Throw(item) | AimKind::Zap(item) = aim.kind {
        let object = view.inventory().get(item)?.object;
        // An unknown scroll is a gamble: nothing warns of what it may do.
        if view.lore().label(object).is_some() {
            return None;
        }
        let id = &view.content().object(object).id;
        args.push(("item", Phrase::id(format!("object:{id}")).into()));
    }
    Some(
        Dialog::new(ui(T::TOO_CLOSE), ui_with(ask, &args))
            .accept(ui(yes), action)
            .decline(ui(T::AIM_AGAIN), ScreenAction::AimAgain(aim))
            .cancel(ui(no), ScreenAction::Close),
    )
}

/// The dialog a step in `dir` opens first, if it goes onto a trap the player knows, where no one
/// they see stands (moving there would be an attack, or stop): "Really step
/// onto the fireball trap?", to step onto it or stay back (the safe answer, selected first). A
/// door's trap is not stepped on, so a door never asks.
fn trap_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    let to = view.viewer().step(dir);
    let door = match view.cell(to) {
        CellView::Visible(t) | CellView::Remembered(t) => view.content().terrain(t).is_door(),
        CellView::Unknown => false,
    };
    let trap = view
        .trap(to)
        .filter(|_| !door && view.actor_at(to).is_none())?;
    // The trap by its name (`trap:<id>`).
    let trap = ("trap", view.content().trap_phrase(trap).into());
    Some(
        Dialog::new(ui(T::TRAP_TITLE), ui_with(T::TRAP_ASK, &[trap]))
            .accept(ui(T::STEP_ONTO), Action::Move(dir))
            .cancel(ui(T::STAY_BACK), ScreenAction::Close),
    )
}

/// The dialog a step in `dir` opens first, if it dives into deep water from anything else (Swim;
/// [`PerceptionView::dives_at`]): always, no setting turns it off. To dive in or stay back (the
/// safe answer, selected first, and Esc's; it takes no time).
fn deep_water_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    view.dives_at(view.viewer().step(dir)).then(|| {
        Dialog::new(ui(T::DEEP_TITLE), ui(T::DEEP_ASK))
            .accept(ui(T::DIVE_IN), Action::Move(dir))
            .cancel(ui(T::STAY_BACK), ScreenAction::Close)
    })
}

/// The dialog a step in `dir` opens first, if it is a journey on the overworld for a player who
/// is Fainting or Starving, onto ground that may be walked, where no one they
/// see stands (moving there would be an attack, or stop): that it may kill them, to go on or
/// stay (the safe answer, selected first, and Esc's; it takes no time). Judged by the state
/// alone, never by what this step would cost, so it tells no number. Long fast is asked too: it
/// spares its fainting, not its starving.
fn hunger_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    if view.level_kind() != LevelKind::Overworld {
        return None;
    }
    let hunger = view.own_hunger()?;
    let text = match hunger {
        Hunger::Fainting => T::FAINTING,
        Hunger::Starving => T::STARVING,
        _ => return None,
    };
    let to = view.viewer().step(dir);
    let walkable = match view.cell(to) {
        CellView::Visible(t) | CellView::Remembered(t) => view.content().terrain(t).walkable,
        CellView::Unknown => true,
    };
    if !walkable || view.actor_at(to).is_some() {
        return None;
    }
    Some(
        Dialog::new(word(hunger.name(), "Bare"), ui(text))
            .accept(ui(T::GO_ON), Action::Move(dir))
            .cancel(ui(T::STAY), ScreenAction::Close),
    )
}

/// The feature a step in `dir` walks into and what it offers, if the player sees or remembers
/// it, it blocks the way (one walks onto an altar, and prays there from the menu), and no one
/// they see stands there (moving there would be an attack, or stop).
fn offered_at(view: &PerceptionView<'_>, dir: Dir) -> Option<(TerrainId, Offer)> {
    let to = view.viewer().step(dir);
    let terrain = match view.cell(to) {
        CellView::Visible(t) | CellView::Remembered(t) => t,
        CellView::Unknown => return None,
    };
    let offer = view.offer_at(to)?;
    let blocks = !view.content().terrain(terrain).walkable;
    (blocks && view.actor_at(to).is_none()).then_some((terrain, offer))
}

/// The screen a step in `dir` opens instead, if any: walking into an anvil opens the profession
/// screen of Temper's skill, Metalcraft, with all its recipes, for one trained in it (the owner);
/// untrained, Temper's own list.
fn step_screen(view: &PerceptionView<'_>, dir: Dir) -> Option<ScreenName> {
    let (_, offer) = offered_at(view, dir)?;
    if offer != Offer::Temper {
        return None;
    }
    let skill = view.content().recipes().of_use(RecipeUse::Temper)?.skill;
    let profession = Ability::Profession(skill);
    let own = view.abilities().iter().any(|own| own.ability == profession);
    Some(match own {
        true => ScreenName::Profession(skill),
        false => ScreenName::Temper,
    })
}

/// The dialog a step in `dir` opens first, if it walks into a feature the player sees or remembers
/// that offers an action (what the abilities menu's Here group reads, so
/// a spent altar blocks as any wall does), where no one they see stands (moving there would be an
/// attack, or stop): "Would you like to drink from the spring?", to use its ability, just as
/// the menu does, or leave it (the safe answer, selected first, and Esc's; it takes no time). An
/// anvil asks nothing: its Temper is a recipe of Metalcraft's ([`step_screen`]).
fn offer_dialog(view: &PerceptionView<'_>, dir: Dir) -> Option<Dialog> {
    let (terrain, offer) = offered_at(view, dir)?;
    let ability = Ability::offered(offer)?;
    let (label, then) = (
        label(view.content().ability_phrase(ability)),
        ScreenAction::UseAbility(ability),
    );
    let id = &view.content().terrain(terrain).id;
    let feature = [("feature", Phrase::id(format!("terrain:{id}")).into())];
    let ask = match offer {
        Offer::Pray => T::OFFER_PRAY,
        Offer::Temper => T::OFFER_TEMPER,
        Offer::Drink => T::OFFER_DRINK,
    };
    Some(
        Dialog::new(ui_with(T::OFFER_TITLE, &feature), ui_with(ask, &feature))
            .accept(label, then)
            .cancel(ui(T::LEAVE_IT), ScreenAction::Close),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::ability;
    use ascmearc_simulation::time::Duration;
    use ascmearc_simulation::{Pos, Rest};

    /// The courtyard with its purse (a) and scroll of light (b) picked up, then `then` (
    /// put on each, no walk), on the cell inside Grimbold's store's open door (to the west).
    fn in_the_store(then: &str) -> ascmearc_simulation::World {
        let content = crate::test_support::CONTENT.clone();
        let mut world = ascmearc_simulation::World::new(content, "courtyard", None).expect("run");
        let actions = format!("goto:42,10 pickup goto:44,8 pickup:b {then} goto:54,14 open:W");
        for action in ascmearc_simulation::action::parse_actions(&actions).expect("actions") {
            world.apply(&action);
        }
        world
    }

    /// [`in_the_store`] with an unpaid dagger (c), the store's at `56,13`.
    fn owing_a_dagger() -> ascmearc_simulation::World {
        in_the_store("goto:56,13 pickup")
    }

    #[test]
    fn leaving_a_shop_owing_nothing_asks_nothing() {
        let world = in_the_store("");
        assert!(leaving_dialog(&world.perception(), Dir::W).is_none());
    }

    /// Pay and leave in one action, or not (the step, which the rules turn back).
    #[test]
    fn leaving_a_shop_owing_what_the_purse_holds_asks_to_pay_and_leave() {
        let world = owing_a_dagger();
        let view = world.perception();
        let owed = view.shop_here().map(|s| s.owed()).expect("owing");
        assert!(owed <= view.own_gold());
        assert_eq!(
            leaving_dialog(&view, Dir::W),
            Some(
                Dialog::new(
                    "Grimbold's General Store",
                    format!("You owe Grimbold {owed} gold.")
                )
                .accept(
                    format!("Pay {owed} gold and leave"),
                    Action::Pay(Some(Dir::W))
                )
                .decline("Don't pay", Action::Move(Dir::W))
            )
        );
    }

    #[test]
    fn a_step_inside_a_shop_owing_asks_nothing() {
        let world = owing_a_dagger();
        assert!(leaving_dialog(&world.perception(), Dir::E).is_none());
    }

    /// Unread, the scroll goes by its label.
    #[test]
    fn selling_asks_with_the_offer() {
        let world = owing_a_dagger();
        let view = world.perception();
        let offer = view.sale(&Positions::of([2])).expect("an offer").offer;
        let scroll = view.lore().describe(&view.inventory()[2]);
        assert!(scroll.starts_with("a scroll labelled "), "{scroll}");
        assert_eq!(
            sale_dialog(&view, &Positions::of([2])),
            Some(
                Dialog::new(
                    "Grimbold's General Store",
                    format!("Grimbold offers {offer} gold for {scroll}.")
                )
                .accept(
                    format!("Sell for {offer} gold"),
                    Action::Sell(Positions::of([2]))
                )
                .cancel("Keep it", ScreenAction::Close)
            )
        );
    }

    #[test]
    fn putting_back_what_is_unpaid_asks_nothing() {
        let world = owing_a_dagger();
        assert!(sale_dialog(&world.perception(), &Positions::of([3])).is_none());
    }

    /// With the short sword too (`58,13`), more than the purse holds: no way to pay, only back.
    #[test]
    fn owing_more_than_the_purse_holds_offers_only_to_go_back() {
        let world = in_the_store("goto:56,13 pickup goto:58,13 pickup");
        let view = world.perception();
        let owed = view.shop_here().map(|s| s.owed()).expect("owing");
        assert!(owed > view.own_gold());
        assert_eq!(
            leaving_dialog(&view, Dir::W),
            Some(
                Dialog::new(
                    "Grimbold's General Store",
                    format!(
                        "You owe Grimbold {owed} gold and have only 60. Put something back, or \
                         bring more gold."
                    )
                )
                .decline("Go back", Action::Move(Dir::W))
            )
        );
    }

    #[test]
    fn stepping_onto_a_known_trap_asks_first() {
        use ascmearc_simulation::World;
        use ascmearc_simulation::action::parse_actions;

        let content = crate::test_support::CONTENT.clone();
        let mut world = World::new(content, "traps", None).expect("the trap hall");
        // Below the arrow trap at the west end of the proving row (put there).
        for action in parse_actions("goto:16,3").unwrap() {
            world.apply(&action);
        }
        assert_eq!(world.player_pos(), Pos::new(16, 3));
        let view = world.perception();
        assert!(trap_dialog(&view, Dir::E).is_none());
        assert_eq!(
            trap_dialog(&view, Dir::N),
            Some(
                Dialog::new("Trap", "Really step onto the arrow trap?")
                    .accept("Step onto it", Action::Move(Dir::N))
                    .cancel("Stay back", ScreenAction::Close)
            )
        );
    }

    /// A run of `scenario` that starts with `nutrition`, or if that is below 0 (no run starts so
    /// hungry), has just begun to starve.
    fn hungry_world(scenario: &str, nutrition: i32) -> ascmearc_simulation::World {
        let mut files = ascmearc_assets::files();
        let hunger = include_str!("../../../../assets/data/hunger.toml")
            .replace("start = 3600", &format!("start = {}", nutrition.max(0)));
        files.insert("data/hunger.toml", &hunger);
        let content =
            std::sync::Arc::new(ascmearc_simulation::content::Content::load(&files).unwrap());
        let mut world = ascmearc_simulation::World::new(content, scenario, None).expect("a run");
        if nutrition < 0 {
            world.apply(&Action::Rest(Rest::For(Duration::minutes(2))));
        }
        world
    }

    #[test]
    fn a_journey_asks_first_while_fainting_or_starving() {
        for (nutrition, title, words) in [
            (100, "Fainting", "this journey may kill you"),
            (-1, "Starving", "may well be your last"),
        ] {
            let world = hungry_world("world", nutrition);
            let dialog = hunger_dialog(&world.perception(), Dir::E).expect("it asks");
            assert_eq!(dialog.title, title);
            assert!(dialog.text.contains(words), "{}", dialog.text);
            // No numbers: the state in words.
            assert!(!dialog.text.chars().any(|c| c.is_ascii_digit()));
            assert_eq!(
                dialog,
                Dialog::new(title, dialog.text.clone())
                    .accept("Go on", Action::Move(Dir::E))
                    .cancel("Stay", ScreenAction::Close),
                "going on is the step; staying is Esc's, selected first, and does nothing"
            );
        }
        // Weak, and anything better, walks on.
        for nutrition in [500, 1000, 3600, 6000] {
            let world = hungry_world("world", nutrition);
            assert!(hunger_dialog(&world.perception(), Dir::E).is_none());
        }
    }

    #[test]
    fn a_step_off_the_overworld_never_asks_about_hunger() {
        for scenario in ["courtyard", "forest", "showcase"] {
            let world = hungry_world(scenario, -1);
            for dir in [Dir::N, Dir::E, Dir::S, Dir::W] {
                let dialog = hunger_dialog(&world.perception(), dir);
                assert!(dialog.is_none(), "{scenario}");
            }
        }
    }

    /// A run of `scenario` after `walk`.
    fn walked_to(scenario: &str, walk: &str) -> ascmearc_simulation::World {
        walked_in(crate::test_support::CONTENT.clone(), scenario, walk)
    }

    /// [`walked_to`] in a run of `content`.
    fn walked_in(
        content: std::sync::Arc<ascmearc_simulation::content::Content>,
        scenario: &str,
        walk: &str,
    ) -> ascmearc_simulation::World {
        let mut world = ascmearc_simulation::World::new(content, scenario, None).expect("a run");
        for action in ascmearc_simulation::action::parse_actions(walk).unwrap() {
            world.apply(&action);
        }
        world
    }

    #[test]
    fn the_rite_asks_in_the_towns_words() {
        assert_eq!(
            asked("Defile".into(), Action::Wait),
            Dialog::new("Defile", "The town will not forgive it.")
                .accept("Go on", Action::Wait)
                .cancel("Leave it", ScreenAction::Close)
        );
    }

    #[test]
    fn walking_into_what_offers_an_action_asks_first() {
        let cases = [(
            "spring",
            "move:N*5",
            "Spring",
            "Would you like to drink from the spring?",
            "Drink",
            Ability::Drink,
        )];
        for (scenario, walk, title, text, label, ability) in cases {
            let world = walked_to(scenario, walk);
            let view = world.perception();
            // It asks by the data, as the Here group lists it.
            assert!(view.abilities().iter().any(|own| own.ability == ability));
            assert_eq!(
                offer_dialog(&view, Dir::N),
                Some(
                    Dialog::new(title, text)
                        .accept(label, ScreenAction::UseAbility(ability))
                        .cancel("Leave it", ScreenAction::Close)
                ),
                "{scenario}"
            );
            // Any other way is plain floor.
            assert!(offer_dialog(&view, Dir::S).is_none(), "{scenario}");
        }
        // An anvil's Temper is a recipe of Metalcraft's, no row of the Here group: walking into
        // the anvil asks nothing, and opens Metalcraft's screen for the trained.
        let world = walked_to("forge", "move:E");
        let view = world.perception();
        let place = ability::Source::Place;
        assert!(
            !view
                .abilities()
                .iter()
                .any(|own| own.ability.source() == place)
        );
        assert_eq!(offer_dialog(&view, Dir::N), None);
        let metal = view.content().skill_id("metalcraft").expect("metalcraft");
        assert_eq!(
            step_screen(&view, Dir::N),
            Some(ScreenName::Profession(metal))
        );
        assert_eq!(step_screen(&view, Dir::S), None, "plain floor");
        // Untrained, Temper's own list: anyone may temper, at a harder check.
        let content = crate::test_support::CONTENT.clone();
        let thief: ascmearc_simulation::character::CharacterSpec = "human,thief".parse().unwrap();
        let mut world =
            ascmearc_simulation::World::with_character(content, "forge", None, Some(&thief))
                .unwrap();
        world.apply(&Action::Move(Dir::E));
        assert_eq!(
            step_screen(&world.perception(), Dir::N),
            Some(ScreenName::Temper)
        );
    }

    /// An altar is stood on: a step onto one asks nothing, and Pray is in the menu beside it and
    /// on it; spent, it offers nothing.
    #[test]
    fn an_altar_never_asks_and_a_spent_one_offers_nothing() {
        // Every prayer strikes a bargain, which spends the altar.
        let altars = include_str!("../../../../assets/data/outcomes/dead_altar.toml");
        let kinds = "boon = 3, nothing = 4, bane = 3, bargain = 2";
        assert!(altars.contains(kinds));
        let mut files = ascmearc_assets::files();
        let certain = altars.replace(kinds, "boon = 0, nothing = 0, bane = 0, bargain = 1");
        files.insert("data/outcomes/dead_altar.toml", &certain);
        let content = ascmearc_simulation::content::Content::load(&files).expect("content");
        let mut world = walked_in(content.into(), "shrine", "move:N open:N move:N*3");
        let altar = Pos::new(13, 3);
        assert_eq!(world.perception().offer_at(altar), Some(Offer::Pray));
        assert!(offer_dialog(&world.perception(), Dir::N).is_none());
        world.apply(&Action::Move(Dir::N));
        assert_eq!(world.perception().viewer(), altar, "it is stood on");
        let pray = |view: &PerceptionView<'_>| {
            (view.abilities().iter())
                .any(|own| own.ability == Ability::Pray && own.unavailable.is_none())
        };
        assert!(pray(&world.perception()));
        world.apply(&Action::Pray);
        let view = world.perception();
        assert!(matches!(
            view.cell(altar),
            CellView::Visible(t) if view.content().terrain(t).name == "spent altar"
        ));
        assert_eq!(view.offer_at(altar), None);
    }

    /// The spring's cell beside the player, in the dark: they neither see nor remember it.
    #[test]
    fn what_the_player_does_not_know_never_asks() {
        let mut files = ascmearc_assets::files();
        files.insert(
            "levels/dark_spring.toml",
            "name = \"Dark\"\nambient = [0, 0, 0, 0]\nmap = '''\n#####\n#@S.#\n#####\n'''\n\
             [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\"S\" = \"spring\"\n\
             \"@\" = { terrain = \"floor\", spawn = \"player\" }\n",
        );
        files.insert(
            "scenarios/dark_spring.toml",
            "name = \"Dark\"\nstart_level = \"dark_spring\"\n",
        );
        let content =
            std::sync::Arc::new(ascmearc_simulation::content::Content::load(&files).unwrap());
        let world = ascmearc_simulation::World::new(content, "dark_spring", None).expect("a run");
        let view = world.perception();
        assert_eq!(view.cell(view.viewer().step(Dir::E)), CellView::Unknown);
        assert!(offer_dialog(&view, Dir::E).is_none());
    }

    #[test]
    fn a_trapped_door_never_asks() {
        use ascmearc_simulation::World;
        use ascmearc_simulation::action::parse_actions;

        let content = crate::test_support::CONTENT.clone();
        // Below the west closet's door, which shows its arrow trap (put there): walking
        // into the door opens it (and sets the trap off) without asking, as `o` does.
        let mut world = World::new(content, "traps", None).expect("the trap hall");
        for action in parse_actions("goto:2,5").unwrap() {
            world.apply(&action);
        }
        let view = world.perception();
        assert!(view.trap(Pos::new(2, 4)).is_some());
        assert!(trap_dialog(&view, Dir::N).is_none());
    }
}
