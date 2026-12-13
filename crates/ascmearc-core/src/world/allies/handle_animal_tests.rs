//! The companion's talents through Handle animal (#2793): Pack tactics, Hunter's bond, and Sic
//! 'em are Wayfarer picks for anyone with the Handle animal and the level they ask; Sic 'em is
//! paid in stamina; the full share of an ally's kill is a talent's (`ally_share`: Beast-bond for
//! anyone, Wild kinship given to the ranger and the druid), never a class's; and the ranger's
//! enhancements (its Handle animal, Animal companion's flank) stack on the shared ones.

use crate::ability::{Ability, Source};
use crate::content::{ClassActive, ContentFiles, CreatureSpawn, Need};
use crate::geom::Pos;
use crate::skills::{SkillId, Trained};
use crate::talent::{Candidate, Refusal, may_take};
use crate::test_support::builtin;
use crate::world::*;
use std::sync::Arc;

/// The three talents, with the Handle animal and the level each asks.
const PICKS: [(&str, u16, u8); 3] = [
    ("pack_tactics", 20, 18),
    ("hunters_bond", 25, 25),
    ("sic", 30, 40),
];

/// A lit hall: a commoner (trained in Handle animal) and a wolf beside them, adopted as their
/// companion, as a tame makes it.
fn commoner_with_a_beast() -> World {
    let level = "name = \"Hall\"\nambient = [255, 255, 255, 0]\nmap = '''\n\
                 ##########\n#........#\n#.@w.....#\n#........#\n##########\n'''\n\
                 [legend]\n\".\" = \"floor\"\n\"#\" = \"wall\"\n\
                 \"@\" = { terrain = \"floor\", spawn = \"player\" }\n\
                 \"w\" = { terrain = \"floor\", creature = \"wolf\", faction = \"wildlife\" }\n";
    let mut files = ContentFiles::builtin();
    files.insert("levels/hall.toml", level);
    files.insert(
        "scenarios/hall.toml",
        "name = \"Hall\"\nstart_level = \"hall\"\n\
         character = { race = \"human\", gender = \"male\", class = \"commoner\" }\n",
    );
    let content = Arc::new(Content::load(&files).expect("test content is valid"));
    let mut w = World::new(content, "hall", Some(7)).expect("world");
    let wolf = (w.state.actors.values())
        .find(|a| w.content().creature(a.creature).id == "wolf")
        .map(|a| a.id)
        .expect("the wolf");
    w.adopt(wolf).expect("adopted");
    assert_eq!(w.companion(), Some(wolf));
    w
}

/// Picks talent `id` as a level's pick does: held, and what it hands out handed out.
fn pick(w: &mut World, id: &str) {
    let content = w.content.clone();
    let def = content
        .talents()
        .get(content.talents().id(id).expect("shipped"));
    let level = w.player_level();
    let me = w.player_mut();
    me.take_talent(&content, id, None);
    crate::world::classes::class::hand_out(&content, me, def, level);
}

fn kobold_at(w: &mut World, p: Pos) -> ActorId {
    let spawn = CreatureSpawn {
        creature: w.content().creature_id("kobold").expect("kobold"),
        faction: None,
        alignment: None,
        npc: None,
        pos: p,
        route: Vec::new(),
        carry: Vec::new(),
        equipment: Default::default(),
        rolls_gear: false,
        asleep: false,
        status: Vec::new(),
    };
    let (content, level) = (w.content.clone(), w.state.current_level.clone());
    let id = crate::world::levels::travel::make_creature(&mut w.state, &content, &level, &spawn);
    w.state.actors.get_mut(&id).unwrap().hp = 100_000;
    id
}

/// `actor`'s skill `id` trained at `value`.
fn set_skill(actor: &mut Actor, id: SkillId, value: u16) {
    let content = crate::test_support::builtin();
    let mut all: Vec<(SkillId, Trained)> = actor.skills.iter().filter(|(s, _)| *s != id).collect();
    all.push((
        id,
        Trained {
            value: u8::try_from(value).unwrap_or(u8::MAX),
            marks: 0,
        },
    ));
    actor.edit(&content).skills = all.into_iter().collect();
}

fn stamina(w: &World) -> Option<u16> {
    let id = w.content().resource_id("stamina").expect("stamina");
    w.state.player().rare().resources.get(id).map(|p| p.value)
}

#[test]
fn the_companion_talents_are_wayfarer_picks_asking_handle_animal_and_a_level() {
    let content = builtin();
    let book = content.talents();
    let wayfarer = book.tree_id("wayfarer").expect("the Wayfarer tree");
    let handle = content.skill_id("handle_animal").expect("Handle animal");
    let w = commoner_with_a_beast();
    for (id, value, level) in PICKS {
        let def = book.get(book.id(id).expect("shipped"));
        assert_eq!(def.tree, wayfarer, "{id}");
        assert!(!def.granted, "{id}");
        let needs: Vec<Need> = def.needs.iter().collect();
        assert!(
            needs.contains(&Need::Skill(handle, value)),
            "{id}: {needs:?}"
        );
        assert!(needs.contains(&Need::Level(level)), "{id}: {needs:?}");
        // A commoner with the skill at that value and the level may take it; short of either, not.
        let mut me = w.state.player().clone();
        set_skill(&mut me, handle, value);
        let character = w.state.character.as_ref();
        let ok = Candidate::player(&content, &me, character, level);
        assert!(may_take(&content, &ok, def, None).is_ok(), "{id}");
        let young = Candidate::player(&content, &me, character, level - 1);
        assert!(matches!(
            may_take(&content, &young, def, None),
            Err(Refusal::Unmet(_))
        ));
        set_skill(&mut me, handle, value - 1);
        let green = Candidate::player(&content, &me, character, level);
        assert!(matches!(
            may_take(&content, &green, def, None),
            Err(Refusal::Unmet(_))
        ));
    }
}

#[test]
fn a_commoner_with_a_tamed_beast_flanks_with_it_under_pack_tactics() {
    let mut w = commoner_with_a_beast();
    let (me, wolf) = (w.state.player().pos, w.companion().unwrap());
    let foe = kobold_at(&mut w, Pos::new(me.x + 1, me.y + 1));
    let player = w.state.player;
    let base = w.state.player().melee(w.content());
    let added = |w: &World, who| {
        let p = w.pack_blow(who, foe, crate::action::AttackKind::Melee, base.clone());
        p.to_hit - base.to_hit
    };
    assert_eq!((added(&w, player), added(&w, wolf)), (0, 0));
    pick(&mut w, "pack_tactics");
    assert_eq!((added(&w, player), added(&w, wolf)), (2, 2));
}

#[test]
fn a_commoner_with_a_tamed_beast_shares_its_sight_under_hunters_bond() {
    let mut w = commoner_with_a_beast();
    assert!(!w.state.player().talent_mods(w.content()).beast.shared_sight);
    pick(&mut w, "hunters_bond");
    let mods = w.state.player().talent_mods(w.content()).into_owned();
    assert!(mods.beast.shared_sight && mods.beast.shared_buffs);
}

#[test]
fn a_commoner_sets_their_tamed_beast_on_a_foe_for_stamina_from_the_allies_group() {
    let mut w = commoner_with_a_beast();
    let foe_at = Pos::new(7, 2);
    let foe = kobold_at(&mut w, foe_at);
    pick(&mut w, "sic");
    // Sic 'em is an order to the beast, listed with the orders, paid from the stamina every
    // character holds.
    let full = stamina(&w).expect("stamina");
    assert!(full >= 5);
    *w.perception = crate::perception::Perception::compute(&w.state, &w.content, &mut w.lights);
    let row = (w.perception().abilities().into_iter())
        .find(|a| a.ability == Ability::Class(ClassActive::Sic))
        .expect("Sic 'em in the menu");
    assert_eq!(row.source, Source::Ally);
    assert_eq!(row.unavailable, None);
    let mut events = Vec::new();
    let spent = w.use_class_at(ClassActive::Sic, foe_at, &mut events);
    assert!(matches!(spent, Spent::Turn(_)), "{spent:?}");
    assert_eq!(stamina(&w), Some(full - 5));
    let wolf = w.companion().unwrap();
    let data = w.state.actors[&wolf].companion().expect("a companion");
    assert_eq!(data.quarry, Some(foe));
}

#[test]
fn an_allys_kill_pays_in_full_by_a_talent_not_a_class() {
    let mut w = commoner_with_a_beast();
    assert_eq!(w.ally_share(), 50, "the allies' ally_percent");
    pick(&mut w, "beast_bond");
    assert_eq!(
        w.ally_share(),
        100,
        "Beast-bond: anyone's way to the full share"
    );
    for class in ["ranger", "druid"] {
        let content = builtin();
        let def = content.class(class).expect("the class");
        let given = (def.abilities.iter()).any(|(l, id)| *l == 1 && id == "wild_kinship");
        assert!(given, "{class} is given Wild kinship at level 1");
    }
}

#[test]
fn the_rangers_bond_stacks_on_the_shared_talents() {
    let spec: crate::character::CharacterSpec = "human,male,ranger".parse().expect("a ranger");
    let spec = spec.with_talents(vec!["keen_ears".into(), "lean".into(), "healthy".into()]);
    let mut w =
        World::start_run(builtin(), "showcase", Some(7), Some(&spec), None, true).expect("world");
    let handle = w
        .content()
        .skill_id("handle_animal")
        .expect("Handle animal");
    let value = (w.state.player().skills.value(handle)).expect("trained");
    assert!(
        value >= 12,
        "the ranger's Handle animal starts at 2d6+10: {value}"
    );
    // Animal companion: a flank from the first turn, and the full share (Wild kinship).
    assert_eq!(
        w.state.player().talent_mods(w.content()).beast.pack_tactics,
        1
    );
    assert_eq!(w.ally_share(), 100);
    pick(&mut w, "pack_tactics");
    assert_eq!(
        w.state.player().talent_mods(w.content()).beast.pack_tactics,
        3
    );
}
