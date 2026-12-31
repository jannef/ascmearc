//! Starting kits: what a new character carries, wields, and wears
//! when a run starts. The data is [`crate::content::Kit`]: the class's kit, then the race's, then
//! the birth sign's animal's and element's (a hook for the horoscope; none give anything yet).
//!
//! [`roll`] makes a character's kit from the stream `character/kit/<race>,<class>`
//! (its own, so no other roll of character creation moves), going through the kits' lines in
//! that order and drawing only for a line that applies (its `trained` and `trade` hold): one
//! draw to pick among its alternatives when it has several, then, for a `magic` line, the loot
//! draws that make it ([`loot::make`] at item level [`ITEM_LEVEL`]). Each item goes into the pack
//! (a stackable one joins a stack of the same), and a `wield` or `wear` line's item into the first
//! free slot it fits; one that finds none stays in the pack. Then come the class's random spell
//! scrolls, if it has any (`random_scrolls`, the casters'): its count rolled, then one draw per
//! scroll among the spells below its level, each carried. Every spell scroll a kit gives, a
//! line's or a random one, is its grimoire instead by the grimoires' chance (one draw a scroll,
//! after the scroll is made). Last the `fill` lines, the kits in the
//! same order: a fill line that applies draws its alternative, and its item is made and worn or
//! wielded only if a slot it fits is still free, else left out (a race's everyday clothes and
//! shoes, which yield to the class's). Nothing of any kit is worn or wielded in a slot the race
//! leaves bare (`bare`, the halflings' feet): such an item is left out after its draw.
//!
//! Who starts with it: a run whose character the player chose (New run's character creation,
//! `--character` or `--name` in the game and `ascmearc-cli`, a replay that says so) starts with the
//! kit and the scenario's `carry` on top; a run on the scenario's own character that nobody chose
//! (`--scenario` alone, tests, golden walks) with the scenario's `carry` alone
//! ([`starting_pack`], [`crate::world::World::start_run`]). Food learns when it was made when the
//! run starts (`rot::made_at`), magic items are unidentified like any loot, and every type with a
//! label that the starting pack holds, kit or scenario's (scrolls, potions, wands, rods), is
//! known from the start ([`known_types`], `World::begin`).

use crate::character::Character;
use crate::content::{
    Content, Keep, Kit, KitItem, ObjectId, RandomScrolls, ScenarioDef, SlotId, WeaponSkillId,
};
use crate::equipment::{self, Equipment};
use crate::magic::loot::{self, Finder, Origin, Spec};
use crate::object::{self, Stack};
use crate::rng::Rng;
use crate::skills::SkillId;

/// The item level a kit's magic items are made at.
pub const ITEM_LEVEL: u8 = 1;

/// A starting pack: what is carried, and of that what is worn and wielded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pack {
    pub items: Vec<Stack>,
    pub equipment: Equipment,
}

impl Pack {
    /// Puts `stack` in the pack (it joins a stack of the same if it stacks, else goes last) and
    /// returns where it is.
    pub(crate) fn put(&mut self, stack: Stack, content: &Content) -> usize {
        let counts: Vec<u32> = self.items.iter().map(|s| s.count).collect();
        object::add_to_inventory(&mut self.items, stack, content);
        (0..counts.len())
            .find(|&i| self.items[i].count != counts[i])
            .unwrap_or(self.items.len() - 1)
    }

    /// Each stack as the player knows it, with where it is worn or wielded: "a dagger
    /// (wielded)", "a gold ring (magic) (on left hand)", "25 gold coins". Things carried that
    /// do not stack are counted together: "2 wool cloaks".
    pub fn names(&self, content: &Content) -> Vec<String> {
        let mut carried: Vec<Stack> = Vec::new();
        let mut names: Vec<(Option<usize>, String)> = Vec::new();
        for (i, stack) in self.items.iter().enumerate() {
            if let Some(mark) = equipment::mark(content, &self.equipment, i) {
                let mark = content.english_word(mark, "bare");
                names.push((None, format!("{} ({mark})", stack.describe(content))));
                continue;
            }
            // What does not stack is one to a stack: the same thing again is the same but for
            // the count kept here.
            let same = |c: &Stack| {
                let mut c = c.clone();
                c.count = 1;
                !content.object(c.object).stackable && c == *stack
            };
            match carried.iter().position(same) {
                Some(at) => carried[at].count += stack.count,
                None => {
                    names.push((Some(carried.len()), String::new()));
                    carried.push(stack.clone());
                }
            }
        }
        (names.into_iter())
            .map(|(at, name)| at.map_or(name, |at| carried[at].describe(content)))
            .collect()
    }

    /// Wields or wears the stack at `item` in the first free slot it fits, unless it is already;
    /// it stays carried when no slot is free.
    pub(crate) fn equip(&mut self, item: usize, content: &Content) {
        let object = self.items[item].object;
        if self.equipment.holds(item) {
            return;
        }
        if let Some(slot) = equipment::free_slot(content, &self.equipment, object) {
            let slots = equipment::slots_taken(content, object, slot);
            self.equipment.put(&slots, item);
        }
    }
}

/// The kit of `character`, whose class trained the weapon skills and styles `trained` (its fixed
/// ranks and the sets of its choices that were picked) and picked them `trade`, in a run with `seed`: see the module
/// docs.
pub fn roll(
    content: &Content,
    character: &Character,
    trained: &[WeaponSkillId],
    trade: Option<SkillId>,
    seed: u64,
) -> Pack {
    let spec = &character.spec;
    let mut rng = Rng::stream(seed, &format!("character/kit/{spec}"));
    let mut pack = Pack::default();
    let bare = content.race(&spec.race).map_or(&[][..], |r| &r.bare[..]);
    let kits = kits_of(content, character);
    let lines = || (kits.iter()).flat_map(|k| k.items());
    for line in lines().filter(|l| !l.fill) {
        if line.applies(trained, trade) {
            give(content, &mut pack, &mut rng, line, trained, bare);
        }
    }
    // The class's random spell scrolls, after every other line, so no line's draw moves.
    if let Some(random) = content
        .class(&spec.class)
        .and_then(|c| c.random_scrolls.as_ref())
    {
        for scroll in random_scrolls(content, random, &mut rng) {
            pack.put(Stack::one(scroll), content);
        }
    }
    // Last what fills the slots still free.
    for line in lines().filter(|l| l.fill) {
        if line.applies(trained, trade) {
            give(content, &mut pack, &mut rng, line, trained, bare);
        }
    }
    pack
}

/// The spell scrolls `random` comes to: how many, then for each which of its pool and whether it
/// is its grimoire.
fn random_scrolls(content: &Content, random: &RandomScrolls, rng: &mut Rng) -> Vec<ObjectId> {
    (0..random.count.roll(rng))
        .map(|_| {
            let scroll = random.scrolls[rng.index(random.scrolls.len())];
            content.grimoire_or(rng, scroll)
        })
        .collect()
}

/// Gives `line` to `pack`: its alternative drawn, then each of its items made and put in,
/// worn or wielded as it says. Left out after the draw: an item worn or wielded in a slot of
/// `bare`, and a `fill` line's when no slot it fits is free.
fn give(
    content: &Content,
    pack: &mut Pack,
    rng: &mut Rng,
    line: &KitItem,
    trained: &[WeaponSkillId],
    bare: &[SlotId],
) {
    let picked = line.pick(content, rng, trained);
    for stack in &line.one_of[picked] {
        if line.keep != Keep::Carry {
            let slot = equipment::free_slot(content, &Equipment::default(), stack.object);
            let free = equipment::free_slot(content, &pack.equipment, stack.object);
            if slot.is_some_and(|s| bare.contains(&s)) || (line.fill && free.is_none()) {
                continue;
            }
        }
        let stack = match line.magic {
            Some(grade) => {
                let (object, count) = (stack.object, stack.count);
                let spec = Spec::new(Origin::Kit, ITEM_LEVEL).grade(grade);
                loot::make(content, &spec, object, count, &Finder::NONE, rng)
            }
            None => {
                let mut plain = stack.clone();
                plain.draw_wand_rung(content, rng);
                plain
            }
        };
        for stack in with_grimoires(content, rng, stack) {
            let at = pack.put(stack, content);
            if line.keep != Keep::Carry {
                pack.equip(at, content);
            }
        }
    }
}

/// `stack` as a kit gives it: each spell scroll in it is its
/// grimoire with the grimoires' chance, one draw a scroll, so a stack may part in two (the
/// scrolls, then the grimoires); anything else as it is, with no draw.
fn with_grimoires(content: &Content, rng: &mut Rng, stack: Stack) -> Vec<Stack> {
    let Some(grimoire) = content.grimoires().of(stack.object) else {
        return vec![stack];
    };
    let books = (0..stack.count)
        .filter(|_| content.grimoire_or(rng, stack.object) == grimoire)
        .count() as u32;
    let scrolls = Stack::new(stack.object, stack.count - books);
    (scrolls.count > 0)
        .then_some(scrolls)
        .into_iter()
        .chain((books > 0).then(|| Stack::new(grimoire, books)))
        .collect()
}

/// The types a run starts knowing: every type with a label that
/// the starting pack `items` holds, kit or scenario's alike (scrolls, potions, wands, rods), so
/// whatever the player sets out with shows by its name.
pub fn known_types<'a>(
    content: &'a Content,
    items: impl IntoIterator<Item = &'a Stack> + 'a,
) -> impl Iterator<Item = ObjectId> + 'a {
    (items.into_iter())
        .map(|s| s.object)
        .filter(|&o| is_labelled(content, o))
}

/// Whether objects of type `object` go by a label until identified: a scroll, a potion, a wand,
/// or a rod (`scroll_label.rs`).
pub fn is_labelled(content: &Content, object: ObjectId) -> bool {
    let def = content.object(object);
    def.read.is_some() || def.drink.is_some() || def.wand.is_some() || def.rod.is_some()
}

/// The kits a character's starting kit is made of, in order: their class's, their race's, then
/// their birth sign's animal's and element's. Content without the class or race gives none of
/// it.
pub fn kits_of<'c>(content: &'c Content, character: &Character) -> Vec<&'c Kit> {
    let spec = &character.spec;
    let mut kits = Vec::new();
    kits.extend(content.class(&spec.class).map(|c| &c.kit));
    kits.extend(content.race(&spec.race).map(|r| &r.kit));
    let sign = character.sign.as_ref();
    if let Some((animal, element)) = sign.and_then(|s| content.horoscope().parts(s)) {
        kits.extend([&animal.kit, &element.kit]);
    }
    kits
}

/// What a run of `scenario` starts the player with: the character's `kit`, if they start with
/// it, else what the scenario's own character has ready (its `wield`: the lantern), then the
/// scenario's `carry` on top (stackable things joining the kit's).
pub fn starting_pack(content: &Content, scenario: &ScenarioDef, kit: Option<&Pack>) -> Pack {
    let mut pack = kit.cloned().unwrap_or_else(|| {
        let mut ready = Pack::default();
        for stack in &scenario.wield {
            let item = ready.put(stack.clone(), content);
            ready.equip(item, content);
        }
        ready
    });
    for stack in &scenario.carry {
        pack.put(stack.clone(), content);
    }
    pack
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::burden::{self, Burden, Load};
    use crate::character::{CharacterSpec, Start};
    use crate::content::{ClassDef, KitItem, KitLineSpec, Rarity};
    use crate::replay::Replay;
    use crate::stats::{AVERAGE, Stat, adjusted};
    use crate::test_support::{CONTENT, Scene, drawing, replays_and_saves, rig_seed, scene};
    use crate::world::World;

    fn start(content: &Content, character: &str, seed: u64) -> Start {
        let spec: CharacterSpec = character.parse().expect("a character");
        let date = content.scenario("world").expect("world").start;
        spec.start(content, seed, date).expect("starts")
    }

    fn id(name: &str) -> crate::content::ObjectId {
        CONTENT.object_id(name).unwrap_or_else(|| panic!("{name}"))
    }

    /// The objects of a pack in order, by id, with where they are.
    fn held(pack: &Pack) -> Vec<(String, Option<String>)> {
        (pack.items.iter().enumerate())
            .map(|(i, s)| {
                let slots = pack.equipment.slots_of(i);
                let slot = slots.first().map(|&s| CONTENT.slot(s).id.clone());
                (CONTENT.object(s.object).id.clone(), slot)
            })
            .collect()
    }

    fn style(name: &str) -> WeaponSkillId {
        CONTENT.weapon_skills().id(name).expect("a style")
    }

    /// The seed whose thief (a human) picked the style set holding `picked` (the style
    /// stream's pick, after the class's own styles' dice).
    fn thief_picking(picked: &str) -> u64 {
        let class = CONTENT.class("thief").expect("thief");
        let n = class.style_choice.len();
        let at = (class.style_choice.iter())
            .position(|set| set.iter().any(|&(id, _)| id == style(picked)))
            .expect("a set of the style");
        rig_seed("character/styles/human,thief", |r| {
            crate::weapon_skills::roll_values(&class.styles, r, &mut Vec::new());
            r.index(n) == at
        })
    }

    /// A thief who picked Twin blades wields two daggers, and no stiletto.
    #[test]
    fn a_twin_blades_thief_wields_two_daggers() {
        let held = held(&start(&CONTENT, "human,thief", thief_picking("twin_blades")).kit);
        assert_eq!(held[0], ("dagger".into(), Some("main_hand".into())));
        assert_eq!(held[1], ("dagger".into(), Some("off_hand".into())));
        assert!(!held.iter().any(|(o, _)| o == "stiletto"), "{held:?}");
    }

    /// Only the commoner whose trade is Woodcraft has a knife: its recipes want one.
    #[test]
    fn a_woodcraft_commoner_starts_with_a_knife() {
        let class = CONTENT.class("commoner").expect("commoner");
        let trades = &class.skill_choice.as_ref().expect("a choice").skills;
        for (at, &trade) in trades.iter().enumerate() {
            let seed = rig_seed("character/skill-choice/human,commoner", |r| {
                r.index(trades.len()) == at
            });
            let held = held(&start(&CONTENT, "human,commoner", seed).kit);
            let knife = held.iter().any(|(o, _)| o == "knife");
            let id = &CONTENT.skill(trade).id;
            assert_eq!(knife, id == "woodcraft", "{id}: {held:?}");
        }
    }

    /// A thief who picked Duelist keeps a stiletto beside one dagger.
    #[test]
    fn a_duelist_thief_keeps_a_stiletto() {
        let held = held(&start(&CONTENT, "human,thief", thief_picking("duelist")).kit);
        assert_eq!(held[0], ("dagger".into(), Some("main_hand".into())));
        assert_eq!(held[1], ("stiletto".into(), None));
        assert_eq!(held.iter().filter(|(o, _)| o == "dagger").count(), 1);
    }

    /// The seed whose berserker (a human) picked the weapon skill set holding `picked` (the
    /// weapon skill stream's pick, after the race's and the class's own dice).
    fn berserker_picking(picked: &str) -> u64 {
        let race = CONTENT.race("human").expect("human");
        let class = CONTENT.class("berserker").expect("berserker");
        let skill = CONTENT.weapon_skills().id(picked).expect("a weapon skill");
        let n = class.weapon_skill_choice.len();
        let at = (class.weapon_skill_choice.iter())
            .position(|set| set.iter().any(|&(id, _)| id == skill))
            .expect("a set of the skill");
        rig_seed("character/weapon-skills/human,berserker", |r| {
            crate::weapon_skills::roll_values(&race.weapon_skills, r, &mut Vec::new());
            crate::weapon_skills::roll_values(&class.weapon_skills, r, &mut Vec::new());
            r.index(n) == at
        })
    }

    /// A berserker wields the great weapon of the skill they picked, in both hands.
    #[test]
    fn a_berserker_wields_the_great_weapon_they_picked() {
        for (skill, weapon) in [("axes", "great_axe"), ("great_blades", "great_sword")] {
            let kit = start(&CONTENT, "human,berserker", berserker_picking(skill)).kit;
            assert_eq!(held(&kit)[0], (weapon.into(), Some("main_hand".into())));
            assert_eq!(kit.equipment.slots_of(0).len(), 2, "{weapon}");
        }
    }

    /// The kit written in `text`, lines between commas.
    fn kit(text: &str) -> Kit {
        #[derive(serde::Deserialize)]
        struct Written {
            kit: Vec<KitLineSpec>,
        }
        let written: Written = toml::from_str(&format!("kit = [{text}]")).expect("a kit");
        CONTENT.kit_lines(&written.kit).expect("a kit")
    }

    /// The one line written in `text`.
    fn line(text: &str) -> KitItem {
        kit(text).0.remove(0)
    }

    /// What is worn or wielded takes the slot it fits if that is free, else it is carried; a
    /// `fill` line's is left out then, and nothing is worn in a slot the race leaves bare.
    #[test]
    fn a_kit_item_takes_its_slot_if_it_is_free() {
        let feet = CONTENT.slot_id("feet").expect("feet");
        let sandals = |fill| format!("{{ wear = \"sandals\", fill = {fill} }}");
        let worn = |object: &str| (object.to_string(), Some("feet".to_string()));
        let carried = |object: &str| (object.to_string(), None);
        for (shod, given, bare, comes) in [
            (false, sandals(false), false, vec![worn("sandals")]),
            (false, sandals(true), false, vec![worn("sandals")]),
            (
                true,
                sandals(false),
                false,
                vec![worn("felt_boots"), carried("sandals")],
            ),
            (true, sandals(true), false, vec![worn("felt_boots")]),
            (false, sandals(false), true, vec![]),
            (false, "\"sandals\"".into(), true, vec![carried("sandals")]),
        ] {
            let mut pack = Pack::default();
            let mut rng = Rng::stream(1, "kit");
            let boots = line("{ wear = \"felt_boots\" }");
            for line in shod.then_some(boots).iter().chain([&line(&given)]) {
                let bare = if bare { &[feet][..] } else { &[] };
                give(&CONTENT, &mut pack, &mut rng, line, &[], bare);
            }
            assert_eq!(held(&pack), comes, "{given}, shod: {shod}, bare: {bare}");
        }
    }

    /// A kit line of several alternatives and no preference picks each on its own draw.
    #[test]
    fn a_kit_line_picks_its_alternative_by_one_even_draw() {
        let line = line("\"club|dagger|sandals\"");
        for at in 0..3 {
            let mut rng = drawing("pick", &[(3, at)]);
            assert_eq!(line.pick(&CONTENT, &mut rng, &[]), at as usize);
        }
    }

    /// The kit has a stream of its own: another draw in it moves nothing else a character
    /// starts with.
    #[test]
    fn a_kit_moves_no_other_roll() {
        let club = ("{ wield = \"club\" }", "{ wield = \"dagger|spear\" }");
        let other = scene("").edit("data/classes/13-commoner.toml", club.0, club.1);
        let mut plain = start(&CONTENT, "elf,commoner", 1);
        let with = start(&other.content(), "elf,commoner", 1);
        assert_ne!(with.kit, plain.kit);
        plain.kit = with.kit.clone();
        assert_eq!(with, plain);
    }

    /// The trained sets a class may roll: its fixed ranks and each pick of its choices.
    fn trained_sets(class: &ClassDef) -> Vec<Vec<WeaponSkillId>> {
        let ids = |set: &[(WeaponSkillId, crate::dice::Dice)]| -> Vec<WeaponSkillId> {
            set.iter().map(|&(id, _)| id).collect()
        };
        let picks = |choice: &[Vec<(WeaponSkillId, crate::dice::Dice)>]| match choice {
            [] => vec![Vec::new()],
            sets => sets.iter().map(|s| ids(s)).collect(),
        };
        let mut out = Vec::new();
        for weapon in picks(&class.weapon_skill_choice) {
            for style in picks(&class.style_choice) {
                let mut set = ids(&class.weapon_skills);
                set.extend(ids(&class.styles));
                set.extend(weapon.iter().copied());
                set.extend(style.iter().copied());
                out.push(set);
            }
        }
        out
    }

    /// The most `line` could weigh: its heaviest alternative, each spell scroll its grimoire where
    /// that is heavier.
    fn heaviest(line: &KitItem) -> u64 {
        let most = |s: &Stack| match CONTENT.grimoires().of(s.object) {
            Some(book) => s
                .weight(&CONTENT)
                .max(Stack::new(book, s.count).weight(&CONTENT)),
            None => s.weight(&CONTENT),
        };
        (line.one_of.iter())
            .map(|stacks| stacks.iter().map(most).sum())
            .max()
            .unwrap_or(0)
    }

    /// The most the kit of `character` could weigh, whichever weapon skills their class trains and
    /// though a slot be taken or bare: every line's item is counted.
    fn heaviest_kit(character: &Character, class: &ClassDef) -> u64 {
        let scrolls = class.random_scrolls.as_ref().map_or(0, |r| {
            let one = |&o: &ObjectId| Stack::one(CONTENT.grimoires().of(o).unwrap_or(o));
            let most = r.scrolls.iter().map(|o| one(o).weight(&CONTENT)).max();
            most.unwrap_or(0) * u64::try_from(r.count.max()).expect("a count")
        });
        let kits = kits_of(&CONTENT, character);
        let of = |trained: Vec<WeaponSkillId>| -> u64 {
            let lines = kits.iter().flat_map(|k| k.items());
            let comes = |l: &&KitItem| l.applies(&trained, l.trade);
            lines.filter(comes).map(heaviest).sum()
        };
        scrolls + (trained_sets(class).into_iter().map(of).max()).expect("a set")
    }

    /// Nobody starts Strained by their kit and the scenario's pack: for every race, class, and
    /// birth sign, the heaviest they may come to against the least Strength and Toughness the
    /// dice may. What a background story adds, and how many start Burdened, are balance probes
    /// (`cargo xtask balance --only kit_starts`).
    #[test]
    fn the_heaviest_kit_strains_not_even_the_weakest() {
        let pack = |s: &ScenarioDef| s.carry.iter().map(|i| i.weight(&CONTENT)).sum::<u64>();
        let carry = CONTENT.scenarios().map(pack).max().expect("a scenario");
        let signs = CONTENT.horoscope();
        for race in CONTENT.races().offered() {
            for class in CONTENT.classes() {
                let mut character =
                    start(&CONTENT, &format!("{},{}", race.id, class.id), 1).character;
                // The race its size goes by: a lineage's character is of another.
                let size = CONTENT.size(CONTENT.race(&character.spec.race).expect("a race").size);
                character.spec.race.clone_from(&race.id);
                for (animal, element) in
                    (signs.animals.iter()).flat_map(|a| signs.elements.iter().map(move |e| (a, e)))
                {
                    character.sign = Some(crate::content::Sign {
                        animal: animal.id.clone(),
                        element: element.id.clone(),
                    });
                    let least = |stat: Stat| {
                        let dice = [&race.stats, &class.stats, &animal.stats, &element.stats];
                        adjusted(AVERAGE, dice.iter().map(|d| d[stat].min()).sum())
                    };
                    let load = Load {
                        carried: heaviest_kit(&character, class) + carry,
                        limit: burden::limit(
                            least(Stat::Strength),
                            least(Stat::Toughness),
                            size.carry,
                        ),
                        ignores_burdened: false,
                        stout: false,
                    };
                    assert!(
                        load.burden() < Burden::Strained,
                        "{},{} under {:?}: {load:?}",
                        race.id,
                        class.id,
                        character.sign
                    );
                }
            }
        }
    }

    #[test]
    fn every_kit_dresses_the_body_and_the_feet_but_a_bare_races() {
        // Every race, class, and pick: something worn on the body, and on the feet unless the
        // race goes barefoot (the halflings), when nothing is.
        let slot = |id: &str| CONTENT.slot_id(id).expect("a slot");
        let (body, feet) = (slot("body"), slot("feet"));
        for race in CONTENT.races().offered() {
            for class in CONTENT.classes() {
                let character = format!("{},{}", race.id, class.id);
                let s = start(&CONTENT, &character, 1);
                for trained in trained_sets(class) {
                    let pack = roll(&CONTENT, &s.character, &trained, None, 1);
                    assert!(pack.equipment.get(body).is_some(), "{character}: {pack:?}");
                    let shod = pack.equipment.get(feet).is_some();
                    assert_eq!(shod, race.bare.is_empty(), "{character}: {pack:?}");
                }
            }
        }
    }

    #[test]
    fn clothing_neither_defends_nor_protects_and_is_never_loot() {
        let clothing = CONTENT.item_class_id("clothing").expect("clothing");
        let clothes: Vec<_> = (CONTENT.object_defs().iter())
            .filter(|o| o.class == clothing)
            .collect();
        assert!(!clothes.is_empty());
        for def in clothes {
            assert_eq!((def.armour, def.protection), (0, 0), "{}", def.id);
            assert!(def.kind.is_none() && def.slot.is_some(), "{}", def.id);
        }
    }

    /// A `magic` line's item is made magic at least, and nobody knows what it does yet: it is
    /// told as a ring. How often the aristocrat's rapier is magic is a balance probe (`cargo
    /// xtask balance --only kit_`).
    #[test]
    fn a_magic_line_gives_an_unidentified_magic_item() {
        let mut pack = Pack::default();
        let ring = line("{ wear = \"gold_ring\", magic = \"magic\" }");
        give(
            &CONTENT,
            &mut pack,
            &mut Rng::stream(1, "kit"),
            &ring,
            &[],
            &[],
        );
        let [ring] = &pack.items[..] else {
            panic!("{pack:?}");
        };
        assert!(ring.rarity() >= Rarity::Magic);
        assert!(!ring.is_identified() && ring.known_magic().is_none());
        assert!(ring.describe(&CONTENT).contains("gold ring"));
    }

    /// A kit's spell scrolls are each their grimoire on a draw under the grimoires' chance: a
    /// stack of two, one each way, parts into a scroll and a grimoire. How often, one in so many,
    /// is a balance probe (`cargo xtask balance --only grimoire`).
    #[test]
    fn a_kits_spell_scroll_is_its_grimoire_on_a_draw_under_the_chance() {
        let scroll = id("scroll_of_frost");
        let chance = u32::from(CONTENT.grimoires().chance);
        let mut rng = drawing("g", &[(100, chance), (100, chance - 1)]);
        let given = with_grimoires(&CONTENT, &mut rng, Stack::new(scroll, 2));
        assert_eq!(
            given,
            [
                Stack::new(scroll, 1),
                Stack::new(id("grimoire_of_frost"), 1)
            ]
        );
    }

    /// Random spell scrolls: as many as the dice roll, each the one of the pool its own draw
    /// picks, or its grimoire.
    #[test]
    fn random_scrolls_are_drawn_from_their_pool() {
        let chance = u32::from(CONTENT.grimoires().chance);
        let random = RandomScrolls {
            count: "1d3".parse().expect("dice"),
            scrolls: ["frost", "fireball"]
                .map(|s| id(&format!("scroll_of_{s}")))
                .to_vec(),
        };
        let draws = [(3, 1), (2, 1), (100, chance), (2, 0), (100, chance - 1)];
        let given = random_scrolls(&CONTENT, &random, &mut drawing("scrolls", &draws));
        assert_eq!(given, [id("scroll_of_fireball"), id("grimoire_of_frost")]);
    }

    /// A caster's come on top of what the kit's lines give.
    #[test]
    fn a_caster_starts_with_random_scrolls_beside_the_kits() {
        let bard = CONTENT.class("bard").expect("bard");
        let random = bard.random_scrolls.as_ref().expect("random scrolls");
        let without = scene("").rewrite("classes", |text| {
            let line = |l: &&str| !l.starts_with("random_scrolls");
            text.lines().filter(line).collect::<Vec<_>>().join("\n")
        });
        let count = |content: &Content| -> u32 {
            let pack = start(content, "human,bard", 1).kit;
            pack.items.iter().map(|s| s.count).sum()
        };
        let more = count(&CONTENT) - count(&without.content());
        assert!(
            (random.count.min()..=random.count.max()).contains(&(more as i32)),
            "{more}"
        );
    }

    /// Whatever has a label in the starting pack, the kit's or the scenario's, is known by its
    /// type and named so; what has none (the lantern) is not counted.
    #[test]
    fn every_starting_scroll_and_potion_is_known() {
        let world = include_str!("../../../assets/campaigns/showcase/scenarios/world.toml");
        let carry = "carry = [\"scroll_of_frost\", \"potion_of_healing\"]\n";
        let packed = scene("").file("scenarios/packed.toml", &format!("{world}{carry}"));
        let own = packed.world_of("packed");
        assert!(!own.started_with_kit());
        let own_known = own.state().known_scrolls.iter().copied();
        let mut wanted = ["scroll_of_frost", "potion_of_healing"].map(id);
        wanted.sort();
        assert_eq!(own_known.collect::<Vec<_>>(), wanted);
        let kitted = scene("").character("elf,wizard").kit().world_of("world");
        for world in [&own, &kitted] {
            let dump = crate::dump::ascii(world, &[crate::dump::Layer::Inventory]);
            let pack = world.state().player().inventory.iter().map(|s| s.object);
            let labelled: Vec<_> = pack.filter(|&o| is_labelled(&CONTENT, o)).collect();
            assert!(!labelled.is_empty());
            for object in labelled {
                assert!(world.state().known_scrolls.contains(&object));
                // By its true name ("2 scrolls of shatter": what follows "of").
                let name = &CONTENT.object(object).name;
                let kind = name.rsplit(" of ").next().expect("a name");
                assert!(dump.contains(&format!(" of {kind}")), "{name} in\n{dump}");
            }
        }
    }

    /// The world's scenario with food to carry on top, and no background stories, whose things
    /// come on top too (`world/character/background_tests.rs`).
    fn packed() -> Scene {
        let world = include_str!("../../../assets/campaigns/showcase/scenarios/world.toml");
        let carry = "carry = [\"ration*3\", \"dried_meat*2\"]\n";
        (scene("").without_stories()).file("scenarios/packed.toml", &format!("{world}{carry}"))
    }

    #[test]
    fn the_scenarios_pack_comes_on_top_of_the_kit() {
        let world = packed().character("human,ranger").kit().world_of("packed");
        assert!(world.started_with_kit());
        let player = world.state().player();
        let kit = start(&CONTENT, "human,ranger", world.state().seed).kit;
        assert_eq!(*player.equipment(), kit.equipment);
        // The kit first, then the scenario's rations; its dried meat joins the kit's.
        let count = |stacks: &[Stack], name: &str| -> u32 {
            let of = stacks.iter().filter(|s| s.object == id(name));
            of.map(|s| s.count).sum()
        };
        let pack = &player.inventory[..];
        let meat = count(&kit.items, "dried_meat");
        assert!(meat > 0 && count(&kit.items, "ration") == 0);
        assert_eq!(count(pack, "dried_meat"), meat + 2);
        assert_eq!(count(pack, "ration"), 3);
        assert_eq!(pack.len(), kit.items.len() + 1);
        // Food from the kit is as fresh as the run.
        let date = CONTENT.scenario("world").expect("world").start;
        for stack in pack {
            let food = CONTENT.object(stack.object).food.is_some();
            assert_eq!(stack.died(), food.then_some(date), "{stack:?}");
        }
    }

    /// The scenario's own character, whom nobody chose, and one chosen without the kit start
    /// with the scenario's pack alone, the lantern of its `wield` ready first.
    #[test]
    fn without_the_kit_the_scenarios_pack_comes_alone() {
        for scene in [packed(), packed().character("human,ranger")] {
            let world = scene.world_of("packed");
            let player = world.state().player();
            assert!(!world.started_with_kit());
            let pack: Vec<_> = player.inventory.iter().map(|s| s.object).collect();
            assert_eq!(pack, ["lantern", "ration", "dried_meat"].map(id));
            assert_eq!(player.ready_light(&CONTENT), Some(0));
        }
    }

    #[test]
    fn birth_signs_may_give_more() {
        let signs = |text: &str| {
            let kit = "\n[[element]]\nkit = [{ wear = \"iron_ring\" }]\n";
            text.replace("\n[[element]]\n", kit)
        };
        let content = scene("").rewrite("horoscope", signs).content();
        let has = |pack: &Pack, name: &str| {
            (pack.items.iter()).position(|s| content.object(s.object).id == name)
        };
        let pack = start(&content, "human,warrior", 1).kit;
        // Every element gives a ring, worn, after the class's and the race's things.
        let ring = has(&pack, "iron_ring").expect("the sign's ring");
        assert!(pack.equipment.holds(ring));
        assert!(ring > has(&pack, "bread").expect("the race's bread"));
    }

    /// A dwarf thief's run on the world with its kit.
    fn kitted() -> World {
        scene("")
            .seed(7)
            .character("dwarf,thief")
            .kit()
            .world_of("world")
    }

    #[test]
    fn a_run_with_a_kit_replays() {
        replays_and_saves(kitted(), "move:E remove:main_hand drop:a wait");
    }

    /// The replay of a run with a kit says so.
    #[test]
    fn a_replay_of_a_run_with_a_kit_records_it() {
        let replay = Replay::new(&kitted());
        assert!(replay.kit && replay.to_json().contains("\"kit\": true"));
    }

    /// A dwarf starts with the pick-axe readied in the Tool slot.
    #[test]
    fn a_dwarf_starts_with_the_pick_axe_in_the_tool_slot() {
        let world = kitted();
        let player = world.state().player();
        let tool = CONTENT
            .slot_ids()
            .find(|(_, s)| s.id == "tool")
            .expect("a tool slot");
        let item = player.equipment().get(tool.0).expect("a tool");
        assert_eq!(player.inventory[item].object, id("pick_axe"));
    }

    /// A replay without the flag (from before kits, or of a run on the scenario's own
    /// character) starts with the scenario's pack, as it was recorded.
    #[test]
    fn a_replay_without_the_kit_flag_starts_with_the_scenarios_pack() {
        let plain = Replay {
            kit: false,
            ..Replay::new(&kitted())
        };
        assert!(!plain.to_json().contains("\"kit\""));
        let start = plain.start(CONTENT.clone()).expect("starts");
        let lantern = (start.state().player().inventory.iter()).map(|s| s.object);
        assert_eq!(
            lantern.collect::<Vec<_>>(),
            [id("lantern")],
            "the world's `wield`"
        );
    }
}
