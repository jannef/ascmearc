//! The particle table's tests: the files, the limits as the file gives them, `then` chains, and
//! placements; then the built-in content. Each shape and range of a kind is tested in `kind.rs`,
//! the limits file in `limits.rs`, the reach in `reach.rs`.

use super::limits::tests::SHIPPED;
use super::placement::Host;
use super::*;
use crate::looks::Looks;
use crate::test_support::{CONTENT, LOOKS};
use ascmearc_simulation::content::{ContentError, ContentFiles};

/// A limits file holding the `[limits]` table `limits` (as `limits.rs`'s tests write it).
fn limits_file(limits: &str) -> String {
    format!(
        "[limits]\n{}",
        limits
            .replace("[quality.", "[limits.quality.")
            .replace("[detect]", "[limits.detect]")
    )
}

fn files(limits: &str, text: &str) -> ContentFiles {
    let mut files = ContentFiles::default();
    files.insert("data/looks/particles/limits.toml", &limits_file(limits));
    files.insert("data/looks/particles/test.toml", text);
    files
}

/// The particle table of `files`, on the built-in content.
fn load(files: &ContentFiles) -> Result<Particles, ContentError> {
    CONTENT.naming(|| super::load(files, &CONTENT, &LOOKS.effects))
}

/// The particle table of `text` under the shipped limits.
fn table(text: &str) -> Result<Particles, ContentError> {
    load(&files(SHIPPED, text))
}

/// The table of `text` with one line of the shipped limits changed.
fn table_with(from: &str, to: &str, text: &str) -> Result<Particles, ContentError> {
    assert!(SHIPPED.contains(from));
    load(&files(&SHIPPED.replacen(from, to, 1), text))
}

fn kind(id: &str, extra: &str) -> String {
    format!(
        "[[particle]]\nid = \"{id}\"\nglyphs = \"·\"\ncolors = [\"#ffffff\"]\nlife = 1.0\n{extra}\n"
    )
}

fn refused(text: &str) -> String {
    table(text).expect_err(text).message
}

/// What placing `kind` with `rest` on `host` says.
fn place(table: &Particles, kind: &str, rest: &str, host: Host) -> Result<Placement, String> {
    let mut placement: Placement = CONTENT
        .naming(|| {
            // The names of the kinds, as their load gives them.
            Table::new(table.kinds().iter().map(|k| ("", k.clone()))).expect("they are loaded");
            toml::from_str(&format!("kind = \"{kind}\"\n{rest}"))
        })
        .map_err(|e| e.to_string())?;
    table.place(&mut placement, host).map(|()| placement)
}

const TERRAIN: Host = Host::Terrain { flows: false };

#[test]
fn the_table_is_read_from_every_file_and_errors_name_theirs() {
    let mut set = files(SHIPPED, &kind("spark", "rate = 2"));
    set.insert(
        "data/looks/particles/water.toml",
        &kind("splash", "count = 5"),
    );
    let table = load(&set).expect("valid");
    let ids: Vec<&str> = table.kinds().iter().map(|k| k.id.as_str()).collect();
    assert_eq!(ids, ["spark", "splash"], "in path order");
    assert_eq!(table.kind_id("splash"), Some(ParticleKindId(1)));
    assert_eq!(table.kind(ParticleKindId(1)).count, 5);
    assert_eq!(table.kind_id("foam"), None);
    // A second kind of the same id names both files.
    set.insert("data/looks/particles/zz.toml", &kind("spark", "rate = 1"));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/zz.toml");
    assert_eq!(
        err.message,
        "duplicate particle kind id `spark` (also in data/looks/particles/test.toml)"
    );
    // A kind's own mistake names its file and its id.
    set.insert(
        "data/looks/particles/zz.toml",
        &kind("bad", "rate = 1\ngravity = 99"),
    );
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/zz.toml");
    assert_eq!(
        err.message,
        "particle `bad`: `gravity` is 99: it goes from -64 to 64"
    );
    set.insert("data/looks/particles/zz.toml", "[[spark]]\nid = \"x\"\n");
    assert!(
        load(&set)
            .unwrap_err()
            .message
            .contains("unknown field `spark`")
    );
    // Content with no particles has none, and the default limits.
    let empty = load(&ContentFiles::default()).expect("nothing to load");
    assert!(empty.kinds().is_empty() && empty.placements().is_empty());
    assert_eq!(*empty.limits(), ParticleLimits::default());
}

#[test]
fn kinds_need_the_limits_file_and_only_one_sets_it() {
    let mut set = ContentFiles::default();
    set.insert("data/looks/particles/fire.toml", &kind("spark", "rate = 2"));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/fire.toml");
    assert_eq!(
        err.message,
        "particle kinds are checked against the limits file: `[limits]` is missing \
         (data/looks/particles/limits.toml)"
    );
    set.insert("data/looks/particles/limits.toml", &limits_file(SHIPPED));
    assert!(load(&set).is_ok());
    set.insert("data/looks/particles/more.toml", &limits_file(SHIPPED));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/more.toml");
    assert_eq!(
        err.message,
        "`[limits]` is set twice (also in data/looks/particles/limits.toml)"
    );
    // The limits file's own mistake names it.
    let err = table_with("margin = 4", "margin = 40", "").unwrap_err();
    assert_eq!(err.file, "data/looks/particles/limits.toml");
    assert_eq!(err.message, "`[limits]`: `margin` is 40: its ceiling is 16");
}

#[test]
fn kinds_are_held_to_the_limits_as_the_file_gives_them() {
    // `rate × life` + 1 and `count` against `emitter`.
    let fast = kind("fast", "rate = 1100");
    assert_eq!(
        refused(&fast),
        "particle `fast`: `rate` × `life` keeps 1101 particles an emitter: the limit `emitter` \
         is 1024"
    );
    let many = kind("many", "count = 2000");
    assert_eq!(
        refused(&many),
        "particle `many`: its `count` is 2000 particles an emitter: the limit `emitter` is 1024"
    );
    // Never against a number in the code: a file that allows more loads them.
    for text in [&fast, &many] {
        assert!(table_with("emitter = 1024", "emitter = 4096", text).is_ok());
    }
    assert!(table(&kind("most", "count = 1024")).is_ok(), "at the limit");
    // The number of kinds against `kinds`.
    let three = kind("a", "rate = 1") + &kind("b", "rate = 1") + &kind("c", "rate = 1");
    let err = table_with("kinds = 1024", "kinds = 2", &three).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/limits.toml");
    assert_eq!(
        err.message,
        "the content has 3 particle kinds: the limit `kinds` is 2"
    );
    assert!(table_with("kinds = 1024", "kinds = 3", &three).is_ok());
}

#[test]
fn the_content_has_at_most_eight_masks_of_its_own() {
    let mask = |id: &str| format!("[[mask]]\nid = \"{id}\"\nterrain = [\"grass\"]\n");
    let eight: String = (0..8).map(|i| mask(&format!("m{i}"))).collect();
    let text = format!(
        "{eight}{}",
        kind("fly", "rate = 1\nover = [\"sky\", \"m7\"]")
    );
    let table = table(&text).expect("eight masks");
    assert_eq!(table.masks().len(), 8);
    assert_eq!(
        table.kinds()[0].over,
        MaskSet::SKY.union(MaskSet::content(7))
    );
    assert_eq!(
        refused(&format!("{eight}{}", mask("m8"))),
        "mask `m8`: the content has at most 8 masks of its own"
    );
    assert_eq!(
        refused(&format!("{}{}", mask("grass"), mask("grass"))),
        "duplicate mask id `grass`"
    );
    assert_eq!(
        refused(&mask("roofed")),
        "mask `roofed`: the game has a mask of that name"
    );
    assert_eq!(
        refused(&kind("fly", "rate = 1\nover = [\"moss\"]")),
        "particle `fly`: `over`: no mask `moss`"
    );
}

#[test]
fn then_names_a_burst_of_one_to_four() {
    let drip = kind("drip", "rate = 0.5\nthen = \"ring\"");
    let table = table(&(drip.clone() + &kind("ring", "count = 1"))).expect("a drop, then its ring");
    assert_eq!(table.kinds()[0].then, table.kind_id("ring"));
    assert_eq!(
        table.chain(ParticleKindId(0)),
        [ParticleKindId(0), ParticleKindId(1)]
    );
    assert!(self::table(&(drip.clone() + &kind("ring", "count = 4"))).is_ok());
    assert_eq!(
        refused(&drip),
        "TOML parse error at line 7, column 8\n  |\n7 | then = \"ring\"\n  |        ^^^^^^\nunknown particle kind `ring`\n"
    );
    for extra in ["count = 5", "rate = 1"] {
        assert_eq!(
            refused(&(drip.clone() + &kind("ring", extra))),
            "particle `drip`: `then` names `ring`, which is not a burst of `count` 1 to 4"
        );
    }
}

#[test]
fn a_cycle_is_refused_naming_it_and_its_files() {
    // A kind naming itself.
    assert_eq!(
        refused(&kind("a", "count = 1\nthen = \"a\"")),
        "particle kinds form a cycle: a → a (defined in data/looks/particles/test.toml)"
    );
    // A cycle of two.
    let two = kind("a", "count = 1\nthen = \"b\"") + &kind("b", "count = 1\nthen = \"a\"");
    assert_eq!(
        refused(&two),
        "particle kinds form a cycle: a → b → a (defined in data/looks/particles/test.toml)"
    );
    // The design's firework, its smoke naming the shell: every kind of it in order, and the
    // files that define them.
    let shell = kind("firework_shell", "count = 1\nthen = \"firework_spark\"");
    let rest = kind("firework_spark", "count = 4\nthen = \"firework_ember\"")
        + &kind("firework_ember", "count = 2\nthen = \"firework_smoke\"")
        + &kind("firework_smoke", "count = 1\nthen = \"firework_shell\"");
    let mut set = files(SHIPPED, &shell);
    set.insert("data/looks/particles/zz.toml", &rest);
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/test.toml");
    assert_eq!(
        err.message,
        "particle kinds form a cycle: firework_shell → firework_spark → firework_ember → \
         firework_smoke → firework_shell (defined in data/looks/particles/test.toml, \
         data/looks/particles/zz.toml)"
    );
    // A kind that only leads into a cycle is not part of it.
    let tail = kind("lead", "rate = 1\nthen = \"a\"") + &two;
    assert_eq!(
        refused(&tail),
        "particle kinds form a cycle: a → b → a (defined in data/looks/particles/test.toml)"
    );
}

/// The design's firework (§6): a shell, four sparks, two embers a spark, a wisp an ember.
fn firework() -> String {
    kind(
        "firework_shell",
        "count = 1\nlife = 0.6\nthen = \"firework_spark\"",
    )
    .replacen("life = 1.0\n", "", 1)
        + &kind("firework_spark", "count = 4\nthen = \"firework_ember\"")
        + &kind(
            "firework_ember",
            "count = 2\nstagger = 0.1\nthen = \"firework_smoke\"",
        )
        + &kind("firework_smoke", "count = 1")
}

#[test]
fn a_chain_is_as_deep_as_the_limits_file_says() {
    // Three steps, the shipped `chain_depth`: it loads, and is placed.
    let table = table(&firework()).expect("a chain at the limit loads");
    let shell = table.kind_id("firework_shell").unwrap();
    assert_eq!(table.chain(shell).len(), 4);
    assert_eq!(
        table.chain_instances(shell),
        [1, 4, 8, 8],
        "its root slots times the product of the counts along the chain"
    );
    assert_eq!(table.check_placed(shell, false), Ok(()));
    assert!(place(&table, "firework_shell", "on = \"step\"", TERRAIN).is_ok());
    // One past it is refused where it is placed, naming the chain and the limit.
    let deep = kind("mortar", "count = 1\nthen = \"firework_shell\"") + &firework();
    let table = self::table(&deep).expect("a kind nobody places draws nothing");
    let err = "particle kind `mortar` chains 4 steps deep (mortar → firework_shell → \
               firework_spark → firework_ember → firework_smoke): the limit `chain_depth` is 3";
    assert_eq!(
        place(&table, "mortar", "on = \"step\"", TERRAIN).unwrap_err(),
        err
    );
    // The same chain from its second kind is within it.
    assert!(place(&table, "firework_shell", "on = \"step\"", TERRAIN).is_ok());
    // A placement of its own is checked as the table loads.
    let placed = format!("{deep}[[placement]]\nkind = \"mortar\"\non = \"cast\"\n");
    assert_eq!(refused(&placed), format!("line 36: placement: {err}"));
    // Against the file's number, not the code's.
    assert!(table_with("chain_depth = 3", "chain_depth = 4", &placed).is_ok());
    let err = table_with("chain_depth = 3", "chain_depth = 2", &firework())
        .map(|t| place(&t, "firework_shell", "on = \"step\"", TERRAIN))
        .expect("loads")
        .unwrap_err();
    assert!(err.contains("chains 3 steps deep") && err.ends_with("`chain_depth` is 2"));
}

#[test]
fn the_whole_tree_of_a_placed_kind_is_within_the_emitter_limit() {
    // A continuous root: each level's slots are the root slots whose particles of that level
    // could be alive, `rate ×` the lives (and staggers) down to it, and one.
    let drips =
        kind("drip", "rate = 0.5\nthen = \"ring\"") + &kind("ring", "count = 3\nstagger = 1");
    let table = table(&drips).expect("valid");
    assert_eq!(table.chain_instances(ParticleKindId(0)), [2, 3 * 3]);
    // 301 slots by itself; with four follow-ups a particle, 301 + 601 × 4.
    let wide = kind("root", "rate = 300\nthen = \"leaf\"") + &kind("leaf", "count = 4");
    let table = self::table(&wide).expect("each kind by itself is within the limit");
    assert_eq!(table.chain_instances(ParticleKindId(0)), [301, 2404]);
    assert_eq!(
        place(&table, "root", "", TERRAIN).unwrap_err(),
        "particle kind `root` needs 2705 particles an emitter with its `then` chain (root → \
         leaf): the limit `emitter` is 1024"
    );
    let table = table_with("emitter = 1024", "emitter = 2705", &wide).expect("valid");
    assert!(place(&table, "root", "", TERRAIN).is_ok(), "at the limit");
}

#[test]
fn a_field_kind_keeps_to_its_slots_and_the_margin() {
    let field = "on = \"field\"\nwhere = [\"sky\"]";
    let text = kind("drop", "rate = 0.9")
        + &kind("dense", "rate = 4")
        + &kind("parent", "rate = 1\nthen = \"four\"")
        + &kind("four", "count = 4")
        + &kind("far", "rate = 1\nvelocity = [0, 5]")
        + &kind("split", "rate = 1\nvelocity = [0, 3]\nthen = \"fall\"")
        + &kind("fall", "count = 1\nvelocity = [0, 2]");
    let table = table(&text).expect("valid");
    let placed = place(&table, "drop", field, Host::Weather).expect("two slots a cell");
    assert_eq!(
        (placed.on, placed.spawn),
        (ParticleTrigger::Field, MaskSet::SKY)
    );
    assert_eq!(
        place(&table, "dense", field, Host::Weather).unwrap_err(),
        "particle kind `dense` needs 5 time slots a cell on a field: the limit `field_slots` \
         is 4"
    );
    assert!(
        place(&table, "dense", "", TERRAIN).is_ok(),
        "only on a field"
    );
    assert_eq!(
        place(&table, "parent", field, Host::Weather).unwrap_err(),
        "particle kind `parent` on a field: its follow-up `four` needs 12 particles a cell, \
         and twice the limit `field_slots` is 8"
    );
    // The reach: past the margin a particle would pop in at the view's edge.
    assert_eq!(
        place(&table, "far", field, Host::Weather).unwrap_err(),
        "particle kind `far` on a field reaches 0.00 cells across and 5.00 up or down from its \
         cell: the limit `margin` is 4"
    );
    assert!(place(&table, "far", "", TERRAIN).is_ok(), "only on a field");
    // A chain's reach is the sum of its levels'.
    assert_eq!(table.reach(table.kind_id("split").unwrap()), [0.0, 5.0]);
    assert!(
        place(&table, "split", field, Host::Weather)
            .unwrap_err()
            .contains("reaches 0.00 cells across and 5.00 up or down")
    );
    // Against the file's numbers.
    let table = table_with("margin = 4", "margin = 5", &text).expect("valid");
    assert!(place(&table, "far", field, Host::Weather).is_ok());
    let table = table_with("field_slots = 4", "field_slots = 6", &text).expect("valid");
    assert!(place(&table, "dense", field, Host::Weather).is_ok());
    assert!(place(&table, "parent", field, Host::Weather).is_ok());
}

#[test]
fn a_placement_names_what_exists_and_suits_its_host() {
    let text = kind("sparks", "rate = 2") + &kind("puff", "count = 3\nlayer = \"over\"");
    let table = table(&text).expect("valid");
    let at = |kind: &str, rest: &str, host| place(&table, kind, rest, host);
    let placed = at("sparks", "", TERRAIN).expect("ambient by default");
    assert_eq!(
        (placed.on, placed.kind),
        (ParticleTrigger::Ambient, ParticleKindId(0))
    );
    assert_eq!(
        (placed.tint, placed.density, placed.spawn),
        (None, 1.0, MaskSet::NONE)
    );
    assert_eq!(table.layer(&placed), ParticleLayer::Under);
    let flight = at("sparks", "on = \"flight\"", Host::Object).expect("a trail");
    assert_eq!(table.layer(&flight), ParticleLayer::Over, "by its trigger");
    let step = at(
        "puff",
        "on = \"step\"\ntint = \"#c890ff\"\ndensity = 0.4",
        TERRAIN,
    )
    .unwrap();
    assert_eq!(table.layer(&step), ParticleLayer::Over, "the kind's own");
    assert_eq!(
        step.tint,
        Some(ascmearc_simulation::color::Rgb::new(0xc8, 0x90, 0xff))
    );
    assert_eq!(step.density, 0.4);

    assert_eq!(
        at("dust", "", TERRAIN).unwrap_err(),
        "TOML parse error at line 1, column 8\n  |\n1 | kind = \"dust\"\n  |        ^^^^^^\nunknown particle kind `dust`\n"
    );
    // The trigger its host has.
    let flows = Host::Terrain { flows: true };
    let effect = |projectile| Host::Effect { projectile };
    assert!(at("sparks", "on = \"obstacle\"", flows).is_ok());
    assert!(at("puff", "on = \"attack\"", Host::Creature).is_ok());
    assert!(at("puff", "on = \"linger\"", effect(false)).is_ok());
    assert!(at("sparks", "on = \"flight\"", effect(true)).is_ok());
    for (rest, host, why) in [
        (
            "on = \"obstacle\"",
            TERRAIN,
            "`sparks`: `obstacle` placements need terrain that `flows`",
        ),
        (
            "on = \"attack\"",
            TERRAIN,
            "`sparks`: a terrain cannot have `attack` placements",
        ),
        (
            "on = \"field\"",
            TERRAIN,
            "`sparks`: a terrain cannot have `field` placements",
        ),
        (
            "on = \"step\"",
            Host::Creature,
            "`sparks`: a creature cannot have `step` placements",
        ),
        (
            "on = \"impact\"",
            Host::Object,
            "`sparks`: an object cannot have `impact` placements",
        ),
        (
            "on = \"flight\"",
            effect(false),
            "`sparks`: an effect has `impact` and `linger` placements, and `flight` ones with a \
             `projectile`, not `flight`",
        ),
        (
            "",
            effect(true),
            "`sparks`: an effect has `impact` and `linger` placements, and `flight` ones with a \
             `projectile`, not `ambient`",
        ),
        (
            "",
            Host::Weather,
            "`sparks`: a weather's placements are `field`, not `ambient`",
        ),
        (
            "",
            Host::Free,
            "`sparks`: a placement on nothing is `field`, `creatures`, or `cast`: `ambient` names \
             what emits it (`terrain`, `creature`, `object`, `effect`, `weather`)",
        ),
    ] {
        assert_eq!(at("sparks", rest, host).unwrap_err(), why);
    }
    // The emission its trigger needs.
    assert_eq!(
        at("sparks", "on = \"step\"", TERRAIN).unwrap_err(),
        "`sparks`: `step` needs a burst (`count`), and this kind is continuous (`rate`)"
    );
    assert_eq!(
        at("puff", "", TERRAIN).unwrap_err(),
        "`puff`: `ambient` needs a continuous kind (`rate`), and this kind is a burst (`count`)"
    );
}

#[test]
fn a_placements_own_fields_are_checked() {
    let text = kind("sparks", "rate = 2") + &kind("puff", "count = 3");
    let table = table(&text).expect("valid");
    let at = |kind: &str, rest: &str, host| place(&table, kind, rest, host).unwrap_err();
    // `where` only on a field, of masks that exist.
    assert_eq!(
        at("sparks", "where = [\"sky\"]", TERRAIN),
        "`sparks`: `where` is the cells a `field` spawns on: this is `ambient`"
    );
    assert_eq!(
        at("sparks", "on = \"field\"\nwhere = [\"moss\"]", Host::Free),
        "`sparks`: `where`: no mask `moss`"
    );
    assert_eq!(
        at("sparks", "on = \"field\"\nwhere = [\"marked\"]", Host::Free),
        "`sparks`: `where`: the mask `marked` is set by the game, not written in data"
    );
    // A field names at least one mask, so it never spawns on cells out of sight.
    let none = "`sparks`: a `field` needs a `where`: at least one mask (`[\"seen\"]` for every \
                cell in sight)";
    assert_eq!(at("sparks", "on = \"field\"", Host::Free), none);
    assert_eq!(at("sparks", "on = \"field\"\nwhere = []", Host::Free), none);
    // A tag on `creatures`, and only there.
    assert_eq!(
        at("sparks", "on = \"creatures\"", Host::Free),
        "`sparks`: `on = \"creatures\"` needs a `tag`"
    );
    assert_eq!(
        at("puff", "on = \"cast\"\ntag = \"undead\"", Host::Free),
        "`puff`: `tag` is for `on = \"creatures\"`: this is `cast`"
    );
    // A density above 0 and at most 1.
    for (density, shown) in [("0", "0"), ("1.5", "1.5"), ("-0.2", "-0.2"), ("nan", "NaN")] {
        assert_eq!(
            at("sparks", &format!("density = {density}"), TERRAIN),
            format!(
                "`sparks`: `density` is {shown}: above 0 and at most 1 (a placement that shows \
                 nothing is not written)"
            )
        );
    }
    // Conditions.
    assert_eq!(
        at("sparks", "when = { within = 0 }", TERRAIN),
        "`sparks`: `when.within` is 0: it is cells from the player, 1 or more"
    );
    assert_eq!(
        at(
            "sparks",
            "on = \"field\"\nwhere = [\"sky\"]\nwhen = { weather = [\"rain\"] }",
            Host::Weather
        ),
        "`sparks`: `when.weather`: a weather's own placements have their weather implied"
    );
    assert!(at("sparks", "colour = \"#ffffff\"", TERRAIN).contains("unknown field `colour`"));
    // The kind's limits are checked at its full rate, whatever the density.
    let dense = self::table(&kind("dense", "rate = 4")).unwrap();
    let thin = "on = \"field\"\nwhere = [\"sky\"]\ndensity = 0.1";
    assert!(
        place(&dense, "dense", thin, Host::Weather)
            .unwrap_err()
            .contains("needs 5 time slots a cell")
    );
}

#[test]
fn placements_on_nothing_load_with_the_table() {
    let text = kind("breath", "rate = 0.28\njitter = 0.3")
        + &kind("mote", "rate = 0.007")
        + &kind(
            "mana",
            "count = 5\nring = [0.8, 1.1]\nradial = -6.5\norbit = 0.5\nstagger = 0.1",
        )
        + "[[mask]]\nid = \"grass\"\nterrain = [\"grass\", \"bush\"]\n\
           [[placement]]\nkind = \"breath\"\non = \"creatures\"\ntag = \"breathing\"\n\
           when = { temperature = { max = 0 }, within = 4 }\n\
           [[placement]]\nkind = \"mote\"\non = \"field\"\nwhere = [\"roofed\", \"grass\"]\n\
           when = { light = { min = 0.9 }, sun = \"down\", level = [\"dungeon\"] }\n\
           [[placement]]\nkind = \"mana\"\non = \"cast\"\n";
    let table = table(&text).expect("the design's free placements");
    let [breath, mote, mana] = table.placements() else {
        panic!("three placements");
    };
    assert_eq!(
        (breath.on, breath.tag.as_deref()),
        (ParticleTrigger::Creatures, Some("breathing"))
    );
    assert_eq!(breath.when.within, Some(4));
    assert!(breath.when.temperature.unwrap().holds(-3.0));
    assert_eq!(mote.spawn, MaskSet::ROOFED.union(MaskSet::content(0)));
    assert_eq!(mote.when.sun, Some(Sun::Down));
    assert_eq!(
        (mana.on, mana.kind),
        (ParticleTrigger::Cast, ParticleKindId(2))
    );
    assert_eq!(
        refused(&(kind("mote", "rate = 1") + "[[placement]]\nkind = \"mote\"\n")),
        "line 7: placement: `mote`: a placement on nothing is `field`, `creatures`, or `cast`: \
         `ambient` names what emits it (`terrain`, `creature`, `object`, `effect`, `weather`)"
    );
    assert_eq!(
        refused("[[placement]]\nkind = \"mote\"\non = \"field\"\n"),
        "TOML parse error at line 2, column 8\n  |\n2 | kind = \"mote\"\n  |        ^^^^^^\nunknown particle kind `mote`\n"
    );
}

/// The built-in files with `text` as one more particle file.
fn builtin_with(text: &str) -> Result<Particles, ContentError> {
    let mut files = ascmearc_assets::files();
    files.insert("data/looks/particles/zz_test.toml", text);
    load(&files)
}

/// What a placement names is read against the content: an unknown thing is refused where it is
/// written, and so is an `on` the thing can never raise.
#[test]
fn a_placement_is_on_things_that_exist_and_raise_its_trigger() {
    let on = |rest: &str| {
        let text = kind("zz_puff", "count = 3") + &kind("zz_spark", "rate = 2");
        builtin_with(&format!("{text}[[placement]]\n{rest}\n"))
    };
    for (rest, says) in [
        (
            "kind = \"zz_spark\"\nterrain = [\"lawn\"]",
            "unknown terrain `lawn`",
        ),
        (
            "kind = \"zz_spark\"\ncreature = [\"koboldd\"]",
            "unknown creature `koboldd`",
        ),
        (
            "kind = \"zz_spark\"\nobject = [\"daggerr\"]",
            "unknown object `daggerr`",
        ),
        (
            "kind = \"zz_spark\"\neffect = [\"fire\"]",
            "unknown spell effect `fire`",
        ),
        (
            "kind = \"zz_spark\"\nweather = [\"hail\"]",
            "unknown variant `hail`",
        ),
        (
            "kind = \"zz_spark\"\nterrain = [\"grass\", \"grass\"]",
            "`grass` is listed twice",
        ),
        (
            "kind = \"zz_spark\"\non = \"obstacle\"\nterrain = [\"grass\"]",
            "`zz_spark`: `obstacle` placements need terrain that `flows`",
        ),
        (
            "kind = \"zz_puff\"\non = \"step\"\ncreature = [\"rat\"]",
            "`zz_puff`: a creature cannot have `step` placements",
        ),
        (
            "kind = \"zz_spark\"\non = \"flight\"\neffect = [\"lightning_bolt\"]",
            "`flight` ones with a `projectile`, not `flight`",
        ),
        (
            "kind = \"zz_spark\"\nsnow = true",
            "`snow` is for a placement on a `weather`",
        ),
    ] {
        let err = on(rest).expect_err(rest);
        assert_eq!(err.file, "data/looks/particles/zz_test.toml");
        assert!(err.message.contains(says), "{says}: {}", err.message);
        assert!(err.message.contains("line 1"), "{}", err.message);
    }
    // One written inline is told by its own line too.
    let inline = "placement = [{ kind = \"splash\", on = \"step\" }]\n";
    let err = builtin_with(inline).expect_err("on nothing");
    assert!(err.message.starts_with("line 1: "), "{}", err.message);
    let table = on(
        "kind = \"zz_spark\"\nterrain = [\"grass\", \"floor\"]\nweather = [\"rain\"]\n\
                    on = \"field\"\nwhere = [\"sky\"]",
    );
    assert!(table.is_err(), "a field is no terrain's");
    let table = on("kind = \"zz_spark\"\nterrain = [\"grass\", \"floor\"]").expect("both exist");
    let spark = table.kind_id("zz_spark").expect("it loaded");
    for id in ["grass", "floor"] {
        let on = table.on(Source::Terrain(CONTENT.terrain_id(id).expect(id)));
        assert_eq!(on.last().map(|p| p.kind), Some(spark), "{id}");
    }
}

#[test]
fn masks_and_tags_are_checked_against_the_world() {
    let extra = |mask: &str, tag: &str| {
        kind("zz_breath", "rate = 0.28")
            + &format!(
                "[[mask]]\nid = \"grass\"\nterrain = [\"grass\", \"{mask}\"]\n\
                 [[placement]]\nkind = \"zz_breath\"\non = \"creatures\"\ntag = \"{tag}\"\n"
            )
    };
    let table = builtin_with(&extra("tall_grass", "kobold")).expect("they exist");
    let (content, masks) = (&CONTENT, table.masks());
    let mask = (masks.iter().find(|m| m.id == "grass")).expect("the test's mask");
    assert_eq!(
        mask.terrain,
        [
            content.terrain_id("grass").unwrap(),
            content.terrain_id("tall_grass").unwrap()
        ]
    );
    let err = builtin_with(&extra("lawn", "kobold")).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/zz_test.toml");
    assert!(
        err.message.contains("unknown terrain `lawn`"),
        "{}",
        err.message
    );
    let err = builtin_with(&extra("tall_grass", "koboldd")).unwrap_err();
    assert_eq!(err.file, "data/looks/particles/zz_test.toml");
    assert!(
        err.message.contains("unknown trait `koboldd`"),
        "{}",
        err.message
    );
}

#[test]
fn every_builtin_kind_and_placement_loads() {
    let table = &LOOKS.particles;
    let glyphs: Vec<char> = LOOKS.glyphs().collect();
    // The title and the death scene's kinds are placed by the client's file
    // (`data/looks/title.toml`) and were never inline emitters.
    let title =
        |kind: &ParticleKind| kind.id.starts_with("title_") || kind.id.starts_with("death_");
    // Made after the migration, so not bound by its rules: the overworld's ash and Fyrbeorg
    // (`volcano_smoke` was an inline emitter, retuned there), the drips, the
    // fireflies, the motes in the light, and gathering mana.
    let since = [
        "ash_fall",
        "drip",
        "drip_ring",
        "firefly",
        "gathering_mana",
        "light_motes",
        "volcano_glow",
        "volcano_smoke",
        "volcano_sparks",
    ];
    let new = |id: &str| since.contains(&id);
    assert_eq!(
        *table.limits(),
        ParticleLimits::default(),
        "the shipped limits"
    );
    for kind in table.kinds() {
        // The migration wrote the old code's hidden rule out: a life of 70 % to 100 %.
        let [min, max] = kind.life;
        assert!(
            title(kind) || new(&kind.id) || (min - 0.7 * max).abs() < 1e-5,
            "{}: {:?}",
            kind.id,
            kind.life
        );
        // Fields no built-in kind sets yet, but `shade` on some and the spiral of gathering
        // mana (`ring`, `orbit`, `stagger`).
        let spiral = kind.id == "gathering_mana";
        let shade = if new(&kind.id) { 0.0 } else { kind.shade };
        let (orbit, stagger, ring) = if spiral {
            (0.0, 0.0, None)
        } else {
            (kind.orbit, kind.stagger, kind.ring)
        };
        assert_eq!((orbit, shade, stagger), (0.0, 0.0, 0.0), "{}", kind.id);
        let then = if kind.id == "drip" { None } else { kind.then };
        assert_eq!((then, ring), (None, None), "{}", kind.id);
        // Every kind's glyphs are in the atlas's set.
        assert!(
            kind.glyphs.chars().all(|c| glyphs.contains(&c)),
            "{}",
            kind.id
        );
    }
    // Every placement resolved to the kind it names, at full density, and every kind but the
    // puff is placed, or follows one that is.
    let placed: Vec<&Placement> = table.placed.values().flatten().collect();
    for p in &placed {
        assert_eq!(
            (p.density, p.tint),
            (1.0, None),
            "{}",
            table.kind(p.kind).id
        );
    }
    let puff = LOOKS.missile_puff;
    assert_eq!(table.kind(puff).id, "missile_puff");
    for (i, kind) in table.kinds().iter().enumerate() {
        let id = ParticleKindId(i as u16);
        assert!(
            id == puff
                || title(kind)
                || placed.iter().any(|p| p.kind == id)
                || table.placements().iter().any(|p| p.kind == id)
                || table.kinds().iter().any(|k| k.then == Some(id)),
            "{} is placed",
            kind.id
        );
    }
}

#[test]
fn the_missile_puff_is_required_and_held_to_a_placement() {
    let refused = |from: &str, to: &str| {
        let mut files = ascmearc_assets::files();
        files.edit_table("looks/particles", |text| {
            match text.find("id = \"missile_puff\"") {
                Some(at) => format!("{}{}", &text[..at], text[at..].replacen(from, to, 1)),
                None => text.to_string(),
            }
        });
        Looks::load(&files, &CONTENT).unwrap_err()
    };
    let err = refused("\"missile_puff\"", "\"puff\"");
    assert_eq!(err.file, "data/looks/particles/");
    assert_eq!(
        err.message,
        "the particle kind `missile_puff` is missing: the game names it"
    );
    assert_eq!(
        refused("count = 4", "rate = 4").message,
        "the particle kind `missile_puff` is a burst (`count`): the game sets it off where a \
         missile lands"
    );
}
