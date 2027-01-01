//! What the map tests read off a generated level, named from `crate::test_support`: they live
//! here because they reach what only `mapgen` sees.

use super::*;
use crate::content::Turn;
use ascmearc_floors::search;

/// The cells of `level` the player walks to from `from` ([`search::reach`]: 8 ways, a diagonal
/// between two walls too), over the cells that are a `way`: a test says itself whether a door, a
/// secret, or water is one ([`open_ground`], [`any_way`]).
pub(crate) fn walked(level: &LevelTemplate, from: Pos, way: impl Fn(Pos) -> bool) -> Grid<bool> {
    let (w, h) = (level.terrain.width(), level.terrain.height());
    search::reach(w, h, [from], way)
}

/// Every floor a generator makes of every branch of `content`, each with the campaign whose run
/// reaches it: of an endless branch its first two, those with a row of their own, and the
/// thirtieth; of a portal branch the first Pit's, which stand for them all.
pub(crate) fn floors(content: &Content) -> Vec<(&str, String)> {
    let depths = |def: &DungeonDef| -> Vec<u32> {
        match def.endless {
            Some(_) => (def.depths().chain([2, 30]).chain(def.pinned_floors())).collect(),
            None => (def.first_generated()..=def.depth).collect(),
        }
    };
    (content.dungeons())
        .flat_map(|def| {
            let mut depths = depths(def);
            depths.sort_unstable();
            depths.dedup();
            depths.into_iter().map(move |depth| {
                let id = match def.portal {
                    Some(_) => def.pit_level_id(1, depth),
                    None => def.level_id(depth),
                };
                (def.campaign.as_deref().unwrap_or("showcase"), id)
            })
        })
        .collect()
}

/// Whether `p` of `level` is ground the player walks on as it is, no door opened.
pub(crate) fn open_ground(level: &LevelTemplate, p: Pos) -> bool {
    (level.terrain.get(p)).is_some_and(|t| crate::test_support::CONTENT.terrain(*t).walkable)
}

/// Whether `p` of `level` is a way to a player who opens every door, a locked one too, and finds
/// every secret one: never deep water.
pub(crate) fn any_way(level: &LevelTemplate, p: Pos) -> bool {
    let content = &crate::test_support::CONTENT;
    level.secrets.contains_key(&p)
        || (level.terrain.get(p)).is_some_and(|t| content.terrain(*t).is_way())
}

/// Every room `vault` may be: each of its sizes with each run of its doors as many as it asks for.
pub(crate) fn drawings(vault: &Vault) -> Vec<Vault> {
    (std::iter::once(vault).chain(&vault.grown))
        .flat_map(|v| {
            v.entrances
                .windows(v.doors)
                .map(|doors| v.with_doors(doors))
        })
        .collect()
}

/// Every way `vault` lies stamped on `level`: its top-left corner and its turn. Its terrain is
/// read as it was laid: open ground (`void`) stamps nothing, and shallows the floor graded deeper
/// (`shallows.rs`) are still its `shallow_water`, a lair's hidden way down its staircase.
pub(crate) fn stamps(level: &LevelTemplate, vault: &Vault) -> Vec<(Pos, Turn)> {
    let void = crate::test_support::CONTENT.terrain_id("void");
    let mut ground = level.terrain.clone();
    let mut count = BTreeMap::new();
    for (p, t) in level.terrain.iter() {
        let hidden = level.hidden.get(&p).map(|h| h.terrain);
        let laid = hidden.unwrap_or_else(|| shallows::laid(*t));
        ground.set(p, laid);
        *count.entry(laid).or_insert(0) += 1;
    }
    let mut found = Vec::new();
    for turn in Turn::ALL {
        let turned = vault.turned(turn);
        let v = &turned.template.terrain;
        let cells: Vec<_> = v.iter().filter(|(_, t)| Some(**t) != void).collect();
        // Looked for only where the rarest of its terrains lies: most vaults have one of their own.
        let rarest = cells.iter().min_by_key(|(_, t)| count.get(t));
        let (own, rare) = *rarest.expect("a vault has cells");
        for (p, _) in ground.iter().filter(|(_, t)| *t == rare) {
            let at = Pos::new(p.x - own.x, p.y - own.y);
            let end = Pos::new(at.x + v.width() - 1, at.y + v.height() - 1);
            let on = |(q, t): &(Pos, &TerrainId)| {
                ground.get(Pos::new(at.x + q.x, at.y + q.y)) == Some(*t)
            };
            if ground.in_bounds(at) && ground.in_bounds(end) && cells.iter().all(on) {
                found.push((at, turn));
            }
        }
    }
    found
}
