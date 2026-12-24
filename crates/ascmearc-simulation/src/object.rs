//! Objects in the world: stacks lying in piles on cells and carried in
//! inventories, and what things weigh.
//!
//! A **pile** is the ordered list of stacks on a cell, the top first: the top is what the map
//! shows, and dropped objects go on top. An **inventory** is an ordered list of stacks, as many
//! as the actor can carry (weight is the only limit); new stacks go last, and the rules name
//! them by position (screens letter them per page). A stackable
//! object (coins, arrows) joins a stack of the same object wherever it goes; any other object is
//! a stack of one.
//!
//! Weights are integer grams. An actor weighs its creature's base weight plus everything it
//! carries ([`Weight`]).
//!
//! A magic or rare item ([`crate::magic`]) is a stack that carries what it
//! rolled ([`Magic`]); it joins only a stack with the very same magic (arrows shot from a magic
//! stack and picked up again). What the player is shown of it goes through
//! [`Stack::describe`] and [`Stack::known_magic`], which keep an unidentified item's affixes
//! hidden.
//!
//! An item made of other parts than its base item (a loose gem, an item set
//! with a gem; "Materials": an item of another material, a bronze long sword) carries them
//! ([`crate::item_parts`]); its name, value, weight, colour, and what it does in a fight follow
//! from them ([`crate::variant`]), and it joins only a stack made the same way. Materials are not
//! hidden: the player sees them at once.
//!
//! Food remembers when it was made ([`Stack::died`]; a corpse, a stack of one,
//! when its creature died): it rots from then on, and is gone in the end ([`crate::rot`]). Food
//! joins a stack of the same food whatever its age, and the stack keeps the oldest.

use crate::color::Rgb;
use crate::combat::Attack;
use crate::content::{
    Content, Cutting, DamageTypeId, MaterialId, ObjectId, Part, Power, Rarity, UniqueDef,
};
use crate::item_parts::{self, ItemPart};
use crate::lang::{Modifier, Note, Phrase, Word};
use crate::magic::scars::{Scar, Scars};
use crate::magic::{Effect, Magic, Mods, Worked, name};
use crate::rng::Rng;
use crate::scroll_label::Lore;
use crate::time::GameTime;
use crate::variant;
use crate::world::ActorKey;

pub use crate::piece::break_up;
use serde::{Deserialize, Serialize};

mod rare;
use std::borrow::Cow;

/// Some number of one object, and what it rolled if it is magic.
///
/// Its object and count inline, everything else in its rare block (`object/rare.rs`): what a
/// magic or rare item rolled (ground truth: the rules read it, presentation only through
/// [`Stack::known_magic`]); what it is made of where it differs from its base item
/// ([`crate::item_parts`]); a food's age, when it was made (a corpse: when its creature died),
/// the moment it rots from ([`Stack::died`]; `None` for everything else, and for food in content
/// that has not come into the world yet, [`crate::rot::made_at`]); a wand's charges used and what
/// the player knows of them (`None` for a wand as it is made: full, its charges unknown;
/// presentation reads them only through [`Stack::known_charges`]); a wand's rung on its spell's
/// damage ladder (the spell scaling design §7.4, [`Stack::draw_wand_rung`]); a carried light's
/// mode, kept with the item wherever it goes (`WorldState::carried_light`); what an anvil's work
/// has done to it (Temper; [`Worked`]), or the make of a stack of ammunition (a worked item is
/// like no other and never stacks, but for ammunition of one make); and the scars a unique with
/// the Scars power took from its wearers' critical hits ([`crate::magic::scars`]).
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stack {
    pub object: ObjectId,
    /// At least 1; always 1 for objects that do not stack.
    pub count: u32,
    /// The fields most stacks leave empty (`object/rare.rs`); `None` while every one is.
    #[serde(deserialize_with = "rare::read")]
    rare: Option<Box<rare::Rare>>,
}

/// Whom a stack was stolen from ([`Stack::stolen`]): a shopkeeper, who knows it again.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stolen {
    pub keeper: ActorKey,
    /// The keeper's name.
    pub name: String,
}

/// The mode of a carried light ([`Stack`]'s `light`): what `u`, the
/// use-tool command (`World::use_tool`), turns a lantern ready in the Tool slot through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightMode {
    #[default]
    Unlit,
    Lit,
    /// Lit, with its hood lowered: its light's `hooded` preset, dim and hollow (it lights the
    /// cells around its carrier, not their own).
    Hooded,
}

impl LightMode {
    fn is_unlit(&self) -> bool {
        *self == LightMode::Unlit
    }

    /// As an item's name says it, "lantern (lit)": nothing while unlit.
    pub const fn word(self) -> Option<&'static str> {
        match self {
            LightMode::Unlit => None,
            LightMode::Lit => Some("lit"),
            LightMode::Hooded => Some("hooded"),
        }
    }
}

/// A wand's state ([`Stack`]'s `charges`): how many charges it has used, whether the player
/// knows how many it has left, and how long they have carried it not knowing (Connoisseur).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
struct Charges {
    used: u8,
    known: bool,
    carried: u32,
}

impl Stack {
    /// `count` of a normal `object`; food made by it does not know its age yet.
    pub fn new(object: ObjectId, count: u32) -> Self {
        Self {
            object,
            count,
            rare: None,
        }
    }

    pub fn one(object: ObjectId) -> Self {
        Self::new(object, 1)
    }

    /// A corpse, `object`, of a creature that died at `died`.
    pub fn corpse(object: ObjectId, died: GameTime) -> Self {
        let mut corpse = Self::new(object, 1);
        corpse.set_died(Some(died));
        corpse
    }

    /// Food: when it was made (a corpse: when its creature died), the moment it rots from (rules
    /// and dev tools only: food does not show its age). `None` for everything else, and for food
    /// in content that has not come into the world yet ([`crate::rot::made_at`]).
    pub(crate) fn died(&self) -> Option<GameTime> {
        self.rare().died
    }

    /// Sets when it was made ([`Stack::died`]).
    pub(crate) fn set_died(&mut self, died: Option<GameTime>) {
        if self.died() != died {
            self.rare_mut().died = died;
        }
    }

    /// Whether it is a shop's, put out for sale (`world/people/shop.rs`): never one's own thing
    /// lying in a shop.
    pub fn is_for_sale(&self) -> bool {
        self.rare().for_sale
    }

    /// Makes it a shop's goods, or no longer.
    pub(crate) fn set_for_sale(&mut self, for_sale: bool) {
        self.rare_mut().for_sale = for_sale;
    }

    /// The shopkeeper it was stolen from, if it was (`world/people/shoplift.rs`).
    pub fn stolen(&self) -> Option<&Stolen> {
        self.rare().stolen.as_deref()
    }

    /// Marks it stolen, or no longer.
    pub(crate) fn set_stolen(&mut self, stolen: Option<Stolen>) {
        if self.stolen() != stolen.as_ref() {
            self.rare_mut().stolen = stolen.map(Box::new);
        }
    }

    /// Moves its moments on by `by`, as its chunk of a world thaws (`world/turn/freeze.rs`): when
    /// it died, so it rots from where it froze. One destructure names every field, so a field
    /// added here does not compile until it is shifted or named as untimed.
    pub(crate) fn shift(&mut self, by: crate::time::Duration) {
        let Some(rare) = self.rare.as_deref_mut() else {
            return;
        };
        let rare::Rare {
            magic: _,
            parts: _,
            died,
            charges: _,
            wand_rung: _,
            light: _,
            worked: _,
            scars: _,
            for_sale: _,
            stolen: _,
        } = rare;
        if let Some(died) = died {
            *died += by;
        }
    }

    /// `count` of `object` that rolled `magic`.
    pub(crate) fn with_magic(object: ObjectId, count: u32, magic: Magic) -> Self {
        let mut stack = Self::new(object, count);
        stack.rare_mut().magic = Some(Box::new(magic));
        stack
    }

    /// This stack made of `parts` where it differs from its base item ([`crate::item_parts`]).
    pub fn with_parts(mut self, parts: Vec<ItemPart>) -> Self {
        self.rare_mut().parts = Some(parts.into_boxed_slice());
        self
    }

    /// One of this stack: the same object, magic, and parts.
    pub(crate) fn single(&self) -> Self {
        Self {
            count: 1,
            ..self.clone()
        }
    }

    /// It as the player knows it: without its magic while that is unidentified (what the
    /// character screen's attacks are figured for, `world/combat/attacks.rs`).
    pub(crate) fn as_known(&self) -> Self {
        let mut known = self.clone();
        if !known.is_identified() {
            known.rare_mut().magic = None;
        }
        known
    }

    /// What it rolled, identified or not: ground truth, for the rules and dev tools.
    pub(crate) fn magic(&self) -> Option<&Magic> {
        self.rare().magic.as_deref()
    }

    /// Its magic made `magic`, or none (an enchanting recipe, `world/crafting/enchant.rs`).
    pub(crate) fn set_magic(&mut self, magic: Option<Magic>) {
        if magic.is_some() || self.magic().is_some() {
            self.rare_mut().magic = magic.map(Box::new);
        }
    }

    /// What it rolled, to change (the trim, [`crate::magic::capacity::trim`]).
    pub(crate) fn magic_mut(&mut self) -> Option<&mut Magic> {
        self.rare.as_deref_mut()?.magic.as_deref_mut()
    }

    /// What an anvil's work has done to it, if any: ground truth, for the rules and dev tools.
    pub(crate) fn worked(&self) -> Option<&Worked> {
        self.rare().worked.as_deref()
    }

    /// Sets what an anvil's work has done to it (`world/crafting/temper.rs`).
    pub(crate) fn set_worked(&mut self, worked: Worked) {
        self.rare_mut().worked = Some(Box::new(worked));
    }

    /// The scars it bears (the Scars power, [`crate::magic::scars`]), if any.
    pub fn scars(&self) -> Option<&Scars> {
        self.rare().scars.as_deref()
    }

    /// It takes one more scar of `scar` (`world/combat/struck.rs`).
    pub(crate) fn add_scar(&mut self, scar: Scar) {
        self.rare_mut()
            .scars
            .get_or_insert_with(Box::default)
            .add(scar);
    }

    /// What its anvil work calls it, ahead of the rest of its name, whatever is identified:
    /// "Fine", "damaged".
    fn worked_word(&self) -> Option<&'static str> {
        self.worked().and_then(Worked::word)
    }

    /// What it does when it attacks, if it can: its object's attack, its dice as its material
    /// ([`variant::dice`]) and an anvil's work left them (the one place they are read; to hit and
    /// plus damage are [`Mods::local`]'s).
    pub fn attack(&self, content: &Content) -> Option<Attack> {
        let def = content.object(self.object);
        let mut attack = def.attack?;
        if self.rare().parts.is_some() {
            let more = variant::dice(def, &self.parts(content), content);
            attack.damage = attack.damage.more(more);
        }
        if let Some(worked) = self.worked() {
            attack.damage = attack.damage.grow(worked.sides());
        }
        Some(attack)
    }

    /// Normal, magic, rare, or unique: this the player sees at once.
    pub fn rarity(&self) -> Rarity {
        self.magic().map_or(Rarity::Normal, |m| m.rarity)
    }

    /// Whether it is a unique item: never harmed, never crafted, never spent.
    pub fn is_unique(&self) -> bool {
        self.rarity() == Rarity::Unique
    }

    /// The unique item it is, if it is one.
    pub fn unique<'c>(&self, content: &'c Content) -> Option<&'c UniqueDef> {
        content.unique(self.magic()?.unique.as_deref()?)
    }

    /// The power of the unique item it is, if it is one with a power.
    pub fn power<'c>(&self, content: &'c Content) -> Option<&'c Power> {
        self.unique(content)?.power.as_ref()
    }

    /// Whether the player knows what it does: a normal item always, a magic or rare one once
    /// identified.
    pub fn is_identified(&self) -> bool {
        self.magic().is_none_or(|m| m.identified)
    }

    /// Whether it is cursed, whatever the player knows: for the rules.
    pub(crate) fn is_cursed(&self, content: &Content) -> bool {
        self.magic().is_some_and(|m| m.cursed(content))
    }

    /// Whether the player knows it is cursed: identified, or its curse shown by wearing or
    /// throwing it ([`Magic::curse_known`]). What presentation may know of a curse.
    pub fn known_cursed(&self, content: &Content) -> bool {
        self.magic()
            .is_some_and(|m| (m.identified || m.curse_known) && m.cursed(content))
    }

    /// Makes its curse known to the player, if it has one: put on or thrown. Whether it
    /// is cursed.
    pub(crate) fn show_curse(&mut self, content: &Content) -> bool {
        let cursed = self.is_cursed(content);
        if let Some(magic) = self.magic_mut()
            && cursed
        {
            magic.curse_known = true;
        }
        cursed
    }

    /// What it rolled, if the player has identified it: all presentation may know of its magic.
    pub fn known_magic(&self) -> Option<&Magic> {
        self.magic().filter(|m| m.identified)
    }

    /// Counts `seconds` more of it carried by someone who learns magic items by carrying them
    /// (Connoisseur), if it is magic and unidentified, or a wand
    /// whose charges they do not know; returns whether it has now been carried `needed` seconds.
    pub(crate) fn carry_for(&mut self, content: &Content, seconds: u64, needed: u64) -> bool {
        let wand = content.object(self.object).wand.is_some();
        let add = |carried: &mut u32| {
            let total = u64::from(*carried).saturating_add(seconds).min(needed);
            *carried = u32::try_from(total).unwrap_or(u32::MAX);
            total >= needed
        };
        match self.magic_mut() {
            Some(m) if !m.identified => add(&mut m.carried),
            _ if wand => {
                let mut rare = self.rare_mut();
                let charges = rare.charges.get_or_insert_with(Charges::default);
                if charges.known {
                    return false;
                }
                add(&mut charges.carried)
            }
            _ => false,
        }
    }

    /// The charges it has left, if it is a wand: ground truth, for the rules and dev tools.
    pub(crate) fn charges_left(&self, content: &Content) -> Option<u8> {
        let wand = content.object(self.object).wand?;
        let used = self.rare().charges.map_or(0, |c| c.used);
        Some(wand.charges.saturating_sub(used))
    }

    /// Whether the player knows how many charges it has left (a wand identified); true for
    /// anything that is no wand.
    pub fn charges_known(&self, content: &Content) -> bool {
        content.object(self.object).wand.is_none() || self.rare().charges.is_some_and(|c| c.known)
    }

    /// The charges it has left, if it is a wand whose charges the player knows: all
    /// presentation may know of them.
    pub fn known_charges(&self, content: &Content) -> Option<u8> {
        (self.rare().charges.is_some_and(|c| c.known))
            .then(|| self.charges_left(content))
            .flatten()
    }

    /// Draws its rung if it is a wand without one (as it is made: loot, a shop's stock, a level's
    /// pile, a kit, each from the stream it already draws from): evenly in its kind's `rungs`,
    /// one draw of `rng` (none when the range is one rung). Anything else draws nothing.
    pub(crate) fn draw_wand_rung(&mut self, content: &Content, rng: &mut Rng) {
        if self.rare().wand_rung.is_some() {
            return;
        }
        if let Some(wand) = content.object(self.object).wand {
            let (lo, hi) = (i32::from(wand.min_rung), i32::from(wand.max_rung));
            self.rare_mut().wand_rung =
                Some(u8::try_from(rng.range(lo, hi)).unwrap_or(wand.min_rung));
        }
    }

    /// The rung it casts at on its spell's damage ladder, if it is a wand (0 for one made
    /// before rungs were drawn): ground truth, for the rules and dev tools.
    pub(crate) fn wand_rung(&self, content: &Content) -> Option<u8> {
        content.object(self.object).wand?;
        Some(self.rare().wand_rung.unwrap_or(0))
    }

    /// Its rung, if it is a wand whose type the player knows (the rung comes with the type):
    /// all presentation may know of it.
    pub fn known_wand_rung(&self, lore: Lore<'_>) -> Option<u8> {
        (lore.is_identified(self.object))
            .then(|| self.wand_rung(lore.content))
            .flatten()
    }

    /// Uses up one of its charges (a wand with one left).
    pub(crate) fn use_charge(&mut self) {
        let mut rare = self.rare_mut();
        let charges = rare.charges.get_or_insert_with(Charges::default);
        charges.used = charges.used.saturating_add(1);
    }

    /// Lets the player know its charges, if it is a wand; returns whether there was anything to
    /// learn.
    pub(crate) fn identify_charges(&mut self, content: &Content) -> bool {
        if self.charges_known(content) {
            return false;
        }
        self.rare_mut()
            .charges
            .get_or_insert_with(Charges::default)
            .known = true;
        true
    }

    /// Identifies it; returns whether there was anything to learn.
    pub(crate) fn identify(&mut self) -> bool {
        match self.magic_mut() {
            Some(m) if !m.identified => {
                m.identified = true;
                true
            }
            _ => false,
        }
    }

    /// Forgets what it is (a prayer's Muddled): an identified magic
    /// item is unidentified again, and what carrying it taught is lost. Whether it was known.
    pub(crate) fn forget(&mut self) -> bool {
        match self.magic_mut() {
            Some(m) if m.identified => {
                m.identified = false;
                m.carried = 0;
                true
            }
            _ => false,
        }
    }

    /// Grams: its object's weight (a loose gem: its size's; made of other materials, scaled by
    /// them, [`variant::weight`]; a piece times its unit, [`crate::piece::unit`]), less what a
    /// weight affix takes off, times the count.
    pub fn weight(&self, content: &Content) -> u64 {
        let def = content.object(self.object);
        let each = match self.gem(content) {
            Some((_, cutting)) => u64::from(content.gems().size(cutting.size).weight),
            _ if self.rare().parts.is_some() => {
                u64::from(variant::weight(def, &self.parts(content), content))
            }
            _ => u64::from(def.weight),
        } * u64::from(crate::piece::unit(content, def, self));
        let lighter = match self.magic() {
            Some(_) => Mods::local(self, content).get(Effect::Weight),
            None => 0,
        };
        crate::magic::mods::less(each, lighter).max(1) * u64::from(self.count)
    }

    /// Its Protection while worn: its object's (scaled by another material,
    /// [`Stack::base_protection`]), plus what a Protection affix adds (the one reader of that
    /// effect; rules only, as the player knows it only once identified).
    pub(crate) fn protection(&self, content: &Content) -> i32 {
        let more = match self.magic().is_some() || self.worked().is_some() {
            true => Mods::local(self, content).get(Effect::Protection),
            false => 0,
        };
        self.base_protection(content) + more
    }

    /// Its own Protection, without magic: its object's, scaled by its main part's material if
    /// that is another than its base item's ([`variant::protection`]). Materials are not
    /// hidden: the item description shows it.
    pub fn base_protection(&self, content: &Content) -> i32 {
        let def = content.object(self.object);
        match self.rare().parts {
            Some(_) => variant::protection(def, &self.parts(content), content),
            None => def.protection,
        }
    }

    /// What an attack with it costs: its object's `attack_cost`, moved by another material's
    /// weight ([`variant::attack_cost`]); `None` for what has no cost of its own.
    pub fn attack_cost(&self, content: &Content) -> Option<u32> {
        let def = content.object(self.object);
        match self.rare().parts {
            Some(_) => variant::attack_cost(def, &self.parts(content), content),
            None => def.attack_cost,
        }
    }

    /// How much it slows every blow and throw beside it, in percent, a shield
    /// ([`crate::content::Shields::slow`]): its bulk and its weight as made (its materials',
    /// without what an affix takes off); `None` for what is no shield.
    pub fn shield_slow(&self, content: &Content) -> Option<u32> {
        let def = content.object(self.object);
        if def.kind != Some(crate::content::ItemKind::Shield) {
            return None;
        }
        let grams = match self.rare().parts {
            Some(_) => variant::weight(def, &self.parts(content), content),
            None => def.weight,
        };
        Some(
            content
                .action_costs()
                .shields()
                .slow(def.bulk, u64::from(grams)),
        )
    }

    /// How its Protection stands against each physical kind, more or less than its total
    /// (its object's `protects`).
    pub(crate) fn protects<'c>(&self, content: &'c Content) -> &'c [(DamageTypeId, i32)] {
        &content.object(self.object).protects
    }

    /// What it resists while worn or held, in percent per damage type: its object's `resist`
    /// (what its affixes add is global: [`Mods::worn`]).
    pub(crate) fn resists<'c>(&self, content: &'c Content) -> &'c [(DamageTypeId, i32)] {
        &content.object(self.object).resist
    }

    /// What it is made of where it differs from its base item, as saved: its own parts
    /// ([`crate::item_parts`]), if any. Materials are not hidden.
    pub fn own_parts(&self) -> Option<&[ItemPart]> {
        self.rare().parts.as_deref()
    }

    /// What it is made of, part by part, the main part first:
    /// its base item's parts with its own in their place ([`item_parts::resolve`]). Materials are
    /// not hidden: the player sees them, identified or not.
    pub fn parts<'a>(&self, content: &'a Content) -> Cow<'a, [Part]> {
        let base = &content.object(self.object).parts;
        match &self.rare().parts {
            Some(own) => Cow::Owned(item_parts::resolve(base, own, content)),
            None => Cow::Borrowed(base),
        }
    }

    /// The gem it is, if it is a loose gem (the gems' object): its material and
    /// its size and cut.
    pub fn gem(&self, content: &Content) -> Option<(MaterialId, Cutting)> {
        if self.object != content.gems().object {
            return None;
        }
        let main = *self.parts(content).first()?;
        Some((main.material, main.gem?))
    }

    /// What it is worth, in gold coins: each one's value, made of its [`Stack::parts`]
    /// ([`crate::content::ObjectDef::value_with`]: a gem by its size and cut; a piece times its
    /// unit, [`crate::piece::unit`]), times the count.
    /// Magic does not change it (a shop's price does: [`Stack::worth`]); an anvil's work and a
    /// maker's mark do ([`Worked::value`]).
    pub fn value(&self, content: &Content) -> u64 {
        let each = self.each_of_parts(content);
        let mark = content.talents().mark_percent();
        let each = self.worked().map_or(each, |w| w.value(each, mark));
        each * u64::from(self.count)
    }

    /// What it is worth to a shop or a patron, in gold coins: each one's
    /// value as made ([`Stack::value`]: its parts, an anvil's grade), its magic as the player
    /// knows it added ([`crate::content::MagicWorth`]: the rarity always, the affixes once
    /// identified), then a maker's mark's percent on top of it all, times the count. A plain item
    /// is worth its value.
    pub fn worth(&self, content: &Content) -> u64 {
        let Some(magic) = self.magic() else {
            return self.value(content);
        };
        let rules = content.magic_worth();
        let made = self.each_of_parts(content);
        let made = self.worked().map_or(made, |w| w.made(made));
        let each = rules.add(content, made, magic);
        let mark = content.talents().mark_percent();
        let each = self.worked().map_or(each, |w| w.with_mark(each, mark));
        each * u64::from(self.count)
    }

    /// One's value by what it is made of alone: its parts, a piece times its unit.
    fn each_of_parts(&self, content: &Content) -> u64 {
        let def = content.object(self.object);
        u64::from(def.value_with(&self.parts(content), content))
            * u64::from(crate::piece::unit(content, def, self))
    }

    /// What it is called as it is made, singular and plural, without an article, a count, or
    /// magic: [`Stack::made_phrase`] in English.
    pub fn names(&self, content: &Content) -> (String, String) {
        let made = self.made_phrase(content);
        (
            content.english_of(&made, "bare"),
            content.english_of(&made.count(2), "bare"),
        )
    }

    /// What one of it is called as it is made, as a phrase: its object's name ("long sword",
    /// "gold and ruby amulet"), named from what its file writes with its own parts if it has any
    /// (its main material, and its gems and precious metals: "emerald-pommelled long sword",
    /// "bronze long sword"; [`crate::content::part::names`]), a loose gem's ("large fine emerald",
    /// [`crate::gem::name_phrase`]), or a piece's or scrap's by its material ("piece of tin",
    /// [`crate::piece::name_phrase`]; "tin scrap", [`crate::scrap::name_phrase`]).
    pub fn made_phrase(&self, content: &Content) -> Phrase {
        let def = content.object(self.object);
        if def.id == crate::piece::ID {
            return crate::piece::name_phrase(content, def, self.parts(content)[0].material);
        }
        if crate::scrap::is(def) {
            return crate::scrap::name_phrase(content, def, self.parts(content)[0].material);
        }
        let object = Phrase::id(format!("object:{}", def.id));
        let material = |m: MaterialId| Word::id(format!("material:{}", content.material(m).id));
        if self.rare().parts.is_none() {
            // The ore is one object for every metal: its own (iron) is said too, as another's is,
            // where a language's word for it names no metal ("malmikimpale").
            if content.mining().ore == self.object {
                return object.with(Modifier::Made(material(def.material())));
            }
            return object;
        }
        if let Some((gem, cutting)) = self.gem(content) {
            return crate::gem::name_phrase(content, gem, cutting);
        }
        let parts = self.parts(content);
        let Some(main) = parts.first() else {
            return object;
        };
        let mut phrase = object.with(Modifier::Made(material(main.material)));
        for p in parts
            .iter()
            .filter(|p| content.material(p.material).precious)
        {
            let kinds = content.part_defs();
            let part = p.part.map(|k| &kinds[usize::from(k.0)]);
            phrase = phrase.with(match part.filter(|k| k.adjective.is_some()) {
                Some(kind) => Modifier::Part {
                    material: material(p.material),
                    part: Word::id(format!("part:{}", kind.id)),
                },
                None => Modifier::Material(material(p.material)),
            });
        }
        phrase
    }

    /// The colour its glyph is drawn in: its object's, a loose gem's own (duller uncut), its
    /// gem's on an item that takes its gem's colour (a ring set with one), or
    /// else its main part's material's where that is not its base item's (a bronze long sword,
    /// [`variant::color`]).
    pub fn fg(&self, content: &Content) -> Rgb {
        let def = content.object(self.object);
        if self.rare().parts.is_none() {
            return def.fg;
        }
        let gem_color = || {
            if let Some((gem, cutting)) = self.gem(content) {
                return crate::gem::color(content, gem, cutting);
            }
            if !content.gems().ornament(def.class)?.colour {
                return None;
            }
            let set = (self.parts(content).iter())
                .find(|p| p.gem.is_some())
                .copied()?;
            crate::gem::color(content, set.material, set.gem?)
        };
        gem_color()
            .or_else(|| variant::color(def, &self.parts(content), content))
            .unwrap_or(def.fg)
    }

    /// As the player knows it: "a dagger", "12 arrows", "a Sharp long sword of the Bear", "Grim
    /// Bite, a long sword", unidentified "a long sword (magic)": [`Stack::phrase`] counted.
    pub fn describe(&self, content: &Content) -> String {
        content.english_of(&self.phrase(content), "counted")
    }

    /// As the player knows it, as a phrase (`magic/name.rs`): its name as made, its magic as far
    /// as it is identified, a curse they know of, and a light's mode ("(lit)").
    pub fn phrase(&self, content: &Content) -> Phrase {
        let known = (self.is_identified(), self.known_cursed(content));
        self.phrase_as(content, known)
    }

    /// [`Stack::phrase`] with its magic `known` or not and `cursed` or not.
    fn phrase_as(&self, content: &Content, (known, cursed): (bool, bool)) -> Phrase {
        let made = self.made_phrase(content);
        let (word, count, magic) = (self.worked_word(), self.count, self.magic());
        let phrase = name::phrase(made, word, count, magic, (known, cursed), content);
        let phrase = match self.rare().light.word() {
            Some(mode) => phrase.note(name::tag(mode)),
            None => phrase,
        };
        match self.stolen() {
            Some(s) => phrase.with_note(Note::Stolen(Word::literal(&s.name))),
            None => phrase,
        }
    }

    /// Its mode, if it is a carried light (a lantern: unlit, lit, or hooded); unlit otherwise.
    pub fn light_mode(&self) -> LightMode {
        self.rare().light
    }

    /// Sets its mode (`World::use_tool`): only a carried light has one.
    pub(crate) fn set_light_mode(&mut self, mode: LightMode) {
        if mode != self.light_mode() {
            self.rare_mut().light = mode;
        }
    }

    /// What it is called as the player knows it, without an article or count: "long sword",
    /// "Sharp long sword of the Bear", "Grim Bite".
    pub fn title(&self, content: &Content) -> String {
        content.english_of(&self.title_phrase(content), "bare")
    }

    /// [`Stack::phrase`] of one, with nothing said after its name.
    pub fn title_phrase(&self, content: &Content) -> Phrase {
        let (made, word, magic) = (self.made_phrase(content), self.worked_word(), self.magic());
        let known = (self.is_identified(), false);
        name::phrase(made, word, 1, magic, known, content).without_notes()
    }

    /// The affixes it holds against its capacity, as they truly are, for a base item (one with a
    /// `kind`): ` (holds 1/2)` (docs/dev/items.md). For dev tools only.
    pub(crate) fn holds_text(&self, content: &Content) -> Option<String> {
        content.object(self.object).kind?;
        let held = self.magic().map_or(0, |m| m.affixes.len());
        let room = crate::magic::capacity(self, content);
        Some(format!(" (holds {held}/{room})"))
    }

    /// As it truly is, identified or not: for dev tools only.
    pub(crate) fn describe_truth(&self, content: &Content) -> String {
        let truth = self.phrase_as(content, (true, self.is_cursed(content)));
        let mut text = content.english_of(&truth, "counted");
        if let Some(left) = self.charges_left(content) {
            text += &format!(" ({})", charges_text(left));
        }
        if let Some(rung) = self.wand_rung(content) {
            text += &format!(" (rung {rung})");
        }
        if let Some(worked) = self.worked() {
            let improved: Vec<&str> = worked.improved.iter().map(|a| a.id()).collect();
            text += &if improved.is_empty() {
                format!(" (attempts {})", worked.attempts)
            } else {
                format!(" (attempts {}: {})", worked.attempts, improved.join(" "))
            };
            if worked.marked {
                text += " (marked)";
            }
        }
        match self.magic() {
            Some(m) if !m.identified => format!("{text} (unidentified)"),
            _ if !self.charges_known(content) => format!("{text} (unidentified)"),
            _ => text,
        }
    }

    /// Whether the object exists in `content`, the count makes sense, its magic and its own
    /// parts are valid for it (a loose gem has its gem), and it knows when it was made if and
    /// only if it is food (a guard for saves).
    pub(crate) fn is_valid_for(&self, content: &Content) -> bool {
        if usize::from(self.object.0) >= content.object_defs().len() {
            return false;
        }
        let def = content.object(self.object);
        let loose = content.gems().object == self.object;
        self.count >= 1
            && (self.count == 1 || def.stackable)
            && (self.magic()).is_none_or(|m| m.check(def, content).is_ok())
            && match self.own_parts() {
                Some(own) => item_parts::check(def, own, content).is_ok(),
                None => !loose,
            }
            && self.died().is_some() == def.food.is_some()
            && (self.rare().charges).is_none_or(|c| def.wand.is_some_and(|w| c.used <= w.charges))
            && (self.rare().wand_rung.is_none() || def.wand.is_some())
            && (self.rare().light.is_unlit() || def.carried_light.is_some())
            && (self.worked()).is_none_or(|w| {
                (self.count == 1 || crate::magic::worked::ammunition(def)) && w.is_valid(def)
            })
            && (self.scars().is_none() || self.is_unique())
    }

    /// The same goods as `other`: the same object made the same way, and as worked at an anvil
    /// (whatever the magic or age).
    pub fn same_goods(&self, other: &Stack) -> bool {
        self.object == other.object
            && self.rare().parts == other.rare().parts
            && self.rare().worked == other.rare().worked
    }

    /// `count` of these goods, without magic or age: the object, what it is made of, and what an
    /// anvil has done to it.
    pub(crate) fn goods(&self, count: u32) -> Stack {
        let mut goods = Stack::new(self.object, count);
        if self.rare().parts.is_some() || self.worked().is_some() {
            let mut rare = goods.rare_mut();
            rare.parts = self.rare().parts.clone();
            rare.worked = self.rare().worked.clone();
        }
        goods
    }

    /// The same goods as `other` with the same magic, whatever the player knows of either, and as
    /// much a shop's: what a stack joins.
    pub fn same_item(&self, other: &Stack) -> bool {
        self.same_goods(other)
            && self.is_for_sale() == other.is_for_sale()
            && self.stolen() == other.stolen()
            && match (self.magic(), other.magic()) {
                (None, None) => true,
                (Some(a), Some(b)) => a.same_roll(b),
                _ => false,
            }
    }
}

/// The age a stack of food keeps when two join: the oldest (a stack that does not know its age
/// takes the other's).
fn oldest(a: Option<GameTime>, b: Option<GameTime>) -> Option<GameTime> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// A wand's charges in words: "7 charges", "1 charge", "empty".
pub fn charges_text(left: u8) -> String {
    crate::lang::en::charges(u32::from(left))
}

/// Total weight of `stacks`, in grams.
pub fn weight_of(stacks: &[Stack], content: &Content) -> u64 {
    stacks.iter().map(|s| s.weight(content)).sum()
}

/// What an actor weighs, in grams: its creature's base weight plus everything it carries. The
/// rules know every actor's weight; the player is shown only their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Weight {
    /// The creature itself.
    pub base: u64,
    /// Everything it carries.
    pub carried: u64,
}

impl Weight {
    pub fn total(self) -> u64 {
        self.base + self.carried
    }
}

/// Grams for people: `450 g` below a kilogram, else kilograms to one decimal (`1.3 kg`, `70 kg`).
pub fn format_weight(grams: u64) -> String {
    if grams < 1000 {
        return format!("{grams} g");
    }
    let tenths = (grams + 50) / 100;
    match tenths % 10 {
        0 => format!("{} kg", tenths / 10),
        d => format!("{}.{d} kg", tenths / 10),
    }
}

/// Stacks in a sentence: "a dagger", "a dagger and 12 arrows", "a dagger, 12 arrows, and a
/// ruby"; more than three stacks are counted ("17 objects").
pub fn phrase(stacks: &[Stack], lore: Lore<'_>) -> String {
    phrase_with(stacks, lore, |_| None)
}

/// [`phrase`] with what `tag` says of the stack at each position after its name, in
/// parentheses: "a dagger (for sale, 45 gold) and 12 arrows (for sale, 18 gold)". More than
/// three stacks are counted, untagged.
pub fn phrase_with(
    stacks: &[Stack],
    lore: Lore<'_>,
    tag: impl Fn(usize) -> Option<String>,
) -> String {
    let names: Vec<String> = (stacks.iter().enumerate())
        .map(|(i, s)| match tag(i) {
            Some(tag) => format!("{} ({tag})", lore.describe(s)),
            None => lore.describe(s),
        })
        .collect();
    match names.as_slice() {
        [] => "nothing".into(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b}, and {c}"),
        _ => {
            let count: u64 = stacks.iter().map(|s| u64::from(s.count)).sum();
            format!("{count} objects")
        }
    }
}

/// Joins `stack` to a stack of the same object (and the same magic and parts, if any) in
/// `stacks` if it stacks; returns where the stack it joined is. Magic joins however much the
/// player knows of either, and keeps the greater knowledge ([`Magic::learn_of`]). Food joins
/// whatever its age, and keeps the oldest. A worked item joins nothing, but ammunition of a make
/// joins its like: Fine arrows Fine arrows, never plain or Marvellous ones
/// ([`crate::magic::worked::ammunition`]).
fn join(stacks: &mut [Stack], stack: &Stack, content: &Content) -> Option<usize> {
    let def = content.object(stack.object);
    if !def.stackable || (stack.worked().is_some() && !crate::magic::worked::ammunition(def)) {
        return None;
    }
    let at = (stacks.iter()).position(|s| s.same_item(stack))?;
    let same = &mut stacks[at];
    same.count += stack.count;
    if let (Some(magic), Some(other)) = (same.magic_mut(), stack.magic()) {
        magic.learn_of(other);
    }
    same.set_died(oldest(same.died(), stack.died()));
    Some(at)
}

/// Puts `stacks` on top of `pile`, keeping their order (the first ends on top). Stackable
/// objects join a stack of the same object already there.
pub fn add_to_pile(pile: &mut Vec<Stack>, stacks: &[Stack], content: &Content) {
    for stack in stacks.iter().rev() {
        if join(pile, stack, content).is_none() {
            pile.insert(0, stack.clone());
        }
    }
}

/// Adds `stack` to `inventory`: joins a stack of the same object if it stacks, else goes last.
pub fn add_to_inventory(inventory: &mut Vec<Stack>, stack: Stack, content: &Content) {
    add_to_inventory_at(inventory, stack, content);
}

/// [`add_to_inventory`], returning where in `inventory` the stack is now.
pub fn add_to_inventory_at(inventory: &mut Vec<Stack>, stack: Stack, content: &Content) -> usize {
    join(inventory, &stack, content).unwrap_or_else(|| {
        inventory.push(stack);
        inventory.len() - 1
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::builtin as content;

    /// A stack keeps its object and count inline and every field most stacks leave empty behind
    /// one pointer: 16 bytes, where it was 80.
    #[test]
    fn a_stack_keeps_its_rare_fields_behind_one_pointer() {
        assert!(std::mem::size_of::<Stack>() <= 16);
    }

    /// A stack with every rare field set reads back from its save as itself, and a saved block
    /// that holds nothing reads back as none.
    #[test]
    fn a_stack_reads_back_as_it_saved() {
        let magic = Magic {
            rarity: Rarity::Rare,
            level: 12,
            affixes: vec![crate::magic::Affix {
                id: "sharp".into(),
                tier: 2,
                value: 3,
            }],
            name: Some("Grim Bite".into()),
            identified: true,
            carried: 5,
            curse_known: false,
            unique: Some("the_one".into()),
        };
        let part = ItemPart {
            part: Some("pommel".into()),
            of: "ruby".into(),
            gem: Some(crate::item_parts::GemCut {
                size: "large".into(),
                cut: "brilliant".into(),
            }),
        };
        let charges = Charges {
            used: 2,
            known: true,
            carried: 9,
        };
        let worked = Worked {
            attempts: 1,
            ..Worked::default()
        };
        let scars = Scars {
            armour: 1,
            max_hp: 0,
            toughness: 2,
        };
        let mut stack = Stack::new(ObjectId(4), 3);
        {
            let mut rare = stack.rare_mut();
            rare.magic = Some(Box::new(magic));
            rare.parts = Some(vec![part].into_boxed_slice());
            rare.died = Some(GameTime::from_seconds(77));
            rare.charges = Some(charges);
            rare.wand_rung = Some(1);
            rare.light = LightMode::Hooded;
            rare.worked = Some(Box::new(worked));
            rare.scars = Some(Box::new(scars));
        }
        let bytes = postcard::to_allocvec(&stack).expect("writes");
        assert_eq!(postcard::from_bytes::<Stack>(&bytes).expect("reads"), stack);
        let corpse = Stack::corpse(ObjectId(4), GameTime::EPOCH);
        let mut emptied = serde_json::to_value(corpse).expect("writes");
        emptied["rare"]["died"] = serde_json::Value::Null;
        let read: Stack = serde_json::from_value(emptied).expect("reads");
        assert!(read.rare.is_none());
    }

    /// A write that leaves every rare field empty drops the block: no stack holds an empty one.
    #[test]
    fn emptying_the_rare_fields_drops_the_block() {
        let mut stack = Stack::one(ObjectId(1));
        stack.set_light_mode(LightMode::Lit);
        assert!(stack.rare.is_some());
        stack.set_light_mode(LightMode::Unlit);
        assert!(stack.rare.is_none());
        stack.set_died(Some(GameTime::EPOCH));
        stack.set_died(None);
        assert_eq!(stack, Stack::one(ObjectId(1)));
        assert!(stack.rare.is_none());
    }

    /// An item's parts and affixes name their ids by pointer, with no text of their own.
    #[test]
    fn item_ids_are_pointers() {
        assert!(std::mem::size_of::<ItemPart>() <= 32);
        assert!(std::mem::size_of::<crate::magic::Affix>() <= 16);
    }

    fn stack(content: &Content, id: &str, count: u32) -> Stack {
        let object = content.object_id(id).unwrap_or_else(|| panic!("{id}"));
        Stack::new(object, count)
    }

    /// A loose gem of the plain size and cut.
    fn gem(content: &Content, gem: &str) -> Stack {
        let gems = content.gems();
        let material = content.material_id(gem).expect(gem);
        let part = ItemPart::gem(content, None, material, gems.plain());
        Stack::one(gems.object).with_parts(vec![part])
    }

    #[test]
    fn weights_read_like_a_person_would_say_them() {
        assert_eq!(format_weight(0), "0 g");
        assert_eq!(format_weight(450), "450 g");
        assert_eq!(format_weight(999), "999 g");
        assert_eq!(format_weight(1000), "1 kg");
        assert_eq!(format_weight(1250), "1.3 kg");
        assert_eq!(format_weight(1949), "1.9 kg");
        assert_eq!(format_weight(70_000), "70 kg");
        assert_eq!(format_weight(71_960), "72 kg");
    }

    #[test]
    fn stackable_objects_join_and_others_stay_apart() {
        let c = content();
        let mut pile = vec![stack(&c, "dagger", 1)];
        add_to_pile(
            &mut pile,
            &[stack(&c, "arrow", 5), stack(&c, "dagger", 1)],
            &c,
        );
        assert_eq!(
            pile,
            [
                stack(&c, "arrow", 5),
                stack(&c, "dagger", 1),
                stack(&c, "dagger", 1)
            ]
        );
        // More arrows join the stack where it lies; the top stays the top.
        add_to_pile(&mut pile, &[stack(&c, "arrow", 7)], &c);
        assert_eq!(pile.len(), 3);
        assert_eq!(pile[0], stack(&c, "arrow", 12));

        let mut inventory = Vec::new();
        add_to_inventory(&mut inventory, stack(&c, "gold_coin", 3), &c);
        add_to_inventory(&mut inventory, stack(&c, "gold_coin", 4), &c);
        add_to_inventory(&mut inventory, stack(&c, "dagger", 1), &c);
        add_to_inventory(&mut inventory, stack(&c, "dagger", 1), &c);
        assert_eq!(inventory.len(), 3);
        assert_eq!(inventory[0].count, 7);
    }

    #[test]
    fn food_joins_whatever_its_age_and_keeps_the_oldest() {
        let c = content();
        let made = |count, hour: u64| {
            let mut bread = stack(&c, "bread", count);
            bread.set_died(Some(GameTime::from_seconds(hour * 3600)));
            bread
        };
        let mut inventory = vec![made(2, 10)];
        add_to_inventory(&mut inventory, made(1, 4), &c);
        add_to_inventory(&mut inventory, made(3, 20), &c);
        assert_eq!(inventory, [made(6, 4)], "one stack, as old as the oldest");
        let mut pile = vec![made(1, 30)];
        add_to_pile(&mut pile, &[made(2, 12)], &c);
        assert_eq!(pile, [made(3, 12)]);
        // A loaf that does not know its age yet takes the stack's.
        add_to_pile(&mut pile, &[stack(&c, "bread", 1)], &c);
        assert_eq!(pile, [made(4, 12)]);
        // Corpses never join: each keeps the moment its creature died.
        let rat = c.object_id("rat_corpse").expect("a rat corpse");
        let hour = |h: u64| GameTime::from_seconds(h * 3600);
        let mut pile = vec![Stack::corpse(rat, hour(1))];
        add_to_pile(&mut pile, &[Stack::corpse(rat, hour(2))], &c);
        assert_eq!(pile.len(), 2);
    }

    #[test]
    fn an_inventory_holds_any_number_of_stacks() {
        let c = content();
        let mut inventory = Vec::new();
        for _ in 0..40 {
            add_to_inventory(&mut inventory, stack(&c, "dagger", 1), &c);
        }
        assert_eq!(inventory.len(), 40);
        // A stackable object joins its stack wherever it is, past the 26th too.
        add_to_inventory(&mut inventory, stack(&c, "arrow", 1), &c);
        add_to_inventory(&mut inventory, stack(&c, "arrow", 3), &c);
        assert_eq!((inventory.len(), inventory[40].count), (41, 4));
    }

    #[test]
    fn weights_and_phrases() {
        let c = content();
        let dagger = stack(&c, "dagger", 1);
        let arrows = stack(&c, "arrow", 12);
        let each = u64::from(c.object(arrows.object).weight);
        assert_eq!(arrows.weight(&c), 12 * each);
        let (d, a) = (|| dagger.clone(), || arrows.clone());
        assert_eq!(weight_of(&[d(), a()], &c), dagger.weight(&c) + 12 * each);
        assert_eq!(phrase(&[d()], Lore::plain(&c)), "a dagger");
        assert_eq!(
            phrase(&[d(), a()], Lore::plain(&c)),
            "a dagger and 12 arrows"
        );
        let ruby = gem(&c, "ruby");
        assert_eq!(
            phrase(&[d(), a(), ruby.clone()], Lore::plain(&c)),
            "a dagger, 12 arrows, and a ruby"
        );
        assert_eq!(
            phrase(&[d(), a(), ruby, d()], Lore::plain(&c)),
            "15 objects"
        );
        let w = Weight {
            base: 70_000,
            carried: 1_500,
        };
        assert_eq!(w.total(), 71_500);
    }
}
