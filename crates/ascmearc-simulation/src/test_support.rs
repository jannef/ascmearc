//! Helpers shared by the core's tests: the built-in content, loaded once per test binary,
//! action text applied, and the message log read back; a test's own place and content
//! ([`scene`]), the actors' pokes and readers (`world/test_actors.rs`), casters
//! (`world/test_casters.rs`), what a generated level holds (`mapgen/test_levels.rs`), and the
//! checks every module repeats ([`refuses`], [`refused`], [`refused_by`], [`replays_and_saves`],
//! [`at_the_edge`]).
//!
//! The message readers render the log in English (`World::messages`) and come in two forms that
//! differ when a line repeats: [`said`] and [`last`] read a message with its counted repeats
//! ([`Message::display`], `... (×2)`), [`texts`] and [`last_text`] its text said once.
//! [`times_said`] (a whole line) and [`times_said_part`] (a part of one) count the repeats.
//! [`spoken`] renders messages not logged yet (the news).
//!
//! [`Message::display`]: crate::messages::Message::display

use crate::action::{Action, Event, Outcome, parse_actions};
use crate::content::{Content, ContentFiles, LevelTemplate};
use crate::lang::{Entry, Msg, written_key};
use crate::messages::english;
use crate::rng::Rng;
use crate::world::{ActorId, World};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

mod peace;
mod scene;
mod tables;
pub(crate) use crate::mapgen::test_levels::{
    any_way, drawings, floors, open_ground, stamps, walked,
};
pub(crate) use crate::world::test_actors::{
    Noticed, QUIET, actor_at, afflict, all_of, ask, attacks, bare_warrior, beside, beside_actor,
    beside_person, born_under, carried, creature_at, events, first_of, gives, gives_pieces,
    gives_stack, gold, heard, held, here_mut, hp_lost, in_a_room, in_retinue, keep, lay_terrain,
    level_to, level_to_spent, lull, lying, magic_item, nutrition, object, outfit, pack_names,
    person, quests_done, quiet, rat_at, recipe, set_gold, set_nutrition, severity, sheep,
    skill_marks, snel, spawn_at, stage, stand_and_look, status, take, terrain_at, topics, train,
    trained, weapon_values, wear,
};
pub(crate) use crate::world::test_casters::{
    bolt_of, cast_untrained, every_spell_at, kobold_at, learn, no_miscasts, pond_hall, put_back,
    showcase_caster, showcase_caster_of, spell_id, wizard_in,
};
pub(crate) use crate::world::test_walk as walk;
pub(crate) use scene::{Scene, scene, shop};
pub(crate) use tables::{
    at_the_edge, refused, refused_by, refused_files, refuses, replays_and_saves,
};

/// The built-in content (`assets/`), loaded whole, as the game does, once for every test that
/// shares it.
pub(crate) static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&ContentFiles::shipped()).expect("built-in content")));

/// What tests make once a run and read many times (a square of the world, by its seed and place):
/// only for what its key alone decides.
pub(crate) struct Memo<K, V>(Mutex<BTreeMap<K, Arc<OnceLock<Arc<V>>>>>);

impl<K: Ord, V> Memo<K, V> {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    pub(crate) fn get(&self, key: K, make: impl FnOnce() -> V) -> Arc<V> {
        let slot = Arc::clone(self.0.lock().expect("a memo").entry(key).or_default());
        Arc::clone(slot.get_or_init(|| Arc::new(make())))
    }
}

/// Gives the Ascmearc `spans` (its `campaign.toml`'s `[[weather_override]]`s, in place of its
/// own) and a fixture scenario of it, `later`, starting in Cēaptūn at noon on Frostmere 1, 1450:
/// a run of `ascmearc` starts in 1444, one of `later` in 1450.
pub(crate) fn weather_overrides(files: &mut ContentFiles, spans: &str) {
    let campaign =
        format!("id = \"ascmearc\"\nname = \"The Ascmearc\"\nstart = \"ascmearc\"\n{spans}");
    files.insert("campaigns/ascmearc/campaign.toml", &campaign);
    files.insert(
        "campaigns/ascmearc/scenarios/later.toml",
        "name = \"Later\"\nstart_level = \"ceaptun\"\nstart_date = [1450, 1, 1]\n\
         start_time = \"12:00\"\n",
    );
}

/// The shared built-in content ([`CONTENT`]).
pub(crate) fn builtin() -> Arc<Content> {
    CONTENT.clone()
}

/// The built-in content with `mods`, each its id and its files, laid over in order at version
/// 1.0.0.
pub(crate) fn with_mods(mods: &[(&str, Vec<(String, String)>)]) -> Arc<Content> {
    let mut files = ContentFiles::builtin();
    for (id, own) in mods {
        let stamp = crate::content::ModStamp {
            id: (*id).into(),
            version: "1.0.0".into(),
        };
        files.overlay(stamp, own.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    }
    Arc::new(Content::load(&files).expect("the mods load"))
}

/// The built-in content without the exploding item level (`[item] explode = 0` in
/// `data/loot_sources.toml`), loaded once: for a test of what a find is made of at a
/// stated item level (`magic/loot.rs`'s steps 1 to 10), which the roll would otherwise raise
/// one find in four. With the chance 0 nothing is drawn: the streams are as they were before
/// the roll. The roll itself is
/// `magic/explode_tests.rs`'s.
pub(crate) static UNEXPLODED: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&unexploded_files()).expect("content")));

/// The built-in files with [`UNEXPLODED`]'s chance, for a test that edits more.
pub(crate) fn unexploded_files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.replace_in_table("loot_sources", "explode = 250", "explode = 0");
    files
}

/// `text`, a `data/weapon_skills.toml`, with every weapon skill's marks worth whole: each
/// `[worth]` 100, so a use's marks are its earned marks
/// (`MarkRules::earned`), each drawn as a certain chance. Panics without a `[worth]`.
pub(crate) fn whole_worth_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut inside, mut found) = (false, 0);
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line == "[worth]";
        }
        match line.split_once(" = ") {
            Some((key, _)) if inside => {
                found += 1;
                out.push_str(&format!("{key} = 100"));
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    assert!(found > 0, "no `[worth]` in data/weapon_skills.toml");
    out
}

/// The built-in files with [`whole_worth_text`]'s weapon skills.
pub(crate) fn whole_worth_files() -> ContentFiles {
    let mut files = ContentFiles::builtin();
    files.edit_table("weapon_skills", whole_worth_text);
    files
}

/// The built-in content of [`whole_worth_files`], loaded once.
pub(crate) static WHOLE_WORTH: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&whole_worth_files()).expect("content")));

/// `world` on [`WHOLE_WORTH`], its state as it was: for a test that counts a weapon use's earned
/// marks one by one, which the shipped `worth` counts at a percent, with a chance.
pub(crate) fn whole_worth(world: &mut World) {
    *world = World::from_state(WHOLE_WORTH.clone(), world.state().clone()).expect("restores");
}

/// Scenario `scenario` of the built-in content, at its own seed.
pub(crate) fn world(scenario: &str) -> World {
    World::new(builtin(), scenario, None).expect("world")
}

/// Makes the player's character an elf, whose stat marks count once (no `marks_percent`), for a
/// test that counts marks one by one: the showcase's human's count twice one time in four
/// (`world/character/race_growth_tests.rs`). Only the race the rules read from now on changes; the
/// stats, skills, and kit made for the human stay.
pub(crate) fn plain_marks(world: &mut World) {
    if let Some(c) = world.state_mut().character.as_mut() {
        c.spec.race = "elf".into();
    }
}

/// The player professes faith `id`, as if taken up at its altar: every character starts
/// faithless, and a test of prayer or of a god's gifts, not of taking up a faith, starts
/// from one held.
pub(crate) fn profess(world: &mut World, id: &str) {
    let faith = world.content().faiths().id(id).expect("a faith");
    let player = world.state().player;
    if let Some(me) = world.state_mut().actors.get_mut(&player) {
        me.rare_mut().faith = Some(faith);
    }
}

/// Applies action text (`move:N wait*3`) to `world`, returning each action's outcome.
pub(crate) fn run(world: &mut World, actions: &str) -> Vec<Outcome> {
    (parse_actions(actions).expect("actions").iter())
        .map(|action| world.apply(action))
        .collect()
}

/// Rests hour after hour, `hours` at most, until something cuts one short; what the last came to.
pub(crate) fn rest_on(world: &mut World, hours: usize) -> Outcome {
    let mut last = Outcome::default();
    for _ in 0..hours {
        last = world.apply(&Action::Rest);
        if last.elapsed < crate::time::Duration::hours(1) {
            break;
        }
    }
    last
}

/// Rests hour after hour until the next six o'clock, whole hours away.
pub(crate) fn rest_to_dawn(world: &mut World) {
    let hours = (world.state().next_dawn.since(world.time()).as_seconds() / 3600) as usize;
    rest_on(world, hours);
}

/// [`run`], for what the last action came to.
pub(crate) fn act(world: &mut World, actions: &str) -> Outcome {
    run(world, actions).pop().expect("an action")
}

/// Whether every attack the player makes in `actions` from `world` hits.
fn all_hit(world: &mut World, actions: &str) -> bool {
    let outcomes = run(world, actions);
    let mut strikes = (outcomes.iter().flat_map(|o| &o.events))
        .filter_map(|e| match e {
            Event::Attacked {
                attacker, strike, ..
            } if *attacker == world.player_id() => Some(*strike),
            _ => None,
        })
        .peekable();
    strikes.peek().is_some() && strikes.all(|s| s.is_some_and(|s| s.is_hit()))
}

/// Reseeds `world` so that every attack the player makes in `actions` hits.
pub(crate) fn rig_hits(world: &mut World, actions: &str) {
    rig_trial(world, |w| all_hit(w, actions), |_, hit| hit);
}

/// `world` started again under the first run seed by which every attack the player makes in
/// `actions` hits: for a replay, which starts from its seed.
pub(crate) fn started_to_hit(world: &World, actions: &str) -> World {
    let start = |seed| {
        let scenario = &world.state().scenario;
        World::new(world.content().clone(), scenario, Some(seed)).expect("world")
    };
    let seed = (0..2_000).find(|&seed| all_hit(&mut start(seed), actions));
    start(seed.expect("a seed under which all hit"))
}

/// Every message in the log, with its counted repeats.
pub(crate) fn said(world: &World) -> Vec<String> {
    world.messages().iter().map(|m| m.display()).collect()
}

/// Of the lines said, the first with `first` comes before the first with `then`.
pub(crate) fn said_in_order(world: &World, first: &str, then: &str) {
    let log = said(world);
    let line = |text: &str| log.iter().position(|m| m.contains(text));
    let (one, two) = (line(first), line(then));
    assert!(one.is_some() && one < two, "{log:#?}");
}

/// One message, not logged, in English with the keys written.
pub(crate) fn english_of(content: &Content, msg: &Msg) -> String {
    crate::messages::english_msg(content, msg)
}

/// A level's name (`PerceptionView::level_name`, `Death::place`) in English as the status bar
/// shows it, a label.
pub(crate) fn place_text(world: &World, place: &crate::lang::Arg) -> String {
    crate::messages::english_arg(world.content(), place, crate::lang::LABEL_FORM)
}

/// The current level's name in English, as the status bar shows it.
pub(crate) fn level_name(world: &World) -> String {
    place_text(world, world.perception().level_name())
}

/// How the death screen says `cause` (`Cause::epitaph`), in English.
pub(crate) fn epitaph(content: &Content, cause: crate::world::Cause) -> String {
    english_of(content, &cause.epitaph(content))
}

/// Where the stairs or location at `p` lead ([`crate::PerceptionView::leads_to`]), in English.
pub(crate) fn leads_to(world: &World, p: crate::geom::Pos) -> Option<String> {
    let to = world.perception().leads_to(p)?;
    Some(crate::messages::english_arg(world.content(), &to, "bare"))
}

/// A quest of the log ([`crate::world::QuestView`]) with its words in English.
#[derive(Clone, Debug)]
pub(crate) struct LoggedQuest {
    pub id: String,
    pub name: String,
    pub kind: crate::content::QuestKind,
    pub active: bool,
    pub failed: bool,
    /// Who gave it: "the old hermit".
    pub giver: String,
    pub offer: String,
    pub objective: String,
    pub target: Option<String>,
    pub status: String,
}

/// The player's quests in the log, in English: the campaign's errand, which is no quest, left
/// out (`world/people/errand_tests.rs` reads it).
pub(crate) fn quest_log(world: &World) -> Vec<LoggedQuest> {
    let content = world.content();
    (world.perception().quests().into_iter())
        .filter(|q| q.kind != crate::content::QuestKind::Errand)
        .map(|q| LoggedQuest {
            giver: (q.giver.as_ref()).map_or_else(String::new, |g| {
                crate::messages::english_arg(content, g, "the")
            }),
            offer: crate::messages::english_speech(content, &q.offer),
            objective: english_of(content, &q.objective),
            status: english_of(content, &q.status),
            name: crate::messages::english_arg(content, &q.name, "bare"),
            id: q.id,
            kind: q.kind,
            active: q.active,
            failed: q.failed,
            target: q.target,
        })
        .collect()
}

/// Quest records from the JSON a test writes, the fields it leaves out as a fresh record's and
/// fresh records' (a save writes every field, so the state type has no defaults).
pub(crate) fn quests(json: &str) -> crate::world::Quests {
    use crate::world::{QuestRecord, Quests, Stage};
    use serde_json::Value;
    fn fill(into: &mut Value, given: Value) {
        for (key, value) in given.as_object().expect("an object").clone() {
            into[key] = value;
        }
    }
    let mut given: Value = serde_json::from_str(json).expect("quests JSON");
    if let Some(records) = given.get_mut("records").and_then(Value::as_object_mut) {
        for record in records.values_mut() {
            let mut fresh = serde_json::to_value(QuestRecord::new(Stage::Active)).expect("writes");
            fill(&mut fresh, record.take());
            *record = fresh;
        }
    }
    let mut full = serde_json::to_value(Quests::default()).expect("writes");
    fill(&mut full, given);
    serde_json::from_value(full).expect("quests")
}

/// Messages not logged yet (the news, the notes: `World::news`) in English, keys left written.
pub(crate) fn spoken(world: &World, msgs: &[Msg]) -> Vec<String> {
    (msgs.iter())
        .map(|msg| english(world.content(), &Entry::new(0, msg.clone()), &written_key))
        .collect()
}

/// Every message's raw text.
pub(crate) fn texts(world: &World) -> Vec<String> {
    world.messages().iter().map(|m| m.text.clone()).collect()
}

/// The last message with its counted repeats, or nothing.
pub(crate) fn last(world: &World) -> String {
    (world.messages().iter().last()).map_or_else(String::new, |m| m.display())
}

/// The last message's raw text, or nothing.
pub(crate) fn last_text(world: &World) -> String {
    (world.messages().iter().last()).map_or_else(String::new, |m| m.text.clone())
}

/// How many times `line` was said, a whole message's text: one folded as "(×2)" counts twice.
pub(crate) fn times_said(world: &World, line: &str) -> usize {
    times(world, |text| text == line)
}

/// How many times a message with `part` in its text was said, counted as [`times_said`] does.
pub(crate) fn times_said_part(world: &World, part: &str) -> usize {
    times(world, |text| text.contains(part))
}

fn times(world: &World, wanted: impl Fn(&str) -> bool) -> usize {
    let messages = world.messages();
    let wanted = messages.iter().filter(|m| wanted(&m.text));
    wanted.map(|m| m.count as usize).sum()
}

/// Sets `world`'s run seed to the first one (from 0) under which the next keyed draw of `label`
/// (`rng.rs`, "Keys": the label without its moment, `fight/strike/player/<key>`) at the world's
/// clock satisfies `wanted`: a test rigs a check's outcome with it. Panics after 10 000 seeds.
pub(crate) fn rig(world: &mut World, label: &str, mut wanted: impl FnMut(&mut Rng) -> bool) {
    let state = world.state();
    let second = state.time.seconds();
    let seed = (0..10_000u64)
        .find(|&seed| wanted(&mut state.draws.peek(seed, second, label)))
        .unwrap_or_else(|| panic!("no seed rigs `{label}`"));
    world.reseed(seed);
}

/// [`rig`] for several draws at once: sets `world`'s run seed to the first one (from 0) under
/// which the next keyed draws of `labels`, at the world's clock, satisfy `wanted` together (a
/// blow that must land and the draw it brings, say); a label named twice is its next two
/// draws. Panics after a million seeds.
pub(crate) fn rig_all<const N: usize>(
    world: &mut World,
    labels: [&str; N],
    wanted: impl FnMut([Rng; N]) -> bool,
) {
    let now = world.state().time.seconds();
    rig_all_at(world, now, labels, wanted);
}

/// [`rig_all`] for draws made at `second` of the clock, not now: a creature's blow made in the
/// turn a `wait` passes, say.
pub(crate) fn rig_all_at<const N: usize>(
    world: &mut World,
    second: u64,
    labels: [&str; N],
    mut wanted: impl FnMut([Rng; N]) -> bool,
) {
    // A label named again is its next draw after the one before.
    let ahead: [u32; N] =
        std::array::from_fn(|i| labels[..i].iter().filter(|&&l| l == labels[i]).count() as u32);
    let state = world.state();
    let seed = first_seed(1_000_000, |seed| {
        let mut i = 0;
        wanted(labels.map(|label| {
            let rng = state.draws.peek_ahead(seed, second, label, ahead[i]);
            i += 1;
            rng
        }))
    });
    world.reseed(seed);
}

/// The first run seed (from 0, below `most`) that `rigs`: the search of [`rig_all_at`] and
/// [`rig_each`].
fn first_seed(most: u64, mut rigs: impl FnMut(u64) -> bool) -> u64 {
    (0..most)
        .find(|&seed| rigs(seed))
        .unwrap_or_else(|| panic!("no seed below {most} rigs it"))
}

/// The stream the next keyed draw of `label` in `world` would take, at its clock (`Draws::peek`):
/// a test mirrors a rule's roll with it.
pub(crate) fn peek(world: &World, label: &str) -> Rng {
    let state = world.state();
    state.draws.peek(state.seed, state.time.seconds(), label)
}

/// A draw's label and what its stream must satisfy ([`rig_each`]).
pub(crate) type Wanted<'a> = (&'a str, &'a dyn Fn(&mut Rng) -> bool);

/// [`rig`] for several draws at once: the run seed of `world` becomes the first one (from 0)
/// under which the next keyed draw of each label satisfies its own predicate. Panics after a
/// million seeds.
pub(crate) fn rig_each(world: &mut World, wanted: &[Wanted<'_>]) {
    let state = world.state();
    let second = state.time.seconds();
    let seed = first_seed(1_000_000, |seed| {
        (wanted.iter()).all(|(label, ok)| ok(&mut state.draws.peek(seed, second, label)))
    });
    world.reseed(seed);
}

/// The natural roll a check (`check::check`: two draws, its natural roll) with `modifier`
/// against `difficulty` is made on at its edge (`made`) or failed by one on (`check::margin` 0
/// or -1): rigged there, a rig flipped flips what comes of it and a modifier left out of the
/// rule shows. Panics when no roll of two dice does.
pub(crate) fn edge(made: bool, modifier: i32, difficulty: i32) -> i32 {
    let natural = difficulty - modifier - i32::from(!made);
    assert!(
        (2..=24).contains(&natural),
        "no natural roll {} a check of {modifier} against {difficulty}: {natural}",
        if made { "makes" } else { "fails" },
    );
    natural
}

/// Rigs the next check drawn from `label` at the world's clock, with `modifier` against
/// `difficulty`, to be `made` at its [`edge`] or failed by one.
pub(crate) fn rig_check(w: &mut World, label: &str, modifier: i32, difficulty: i32, made: bool) {
    let natural = edge(made, modifier, difficulty);
    rig(w, label, |rng| crate::combat::roll_natural(rng) == natural);
}

/// Rigs the next contest drawn from `label` (`check::contest`), `modifier` against `against`, to
/// be `made` at its edge or failed by one.
pub(crate) fn rig_contest(w: &mut World, label: &str, modifier: i32, against: i32, made: bool) {
    rig(w, label, |rng| {
        let theirs = crate::combat::roll_natural(rng);
        crate::combat::roll_natural(rng) == theirs + against - modifier - i32::from(!made)
    });
}

/// [`rig_check`] for a check drawn at `second` of the clock, not now: one made as a meal or a
/// turn ends.
pub(crate) fn rig_check_at(
    w: &mut World,
    second: u64,
    label: &str,
    (modifier, difficulty): (i32, i32),
    made: bool,
) {
    let natural = edge(made, modifier, difficulty);
    rig_all_at(w, second, [label], |[mut rng]| {
        crate::combat::roll_natural(&mut rng) == natural
    });
}

/// What a rigged attack roll comes to (`combat::strike_with`, whatever the attack and its target):
/// a miss (a natural 2), a hit that is no critical (a sure hit, its confirmation, if any, a
/// natural 2), or a confirmed critical (a natural 24, confirmed by a sure hit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rolled {
    Miss,
    Hit,
    Critical,
}

impl Rolled {
    /// Whether the attack roll drawn from `rng` comes to this.
    pub(crate) fn rolls(self, rng: &mut Rng) -> bool {
        use crate::combat::{FUMBLE, HIGHEST, SURE_HIT, roll_natural};
        let natural = roll_natural(rng);
        match self {
            Rolled::Miss => natural == FUMBLE,
            Rolled::Hit => natural >= SURE_HIT && roll_natural(rng) == FUMBLE,
            Rolled::Critical => natural == HIGHEST && roll_natural(rng) >= SURE_HIT,
        }
    }
}

/// Rigs the next blow (a melee or missile attack, `fight/strike/<attacker>/<target>`) of
/// `attacker` at `target`, struck at the world's clock, to come to `rolled`.
pub(crate) fn rig_blow(world: &mut World, (attacker, target): (ActorId, ActorId), rolled: Rolled) {
    let label = blow_label(world, attacker, target);
    rig_each(world, &[(&label, &|rng: &mut Rng| rolled.rolls(rng))]);
}

/// The key of the blows of `attacker` at `target` (`fight/strike/<attacker>/<target>`).
pub(crate) fn blow_label(world: &World, attacker: ActorId, target: ActorId) -> String {
    let actors = &world.state().actors;
    format!(
        "fight/strike/{}/{}",
        actors.key(attacker),
        actors.key(target)
    )
}

/// Sets `world`'s run seed to the first one (from 0) under which a copy of it that `act`s shows
/// `premise`: a test rigs an outcome the whole rule decides over several draws (a blow a
/// shield blocks, one a creature takes in its own turn), then acts on `world` itself and
/// checks what comes of it. Panics after 2 000 seeds.
pub(crate) fn rig_trial<T>(
    world: &mut World,
    mut act: impl FnMut(&mut World) -> T,
    mut premise: impl FnMut(&World, T) -> bool,
) {
    let seed = (0..2_000u64)
        .find(|&seed| {
            let mut copy = world.clone();
            copy.reseed(seed);
            let made = act(&mut copy);
            premise(&copy, made)
        })
        .unwrap_or_else(|| panic!("no seed shows the premise"));
    world.reseed(seed);
}

/// Sets `world`'s training stream (the chances of skills' and stats' marks, [`Rng::training`]) to
/// the first one (of run seeds from 0) under which every draw a copy of the world that `act`s
/// takes from it, each a chance's (`Rng::chance`, a `below(100)`), is one `each` approves: `|d|
/// d < 50` makes every chance of 50 % or more come up, `|d| d >= 50` every one of 50 % or less
/// fail. The rig sets the draws; the marks they come to are the test's to check. Panics after
/// 100 000 streams, or when `act` draws from the stream other than by chances.
pub(crate) fn rig_training(
    world: &mut World,
    mut act: impl FnMut(&mut World),
    each: impl Fn(u32) -> bool,
) {
    let training = (0..100_000u64)
        .map(Rng::training)
        .find(|training| {
            let mut copy = world.clone();
            copy.state_mut().training = training.clone();
            act(&mut copy);
            let mut drawn = training.clone();
            for _ in 0..64 {
                if drawn == copy.state().training {
                    return true;
                }
                if !each(drawn.below(100)) {
                    return false;
                }
            }
            panic!("the act draws from the training stream other than by chances");
        })
        .unwrap_or_else(|| panic!("no training stream whose draws all pass"));
    world.state_mut().training = training;
}

/// [`rig`] for a stream made from the run seed alone (`Rng::stream(seed, label)`: a level's
/// chest stream `chests/<level>`, say): the first run seed (from 0) under which stream `label`
/// satisfies `wanted`. A test generates with that seed, or hands the stream to the rule
/// ([`rigged_stream`]). Panics after a million seeds.
pub(crate) fn rig_seed(label: &str, mut wanted: impl FnMut(&mut Rng) -> bool) -> u64 {
    first_seed(1_000_000, |seed| wanted(&mut Rng::stream(seed, label)))
}

/// The stream `label` of the run seed [`rig_seed`] finds: for a rule handed its stream
/// (`mapgen/special.rs`'s `draw`, `mapgen/chest.rs`'s `lay`).
pub(crate) fn rigged_stream(label: &str, wanted: impl FnMut(&mut Rng) -> bool) -> Rng {
    Rng::stream(rig_seed(label, wanted), label)
}

/// [`rigged_stream`] with its first draws named: stream `label` of the first run seed under
/// which each of `draws` in turn, a `below(n)`, comes to its value (`(n, value)`). A test of a
/// rule handed its stream (a find's, a weighted pick's) rigs each draw at the edge it checks.
pub(crate) fn drawing(label: &str, draws: &[(u32, u32)]) -> Rng {
    rigged_stream(label, |r| {
        draws.iter().all(|&(n, value)| r.below(n) == value)
    })
}

/// [`rig_trial`] for a generated level: the first run seed (from 0) under which level `id` of
/// `campaign`, made from `content` and entered from `entered_from`, shows `premise` (of the seed
/// and the level: a stream of the seed may be asked too), and that level. A test rigs what a
/// generator decides over a whole floor's draws (a room it locks, a door it hides), then checks
/// what comes of it. Panics after 500 seeds.
pub(crate) fn rig_level(
    content: &Content,
    (campaign, id): (&str, &str),
    entered_from: Option<&str>,
    mut premise: impl FnMut(u64, &LevelTemplate) -> bool,
) -> (u64, LevelTemplate) {
    (0..500u64)
        .find_map(|seed| {
            let made = crate::mapgen::generate(content, (campaign, seed), id, entered_from);
            let level = made.unwrap_or_else(|e| panic!("{id}, seed {seed}: {e:?}"));
            premise(seed, &level).then_some((seed, level))
        })
        .unwrap_or_else(|| panic!("no seed below 500 makes {id} show the premise"))
}

/// The player of `world` stands on `p` of the level they are on, put there (no time passes,
/// nothing is met on the way): a test of what a place does (stairs, a way in) starts there
/// instead of walking. Code outside `world` reaches no other way to move the player.
pub(crate) fn stand_at(world: &mut World, p: crate::geom::Pos) {
    let state = world.state_mut();
    let me = state.player;
    state.actors.set_pos(me, p);
}

/// `world`, every other actor in it having noticed the player ([`noticed`]).
pub(crate) fn noticing(mut world: World) -> World {
    noticed(&mut world);
    world
}

/// Every other actor in `world` has noticed the player now, and the player them
/// (`world/combat/notice.rs`): a test whose creatures and player should know each other is there
/// from the start, as if each had looked. The snapshot is left as it was: the next perception
/// shows them.
pub(crate) fn noticed(world: &mut World) {
    let state = world.state_mut();
    let (player, turn) = (state.player, state.turn);
    let key = state.actors[&player].key;
    let others: Vec<crate::world::ActorKey> = (state.actors.values())
        .filter(|a| a.id != player)
        .map(|a| a.key)
        .collect();
    for actor in state.actors.values_mut() {
        if actor.id != player {
            actor.noticed.insert(key, turn);
        }
    }
    let me = state.actors.get_mut(&player).expect("the player");
    me.noticed.extend(others.into_iter().map(|k| (k, turn)));
}

/// The player has noticed actor `id` now (`world/combat/notice.rs`), as if their look had found
/// it: a test that places a foe the player should know is there. Its own set is left alone.
pub(crate) fn known(world: &mut World, id: ActorId) {
    let state = world.state_mut();
    let (player, turn, key) = (state.player, state.turn, state.actors[&id].key);
    let me = state.actors.get_mut(&player).expect("the player");
    me.noticed.insert(key, turn);
}

/// Makes every creature of `world` neither greater nor lesser (`grade` 0, at full hit points): a
/// test that reads a creature's hit points or speed is the same under any key.
pub(crate) fn ungrade(world: &mut World) {
    let content = world.content().clone();
    let player = world.state().player;
    for actor in world.state_mut().actors.values_mut() {
        if actor.id != player {
            actor.edit(&content).grade = 0;
            actor.hp = actor.max_hp();
        }
    }
}

/// `world` with every actor but the player gone: no one hears (and draws for) what the player
/// does, for a test that counts a rule's draws.
pub(crate) fn alone(world: &mut World) {
    let player = world.state().player;
    world.state_mut().actors.retain(|id, _| *id == player);
}

/// How many keyed draws `world` has made (`rng.rs`, "Keys"): a test sees a rule draw nothing.
pub(crate) fn draws(world: &World) -> u64 {
    world.state().draws.total()
}

/// Every unique of the drop pool, as found: a find then never is one (no draw of the pool), so
/// what it gives is always rolled (`magic/drop_pool.rs`).
pub(crate) fn pool_found(content: &Content) -> std::collections::BTreeSet<String> {
    (content.uniques().filter(|u| u.pool))
        .map(|u| u.id.clone())
        .collect()
}

/// A find as a level's floor rolls one at item level `level`, at least of `grade`, with no luck:
/// [`crate::magic::loot::find`] of the floor row, never a unique of the drop pool
/// ([`pool_found`]): always a rolled item.
pub(crate) fn found(
    content: &Content,
    rng: &mut Rng,
    level: u8,
    grade: crate::magic::LootGrade,
) -> Option<crate::object::Stack> {
    found_with(content, rng, level, grade, crate::magic::loot::Finder::NONE)
}

/// [`found`] for `finder` (its item fields).
pub(crate) fn found_with(
    content: &Content,
    rng: &mut Rng,
    level: u8,
    grade: crate::magic::LootGrade,
    finder: crate::magic::loot::Finder,
) -> Option<crate::object::Stack> {
    use crate::magic::loot::{self, Origin, Spec};
    let spec = Spec::new(Origin::Floor, level).grade(grade);
    let found = &mut pool_found(content);
    loot::find(content.view(""), &spec, &finder, found, rng)
}

/// `count` of `object` made as a kit's magic line makes it ([`crate::magic::loot::make`] of the
/// kit row) at item level `level`, at least of `grade`.
pub(crate) fn made(
    content: &Content,
    rng: &mut Rng,
    object: crate::content::ObjectId,
    count: u32,
    level: u8,
    grade: crate::magic::LootGrade,
) -> crate::object::Stack {
    use crate::magic::loot::{self, Finder, Origin, Spec};
    let spec = Spec::new(Origin::Kit, level).grade(grade);
    loot::make(content, &spec, object, count, &Finder::NONE, rng)
}

/// One of `object` with `affixes` (id and value, each of the first tier, whatever that rolls),
/// unidentified: a magic item, or a rare one called "Grim Bite" with more than two.
pub(crate) fn affixed(
    content: &Content,
    object: &str,
    affixes: &[(&str, i32)],
) -> crate::object::Stack {
    use crate::magic::{Affix, Rarity};
    let affix = |&(id, value): &(&str, i32)| Affix {
        id: id.into(),
        tier: 1,
        value,
    };
    let rarity = match affixes.len() {
        ..=2 => Rarity::Magic,
        _ => Rarity::Rare,
    };
    let affixes = affixes.iter().map(affix).collect();
    enchanted(content, object, (rarity, 1), affixes)
}

/// One of `object` of `rarity`, made at item level `level`, with `affixes`, unidentified.
pub(crate) fn enchanted(
    content: &Content,
    object: &str,
    (rarity, level): (crate::magic::Rarity, u8),
    affixes: Vec<crate::magic::Affix>,
) -> crate::object::Stack {
    let object = content.object_id(object).expect(object);
    let magic = crate::magic::Magic {
        rarity,
        level,
        affixes,
        name: (rarity == crate::magic::Rarity::Rare).then(|| "Grim Bite".into()),
        identified: false,
        carried: 0,
        curse_known: false,
        unique: None,
    };
    crate::object::Stack::with_magic(object, 1, magic)
}

/// `docs/dev/cli.md`, the command-line reference.
const CLI_DOC: &str = include_str!("../../../docs/dev/cli.md");

/// The names among `names` that `docs/dev/cli.md` never writes as code: a backtick, the name,
/// then anything but more of a name (`` `move:DIR` ``, `` `wait*10` ``, `` `view` ``).
pub(crate) fn missing_from_cli_doc<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    names
        .into_iter()
        .filter(|name| {
            !CLI_DOC.match_indices(&format!("`{name}")).any(|(at, m)| {
                CLI_DOC[at + m.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
            })
        })
        .collect()
}

/// The world-sized chunked level the continuous world's tests build on
/// (`docs/design/continuous-world.md` §13, S1a): `world:0`, a chunk for each square of the
/// campaign's overworld map, with only the chunks `loaded` made, each all grass under its own
/// record (`local:x,y`, an outdoor square).
pub(crate) fn chunked_world(loaded: &[crate::chunk::Chunk]) -> crate::world::LevelState {
    let ids: Vec<(crate::chunk::Chunk, String)> = (loaded.iter())
        .map(|&c| (c, format!("local:{},{}", c.x, c.y)))
        .collect();
    let places: Vec<_> = ids.iter().map(|(c, id)| (*c, id.as_str())).collect();
    chunked_world_of(&places)
}

/// [`chunked_world`] with each chunk made under the record of the place given: two chunks of
/// different places on one level (a branch floor's id has its danger and its spawner, counted
/// over the chunk's cells when it is made, as a level's is).
pub(crate) fn chunked_world_of(places: &[(crate::chunk::Chunk, &str)]) -> crate::world::LevelState {
    chunked_world_made(places, crate::time::GameTime::EPOCH)
}

/// [`chunked_world_of`] made at `made`: its records' ice and spawners start then, as a level's
/// made at that moment do (`world/turn/level.rs`). A run's turns there need its own moment, or
/// they first catch up on every ice tick and spawn attempt since the epoch.
pub(crate) fn chunked_world_made(
    places: &[(crate::chunk::Chunk, &str)],
    made: crate::time::GameTime,
) -> crate::world::LevelState {
    use crate::chunk::{CHUNK, CHUNK_CELLS};
    use crate::world::Spawner;
    let content = builtin();
    let map = content.level("ascmearc").expect("the campaign's overworld");
    let (width, height) = (map.terrain.width() * CHUNK, map.terrain.height() * CHUNK);
    let grass = content.terrain_id("grass").expect("grass");
    let cells = vec![grass; CHUNK_CELLS];
    let record = |id: &str| crate::world::ChunkRecord {
        name: crate::ident::Name::new(crate::lang::Phrase::literal(id).into()),
        id: crate::ident::Ident::new(id),
        kind: crate::content::LevelKind::Outdoor,
        roofed: false,
        ambient: crate::light::Light::DARK,
        statics: Default::default(),
        floor: None,
        seals: None,
        no_teleport: false,
        item_level: content.item_level(id, 0),
        ground_noise_pct: 100,
        pervading: None,
        temperature: None,
        ice_until: crate::ice::tick_floor(made),
        spawner: (content.spawning(id)).map(|(_, _, spawning)| {
            let walkable = Spawner::count(&content, cells.iter());
            Box::new(Spawner::new(0, id, made, spawning.every, walkable))
        }),
        stairs: Vec::new(),
        frozen_at: None,
        stored: None,
    };
    let mut level = crate::world::LevelState::empty(
        record("world:0"),
        crate::world::Terrain::world(width, height),
    );
    for &(c, id) in places {
        level.load_chunk(c, record(id), cells.clone());
    }
    level
}

/// A run on [`chunked_world`]'s level: the showcase's run with `world:0` (its chunks
/// `loaded`) as the current level, the player on it at `at`, its actors indexed by chunk. Nothing
/// is perceived there: a test of a rule on a chunked level calls the rule, since a whole turn
/// there still walks the whole level (until S1c and S4b–S4c bound it).
pub(crate) fn chunked_run(loaded: &[crate::chunk::Chunk], at: crate::geom::Pos) -> World {
    put_on(chunked_world(loaded), at)
}

/// [`chunked_run_of`] made at the run's moment ([`chunked_world_made`]), with no anchor: a test
/// that plays turns there.
pub(crate) fn chunked_run_now(
    places: &[(crate::chunk::Chunk, &str)],
    at: crate::geom::Pos,
) -> World {
    let world = world("showcase");
    let level = chunked_world_made(places, world.state().time);
    put_in(world, level, at)
}

/// [`chunked_run`] on [`chunked_world_of`]'s level: each chunk made under the place given.
pub(crate) fn chunked_run_of(
    places: &[(crate::chunk::Chunk, &str)],
    at: crate::geom::Pos,
) -> World {
    put_on(chunked_world_of(places), at)
}

/// A run on a world-sized `level` (a [`chunked_world`], made ready by the test): as
/// [`chunked_run`], its anchor the player's chunk (`LevelState::anchor`), and their perception
/// made there. Their companions stay behind.
pub(crate) fn on_chunked_world(mut level: crate::world::LevelState, at: crate::geom::Pos) -> World {
    level.anchor = Some(crate::chunk::Chunk::of(at));
    let mut world = put_on(level, at);
    world.look_again();
    world
}

/// The showcase's run with `level` current, its actors indexed by chunk, and the player on it at
/// `at`.
fn put_on(level: crate::world::LevelState, at: crate::geom::Pos) -> World {
    put_in(world("showcase"), level, at)
}

/// [`put_on`] in `world`.
pub(crate) fn put_in(
    mut world: World,
    level: crate::world::LevelState,
    at: crate::geom::Pos,
) -> World {
    let id = level.id().to_string();
    let state = world.state_mut();
    state.insert_level(level);
    let me = state.player;
    state.actors.set_level(me, &id);
    state.actors.set_pos(me, at);
    state.current_level = id;
    world
}

/// Fills [`chunked_run`]'s level with `n` copies of creature `template` (one already on it) in
/// stored chunks: the chunks from (4, 4) on, which no test loads, a hundred in a row, a hundred
/// rows to a chunk (§13 S4c). Returns their ids, for the actor map's probe (`actors.rs`).
pub(crate) fn stored_crowd(
    world: &mut World,
    template: crate::world::ActorId,
    n: u32,
) -> std::collections::BTreeSet<crate::world::ActorId> {
    use crate::chunk::CHUNK;
    let state = world.state_mut();
    let level = state.levels.get("world:0").expect("the fixture's level");
    let chunks = level.width() / CHUNK - 4;
    let model = state.actors[&template].clone();
    let mut ids = std::collections::BTreeSet::new();
    for i in 0..n as i32 {
        let (c, at) = (i / 10_000, i % 10_000);
        let origin = crate::chunk::Chunk::new(4 + c % chunks, 4 + c / chunks).origin();
        let id = crate::world::ActorId(state.next_actor_id);
        state.next_actor_id += 1;
        let mut actor = model.clone();
        actor.id = id;
        actor.key = format!("crowd/{i}").into();
        actor.pos = crate::geom::Pos::new(origin.x + at % 100, origin.y + at / 100);
        state.actors.insert(id, actor);
        ids.insert(id);
    }
    ids
}

/// Cell `p` of place `place`'s map where it lies in `world`'s run: as a level of its own, or
/// stamped in the world (`world/levels/surface.rs::level_at`).
pub(crate) fn placed_cell(world: &World, place: &str, p: crate::geom::Pos) -> crate::geom::Pos {
    if world.state().levels.contains_key(place) {
        return p;
    }
    let world = world.content().world_of(world.campaign());
    let lies = world.and_then(|w| w.place(place)).expect("placed");
    lies.cell(p)
}

/// The level of `world`'s run that holds place `place`, made.
pub(crate) fn level_of<'a>(world: &'a World, place: &str) -> &'a crate::world::LevelState {
    let levels = &world.state().levels;
    levels.get(place).unwrap_or_else(|| {
        let lies = (world.content().world_of(world.campaign())).and_then(|w| w.place(place));
        &levels[&format!("world:{}", lies.expect("placed").z)]
    })
}

/// The stairs that stand in place `place` of `world`'s run, made.
pub(crate) fn stairs_of(world: &World, place: &str) -> Vec<crate::content::StairsLink> {
    let level = level_of(world, place);
    let here = level
        .stairs()
        .filter(|s| level.record_at(s.pos).id == place);
    here.cloned().collect()
}

/// The place of `world`'s run `actor` is in.
pub(crate) fn place_of<'a>(world: &'a World, actor: &crate::world::Actor) -> &'a str {
    let level = &world.state().levels[actor.level.as_str()];
    level.record_at(actor.pos).id.as_str()
}

/// The pace a hunger test expects: the resting pace of the player's true body, 100 × (mass /
/// the reference body's)^¾ to the nearest, then a signed `percent` of it, rounded down, at least
/// 1. Worked out here, not by the `crate::body::pace` and `TalentMods::scaled` it checks.
pub(crate) fn pace_with(w: &World, percent: i32) -> u16 {
    let content = w.content();
    let c = w.character().expect("a character");
    let mass = crate::body::of(content, c, &w.state().player().stats) as f64;
    let share = mass / crate::body::reference(content) as f64;
    let body = (100.0 * share.powf(0.75)).round();
    (body * f64::from(100 + percent) / 100.0).floor().max(1.0) as u16
}
