//! The wall faces found once for every source against the rule as it was: each source
//! stepping round its own lit cells, on whole levels of the built-in content.

use super::*;
use crate::content::LevelKind;
use crate::perception::seeing::{Seeing, line_of_sight};
use crate::perception::{Sight, Viewing};
use crate::test_support;
use crate::world::World;

/// Each source's wall faces as the rule found them before the faces were shared: the walls round every cell it
/// lights that the player sees, sorted, deduped, each lit at its own distance.
fn walked(v: &Viewing, los: &Los, seeing: &Seeing, lighting: &Lighting) -> Vec<Vec<(Pos, Light)>> {
    let sight = &seeing.sight;
    let is_seen = |q: Pos| sight.get(q) == Some(&Sight::Seen);
    let is_face = |w: Pos| v.is_opaque(w) && (los.lit(w) || sight.get(w) == Some(&Sight::Edge));
    let light_at = |key: u64, emitter: Emitter, w: Pos| {
        let light = match emitter {
            Emitter::Point { pos, preset } => {
                let preset = v.content.light(preset);
                falloff(preset.color, preset.radius.max(0), w.dist2(pos))
            }
            Emitter::Sun(_) | Emitter::Moon(_) => (lighting.beams.iter())
                .find(|(k, _, _)| *k == key)
                .map_or(Light::DARK, |(_, _, beam)| beam.at(w)),
        };
        v.shade(w, v.eye.perceive(light))
    };
    (lighting.lit.iter())
        .map(|source| {
            let mut faces: Vec<Pos> = (source.cells.iter())
                .filter(|(q, _)| is_seen(*q))
                .flat_map(|(q, _)| Dir::ALL.map(|d| q.step(d)))
                .filter(|w| is_face(*w))
                .collect();
            faces.sort();
            faces.dedup();
            (faces.into_iter())
                .map(|w| (w, light_at(source.key, source.emitter, w)))
                .filter(|(_, light)| !light.is_dark())
                .collect()
        })
        .collect()
}

/// The light step of `Perception::compute` on `world`, to its wall faces; returns how many
/// sources light a face.
fn check(world: &World) -> usize {
    let (state, content) = (world.state(), world.content());
    let level = state.current();
    let talents = state.player().talent_mods(content);
    let v = Viewing {
        state,
        content,
        level,
        viewer: state.player().pos,
        talents: &talents,
        eye: state.eyes(content),
        sky: state.sky(content),
        overworld: level.record.kind == LevelKind::Overworld,
    };
    let mut lights = LightCache::default();
    let los = line_of_sight(&v);
    let mut lighting = light(&v, &los, &mut lights);
    let seeing = Seeing::see(&v, &los, &lighting.light, &mut lights);
    let expected = walked(&v, &los, &seeing, &lighting);
    lighting.light_faces(&v, &los, &seeing);
    let found: Vec<Vec<(Pos, Light)>> = (lighting.lit.iter()).map(|s| s.faces.clone()).collect();
    assert_eq!(found, expected, "each source's wall faces");
    found.iter().filter(|faces| !faces.is_empty()).count()
}

#[test]
fn wall_faces_found_once_match_each_sources_walk_round_its_cells() {
    for scenario in ["showcase", "arena", "glow", "castle", "forest", "depths"] {
        let world = test_support::world(scenario);
        let lighting = check(&world);
        assert!(lighting > 0, "{scenario}: some source lights a wall face");
    }
}
