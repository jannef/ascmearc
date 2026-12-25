//! Text and JSON dumps of the simulation for developers and agents.
//!
//! Every layer except [`Layer::Truth`], [`Layer::Actors`], and [`Layer::Rooms`] is built from
//! [`World::perception`] only, so dumps cannot leak information the player does not have.
//! `Truth`, `Actors`, and `Rooms` read ground truth and are dev-only.

use crate::ability::Aim;
use crate::action::{letter, position_text};
use crate::blood::{self, Stain};
use crate::content::{Content, GiftKind, GiftTier, SpecialRoom, WeaponSkillId};
use crate::equipment;
use crate::geom::Pos;
use crate::hunger::Hunger;
use crate::ice::Ice;
use crate::light::Area;
use crate::noise::{PerceivedSound, SoundKind, Volume};
use crate::object::{Stack, format_weight};
use crate::perception::{BelowView, CellView, PerceivedLight, PerceptionView};
use crate::stats::Stat;
use crate::text::article;
use crate::weather::Weather;
use crate::world::{Cause, LevelState, World};
use serde_json::{Value, json};
use std::fmt::Write;
use std::str::FromStr;

mod abilities;
mod actors;
mod character;
mod items;
mod json;
mod kept;
mod known;
mod layer;
mod map;
mod progress;
mod quests;
mod spells;
mod story;
mod truth;
mod weapons;

pub use json::{json, json_in};
pub use layer::{Layer, parse_layers};
pub use map::{blood_digit, ice_char, light_digit, sound_char};

use abilities::*;
use actors::*;
use character::*;
use items::*;
use kept::*;
use known::*;
use layer::*;
use map::*;
use progress::*;
use quests::*;
use spells::*;
use story::*;
use truth::*;
use weapons::*;

/// Renders one layer as rows of text with trailing spaces trimmed, the logged words in English.
pub fn layer_rows(world: &World, layer: Layer) -> Vec<String> {
    layer_rows_in(world, layer, "en")
}

/// [`layer_rows`] with the words core logs said in the language `code` (`--lang`; English for
/// what it lacks): the quest log's objectives and status.
pub fn layer_rows_in(world: &World, layer: Layer, code: &str) -> Vec<String> {
    match layer {
        Layer::Truth => [
            spawn_header(world),
            encounter_header(world),
            truth_rows(world),
            chest_rows(world),
            crate::world::rigged_rows(world),
            statue_rows(world),
            grave_rows(world),
            leaving_rows(world),
            zone_rows(world),
            pit_rows(world),
            away_rows(world),
        ]
        .concat(),
        Layer::Actors => [spawn_header(world), actor_rows(world), rising_rows(world)].concat(),
        Layer::Progress => progress_rows(world),
        Layer::Rooms => room_rows(world),
        Layer::Ice => ice_rows(world),
        Layer::Inventory => inventory_rows(&world.perception()),
        Layer::Equipment => equipment_rows(&world.perception()),
        Layer::Stats => stat_rows(&world.perception()),
        Layer::Skills => skill_rows(&world.perception()),
        Layer::WeaponSkills => weapon_skill_rows(&world.perception()),
        Layer::Attacks => attack_rows(&world.perception()),
        Layer::Talents => talent_rows(&world.perception()),
        Layer::Abilities => ability_rows(&world.perception()),
        Layer::Recipes => recipe_rows(&world.perception()),
        Layer::Spells => spell_rows(&world.perception()),
        Layer::Traps => trap_rows(&world.perception()),
        Layer::Ground => ground_rows(&world.perception()),
        Layer::Fire => fire_rows(&world.perception()),
        Layer::Locations => location_rows(&world.perception()),
        Layer::Quests => quest_rows(&world.perception(), code),
        Layer::Messages => (recent_messages(world, code).iter())
            .map(crate::messages::Message::display)
            .collect(),
        Layer::Story => story_rows(world),
        Layer::Companion => kept_rows(&world.perception(), Kept::Companion),
        Layer::Familiar => kept_rows(&world.perception(), Kept::Familiar),
        _ => {
            let view = world.perception();
            rows(view.level, view.focus(), |p| {
                perceived_glyph(&view, layer, p)
            })
        }
    }
}

/// One-line summary used as the dump header; under the open sky it names the weather (and the
/// weather coming, `then rain`, for a Weather-wise player; `snowing` while it snows, and the snow
/// on open ground, `snow 120mm`), and it has the temperature where the
/// player is (and `dazzled` while strong light dazzles them, `averted` while they avert their
/// eyes from a gaze).
fn summary(world: &World) -> String {
    let view = world.perception();
    // Spelled as in the JSON dump (`heavy_rain`).
    let spelled = |w: Weather| serde_json::to_value(w).ok()?.as_str().map(str::to_string);
    // While it snows, `snowing`; with snow on the ground, its depth (`snow 120mm`).
    let snowing = if view.snows() { " snowing" } else { "" };
    let pack = (view.snow_pack().filter(|&mm| mm > 0))
        .map(|mm| format!(" snow {mm}mm"))
        .unwrap_or_default();
    let weather = (view.weather())
        .and_then(spelled)
        .map(|w| format!(" weather {w}{snowing}{pack}"))
        .unwrap_or_default();
    let temperature = view.temperature();
    let (hp, max) = view.own_hp();
    let (mp, max_mp) = view.own_mana();
    // The shield beside the hit points, as the status bar shows it.
    let shield = view
        .own_shield()
        .map_or(String::new(), |s| format!(" shield {s}"));
    // The resources the player holds, as the status bar shows them.
    let resources: String = (view.own_resources().iter())
        .map(|r| {
            let id = &view.content().resource(r.resource).id;
            format!(" {id} {}/{}", r.value, r.max)
        })
        .collect();
    // How the run ended: by death, or by an ending (its row's id); else the ending offered here.
    let dead = match (world.death(), world.ending(), view.departure()) {
        (Some(_), ..) => " dead".to_string(),
        (None, Some(e), _) => format!(" ended {}", e.id),
        (None, None, Some(e)) => format!(" departure {}", e.id),
        (None, None, None) => String::new(),
    };
    // As the status bar shows it: only when it is not Not hungry.
    let hunger = (view.own_hunger())
        .filter(|h| *h != Hunger::NotHungry)
        .map_or(String::new(), |h| format!(" hunger {}", h.id()));
    let dazzled = if view.dazzled() { " dazzled" } else { "" };
    // Averted eyes (`world/creatures/avert.rs`), as the status bar shows them.
    let averted = if view.averted() { " averted" } else { "" };
    // The allies with the player: on the level or in the retinue.
    let allies = match view.allies_with() {
        0 => String::new(),
        n => format!(" allies {n}"),
    };
    // An overworld encounter to answer.
    let encounter = view.encounter().map_or(String::new(), |e| {
        let choices: Vec<&str> = e.choices.iter().map(|c| c.id()).collect();
        let name = crate::messages::english_arg(world.content(), &e.name, "bare");
        format!(" encounter pending: {name} ({})", choices.join(", "))
    });
    format!(
        "turn {} time {} level {} viewer {} hp {hp}/{max}{shield} mp {mp}/{max_mp}{resources}{dead}{hunger}{dazzled}{averted}{allies}{encounter}{weather} \
         temperature {temperature} hash {:016x}",
        world.turn(),
        world.time(),
        view.level_id(),
        view.viewer(),
        world.state_hash()
    )
}

/// Plain-text dump: a header line, then each requested layer under a `== name ==` heading.
/// Dev-only layers are headed like `== truth (DEV ONLY: ground truth) ==`.
pub fn ascii(world: &World, layers: &[Layer]) -> String {
    ascii_in(world, layers, "en")
}

/// [`ascii`] with the logged words in the language `code` ([`layer_rows_in`]).
pub fn ascii_in(world: &World, layers: &[Layer], code: &str) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", summary(world));
    for &layer in layers {
        let note = if layer.is_dev_only() {
            " (DEV ONLY: ground truth)"
        } else {
            ""
        };
        let _ = writeln!(out, "== {}{note} ==", layer.name());
        for row in layer_rows_in(world, layer, code) {
            let _ = writeln!(out, "{row}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::Skills;
    use crate::stats::{Stat, Stats};
    use crate::test_support::{actor_at, born_under, run, scene};
    use crate::weapon_skills::WeaponSkills;

    /// Walks north out of the start room and through the first door, then along the corridor.
    const SHOWCASE_RUN: &str = "move:N move:N move:N move:N move:N move:N move:E move:E";

    fn showcase() -> World {
        let content = crate::test_support::builtin();
        World::new(content, "showcase", None).expect("world")
    }

    /// A dump with its state hash redacted, for the insta snapshots: the hash covers every
    /// field of the state and changes with any content or rules change, so leaving it in would
    /// churn the snapshots on every feature (determinism is `replay.rs`'s tests' job).
    fn snapshot(world: &World, layers: &[Layer]) -> String {
        let text = ascii(world, layers);
        let (header, rest) = text.split_once('\n').expect("a header line");
        let (before, hash) = header.rsplit_once(" hash ").expect("a hash in the header");
        assert_eq!(hash.len(), 16, "{header}");
        format!("{before} hash [redacted]\n{rest}")
    }

    /// The player's row says what their body weighs (`crate::body`), not their type's weight.
    #[test]
    fn the_players_row_shows_their_bodys_mass() {
        let spec = "dwarf,warrior".parse().expect("a character");
        let content = crate::test_support::builtin();
        let world =
            World::with_character(content.clone(), "showcase", None, Some(&spec)).expect("world");
        let me = world.state().player();
        let mass = crate::body::of(&content, world.character().expect("a character"), me);
        let row = (actors::actor_rows(&world).into_iter())
            .find(|r| r.contains("player"))
            .expect("the player's row");
        let want = format!("(base {} +", crate::object::format_weight(mass));
        assert!(row.contains(&want), "{want} not in {row}");
    }

    #[test]
    fn parses_layer_lists() {
        assert_eq!(
            parse_layers("view, fov,truth"),
            Ok(vec![Layer::View, Layer::Fov, Layer::Truth])
        );
        assert_eq!(parse_layers("light"), Ok(vec![Layer::Light]));
        assert!(parse_layers("view,lights").is_err());
    }

    #[test]
    fn view_hides_unseen_actors_that_truth_shows() {
        let world = (scene("#######\n#@k#k.#\n#######"))
            .legend('k', "creature = \"kobold\"")
            .world();
        let shown = |layer| layer_rows(&world, layer)[1].clone();
        assert_eq!(shown(Layer::Truth), "#@k#k⋅#");
        assert_eq!(shown(Layer::View).trim_end(), "#@k#");
    }

    /// A human warrior beside a closed door with a shaman in sight, their name, birth, sign, and
    /// scores and both's skills set by hand.
    fn known() -> World {
        let mut w = (scene("#####\n#k@+#\n#####"))
            .legend('k', "creature = \"kobold+shaman\"")
            .legend('+', "terrain = \"door_closed\"")
            .character("human,warrior")
            .world();
        let content = w.content().clone();
        let skill = |id: &str| content.skill_id(id).expect(id);
        let weapon = |id: &str| content.weapon_skills().id(id).expect(id);
        let kobold = actor_at(&w, 1, 1);
        let state = w.state_mut();
        let who = state.character.as_mut().expect("a character");
        who.name = "Ada".into();
        who.born = crate::character::BirthDate {
            year: 1410,
            month: 5,
            day: 29,
        };
        let mut both = [state.player, kobold].map(|id| (id, Skills::default()));
        for (id, value) in [("open_lock", 17), ("bluff", 11), ("listen", 7)] {
            both[0].1.add(skill(id), value);
        }
        both[1].1.add(skill("spellcraft"), 25);
        for (id, skills) in both {
            let actor = state.actors.get_mut(&id).expect("actor");
            actor.weapon_skills = WeaponSkills::from_values([(weapon("daggers"), 20)]);
            actor.weapon_skills.add_marks(weapon("daggers"), 102);
            let mut inputs = actor.edit(&content);
            inputs.stats = Stats::default();
            inputs.stats.gift(Stat::Dexterity, 3);
            inputs.skills = skills;
        }
        let sign = crate::content::Sign {
            animal: "basilisk".into(),
            element: "water".into(),
        };
        born_under(&mut w, Some(sign));
        run(&mut w, "wait");
        w
    }

    /// The player's own numbers show in their layers and the JSON, trained skills only; a
    /// creature's in the dev layer alone. Marks show as a share of the most, 255.
    #[test]
    fn the_players_numbers_show_and_a_creatures_in_the_dev_layer_alone() {
        let mut w = known();
        let stats = [
            "Name Ada",
            "Race Human",
            "Class Warrior",
            "Age 34",
            "Born 29 Greenleaf 1410",
            "Sign Water Basilisk",
            "Strength 10",
            "Dexterity 13",
            "Toughness 10",
            "Intelligence 10",
            "Willpower 10",
            "Presence 10",
            "Alignment Neutral",
        ];
        assert_eq!(layer_rows(&w, Layer::Stats), stats);
        assert_eq!(
            layer_rows(&w, Layer::Skills),
            ["Bluff 11", "Listen 7", "Open lock 17"]
        );
        assert_eq!(
            layer_rows(&w, Layer::WeaponSkills),
            ["Daggers and knives 20 (40%)"]
        );
        let actors = layer_rows(&w, Layer::Actors);
        let row = |who: &str| actors.iter().find(|r| r.contains(who)).expect(who);
        for (who, skills, more) in [
            (" player ", "bluff 11 (marks 0), listen 7", "(not_hungry)"),
            (
                " kobold+shaman ",
                "spellcraft 25 (marks 0)",
                "alignment evil",
            ),
        ] {
            let row = row(who);
            assert!(
                row.contains("weapon skills daggers 20 (marks 102)"),
                "{row}"
            );
            assert!(row.contains(more), "{row}");
            assert!(
                row.contains(" Dx 13/13 ") && row.contains(&format!("; skills {skills}")),
                "{row}"
            );
        }
        let own = [
            Layer::Stats,
            Layer::Skills,
            Layer::WeaponSkills,
            Layer::Abilities,
        ];
        assert!(Layer::Actors.is_dev_only() && !own.iter().any(|l| l.is_dev_only()));
        assert!(!ascii(&w, &own).contains("pellcraft"));
        let value = json(&w, &[], false);
        assert_eq!(
            value["character"],
            json!({ "name": "Ada", "race": "human", "class": "warrior", "age": 34,
                    "born": { "year": 1410, "month": 5, "day": 29 },
                    "sign": { "animal": "basilisk", "element": "water" } })
        );
        assert_eq!(
            value["stats"],
            json!({ "strength": 10, "dexterity": 13, "toughness": 10, "intelligence": 10,
                    "willpower": 10, "presence": 10 })
        );
        assert_eq!(
            value["skills"],
            json!({ "bluff": 11, "listen": 7, "open_lock": 17 })
        );
        let daggers = &value["weapon_skills"]["daggers"];
        assert_eq!(
            (&daggers["value"], &daggers["progress"]),
            (&json!(20), &json!(40))
        );
        assert!(value["weapon_skills"]["bows"].is_null(), "not held");
        assert_eq!(value["styles_in_use"], json!([]));
        // The faith's rows come with one taken up.
        crate::test_support::profess(&mut w, "mynster");
        let rows = layer_rows(&w, Layer::Stats);
        for row in ["Faith the Mynster", "Standing heard"] {
            assert!(rows.contains(&row.to_string()), "{row}: {rows:?}");
        }
    }

    #[test]
    fn json_has_documented_fields() {
        let world = known();
        let value = json(&world, &[Layer::View, Layer::Fov], true);
        assert_eq!(value["turn"], 1);
        assert_eq!(value["time"]["text"], world.time().to_string());
        assert_eq!(value["time"]["month_name"], "Darkening");
        assert_eq!(value["level"], "scene");
        assert_eq!(value["layers"]["fov"].as_array().map(Vec::len), Some(3));
        assert!(value["layers"].get("memory").is_none());
        assert_eq!(value["state"]["turn"], 1);
        assert!(value["room"].is_null(), "not in a special room");
        assert!(value["shop"].is_null(), "not in a shop");
        assert_eq!(value["seen_actors"][0]["kind"], "player");
        assert!(json(&world, &[], false).get("state").is_none());
    }

    #[test]
    fn showcase_snapshots() {
        let mut world = showcase();
        let layers = [Layer::View, Layer::Fov];
        insta::assert_snapshot!("showcase_start", snapshot(&world, &layers));
        run(&mut world, &SHOWCASE_RUN[..SHOWCASE_RUN.len() / 2]);
        insta::assert_snapshot!("showcase_mid", snapshot(&world, &layers));
        let mut world = showcase();
        run(&mut world, SHOWCASE_RUN);
        insta::assert_snapshot!(
            "showcase_end",
            snapshot(&world, &[Layer::View, Layer::Memory])
        );
    }

    /// Each ability with what it asks for, or why it cannot be used: beside a door they are
    /// trained to listen at and to pick, and before anyone is robbed or a god is had.
    #[test]
    fn abilities_show_what_the_player_can_do_and_why_not() {
        let mut world = known();
        crate::test_support::trained(&mut world, "disable_device", Some(10));
        let rows = layer_rows(&world, Layer::Abilities);
        let value = json(&world, &[], false);
        let listed = value["abilities"].as_array().expect("abilities");
        for (row, id, source, aim, unavailable) in [
            (
                "Listen at a door (skill): a direction",
                "listen",
                "skill",
                "a direction",
                None,
            ),
            (
                "Pick lock (skill): a direction",
                "pick_lock",
                "skill",
                "a direction",
                None,
            ),
            (
                "Throw your voice (skill): a cell",
                "throw_voice",
                "skill",
                "a cell",
                None,
            ),
            (
                "Disarm a trap (skill): no known trap beside you",
                "disarm",
                "skill",
                "a direction",
                Some("no_target:trap"),
            ),
        ] {
            assert!(rows.iter().any(|r| r == row), "{row}: {rows:#?}");
            let own = json!({"id": id, "source": source, "aim": aim, "unavailable": unavailable});
            assert!(listed.contains(&own), "{own}: {listed:#?}");
        }
        for row in [
            "Transfixing stare (sign): a cell",
            "Pray (faith): you have no god yet",
            "Rig a trap (skill): a rig and a direction",
            "Salvage (skill): an item you carry",
        ] {
            assert!(rows.contains(&row.to_string()), "{row}: {rows:#?}");
        }
    }

    #[test]
    fn light_digits_are_tenths_of_full_light() {
        let light = |rgb: [u16; 3], uv: u16| PerceivedLight {
            rgb,
            uv,
            darkvision: false,
            dist2: 0,
        };
        assert_eq!(light_digit(light([0, 0, 0], 0)), '0');
        assert_eq!(light_digit(light([25, 25, 25], 0)), '0');
        assert_eq!(light_digit(light([26, 26, 26], 0)), '1');
        assert_eq!(light_digit(light([128, 128, 128], 0)), '5');
        assert_eq!(light_digit(light([255, 255, 255], 0)), '9');
        assert_eq!(light_digit(light([900, 900, 900], 0)), '9');
        assert_eq!(
            light_digit(light([0, 0, 0], 128)),
            '5',
            "perceived UV counts"
        );
    }

    #[test]
    fn light_layer_shows_visible_cells_only() {
        let world = showcase();
        insta::assert_snapshot!("showcase_light", snapshot(&world, &[Layer::Light]));
        let rows = layer_rows(&world, Layer::Light);
        let fov = layer_rows(&world, Layer::Fov);
        for (light, fov) in rows.iter().zip(&fov) {
            assert_eq!(light.len(), fov.len());
            for (l, f) in light.chars().zip(fov.chars()) {
                assert_eq!(l.is_ascii_digit(), f == '*');
            }
        }
    }

    /// On a chunked level a map layer prints focus (`docs/design/continuous-world.md` §6.1): the
    /// 3 × 3 chunks around the player's, headed by its window, not the world-sized level.
    #[test]
    fn a_map_layer_on_a_chunked_level_prints_the_focus_window() {
        use crate::chunk::{CHUNK, Chunk};
        let anchor = Chunk::new(14, 27);
        let chunks: Vec<Chunk> = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| Chunk::new(anchor.x + dx, anchor.y + dy)))
            .collect();
        let level = crate::test_support::chunked_world(&chunks);
        let o = anchor.origin();
        let w = crate::test_support::on_chunked_world(level, Pos::new(o.x + 60, o.y + 60));
        let rows = layer_rows(&w, Layer::Memory);
        let (min, max) = (Chunk::new(13, 26).origin(), Chunk::new(16, 29).origin());
        let window = format!("window {min} to {}", Pos::new(max.x - 1, max.y - 1));
        assert_eq!(rows[0], window);
        assert_eq!(rows.len(), 1 + 3 * CHUNK as usize);
        assert!(rows.iter().all(|r| r.chars().count() <= 3 * CHUNK as usize));
    }
}
