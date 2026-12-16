// The map console's burn mask (`Burn` in `frontend/layers.rs`; #2400, #2421), joined into the
// console's module: `console.wgsl` asks `burn_stage` first, draws the stage's colour in place of
// the cell where it says so, and tints the cell where it scorches. It uses `cell_hash` and
// `hash_phase` from there.
//
// The field is one texture of full-float texels over the framebuffer: the linear colour shown
// once the place has burnt away, and the moment it catches. A pixel reads its four nearest
// texels and takes their values between the centres (bilinear, by hand: full floats are not
// filterable everywhere), so the front moves smoothly from texel to texel; a value noise of
// about `grain` pixels a piece puts its moment off either way by up to `fray` seconds, so the
// front is ragged within a texel. From the time since that moment each pixel picks its own
// stage: scorching, burning, char, ash crumbling away (by a second noise), and what is left.
//
// That is the death scene's mode. The map's (`mode` 1, `BurnMode::Map`; #2463) burns fire on
// the ground: the field is a texel a cell of the map console (`MapTexel`: when it catches, when
// it burns out, its look plus 1 (0 for none, -1 for none beside the fire), and its hold and
// release in eighths of a second, `hold + 2048 × release`), and
// `burn_map` draws it. A pixel of a cell far from the fire returns at once, after one texture
// load; one in the fire is drawn, before the
// light, toward its look's char (scorching, or soot), toward its look's paint (caught, until its
// cell holds and the console's burning cell shows; again from its release, when the console
// shows what the fire left), and gives off its look's hot colour at the front and as it cools.

struct BurnParams {
    // Framebuffer position of texel (0, 0)'s top-left corner, and a texel's size in pixels.
    origin: vec2<f32>,
    texel: vec2<f32>,
    // Now, on the field's clock.
    time: f32,
    // The most the noise puts a pixel's moment off, either way, in seconds.
    fray: f32,
    // The noise's pieces, in pixels.
    grain: f32,
    // 0: no mask.
    on: u32,
    // The stages in seconds: scorching before the moment; burning, char, and ash after it.
    scorch: f32,
    flame: f32,
    cooling: f32,
    ash: f32,
    // How many of `tints` the scorching runs through (0 reads as 1).
    tint_count: u32,
    // The share of `glow` left as the flames go out.
    embers: f32,
    // Linear colours (`.rgb`): added to the tint at the very front; the char; added to the char
    // at the flames' hottest; the scorching's tints, evenly from its start to the moment.
    heat: vec4<f32>,
    charcoal: vec4<f32>,
    glow: vec4<f32>,
    tints: array<vec4<f32>, 5>,
    // 1: the map's fire (`burn_map`); 0: the death scene.
    mode: u32,
    // Map: the seconds the paint takes to fade at a cell's hold and its release, and the
    // front's heat behind it; how much of a look's hot colour the front gives off.
    settle: f32,
    flare: f32,
    warmth: f32,
    // Map: the level position of texel (0, 0), which the noise is fixed to.
    level: vec2<i32>,
    // Map: how far the fire's edge wanders either side of a cell beside it that does not
    // burn, in texels; how much of the paint stays over a cell between its hold and its
    // release.
    edge: f32,
    body: f32,
    // Map: the most later than its own cell's a pixel's burn-out is read from a neighbour.
    apart: f32,
    // Map: the looks, five each (`burn_looks` in bytes.rs): the light char and the soot, the
    // heavy char, the paint and its glow, the hot colour, the flame.
    looks: array<vec4<f32>, 40>,
}

@group(1) @binding(14) var<uniform> burn: BurnParams;
@group(1) @binding(15) var burn_field: texture_2d<f32>;

// What a pixel of the map shows: the cell as it is, the cell tinted, a colour in its place, or
// the cell drawn toward a colour before the light (the map's fire).
const BURN_NONE: u32 = 0u;
const BURN_TINT: u32 = 1u;
const BURN_SHOW: u32 = 2u;
const BURN_PAINT: u32 = 3u;

// `BurnParams::mode` of the map's fire.
const BURN_MAP: u32 = 1u;

// How far the flame's light is mottled, either way (`burn_map`).
const BURN_MOTTLE: f32 = 0.45;

// How much the map's noises are stretched (`burn_spread`), to reach their whole `fray` and
// `edge`.
const BURN_STRETCH: f32 = 2.5;

// How much the overhang's depth noise is stretched (`burn_painted`), before it is eased.
const BURN_DEEP: f32 = 3.0;

// How far the glyph has sunk into its background at the scorching's end.
const BURN_SINK: f32 = 0.9;

// Whether the map's fire skips the work that cannot change a pixel (#2507): the burn-out's
// warp while no texel it reads can burn out yet (`burn_out_at`), the overhang's noise while no
// neighbour is more painted (`burn_painted`). The tests turn it off to hold the pictures equal.
const BURN_SKIP: bool = true;

// How much later than its burn-out's least a pixel's slow fade must still lie for
// `burn_out_at` to skip (seconds): more than any rounding of the full reading.
const BURN_MARGIN: f32 = 0.0625;

struct BurnStage {
    mode: u32,
    // `BURN_TINT`: the cell's colours are multiplied by it; `BURN_SHOW`: the pixel's colour;
    // `BURN_PAINT`: the colour the cell's are drawn toward, before the light.
    color: vec3<f32>,
    // `BURN_TINT`, `BURN_PAINT`: what is left of the glyph's coverage.
    ink: f32,
    // `BURN_PAINT`: how far toward `color` (0 to 1), and the light given off, added after the
    // light (past 1, bloom takes it).
    amount: f32,
    emit: vec3<f32>,
}

// Texel `t` of the field, the nearest edge texel past its edge.
fn burn_texel(t: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(burn_field)) - vec2(1);
    return textureLoad(burn_field, clamp(t, vec2(0), last), 0);
}

// Value noise at `p`, 0 to 1: the hashes of the lattice's corners, eased between.
fn burn_value(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_phase(cell_hash(i));
    let b = hash_phase(cell_hash(i + vec2(1, 0)));
    let c = hash_phase(cell_hash(i + vec2(0, 1)));
    let d = hash_phase(cell_hash(i + vec2(1, 1)));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Three octaves of it, 0 to 1: pieces of about one unit, with smaller bites out of their edges.
fn burn_noise(p: vec2<f32>) -> f32 {
    return 0.5 * burn_value(p)
        + 0.3 * burn_value(p * 2.03 + vec2(17.1, 5.3))
        + 0.2 * burn_value(p * 4.07 + vec2(41.3, 29.9));
}

// The scorching's tint `k` (0 to 1) of the way through it.
fn burn_tint(k: f32) -> vec3<f32> {
    let n = clamp(burn.tint_count, 1u, 5u);
    if n == 1u {
        return burn.tints[0].rgb;
    }
    let at = clamp(k, 0.0, 1.0) * f32(n - 1u);
    let i = min(u32(floor(at)), n - 2u);
    return mix(burn.tints[i].rgb, burn.tints[i + 1u].rgb, at - f32(i));
}

// The stage of the pixel at framebuffer position `frag`: none where there is no mask, outside
// the field, and before the scorching.
fn burn_stage(frag: vec2<f32>) -> BurnStage {
    let none = BurnStage(BURN_NONE, vec3(1.0), 1.0, 0.0, vec3(0.0));
    if burn.on == 0u {
        return none;
    }
    if burn.mode == BURN_MAP {
        return burn_map(frag);
    }
    let px = frag - burn.origin;
    let p = px / burn.texel;
    if any(p < vec2(0.0)) || any(p >= vec2<f32>(textureDimensions(burn_field))) {
        return none;
    }
    let c = p - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(burn_texel(base), burn_texel(base + vec2(1, 0)), f.x);
    let bottom = mix(burn_texel(base + vec2(0, 1)), burn_texel(base + vec2(1, 1)), f.x);
    let v = mix(top, bottom, f.y);
    let piece = px / max(burn.grain, 1.0);
    let at = v.a + burn.fray * (2.0 * burn_noise(piece + vec2(57.3, 91.7)) - 1.0);
    let since = burn.time - at;
    if since < -burn.scorch {
        return none;
    }
    if since < 0.0 {
        // Scorching: browning to black, the fire's light at the very front.
        let k = 1.0 + since / burn.scorch;
        let front = max((k - 0.75) / 0.25, 0.0);
        let tint = burn_tint(k) + burn.heat.rgb * front * front;
        return BurnStage(BURN_TINT, tint, 1.0 - BURN_SINK * k, 0.0, vec3(0.0));
    }
    let charred = since - burn.flame;
    let cooled = charred - burn.cooling;
    if cooled < 0.0 {
        // Burning, then char: the flames' glow dying down to embers, then to nothing.
        var warm: f32;
        if charred < 0.0 {
            warm = mix(1.0, burn.embers, since / burn.flame);
        } else {
            warm = burn.embers * (1.0 - charred / burn.cooling);
        }
        return BurnStage(BURN_SHOW, burn.charcoal.rgb + burn.glow.rgb * warm, 1.0, 0.0, vec3(0.0));
    }
    // Ash: easing into what is left, and crumbling away into it at its own moment.
    if cooled >= burn.ash * burn_noise(piece) {
        return BurnStage(BURN_SHOW, v.rgb, 1.0, 0.0, vec3(0.0));
    }
    let gone = smoothstep(0.0, 1.0, cooled / burn.ash);
    return BurnStage(BURN_SHOW, mix(burn.charcoal.rgb, v.rgb, gone), 1.0, 0.0, vec3(0.0));
}

// --- The map's fire (`BurnMode::Map`) ----------------------------------------------------

// The map's moments at `p` (in texels): when it catches and when it burns out, read between
// the four nearest texels' centres. A texel outside the fire holds the moments the client gave
// it for the cells beside it (later than theirs), so the fire never leaks into it.
fn burn_moments(p: vec2<f32>) -> vec2<f32> {
    let c = p - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(burn_texel(base).rg, burn_texel(base + vec2(1, 0)).rg, f.x);
    let bottom = mix(burn_texel(base + vec2(0, 1)).rg, burn_texel(base + vec2(1, 1)).rg, f.x);
    return mix(top, bottom, f.y);
}

// When a pixel of the fire at `p` (noise piece `piece`) burns out, frayed, its cell burning
// out at `out` (#2499): read between the texels' centres as `burn_moments` does, with two
// changes so that no burn-out front lies straight along the cells, and a third so that none is
// left behind. A texel outside the fire
// (soot, or a cell beside it) burns out with the cell: its own moment, later than every fire
// beside it, is none of the cell's, and would keep the pixels by it burning long after the
// rest. And the place read is moved by a noise, up to `edge` texels (at most half) either way:
// between two cells whose burn-outs lie far apart (grass beside a slow burner) the moment
// changes slowly across them, and the front, frayed by `fray` seconds only, would creep
// straight along the cells. Moved, it wanders as far as the fire's edge does. And no texel is
// read more than `apart` later than the cell the place moved to (#2602): between grass and a
// tree, which burns five times as long, the grass's pixels would burn on long after the grass
// had burnt out, halfway to the tree's burn-out, a front left in the burnt ground; where the
// two meet wanders with the place moved. A pixel burning out before its cell's release lies
// painted, dark, until it, so no moment here is too early.
//
// The place moved stays within the texels about the cell, so while the soonest of them, frayed
// as early as it goes, still lies `settle` (and a margin) ahead, the pixel's flame has not
// begun to die down and nothing here can show: that soonest moment stands for it, without the
// noises (#2507).
fn burn_out_at(p: vec2<f32>, piece: vec2<f32>, out: f32) -> f32 {
    if BURN_SKIP {
        let cell = vec2<i32>(floor(p));
        var soonest = out;
        for (var i = 0; i < 9; i++) {
            soonest = min(soonest, burn_fired(burn_texel(cell + vec2(i % 3 - 1, i / 3 - 1)), out));
        }
        if soonest - burn.fray >= burn.time + burn.settle + BURN_MARGIN {
            return soonest - burn.fray;
        }
    }
    let warp = vec2(
        burn_spread(burn_noise(piece + vec2(37.1, 5.9))),
        burn_spread(burn_noise(piece + vec2(9.7, 61.3))),
    ) * min(burn.edge, 0.5);
    // No neighbour's burn-out is read more than `apart` later than the cell the place moved
    // to (#2602): grass beside a tree burns out with the grass, not halfway to the tree's.
    let latest = burn_fired(burn_texel(vec2<i32>(floor(p + warp))), out) + burn.apart;
    let c = p + warp - vec2(0.5);
    let base = vec2<i32>(floor(c));
    let f = c - floor(c);
    let top = mix(
        min(burn_fired(burn_texel(base), out), latest),
        min(burn_fired(burn_texel(base + vec2(1, 0)), out), latest),
        f.x,
    );
    let bottom = mix(
        min(burn_fired(burn_texel(base + vec2(0, 1)), out), latest),
        min(burn_fired(burn_texel(base + vec2(1, 1)), out), latest),
        f.x,
    );
    return mix(top, bottom, f.y) + burn.fray * burn_spread(burn_noise(piece + vec2(83.1, 12.7)));
}

// Texel `v`'s burn-out to a pixel of the fire whose cell burns out at `out`.
fn burn_fired(v: vec4<f32>, out: f32) -> f32 {
    if v.b > 0.5 && burn.looks[burn_look(v)].w <= 0.0 {
        return v.g;
    }
    return out;
}

// How hot the front is `since` seconds after a pixel caught, 0 to 1: rising over the
// scorching's last quarter, then dying away over `flare`.
fn burn_heat(since: f32) -> f32 {
    var h: f32;
    if since < 0.0 {
        h = max(1.0 + since / max(0.25 * burn.scorch, 1e-3), 0.0);
    } else {
        h = max(1.0 - since / max(burn.flare, 1e-3), 0.0);
    }
    return h * h;
}

// How far a fade `settle` seconds long that starts at `start` is at `now`, 0 to 1, for a pixel
// whose noise is `n`: each pixel fades over half of it, starting within its first half.
fn burn_fade(now: f32, start: f32, n: f32) -> f32 {
    let half = max(0.5 * burn.settle, 1e-3);
    return smoothstep(0.0, 1.0, (now - start - half * n) / half);
}

// A noise `n` (0 to 1, mostly near its middle) as -1 to 1, stretched to reach both ends.
fn burn_spread(n: f32) -> f32 {
    return clamp((2.0 * n - 1.0) * BURN_STRETCH, -1.0, 1.0);
}

// The index in `looks` of texel `t`'s look (its blue: the look plus 1).
fn burn_look(t: vec4<f32>) -> u32 {
    return 5u * min(u32(max(t.b, 1.0) - 0.5), 7u);
}

// How far the fire's edge moves the pixel whose noise piece is `piece`, in texels: up to
// `edge` along each axis, either way. Where the stretched noise stops at its ends, a second,
// smoother noise still takes up to most of it off, so no stretch of the edge lies at one depth
// (a straight line again, only moved off the cells').
fn burn_shift(piece: vec2<f32>) -> vec2<f32> {
    let x = vec2(
        burn_noise(piece + vec2(5.1, 63.7)),
        burn_noise(piece + vec2(71.9, 33.3)),
    );
    // How much of the reach a place has, 0.2 to 1: never flat (eased, not clamped), so even
    // where the stretched noise stops at its ends the edge's depth keeps changing.
    let w = (2.0 * burn_value(piece * 1.7 + vec2(31.7, 47.9)) - 1.0) * BURN_STRETCH;
    let reach = 0.6 + 0.4 * w / sqrt(1.0 + w * w);
    return vec2(burn_spread(x.x), burn_spread(x.y)) * reach * burn.edge;
}

// A pixel of a burning cell (`own`, at `p` in texels) that the edge's noise gives to the cell
// beside it that does not burn (`t`, at `there`). From its scorching until its own paint has
// gone it shows that cell before the light: the background, and the glyph's ink as at that
// cell's pixel nearest it (so a wall's ink runs on, a floor's dot does not), soot and all.
// Then nothing: what the fire left shows, as on the rest of its cell.
fn burn_given(
    frag: vec2<f32>,
    p: vec2<f32>,
    piece: vec2<f32>,
    own: vec4<f32>,
    t: vec4<f32>,
    there: vec2<f32>,
) -> BurnStage {
    let none = BurnStage(BURN_NONE, vec3(1.0), 1.0, 0.0, vec3(0.0));
    let m = burn_moments(p);
    let frayed = burn.fray * burn_spread(burn_noise(piece + vec2(57.3, 91.7)));
    let since = burn.time - (m.x + frayed);
    if since < -burn.scorch {
        return none;
    }
    var k = smoothstep(0.0, 1.0, min(1.0 + since / burn.scorch, 1.0));
    let out = burn_out_at(p, piece, own.g);
    if burn.time >= out {
        k *= 1.0 - burn_fade(burn.time, burn_release(own), burn_noise(piece + vec2(23.9, 7.1)));
        if k <= 0.0 {
            return none;
        }
    }
    // The console's cell beside, and its pixel nearest this one.
    let px = frag - params.origin;
    let moved = px + (there - p) * burn.texel;
    let last = vec2<i32>(params.grid_size) - vec2(1);
    let beside = clamp(vec2<i32>(floor(moved / params.cell_size)), vec2(0), last);
    let corner = vec2<f32>(beside) * params.cell_size;
    let local = vec2<i32>(floor(clamp(px - corner, vec2(0.0), params.cell_size - vec2(1.0))));
    let g = textureLoad(glyphs, beside, 0);
    let ink = coverage_crisp(g.r | (g.g << 8u), local);
    var color = mix(textureLoad(bg_colors, beside, 0).rgb, textureLoad(fg_colors, beside, 0).rgb, ink);
    let look = burn.looks[burn_look(t)];
    if look.w > 0.0 {
        // Soot, as far on as at that cell's own place.
        let s = burn.time - (burn_moments(there).x + frayed);
        let sooted = smoothstep(0.0, 1.0, clamp(1.0 + s / burn.scorch, 0.0, 1.0));
        color = mix(color, look.rgb, look.w * sooted);
    }
    return BurnStage(BURN_PAINT, color, 1.0 - k, k, vec3(0.0));
}

// The stage of the map's pixel at framebuffer position `frag` (`BurnMode::Map` in
// `frontend/layers.rs`): none outside the fire, after one texture load.
fn burn_map(frag: vec2<f32>) -> BurnStage {
    let none = BurnStage(BURN_NONE, vec3(1.0), 1.0, 0.0, vec3(0.0));
    let p = (frag - burn.origin) / burn.texel;
    if any(p < vec2(0.0)) || any(p >= vec2<f32>(textureDimensions(burn_field))) {
        return none;
    }
    let cell = vec2<i32>(floor(p));
    var own = textureLoad(burn_field, cell, 0);
    if own.b == 0.0 {
        return none;
    }
    let piece = (p + vec2<f32>(burn.level)) * burn.texel / max(burn.grain, 1.0);
    // Where the fire meets a cell that does not burn (beside the fire, -1, or soot), each pixel
    // within `edge` texels of the line is moved by a noise and belongs to the cell it is moved
    // into: either way, so the edge wanders to both sides of the cells' line and the fire stays
    // in its cells on average. A pixel moved into the fire burns as the place it is moved to; a
    // pixel of the fire moved out shows the cell beside it (`burn_given`). Soot and the cells
    // beside the fire meet the same way.
    var place = p;
    let shift = burn_shift(piece);
    let q = vec2<i32>(floor(p + shift));
    if own.b < 0.0 || burn.looks[burn_look(own)].w > 0.0 {
        if any(q != cell) {
            let t = burn_texel(q);
            if t.b > 0.5 && (burn.looks[burn_look(t)].w <= 0.0 || own.b < 0.0) {
                // Into the fire, or from beside it into soot: as the place moved to.
                own = t;
                place = p + shift;
            } else if t.b < 0.0 && own.b > 0.5 {
                // Soot moved beside it: its cell as it is.
                return none;
            }
        }
        if own.b < 0.5 {
            return none;
        }
    } else if any(q != cell) && all(q >= vec2(0))
        && all(q < vec2<i32>(textureDimensions(burn_field))) {
        let t = textureLoad(burn_field, q, 0);
        if t.b < 0.0 || (t.b > 0.5 && burn.looks[burn_look(t)].w > 0.0) {
            return burn_given(frag, p, piece, own, t, p + shift);
        }
    }
    let i = burn_look(own);
    let light = burn.looks[i];
    let heavy = burn.looks[i + 1u].rgb;
    let paint = burn.looks[i + 2u];
    // The light given off, brighter by the look's glow as a glowing glyph is.
    let bright = 1.0 + paint.w * params.glow_gain;
    let hot = burn.looks[i + 3u].rgb * bright;
    let m = burn_moments(place);
    let at = m.x + burn.fray * burn_spread(burn_noise(piece + vec2(57.3, 91.7)));
    let since = burn.time - at;
    if light.w > 0.0 {
        // Soot: scorching to `soot` of the way to the light char at most, the heat passing.
        if since < -burn.scorch {
            return none;
        }
        let k = smoothstep(0.0, 1.0, min(1.0 + since / burn.scorch, 1.0));
        let warm = burn.warmth * burn_heat(since);
        return BurnStage(BURN_PAINT, light.rgb, 1.0, light.w * k, hot * warm);
    }
    if since < -burn.scorch {
        return none;
    }
    let warm = burn.warmth * burn_heat(since);
    if since < 0.0 {
        // Scorching toward the char, the glyph sinking in, the heat at the very front.
        let k = 1.0 + since / burn.scorch;
        return BurnStage(BURN_PAINT, mix(light.rgb, heavy, k), 1.0 - BURN_SINK * k, k, hot * warm);
    }
    // Caught. When this pixel's paint fades and comes back, within `settle`.
    let n = burn_noise(piece + vec2(23.9, 7.1));
    // Its own burn-out, which may come before its cell's release (a front wider than a cell
    // burns): it lies painted, dark, its embers cooling, until the release shows what the
    // fire left, each pixel within `settle` of it.
    let out = burn_out_at(place, piece, own.g);
    let cooled = burn.time - out;
    let k = burn_painted(place, piece, own, n, cooled >= 0.0);
    if cooled >= 0.0 {
        let f = max(1.0 - cooled / max(burn.cooling, 1e-3), 0.0);
        if (f <= 0.0 || burn.embers <= 0.0) && k <= 0.0 {
            return none;
        }
        return BurnStage(BURN_PAINT, paint.rgb, 1.0 - k, k, hot * burn.embers * f * f);
    }
    // The flame's light, mottled (still: the mask never flickers) so a painted body reads
    // as fire, not a flat colour.
    let mottle = mix(1.0 - BURN_MOTTLE, 1.0 + BURN_MOTTLE, burn_noise(piece * 2.7 + vec2(13.3, 2.9)));
    let flame = burn.looks[i + 4u].rgb * bright * mottle;
    // Its flame dying down to the embers over the `settle` before its burn-out.
    let t = clamp(1.0 - (out - burn.time) / max(burn.settle, 1e-3), 0.0, 1.0);
    let burning = mix(flame, hot * burn.embers, t);
    if burn.time >= burn_release(own) {
        // Released (the console shows what the fire left): painted until its burn-out.
        return BurnStage(BURN_PAINT, paint.rgb, 0.0, 1.0, burning);
    }
    if k <= 0.0 && warm <= 0.0 {
        return none;
    }
    return BurnStage(BURN_PAINT, paint.rgb, 1.0 - k, k, burning * k + hot * warm);
}

// Burning texel `t`'s hold (once every pixel of its cell has caught) and its release (once the
// first has burnt out, never before the hold), kept in its alpha in eighths of a second.
fn burn_hold(t: vec4<f32>) -> f32 {
    return t.r + f32(u32(t.a) % 2048u) * 0.125;
}

fn burn_release(t: vec4<f32>) -> f32 {
    return max(t.g - f32(u32(t.a) / 2048u) * 0.125, burn_hold(t));
}

// How much of a caught pixel the paint of burning texel `t` covers (`n`: the pixel's fade
// noise; `cooled`: past its own burn-out). The cell holds once every pixel of it has; its
// release comes no sooner. Painted and aflame until the hold, then thinning to `body` as the
// console's burning cell shows through, and back before the release, over it; once released
// (the console shows what the fire left), painted until the pixel's burn-out; burnt out, it
// lies painted, dark, until the release, then gives way within `settle` of it.
fn burn_cover(t: vec4<f32>, n: f32, cooled: bool) -> f32 {
    let hold = burn_hold(t);
    let release = burn_release(t);
    if cooled {
        return 1.0 - burn_fade(burn.time, release, n);
    }
    if burn.time >= release {
        return 1.0;
    }
    let gone = burn_fade(burn.time, hold, n);
    let back = burn_fade(burn.time, release - burn.settle, n);
    return max(mix(1.0, burn.body, gone), back);
}

// The paint's cover at a caught pixel at `place` of burning texel `own` (#2499). Each cell
// thins and gives way at its own hold and release, as the console swaps it whole; alone that
// would step on the cells' line between two burning cells at different stages, and the
// console's burning cell would show through up to the line beside a cell outside the fire
// (straight edges). So the more painted of two burning cells overhangs the other by a noise's
// depth, from none to `edge` texels (at most half; #2507): on the line itself both sides
// mostly take the more painted one's cover, and no edge follows the cells. A cell outside the
// fire (soot, or beside it) counts as painted all over while this one is thinned: the fire
// meets it painted, as the edge's noise lays it, and the console's cell shows only further in.
// Once released or burnt out, it counts for nothing, so nothing is left at the end. Where no
// neighbour in reach is more painted, the overhang cannot change the cover, and its noise is
// skipped.
fn burn_painted(
    place: vec2<f32>,
    piece: vec2<f32>,
    own: vec4<f32>,
    n: f32,
    cooled: bool,
) -> f32 {
    var k = burn_cover(own, n, cooled);
    if k >= 1.0 || burn.edge <= 0.0 {
        return k;
    }
    let cell = vec2<i32>(floor(place));
    let f = place - floor(place);
    let side = select(vec2(-1), vec2(1), f >= vec2(0.5));
    // How far from the line each axis is; the overhang never reaches past a cell's middle, so
    // no cell further off counts.
    let d = min(f, vec2(1.0) - f);
    let most = min(burn.edge, 0.5);
    var offsets = array<vec2<i32>, 3>(vec2(side.x, 0), vec2(0, side.y), side);
    var dists = array<f32, 3>(d.x, d.y, length(d));
    // Each neighbour's cover, -1 for one that counts for nothing.
    var covers = array<f32, 3>(-1.0, -1.0, -1.0);
    var more = false;
    for (var i = 0u; i < 3u; i++) {
        if dists[i] >= most {
            continue;
        }
        let t = burn_texel(cell + offsets[i]);
        if t.b > 0.5 && burn.looks[burn_look(t)].w <= 0.0 {
            covers[i] = burn_cover(t, n, cooled);
        } else if !cooled {
            covers[i] = 1.0;
        }
        more = more || covers[i] > k;
    }
    if BURN_SKIP && !more {
        return k;
    }
    // How deep the overhang reaches here, from none to `most`: a noise of pieces smaller than
    // the edge's, stretched and eased (never clamped, so never flat and its smaller bites kept),
    // so its inner side wanders across the whole depth within a cell and no stretch of it lies
    // at one depth (a straight side again, only moved off the cells' line).
    let s = (2.0 * burn_noise(piece * 2.0 + vec2(11.9, 77.3)) - 1.0) * BURN_DEEP;
    let reach = most * clamp(0.5 + 0.55 * s / sqrt(1.0 + s * s), 0.0, 1.0);
    let soft = 0.2 * reach;
    for (var i = 0u; i < 3u; i++) {
        if covers[i] < 0.0 || dists[i] >= reach {
            continue;
        }
        // Its cover, less a whole cover past the overhang: on the line, exactly its own.
        let within = clamp((reach - dists[i]) / max(soft, 1e-3), 0.0, 1.0);
        k = max(k, covers[i] - (1.0 - within));
    }
    return k;
}
