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

// Painted highlights (#3419, #3524): a few small bright points on a shiny thing's ink where it
// catches the light, as a miniature painter paints non-metallic metal. The numbers named
// `look.*` are the data's (`data/highlights.toml`, `SheenLook` in `light_table.wgsl`).
//
// **The lights** (`sheen_way`) are the strongest few (`SHEEN_LIGHTS`) of the table's point
// lights that light the thing's cell, and the sun or the moon where the cell is under the open
// sky out of the terrain's shadow, each from where it stands: never the brightness around the
// cell, which cancels between two lights, beside one, and in a creature's shadow.
//
// **The places.** Of `SHEEN_GRID` places over the cell, each with ink within `look.reach` (the
// atlas's distance field, `sdf.wgsl`) is moved onto the ink's edge and scores, for each light,
// by:
// - its edge: how squarely it faces the light, and what the ink does there (the edge's own
//   line, `look.bend` cell widths away each way along it, leaves the ink alike both ways on a
//   bend, more or one way only at an end or a corner, and not at all on a straight run:
//   `look.turn`, weighted `look.edge`);
// - its facet: the cell read as a rounded boss (its rim tilted `look.dome` off level) lit from
//   the light's way at `look.lift` up for each step across and seen from above, whose
//   Blinn-Phong lobe (`look.spread`) favours the side toward the light;
// - how much light there is.
// A thing has `facets` surfaces that catch the light apart (data: 1 smooth, more for mail,
// scales, a cut gem), and takes as many spots from each light (at most `SHEEN_SPOTS` in all):
// the best place, then the best left at least `look.apart` cell widths (over the facets'
// square root) from those taken and scoring `look.keep` of its light's best. A smooth thing's
// first spot is its edge's: on a bend it runs along the edge as a gleam (`look.gleam` times as
// long as wide, clipped to the ink, so it follows the curve), at an end or a corner it is a
// point, and a straight run scores too low to take it while the glyph has either. A faceted
// thing's places each face their own way (the boss's, turned up to `look.facet` by the place's
// own hash), and the edge counts for less (its `1 / facets` power): a scatter of points, which
// ones changing as the light moves.
//
// **How shine paints** (Phong 1975, Blinn 1977; a lobe is as wide as 1/sqrt(n), Walter et al.
// 2007): a spot is always small (`look.size`, its radius in cell widths, from shine 0 to 1;
// each of a faceted thing's smaller, by `look.fine`); a shinier thing's are brighter by the
// shine's square (`look.bright`, times the light), so a middling shine is dimmer, not broader.
// Each spot after the brightest is `look.next` as bright and as large as the one before.
const SHEEN_GRID: vec2<i32> = vec2(4, 8);
const SHEEN_SPOTS: i32 = 8;
const SHEEN_LIGHTS: i32 = 3;

// The sky's light on the cells (`compose_light.wgsl`'s `light_sky`): its colour, 0 roofed, and
// in alpha 1 in the terrain's shadow.
@group(1) @binding(20) var sky_light: texture_2d<f32>;

// A glyph's highlights (`sheen_spots`): the spots' places (pixels of the cell), the brightest
// first, a spot not taken far off, and how many were taken; the brightest's strength (0: none)
// and radius in pixels; and its gleam, the way its edge runs (its length the share of the
// distance along it that does not count: 0 a round point).
struct Sheen {
    spots: array<vec2<f32>, SHEEN_SPOTS>,
    count: i32,
    bright: f32,
    size: f32,
    along: vec2<f32>,
}

// The ways the light comes from at `at` (console cells), the strongest first: toward each of
// the strongest lights there (xy) and how much of it there is (z, 0 to 1; 0 for none), a point
// light's as much as shows over the steady light (`compose_sky`'s alpha, #3692). A light
// of the cells' reach where the cell's names it, a free one where its way is clear, none on its
// own cell; the sun or the moon (the sky's shadow step, backwards) by the sky's light on the
// cell.
fn sheen_way(at: vec2<f32>) -> array<vec3<f32>, SHEEN_LIGHTS> {
    let p = at + vec2(f32(MARGIN));
    let t = vec2<i32>(floor(p));
    var ways = array(vec3(0.0), vec3(0.0), vec3(0.0));
    let step = light_table.shadow.zw;
    if any(step != vec2(0.0)) && all(t < vec2<i32>(textureDimensions(sky_light))) {
        let sky = textureLoad(sky_light, t, 0);
        ways[0] = vec3(-normalize(step), dot(sky.rgb, LUMA) * (1.0 - sky.a));
    }
    let count = min(light_table.count, arrayLength(&light_table.lights));
    let reach = textureLoad(light_reach, t, 0);
    let shows = textureLoad(light_taken, t, 0).a;
    for (var i = 0u; i < count; i++) {
        let named = i < light_table.reached;
        if named && !reached(reach, i) {
            continue;
        }
        let light = light_table.lights[i];
        let d = light.place.xy - p;
        var level = dot(light.color.rgb, LUMA) * light.place.w * light_falloff(light, p) * shows;
        if level <= ways[SHEEN_LIGHTS - 1].z || dot(d, d) < 0.25 {
            continue;
        }
        if !named {
            level *= light_way(light.place.xy, p, true);
        }
        // Into its place among the strongest.
        var way = vec3(normalize(d), level);
        for (var k = 0; k < SHEEN_LIGHTS; k++) {
            if way.z > ways[k].z {
                let was = ways[k];
                ways[k] = way;
                way = was;
            }
        }
    }
    for (var k = 0; k < SHEEN_LIGHTS; k++) {
        ways[k].z = min(ways[k].z / max(light_table.look.full, 1e-6), 1.0);
    }
    return ways;
}

// The highlights of the glyph in the distance field's slot `slot` (`sdf_outside`'s `field` to
// `scale`) in a `cell` sized cell, of a thing of `shine` (0 to 1) and `facets`, lit from `ways`
// (`sheen_way`, turned into the glyph's own frame). The same for every pixel of a glyph: they
// are found once a glyph, in a vertex shader.
fn sheen_spots(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    sdf_cell: vec2<f32>,
    scale: f32,
    cell: vec2<f32>,
    ways: array<vec3<f32>, SHEEN_LIGHTS>,
    shine: f32,
    facets: f32,
) -> Sheen {
    let look = light_table.look;
    var found = Sheen();
    for (var k = 0; k < SHEEN_SPOTS; k++) {
        found.spots[k] = vec2(-1e4);
    }
    if shine <= 0.0 || ways[0].z <= 0.0 || look.bright.y <= 0.0 {
        return found;
    }
    var half_ways: array<vec3<f32>, SHEEN_LIGHTS>;
    for (var j = 0; j < SHEEN_LIGHTS; j++) {
        half_ways[j] = normalize(normalize(vec3(ways[j].xy, look.lift)) + vec3(0.0, 0.0, 1.0));
    }
    let turned = look.facet * (1.0 - 1.0 / facets);
    // Each place's score and the light it is for, its spot on the ink's edge, and its gleam.
    var catches: array<f32, 32>;
    var by: array<i32, 32>;
    var spots: array<vec4<f32>, 32>;
    for (var i = 0; i < 32; i++) {
        let at = sheen_place(i, cell);
        let d = sdf_outside(field, field_sampler, slot, sdf_cell, scale, at);
        catches[i] = 0.0;
        if d > look.reach * cell.x {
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
        let reach = along * look.bend * cell.x;
        let span = 2.0 * look.bend * cell.x;
        let fore = sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge + reach);
        let back = sdf_outside(field, field_sampler, slot, sdf_cell, scale, edge - reach);
        // A bend leaves the edge's line alike both ways, and a gleam runs along it; a corner or
        // an end leaves it more, or one way only, and takes a point. Half a pixel in, so the
        // spot sits on the ink.
        let even = clamp(2.0 * min(fore, back) / span, 0.0, 1.0);
        let bend = smoothstep(look.turn.x, look.turn.y, even) * (1.0 - smoothstep(look.turn.z, look.turn.w, even));
        let corner = smoothstep(look.turn.z, look.turn.w, clamp((fore + back) / span, 0.0, 1.0)) * (1.0 - bend);
        spots[i] = vec4(edge - out * 0.5, along * sqrt(1.0 - 1.0 / mix(1.0, look.gleam * look.gleam, bend)));
        let shape = max(look.edge.x, max(bend, look.edge.y * corner));
        let key = vec2(f32(i), slot.x + 57.0 * slot.y);
        let own = fract(sin(vec2(dot(key, vec2(127.1, 311.7)), dot(key, vec2(269.5, 183.3)))) * 43758.5453);
        let lean = (edge - 0.5 * cell) / (0.5 * cell) * look.dome + (own * 2.0 - 1.0) * turned;
        let normal = normalize(vec3(lean, 1.0));
        for (var j = 0; j < SHEEN_LIGHTS; j++) {
            let faces = max(dot(out, ways[j].xy), 0.0) * shape;
            let facet = max(dot(normal, half_ways[j]), 0.0);
            let score = ways[j].z * pow(faces, 1.0 / facets) * pow(facet, look.spread);
            if score > catches[i] {
                catches[i] = score;
                by[i] = j;
            }
        }
    }
    // The spots, the best first: each light's best `facets` (but those scoring less than
    // `look.keep` of the first, for its light), apart.
    let apart = look.apart * cell.x / sqrt(facets);
    var taken = array(0.0, 0.0, 0.0);
    var keep = 0.0;
    for (var k = 0; k < SHEEN_SPOTS; k++) {
        var pick = -1;
        var top = 0.0;
        for (var i = 0; i < 32; i++) {
            let j = by[i];
            if catches[i] > max(top, keep * ways[j].z) && taken[j] < facets {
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
        taken[by[pick]] += 1.0;
        if k == 0 {
            keep = look.keep * top / ways[by[pick]].z;
            found.along = spot.zw * step(facets, 1.0);
            found.bright = ways[by[pick]].z;
        }
        for (var i = 0; i < 32; i++) {
            if distance(spots[i].xy, spot.xy) < apart {
                catches[i] = 0.0;
            }
        }
    }
    found.bright *= mix(look.bright.x, look.bright.y, shine * shine);
    found.size = mix(look.size.x, look.size.y, shine) * cell.x * pow(facets, -look.fine);
    return found;
}

// `sheen_way`'s ways turned by `c`, `s` (the cosine and sine of minus a glyph's turn) into its
// own frame, none of them where the glyph is not `lit`.
fn sheen_turned(ways: array<vec3<f32>, SHEEN_LIGHTS>, c: f32, s: f32, lit: bool) -> array<vec3<f32>, SHEEN_LIGHTS> {
    var turned = ways;
    for (var j = 0; j < SHEEN_LIGHTS; j++) {
        let w = ways[j];
        turned[j] = vec3(c * w.x + s * w.y, -s * w.x + c * w.y, select(0.0, w.z, lit));
    }
    return turned;
}

// `Sheen::spots` packed for a fragment stage, a spot to a word (half floats).
fn sheen_packed(sheen: Sheen) -> array<vec4<u32>, 2> {
    var packed: array<vec4<u32>, 2>;
    for (var k = 0; k < SHEEN_SPOTS; k++) {
        packed[k / 4][k % 4] = pack2x16float(sheen.spots[k]);
    }
    return packed;
}

// How bright the highlights are at `local` (pixels of the cell), and their stars: the `count`
// spots `packed` (`sheen_packed`), the brightest of radius `size` and gleam `along`.
fn sheen_amount(local: vec2<f32>, packed: array<vec4<u32>, 2>, count: i32, size: f32, along: vec2<f32>) -> vec2<f32> {
    let next = light_table.look.next;
    var amount = vec2(0.0);
    var rank = 1.0;
    var radius = size;
    var gleam = along;
    for (var k = 0; k < count; k++) {
        let spot = unpack2x16float(packed[k / 4][k % 4]);
        amount = max(amount, sheen_spot(local - spot, rank, radius, gleam));
        rank *= next.x;
        radius *= next.y;
        gleam = vec2(0.0);
    }
    return amount;
}

// How bright a spot `off` pixels away is, and its star: `rank` what it is of the brightest (1
// its own, each next one `look.next`'s first less), `size` its radius in pixels (each next
// one's `look.next`'s second less), `along` its gleam (the brightest's only). The star's arms
// (`look.star`'s second, half their width) run along the cell's axes, fading over
// `look.star`'s first (both in spot radii).
fn sheen_spot(off: vec2<f32>, rank: f32, size: f32, along: vec2<f32>) -> vec2<f32> {
    let star = light_table.look.star;
    let run = dot(off, along);
    let d = abs(off) / size;
    let arms = exp(-d / (star.x * rank) - d.yx * d.yx / max(star.y * star.y, 1e-6));
    return rank * vec2(exp((run * run - dot(off, off)) / (size * size)), 0.5 * (arms.x + arms.y));
}

// The middle of place `i` of the `SHEEN_GRID` over a `cell` sized cell, row by row.
fn sheen_place(i: i32, cell: vec2<f32>) -> vec2<f32> {
    let at = vec2(f32(i % SHEEN_GRID.x), f32(i / SHEEN_GRID.x)) + vec2(0.5);
    return at / vec2<f32>(SHEEN_GRID) * cell;
}

// `color` (lit) with a highlight `amount` (`sheen_spot`) of `light` (the light on it, as it
// lights): white, tinted `look.tint` by the colour's own hue, added, so never darker than the
// ink; never past 1 (a glowing glyph's own brightness) but by `look.rise` over the ink, so
// pale ink (steel, ice) still shows its gleam while a floor of shiny ice blooms little.
fn sheen_lit(color: vec3<f32>, light: vec3<f32>, amount: f32) -> vec3<f32> {
    let look = light_table.look;
    let peak = max(max(color.r, max(color.g, color.b)), 1e-4);
    let lit = color + amount * light * mix(vec3(1.0), color / peak, look.tint);
    return min(lit, vec3(max(peak + look.rise * amount, max(peak, 1.0))));
}
