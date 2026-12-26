// Copyright © 2026 Janne Lê Forsell. Part of Ascmearc: https://github.com/jannef/ascmearc
// Licensed under the GNU General Public License, version 3 only, with additional terms under
// its section 7(b): see LICENSE and NOTICE in this crate's directory.
//! `cargo xtask balance duel OLD=NEW...`: what a change of creatures does to a fight
//! (docs/dev/balance.md). It sets the two types of each pair on each other, their sides and which
//! of them comes first swapped from seed to seed, then each on a character who walks up to it.
//! `duel --levels 10,20 ID...`: what rises with the player (a shopkeeper, a beast one could keep,
//! a band's member), raised for a player of each level, on a warrior of that level.

use super::keeper::{self, Side};
use super::rig::{self, LIT, PIT, START};
use ascmearc_simulation::burden::Burden;
use ascmearc_simulation::content::Content;
use ascmearc_simulation::world::Actor;
use ascmearc_simulation::{Action, Dir, Pos, World};
use std::path::Path;
use std::sync::Arc;

/// The longest a fight is followed, in turns; one still going then is no one's win, nor is one
/// that kills both.
const LONGEST: u32 = 400;
const APART: u8 = 6;

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let (mut seeds, mut files) = (200, ascmearc_assets::files());
    let (mut added, mut hero, mut pairs) = (Vec::new(), None, Vec::new());
    let (mut from, mut levels, mut risen) = (APART, Vec::new(), Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--seeds" => seeds = value()?.parse().map_err(|_| "--seeds needs a count")?,
            "--from" => from = value()?.parse().map_err(|_| "--from needs cells")?,
            "--levels" => {
                levels = (value()?
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>())
                .map_err(|_| "--levels needs levels")?;
            }
            "--as" => {
                let who = value()?.as_str();
                hero = Some(
                    who.split_once(':')
                        .map_or((who, None), |(w, s)| (w, Some(s))),
                );
            }
            "--content-dir" => {
                let dir = Path::new(value()?);
                files = ascmearc_assets::from_dir(dir).map_err(|e| e.to_string())?;
            }
            "--creatures" => {
                for file in std::fs::read_dir(value()?).map_err(|e| e.to_string())? {
                    let path = file.map_err(|e| e.to_string())?.path();
                    added.push(std::fs::read_to_string(path).map_err(|e| e.to_string())?);
                }
            }
            _ if !levels.is_empty() => risen.push(arg.as_str()),
            _ => pairs.push(
                arg.split_once('=')
                    .ok_or(format!("`{arg}` is no OLD=NEW"))?,
            ),
        }
    }
    for (i, text) in added.iter().enumerate() {
        files.insert(&format!("data/creatures/zz_{i}.toml"), text);
    }
    let content = rig::content_of(files)?;
    for id in (pairs.iter().flat_map(|&(old, new)| [old, new])).chain(risen.iter().copied()) {
        content
            .creature_id(id)
            .ok_or(format!("no creature `{id}`"))?;
    }
    if let Some(spell) = hero.and_then(|h| h.1) {
        content
            .spell_id(spell)
            .ok_or(format!("no spell `{spell}`"))?;
    }
    if !risen.is_empty() {
        rising(&content, seeds, &risen, &levels);
        return Ok(());
    }
    let who = hero.map_or("Warrior", |h| h.0);
    println!(
        "| Creature | Level | Hit points | To hit | Damage + | Defence | Won against the other | \
         {who} won | Their hit points left |\n|---|---|---|---|---|---|---|---|---|"
    );
    for (old, new) in pairs {
        let won: Vec<_> = (1..=seeds)
            .map(|s: u64| match s.is_multiple_of(2) {
                true => between(&content, s, [old, new]),
                // The second of two equals wins about three duels in five.
                false => between(&content, s, [new, old]).map(|won| !won),
            })
            .collect();
        for (id, first) in [(old, true), (new, false)] {
            let level = content
                .creature(content.creature_id(id).expect("asked"))
                .level;
            let made: Vec<[f64; 4]> = (1..=seeds).map(|s| numbers(&content, s, id)).collect();
            let number = |n: usize| mean(made.iter().map(|m| m[n]));
            let left: Vec<f64> = (1..=seeds)
                .filter_map(|s| against(&content, s, (id, from), level, hero))
                .collect();
            println!(
                "| `{id}` | {level} | {:.0} | {:.1} | {:.1} | {:.1} | {:.0} % | {:.0} % | {:.0} % |",
                number(0),
                number(1),
                number(2),
                number(3),
                100.0 * mean(won.iter().map(|&w| f64::from(u8::from(w == Some(first))))),
                100.0 * mean(left.iter().map(|&l| f64::from(u8::from(l > 0.0)))),
                100.0 * mean(left.iter().copied()),
            );
        }
    }
    Ok(())
}

/// The table of `ids` raised for a player of each of `levels`.
fn rising(content: &Arc<Content>, seeds: u64, ids: &[&str], levels: &[u8]) {
    println!(
        "| Creature | Player's level | Its level | Hit points | To hit | Damage | Defence | \
         Warrior won | Their hit points left | Its hit points left | Turns |\n\
         |---|---|---|---|---|---|---|---|---|---|---|"
    );
    for (id, &level) in ids
        .iter()
        .flat_map(|id| levels.iter().map(move |l| (id, l)))
    {
        let fights: Vec<Risen> = (1..=seeds)
            .filter_map(|s| rise(content, s, id, level))
            .collect();
        let Some(first) = fights.first() else {
            continue;
        };
        let mean = |n: fn(&Risen) -> f64| mean(fights.iter().map(n));
        println!(
            "| `{id}` | {level} | {} | {:.0} | {:.1} | {} | {:.1} | {:.0} % | {:.0} % | {:.0} % | {:.0} |",
            first.level,
            mean(|f| f.numbers[0]),
            mean(|f| f.numbers[1]),
            first.damage,
            mean(|f| f.numbers[3]),
            100.0 * mean(|f| f64::from(u8::from(f.left[0] > 0.0))),
            100.0 * mean(|f| f.left[0]),
            100.0 * mean(|f| f.left[1]),
            mean(|f| f.turns),
        );
    }
}

/// One fight of a creature raised for the player's level: its numbers (as [`numbers`]'), its
/// first one's damage in words, and the part of the warrior's and of its hit points left.
struct Risen {
    level: u8,
    numbers: [f64; 4],
    damage: String,
    left: [f64; 2],
    turns: f64,
}

/// Creature `id`, raised to `level` (a shopkeeper keeps pace by itself), outraged, against a
/// warrior of `level` who walks up to it. `None`: neither fell.
fn rise(content: &Arc<Content>, seed: u64, id: &str, level: u8) -> Option<Risen> {
    let mut w = keeper::armed(content, (LIT, seed), Side::Warrior, &keeper::kit(level));
    let at = Pos::new(START.x + i32::from(APART), START.y);
    rig::act(&mut w, &format!("summon:{id}@{},{}", at.x, at.y));
    let (foe, player) = (rig::at(&w, at)?, w.player_id());
    let outraged = content.factions().id("outraged");
    let mut w = rig::edit(w, |actors| {
        let them = actors.get_mut(&foe).expect("it stands");
        them.rare_mut().faction_override = outraged;
        them.grow_to(content, level);
        rig::ungrade(content, actors, player);
    });
    let them = rig::actor(&w, foe)?;
    let (level, numbers) = (them.own_level, of(content, them));
    let damage = format!("{}+{}", them.melee(content).damage, numbers[2]);
    for turn in 1..=LONGEST {
        let part = |a: &Actor| f64::from(a.hp) / f64::from(a.max_hp());
        let me = rig::actor(&w, player)?;
        let them = rig::actor(&w, foe);
        if w.run_over() || them.is_none() {
            let mine = if w.run_over() { 0.0 } else { part(me) };
            return Some(Risen {
                level,
                numbers,
                damage,
                left: [mine, them.map_or(0.0, part)],
                turns: f64::from(turn),
            });
        }
        let step = Action::Move(Dir::toward(me.pos, them?.pos)?);
        if !w.apply(&step).took_turn {
            w.apply(&Action::Wait);
        }
    }
    None
}

fn mean(of: impl Iterator<Item = f64>) -> f64 {
    super::mean(&of.collect::<Vec<_>>()).unwrap_or(f64::NAN)
}

/// Creature `id` as a level makes it, at its plain grade: hit points, and in melee its to-hit, its
/// damage bonus, and its Defence.
fn numbers(content: &Arc<Content>, seed: u64, id: &str) -> [f64; 4] {
    let at = Pos::new(16, 5);
    let w = summoned(content, seed, &[(id, at)]);
    let made = rig::at(&w, at).and_then(|a| rig::actor(&w, a));
    of(content, made.expect("it stands"))
}

/// The [`numbers`] of `actor`.
fn of(content: &Content, actor: &Actor) -> [f64; 4] {
    let blow = actor.melee(content);
    let defence = actor.defence(content, Burden::Unburdened).total();
    [actor.max_hp(), blow.to_hit, blow.bonus, defence].map(f64::from)
}

/// A run in the pit with `creatures` standing in it, plain and unhurt.
fn summoned(content: &Arc<Content>, seed: u64, creatures: &[(&str, Pos)]) -> World {
    let mut w = rig::start(content, PIT, seed, "human,warrior");
    for (id, at) in creatures {
        rig::act(&mut w, &format!("summon:{id}@{},{}", at.x, at.y));
    }
    let player = w.player_id();
    rig::edit(w, |actors| rig::ungrade(content, actors, player))
}

/// Whether the first of `ids` outlives the second.
fn between(content: &Arc<Content>, seed: u64, ids: [&str; 2]) -> Option<bool> {
    let mut cells = [Pos::new(10, 5), Pos::new(10 + i32::from(APART), 5)];
    if (seed / 2).is_multiple_of(2) {
        cells.reverse();
    }
    let w = summoned(content, seed, &[(ids[0], cells[0]), (ids[1], cells[1])]);
    let them = cells.map(|at| rig::at(&w, at).expect("it stands"));
    let mut w = rig::edit(w, |actors| {
        for (id, side) in them.iter().zip(["kobolds", "arena_rats"]) {
            let actor = actors.get_mut(id).expect("it stands");
            actor.rare_mut().faction_override = content.factions().id(side);
        }
    });
    for _ in 0..LONGEST {
        w.apply(&Action::Wait);
        match them.map(|id| rig::actor(&w, id).is_some()) {
            [true, true] => {}
            // One dead of the other's death throes.
            [false, false] => return None,
            [first, _] => return Some(first),
        }
    }
    None
}

/// The part of their hit points left to `hero` (a starting character, with the spell they cast), or
/// to a warrior of `level`, once creature `id`, `from` cells off as it begins, is dead; 0 if they are.
fn against(
    content: &Arc<Content>,
    seed: u64,
    (id, from): (&str, u8),
    level: u8,
    hero: Option<(&str, Option<&str>)>,
) -> Option<f64> {
    let mut w = match hero {
        Some((who, _)) => rig::start(content, LIT, seed, who),
        None => keeper::armed(content, (LIT, seed), Side::Warrior, &keeper::kit(level)),
    };
    let at = Pos::new(START.x + i32::from(from), START.y);
    rig::act(&mut w, &format!("summon:{id}@{},{}", at.x, at.y));
    let (foe, player) = (rig::at(&w, at)?, w.player_id());
    let mut w = rig::edit(w, |actors| rig::ungrade(content, actors, player));
    for _ in 0..LONGEST {
        let me = rig::actor(&w, player)?;
        let Some(them) = rig::actor(&w, foe) else {
            return Some(f64::from(me.hp) / f64::from(me.max_hp()));
        };
        let (step, there) = (Action::Move(Dir::toward(me.pos, them.pos)?), them.pos);
        let cast = (hero.and_then(|h| h.1)).map(|s| Action::Cast(s.into(), Some(there)));
        // Out of mana or of reach, they strike or step closer.
        if !cast.is_some_and(|c| w.apply(&c).took_turn) {
            w.apply(&step);
        }
        if w.run_over() {
            return Some(0.0);
        }
    }
    None
}
