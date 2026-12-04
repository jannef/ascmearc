//! The ways every run has, for the marks of the run's rule 2 (`seal_run.rs`): which levels a run
//! started on one level can always reach, whatever it draws and whatever quests it is given.
//!
//! A way every run has is a hand-made level's stairs (`to`), a branch's floor to the next one up
//! or down, a branch's `above`, `below`, and `bottom`, the way up that a branch's `below` gives
//! the level it leads to, and a tower's clearing and top. Not followed: a hidden location (a
//! quest reveals it, and some runs never get that quest: Wat's Wanted reveals one lair in four),
//! a branch's hidden way down, burial stairs (they open once a crypt is full), and a portal.
//! An endless branch is one place, its first floor: only that floor stays. A run started on a
//! branch's first floor climbs out only where the game makes its `<` lead whoever entered it
//! (`above`, or an endless branch's and a way up's way in): a plain branch's leads where the run
//! came from, and a run that started there came from nowhere.

use super::{Content, parse_branch_level};
use std::collections::{BTreeMap, BTreeSet};

/// The ways between levels, by the level they lead from.
pub(super) struct Ways(BTreeMap<String, BTreeSet<String>>);

impl Ways {
    pub(super) fn new(content: &Content) -> Self {
        let mut ways = Ways(BTreeMap::new());
        for level in content.levels.values() {
            for to in level.stairs.iter().filter_map(|s| s.to.as_deref()) {
                ways.add(&level.id, &place(content, to));
            }
        }
        for def in content.dungeons() {
            if def.portal.is_some() {
                continue;
            }
            // The first floor's `<` (`mapgen::generate_for`): to `above`, or for an endless
            // branch and a way up, to the branch's way in, however it was entered.
            let first = def.level_id(1);
            let out = (def.endless.is_some() || def.below.is_some())
                .then(|| content.way_into(&first))
                .flatten();
            if let Some(up) = def.above.as_deref().or(out) {
                ways.add(&first, &place(content, up));
            }
            if def.endless.is_some() {
                continue;
            }
            let n = def.depth;
            for d in 1..n {
                ways.both(&def.level_id(d), &def.level_id(d + 1));
            }
            if let Some(below) = &def.below {
                ways.both(&def.level_id(n), &place(content, below));
            }
            if let Some(bottom) = &def.bottom {
                ways.add(&def.level_id(n), bottom);
            }
            if let Some(tower) = &def.tower {
                match n {
                    0 => ways.both(&tower.clearing, &tower.top),
                    _ => {
                        ways.both(&tower.clearing, &def.level_id(1));
                        ways.both(&def.level_id(n), &tower.top);
                    }
                }
            }
        }
        ways
    }

    fn add(&mut self, from: &str, to: &str) {
        (self.0.entry(from.to_string()).or_default()).insert(to.to_string());
    }

    fn both(&mut self, a: &str, b: &str) {
        self.add(a, b);
        self.add(b, a);
    }

    /// The levels a run started on `start` reaches by these ways, `start` included.
    pub(super) fn reach(&self, content: &Content, start: &str) -> BTreeSet<String> {
        let start = place(content, start);
        let mut seen = BTreeSet::from([start.clone()]);
        let mut next = vec![start];
        while let Some(at) = next.pop() {
            for to in self.0.get(&at).into_iter().flatten() {
                if seen.insert(to.clone()) {
                    next.push(to.clone());
                }
            }
        }
        seen
    }
}

/// The place level `id` is in the walk: an endless branch's floor is its first floor.
pub(super) fn place(content: &Content, id: &str) -> String {
    match parse_branch_level(id).and_then(|(b, _)| content.dungeon(b)) {
        Some(def) if def.endless.is_some() => def.level_id(1),
        _ => id.to_string(),
    }
}
