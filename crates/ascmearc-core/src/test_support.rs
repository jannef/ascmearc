//! Helpers shared by the core's tests (#1509): the built-in content, loaded once per test binary,
//! action text applied, and the message log read back.
//!
//! The message readers render the log in English (`World::messages`) and come in two forms that
//! differ when a line repeats: [`said`] and [`last`] read a message with its counted repeats
//! ([`Message::display`], `... (×2)`), [`texts`], [`last_text`], and [`said_text`] its text said
//! once. [`spoken`] renders messages not logged yet (the news).
//!
//! [`Message::display`]: crate::messages::Message::display

use crate::action::{Outcome, parse_actions};
use crate::content::Content;
use crate::lang::{Entry, Msg, written_key};
use crate::messages::english;
use crate::rng::Rng;
use crate::world::{ActorId, World};
use std::sync::{Arc, LazyLock};

/// The built-in content (`assets/`), loaded once for every test that shares it.
pub(crate) static CONTENT: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::builtin().expect("built-in content")));

/// The shared built-in content ([`CONTENT`]).
pub(crate) fn builtin() -> Arc<Content> {
    CONTENT.clone()
}

/// The built-in content without the exploding item level (`[item] explode = 0` in
/// `data/loot_sources.toml`, #2784), loaded once: for a test of what a find is made of at a
/// stated item level (`magic/loot.rs`'s steps 1 to 10), which the roll would otherwise raise
/// one find in four. With the chance 0 nothing is drawn: the streams are as they were before
/// the roll. The roll itself is
/// `magic/explode_tests.rs`'s.
pub(crate) static UNEXPLODED: LazyLock<Arc<Content>> =
    LazyLock::new(|| Arc::new(Content::load(&unexploded_files()).expect("content")));

/// The built-in files with [`UNEXPLODED`]'s chance, for a test that edits more.
pub(crate) fn unexploded_files() -> crate::content::ContentFiles {
    let mut files = crate::content::ContentFiles::builtin();
    files.replace_in_table("loot_sources", "explode = 250", "explode = 0");
    files
}

/// Scenario `scenario` of the built-in content, at its own seed.
pub(crate) fn world(scenario: &str) -> World {
    World::new(builtin(), scenario, None).expect("world")
}

/// Makes the player's character a half-elf, whose marks count once (no `marks_percent` nor
/// `skill_marks_percent`), for a test that counts marks one by one: the showcase's human's
/// marks count twice one time in four (`world/character/race_growth_tests.rs`). Only the race
/// the rules read from now on changes; the stats, skills, and kit made for the human stay.
pub(crate) fn plain_marks(world: &mut World) {
    if let Some(c) = world.state_mut().character.as_mut() {
        c.spec.race = "half_elf".into();
    }
}

/// The player professes faith `id`, as if taken up at its altar: every character starts
/// faithless (#2810), and a test of prayer or of a god's gifts, not of taking up a faith, starts
/// from one held.
pub(crate) fn profess(world: &mut World, id: &str) {
    let faith = world.content().faiths().id(id).expect("a faith");
    let player = world.state().player;
    if let Some(me) = world.state_mut().actors.get_mut(&player) {
        me.faith = Some(faith);
    }
}

/// Applies action text (`move:N wait*3`) to `world`, returning each action's outcome.
pub(crate) fn run(world: &mut World, actions: &str) -> Vec<Outcome> {
    (parse_actions(actions).expect("actions").iter())
        .map(|action| world.apply(action))
        .collect()
}

/// Every message in the log, with its counted repeats.
pub(crate) fn said(world: &World) -> Vec<String> {
    world.messages().iter().map(|m| m.display()).collect()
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

/// Whether any message's raw text is exactly `text`.
pub(crate) fn said_text(world: &World, text: &str) -> bool {
    world.messages().iter().any(|m| m.text == text)
}

/// Sets `world`'s run seed to the first one (from 0) under which the next keyed draw of `label`
/// (`rng.rs`, "Keys": the label without its moment, `fight/strike/player/<key>`) at the world's
/// clock satisfies `wanted`: a test rigs a check's outcome with it. Panics after 10 000 seeds.
pub(crate) fn rig(world: &mut World, label: &str, mut wanted: impl FnMut(&mut Rng) -> bool) {
    let state = world.state_mut();
    let second = state.time.seconds();
    let seed = (0..10_000u64)
        .find(|&seed| wanted(&mut state.draws.peek(seed, second, label)))
        .unwrap_or_else(|| panic!("no seed rigs `{label}`"));
    state.seed = seed;
}

/// The stream the next keyed draw of `label` in `world` would take, at its clock (`Draws::peek`):
/// a test mirrors a rule's roll with it.
pub(crate) fn peek(world: &World, label: &str) -> Rng {
    let state = world.state();
    state.draws.peek(state.seed, state.time.seconds(), label)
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
    let key = state.actors[&player].key.clone();
    let others: Vec<String> = (state.actors.values())
        .filter(|a| a.id != player)
        .map(|a| a.key.clone())
        .collect();
    for actor in state.actors.values_mut() {
        if actor.id != player {
            actor.noticed.insert(key.clone(), turn);
        }
    }
    let me = state.actors.get_mut(&player).expect("the player");
    me.noticed.extend(others.into_iter().map(|k| (k, turn)));
}

/// The player has noticed actor `id` now (`world/combat/notice.rs`), as if their look had found
/// it: a test that places a foe the player should know is there. Its own set is left alone.
pub(crate) fn known(world: &mut World, id: ActorId) {
    let state = world.state_mut();
    let (player, turn, key) = (state.player, state.turn, state.actors[&id].key.clone());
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
            actor.grade = 0;
            actor.hp = actor.max_hp(&content);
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
    loot::find(content, &spec, &finder, found, rng)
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

/// `docs/dev/cli.md`, the command-line reference (#1667).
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
