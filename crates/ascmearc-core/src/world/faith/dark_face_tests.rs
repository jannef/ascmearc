//! The dark face of the priest's prayer (`world/faith/dark_face.rs`; the priest design §6.2):
//! the plague and the poison passed to the nearest creature seen, a hex turned on its caster (not
//! on one unseen), a hold's holder webbed, the brim, and nothing for the holy face.

use crate::alignment::Score;
use crate::content::ContentFiles;
use crate::test_support::{run, said_text as said};
use crate::world::*;

/// A lit hall: the player at (1, 1), a peaceful kobold beside them at `k` (2, 1), another at `j`
/// (8, 1), and a peaceful skeleton (immune to poison) at `s` (5, 3); a wall at x 14 hides the
/// east part, where a third kobold stands at `h` (20, 2).
const HALL: &str = "\
##############################
#@k.....j.....#..............#
#.............#.....h........#
#....s........#..............#
##############################
";

const K: Pos = Pos::new(2, 1);
const J: Pos = Pos::new(8, 1);
const S: Pos = Pos::new(5, 3);
const H: Pos = Pos::new(20, 2);

/// The fixture: [`HALL`], the player a priest, Callous (the dark answers), with full hit points
/// and some mana, and Blessed (a piety of 1500: release, the hunger use, one answer a prayer).
fn world() -> World {
    let mut files = ContentFiles::builtin();
    files.insert(
        "levels/test_dark.toml",
        &format!(
            "name = \"Test\"\nambient = [120, 120, 120, 0]\nmap = '''\n{HALL}'''\n\
             [legend]\n\"@\" = {{ terrain = \"floor\", spawn = \"player\" }}\n\
             \"k\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n\
             \"j\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n\
             \"h\" = {{ terrain = \"floor\", creature = \"kobold\", faction = \"peaceful\" }}\n\
             \"s\" = {{ terrain = \"floor\", creature = \"skeleton\", faction = \"peaceful\" }}\n"
        ),
    );
    files.insert(
        "scenarios/test_dark.toml",
        "name = \"T\"\nstart_level = \"test_dark\"\n",
    );
    let content = Arc::new(Content::load(&files).expect("fixture content is valid"));
    let mut w = World::new(content, "test_dark", None).expect("world");
    let content = w.content.clone();
    let me = w.player_mut();
    me.rare_mut().alignment = Some(Score::new(-150));
    me.rare_mut().faith = content.faiths().id("dark");
    me.hp = me.max_hp();
    me.edit(&content).mana_base = 20;
    me.mana = 20;
    let dark = content.faiths().id("dark").expect("the Dark");
    // Blessed: every prayer of a test is answered, one thing at a time, and may release.
    (w.state.progress.piety).insert(dark, crate::piety::Piety::new(1500));
    w
}

/// The player turned to the Mynster: the holy face answers them.
fn holy(w: &mut World) {
    let mynster = w.content().faiths().id("mynster").expect("the Mynster");
    w.player_mut().rare_mut().faith = Some(mynster);
    (w.state.progress.piety).insert(mynster, crate::piety::Piety::new(1500));
}

fn at(w: &World, p: Pos) -> ActorId {
    let level = w.state.current_level.clone();
    w.state.actor_at(&level, p).expect("someone there").id
}

fn status(w: &World, id: &str) -> StatusId {
    w.content.status_id(id).expect("a status")
}

/// The degrees of status `id` actor `who` suffers (0: none).
fn degrees(w: &World, who: ActorId, id: &str) -> u16 {
    (w.state.actors[&who].effects.get(status(w, id))).map_or(0, |e| e.severity)
}

/// Actor `who` comes to suffer `degrees` of `id`, caused by `by`.
fn lay(w: &mut World, who: ActorId, id: &str, degrees: u16, by: Option<ActorId>) {
    let status = status(w, id);
    let mut events = Vec::new();
    w.afflict(who, status, degrees, by, &mut events);
}

/// The player catches `id` and it shows at once.
fn sicken(w: &mut World, id: &str) -> crate::content::DiseaseId {
    let disease = w.content.disease_id(id).expect("a disease");
    let player = w.state.player;
    assert!(w.infect(player, disease, None));
    let me = w.player_mut();
    me.rare_held_mut()
        .and_then(|r| r.diseases.get_mut(disease))
        .expect("caught")
        .shown = true;
    disease
}

#[test]
fn the_plague_passes_to_the_nearest_creature_seen() {
    let mut w = world();
    let fever = sicken(&mut w, "filth_fever");
    let shakes = w.content.disease_id("the_shakes").expect("a disease");
    let player = w.state.player;
    assert!(w.infect(player, shakes, None), "a brewing one goes too");
    run(&mut w, "pray");
    assert!(w.state.player().rare().diseases.is_empty());
    assert!(said(&w, "You whisper to the dark."));
    assert!(said(&w, "The sickness leaves you, and finds another."));
    let k = &w.state.actors[&at(&w, K)];
    assert!(k.rare().diseases.has(fever) && k.rare().diseases.has(shakes));
    assert!(
        !k.rare().diseases.get(fever).expect("caught").shown,
        "it incubates"
    );
    assert!(
        !w.state.actors[&at(&w, J)].rare().diseases.has(fever),
        "the nearest only"
    );
}

#[test]
fn the_holy_face_passes_nothing_on() {
    let mut w = world();
    holy(&mut w);
    let fever = sicken(&mut w, "filth_fever");
    run(&mut w, "afflict:poisoned*3 pray");
    assert!(said(&w, "The sickness leaves you."));
    assert!(!w.state.actors[&at(&w, K)].rare().diseases.has(fever));
    w.state.progress.prayer = None;
    run(&mut w, "pray");
    assert_eq!(degrees(&w, at(&w, K), "poisoned"), 0);
}

#[test]
fn the_poison_passes_at_its_degrees_and_an_immune_one_shrugs_it_off() {
    let mut w = world();
    let player = w.state.player;
    lay(&mut w, player, "poisoned", 3, None);
    let had = degrees(&w, player, "poisoned");
    assert!(had > 0);
    run(&mut w, "pray");
    assert_eq!(degrees(&w, player, "poisoned"), 0);
    assert!(said(&w, "The poison leaves you, and finds another."));
    let k = at(&w, K);
    // The kobold's own turn may already have eased it a little.
    let now = degrees(&w, k, "poisoned");
    assert!(now > 0 && now <= had, "{now} of {had}");
    let by = w.state.actors[&k]
        .effects
        .get(status(&w, "poisoned"))
        .and_then(|e| e.by);
    assert_eq!(by, Some(player), "a kill of it is the player's");
    // With the kobolds gone, the skeleton is the nearest seen: immune, it takes nothing.
    for p in [K, J] {
        let id = at(&w, p);
        w.state.actors.remove(&id);
    }
    w.state.progress.prayer = None;
    lay(&mut w, player, "poisoned", 3, None);
    run(&mut w, "pray");
    assert_eq!(degrees(&w, player, "poisoned"), 0);
    assert_eq!(degrees(&w, at(&w, S), "poisoned"), 0);
}

#[test]
fn a_hex_turns_on_its_caster_seen_and_a_holder_is_webbed() {
    let mut w = world();
    let player = w.state.player;
    let (j, h, k) = (at(&w, J), at(&w, H), at(&w, K));
    lay(&mut w, player, "ill_wished", 2, Some(j));
    lay(&mut w, player, "weakened", 2, Some(h));
    lay(&mut w, player, "held", 1, Some(k));
    let held = degrees(&w, player, "held");
    assert!(held > 0);
    run(&mut w, "pray");
    assert!(said(&w, "You are released, and it is returned."));
    for id in ["ill_wished", "weakened", "held"] {
        assert_eq!(degrees(&w, player, id), 0, "{id} released");
    }
    assert!(degrees(&w, j, "ill_wished") > 0, "the hex on its caster");
    assert_eq!(degrees(&w, h, "weakened"), 0, "unseen behind the wall");
    assert!(degrees(&w, k, "webbed") > 0, "the holder webbed");
    assert_eq!(degrees(&w, k, "held"), 0);
}

#[test]
fn the_dark_feeds_to_the_brim() {
    let mut w = world();
    let hunger = w.content.hunger().expect("hunger").states;
    w.edit_player()
        .rare()
        .satiation
        .as_mut()
        .expect("hungers")
        .nutrition = hunger.hungry;
    run(&mut w, "pray");
    assert!(said(&w, "You feel glutted."));
    let fed = w
        .state
        .player()
        .rare()
        .satiation
        .expect("hungers")
        .nutrition;
    // One short of Bloated, less what the prayer's own time digested.
    assert!(fed < hunger.bloated && fed > hunger.satiated, "{fed}");
}
