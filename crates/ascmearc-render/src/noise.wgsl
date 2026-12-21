// The hashes and the value noise over the level that the console and the sky's shadows share
// (`fine_noise`: the ground's fine field, which varies a tree's shadow's height too).

// `scramble` in anim.rs (MurmurHash3 finalizer).
fn scramble(x: u32) -> u32 {
    var h = x;
    h ^= h >> 16u;
    h *= 0x85ebca6bu;
    h ^= h >> 13u;
    h *= 0xc2b2ae35u;
    return h ^ (h >> 16u);
}

// `cell_hash` in anim.rs.
fn cell_hash(p: vec2<i32>) -> u32 {
    return scramble((bitcast<u32>(p.x) * 0x8da6b343u) ^ (bitcast<u32>(p.y) * 0xd8163841u));
}

// `hash_phase` in anim.rs.
fn hash_phase(h: u32) -> f32 {
    return f32(h >> 8u) / 16777216.0;
}

// Value noise over the level, 0 to 1, in pieces a cell wide across at `p` in cell widths.
fn level_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash_phase(cell_hash(i));
    let b = hash_phase(cell_hash(i + vec2(1, 0)));
    let c = hash_phase(cell_hash(i + vec2(0, 1)));
    let d = hash_phase(cell_hash(i + vec2(1, 1)));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// The ground's fine noise field at level point `at` (in cell widths), 0 to 1: patches about
// `GROUND_FINE` cells across, turned off the grid's axes so no row or column shows.
const GROUND_FINE: f32 = 2.5;
const GROUND_TURN: mat2x2<f32> = mat2x2<f32>(0.8, 0.6, -0.6, 0.8);
fn fine_noise(at: vec2<f32>) -> f32 {
    return level_noise(transpose(GROUND_TURN) * at / GROUND_FINE + 51.0);
}
