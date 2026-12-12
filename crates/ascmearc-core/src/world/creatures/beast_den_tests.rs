//! Beast dens (`mapgen/den.rs`): a teeming den whose sleepers are only
//! of its factions (wildlife, vermin, marsh), drawn only where the branch's population holds one,
//! with a hoard of bones and fresh corpses instead of items.

use crate::content::{Content, ContentFiles, Hoard, SpecialRoom};
use crate::test_support::builtin;

/// A rooms branch of `population` whose every special room is a beast den where one fits.
fn branch(population: &str) -> Content {
    let lair = format!(
        r#"
[[dungeon]]
id = "lair"
name = "Lair"
depth = 1
[dungeon.level]
generator = {{ kind = "rooms" }}
size = [80, 21]
danger = 3
population = [{population}]
room_effects = {{ chance = 100, per_level = 1, favoured = {{ beast_den = 100 }} }}
"#
    );
    let mut files = ContentFiles::builtin();
    let dungeons = format!(
        "{}{lair}",
        include_str!("../../../../../assets/data/dungeons.toml")
    );
    files.insert("data/dungeons.toml", &dungeons);
    Content::load(&files).expect("content")
}

#[test]
fn a_beast_den_is_data() {
    let content = builtin();
    let id = content.room_effects().id("beast_den").expect("beast_den");
    let def = content.room_effect(id);
    assert_eq!(def.name, "beast den");
    assert_eq!(def.min_cells, 16);
    assert_eq!(def.weight, 5);
    let swarm = def.swarm.as_ref().expect("a swarm");
    assert_eq!(swarm.factions, ["wildlife", "vermin", "marsh"]);
    assert_eq!(swarm.hoard, Hoard::Corpses);
    let teeming = content.room_effects().id("teeming").expect("teeming");
    let plain = content.room_effect(teeming).swarm.as_ref().expect("swarm");
    assert!(plain.factions.is_empty());
    assert_eq!(plain.hoard, Hoard::Items, "the default");
}

#[test]
fn unknown_factions_are_refused() {
    let shipped = ContentFiles::builtin().table_text("room_effects");
    let good = r#"factions = ["wildlife", "vermin", "marsh"]"#;
    assert!(shipped.contains(good), "the shipped beast den");
    let bad = r#"factions = ["wildlife", "dragons"]"#;
    let mut files = ContentFiles::builtin();
    files.replace_table("room_effects", &shipped.replace(good, bad));
    assert!(Content::load(&files).is_err(), "{bad}");
    let mut files = ContentFiles::builtin();
    let text = shipped.replace(r#"hoard = "corpses""#, r#"hoard = "gold""#);
    files.replace_table("room_effects", &text);
    assert!(Content::load(&files).is_err(), "an unknown hoard");
}

/// A first floor of a lair of beasts and kobolds, its run seed rigged ([`rig_level`]) to make a
/// beast den with a kill (a corpse) in its hoard, and the content that made it.
struct Lair {
    content: Content,
    seed: u64,
    level: crate::content::LevelTemplate,
}

impl Lair {
    fn den(&self) -> &SpecialRoom {
        let den = self
            .content
            .room_effects()
            .id("beast_den")
            .expect("beast_den");
        (self.level.rooms.iter())
            .find(|r| r.effect == den)
            .expect("rigged to have one")
    }

    fn sleepers(&self) -> Vec<&crate::content::CreatureSpawn> {
        let den = self.den();
        (self.level.creatures.iter())
            .filter(|c| den.contains(c.pos))
            .collect()
    }

    /// The stacks lying in the den.
    fn hoard(&self) -> Vec<crate::object::Stack> {
        let den = self.den();
        (self.level.objects.iter())
            .filter(|(p, _)| den.contains(**p))
            .flat_map(|(_, pile)| pile.iter().cloned())
            .collect()
    }

    /// How many pieces its hoard is (`Swarm::hoard`).
    fn pieces(&self) -> usize {
        let den = self
            .content
            .room_effects()
            .id("beast_den")
            .expect("beast_den");
        let swarm = self.content.room_effect(den).swarm.as_ref().expect("swarm");
        swarm.hoard(self.sleepers().len())
    }
}

/// Whether `object` is the corpse of a creature type.
fn a_corpse(content: &Content, object: crate::content::ObjectId) -> bool {
    (0..content.creature_defs().len()).any(|i| {
        let id = crate::content::CreatureId(u16::try_from(i).expect("id"));
        content.corpse_of(id) == Some(object)
    })
}

static LAIR: std::sync::LazyLock<Lair> = std::sync::LazyLock::new(|| {
    let content = branch(r#""bat", "giant_centipede", "kobold", "kobold_archer", "rat""#);
    let den = content.room_effects().id("beast_den").expect("beast_den");
    let (seed, level) =
        crate::test_support::rig_level(&content, ("showcase", "lair:1"), None, |_, level| {
            level.rooms.iter().filter(|r| r.effect == den).any(|room| {
                (level.objects.iter())
                    .filter(|(p, _)| room.contains(**p))
                    .any(|(_, pile)| pile.iter().any(|s| a_corpse(&content, s.object)))
            })
        });
    Lair {
        content,
        seed,
        level,
    }
});

#[test]
fn a_beast_dens_creatures_all_sleep() {
    let sleepers = LAIR.sleepers();
    assert!(!sleepers.is_empty() && sleepers.iter().all(|c| c.asleep));
}

#[test]
fn a_beast_den_holds_only_beasts() {
    let content = &LAIR.content;
    let beasts = ["wildlife", "vermin", "marsh"].map(|f| content.factions().id(f));
    for c in LAIR.sleepers() {
        let faction = content.creature(c.creature).faction;
        assert!(beasts.contains(&faction), "a beast");
    }
}

#[test]
fn a_beast_den_holds_a_pile_of_bones_a_piece() {
    let bones = LAIR.content.object_id("bones").expect("bones");
    let piles: u32 = (LAIR.hoard().iter())
        .filter(|s| s.object == bones)
        .map(|s| s.count)
        .sum();
    assert_eq!(piles as usize, LAIR.pieces());
}

#[test]
fn a_beast_den_holds_at_most_a_corpse_a_piece() {
    let kills = (LAIR.hoard().iter())
        .filter(|s| a_corpse(&LAIR.content, s.object))
        .count();
    assert!(kills <= LAIR.pieces(), "{kills}");
}

#[test]
fn a_beast_dens_kills_are_made_fresh_when_the_level_is_entered() {
    assert!(LAIR.hoard().iter().all(|s| s.died().is_none()));
}

#[test]
fn the_same_seed_makes_the_same_beast_den() {
    let again = crate::mapgen::generate(&LAIR.content, ("showcase", LAIR.seed), "lair:1", None);
    assert_eq!(again.expect("lair:1"), LAIR.level);
}

#[test]
fn a_branch_without_beasts_never_gets_one() {
    let content = branch(r#""kobold", "kobold_archer", "kobold_shaman""#);
    let den = content.room_effects().id("beast_den").expect("beast_den");
    for seed in 0..20 {
        let level =
            crate::mapgen::generate(&content, ("showcase", seed), "lair:1", None).expect("lair:1");
        assert!(
            level.rooms.iter().all(|r| r.effect != den),
            "seed {seed}: no beast den"
        );
    }
}
