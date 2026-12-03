//! The particle table's tests: the files, the limits as the file gives them, `then` chains, and
//! placements; then the built-in content. Each shape and range of a kind is tested in `kind.rs`,
//! the limits file in `limits.rs`, the reach in `reach.rs`.

use super::limits::tests::SHIPPED;
use super::placement::Host;
use super::*;
use crate::content::{Content, ContentError, ContentFiles, LevelKind};
use crate::weather::Weather;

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
    files.insert("data/particles/limits.toml", &limits_file(limits));
    files.insert("data/particles/test.toml", text);
    files
}

/// The particle table of `text` under the shipped limits.
pub(in crate::content) fn table(text: &str) -> Result<Particles, ContentError> {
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
    let mut placement: Placement =
        toml::from_str(&format!("kind = \"{kind}\"\n{rest}")).map_err(|e| e.to_string())?;
    table.place(&mut placement, host).map(|()| placement)
}

const TERRAIN: Host = Host::Terrain { flows: false };

#[test]
fn the_table_is_read_from_every_file_and_errors_name_theirs() {
    let mut set = files(SHIPPED, &kind("spark", "rate = 2"));
    set.insert("data/particles/water.toml", &kind("splash", "count = 5"));
    let table = load(&set).expect("valid");
    let ids: Vec<&str> = table.kinds().iter().map(|k| k.id.as_str()).collect();
    assert_eq!(ids, ["spark", "splash"], "in path order");
    assert_eq!(table.kind_id("splash"), Some(ParticleKindId(1)));
    assert_eq!(table.kind(ParticleKindId(1)).count, 5);
    assert_eq!(table.kind_id("foam"), None);
    // A second kind of the same id names both files.
    set.insert("data/particles/zz.toml", &kind("spark", "rate = 1"));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/particles/zz.toml");
    assert_eq!(
        err.message,
        "duplicate particle id `spark` (also in data/particles/test.toml)"
    );
    // A kind's own mistake names its file and its id.
    set.insert(
        "data/particles/zz.toml",
        &kind("bad", "rate = 1\ngravity = 99"),
    );
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/particles/zz.toml");
    assert_eq!(
        err.message,
        "particle `bad`: `gravity` is 99: it goes from -64 to 64"
    );
    set.insert("data/particles/zz.toml", "[[spark]]\nid = \"x\"\n");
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
    set.insert("data/particles/fire.toml", &kind("spark", "rate = 2"));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/particles/fire.toml");
    assert_eq!(
        err.message,
        "particle kinds are checked against the limits file: `[limits]` is missing \
         (data/particles/limits.toml)"
    );
    set.insert("data/particles/limits.toml", &limits_file(SHIPPED));
    assert!(load(&set).is_ok());
    set.insert("data/particles/more.toml", &limits_file(SHIPPED));
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/particles/more.toml");
    assert_eq!(
        err.message,
        "`[limits]` is set twice (also in data/particles/limits.toml)"
    );
    // The limits file's own mistake names it.
    let err = table_with("margin = 4", "margin = 40", "").unwrap_err();
    assert_eq!(err.file, "data/particles/limits.toml");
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
    assert_eq!(err.file, "data/particles/limits.toml");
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
        "particle `drip`: `then` names no particle kind `ring`"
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
        "particle kinds form a cycle: a → a (defined in data/particles/test.toml)"
    );
    // A cycle of two.
    let two = kind("a", "count = 1\nthen = \"b\"") + &kind("b", "count = 1\nthen = \"a\"");
    assert_eq!(
        refused(&two),
        "particle kinds form a cycle: a → b → a (defined in data/particles/test.toml)"
    );
    // The design's firework, its smoke naming the shell: every kind of it in order, and the
    // files that define them.
    let shell = kind("firework_shell", "count = 1\nthen = \"firework_spark\"");
    let rest = kind("firework_spark", "count = 4\nthen = \"firework_ember\"")
        + &kind("firework_ember", "count = 2\nthen = \"firework_smoke\"")
        + &kind("firework_smoke", "count = 1\nthen = \"firework_shell\"");
    let mut set = files(SHIPPED, &shell);
    set.insert("data/particles/zz.toml", &rest);
    let err = load(&set).unwrap_err();
    assert_eq!(err.file, "data/particles/test.toml");
    assert_eq!(
        err.message,
        "particle kinds form a cycle: firework_shell → firework_spark → firework_ember → \
         firework_smoke → firework_shell (defined in data/particles/test.toml, \
         data/particles/zz.toml)"
    );
    // A kind that only leads into a cycle is not part of it.
    let tail = kind("lead", "rate = 1\nthen = \"a\"") + &two;
    assert_eq!(
        refused(&tail),
        "particle kinds form a cycle: a → b → a (defined in data/particles/test.toml)"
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
    assert_eq!(refused(&placed), format!("placement: {err}"));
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
    assert_eq!(step.tint, Some(crate::color::Rgb::new(0xc8, 0x90, 0xff)));
    assert_eq!(step.density, 0.4);

    assert_eq!(
        at("dust", "", TERRAIN).unwrap_err(),
        "no particle kind `dust`"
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
            "`sparks`: `obstacle` placements need a `flow` animation (running water)",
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
            "`sparks`: a `[[placement]]` of its own is `field`, `creatures`, or `cast`: \
             `ambient` is written on the thing that emits",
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
        at("puff", "on = \"cast\"\ntag = \"mage\"", Host::Free),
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
fn placements_of_their_own_load_with_the_table() {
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
        "placement: `mote`: a `[[placement]]` of its own is `field`, `creatures`, or `cast`: \
         `ambient` is written on the thing that emits"
    );
    assert_eq!(
        refused("[[placement]]\nkind = \"mote\"\non = \"field\"\n"),
        "placement: no particle kind `mote`"
    );
}

/// The built-in files with `text` as one more particle file.
fn builtin_with(text: &str) -> Result<Content, ContentError> {
    let mut files = ContentFiles::builtin();
    files.insert("data/particles/zz_test.toml", text);
    Content::load(&files)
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
    let content = builtin_with(&extra("tall_grass", "kobold")).expect("they exist");
    let masks = content.particles().masks();
    let mask = (masks.iter().find(|m| m.id == "grass")).expect("the test's mask");
    assert_eq!(
        mask.terrain,
        [
            content.terrain_id("grass").unwrap(),
            content.terrain_id("tall_grass").unwrap()
        ]
    );
    let err = builtin_with(&extra("lawn", "kobold")).unwrap_err();
    assert_eq!(err.file, "data/particles/zz_test.toml");
    assert_eq!(err.message, "mask `grass`: no terrain `lawn`");
    let err = builtin_with(&extra("tall_grass", "koboldd")).unwrap_err();
    assert_eq!(err.file, "data/particles/zz_test.toml");
    assert_eq!(
        err.message,
        "placement: `zz_breath`: no creature has the tag `koboldd`"
    );
}

#[test]
fn every_builtin_kind_and_placement_loads() {
    let content = crate::test_support::CONTENT.clone();
    let table = content.particles();
    // The title scene's kinds (`data/particles/title.toml`) and the death scene's embers
    // (`data/particles/death.toml`) are placed by their own file (`data/title.toml`) and were
    // never inline emitters.
    let scene = content.title().expect("the title scene");
    let title: Vec<ParticleKindId> = (scene.fields.iter().map(|f| f.kind))
        .chain(scene.emitters.iter().map(|e| e.kind))
        .chain(scene.death.iter().flat_map(|d| [d.embers, d.ash_flakes]))
        .collect();
    // Made after the migration, so not bound by its rules: the overworld's ash and Fyrbeorg
    // (#2290; `volcano_smoke` was an inline emitter, retuned there), the drips (#2268), the
    // fireflies (#2258), the motes in the light (#2258), and gathering mana (#2258).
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
        table.kinds().len(),
        65,
        "49 from the inline emitters, the missile's puff, the title scene's four, three of #2290, \
         the breath, the drip with its ring, the fireflies, the motes, gathering mana, and the \
         death scene's embers and ash"
    );
    assert_eq!(
        *table.limits(),
        ParticleLimits::default(),
        "the shipped limits"
    );
    // The fireflies' grass and bushes.
    let [meadow] = table.masks() else {
        panic!("one mask: {:?}", table.masks());
    };
    assert_eq!(meadow.id, "meadow");
    // The placements of their own: the ash on the overworld, the breath in the cold on the
    // creatures that breathe, the drips into still water under a dungeon's ceiling, the
    // fireflies on a mild night, the mana a seen caster gathers, and the motes in the light
    // under a roof and in a dungeon.
    let [ash, breath, drips, fireflies, mana, roofed, dungeon] = table.placements() else {
        panic!("seven placements: {:?}", table.placements());
    };
    assert_eq!(table.kind(mana.kind).id, "gathering_mana");
    assert_eq!(mana.on, ParticleTrigger::Cast);
    assert_eq!(table.kind(fireflies.kind).id, "firefly");
    assert_eq!(fireflies.on, ParticleTrigger::Field);
    for motes in [roofed, dungeon] {
        assert_eq!(motes.name, "light_motes");
        assert_eq!(motes.on, ParticleTrigger::Field);
        assert!(motes.spawn.contains(MaskSet::GROUND));
        assert!(
            motes
                .when
                .light
                .and_then(|l| l.min)
                .is_some_and(|min| min >= 1.0)
        );
    }
    assert!(roofed.spawn.contains(MaskSet::ROOFED));
    assert_eq!(ash.name, "ash_fall");
    assert_eq!(ash.on, ParticleTrigger::Field);
    assert_eq!(
        (drips.on, drips.spawn),
        (ParticleTrigger::Field, MaskSet::STILL_WATER)
    );
    assert_eq!(drips.when.level, Some(vec![LevelKind::Dungeon]));
    // The one built-in chain: a drop, then its ring.
    let chain: Vec<&str> = (table.chain(drips.kind).into_iter())
        .map(|k| table.kind(k).id.as_str())
        .collect();
    assert_eq!(chain, ["drip", "drip_ring"]);
    assert_eq!(breath.on, ParticleTrigger::Creatures);
    assert_eq!(table.kind(breath.kind).id, "breath");
    assert_eq!(breath.tag.as_deref(), Some("breathing"));
    for (i, kind) in table.kinds().iter().enumerate() {
        // The migration wrote the old code's hidden rule out: a life of 70 % to 100 %.
        let [min, max] = kind.life;
        assert!(
            title.contains(&ParticleKindId(i as u16))
                || new(&kind.id)
                || (min - 0.7 * max).abs() < 1e-5,
            "{}: {:?}",
            kind.id,
            kind.life
        );
        // Fields no built-in kind sets yet, but `shade` on #2290's and the spiral of gathering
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
        let glyphs = content.glyphs();
        assert!(
            kind.glyphs.chars().all(|c| glyphs.contains(&c)),
            "{}",
            kind.id
        );
    }
    // Every placement resolved to the kind it names, at full density, and every kind but the
    // puff is placed, or follows one that is.
    let terrain = content.terrain_defs().iter().flat_map(|t| &t.particles);
    let creatures = content.creature_defs().iter().flat_map(|c| &c.particles);
    let objects = content.object_defs().iter().flat_map(|o| &o.particles);
    let effects = content.effects().iter().flat_map(|e| &e.particles);
    let weather = (Weather::ALL.into_iter()).flat_map(|w| &content.climate().def(w).particles);
    let placed: Vec<&Placement> = (terrain.chain(creatures).chain(objects))
        .chain(effects)
        .chain(weather)
        .collect();
    assert_eq!(
        placed.len(),
        57,
        "one for each inline emitter there was, and Fyrbeorg's glow and sparks"
    );
    for p in &placed {
        assert_eq!(table.kind(p.kind).id, p.name);
        assert_eq!((p.density, p.tint), (1.0, None), "{}", p.name);
    }
    let puff = content.ids().missile_puff.expect("the engine names it");
    assert_eq!(table.kind(puff).id, "missile_puff");
    for (i, kind) in table.kinds().iter().enumerate() {
        let id = ParticleKindId(i as u16);
        assert!(
            id == puff
                || title.contains(&id)
                || placed.iter().any(|p| p.kind == id)
                || table.placements().iter().any(|p| p.kind == id)
                || table.kinds().iter().any(|k| k.then == Some(id)),
            "{} is placed",
            kind.id
        );
    }
    // The copies are folded: one splash for still and running water, one set of splinters.
    let on = |terrain: &str| {
        &content
            .terrain(content.terrain_id(terrain).unwrap())
            .particles
    };
    assert_eq!(on("water")[0].kind, on("running_water")[0].kind);
    assert_eq!(on("door_closed")[1].kind, on("gate_closed")[0].kind);
    assert_eq!(on("door_closed")[1].kind, on("chest_smashed")[0].kind);
    assert_eq!(on("door_closed")[0].kind, on("door_open")[0].kind);
    assert_eq!(on("burning_wood")[0].kind, on("burning_doorway")[0].kind);
    // Rain is three fields under the sky.
    let rain = &content.climate().def(Weather::Rain).particles;
    let spawns: Vec<MaskSet> = rain.iter().map(|p| p.spawn).collect();
    assert_eq!(
        spawns,
        [
            MaskSet::SKY,
            MaskSet::SKY.union(MaskSet::GROUND),
            MaskSet::SKY.union(MaskSet::STILL_WATER)
        ]
    );
    let drop = table.kind(rain[0].kind);
    assert_eq!(
        (drop.lean, drop.clip, drop.over),
        (Lean::Shear, true, MaskSet::SKY)
    );
    assert!(content.climate().def(Weather::Clear).particles.is_empty());
}

#[test]
fn the_missile_puff_is_required_and_held_to_a_placement() {
    let err = {
        let mut files = ContentFiles::builtin();
        files.edit_table("particles", |text| {
            text.replace("\"missile_puff\"", "\"puff\"")
        });
        Content::load(&files).unwrap_err()
    };
    assert_eq!(err.file, "data/particles/");
    assert_eq!(
        err.message,
        "the particle kind `missile_puff` is missing: the game's rules name it"
    );
    let err = {
        let mut files = ContentFiles::builtin();
        files.edit_table("particles", |text| {
            let puff = text.find("id = \"missile_puff\"");
            match puff {
                Some(at) => {
                    let (head, tail) = text.split_at(at);
                    format!("{head}{}", tail.replacen("count = 4", "rate = 4", 1))
                }
                None => text.to_string(),
            }
        });
        Content::load(&files).unwrap_err()
    };
    assert_eq!(
        err.message,
        "the particle kind `missile_puff` is a burst (`count`): the game sets it off where a \
         missile lands"
    );
}
