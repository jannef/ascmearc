//! Shops (`assets/data/shops.toml`): kinds of shop (a general store
//! and specialty shops), what each sells and buys by item class ([`ItemClassId`]), its prices,
//! the shopkeeper every shop has, and how often generated levels get one.
//!
//! Prices are a stack's worth (`Stack::worth`: its object's `value`, made of its parts, with its
//! magic as the player knows it, `data/rules/magic_worth.toml`) times a
//! shop's `markup` (what it asks) or `pays` (what it offers for what it buys), in percent, moved
//! in the player's favour (or against it) by their *favour*: their Presence and their Negotiation
//! skill ([`Shops::price`], [`Shops::offer`]; the favour itself is `world/people/shop.rs`'s). A shop
//! never offers more for something than it asks for it.
//!
//! Where a shop lies on a level is a [`ShopPlan`]: from a level file's `[[shop]]` (a hand-made
//! shop, its goods placed like any objects) or from the generator (`mapgen/shop.rs`). Its
//! keeper is spawned at its post, and armed from its trade (`world/people/keeper.rs`).

use super::Content;
use super::creature::{CreatureDef, CreatureId};
use super::faction::{FactionDef, FactionId};
use super::item_class::ItemClassDef;
use super::item_class::ItemClassId;
use super::level::CreatureSpawn;
use super::object::ObjectDef;
use super::object::{ObjectId, parse_stacks};
use super::table::{Ref, Table, record};
use crate::equipment::{self, Equipment};
use crate::geom::Pos;
use crate::lang::{Arg, Phrase};
use crate::object::Stack;
use serde::{Deserialize, Serialize};
use std::num::{NonZeroU8, NonZeroU16, NonZeroU32};

/// Index of a kind of shop in [`Shops::defs`]; assigned in file order (in the save fingerprint).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShopId(pub u8);

/// The most the player's favour moves a price, in percent either way.
pub const MAX_FAVOUR: i32 = 50;
/// The most favour there can be once talents lift the cap (the
/// merchant's Magnate and Golden tongue), either way.
pub const MOST_FAVOUR: i32 = 90;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ShopFile {
    currency: Ref<ObjectDef>,
    outraged: Ref<FactionDef>,
    #[serde(default)]
    presence: u8,
    #[serde(default)]
    chance: u8,
    #[serde(default)]
    names: Vec<String>,
    bundle: [u32; 2],
    #[serde(default)]
    reach: u8,
    #[serde(default)]
    floor: u8,
    #[serde(default)]
    staples: Vec<Ref<ObjectDef>>,
    outside: Outside,
    full_deal: NonZeroU32,
    places: Places,
    keeper: KeeperSpec,
    #[serde(default)]
    shop: Vec<ShopSpec>,
}

/// What a keeper takes off for goods outside the shop's trade (`world/people/barter.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outside {
    /// Percent off.
    pub less: u8,
    /// Percent off for a player who talked the keeper round.
    pub dealing: u8,
    /// What the Negotiation check that does it must reach.
    pub difficulty: i32,
}

/// Where a shop's goods lie by their worth (`world/people/goods.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Places {
    /// Percent of the goods, the dearest, in the keeper's pack.
    pub keeper: u8,
    /// Percent of the goods, the next dearest, in glass cases.
    pub cases: u8,
    /// A generated shop has a case for each this many cells of floor, at most one a corner.
    pub room: NonZeroU8,
}

/// Where a good lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Keeper,
    Case,
    Floor,
}

impl Places {
    /// Where one of a shop's `goods` belongs that `dearer` of the others come before: the shares to the
    /// nearest whole good, so the smallest shops have none with the keeper.
    pub fn of(self, dearer: usize, goods: usize) -> Shelf {
        let within = |percent: u8| dearer * 100 + 50 < usize::from(percent) * goods;
        if within(self.keeper) {
            Shelf::Keeper
        } else if within(self.keeper.saturating_add(self.cases)) {
            Shelf::Case
        } else {
            Shelf::Floor
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeeperSpec {
    creature: Ref<CreatureDef>,
    pace: u32,
    kit: Vec<KitSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KitSpec {
    from: u8,
    items: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShopSpec {
    id: String,
    name: String,
    title: String,
    stock: Vec<Ref<ItemClassDef>>,
    #[serde(default)]
    always: Vec<Ref<ObjectDef>>,
    #[serde(default)]
    never: Vec<Ref<ObjectDef>>,
    #[serde(default)]
    buys: Vec<Ref<ItemClassDef>>,
    items: [u8; 2],
    markup: u16,
    pays: u8,
    purse: ShopPurse,
    #[serde(default = "super::de::yes")]
    generated: bool,
}

/// How much gold a kind of shop's keeper holds, by the player's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopPurse {
    /// At the player's first level.
    pub first: NonZeroU16,
    /// More for each level after it.
    pub per_level: u16,
}

impl ShopPurse {
    /// What it is filled up to for a player of level `level`.
    pub fn at(self, level: u8) -> u32 {
        u32::from(self.first.get()) + u32::from(self.per_level) * u32::from(level.saturating_sub(1))
    }
}

record!(ShopDef: ShopId = "shop");

/// A kind of shop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopDef {
    pub id: String,
    /// What it is, without an article: "general store".
    pub name: String,
    /// Its sign, a line of data naming its `keeper`: "{keeper:poss} General Store".
    pub title: String,
    /// The item classes of what generated shops of this kind lay out.
    pub stock: Vec<ItemClassId>,
    /// What a generated shop of this kind always lays out, one stack of each (a bundle of a
    /// stackable one) before the rest of its goods: the general store's scrolls of identify.
    pub always: Vec<ObjectId>,
    /// What a generated shop of this kind never lays out, though its class is stocked: the
    /// general store's elixirs.
    pub never: Vec<ObjectId>,
    /// The item classes of what it buys.
    pub buys: Vec<ItemClassId>,
    /// How many stacks of goods a generated shop lays out, least and most.
    pub items: (u8, u8),
    /// What it asks, in percent of the value.
    pub markup: u16,
    /// What it pays for what it buys, in percent of the value.
    pub pays: u8,
    /// What its keeper's purse is filled up to, by the player's level (`restock.rs`).
    pub purse: ShopPurse,
    /// Whether generated levels draw it by default (the shared odds, a branch without `kinds`
    /// of its own); `false` for a town's own kinds, laid out by level files: Cēaptūn's smithy
    /// and town store.
    pub generated: bool,
}

impl ShopDef {
    /// Its sign, kept by `keeper`, by its key (`data_line::shop_sign`): "Grimbold's General
    /// Store".
    pub fn sign(&self, keeper: &str) -> Arg {
        Arg::said(super::data_line::shop_sign(&self.id)).with("keeper", Phrase::literal(keeper))
    }
}

/// What every shopkeeper is: its creature type, and how its level and its arms follow the player's
/// level (`world/people/keeper.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keeper {
    pub creature: CreatureId,
    /// Its level, in percent of the highest the player has reached.
    pub pace: u32,
    kits: Vec<(u8, Vec<Stack>)>,
}

impl Keeper {
    /// The level a shopkeeper rises to for a player who has reached `level` at the highest.
    pub fn level(&self, level: u8) -> u8 {
        u8::try_from(u32::from(level) * self.pace / 100).unwrap_or(u8::MAX)
    }

    /// What it wields and wears, by the player's highest level: the first from 1, each better one
    /// from a higher level.
    pub fn kits(&self) -> &[(u8, Vec<Stack>)] {
        &self.kits
    }

    /// What it wields and wears for a player who has reached `level` at the highest.
    pub fn kit(&self, level: u8) -> &[Stack] {
        let kit = self.kits.iter().rfind(|(from, _)| *from <= level);
        kit.map_or(&[], |(_, items)| items)
    }
}

/// Where a shop lies on a level and who keeps it: a level file's `[[shop]]`, or a generated one.
/// Its keeper is spawned at `post` with the level's other creatures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShopPlan {
    pub kind: ShopId,
    /// The keeper's name.
    pub keeper: String,
    /// The shop floor's corners, inclusive: what lies there as the level is made is for sale.
    pub min: Pos,
    pub max: Pos,
    /// Where the keeper stands, beside the way in.
    pub post: Pos,
}

impl ShopPlan {
    pub fn contains(&self, p: Pos) -> bool {
        (self.min.x..=self.max.x).contains(&p.x) && (self.min.y..=self.max.y).contains(&p.y)
    }

    /// Whether it shares a cell with `other`.
    pub fn overlaps(&self, other: &ShopPlan) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
    }
}

/// The shops of `data/shops.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shops {
    /// What shops are paid in: gold coins.
    pub currency: ObjectId,
    /// The faction a robbed or attacked shopkeeper joins: hostile to the player.
    pub outraged: FactionId,
    /// Percent better (or worse) prices for each point of the Presence modifier.
    pub presence: u8,
    /// Percent of generated rooms-and-corridors levels with a shop.
    pub chance: u8,
    /// Shopkeepers' names for generated shops.
    pub names: Vec<String>,
    /// How many of a stackable object lie in one stack of generated stock, least and most.
    pub bundle: (u32, u32),
    /// How many item levels above a shop's item level a good that is no base item (a potion, a
    /// scroll, a wand) may be: a shop sells a little more than loot of its level finds.
    pub reach: u8,
    /// Percent of the lower of a shop's item level and the highest level of a class it draws:
    /// a good that is no base item, below that share, is no longer drawn, so a shop of
    /// a high item level does not fill up with low goods.
    pub floor: u8,
    /// Goods every shop that stocks them draws whatever its `floor`: healing, cures, identify.
    pub staples: Vec<ObjectId>,
    pub outside: Outside,
    /// The gold's worth at which a deal counts whole (`world/people/barter.rs`).
    pub full_deal: NonZeroU32,
    pub places: Places,
    pub keeper: Keeper,
    defs: Table<ShopDef>,
}

impl Shops {
    /// Every kind of shop, in file order (by [`ShopId`]).
    pub fn defs(&self) -> &[ShopDef] {
        &self.defs
    }

    pub fn get(&self, id: ShopId) -> &ShopDef {
        &self.defs[usize::from(id.0)]
    }

    pub fn id(&self, name: &str) -> Option<ShopId> {
        self.defs.id(name)
    }

    /// Whether generated levels get shops at all.
    pub fn generated(&self) -> bool {
        self.chance > 0 && !self.defs.is_empty() && !self.names.is_empty()
    }

    /// Whether `stack` is traded at all: its kind is worth something, even if this one, as it is
    /// made, rounds to 0 (a piece of wood), or it is by its gem; and it is not the currency.
    pub fn trades(&self, content: &Content, stack: &Stack) -> bool {
        stack.object != self.currency
            && (content.object(stack.object).value > 0 || stack.value(content) > 0)
    }

    /// Whether a shop of kind `kind` stocks `object` when it is generated: it is worth
    /// something as it is made, of a class the shop stocks, and not one it never lays out.
    pub fn stocks(&self, content: &Content, kind: ShopId, object: ObjectId) -> bool {
        let (def, shop) = (content.object(object), self.get(kind));
        shop.stock.contains(&def.class)
            && !shop.never.contains(&object)
            && def.burning.is_none()
            // A grimoire is stocked only as a spell scroll drawn that turns out to be one.
            && def.grimoire.is_none()
            && self.trades(content, &crate::gem::plain(content, object))
    }

    /// What a shop of kind `kind` draws its goods made at item level `level` from
    /// ([`Shops::stocks`]), each weighed by its `sold`, else its loot `frequency` (100 for what is
    /// never loot: a low tier's spell scroll lies there more often), by object id (the string): the
    /// same draw lays out the same goods however the object files are ordered
    /// (docs/dev/content.md).
    ///
    /// A base item (one with a `kind`) comes only once `level` reaches its own `level`, as
    /// loot's. Any other good (a potion, a scroll, a wand) comes once `level`
    /// plus the `reach` reaches its own, and no longer once it is below its class's floor
    /// ([`Shops::class_floor`]); a staple stays.
    pub fn goods(&self, content: &Content, kind: ShopId, level: u8) -> Vec<(ObjectId, u32)> {
        let candidates = self.within_reach(content, kind, level);
        let mut goods: Vec<ObjectId> = (candidates.iter().copied())
            .filter(|&o| {
                let def = content.object(o);
                def.kind.is_some()
                    || self.staples.contains(&o)
                    || def.level >= class_floor(content, &candidates, def.class, level, self.floor)
            })
            .collect();
        goods.sort_by(|a, b| content.object(*a).id.cmp(&content.object(*b).id));
        (goods.into_iter())
            .map(
                |o| match (content.object(o).sold, content.object(o).frequency) {
                    (Some(sold), _) => (o, sold),
                    (None, 0) => (o, 100),
                    (None, f) => (o, f),
                },
            )
            .collect()
    }

    /// The least level of a good of class `class` that is no base item and no staple a shop of
    /// kind `kind` draws at item level `level` ([`Shops::goods`]): `floor` percent of the lower
    /// of `level` and the highest level of the class within its reach.
    pub fn class_floor(
        &self,
        content: &Content,
        kind: ShopId,
        class: ItemClassId,
        level: u8,
    ) -> u8 {
        let candidates = self.within_reach(content, kind, level);
        class_floor(content, &candidates, class, level, self.floor)
    }

    /// What a shop of kind `kind` stocks that is not above item level `level`: a base item at
    /// its own level, anything else up to `reach` above.
    fn within_reach(&self, content: &Content, kind: ShopId, level: u8) -> Vec<ObjectId> {
        let level = level.max(1);
        (0..content.object_defs().len())
            .map(|o| ObjectId(o as u16))
            .filter(|&o| self.stocks(content, kind, o))
            .filter(|&o| {
                let def = content.object(o);
                match def.kind {
                    Some(_) => def.level <= level,
                    None => def.level <= level.saturating_add(self.reach),
                }
            })
            .collect()
    }

    /// One stack of `object` as a shop of kind `kind` lays it out, made at item level `level`:
    /// a spell scroll may be its grimoire, a stackable object comes in a bundle (one with a `sold`
    /// alone), and anything that may be magic draws its magic (and an ornament) as loot of that
    /// level does
    /// ([`crate::magic::loot::make`]). It stays of its base material (spec/06-content.md). A loose
    /// gem is one gem as a purse of that level finds it ([`crate::gem::loose`]).
    pub fn lay_out(
        &self,
        content: &Content,
        rng: &mut crate::rng::Rng,
        object: ObjectId,
        level: u8,
    ) -> Stack {
        use crate::magic::loot::{Finder, Origin, Spec, make};
        if object == content.gems().object
            && let Some(gem) = crate::gem::loose(content, rng, level)
        {
            return gem;
        }
        let object = content.grimoire_or(rng, object);
        let def = content.object(object);
        let count = if def.stackable && def.sold.is_none() {
            let (lo, hi) = self.bundle;
            rng.range(lo as i32, hi as i32) as u32
        } else {
            1
        };
        make(
            content,
            &Spec::new(Origin::Goods, level),
            object,
            count,
            &Finder::NONE,
            rng,
        )
    }

    /// Whether a shop of kind `kind` deals in things like `stack`, and so buys it at its full pay.
    pub fn buys(&self, content: &Content, kind: ShopId, stack: &Stack) -> bool {
        let def = content.object(stack.object);
        self.trades(content, stack)
            && def.burning.is_none()
            && self.get(kind).buys.contains(&def.class)
    }

    /// What a shop of kind `kind` asks for `stack`, in gold, from a buyer with `favour` (percent
    /// in their favour, [`MAX_FAVOUR`] at most either way): its value times the markup, less the
    /// favour, rounded up; at least 1 for each one traded, 0 for anything that is not.
    /// With `offer`, the one place a price is made.
    pub fn price(&self, content: &Content, kind: ShopId, stack: &Stack, favour: i32) -> u32 {
        if !self.trades(content, stack) {
            return 0;
        }
        let base = self.base(content, stack) * u64::from(self.get(kind).markup);
        let percent = u64::from((100 - favour.clamp(-MOST_FAVOUR, MOST_FAVOUR)).unsigned_abs());
        let price = (base * percent)
            .div_ceil(10_000)
            .max(u64::from(stack.count));
        u32::try_from(price).unwrap_or(u32::MAX)
    }

    /// What a shop of kind `kind` offers for `stack`, in gold, to a seller with `favour`: its
    /// value times what the shop pays, plus the favour, rounded down; less for goods outside its
    /// trade ([`Outside`], by whether its keeper is `dealing`); never more than it would ask for
    /// it, and 0 for what is not traded at all, or burns.
    pub fn offer(
        &self,
        content: &Content,
        kind: ShopId,
        stack: &Stack,
        favour: i32,
        dealing: bool,
    ) -> u32 {
        if !self.trades(content, stack) || content.object(stack.object).burning.is_some() {
            return 0;
        }
        let less = match (self.buys(content, kind, stack), dealing) {
            (true, _) => 0,
            (false, true) => self.outside.dealing,
            (false, false) => self.outside.less,
        };
        let base = self.base(content, stack) * u64::from(self.get(kind).pays);
        let percent = u64::from((100 + favour.clamp(-MOST_FAVOUR, MOST_FAVOUR)).unsigned_abs());
        let offer =
            u32::try_from(base * percent * u64::from(100 - less) / 1_000_000).unwrap_or(u32::MAX);
        offer.min(self.price(content, kind, stack, favour))
    }

    /// The worth of `stack`: each one's, by what it is made of and its magic as the player
    /// knows it ([`Stack::worth`]), times how many.
    fn base(&self, content: &Content, stack: &Stack) -> u64 {
        stack.worth(content)
    }

    /// The keeper of a shop of kind `kind`, to spawn at `post` with the level's creatures.
    pub fn keeper_spawn(&self, kind: ShopId, post: Pos) -> CreatureSpawn {
        CreatureSpawn {
            creature: self.keeper.creature,
            faction: None,
            alignment: None,
            pos: post,
            route: Vec::new(),
            npc: None,
            carry: vec![Stack::new(self.currency, self.get(kind).purse.at(1))],
            equipment: Default::default(),
            rolls_gear: false,
            asleep: false,
            status: Vec::new(),
        }
    }
}

/// `floor` percent of the lower of `level` and the highest level among `candidates` of class
/// `class` that are no base item ([`Shops::class_floor`]).
fn class_floor(
    content: &Content,
    candidates: &[ObjectId],
    class: ItemClassId,
    level: u8,
    floor: u8,
) -> u8 {
    let top = (candidates.iter())
        .map(|&o| content.object(o))
        .filter(|d| d.kind.is_none() && d.class == class)
        .map(|d| d.level)
        .max()
        .unwrap_or(0);
    let under = u32::from(top.min(level.max(1)));
    u8::try_from(under * u32::from(floor) / 100).unwrap_or(u8::MAX)
}

impl super::table::Rules for Shops {
    const PATH: &'static str = "data/shops.toml";
    type File = ShopFile;

    fn resolve(parsed: ShopFile, content: &super::Content) -> Result<Self, String> {
        let (currency, outraged) = (parsed.currency.id(), parsed.outraged.id());
        if !content.object(currency).stackable {
            let name = &content.object(currency).id;
            return Err(format!("the currency `{name}` must be stackable"));
        }
        // A bundle is a stack, never empty ([`crate::rng::Rng::range`] gives `least` when the
        // range is empty).
        let [least, most] = parsed.bundle;
        if least == 0 {
            return Err("`bundle` must be [least, most] from 1".into());
        }
        let keeper = keeper(&parsed.keeper, content).map_err(|m| format!("keeper: {m}"))?;
        if parsed.outside.less.max(parsed.outside.dealing) > 99 {
            return Err("`outside` takes off a percent, at most 99".into());
        }
        if parsed.floor > 100 {
            return Err("`floor` is a percent, at most 100".into());
        }
        let staples: Vec<ObjectId> = parsed.staples.iter().map(|o| o.id()).collect();
        let mut defs: Table<ShopDef> = Table::default();
        for spec in parsed.shop {
            let [least, most] = spec.items;
            let classes = |ids: &[Ref<ItemClassDef>]| -> Vec<ItemClassId> {
                ids.iter().map(|c| c.id()).collect()
            };
            let (stock, buys) = (classes(&spec.stock), classes(&spec.buys));
            let objects =
                |ids: &[Ref<ObjectDef>]| -> Vec<ObjectId> { ids.iter().map(|o| o.id()).collect() };
            let (always, never) = (objects(&spec.always), objects(&spec.never));
            let def = ShopDef {
                id: spec.id,
                name: spec.name,
                title: spec.title,
                stock,
                always,
                never,
                buys,
                items: (least, most),
                markup: spec.markup,
                pays: spec.pays,
                purse: spec.purse,
                generated: spec.generated,
            };
            defs.push(Self::PATH, def).map_err(|e| e.message)?;
        }
        let shops = Self {
            currency,
            outraged,
            presence: parsed.presence,
            chance: parsed.chance,
            names: parsed.names,
            bundle: (least, most),
            reach: parsed.reach,
            floor: parsed.floor,
            staples,
            outside: parsed.outside,
            full_deal: parsed.full_deal,
            places: parsed.places,
            keeper,
            defs,
        };
        for (k, def) in shops.defs.iter().enumerate() {
            let kind = ShopId(k as u8);
            let sells = |class: ItemClassId| {
                (content.object_defs().iter().enumerate()).any(|(o, d)| {
                    d.class == class && shops.stocks(content, kind, ObjectId(o as u16))
                })
            };
            if let Some(&class) = def.stock.iter().find(|&&c| !sells(c)) {
                return Err(format!(
                    "shop `{}`: `stock` names `{}`, of which it could lay out nothing",
                    def.id,
                    content.item_class(class).id
                ));
            }
        }
        Ok(shops)
    }
}

/// The shopkeeper template: a creature type (not the player), and its kits, the first from level 1,
/// each of things worn together.
fn keeper(spec: &KeeperSpec, content: &Content) -> Result<Keeper, String> {
    let creature = spec.creature.id();
    if content.creature(creature).id == "player" {
        return Err("unknown creature `player`".into());
    }
    if spec.kit.first().is_none_or(|k| k.from != 1)
        || !spec.kit.is_sorted_by(|a, b| a.from < b.from)
    {
        return Err("`kit`: the first is `from` 1, each next from a higher level".into());
    }
    let mut kits = Vec::new();
    for kit in &spec.kit {
        let items = parse_stacks(&kit.items, content).map_err(|m| format!("kit: {m}"))?;
        let mut worn = Equipment::default();
        for (i, stack) in items.iter().enumerate() {
            let slot = equipment::free_slot(content, &worn, stack.object)
                .ok_or_else(|| format!("kit: no free slot fits `{}`", kit.items[i]))?;
            worn.put(&equipment::slots_taken(content, stack.object, slot), i);
        }
        kits.push((kit.from, items));
    }
    Ok(Keeper {
        creature,
        pace: spec.pace,
        kits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MAX_ITEM_LEVEL;
    use crate::content::table::tests::refused_rules;
    use crate::test_support::builtin as content;

    #[test]
    fn a_shops_sign_names_its_keeper() {
        let c = content();
        let store = (c.shops().defs().iter())
            .find(|d| d.title == "{keeper:poss} General Store")
            .expect("a general store");
        assert_eq!(
            crate::messages::english_arg(&c, &store.sign("Grimbold"), "bare"),
            "Grimbold's General Store"
        );
    }

    #[test]
    fn shops_trade_by_class() {
        let c = content();
        let shops = c.shops();
        let id = |name: &str| c.object_id(name).expect(name);
        let kind = |name: &str| shops.id(name).expect(name);
        assert!(shops.stocks(&c, kind("weaponsmith"), id("dagger")));
        assert!(!shops.stocks(&c, kind("weaponsmith"), id("chain_mail")));
        assert!(shops.buys(&c, kind("armourer"), &Stack::one(id("chain_mail"))));
        assert!(!shops.buys(&c, kind("armourer"), &Stack::one(id("dagger"))));
        // Nobody trades the currency, junk, or what burns.
        for name in ["gold_coin", "rock", "burning_arrow"] {
            for k in 0..shops.defs().len() {
                let kind = ShopId(k as u8);
                assert!(!shops.buys(&c, kind, &Stack::one(id(name))), "{name}");
                assert!(!shops.stocks(&c, kind, id(name)), "{name}");
            }
        }
        // Loose gems are for sale only in a town's own shop, never in a generated one.
        let sell_gems: Vec<&ShopDef> = (shops.defs().iter().enumerate())
            .filter(|&(k, _)| shops.stocks(&c, ShopId(k as u8), id("gem")))
            .map(|(_, def)| def)
            .collect();
        assert!(!sell_gems.is_empty());
        assert!(sell_gems.iter().all(|def| !def.generated));
    }

    /// Whether a shop of kind `shop` draws `good` at item level `level`.
    fn lays_out(shops: &Shops, shop: &str, level: u8, good: ObjectId) -> bool {
        let goods = shops.goods(&content(), shops.id(shop).expect(shop), level);
        goods.iter().any(|&(o, _)| o == good)
    }

    /// A thing with a `sold` is drawn by it, whatever its `frequency`, and lies there alone; no
    /// quest's roll asks for it.
    #[test]
    fn what_is_hardly_ever_sold_is_drawn_by_its_own_weight_and_one_at_a_time() {
        let c = content();
        let shops = c.shops();
        let store = shops.id("general_store").expect("a general store");
        let scarce = c.object_id("scroll_of_heightening").expect("a scroll");
        let sold = c.object(scarce).sold.expect("a weight");
        assert!(sold < c.object(scarce).frequency);
        let level = c.object(scarce).level;
        assert!(shops.goods(&c, store, level).contains(&(scarce, sold)));
        for seed in 0..20 {
            let mut rng = crate::rng::Rng::stream(seed, "test");
            assert_eq!(shops.lay_out(&c, &mut rng, scarce, level).count, 1);
        }
    }

    /// As loot, with no reach above it; and none falls under a floor: a full-plate armourer still
    /// sells leather.
    #[test]
    fn a_base_item_is_stocked_only_from_its_own_item_level() {
        let c = content();
        let shops = c.shops();
        for name in ["plate_armour", "full_plate"] {
            let plate = c.object_id(name).expect(name);
            let own = c.object(plate).level;
            assert!(own > 1, "{name}");
            assert!(!lays_out(shops, "armourer", own - 1, plate), "{name}");
            assert!(lays_out(shops, "armourer", own, plate), "{name}");
        }
        let jerkin = c.object_id("leather_jerkin").expect("leather");
        assert!(lays_out(shops, "armourer", MAX_ITEM_LEVEL, jerkin));
    }

    /// A potion, a scroll, or a wand comes once the item level plus the reach meets its own
    /// level, and goes once it is under its class's floor; a staple stays.
    #[test]
    fn other_goods_follow_the_item_level_within_a_band() {
        let c = content();
        let mut shops = c.shops().clone();
        (shops.reach, shops.floor) = (3, 50);
        shops.staples.clear();
        let alchemist = shops.id("alchemist").expect("an alchemist");
        let potions = c.item_class_id("potions").expect("potions");
        let potions = (0..c.object_defs().len())
            .map(|o| ObjectId(o as u16))
            .filter(|&o| c.object(o).class == potions && shops.stocks(&c, alchemist, o));
        let level = |o: &ObjectId| c.object(*o).level;
        let (low, top) = (
            potions.clone().min_by_key(level).expect("a potion"),
            potions.max_by_key(level).expect("a potion"),
        );
        let (least, most) = (level(&low), level(&top));
        assert!(least < most / 2 && most > 4);
        let has = |shops: &Shops, level, o| lays_out(shops, "alchemist", level, o);
        assert!(!has(&shops, most - 4, top) && has(&shops, most - 3, top));
        assert!(has(&shops, 1, low) && !has(&shops, most, low));
        // The top of a short ladder never goes, and a staple stays.
        assert!(has(&shops, MAX_ITEM_LEVEL, top));
        shops.staples.push(low);
        assert!(has(&shops, MAX_ITEM_LEVEL, low));
    }

    /// Every shop that stocks a class lays out some of it from the level it first can.
    #[test]
    fn a_class_once_laid_out_is_at_every_item_level_above() {
        let c = content();
        let shops = c.shops();
        let mut laid_out = 0;
        for (k, def) in shops.defs().iter().enumerate() {
            let laid: Vec<_> = [1, 5, 10, 20, 30, 40]
                .map(|level| shops.goods(&c, ShopId(k as u8), level))
                .into();
            for &class in &def.stock {
                let mut any = laid.iter().map(|goods| {
                    let mut classes = goods.iter().map(|&(o, _)| c.object(o).class);
                    classes.any(|of| of == class)
                });
                assert!(any.clone().is_sorted(), "{} {class:?}", def.id);
                laid_out += usize::from(any.next_back() == Some(true));
            }
        }
        assert!(laid_out > shops.defs().len(), "{laid_out} classes");
    }

    #[test]
    fn the_floor_follows_the_lower_of_the_item_level_and_the_class_top() {
        let c = content();
        let id = |name: &str| c.object_id(name).expect(name);
        let (potion, ration) = (id("potion_of_full_healing"), id("ration"));
        let top = c.object(potion).level;
        let floor = |goods: &[ObjectId], level: u8| {
            class_floor(&c, goods, c.object(goods[0]).class, level, 50)
        };
        assert_eq!(floor(&[potion], 1), 0);
        assert_eq!(floor(&[potion], top - 2), (top - 2) / 2);
        assert_eq!(floor(&[potion], top), top / 2);
        assert_eq!(floor(&[potion], MAX_ITEM_LEVEL), top / 2);
        assert!(c.object(ration).level <= 1);
        assert_eq!(floor(&[ration], MAX_ITEM_LEVEL), 0);
    }

    #[test]
    fn prices_follow_value_markup_and_favour() {
        let c = content();
        let mut shops = c.shops().clone();
        let store = shops.id("general_store").expect("store");
        let def = shops.defs.iter_mut().find(|d| d.id == "general_store");
        let def = def.expect("store");
        (def.markup, def.pays) = (150, 30);
        let stack = |name: &str, n| Stack::new(c.object_id(name).expect(name), n);
        let daggers = stack("dagger", 100);
        let worth = u32::try_from(daggers.worth(&c)).expect("small");
        assert!(worth >= 100 && worth.is_multiple_of(100));
        let percent = |of: u32| worth / 100 * of;
        let price = |favour| shops.price(&c, store, &daggers, favour);
        let offer = |favour| shops.offer(&c, store, &daggers, favour, false);
        // In the buyer's favour: less to pay, more offered; against them, the other way.
        assert_eq!([0, 10, -10].map(price), [150, 135, 165].map(percent));
        assert_eq!([0, 10, -10].map(offer), [30, 33, 27].map(percent));
        // The favour is at most MOST_FAVOUR either way (`world::favour` caps it at MAX_FAVOUR).
        assert_eq!(price(MOST_FAVOUR + 10), price(MOST_FAVOUR));
        // A stack is priced whole, then rounded: up what is asked, down what is offered.
        let arrows = |n| stack("arrow", n);
        assert_eq!(arrows(1).worth(&c), 1);
        let asked = [1, 3, 12].map(|n| shops.price(&c, store, &arrows(n), 0));
        assert_eq!(asked, [2, 5, 18]);
        let offered = [1, 3, 12].map(|n| shops.offer(&c, store, &arrows(n), 0, false));
        assert_eq!(offered, [0, 0, 3]);
        // Each one traded costs at least 1, alone or in a stack, and one worth 0 as it is made
        // sells for nothing; junk is not for sale.
        let made =
            |of: &str, n| crate::piece::make(&c, c.material_id(of).expect(of), n).expect("pieces");
        assert_eq!(
            (made("wood", 8).worth(&c), made("steel", 1).worth(&c)),
            (0, 1)
        );
        for (goods, favour, asked, offered) in [
            (arrows(1), MOST_FAVOUR, 1, 0),
            (arrows(12), MOST_FAVOUR, 12, 6),
            (made("wood", 1), 0, 1, 0),
            (made("wood", 8), 0, 8, 0),
            (made("wood", 8), -MOST_FAVOUR, 8, 0),
            (stack("rock", 8), 0, 0, 0),
        ] {
            let prices = (
                shops.price(&c, store, &goods, favour),
                shops.offer(&c, store, &goods, favour, false),
            );
            assert_eq!(prices, (asked, offered), "{goods:?} at {favour}");
        }
    }

    #[test]
    fn a_shop_never_offers_more_than_it_asks() {
        let c = content();
        let shops = c.shops();
        for k in 0..shops.defs().len() {
            let kind = ShopId(k as u8);
            for o in 0..c.object_defs().len() {
                let stack = Stack::new(ObjectId(o as u16), 7);
                for favour in [-MAX_FAVOUR, -10, 0, 25, MAX_FAVOUR] {
                    let (ask, offer) = (
                        shops.price(&c, kind, &stack, favour),
                        shops.offer(&c, kind, &stack, favour, false),
                    );
                    assert!(offer <= ask, "{kind:?} {o} {favour}: {offer} > {ask}");
                }
            }
        }
    }

    #[test]
    fn bad_shops_are_refused() {
        refused_rules::<Shops>(&[
            (
                "currency = \"gold_coin\"",
                "currency = \"dagger\"",
                "stackable",
            ),
            (
                "currency = \"gold_coin\"",
                "currency = \"mithril\"",
                "unknown object `mithril`",
            ),
            (
                "outraged = \"outraged\"",
                "outraged = \"nobody\"",
                "unknown faction",
            ),
            ("bundle = [6, 15]", "bundle = [0, 15]", "`bundle`"),
            ("floor = 50", "floor = 150", "`floor`"),
            (
                "purse = { first = 500, ",
                "purse = { first = 0, ",
                "nonzero",
            ),
            (
                "purse = { first = 500, per_level = 200 }",
                "purse = { first = 500, per_level = 70000 }",
                "invalid value",
            ),
            (
                "\"potion_of_healing\", \"scroll_of_identify\",",
                "\"potion_of_healing\", \"nothing\",",
                "unknown object `nothing`",
            ),
            (
                "creature = \"shopkeeper\"",
                "creature = \"player\"",
                "unknown creature",
            ),
            (
                "\"chain_mail\", \"iron_helm\"",
                "\"chain_mail\", \"chain_mail\"",
                "no free slot fits `chain_mail`",
            ),
            ("from = 1\n", "from = 2\n", "the first is `from` 1"),
            (
                "stock = [\"melee_weapons\", \"missiles\"]",
                "stock = [\"swords\"]",
                "unknown item class `swords`",
            ),
            (
                "stock = [\"gems\", \"rings\", \"amulets\"]",
                "stock = [\"gems\", \"coins\"]",
                "shop `gem_dealer`: `stock` names `coins`, of which it could lay out nothing",
            ),
            (
                "id = \"fletcher\"",
                "id = \"armourer\"",
                "duplicate shop id `armourer`",
            ),
        ]);
    }
}
