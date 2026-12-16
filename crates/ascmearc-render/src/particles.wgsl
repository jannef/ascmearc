// The particle layer (docs/design/particles.md): every particle is one instance of one quad,
// computed here from a table of kinds, a list of emitters, and the frame's time. No vertex
// buffer, no state. `frame.wgsl` and `lighting.wgsl` are joined before it.
//
// `mote` is `evaluate` of `frontend/particles.rs`, the reference, line for line: change both
// together (a test on a real device holds them to each other).

struct ParticleParams {
    // Framebuffer rectangle outside of which nothing is drawn.
    clip_min: vec2<f32>,
    clip_max: vec2<f32>,
    // The map console's cell (0, 0) in framebuffer pixels, and a cell's size.
    origin: vec2<f32>,
    cell_size: vec2<f32>,
    // The level position shown in that cell, and of the mask's first texel.
    level_origin: vec2<i32>,
    mask_origin: vec2<i32>,
    atlas_columns: u32,
    supersample: u32,
    glow_gain: f32,
    dim: f32,
    chain_depth: u32,
}

// One instanced draw: a run of emitters of one kind at one level of its chain. A draw finds
// its own row by its first vertex: draw `d` is vertices `4d` to `4d + 3`.
struct Draw {
    // The run's first emitter row, and the cells of each of its emitters (1 but for fields).
    first: u32,
    cells: u32,
    // Time slots of one emitter (of one cell of a field), and the product of the counts along
    // the chain to this level.
    slots: u32,
    level: u32,
    counts: u32,
    // The rows in the two tables: a row past them draws nothing.
    kind_rows: u32,
    emitter_rows: u32,
}

struct Kind {
    emission: vec4<f32>,
    spawn: vec4<f32>,
    ring: vec4<f32>,
    velocity: vec4<f32>,
    forces: vec4<f32>,
    shape: vec4<f32>,
    look: vec4<f32>,
    alpha_t: vec4<f32>,
    alpha_a: vec4<f32>,
    colors: array<vec4<f32>, 4>,
    glyphs: vec4<u32>,
    flags: vec4<u32>,
}

struct Emitter {
    origin: vec2<f32>,
    to: vec2<f32>,
    span: vec2<f32>,
    down: vec2<f32>,
    tint: vec4<f32>,
    key: vec2<u32>,
    kind: u32,
    flags: u32,
    field: vec4<f32>,
}

@group(1) @binding(0) var<uniform> params: ParticleParams;
@group(1) @binding(1) var<storage, read> draws: array<Draw>;
@group(1) @binding(2) var<storage, read> kinds: array<Kind>;
@group(1) @binding(3) var<storage, read> emitters: array<Emitter>;
// Two bytes a cell: the bits a particle may spawn and show over.
@group(1) @binding(4) var mask: texture_2d<u32>;
@group(1) @binding(6) var smooth_atlas: texture_2d<f32>;
@group(1) @binding(7) var smooth_sampler: sampler;
// The solid field and the solid cells it was made from (`solid.rs`, #3522): a particle is not
// drawn over a wall, fading out within a fifth of a cell of its face.
@group(1) @binding(17) var solid_field: texture_2d<f32>;
@group(1) @binding(18) var solid_cells: texture_2d<u32>;
// The cells the solid cells reach past the grid on each side (`SOLID_MARGIN` in
// `frontend/layers.rs`).
const SOLID_MARGIN: f32 = 2.0;

// `KIND_*` and `EMITTER_*` in frontend/particles.rs.
const K_GLYPHS: u32 = 15u;
const K_COLORS_SHIFT: u32 = 4u;
const K_COLORS: u32 = 7u;
const K_FOLLOW: u32 = 256u;
const K_PICK_LIFE: u32 = 512u;
const K_SHEAR: u32 = 1024u;
const K_TURN: u32 = 2048u;
const K_LIT: u32 = 4096u;
const K_CLIP: u32 = 8192u;
const K_RING: u32 = 16384u;
const E_TRAIL: u32 = 1u;
const E_FIELD: u32 = 2u;
const E_UNDIMMED: u32 = 8u;
const E_MARKED: u32 = 16u;
const E_WHERE_SHIFT: u32 = 5u;
const E_DENSITY_SHIFT: u32 = 21u;
const MASK_MARKED: u32 = 32u;
const LEVELS: u32 = 7u;

// The draws, each numbered for good.
const DRAW_BIRTH: u32 = 0u;
const DRAW_LIFE: u32 = 1u;
const DRAW_GLYPH: u32 = 2u;
const DRAW_PLACE_X: u32 = 3u;
const DRAW_PLACE_Y: u32 = 4u;
const DRAW_SPEED_X: u32 = 5u;
const DRAW_SPEED_Y: u32 = 6u;
const DRAW_RADIAL: u32 = 7u;
const DRAW_WANDER_X: u32 = 8u;
const DRAW_WANDER_Y: u32 = 9u;
const DRAW_SHADE: u32 = 10u;
const DRAW_DENSITY: u32 = 11u;
const DRAW_PHASE: u32 = 12u;
const PHASE_SLOT: u32 = 0x5bd1e995u;
const GOLDEN: u32 = 0x9e3779b9u;

const TAU: f32 = 6.2831855;
const WANDER_Y: f32 = 0.73;
const NO_DRAG: f32 = 0.001;
// A field's light range above this has no upper end.
const NO_LIGHT_MAX: f32 = 1e30;
// The steps of a unit of the field light (`FIELD_LIGHT_SCALE` in `frontend/layers.rs`).
const FIELD_LIGHT_SCALE: u32 = 1024u;

// In a pass's vertex output's `over`: cut pixel by pixel, and the emitter shows over marked cells.
const OVER_CLIP: u32 = 0x10000u;
const OVER_MARKED: u32 = 0x20000u;

fn mix32(v: u32) -> u32 {
    var x = v;
    x ^= x >> 16u;
    x *= 0x7feb352du;
    x ^= x >> 15u;
    x *= 0x846ca68bu;
    x ^= x >> 16u;
    return x;
}

fn unit(key: vec2<u32>, slot: u32, n: u32) -> f32 {
    let h = mix32(mix32(mix32(mix32(key.x) ^ key.y) ^ slot) ^ (n * GOLDEN));
    return f32(h >> 8u) / 16777216.0;
}

fn signed(key: vec2<u32>, slot: u32, n: u32) -> f32 {
    return unit(key, slot, n) * 2.0 - 1.0;
}

// The mask's bits at a level cell; none outside it.
fn mask_at(cell: vec2<i32>) -> u32 {
    let t = cell - params.mask_origin;
    let size = vec2<i32>(textureDimensions(mask));
    if any(t < vec2(0)) || any(t >= size) {
        return 0u;
    }
    let bits = textureLoad(mask, t, 0).rg;
    return bits.r | (bits.g << 8u);
}

// `m` turned so its y points `down`, and scaled by `down`'s length (`EmitterRow::down`).
fn turned(down: vec2<f32>, m: vec2<f32>) -> vec2<f32> {
    return vec2(down.y * m.x + down.x * m.y, down.y * m.y - down.x * m.x);
}

// How far along `[began, ended]` the moment `t` is.
fn along(began: f32, ended: f32, t: f32) -> f32 {
    if ended > began {
        return clamp((t - began) / (ended - began), 0.0, 1.0);
    }
    return select(0.0, 1.0, t >= ended);
}

// Where an emitter's source is at `t` (`cell`: a field's cell, in level cells).
fn source_at(e: Emitter, cell: vec2<i32>, t: f32) -> vec2<f32> {
    if (e.flags & E_FIELD) != 0u {
        return vec2<f32>(cell);
    }
    if (e.flags & E_TRAIL) != 0u {
        let x = along(e.span.x, e.span.y, t);
        return e.origin + (e.to - e.origin) * (x + e.tint.w * x * (1.0 - x));
    }
    let x = 1.0 - along(e.field.z, e.field.w, t);
    return e.field.xy + (e.origin - e.field.xy) * (1.0 - x * x * x);
}

fn life_of(kind: Kind, key: vec2<u32>, slot: u32) -> f32 {
    return kind.emission.z + unit(key, slot, DRAW_LIFE) * (kind.emission.w - kind.emission.z);
}

struct Motion {
    place: vec2<f32>,
    heading: vec2<f32>,
}

fn spin(v: vec2<f32>, c: f32, s: f32) -> vec2<f32> {
    return vec2(v.x * c - v.y * s, v.x * s + v.y * c);
}

// Where a particle is from its source at `age`, before the emitter's turn, and the way it is
// moving then. `aspect` is a cell's width against its height.
fn motion(kind: Kind, key: vec2<u32>, slot: u32, aspect: f32, age: f32) -> Motion {
    let gravity = kind.forces.x;
    let drag = kind.forces.y;
    let wander_rate = kind.forces.z;
    var arm: vec2<f32>;
    if (kind.flags.x & K_RING) != 0u {
        let angle = TAU * unit(key, slot, DRAW_PLACE_X);
        let distance = kind.ring.x + unit(key, slot, DRAW_PLACE_Y) * (kind.ring.y - kind.ring.x);
        arm = vec2(distance * cos(angle), distance * sin(angle));
    } else {
        arm = vec2(
            signed(key, slot, DRAW_PLACE_X) * kind.spawn.z * aspect,
            signed(key, slot, DRAW_PLACE_Y) * kind.spawn.w,
        );
    }
    let v = kind.velocity.xy
        + vec2(signed(key, slot, DRAW_SPEED_X), signed(key, slot, DRAW_SPEED_Y)) * kind.velocity.zw;
    var slowed = age;
    var left = 1.0;
    if drag > NO_DRAG {
        left = exp(-drag * age);
        slowed = (1.0 - left) / drag;
    }
    let radial = kind.ring.z + unit(key, slot, DRAW_RADIAL) * (kind.ring.w - kind.ring.z);
    let len = length(arm);
    var dir = vec2(0.0);
    if len > 0.0 {
        dir = arm / len;
    }
    let out = arm + radial * dir * slowed;
    let rate = TAU * kind.look.y;
    let s = sin(rate * age);
    let c = cos(rate * age);
    let swung = spin(out, c, s);
    let swing = spin(radial * dir * left + rate * vec2(-out.y, out.x), c, s);
    var moved_y: f32;
    var fall: f32;
    if drag > NO_DRAG {
        let terminal = gravity / drag;
        moved_y = (v.y - terminal) * slowed + terminal * age;
        fall = v.y * left + terminal * (1.0 - left);
    } else {
        moved_y = v.y * age + 0.5 * gravity * age * age;
        fall = v.y + gravity * age;
    }
    let phase = vec2(unit(key, slot, DRAW_WANDER_X), unit(key, slot, DRAW_WANDER_Y));
    let drift = kind.shape.xy * vec2(
        sin(TAU * (wander_rate * age + phase.x)),
        sin(TAU * (WANDER_Y * wander_rate * age + phase.y)),
    );
    var m: Motion;
    m.place = kind.spawn.xy + vec2(swung.x / aspect + v.x * slowed, swung.y + moved_y) + drift;
    m.heading = vec2(v.x * left + swing.x / aspect, fall + swing.y);
    return m;
}

fn alpha_at(kind: Kind, x: f32) -> f32 {
    var t = kind.alpha_t;
    var a = kind.alpha_a;
    if x <= t[0] {
        return a[0];
    }
    for (var i = 0; i < 3; i++) {
        if x < t[i + 1] {
            // From the fainter end, where the precision is.
            if a[i + 1] < a[i] {
                return a[i + 1] + (a[i] - a[i + 1]) * ((t[i + 1] - x) / (t[i + 1] - t[i]));
            }
            return a[i] + (a[i + 1] - a[i]) * ((x - t[i]) / (t[i + 1] - t[i]));
        }
    }
    return a[3];
}

// One particle at this frame's time, before light, glow, darkening, and the mask at its
// middle: `Particle` in frontend/particles.rs, and what the passes need of its rows.
struct Mote {
    alive: bool,
    place: vec2<f32>,
    color: vec4<f32>,
    glyph: u32,
    scale: f32,
    slant: f32,
    turn: vec2<f32>,
    birth: f32,
    source: vec2<f32>,
    slot: i32,
    glow: f32,
    kind_flags: u32,
    over: u32,
    emitter_flags: u32,
}

// The field light of the light grid's texel `t` (`LightGrid::flags`' blue and alpha): 0 where
// the cell is not lit or off the grid.
fn field_light_at(t: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(light_flags));
    if any(t < vec2(0)) || any(t >= size) {
        return 0.0;
    }
    let flags = textureLoad(light_flags, t, 0);
    if (flags.r & LIT) == 0u {
        return 0.0;
    }
    return f32(flags.b | (flags.a << 8u)) / f32(FIELD_LIGHT_SCALE);
}

// A field's cell spawns only where the mask has its `where` bits and its field light is in its
// range.
fn field_spawns(e: Emitter, cell: vec2<i32>) -> bool {
    let wanted = (e.flags >> E_WHERE_SHIFT) & 0xffffu;
    if (mask_at(cell) & wanted) != wanted {
        return false;
    }
    if e.field.z > 0.0 || e.field.w < NO_LIGHT_MAX {
        let level = field_light_at(cell - params.level_origin + vec2(MARGIN));
        if level < e.field.z || level > e.field.w {
            return false;
        }
    }
    return true;
}

fn mote(draw: u32, index: u32) -> Mote {
    var out: Mote;
    out.alive = false;
    let batch = draws[draw];
    let per = batch.slots * batch.counts;
    let whole = per * batch.cells;
    if whole == 0u {
        return out;
    }
    let row = batch.first + index / whole;
    let cell_index = (index % whole) / per;
    if row >= batch.emitter_rows {
        return out;
    }
    let e = emitters[row];
    if e.kind >= batch.kind_rows {
        return out;
    }
    let is_field = (e.flags & E_FIELD) != 0u;
    var kind = kinds[e.kind];
    var key = e.key;
    var cell = vec2(0);
    if is_field {
        // A smaller field of a run leaves the cells past its own empty.
        if cell_index >= u32(e.field.x) * u32(e.field.y) {
            return out;
        }
        let columns = max(u32(e.field.x), 1u);
        cell = vec2<i32>(e.origin) + vec2(i32(cell_index % columns), i32(cell_index / columns));
        if !field_spawns(e, cell) {
            return out;
        }
        key = vec2(mix32(key.x ^ bitcast<u32>(cell.x)), mix32(key.y ^ bitcast<u32>(cell.y)));
    }

    let rest = index % per;
    let back = i32(rest / batch.counts);
    let burst = kind.emission.y > 0.0;
    var slot = back;
    if !burst {
        if kind.emission.x <= 0.0 {
            return out;
        }
        slot = i32(floor(frame.time * kind.emission.x - unit(key, PHASE_SLOT, DRAW_PHASE))) - back;
    }
    out.slot = slot;
    let root = bitcast<u32>(slot);
    let density = (e.flags >> E_DENSITY_SHIFT) & 0xffu;
    if density < 255u && unit(key, root, DRAW_DENSITY) * 255.0 >= f32(density) {
        return out;
    }
    var birth: f32;
    if burst {
        if f32(slot) >= kind.emission.y {
            return out;
        }
        birth = e.span.x + unit(key, root, DRAW_BIRTH) * kind.look.w;
    } else {
        let phase = unit(key, PHASE_SLOT, DRAW_PHASE);
        let jitter = unit(key, root, DRAW_BIRTH) * kind.forces.w;
        birth = (f32(slot) + phase + jitter) / kind.emission.x;
        if !(e.span.x <= birth && birth <= e.span.y) {
            return out;
        }
    }

    // The chain's rows, and the path: the instance's digits in mixed radix, the last level's
    // count fastest.
    var chain: array<u32, 7>;
    var counts: array<u32, 7>;
    chain[0] = e.kind;
    for (var level = 1u; level <= batch.level; level++) {
        if level > params.chain_depth || level >= LEVELS {
            return out;
        }
        let next = kinds[chain[level - 1u]].flags.z;
        if next == 0u || next > batch.kind_rows {
            return out;
        }
        chain[level] = next - 1u;
        counts[level] = u32(kinds[next - 1u].emission.y);
        if counts[level] == 0u {
            return out;
        }
    }
    var digits = rest % batch.counts;
    var path = 0u;
    for (var level = batch.level; level >= 1u; level--) {
        path |= (digits % counts[level]) << (2u * (level - 1u));
        digits /= counts[level];
    }

    var aspect = 1.0;
    if params.cell_size.x > 0.0 && params.cell_size.y > 0.0 {
        aspect = params.cell_size.x / params.cell_size.y;
    }
    // The chain, from the root down: each ancestor at one age, its death.
    let follows = (kind.flags.x & K_FOLLOW) != 0u;
    let moves = (e.flags & (E_FIELD | E_TRAIL)) == 0u;
    var source = source_at(e, cell, birth);
    if moves && follows {
        source = source_at(e, cell, frame.time);
    }
    var base = source;
    var hashed = root;
    for (var level = 1u; level <= batch.level; level++) {
        let death = birth + life_of(kind, key, hashed);
        if !burst && death > e.span.y {
            return out;
        }
        if level == 1u && moves && follows {
            // A follow-up is left where it is born: where the source was at that death.
            source = source_at(e, cell, death);
            base = source;
        }
        base += turned(e.down, motion(kind, key, hashed, aspect, death - birth).place);
        kind = kinds[chain[level]];
        let sub = path & ((1u << (2u * level)) - 1u);
        hashed = mix32(root ^ mix32(level ^ (sub * GOLDEN)));
        birth = death + unit(key, hashed, DRAW_BIRTH) * kind.look.w;
    }
    let life = life_of(kind, key, hashed);
    let age = frame.time - birth;
    if !(0.0 <= age && age < life) {
        return out;
    }
    let x = age / life;
    let moved = motion(kind, key, hashed, aspect, age);
    out.place = base + turned(e.down, moved.place);

    let flags = kind.flags.x;
    let glyphs = max(flags & K_GLYPHS, 1u);
    var pick = unit(key, hashed, DRAW_GLYPH);
    if (flags & K_PICK_LIFE) != 0u {
        pick = x;
    }
    let g = min(u32(pick * f32(glyphs)), glyphs - 1u);
    out.glyph = (kind.glyphs[g / 2u] >> (16u * (g % 2u))) & 0xffffu;

    let stops = max((flags >> K_COLORS_SHIFT) & K_COLORS, 1u);
    var rgb = kind.colors[0].rgb;
    if stops > 1u {
        let t = x * f32(stops - 1u);
        let i = min(u32(t), stops - 2u);
        let f = t - f32(i);
        rgb = kind.colors[i].rgb + (kind.colors[i + 1u].rgb - kind.colors[i].rgb) * f;
    }
    let lightness = 1.0 + kind.look.z * signed(key, hashed, DRAW_SHADE);
    out.color = vec4(rgb * lightness * e.tint.rgb, alpha_at(kind, x));

    let cell_size = params.cell_size;
    out.slant = 0.0;
    out.turn = vec2(1.0, 0.0);
    if (flags & K_SHEAR) != 0u {
        let way = turned(e.down, kind.velocity.xy);
        if way.y != 0.0 {
            out.slant = way.x * cell_size.x / (way.y * cell_size.y);
        }
    } else if (flags & K_TURN) != 0u {
        let way = turned(e.down, moved.heading) * cell_size;
        let speed = length(way);
        if speed > 0.0 {
            out.turn = way / speed;
        }
    }
    out.scale = kind.shape.z + x * (kind.shape.w - kind.shape.z);
    out.birth = birth;
    out.source = source;
    out.glow = kind.look.x;
    out.kind_flags = flags;
    out.over = kind.flags.y;
    out.emitter_flags = e.flags;
    out.alive = true;
    return out;
}

// What of a particle shows at framebuffer pixel `frag`: all of it on an open cell; on a solid
// one, none past a fifth of a cell from the face, by the solid field's share (a half at the face).
fn off_walls(frag: vec2<f32>) -> f32 {
    let at = (frag - params.origin) / params.cell_size + SOLID_MARGIN;
    if textureLoad(solid_cells, vec2<i32>(floor(at)), 0).r == 0u {
        return 1.0;
    }
    let size = vec2<f32>(textureDimensions(solid_cells));
    let share = textureSampleLevel(solid_field, smooth_sampler, at / size, 0.0).r;
    return 1.0 - smoothstep(0.5, 0.75, share);
}

// Whether a particle of an emitter shows over the cell with these mask bits.
fn shows(bits: u32, over: u32, marked: bool) -> bool {
    return (bits & over) == over || (marked && (bits & MASK_MARKED) != 0u);
}

// A particle's colour on screen (docs/design/particles.md, 9.2): a glowing one is a light
// itself; a lit one is shaded once, at its middle (or by its source's cell where that point is
// not lit), and kept within display white; any other is drawn as written.
fn colored(p: Mote) -> vec3<f32> {
    var keep = 1.0 - params.dim;
    if (p.emitter_flags & E_UNDIMMED) != 0u {
        keep = 1.0;
    }
    if p.glow > 0.0 {
        return p.color.rgb * (1.0 + p.glow * params.glow_gain) * keep;
    }
    if (p.kind_flags & K_LIT) == 0u {
        return p.color.rgb * keep;
    }
    let at = p.place + vec2(0.5) - vec2<f32>(params.level_origin);
    var light = light_at(vec2<i32>(floor(at)), fract(at));
    if !light.lit {
        let home = floor(p.source + vec2(0.5)) - vec2<f32>(params.level_origin);
        light = light_at(vec2<i32>(home), vec2(0.5));
    }
    if !light.lit {
        return min(p.color.rgb * keep, vec3(1.0));
    }
    return min(shade(p.color.rgb, light, TERRAIN_FLOOR * keep), vec3(1.0));
}

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    // The place in the glyph's slot, in 1:1 atlas pixels.
    @location(0) local: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) glyph: u32,
    // The mask bits it shows over, `OVER_CLIP`, and `OVER_MARKED`.
    @location(3) @interpolate(flat) over: u32,
}

// A quad's corners as a strip of four vertices: the top two, then the bottom two (y down).
// The corner of vertex `vertex` of a strip of four (a draw's first vertex is a multiple of 4).
fn corner_of(vertex: u32) -> vec2<f32> {
    return vec2(f32(vertex & 1u), f32((vertex >> 1u) & 1u));
}

@vertex
fn vertex(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> VertexOutput {
    var out: VertexOutput;
    // A particle that is not drawn: a quad of no size, off the screen.
    out.position = vec4(2.0, 2.0, 0.0, 1.0);
    let p = mote(vertex / 4u, instance);
    if !p.alive {
        return out;
    }
    let marked = (p.emitter_flags & E_MARKED) != 0u;
    if !shows(mask_at(vec2<i32>(floor(p.place + vec2(0.5)))), p.over, marked) {
        return out;
    }
    let corner = corner_of(vertex);
    let cell = params.cell_size;
    let center = params.origin + (p.place - vec2<f32>(params.level_origin) + vec2(0.5)) * cell;
    var d = (corner - vec2(0.5)) * cell * p.scale;
    d.x += p.slant * d.y;
    out.position = clip_from_pixels(center + spin(d, p.turn.x, p.turn.y));
    out.local = corner * cell;
    out.color = vec4(colored(p), p.color.a);
    out.glyph = p.glyph;
    out.over = p.over;
    if (p.kind_flags & K_CLIP) != 0u {
        out.over |= OVER_CLIP;
    }
    if marked {
        out.over |= OVER_MARKED;
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let frag = in.position.xy;
    if any(frag < params.clip_min) || any(frag >= params.clip_max) {
        return vec4(0.0);
    }
    if (in.over & OVER_CLIP) != 0u {
        let cell = vec2<i32>(floor((frag - params.origin) / params.cell_size)) + params.level_origin;
        if !shows(mask_at(cell), in.over & 0xffffu, (in.over & OVER_MARKED) != 0u) {
            return vec4(0.0);
        }
    }
    let slot = vec2<f32>(f32(in.glyph % params.atlas_columns), f32(in.glyph / params.atlas_columns));
    let ss = f32(params.supersample);
    // Stay half a texel inside the slot so filtering never reads a neighbor.
    let p = clamp(in.local * ss, vec2(0.5), params.cell_size * ss - vec2(0.5));
    let size = vec2<f32>(textureDimensions(smooth_atlas));
    let coverage = textureSampleLevel(smooth_atlas, smooth_sampler, (slot * params.cell_size * ss + p) / size, 0.0).r;
    return vec4(in.color.rgb, in.color.a * coverage * off_walls(frag));
}
