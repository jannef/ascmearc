// Shape light: a lit glyph lit from its sides, the half toward a brighter side a touch brighter,
// and the half away from it a touch darker unless its own side is lit too. Joined before the
// console (`console.wgsl`, the map's glyphs) and the free glyphs (`free_glyph.wgsl`, the creatures
// and the scenes' dabs), so a glyph is lit the same in either: the one function both call. The
// painted highlights below are joined the same way; `atlas.wgsl` comes before it.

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

// Painted highlights: a few small bright points on a shiny thing's ink where it catches the light,
// as a miniature painter paints non-metallic metal. The numbers named `look.*` are the data's
// (`data/highlights.toml`, `SheenLook` in `light_table.wgsl`).
//
// **The lights** (`sheen_way`) are the strongest few (`SHEEN_LIGHTS`) of the table's point
// lights that light the thing's cell, and the sun or the moon where the cell is under the open
// sky out of the terrain's shadow, each from where it stands: never the brightness around the
// cell, which cancels between two lights, beside one, and in a creature's shadow.
//
// **The places.** Of `SHEEN_GRID` places over the cell, each with ink within `look.reach` (the
// atlas's distance field, `atlas.wgsl`) is moved onto the ink's edge and scores, for each light,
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

// The ways the light comes from at `at` (console cells), the strongest first: toward each of the
// strongest lights there (xy) and how much of it there is (z, 0 to 1; 0 for none), a point light's
// as much as shows over the steady light (`compose_sky`'s alpha). A light of the cells' reach where
// the cell's names it, a free one where its way is clear, none on its own cell; the sun or the moon
// (the sky's shadow step, backwards) by the sky's light on the cell.
fn sheen_way(at: vec2<f32>) -> array<vec3<f32>, SHEEN_LIGHTS> {
    let p = at + vec2<f32>(light_first());
    let t = vec2<i32>(floor(p));
    var ways = array(vec3(0.0), vec3(0.0), vec3(0.0));
    let shows = lights_shown(t);
    let step = light_table.shadow.zw;
    if any(step != vec2(0.0)) {
        ways[0] = vec3(-normalize(step), dot(light_sky(t).rgb, LUMA) * shows.y);
    }
    let count = min(light_table.count, arrayLength(&light_table.lights));
    let reach = light_reach(t);
    for (var i = 0u; i < count; i++) {
        let named = i < light_table.reached;
        if named && !reached(reach, i) {
            continue;
        }
        let light = light_table.lights[i];
        let d = light.place.xy - p;
        var level = dot(light.color.rgb, LUMA) * light.place.w * light_falloff(light, p) * shows.x;
        if level <= ways[SHEEN_LIGHTS - 1].z || dot(d, d) < 0.25 {
            continue;
        }
        if !named || REAL_LIGHTS {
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
        // A bend leaves the edge's line alike both ways, and a gleam runs along it; a corner or an
        // end leaves it more, or one way only, and takes a point. Half a pixel in, so the spot sits
        // on the ink.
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

// How high a point light burns, in cells: a thing as tall or taller casts to the light's reach.
const LIGHT_HEIGHT: f32 = 2.0;
// The most of a light its shadow takes, at the thing's foot, less along it to none at its tip: a
// flame is wide, and the ground gives some of its light back.
const SHADE_MOST: f32 = 0.66;
// The most reads along a light's way over one thing's cell.
const INK_STEPS: i32 = 40;
// The least way between two of them, in cell widths: half a thin glyph's stroke.
const INK_STRIDE: f32 = 0.05;
// How deep in a shadow, in cells, no light is left: less than half a glyph's stroke, so a ring or
// an arch casts the whole of its width, as from the sky.
const INK_DEEP: f32 = 0.02;
// Half the width of what joins a plant or a run to the one beside it, in cell widths.
const JOIN_WIDE: f32 = 0.1;

// The solid grid cell of light grid cell `t`.
fn solid_of(t: vec2<i32>) -> vec2<i32> {
    return t - light_first() + solid_first();
}

// Whether a thing the player knows on light grid cell `t` joins its shadow to group `group`'s.
fn joins(t: vec2<i32>, group: u32) -> bool {
    return (light_flags(t) & FOOTPRINT) != 0u && cast_join(solid_of(t)) == group;
}

// How far `at`, a place in a cell, is from the ink of the glyph in slot `slot`, in cell widths
// (negative inside).
fn off_ink(slot: vec2<f32>, at: vec2<f32>) -> f32 {
    return sdf_outside(sdf, smooth_sampler, slot, params.sdf_cell, 1.0, at * params.sdf_cell) / params.sdf_cell.x;
}

// How high the pixel at `at` in light grid cell `t` stands (`stands`).
fn ink_top(t: vec2<i32>, at: vec2<f32>) -> f32 {
    if !REAL_LIGHTS || (light_flags(t) & FOOTPRINT) == 0u {
        return 0.0;
    }
    let slot = slot_of(standing_slot(draw_cell(t - light_first())), params.atlas_columns);
    let tall = f32(cast_quarters(solid_of(t))) / 4.0;
    return tall * (1.0 - smoothstep(0.0, PENUMBRA, off_ink(slot, at)));
}

// The share of a light at `start` that the thing on light grid cell `cell` leaves the point `d`
// from it, whose way crosses the cell between the shares `enter` and `leave` of `d`: its glyph's
// ink is a footprint stood up as tall as it is, as for the sky's shadows (`sky_shadow.wgsl`), so
// its shadow has their edge and ends where the light clears its top (none falls on ink as high).
// The way is followed through the glyph's distance field, in strides as long as the ink is far.
fn ink_kept(cell: vec2<i32>, start: vec2<f32>, d: vec2<f32>, enter: f32, leave: f32) -> f32 {
    let solid = solid_of(cell);
    let tall = f32(cast_quarters(solid)) / 4.0;
    let slot = slot_of(cast_slot(solid), params.atlas_columns);
    let from_corner = start - vec2<f32>(cell);
    let long = length(d);
    // How far past the thing's middle the point is, of the shadow's length: a cell of the way from
    // the light to the thing gives so many of shadow. On the thing's own cell only what lies behind
    // it is shaded, not the ground within its glyph.
    let reach = (tall - stands) / max(LIGHT_HEIGHT - tall, 1e-3);
    let to_middle = dot(vec2(0.5) - from_corner, d) / long;
    let past = long - to_middle;
    let own = select(1.0, smoothstep(0.2, 0.5, past), leave >= 1.0);
    let along = max(past, 0.0) / max(reach * to_middle, 1e-6);
    let deep = SHADE_MOST * own * (1.0 - along * along);
    if deep <= 0.0 {
        return 1.0;
    }
    let aspect = vec2(1.0, params.cell_size.y / params.cell_size.x);
    // Plants side by side, or a fence's lengths, cast one shadow, with no light through the gap
    // between their inks: a bar joins them, from the cell's middle to its sides.
    let group = cast_join(solid);
    var bars = vec4(0.5);
    if group != 0u {
        bars = select(bars, vec4(0.0, 0.0, 1.0, 1.0), vec4(
            joins(cell - vec2(1, 0), group),
            joins(cell - vec2(0, 1), group),
            joins(cell + vec2(1, 0), group),
            joins(cell + vec2(0, 1), group),
        ));
    }
    let joined = any(bars != vec4(0.5));
    // The way's length in cell widths, and what a width off the way is across it, in cells.
    let widths = max(length(d * aspect), 1e-6);
    let across = length(d.yx / aspect) / long;
    // How far past the shadow's side the point is, 1 in full light and -1 in full shadow.
    var lit = 1.0;
    var t = enter;
    for (var i = 0; i <= INK_STEPS && lit > -1.0; i++) {
        let at = from_corner + d * t;
        var off = off_ink(slot, at);
        if joined {
            let near = abs(at - clamp(at, bars.xy, bars.zw)) * aspect;
            let away = abs(at - vec2(0.5)) * aspect;
            off = min(off, min(length(vec2(near.x, away.y)), length(vec2(away.x, near.y))) - JOIN_WIDE);
        }
        let aside = off * across / max(t, 1e-3);
        lit = min(lit, aside / select(widened((1.0 - t) * long, 1.0), INK_DEEP, aside < 0.0));
        if t >= leave {
            break;
        }
        t = min(t + max(off, INK_STRIDE) / widths, leave);
    }
    return 1.0 - deep * smoothstep(-1.0, 1.0, -lit);
}
