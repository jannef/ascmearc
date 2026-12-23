// The map console's burn mask, fire on the ground (`Burn` in `frontend/layers.rs`), joined into the
// console's module: `console.wgsl` asks `burn_stage` first and draws the cell toward the fire's
// colours, before the light. It uses the noises of `noise.wgsl`.
//
// The field is one texture of full-float texels, one a cell of the map console (`MapTexel`: when it
// catches, when it burns out, its look plus 1 (0 for none, -1 for none beside the fire), and its
// hold and release in eighths of a second, `hold + 2048 × release`). A pixel reads its moments
// between its four nearest texels' centres (by hand: full floats are not filterable everywhere),
// so the front moves smoothly from texel to texel. A pixel of a cell far from the fire returns at
// once, after one texture load; one in the fire is drawn, before the light, toward its look's char
// (scorching, or soot), toward its look's paint (caught, until its cell holds and the console's
// burning cell shows; again from its release, when the console shows what the fire left), and gives
// off its look's hot colour at the front and as it cools. The flames are dabs over the map
// (`dab_vertex`), small glyphs that each burn as the pixel at their place does.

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
    // The seconds it scorches before the moment, and glows after its burn-out, from `embers` of the
    // hot colour.
    scorch: f32,
    cooling: f32,
    embers: f32,
    // The seconds the paint takes to fade at a cell's hold and its release, and the
    // front's heat behind it; how much of a look's hot colour the front gives off.
    settle: f32,
    flare: f32,
    warmth: f32,
    // The level position of texel (0, 0), which the noise is fixed to.
    level: vec2<i32>,
    // How far the fire's edge wanders either side of a cell beside it that does not
    // burn, in texels; how much of the paint stays over a cell between its hold and its
    // release.
    edge: f32,
    body: f32,
    // The most later than its own cell's a pixel's burn-out is read from a neighbour.
    apart: f32,
    // The flames' dabs (`dab_vertex`): how many to a burning cell on average, their size
    // against a cell, how many times a second each changes, and their glyphs' atlas slots
    // (`cycle_slot`) and how many.
    dabs: f32,
    dab_size: f32,
    dab_rate: f32,
    dab_count: u32,
    dab_glyphs: vec4<u32>,
    // The looks, eight each (`burn_looks` in bytes.rs): the light char and the soot, the
    // heavy char, the paint and its glow, the hot colour, and four of the flames' colours,
    // hottest first, with their opacity at the full.
    looks: array<vec4<f32>, 64>,
}

@group(1) @binding(5) var<uniform> burn: BurnParams;
@group(1) @binding(6) var burn_field: texture_2d<f32>;

// What a pixel of the map shows: the cell as it is, or drawn toward a colour before the light.
const BURN_NONE: u32 = 0u;
const BURN_PAINT: u32 = 1u;

// How much the map's noises are stretched (`burn_spread`), to reach their whole `fray` and
// `edge`.
const BURN_STRETCH: f32 = 2.5;

// How much the overhang's depth noise is stretched (`burn_painted`), before it is eased.
const BURN_DEEP: f32 = 3.0;

// How far the glyph has sunk into its background at the scorching's end.
const BURN_SINK: f32 = 0.9;

// Whether the map's fire skips the work that cannot change a pixel: the burn-out's warp
// while no texel it reads can burn out yet (`burn_out_at`), the overhang's noise while no neighbour
// is more painted (`burn_painted`). The tests turn it off to hold the pictures equal.
const BURN_SKIP: bool = true;

// How much later than its burn-out's least a pixel's slow fade must still lie for
// `burn_out_at` to skip (seconds): more than any rounding of the full reading.
const BURN_MARGIN: f32 = 0.0625;

struct BurnStage {
    mode: u32,
    // The colour the cell's are drawn toward, before the light.
    color: vec3<f32>,
    // What is left of the glyph's coverage.
    ink: f32,
    // How far toward `color` (0 to 1), and the light given off, added after the
    // light (past 1, bloom takes it).
    amount: f32,
    emit: vec3<f32>,
}

// Texel `t` of the field, the nearest edge texel past its edge.
fn burn_texel(t: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(burn_field)) - vec2(1);
    return textureLoad(burn_field, clamp(t, vec2(0), last), 0);
}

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

// The noise's piece at `p` (in texels), fixed to the level.
fn burn_piece(p: vec2<f32>) -> vec2<f32> {
    return (p + vec2<f32>(burn.level)) * burn.texel / max(burn.grain, 1.0);
}

// When a pixel of the fire at `p` (noise piece `piece`) burns out, frayed, its cell burning out at
// `out`: read between the texels' centres as `burn_moments` does, with two changes so that no
// burn-out front lies straight along the cells, and a third so that none is left behind. A texel
// outside the fire (soot, or a cell beside it) burns out with the cell: its own moment, later than
// every fire beside it, is none of the cell's, and would keep the pixels by it burning long after
// the rest. And the place read is moved by a noise, up to `edge` texels (at most half) either way:
// between two cells whose burn-outs lie far apart (grass beside a slow burner) the moment changes
// slowly across them, and the front, frayed by `fray` seconds only, would creep straight along the
// cells. Moved, it wanders as far as the fire's edge does. And no texel is read more than `apart`
// later than the cell the place moved to: between grass and a tree, which burns far longer, the
// grass's pixels would burn on long after the grass had burnt out, halfway to the tree's burn-out,
// a front left in the burnt ground; where the two meet wanders with the place moved. A pixel
// burning out before its cell's release lies painted, dark, until it, so no moment here is too
// early.
//
// The place moved stays within the texels about the cell, so while the soonest of them, frayed as
// early as it goes, still lies `settle` (and a margin) ahead, the pixel's flame has not begun to
// die down and nothing here can show: that soonest moment stands for it, without the noises.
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
    // No neighbour's burn-out is read more than `apart` later than the cell the place moved to:
    // grass beside a tree burns out with the grass, not halfway to the tree's.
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
    return 8u * min(u32(max(t.b, 1.0) - 0.5), 7u);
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
    let w = (2.0 * level_noise(piece * 1.7 + vec2(31.7, 47.9)) - 1.0) * BURN_STRETCH;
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
    let facts = draw_cell(beside);
    let ink = coverage_crisp(cell_slot(facts), local);
    let ground = stained(cell_bg(facts).rgb, cell_stain(facts));
    var color = mix(ground, cell_fg(facts).rgb, ink);
    let look = burn.looks[burn_look(t)];
    if look.w > 0.0 {
        // Soot, as far on as at that cell's own place.
        let s = burn.time - (burn_moments(there).x + frayed);
        let sooted = smoothstep(0.0, 1.0, clamp(1.0 + s / burn.scorch, 0.0, 1.0));
        color = mix(color, look.rgb, look.w * sooted);
    }
    return BurnStage(BURN_PAINT, color, 1.0 - k, k, vec3(0.0));
}

// The stage of the pixel at framebuffer position `frag`: none where there is no mask, and outside
// the fire, after one texture load.
fn burn_stage(frag: vec2<f32>) -> BurnStage {
    let none = BurnStage(BURN_NONE, vec3(1.0), 1.0, 0.0, vec3(0.0));
    if burn.on == 0u {
        return none;
    }
    let p = (frag - burn.origin) / burn.texel;
    if any(p < vec2(0.0)) || any(p >= vec2<f32>(textureDimensions(burn_field))) {
        return none;
    }
    let cell = vec2<i32>(floor(p));
    var own = textureLoad(burn_field, cell, 0);
    if own.b == 0.0 {
        return none;
    }
    let piece = burn_piece(p);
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
    let burning = hot * burn.embers * burn_dying(out);
    if burn.time >= burn_release(own) {
        // Released (the console shows what the fire left): painted until its burn-out.
        return BurnStage(BURN_PAINT, paint.rgb, 0.0, 1.0, burning);
    }
    if k <= 0.0 && warm <= 0.0 {
        return none;
    }
    return BurnStage(BURN_PAINT, paint.rgb, 1.0 - k, k, burning * k + hot * warm);
}

// How far the flames of a place that burns out at `out` have died down to the embers, 0 to 1:
// over the `settle` before it.
fn burn_dying(out: f32) -> f32 {
    return clamp(1.0 - (out - burn.time) / max(burn.settle, 1e-3), 0.0, 1.0);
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

// The paint's cover at a caught pixel at `place` of burning texel `own`. Each cell thins and gives
// way at its own hold and release, as the console swaps it whole; alone that would step on the
// cells' line between two burning cells at different stages, and the console's burning cell would
// show through up to the line beside a cell outside the fire (straight edges). So the more painted
// of two burning cells overhangs the other by a noise's depth, from none to `edge` texels (at most
// half): on the line itself both sides mostly take the more painted one's cover, and no edge
// follows the cells. A cell outside the fire (soot, or beside it) counts as painted all over while
// this one is thinned: the fire meets it painted, as the edge's noise lays it, and the console's
// cell shows only further in. Once released or burnt out, it counts for nothing, so nothing is left
// at the end. Where no neighbour in reach is more painted, the overhang cannot change the cover,
// and its noise is skipped.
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

// How far a flame's dab leaps above its place and sways either way, in its own heights and
// widths; how far it is turned, radians either way.
const DAB_LEAP: f32 = 0.35;
const DAB_SWAY: f32 = 0.15;
const DAB_TURN: f32 = 0.25;

struct DabOutput {
    @builtin(position) position: vec4<f32>,
    // The corner's place in the glyph's cell.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) slot: u32,
    @location(2) @interpolate(flat) color: vec4<f32>,
}

// Draw `n` of the dab with hash `h`, 0 to 1.
fn dab_draw(h: u32, n: u32) -> f32 {
    return hash_phase(scramble(h ^ (n * 0x9e3779b9u)));
}

// A corner of a flame's dab over the texel at `at` (its column and row, an instance): dab
// `index / 4`, a strip of four vertices. It stands at its own place in the cell and burns as the
// caught pixel there does: from that place's catching, under the paint's cover, dying down to its
// burn-out. Its glyph, heat, size, leap, sway, and turn change at each beat.
@vertex
fn dab_vertex(@builtin(vertex_index) index: u32, @location(0) at: vec4<u32>) -> DabOutput {
    var out: DabOutput;
    out.position = vec4(0.0, 0.0, 0.0, 1.0);
    let cell = vec2<i32>(at.xy);
    let own = burn_texel(cell);
    let i = burn_look(own) + 4u;
    let k = index / 4u;
    let h = seeded_hash(cell + burn.level, k + 1u);
    let extra = hash_phase(seeded_hash(cell + burn.level, 0u));
    if burn.looks[i].w <= 0.0 || f32(k) + extra >= burn.dabs {
        return out;
    }
    let place = vec2<f32>(cell) + vec2(dab_draw(h, 1u), dab_draw(h, 2u));
    let piece = burn_piece(place);
    let catches = burn_moments(place).x + burn.fray * burn_spread(burn_noise(piece + vec2(57.3, 91.7)));
    let ends = burn_out_at(place, piece, own.g);
    if burn.time < catches || burn.time >= ends {
        return out;
    }
    let cover = burn_cover(own, dab_draw(h, 3u), false) * (1.0 - burn_dying(ends));
    let beat = scramble(h ^ mix32(u32(frame.time * burn.dab_rate + dab_draw(h, 4u) * 4.0)));
    // Between two of its look's colours.
    let heat = dab_draw(beat, 1u) * 3.0;
    let j = i + min(u32(heat), 2u);
    out.color = mix(burn.looks[j], burn.looks[j + 1u], heat - f32(j - i));
    out.color.a *= cover;
    out.slot = cycle_slot(burn.dab_glyphs, beat % max(burn.dab_count, 1u));
    let scale = burn.dab_size * (0.8 + 0.4 * dab_draw(beat, 2u)) * (0.6 + 0.4 * out.color.a);
    let sway = DAB_SWAY * (2.0 * dab_draw(beat, 5u) - 1.0);
    let middle = place + scale * vec2(sway, -DAB_LEAP * dab_draw(beat, 3u));
    let corner = vec2(f32(index & 1u), f32((index >> 1u) & 1u));
    out.local = corner * params.cell_size;
    let d = (corner - 0.5) * scale * burn.texel;
    let turn = DAB_TURN * (2.0 * dab_draw(beat, 6u) - 1.0);
    let turned = vec2(cos(turn) * d.x - sin(turn) * d.y, sin(turn) * d.x + cos(turn) * d.y);
    out.position = clip_from_pixels(burn.origin + middle * burn.texel + turned);
    return out;
}

@fragment
fn dab_fragment(in: DabOutput) -> @location(0) vec4<f32> {
    return vec4(in.color.rgb, in.color.a * coverage_smooth(in.slot, in.local));
}
