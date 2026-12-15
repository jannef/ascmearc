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
// catches the light, as a miniature painter paints non-metallic metal.
//
// **The light** (`sheen_way`) is the strongest point light of the table that lights the
// thing's cell, from where that light stands: never the brightness around the cell, which
// cancels between two lights, beside one, and in a creature's shadow.
//
// **The places.** Of `SHEEN_GRID` places over the cell, each with ink within `SHEEN_REACH` (the
// atlas's distance field, `sdf.wgsl`) is moved onto the ink's edge and scores by:
// - its edge: how squarely it faces the light, and what the ink does there (the edge's own
//   line, `SHEEN_BEND` cell widths away each way along it, leaves the ink alike both ways on a
//   bend, more or one way only at an end or a corner, and not at all on a straight run:
//   `SHEEN_TURN`, weighted `SHEEN_EDGE`);
// - its facet: the cell read as a rounded boss (its rim tilted `SHEEN_DOME` off level) lit from
//   the light's way at `SHEEN_LIFT` up for each step across and seen from above, whose
//   Blinn-Phong lobe (`SHEEN_SPREAD`) favours the side toward the light.
// A thing has `facets` surfaces that catch the light apart (data: 1 smooth, more for mail,
// scales, a cut gem), and takes as many spots (at most `SHEEN_SPOTS`): the best place, then
// the best left at least `SHEEN_APART` cell widths (over the facets' square root) from those
// taken and scoring `SHEEN_KEEP` of the best. A smooth thing's one spot is its edge's: on a
// bend it runs along the edge as a gleam (`SHEEN_GLEAM` times as long as wide, clipped to the
// ink, so it follows the curve), at an end or a corner it is a point, and a straight run
// scores too low to take it while the glyph has either. A faceted thing's places each face
// their own way (the boss's, turned up to `SHEEN_FACET` by the place's own hash), and the edge
// counts for less (its `1 / facets` power): a scatter of points, which ones changing as the
// light moves.
//
// **How shine paints** (Phong 1975, Blinn 1977; a lobe is as wide as 1/sqrt(n), Walter et al.
// 2007): a spot is always small (`SHEEN_SIZE`, its radius in cell widths, from shine 0 to 1;
// each of a faceted thing's smaller, by `SHEEN_FINE`); a shinier thing's are brighter by the
// shine's square (`SHEEN_BRIGHT`, times the light; the ink is kept within 1), so a middling
// shine is dimmer, not broader. Each spot after the brightest is `SHEEN_NEXT` as bright and as
// large as the one before.
const SHEEN_DOME: f32 = 1.0;
const SHEEN_LIFT: f32 = 0.5;
const SHEEN_SPREAD: f32 = 4.0;
const SHEEN_GRID: vec2<i32> = vec2(4, 8);
const SHEEN_REACH: f32 = 0.15;
const SHEEN_BEND: f32 = 0.15;
// The convexity from which an edge is a bend and that at which it is fully one, and the same
// for a corner; and what a straight edge and a corner count for, a bend 1.
const SHEEN_TURN: vec4<f32> = vec4(0.12, 0.22, 0.3, 0.45);
const SHEEN_EDGE: vec2<f32> = vec2(0.1, 0.7);
const SHEEN_SPOTS: i32 = 6;
const SHEEN_APART: f32 = 0.7;
const SHEEN_KEEP: f32 = 0.15;
const SHEEN_GLEAM: f32 = 3.5;
const SHEEN_FACET: f32 = 1.0;
const SHEEN_SIZE: vec2<f32> = vec2(0.13, 0.1);
const SHEEN_FINE: f32 = 0.25;
const SHEEN_BRIGHT: vec2<f32> = vec2(0.15, 3.0);
const SHEEN_NEXT: vec2<f32> = vec2(0.75, 0.85);
// The share of full light at which a light's highlights are as bright as they get.
const SHEEN_FULL: f32 = 0.3;
// Above the first of these shines an object's spots each take a small four-pointed star,
// growing to its full brightness at the second (polished steel a faint one; gold, silver, and
// cut gems all of it), the brightest spot's the largest: thin arms (`SHEEN_STAR`'s second,
// half their width) along the cell's axes, fading over `SHEEN_STAR`'s first (both in spot
// radii), drawn over the background too.
const SHEEN_STAR_FROM: vec2<f32> = vec2(0.8, 0.95);
const SHEEN_STAR: vec2<f32> = vec2(1.5, 0.4);
// How much of the thing's own colour a highlight takes, the rest white.
const SHEEN_TINT: f32 = 0.35;
// A map glyph's highlights are drawn over its ink: all of them from one over this of a spot's
// full strength, less of them below it.
const SHEEN_OVER: f32 = 4.0;

// A glyph's highlights (`sheen_spots`): the spots' places (pixels of the cell), the brightest
// first, a spot not taken far off, and how many were taken; the brightest's strength (0: none)
// and radius in pixels; and its gleam, the way its edge runs (its length the share of the
// distance along it that does not count: 0 a round point).
struct Sheen {
    spots: array<vec2<f32>, 6>,
    count: i32,
    bright: f32,
    size: f32,
    along: vec2<f32>,
}

// The way the light comes from at `at` (console cells), and how much of it there is (0 to 1):
// toward the strongest of the table's lights there, a light of the cells' reach where the
// cell's names it, a free one where its way is clear. None on the light's own cell.
fn sheen_way(at: vec2<f32>) -> vec3<f32> {
    let p = at + vec2(f32(MARGIN));
    let count = min(light_table.count, arrayLength(&light_table.lights));
    var way = vec3(0.0);
    if count == 0u {
        return way;
    }
    let reach = textureLoad(light_reach, vec2<i32>(floor(p)), 0);
    for (var i = 0u; i < count; i++) {
        let named = i < light_table.reached;
        if named && !reached(reach, i) {
            continue;
        }
        let light = light_table.lights[i];
        let d = light.place.xy - p;
        var level = dot(light.color.rgb, LUMA) * light.place.w * light_falloff(light, p);
        if level <= way.z || dot(d, d) < 0.25 {
            continue;
        }
        if !named {
            level *= light_way(light.place.xy, p, true);
        }
        if level > way.z {
            way = vec3(normalize(d), level);
        }
    }
    return vec3(way.xy, min(way.z / SHEEN_FULL, 1.0));
}

// The highlights of the glyph in the distance field's slot `slot` (`sdf_outside`'s `field` to
// `scale`) in a `cell` sized cell, of a thing of `shine` (0 to 1) and `facets`, lit from `way`
// (`sheen_way`, turned into the glyph's own frame). The same for every pixel of a glyph: a
// free glyph finds them once, in its vertex shader.
fn sheen_spots(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    sdf_cell: vec2<f32>,
    scale: f32,
    cell: vec2<f32>,
    way: vec3<f32>,
    shine: f32,
    facets: f32,
) -> Sheen {
    var found = Sheen();
    for (var k = 0; k < SHEEN_SPOTS; k++) {
        found.spots[k] = vec2(-1e4);
    }
    if shine <= 0.0 || way.z <= 0.0 {
        return found;
    }
    let half_way = normalize(normalize(vec3(way.xy, SHEEN_LIFT)) + vec3(0.0, 0.0, 1.0));
    let turned = SHEEN_FACET * (1.0 - 1.0 / facets);
    // Each place's score, its spot on the ink's edge, and its gleam.
    var catches: array<f32, 32>;
    var spots: array<vec4<f32>, 32>;
    for (var i = 0; i < 32; i++) {
        let at = sheen_place(i, cell);
        let d = sdf_outside(field, field_sampler, slot, sdf_cell, scale, at);
        catches[i] = 0.0;
        if d > SHEEN_REACH * cell.x {
            continue;
        }
        let slope = vec2(
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + vec2(1.0, 0.0))
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - vec2(1.0, 0.0)),
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + vec2(0.0, 1.0))
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - vec2(0.0, 1.0)),
        );
        let out = slope / max(length(slope), 1e-6);
        let edge = at - out * d;
        let along = vec2(-out.y, out.x);
        let reach = along * SHEEN_BEND * cell.x;
        let span = 2.0 * SHEEN_BEND * cell.x;
        let fore = sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge + reach);
        let back = sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge - reach);
        // A bend leaves the edge's line alike both ways, and a gleam runs along it; a corner or
        // an end leaves it more, or one way only, and takes a point. Half a pixel in, so the
        // spot sits on the ink.
        let even = clamp(2.0 * min(fore, back) / span, 0.0, 1.0);
        let bend = smoothstep(SHEEN_TURN.x, SHEEN_TURN.y, even) * (1.0 - smoothstep(SHEEN_TURN.z, SHEEN_TURN.w, even));
        let corner = smoothstep(SHEEN_TURN.z, SHEEN_TURN.w, clamp((fore + back) / span, 0.0, 1.0)) * (1.0 - bend);
        spots[i] = vec4(edge - out * 0.5, along * sqrt(1.0 - 1.0 / mix(1.0, SHEEN_GLEAM * SHEEN_GLEAM, bend)));
        let faces = max(dot(out, way.xy), 0.0) * max(SHEEN_EDGE.x, max(bend, SHEEN_EDGE.y * corner));
        let key = vec2(f32(i), slot.x + 57.0 * slot.y);
        let own = fract(sin(vec2(dot(key, vec2(127.1, 311.7)), dot(key, vec2(269.5, 183.3)))) * 43758.5453);
        let lean = (edge - 0.5 * cell) / (0.5 * cell) * SHEEN_DOME + (own * 2.0 - 1.0) * turned;
        let facet = max(dot(normalize(vec3(lean, 1.0)), half_way), 0.0);
        catches[i] = pow(faces, 1.0 / facets) * pow(facet, SHEEN_SPREAD);
    }
    let apart = SHEEN_APART * cell.x / sqrt(facets);
    var keep = 0.0;
    for (var k = 0; k < min(i32(facets), SHEEN_SPOTS); k++) {
        var pick = -1;
        var top = keep;
        for (var i = 0; i < 32; i++) {
            if catches[i] > top {
                top = catches[i];
                pick = i;
            }
        }
        if pick < 0 {
            break;
        }
        let spot = spots[pick];
        found.spots[k] = spot.xy;
        found.count = k + 1;
        if k == 0 {
            keep = SHEEN_KEEP * top;
            found.along = spot.zw * step(facets, 1.0);
        }
        for (var i = 0; i < 32; i++) {
            if distance(spots[i].xy, spot.xy) < apart {
                catches[i] = 0.0;
            }
        }
    }
    found.bright = way.z * mix(SHEEN_BRIGHT.x, SHEEN_BRIGHT.y, shine * shine);
    found.size = mix(SHEEN_SIZE.x, SHEEN_SIZE.y, shine) * cell.x * pow(facets, -SHEEN_FINE);
    return found;
}

// How bright a spot `off` pixels away is, and its star: `rank` what it is of the brightest (1
// its own, each next one `SHEEN_NEXT`'s first less), `size` its radius in pixels (each next
// one's `SHEEN_NEXT`'s second less), `along` its gleam (the brightest's only).
fn sheen_spot(off: vec2<f32>, rank: f32, size: f32, along: vec2<f32>) -> vec2<f32> {
    let run = dot(off, along);
    let d = abs(off) / size;
    let arms = exp(-d / (SHEEN_STAR.x * rank) - d.yx * d.yx / (SHEEN_STAR.y * SHEEN_STAR.y));
    return rank * vec2(exp((run * run - dot(off, off)) / (size * size)), 0.5 * (arms.x + arms.y));
}

// The middle of place `i` of the `SHEEN_GRID` over a `cell` sized cell, row by row.
fn sheen_place(i: i32, cell: vec2<f32>) -> vec2<f32> {
    let at = vec2(f32(i % SHEEN_GRID.x), f32(i / SHEEN_GRID.x)) + vec2(0.5);
    return at / vec2<f32>(SHEEN_GRID) * cell;
}

// `color` (lit) with a highlight `amount` (`sheen_spot`) of `light` (the light on it, as it lights):
// white, tinted a little by the colour's own hue, added, so never darker than the ink; and
// never past 1 (a glowing glyph's own brightness), so a floor of shiny ice blooms nothing and
// does not darken the view by bloom's exposure.
fn sheen_lit(color: vec3<f32>, light: vec3<f32>, amount: f32) -> vec3<f32> {
    let peak = max(max(color.r, max(color.g, color.b)), 1e-4);
    let lit = color + amount * light * mix(vec3(1.0), color / peak, SHEEN_TINT);
    return min(lit, vec3(max(peak, 1.0)));
}
