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

// Painted highlights (#3419): a few bright spots on a shiny thing's ink where it catches the
// light, as a miniature painter paints non-metallic metal. The cell is read as a rounded boss
// (its rim tilted `SHEEN_DOME` off level) lit from the way its light comes from (`way`:
// `sheen_way`) at `SHEEN_LIFT` up for each step across, and seen from straight above: the
// boss's Blinn-Phong lobe (`SHEEN_SPREAD`) says how well each place in the cell catches the
// light. Of `SHEEN_GRID` places over the cell, those with ink within `SHEEN_REACH` (the atlas's
// distance field, `sdf.wgsl`) that catch it best take a spot, moved onto the ink's edge there:
// the best one, and the others that are a local best and catch at least `keep` as well. So the
// spots sit on the ink toward the light and slide round the glyph as the light moves. How shine
// paints (Phong 1975, Blinn 1977; a lobe is as wide as 1/sqrt(n), Walter et al. 2007): a
// shinier thing's spots are smaller (`SHEEN_SIZE`, the spot's radius in cell widths, from shine
// 0 to 1), brighter (`SHEEN_BRIGHT`, times the light; the ink is kept within 1), and
// more (`keep` from 1 to `SHEEN_KEEP`); a dull one has one broad dim spot.
const SHEEN_DOME: f32 = 1.0;
const SHEEN_LIFT: f32 = 0.5;
const SHEEN_SPREAD: f32 = 4.0;
const SHEEN_GRID: vec2<i32> = vec2(4, 8);
const SHEEN_REACH: f32 = 0.15;
const SHEEN_SIZE: vec2<f32> = vec2(0.35, 0.12);
const SHEEN_BRIGHT: vec2<f32> = vec2(0.4, 3.0);
const SHEEN_KEEP: f32 = 0.6;
// How much of the thing's own colour a highlight takes, the rest white.
const SHEEN_TINT: f32 = 0.35;

// The way the light comes from, by shape light's `sides` (`light_sides`): toward the brighter
// sides, as long as they are bright (at most 1); none in even light.
fn sheen_way(sides: vec4<f32>) -> vec2<f32> {
    let way = vec2(sides.y - sides.x, sides.w - sides.z);
    return way * min(1.0, 1.0 / max(length(way), 1e-6));
}

// How bright the highlight is at `local` (pixels of a `cell` sized cell) on the glyph in the
// distance field's slot `slot` (`sdf_outside`'s `field` to `scale`), of a thing of `shine`
// (0 to 1) lit from `way` (`sheen_way`): 0 where none.
fn sheen(
    field: texture_2d<f32>,
    field_sampler: sampler,
    slot: vec2<f32>,
    sdf_cell: vec2<f32>,
    scale: f32,
    cell: vec2<f32>,
    local: vec2<f32>,
    way: vec2<f32>,
    shine: f32,
) -> f32 {
    let strength = length(way);
    if shine <= 0.0 || strength < 1e-3 {
        return 0.0;
    }
    let half_way = normalize(normalize(vec3(way / strength, SHEEN_LIFT)) + vec3(0.0, 0.0, 1.0));
    // How well each place catches the light, where there is ink.
    var catches: array<f32, 32>;
    var best = 0.0;
    for (var i = 0; i < 32; i++) {
        let at = sheen_place(i, cell);
        let d = sdf_outside(field, field_sampler, slot, sdf_cell, scale, at);
        let ink = clamp(1.0 - d / (SHEEN_REACH * cell.x), 0.0, 1.0);
        let boss = normalize(vec3((at - 0.5 * cell) / (0.5 * cell) * SHEEN_DOME, 1.0));
        catches[i] = ink * pow(max(dot(boss, half_way), 0.0), SHEEN_SPREAD);
        best = max(best, catches[i]);
    }
    if best <= 0.0 {
        return 0.0;
    }
    let keep = mix(1.0, SHEEN_KEEP, shine) * best;
    let size = mix(SHEEN_SIZE.x, SHEEN_SIZE.y, shine) * cell.x;
    let columns = SHEEN_GRID.x;
    var amount = 0.0;
    for (var i = 0; i < 32; i++) {
        let c = catches[i];
        let x = i % columns;
        let y = i / columns;
        let beaten = (x > 0 && catches[i - 1] > c) || (x < columns - 1 && catches[i + 1] > c)
            || (y > 0 && catches[i - columns] > c) || (y < SHEEN_GRID.y - 1 && catches[i + columns] > c);
        if c < keep || beaten {
            continue;
        }
        // Onto the ink: down the distance field's slope to its edge, and half a pixel in.
        let at = sheen_place(i, cell);
        let e = vec2(0.5, 0.0);
        let slope = vec2(
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + e.xy)
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - e.xy),
            sdf_outside(field, field_sampler, slot, sdf_cell, scale, at + e.yx)
                - sdf_outside(field, field_sampler, slot, sdf_cell, scale, at - e.yx),
        );
        let d = sdf_outside(field, field_sampler, slot, sdf_cell, scale, at);
        let spot = at - slope / max(length(slope), 1e-6) * (d + 0.5);
        let off = (local - spot) / size;
        amount = max(amount, c / best * exp(-dot(off, off)));
    }
    return strength * mix(SHEEN_BRIGHT.x, SHEEN_BRIGHT.y, shine) * amount;
}

// The middle of place `i` of the `SHEEN_GRID` over a `cell` sized cell, row by row.
fn sheen_place(i: i32, cell: vec2<f32>) -> vec2<f32> {
    let at = vec2(f32(i % SHEEN_GRID.x), f32(i / SHEEN_GRID.x)) + vec2(0.5);
    return at / vec2<f32>(SHEEN_GRID) * cell;
}

// `color` (lit) with a highlight `amount` (`sheen`) of `light` (the light on it, as it lights):
// white, tinted a little by the colour's own hue, added, so never darker than the ink; and
// never past 1 (a glowing glyph's own brightness), so a floor of shiny ice blooms nothing and
// does not darken the view by bloom's exposure.
fn sheen_lit(color: vec3<f32>, light: vec3<f32>, amount: f32) -> vec3<f32> {
    let peak = max(max(color.r, max(color.g, color.b)), 1e-4);
    let lit = color + amount * light * mix(vec3(1.0), color / peak, SHEEN_TINT);
    return min(lit, vec3(max(peak, 1.0)));
}
