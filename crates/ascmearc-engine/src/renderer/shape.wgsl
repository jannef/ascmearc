// Shape light (#2293): a lit glyph lit from its sides, the half toward a brighter side a touch
// brighter, and the half away from it a touch darker unless its own side is lit too. Joined
// before the console (`console.wgsl`, the map's glyphs) and the free glyphs (`free_glyph.wgsl`,
// the creatures and the scenes' dabs), so a glyph is lit the same in either: the one function
// both call. The painted highlights below are joined the same way; `sdf.wgsl` comes before it.

// How much brighter the ink is at a point than its light alone makes it, as a factor: `sides`
// how much brighter the light is on the glyph's left, right, top, and bottom than on it (each 0
// to 1; `light_sides` in `lighting.wgsl`), `across` where the pixel is in its cell (-1 to 1 from
// the middle to either edge, in the screen's directions). Each half takes its own side, less what
// the far side has more: by one light, the near half up to `tilt` more and the far half as much
// less; between two alike, both outer halves brighter and the middle as it was. Exactly 1 where
// the light is even; never below 0, so a far edge at full tilt goes dark, not past black.
fn shape_gain(sides: vec4<f32>, across: vec2<f32>, tilt: f32) -> f32 {
    let a = clamp(across, vec2(-1.0), vec2(1.0));
    // The side each half faces and the one it turns from: x for the left and right halves, y
    // for the top and bottom ones.
    let near = vec2(select(sides.x, sides.y, a.x > 0.0), select(sides.z, sides.w, a.y > 0.0));
    let far = vec2(select(sides.y, sides.x, a.x > 0.0), select(sides.w, sides.z, a.y > 0.0));
    let lit = near - max(far - near, vec2(0.0));
    return max(1.0 + tilt * dot(abs(a), lit), 0.0);
}

// `color` (linear, lit) times `gain` (`shape_gain`), its hue kept and its brightest channel
// never past 1, so shape light alone makes nothing bloom; a glyph already past 1 (a glowing
// one, a light of its own) is left as it is.
fn shape_lit(color: vec3<f32>, gain: f32) -> vec3<f32> {
    let peak = max(color.r, max(color.g, color.b));
    if peak > 1.0 {
        return color;
    }
    let shaped = color * gain;
    return shaped / max(max(shaped.r, max(shaped.g, shaped.b)), 1.0);
}

// Painted highlights (#3419): a few small bright points on a shiny thing's ink where it
// catches the light, as a miniature painter paints non-metallic metal: on the edges that face
// the light, and most at the ends, corners, and bends there. Of `SHEEN_GRID` places over the
// cell, each with ink within `SHEEN_REACH` (the atlas's distance field, `sdf.wgsl`) is moved
// onto the ink's edge and scores by:
// - how squarely that edge faces the way the light comes from (`way`: `sheen_way`);
// - how convex the ink is there: the edge's own line, `SHEEN_BEND` cell widths away each way
//   along it, is outside the ink at an end, a corner, or the outer side of a bend, and stays on
//   the edge along a straight run; weighted `SHEEN_CORNER`;
// - where it is in the cell: the cell read as a rounded boss (its rim tilted `SHEEN_DOME` off
//   level) lit from that way at `SHEEN_LIFT` up for each step across and seen from above, whose
//   Blinn-Phong lobe (`SHEEN_SPREAD`) favours the side toward the light.
// The best place takes a spot, and so do up to `SHEEN_SPOTS` - 1 others that are a local best
// scoring at least `keep` as well: a curve facing the light gleams along it in a few points, a
// straight stroke's light gathers at its ends and corners, never a smear along it. The spots
// slide round the glyph as the light moves. How shine paints (Phong 1975, Blinn 1977; a lobe
// is as wide as 1/sqrt(n), Walter et al. 2007): a spot is always a small point (`SHEEN_SIZE`,
// its radius in cell widths, from shine 0 to 1); a shinier thing's are sharper, brighter by
// the shine's square (`SHEEN_BRIGHT`, times the light; the ink is kept within 1), so a middling
// shine is dimmer, not broader, and more (`keep` from 1 to `SHEEN_KEEP`).
const SHEEN_DOME: f32 = 1.0;
const SHEEN_LIFT: f32 = 0.5;
const SHEEN_SPREAD: f32 = 4.0;
const SHEEN_GRID: vec2<i32> = vec2(4, 8);
const SHEEN_REACH: f32 = 0.15;
const SHEEN_BEND: f32 = 0.15;
const SHEEN_CORNER: f32 = 6.0;
const SHEEN_SPOTS: i32 = 3;
const SHEEN_SIZE: vec2<f32> = vec2(0.13, 0.1);
const SHEEN_BRIGHT: vec2<f32> = vec2(0.15, 3.0);
const SHEEN_KEEP: f32 = 0.6;
// From this shine (cut gems, gold, silver) an object's brightest spot also takes a small
// four-pointed star: thin arms (`SHEEN_STAR`'s second, half their width) along the cell's axes,
// fading over `SHEEN_STAR`'s first (cell widths), drawn over the background too.
const SHEEN_STAR_FROM: f32 = 0.9;
const SHEEN_STAR: vec2<f32> = vec2(0.15, 0.05);
// How much of the thing's own colour a highlight takes, the rest white.
const SHEEN_TINT: f32 = 0.35;

// The way the light comes from, by shape light's `sides` (`light_sides`): toward the brighter
// sides, as long as they are bright (at most 1); none in even light.
fn sheen_way(sides: vec4<f32>) -> vec2<f32> {
    let way = vec2(sides.y - sides.x, sides.w - sides.z);
    return way * min(1.0, 1.0 / max(length(way), 1e-6));
}

// The spots on the glyph in the distance field's slot `slot` (`sdf_outside`'s `field` to
// `scale`) in a `cell` sized cell, of a thing of `shine` (0 to 1) lit from `way` (`sheen_way`,
// in the glyph's own frame): each its place (pixels of the cell), its strength (0: none), and
// its radius in pixels. The same for every pixel of a glyph: a free glyph finds them once, in
// its vertex shader.
fn sheen_spots(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    sdf_cell: vec2<f32>,
    scale: f32,
    cell: vec2<f32>,
    way: vec2<f32>,
    shine: f32,
) -> array<vec4<f32>, 3> {
    var found = array<vec4<f32>, 3>();
    let strength = length(way);
    if shine <= 0.0 || strength < 1e-3 {
        return found;
    }
    let toward = way / strength;
    let half_way = normalize(normalize(vec3(toward, SHEEN_LIFT)) + vec3(0.0, 0.0, 1.0));
    // Each place's score and its spot on the ink's edge.
    var catches: array<f32, 32>;
    var spots: array<vec2<f32>, 32>;
    var best = 0.0;
    for (var i = 0; i < 32; i++) {
        let at = sheen_place(i, cell);
        let d = sdf_outside(field, field_sampler, slot, sdf_cell, scale, at);
        catches[i] = 0.0;
        if d > SHEEN_REACH * cell.x {
            continue;
        }
        let e = vec2(0.5, 0.0);
        let slope = vec2(
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + e.xy)
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - e.xy),
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + e.yx)
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - e.yx),
        );
        let out = slope / max(length(slope), 1e-6);
        let edge = at - out * d;
        // Half a pixel in, so the spot sits on the ink.
        spots[i] = edge - out * 0.5;
        let along = vec2(-out.y, out.x) * SHEEN_BEND * cell.x;
        let bend = sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge + along)
            + sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge - along);
        let convex = clamp(bend / (2.0 * SHEEN_BEND * cell.x), 0.0, 1.0);
        let boss = normalize(vec3((edge - 0.5 * cell) / (0.5 * cell) * SHEEN_DOME, 1.0));
        catches[i] = max(dot(out, toward), 0.0) * (1.0 + SHEEN_CORNER * convex)
            * pow(max(dot(boss, half_way), 0.0), SHEEN_SPREAD);
        best = max(best, catches[i]);
    }
    if best <= 0.0 {
        return found;
    }
    let keep = mix(1.0, SHEEN_KEEP, shine) * best;
    let bright = strength * mix(SHEEN_BRIGHT.x, SHEEN_BRIGHT.y, shine * shine);
    let size = mix(SHEEN_SIZE.x, SHEEN_SIZE.y, shine) * cell.x;
    let columns = SHEEN_GRID.x;
    for (var i = 0; i < 32; i++) {
        let c = catches[i];
        let x = i % columns;
        let y = i / columns;
        let beaten = (x > 0 && catches[i - 1] > c) || (x < columns - 1 && catches[i + 1] > c)
            || (y > 0 && catches[i - columns] > c) || (y < SHEEN_GRID.y - 1 && catches[i + columns] > c);
        if c < keep || beaten {
            continue;
        }
        // Into the strongest `SHEEN_SPOTS`, kept in order.
        var spot = vec4(spots[i], bright * c / best, size);
        for (var k = 0; k < SHEEN_SPOTS; k++) {
            if spot.z > found[k].z {
                let was = found[k];
                found[k] = spot;
                spot = was;
            }
        }
    }
    return found;
}

// How bright the highlight is at `local` (pixels of the cell) by `spots` (`sheen_spots`).
fn sheen_at(spots: array<vec4<f32>, 3>, local: vec2<f32>) -> f32 {
    var amount = 0.0;
    for (var k = 0; k < SHEEN_SPOTS; k++) {
        let off = (local - spots[k].xy) / max(spots[k].w, 1e-3);
        amount = max(amount, spots[k].z * exp(-dot(off, off)));
    }
    return amount;
}

// How bright the star glint round `spot` (`sheen_spots`' brightest) is at `local` (pixels of a
// `cell` sized cell).
fn sheen_star(spot: vec4<f32>, local: vec2<f32>, cell: vec2<f32>) -> f32 {
    let d = abs(local - spot.xy) / cell.x;
    let fade = exp(-d / SHEEN_STAR.x);
    let thin = exp(-(d * d) / (SHEEN_STAR.y * SHEEN_STAR.y));
    return 0.5 * spot.z * (fade.x * thin.y + fade.y * thin.x);
}

// The middle of place `i` of the `SHEEN_GRID` over a `cell` sized cell, row by row.
fn sheen_place(i: i32, cell: vec2<f32>) -> vec2<f32> {
    let at = vec2(f32(i % SHEEN_GRID.x), f32(i / SHEEN_GRID.x)) + vec2(0.5);
    return at / vec2<f32>(SHEEN_GRID) * cell;
}

// `color` (lit) with a highlight `amount` (`sheen_at`) of `light` (the light on it, as it lights):
// white, tinted a little by the colour's own hue, added, so never darker than the ink; and
// never past 1 (a glowing glyph's own brightness), so a floor of shiny ice blooms nothing and
// does not darken the view by bloom's exposure.
fn sheen_lit(color: vec3<f32>, light: vec3<f32>, amount: f32) -> vec3<f32> {
    let peak = max(max(color.r, max(color.g, color.b)), 1e-4);
    let lit = color + amount * light * mix(vec3(1.0), color / peak, SHEEN_TINT);
    return min(lit, vec3(max(peak, 1.0)));
}
