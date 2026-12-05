//! Tests of the particle reference (`frontend::particles::evaluate`), and the rows they and the
//! renderer's own tests are made from. Built for tests alone, and outside the seam's folder:
//! the seam's sources are held to naming nothing but `std` and themselves.

use crate::frontend::particles::*;

/// A plain kind: 8 a second, living 0.7 to 1 s, one glyph (slot 1), white, fading in and out,
/// lit, standing still where its source is.
pub(crate) fn kind() -> KindRow {
    KindRow {
        emission: [8.0, 0.0, 0.7, 1.0],
        forces: [0.0, 0.0, 0.35, 1.0],
        shape: [0.0, 0.0, 1.0, 1.0],
        alpha_t: [0.0, 0.1, 0.5, 1.0],
        alpha_a: [0.0, 1.0, 1.0, 0.0],
        colors: [[1.0; 4]; 4],
        glyphs: [1, 0, 0, 0],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_LIT, 1, 0, 0],
        ..KindRow::default()
    }
}

/// The counts of a kind's flags.
pub(crate) fn looks(glyphs: u32, colors: u32) -> u32 {
    glyphs | colors << KIND_COLORS_SHIFT
}

/// `kind` as a burst of `count`.
pub(crate) fn burst(count: u32, kind: KindRow) -> KindRow {
    KindRow {
        emission: [0.0, count as f32, kind.emission[2], kind.emission[3]],
        ..kind
    }
}

/// An emitter of the kind in row `kind` at `origin`: upright, untinted, emitting for ever.
pub(crate) fn emitter(kind: u32, key: u64, origin: [f32; 2]) -> EmitterRow {
    EmitterRow {
        origin,
        to: origin,
        span: [f32::NEG_INFINITY, f32::INFINITY],
        down: [0.0, 1.0],
        tint: [1.0, 1.0, 1.0, 0.0],
        key: [key as u32, (key >> 32) as u32],
        kind,
        flags: emitter_flags(0, 0, 1.0),
        field: [origin[0], origin[1], 0.0, 0.0],
    }
}

/// A burst's emitter, going off at `start`.
pub(crate) fn burst_at(kind: u32, key: u64, origin: [f32; 2], start: f32) -> EmitterRow {
    EmitterRow {
        span: [start, start],
        ..emitter(kind, key, origin)
    }
}

/// Cells of 10 by 20 pixels, chains three deep.
pub(crate) fn params() -> ParticleParams {
    ParticleParams {
        cell_size: [10.0, 20.0],
        chain_depth: 3,
        ..ParticleParams::default()
    }
}

/// The firework of the design's section 6 from row `first` on: a shell, four sparks at its
/// top, two embers where each spark burns out, a wisp of smoke where each ember dies.
pub(crate) fn firework(first: u32) -> [KindRow; 4] {
    let plain = KindRow {
        alpha_t: [0.0, 0.0, 1.0, 1.0],
        alpha_a: [1.0; 4],
        ..kind()
    };
    let shell = KindRow {
        emission: [0.0, 1.0, 0.6, 0.6],
        velocity: [0.0, -9.0, 0.0, 0.0],
        forces: [8.0, 0.0, 0.35, 1.0],
        flags: [plain.flags[0], 1, first + 2, 0],
        ..plain
    };
    let spark = KindRow {
        emission: [0.0, 4.0, 0.5, 0.7],
        ring: [0.1, 0.1, 3.0, 3.0],
        forces: [1.5, 2.0, 0.35, 1.0],
        look: [0.7, 0.0, 0.15, 0.0],
        glyphs: [1 | 2 << 16, 3, 0, 0],
        flags: [
            looks(3, 2) | KIND_FOLLOW | KIND_PICK_LIFE | KIND_RING,
            1,
            first + 3,
            0,
        ],
        colors: [
            [1.0, 0.7, 0.2, 1.0],
            [1.0, 0.1, 0.05, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        ..plain
    };
    let ember = KindRow {
        emission: [0.0, 2.0, 0.4, 0.6],
        velocity: [0.0, 0.0, 0.3, 0.2],
        forces: [3.0, 0.0, 0.35, 1.0],
        look: [0.4, 0.0, 0.0, 0.1],
        shape: [0.0, 0.0, 0.5, 0.5],
        flags: [plain.flags[0], 1, first + 4, 0],
        ..plain
    };
    let smoke = KindRow {
        emission: [0.0, 1.0, 0.8, 1.2],
        velocity: [0.0, -0.3, 0.0, 0.0],
        shape: [0.1, 0.0, 0.8, 0.8],
        flags: [looks(1, 1) | KIND_FOLLOW, 1, 0, 0],
        ..plain
    };
    [shell, spark, ember, smoke]
}

fn at(slot: i32) -> Instance {
    Instance {
        slot,
        ..Instance::default()
    }
}

fn close(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4
}

#[test]
fn the_hash_is_the_one_written_down() {
    // The design's 9.5, computed by hand once: a change here moves every particle.
    assert_eq!(mix(0), 0);
    assert_eq!(mix(1), 0x6889_90c0);
    assert_eq!(draw([1, 2], 3, 4), 0xb443_369b);
    assert_eq!(draw([0xdead_beef, 7], u32::MAX, 12), 0xb9cc_78f5);
    assert_ne!(draw([1, 2], 3, 4), draw([1, 2], 3, 5));
    assert_ne!(draw([1, 2], 3, 4), draw([1, 2], 4, 4));
    assert_ne!(draw([1, 2], 3, 4), draw([2, 1], 3, 4));
}

/// A draw's unit is its top 24 bits over 2²⁴: in `[0, 1)`, as even as the hash.
#[test]
fn a_unit_is_the_draws_top_24_bits_over_two_to_the_24() {
    for slot in [0, 1, 77, 4000] {
        let bits = draw([7, 9], slot, DRAW_LIFE) >> 8;
        assert_eq!(unit([7, 9], slot, DRAW_LIFE), bits as f32 / 16_777_216.0);
    }
    // Its ends: the least is 0, the most short of 1.
    assert!(((u32::MAX >> 8) as f32 / 16_777_216.0) < 1.0);
}

#[test]
fn a_continuous_emitter_is_the_same_at_the_same_moment() {
    let (kinds, p) = ([kind()], params());
    let rows = [emitter(0, 34, [3.0, 4.0])];
    assert_eq!(
        alive(&p, &kinds, &rows, 12.34),
        alive(&p, &kinds, &rows, 12.34)
    );
}

#[test]
fn two_sources_emit_differently() {
    let (kinds, p) = ([kind()], params());
    let one = alive(&p, &kinds, &[emitter(0, 34, [3.0, 4.0])], 12.34);
    let other = alive(&p, &kinds, &[emitter(0, 35, [3.0, 4.0])], 12.34);
    assert_ne!(one, other);
}

#[test]
fn a_continuous_emitter_has_always_been_emitting() {
    // At the very start there are particles born before it, mid-life.
    let (kinds, p) = ([kind()], params());
    let first = alive(&p, &kinds, &[emitter(0, 34, [3.0, 4.0])], 0.0);
    assert!(first.iter().any(|(_, q)| q.birth < 0.0), "{first:?}");
}

#[test]
fn the_slots_of_a_draw_hold_every_live_particle() {
    // No particle of any slot outside the draw's is alive, at any moment.
    let (kinds, p) = ([kind()], params());
    let e = emitter(0, 5, [0.0; 2]);
    for step in 0..200 {
        let time = step as f32 * 0.137;
        let drawn = alive(&p, &kinds, &[e], time).len();
        let newest = newest_slot(&kinds[0], e.key, time);
        let all = (newest - 40..=newest + 40)
            .filter(|slot| evaluate(&p, &kinds, &e, at(*slot), time).is_some())
            .count();
        assert_eq!(drawn, all, "at {time}");
    }
}

#[test]
fn a_particle_keeps_its_identity_over_its_life() {
    let rising = KindRow {
        velocity: [0.0, -1.5, 0.4, 0.3],
        glyphs: [1 | 2 << 16, 3, 0, 0],
        flags: [looks(3, 1) | KIND_FOLLOW, 1, 0, 0],
        ..burst(1, kind())
    };
    let (kinds, p) = ([rising], params());
    let e = burst_at(0, 55, [0.0; 2], 2.0);
    let young = evaluate(&p, &kinds, &e, at(0), 2.1).expect("alive");
    let old = evaluate(&p, &kinds, &e, at(0), 2.5).expect("alive");
    assert_eq!(young.glyph, old.glyph);
    assert_eq!((young.birth, young.life), (old.birth, old.life));
    assert!(old.place[1] < young.place[1], "it rises");
    assert_eq!(evaluate(&p, &kinds, &e, at(0), 1.9), None);
    assert_eq!(evaluate(&p, &kinds, &e, at(0), 3.0), None);
}

#[test]
fn a_burst_shows_its_count_then_ends() {
    let (kinds, p) = ([burst(6, kind())], params());
    let rows = [burst_at(0, 42, [0.0; 2], 1.0)];
    assert_eq!(alive(&p, &kinds, &rows, 1.05).len(), 6);
    assert!(alive(&p, &kinds, &rows, 0.95).is_empty());
    assert!(alive(&p, &kinds, &rows, 2.0).is_empty());
    assert_eq!(evaluate(&p, &kinds, &rows[0], at(6), 1.05), None);
    assert_eq!(evaluate(&p, &kinds, &rows[0], at(-1), 1.05), None);
}

#[test]
fn a_life_is_drawn_from_its_range_and_one_number_is_exact() {
    let (kinds, p) = ([burst(1, kind())], params());
    for key in 0..200 {
        let e = burst_at(0, key, [0.0; 2], 0.0);
        let alive = |age| evaluate(&p, &kinds, &e, at(0), age).is_some();
        assert!(alive(0.69) && !alive(1.0), "key {key}");
    }
    let exact = [KindRow {
        emission: [0.0, 1.0, 0.5, 0.5],
        ..kind()
    }];
    for key in 0..50 {
        let e = burst_at(0, key, [0.0; 2], 0.0);
        let alive = |age| evaluate(&p, &exact, &e, at(0), age).is_some();
        assert!(alive(0.499) && !alive(0.5));
    }
}

#[test]
fn the_alpha_curve_is_straight_lines_between_its_points() {
    let flicker = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        alpha_t: [0.2, 0.4, 0.6, 0.8],
        alpha_a: [1.0, 0.2, 1.0, 0.0],
        ..kind()
    };
    let p = params();
    let e = burst_at(0, 1, [0.0; 2], 0.0);
    let alpha = |kind: KindRow, x: f32| evaluate(&p, &[kind], &e, at(0), x).unwrap().color[3];
    assert_eq!(alpha(flicker, 0.0), 1.0);
    assert!((alpha(flicker, 0.3) - 0.6).abs() < 1e-6);
    assert!((alpha(flicker, 0.5) - 0.6).abs() < 1e-6);
    assert_eq!(alpha(flicker, 0.9), 0.0);
    // Points at one moment are a step.
    let step = KindRow {
        alpha_t: [0.0, 0.0, 1.0, 1.0],
        alpha_a: [0.5; 4],
        ..flicker
    };
    assert_eq!((alpha(step, 0.0), alpha(step, 0.99)), (0.5, 0.5));
    // The fade's shorthand, as the loader writes it: in over a tenth, out over the last half.
    let fade = burst(1, kind());
    let fade = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        ..fade
    };
    assert_eq!(alpha(fade, 0.0), 0.0);
    assert!((alpha(fade, 0.05) - 0.5).abs() < 1e-6);
    assert_eq!(alpha(fade, 0.3), 1.0);
    assert!((alpha(fade, 0.75) - 0.5).abs() < 1e-6);
}

#[test]
fn colours_run_over_the_stops_and_a_tint_multiplies_them() {
    let two = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        colors: [
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 0.5, 0.25, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        flags: [looks(1, 2) | KIND_FOLLOW, 1, 0, 0],
        ..kind()
    };
    let p = params();
    let e = burst_at(0, 3, [0.0; 2], 0.0);
    let plain = evaluate(&p, &[two], &e, at(0), 0.5).unwrap();
    assert_eq!(plain.color[..3], [0.5, 0.25, 0.125]);
    let red = EmitterRow {
        tint: [1.0, 0.0, 0.0, 0.0],
        ..e
    };
    let tinted = evaluate(&p, &[two], &red, at(0), 0.5).unwrap();
    assert_eq!(tinted.color, [0.5, 0.0, 0.0, plain.color[3]]);
    assert_eq!((tinted.place, tinted.glyph), (plain.place, plain.glyph));
}

#[test]
fn a_turned_emitter_moves_its_way() {
    let moving = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        spawn: [0.2, 0.0, 0.0, 0.0],
        velocity: [0.0, 1.0, 0.0, 0.0],
        ..kind()
    };
    let p = params();
    let e = burst_at(0, 1, [0.0; 2], 0.0);
    let upright = evaluate(&p, &[moving], &e, at(0), 0.5).unwrap();
    assert!(close(upright.place, [0.2, 0.5]), "{:?}", upright.place);
    // Turned to run east: its y (downstream) is east, its x north.
    let east = EmitterRow {
        down: [1.0, 0.0],
        ..e
    };
    let turned = evaluate(&p, &[moving], &east, at(0), 0.5).unwrap();
    assert!(close(turned.place, [0.5, -0.2]), "{:?}", turned.place);
}

#[test]
fn downs_length_is_the_emitters_unit() {
    // A plain kind with an offset, an area, a velocity, gravity, and wander; a ring with
    // `radial` and `orbit`; a sheared and a turned one; and the firework's chain (rows 4 on).
    let plain = KindRow {
        emission: [6.0, 0.0, 0.5, 0.9],
        spawn: [0.3, -0.4, 0.5, 0.25],
        velocity: [0.7, -1.1, 0.4, 0.3],
        forces: [2.0, 0.0, 0.6, 1.0],
        shape: [0.1, 0.05, 0.8, 0.4],
        ..kind()
    };
    let ring = KindRow {
        emission: [0.0, 5.0, 0.8, 0.8],
        ring: [0.4, 0.9, 1.0, 2.0],
        look: [0.0, 0.3, 0.0, 0.2],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_RING, 1, 0, 0],
        ..kind()
    };
    let flags = |lean| [looks(1, 1) | lean, 1, 0, 0];
    let sheared = KindRow {
        flags: flags(KIND_SHEAR),
        ..plain
    };
    let leaning = KindRow {
        forces: [3.0, 0.8, 0.6, 1.0],
        flags: flags(KIND_TURN),
        ..plain
    };
    let mut kinds = vec![plain, ring, sheared, leaning];
    kinds.extend(firework(4));
    let p = params();
    let rows = |down: [f32; 2], origin: [f32; 2]| -> Vec<EmitterRow> {
        let rows = [
            emitter(0, 1, origin),
            burst_at(1, 2, origin, 0.0),
            emitter(2, 3, origin),
            emitter(3, 4, origin),
            burst_at(4, 5, origin, 0.0),
        ];
        rows.map(|e| EmitterRow { down, ..e }).to_vec()
    };
    // Each particle of the scaled rows against the upright one's: `place − source` times `k`
    // turned, and nothing else changed. A power of two scales a float exactly, so about the
    // level's origin the places are equal to the bit; any other length, to rounding.
    let check = |down: [f32; 2], k: f32, origin: [f32; 2], exact: bool| {
        let mut seen = [0; 5];
        for time in [0.1, 0.45, 0.8, 1.2, 1.6] {
            let upright = alive(&p, &kinds, &rows([0.0, 1.0], origin), time);
            let scaled = alive(&p, &kinds, &rows(down, origin), time);
            // `down` is `k` times a unit vector `u`: y runs along `u`, x to its right.
            let u = [down[0] / k, down[1] / k];
            let unit = alive(&p, &kinds, &rows(u, origin), time);
            assert_eq!(upright.len(), scaled.len(), "at {time}");
            assert_eq!(unit.len(), scaled.len(), "at {time}");
            for (((row, a), (_, b)), (_, c)) in upright.iter().zip(&scaled).zip(&unit) {
                let m = [a.place[0] - a.source[0], a.place[1] - a.source[1]];
                let want = [
                    k * (u[1] * m[0] + u[0] * m[1]),
                    k * (u[1] * m[1] - u[0] * m[0]),
                ];
                let got = [b.place[0] - b.source[0], b.place[1] - b.source[1]];
                let what = format!("row {row} at {time}, down {down:?}: {got:?} for {want:?}");
                let near = |a: f32, b: f32| (a - b).abs() <= 1e-5 * (1.0 + b.abs());
                if exact {
                    assert_eq!(got, want, "{what}");
                } else {
                    assert!(near(got[0], want[0]) && near(got[1], want[1]), "{what}");
                }
                assert_eq!(b.source, a.source);
                assert_eq!((b.scale, b.birth, b.life), (a.scale, a.birth, a.life));
                assert_eq!((b.glyph, b.color), (a.glyph, a.color));
                // The lean is the unit `down`'s: only the length differs.
                if exact {
                    assert_eq!((b.slant, b.turn), (c.slant, c.turn), "{what}");
                }
                assert!(near(b.slant, c.slant), "{what}: slant");
                assert!(
                    near(b.turn[0], c.turn[0]) && near(b.turn[1], c.turn[1]),
                    "{what}: turn"
                );
                seen[*row] += 1;
            }
        }
        // Every row was seen, the chain at more than its shell.
        assert!(seen.iter().all(|n| *n > 3) && seen[4] > 10, "{seen:?}");
    };
    for k in [0.5, 2.0, 4.0] {
        check([0.0, k], k, [0.0; 2], true);
        // Turned east: the unit vector `[1, 0]` times a power of two is still exact.
        check([k, 0.0], k, [0.0; 2], true);
    }
    check([0.0, 3.0], 3.0, [5.0, 7.0], false);
    check([1.2, 1.6], 2.0, [5.0, 7.0], false);
}

#[test]
fn gravity_and_drag_have_their_closed_forms() {
    let p = params();
    let e = burst_at(0, 1, [0.0; 2], 0.0);
    let thrown = KindRow {
        emission: [0.0, 1.0, 2.0, 2.0],
        velocity: [1.0, -2.0, 0.0, 0.0],
        forces: [4.0, 0.0, 0.35, 1.0],
        ..kind()
    };
    let q = evaluate(&p, &[thrown], &e, at(0), 1.0).unwrap();
    assert!(close(q.place, [1.0, -2.0 + 0.5 * 4.0]), "{:?}", q.place);
    // With drag a speed dies away: after a long time it has covered `v / drag`, and falls at
    // `gravity / drag`.
    let dragged = KindRow {
        emission: [0.0, 1.0, 30.0, 30.0],
        velocity: [1.0, 0.0, 0.0, 0.0],
        forces: [4.0, 2.0, 0.35, 1.0],
        ..kind()
    };
    let (a, b) = (
        evaluate(&p, &[dragged], &e, at(0), 20.0).unwrap(),
        evaluate(&p, &[dragged], &e, at(0), 21.0).unwrap(),
    );
    assert!((a.place[0] - 0.5).abs() < 1e-4, "{:?}", a.place);
    assert!((b.place[1] - a.place[1] - 2.0).abs() < 1e-3);
    // A drag too small to count is none.
    let barely = KindRow {
        forces: [4.0, 1e-6, 0.35, 1.0],
        ..thrown
    };
    assert_eq!(
        evaluate(&p, &[barely], &e, at(0), 1.0).unwrap().place,
        q.place
    );
}

/// A particle's arm from `offset`, on screen (in cell heights): cells are 10 by 20 pixels.
fn arm(place: [f32; 2]) -> [f32; 2] {
    [place[0] * 0.5, place[1]]
}

#[test]
fn orbit_turns_the_arm_round_the_offset() {
    let ring = KindRow {
        emission: [0.0, 1.0, 4.0, 4.0],
        ring: [1.0, 1.0, 0.0, 0.0],
        look: [0.0, 0.5, 0.0, 0.0],
        flags: [looks(1, 1) | KIND_FOLLOW | KIND_RING, 1, 0, 0],
        ..kind()
    };
    let p = params();
    for key in 0..20 {
        let e = burst_at(0, key, [0.0; 2], 0.0);
        let place = |kind: KindRow, age: f32| evaluate(&p, &[kind], &e, at(0), age).unwrap().place;
        // A quarter of `1 / orbit` old: a quarter turn, clockwise on screen (y down), at the
        // ring's distance.
        let (start, quarter) = (arm(place(ring, 0.0)), arm(place(ring, 0.5)));
        assert!((start[0].hypot(start[1]) - 1.0).abs() < 1e-4);
        assert!(
            close(quarter, [-start[1], start[0]]),
            "{start:?} {quarter:?}"
        );
        let back = KindRow {
            look: [0.0, -0.5, 0.0, 0.0],
            ..ring
        };
        assert!(close(arm(place(back, 0.5)), [start[1], -start[0]]));
        // At 0 nothing turns: every place is the place without the field.
        let still = KindRow {
            look: [0.0; 4],
            ..ring
        };
        assert!(close(place(still, 0.5), place(still, 0.0)));
        assert!(close(place(still, 0.0), place(ring, 0.0)));
    }
}

#[test]
fn shade_makes_each_particle_a_little_brighter_or_darker_for_its_life() {
    let plain = KindRow {
        emission: [0.0, 64.0, 1.0, 1.0],
        colors: [
            [0.8, 0.4, 0.2, 1.0],
            [0.2, 0.4, 0.6, 1.0],
            [0.0; 4],
            [0.0; 4],
        ],
        spawn: [0.0, 0.0, 1.0, 1.0],
        flags: [looks(1, 2) | KIND_FOLLOW, 1, 0, 0],
        ..kind()
    };
    let shaded = KindRow {
        look: [0.0, 0.0, 0.3, 0.0],
        ..plain
    };
    let p = params();
    let e = burst_at(0, 77, [0.0; 2], 0.0);
    let mut factors = Vec::new();
    for slot in 0..64 {
        let factor = |age: f32| {
            let a = evaluate(&p, &[plain], &e, at(slot), age).unwrap();
            let b = evaluate(&p, &[shaded], &e, at(slot), age).unwrap();
            // No other draw of the particle moves, and its alpha is untouched.
            assert_eq!(
                (a.place, a.glyph, a.color[3]),
                (b.place, b.glyph, b.color[3])
            );
            let f = b.color[0] / a.color[0];
            // Brightness only: the same factor on every channel, so the hue stays.
            assert!((b.color[1] / a.color[1] - f).abs() < 1e-5);
            assert!((b.color[2] / a.color[2] - f).abs() < 1e-5);
            f
        };
        let (early, late) = (factor(0.2), factor(0.7));
        assert!((early - late).abs() < 1e-5, "fixed for its life");
        assert!((0.7..=1.3).contains(&early));
        factors.push(early);
    }
    let (least, most) = (
        factors.iter().fold(2.0f32, |a, b| a.min(*b)),
        factors.iter().fold(0.0f32, |a, b| a.max(*b)),
    );
    assert!(least < 0.85 && most > 1.15, "{least} to {most}");
}

#[test]
fn stagger_spreads_a_bursts_births() {
    let staggered = KindRow {
        look: [0.0, 0.0, 0.0, 0.5],
        ..burst(32, kind())
    };
    let p = params();
    let e = burst_at(0, 9, [0.0; 2], 3.0);
    let mut births = Vec::new();
    for slot in 0..32 {
        // Each lives its life from its own birth.
        let birth = 3.0 + unit(e.key, slot as u32, DRAW_BIRTH) * 0.5;
        let q = evaluate(&p, &[staggered], &e, at(slot), birth + 0.3).expect("alive");
        assert_eq!(q.birth, birth);
        assert!((3.0..=3.5).contains(&q.birth));
        assert_eq!(
            evaluate(&p, &[staggered], &e, at(slot), birth - 0.001),
            None
        );
        assert_eq!(
            evaluate(&p, &[staggered], &e, at(slot), birth + q.life + 0.001),
            None
        );
        births.push(q.birth);
        // At 0 every birth is the start.
        let together = evaluate(&p, &[burst(32, kind())], &e, at(slot), 3.3).unwrap();
        assert_eq!(together.birth, 3.0);
    }
    let (first, last) = (
        births.iter().fold(9.0f32, |a, b| a.min(*b)),
        births.iter().fold(0.0f32, |a, b| a.max(*b)),
    );
    assert!(last - first > 0.35, "{first} to {last}");
}

/// A burst of 400 shells, each with sparks after it, at a density: the kinds, the params, and
/// the emitter.
fn dense(density: f32) -> ([KindRow; 2], ParticleParams, EmitterRow) {
    let [shell, spark, ..] = firework(0);
    let shells = KindRow {
        emission: [0.0, 400.0, 0.6, 0.6],
        flags: [shell.flags[0], 1, 2, 0],
        ..shell
    };
    let kinds = [
        shells,
        KindRow {
            flags: [spark.flags[0], 1, 0, 0],
            ..spark
        },
    ];
    let e = EmitterRow {
        flags: emitter_flags(0, 0, density),
        ..burst_at(0, 4, [0.0; 2], 0.0)
    };
    (kinds, params(), e)
}

/// The slots of the burst kept at `density`.
fn kept(density: f32) -> Vec<i32> {
    let (kinds, p, e) = dense(density);
    (0..400)
        .filter(|slot| evaluate(&p, &kinds, &e, at(*slot), 0.1).is_some())
        .collect()
}

#[test]
fn a_whole_density_keeps_every_slot() {
    assert_eq!(kept(1.0).len(), 400);
}

/// A slot is kept when its density draw, in 255ths, is under the density's byte.
#[test]
fn a_density_keeps_the_slots_whose_draw_is_under_it() {
    let (.., e) = dense(0.4);
    let byte = (0.4_f32 * 255.0).round();
    let drawn: Vec<i32> = (0..400)
        .filter(|&slot| unit(e.key, slot as u32, DRAW_DENSITY) * 255.0 < byte)
        .collect();
    assert_eq!(kept(0.4), drawn);
}

#[test]
fn a_higher_density_keeps_what_a_lower_one_keeps() {
    let (some, more) = (kept(0.4), kept(0.7));
    assert!(some.iter().all(|slot| more.contains(slot)));
}

/// The children of a slot, after the shell's death at 0.6: there only where it was kept.
#[test]
fn a_dropped_parent_has_no_children() {
    let (kinds, p, e) = dense(0.4);
    let some = kept(0.4);
    for slot in 0..400 {
        let child = Instance {
            slot,
            level: 1,
            path: 0,
            cell: 0,
        };
        let born = evaluate(&p, &kinds, &e, child, 0.7).is_some();
        assert_eq!(born, some.contains(&slot), "slot {slot}");
    }
}

#[test]
fn a_follow_up_is_born_where_and_when_its_parent_dies() {
    let kinds = firework(0);
    let p = params();
    let e = burst_at(0, 21, [5.0, 5.0], 1.0);
    let shell = evaluate(&p, &kinds, &e, at(0), 1.1).unwrap();
    let death = shell.birth + shell.life;
    let top = evaluate(&p, &kinds, &e, at(0), death - 1e-4).unwrap().place;
    let mut places = Vec::new();
    for j in 0..4 {
        let child = Instance {
            slot: 0,
            level: 1,
            path: j,
            cell: 0,
        };
        assert_eq!(
            evaluate(&p, &kinds, &e, child, death - 0.01),
            None,
            "not yet"
        );
        let spark = evaluate(&p, &kinds, &e, child, death + 1e-4).expect("born");
        assert_eq!(spark.birth, death);
        // On its ring of a tenth of a cell height about the shell's last place.
        let from = arm([spark.place[0] - top[0], spark.place[1] - top[1]]);
        assert!((from[0].hypot(from[1]) - 0.1).abs() < 5e-3, "{from:?}");
        places.push(spark.place);
    }
    assert!(
        places.windows(2).all(|w| w[0] != w[1]),
        "the children differ"
    );
    let fifth = Instance {
        slot: 0,
        level: 1,
        path: 4 & 3,
        cell: 0,
    };
    assert!(evaluate(&p, &kinds, &e, fifth, death + 1e-4).is_some());
    // Child 0 is the same particle whatever the count.
    let mut one = kinds;
    one[1].emission[1] = 1.0;
    let first = Instance {
        slot: 0,
        level: 1,
        path: 0,
        cell: 0,
    };
    assert_eq!(
        evaluate(&p, &one, &e, first, death + 0.2),
        evaluate(&p, &kinds, &e, first, death + 0.2)
    );
    let second = Instance { path: 1, ..first };
    assert_eq!(evaluate(&p, &one, &e, second, death + 0.2), None);
}

/// A drip that stands still where its source is, ten a second, each leaving a ring where it
/// dies; the ring stands still too. Rows 0 and 1.
fn drip_and_ring() -> [KindRow; 2] {
    let drip = KindRow {
        emission: [10.0, 0.0, 0.3, 0.3],
        flags: [looks(1, 1) | KIND_FOLLOW, 1, 2, 0],
        ..kind()
    };
    let ring = KindRow {
        emission: [0.0, 1.0, 0.5, 0.5],
        ..kind()
    };
    [drip, ring]
}

/// A particle, and the moment it was seen.
type Seen = (f32, Particle);

/// The drips' and the rings' particles seen from `from` to `to`, every hundredth of a second,
/// each with the moment it was seen.
fn seen(kinds: &[KindRow], e: &EmitterRow, from: f32, to: f32) -> (Vec<Seen>, Vec<Seen>) {
    let p = params();
    let (mut drips, mut rings) = (Vec::new(), Vec::new());
    for step in 0..=((to - from) * 100.0) as u32 {
        let t = from + step as f32 * 0.01;
        for (_, q) in alive(&p, kinds, std::slice::from_ref(e), t) {
            if q.life == 0.5 {
                rings.push((t, q));
            } else {
                drips.push((t, q));
            }
        }
    }
    (drips, rings)
}

#[test]
fn a_continuous_parent_dying_after_its_emitter_stops_has_no_children() {
    let kinds = drip_and_ring();
    let e = EmitterRow {
        span: [f32::NEG_INFINITY, 10.0],
        ..emitter(0, 17, [2.0, 3.0])
    };
    let (drips, rings) = seen(&kinds, &e, 9.0, 11.0);
    // A ring is born the moment its drip dies: its birth is that death, to the bit.
    let deaths: Vec<u32> = drips
        .iter()
        .map(|(_, q)| (q.birth + q.life).to_bits())
        .collect();
    let births: Vec<u32> = rings.iter().map(|(_, q)| q.birth.to_bits()).collect();
    let (mut before, mut after) = (0, 0);
    for (_, q) in &drips {
        let death = q.birth + q.life;
        assert!(q.birth <= 10.0);
        if death <= 10.0 {
            assert!(births.contains(&death.to_bits()), "a ring at {death}");
            before += 1;
        } else {
            assert!(!births.contains(&death.to_bits()), "no ring at {death}");
            after += 1;
        }
    }
    assert!(before > 10 && after > 10, "{before} {after}");
    // Every ring is a drip's that died in time (one seen from the first look on).
    for (_, q) in rings.iter().filter(|(_, q)| q.birth > 9.05) {
        assert!(q.birth <= 10.0 && deaths.contains(&q.birth.to_bits()));
    }
}

#[test]
fn a_ring_born_mid_slide_stays_where_its_drip_died() {
    let kinds = drip_and_ring();
    // A source that slid from (0, 0) to (1, 0) between 10.0 and 11.0.
    let e = EmitterRow {
        field: [0.0, 0.0, 10.0, 11.0],
        ..emitter(0, 18, [1.0, 0.0])
    };
    let slide = |t: f32| 1.0 - (1.0 - (t - 10.0).clamp(0.0, 1.0)).powi(3);
    let (drips, rings) = seen(&kinds, &e, 10.0, 12.0);
    // A drip follows its source: it is where the source is now.
    for (t, q) in &drips {
        assert!(
            (q.place[0] - slide(*t)).abs() < 1e-3,
            "drip at {t}: {:?}",
            q.place
        );
    }
    // A ring is where its drip died, also once the source has moved on.
    let mut moved_on = 0;
    for (t, q) in &rings {
        let x = slide(q.birth);
        assert!(
            (q.place[0] - x).abs() < 1e-3,
            "ring of {} at {t}: {:?}",
            q.birth,
            q.place
        );
        if (x - slide(*t)).abs() > 0.01 {
            moved_on += 1;
        }
    }
    assert!(moved_on > 20, "{moved_on}");
}

#[test]
fn a_chain_is_walked_level_by_level_and_cut_at_its_depth() {
    let kinds = firework(0);
    let e = burst_at(0, 8, [0.0; 2], 0.0);
    let all = draws(&kinds, &[e], 3);
    let levels: Vec<_> = all
        .iter()
        .map(|d| (d.level, d.counts, d.instances))
        .collect();
    assert_eq!(levels, [(0, 1, 1), (1, 4, 4), (2, 8, 8), (3, 8, 8)]);
    assert_eq!(draws(&kinds, &[e], 1).len(), 2);
    // The level-2 draw's instances are the eight paths, the last level's count fastest.
    let paths: Vec<u32> = (0..8)
        .map(|i| instance(&kinds, &[e], &all[2], i, 0.0).unwrap().1.path)
        .collect();
    assert_eq!(paths, [0, 4, 1, 5, 2, 6, 3, 7]);
    // Every level-3 wisp is born at the death of the ember of its path, which is born at
    // its spark's death: each ancestor as it computes itself.
    let p = params();
    for time in [1.4, 1.7, 2.0, 2.4] {
        for i in 0..8 {
            let (_, wisp) = instance(&kinds, &[e], &all[3], i, time).unwrap();
            let Some(q) = evaluate(&p, &kinds, &e, wisp, time) else {
                continue;
            };
            let ember = Instance {
                level: 2,
                path: wisp.path & 0xf,
                ..wisp
            };
            let was = evaluate(&p, &kinds, &e, ember, q.birth - 1e-4).expect("its ember");
            assert!((was.birth + was.life - q.birth).abs() < 1e-5);
            let born = evaluate(&p, &kinds, &e, wisp, q.birth + 1e-4)
                .unwrap()
                .place;
            // (The wisp wanders a tenth of a cell to either side from its first moment.)
            assert!((born[0] - was.place[0]).abs() < 0.11 && (born[1] - was.place[1]).abs() < 0.01);
        }
    }
    // A setting that cuts the chain draws nothing below its depth.
    let shallow = ParticleParams {
        chain_depth: 1,
        ..p
    };
    let deep = Instance {
        slot: 0,
        level: 2,
        path: 0,
        cell: 0,
    };
    assert!(evaluate(&p, &kinds, &e, deep, 1.3).is_some());
    assert_eq!(evaluate(&shallow, &kinds, &e, deep, 1.3), None);
}

#[test]
fn a_run_of_emitters_is_one_draw() {
    let kinds = [kind(), burst(5, kind())];
    let over = |e: EmitterRow| EmitterRow {
        flags: e.flags | EMITTER_OVER,
        ..e
    };
    let field = EmitterRow {
        flags: emitter_flags(EMITTER_FIELD, 1, 1.0),
        field: [6.0, 4.0, 0.0, f32::MAX],
        ..emitter(0, 3, [0.0; 2])
    };
    let rows = [
        emitter(0, 1, [0.0; 2]),
        emitter(0, 2, [1.0, 0.0]),
        burst_at(1, 3, [0.0; 2], 0.0),
        field,
        over(emitter(0, 4, [0.0; 2])),
        // A row past the table draws nothing.
        emitter(9, 5, [0.0; 2]),
    ];
    let all = draws(&kinds, &rows, 3);
    let runs: Vec<_> = (all.iter())
        .map(|d| (d.first, d.emitters, d.slots, d.instances, d.over))
        .collect();
    // Eight a second for at most a second: nine slots.
    assert_eq!(
        runs,
        [
            (0, 2, 9, 18, false),
            (2, 1, 5, 5, false),
            (3, 1, 9, 6 * 4 * 9, false),
            (4, 1, 9, 9, true),
        ]
    );
    // A field's cells have their own keys, and its instances run cell by cell.
    let (row, cell) = instance(&kinds, &rows, &all[2], 9 * 7 + 2, 1.0).unwrap();
    assert_eq!((row, cell.cell), (3, 7));
    assert_ne!(cell_key(field.key, [1, 1]), cell_key(field.key, [1, 2]));
    assert_ne!(cell_key(field.key, [1, 1]), cell_key(field.key, [2, 1]));
}

// The title's tiles: fields of one kind and layer are one draw, as long as none has more cells
// than the run's first, and that draw makes the particles the fields would one draw each, in
// the same order (so the picture is the same; at one level: a chained kind's levels are drawn
// one after the other over the whole run).
#[test]
fn a_run_of_fields_is_one_draw_of_the_same_particles() {
    let kinds = [kind()];
    let field = |key, at: [f32; 2], size: [f32; 2]| EmitterRow {
        flags: emitter_flags(EMITTER_FIELD | EMITTER_OVER, 1, 1.0),
        field: [size[0], size[1], 0.0, f32::MAX],
        ..emitter(0, key, at)
    };
    let rows = [
        field(1, [0.0, 0.0], [4.0, 2.0]),
        field(2, [4.0, 0.0], [1.0, 2.0]),
        field(3, [0.0, 2.0], [4.0, 1.0]),
        field(4, [4.0, 2.0], [4.0, 2.0]),
        // More cells than the run's first: a run of its own.
        field(5, [8.0, 0.0], [5.0, 2.0]),
    ];
    let all = draws(&kinds, &rows, 0);
    let runs: Vec<_> = (all.iter())
        .map(|d| (d.first, d.emitters, d.cells, d.slots, d.instances))
        .collect();
    assert_eq!(runs, [(0, 4, 8, 9, 4 * 8 * 9), (4, 1, 10, 9, 10 * 9)]);
    // The second field's instances start a whole tile in, and its cells past its own two are
    // empty.
    let (row, at) = instance(&kinds, &rows, &all[0], 8 * 9 + 9 + 4, 1.0).unwrap();
    assert_eq!((row, at.cell), (1, 1));
    assert_eq!(instance(&kinds, &rows, &all[0], 8 * 9 + 2 * 9, 1.0), None);
    let params = ParticleParams::default();
    for time in [0.5, 3.25, 61.0] {
        let one_draw_each: Vec<_> = (0..rows.len())
            .flat_map(|i| {
                let alone = alive(&params, &kinds, &rows[i..=i], time);
                alone.into_iter().map(move |(_, p)| (i, p))
            })
            .collect();
        assert!(!one_draw_each.is_empty());
        assert_eq!(alive(&params, &kinds, &rows, time), one_draw_each);
    }
}

#[test]
fn a_kind_that_does_not_follow_leaves_its_particles_where_they_were_born() {
    let fast = KindRow {
        emission: [40.0, 0.0, 1.0, 1.0],
        ..kind()
    };
    let stays = KindRow {
        flags: [looks(1, 1), 1, 0, 0],
        ..fast
    };
    let p = params();
    // A source that slid from (0, 0) to (1, 0) between 10.0 and 10.1.
    let e = EmitterRow {
        field: [0.0, 0.0, 10.0, 10.1],
        ..emitter(0, 6, [1.0, 0.0])
    };
    let (mut before, mut during, mut after) = (0, 0, 0);
    for (_, q) in alive(&p, &[stays], &[e], 10.5) {
        let x = q.place[0];
        assert_eq!(q.place[1], 0.0);
        if q.birth <= 10.0 {
            assert_eq!(x, 0.0);
            before += 1;
        } else if q.birth >= 10.1 {
            assert_eq!(x, 1.0);
            after += 1;
        } else {
            // On the way, by the slide's curve: fast first.
            let s = (q.birth - 10.0) / 0.1;
            assert!((x - (1.0 - (1.0 - s).powi(3))).abs() < 1e-3, "{x} at {s}");
            during += 1;
        }
    }
    assert!(
        before > 5 && during > 1 && after > 5,
        "{before} {during} {after}"
    );
    // One that follows is where its source is, every particle of it.
    let now = alive(&p, &[fast], &[e], 10.05);
    assert!(now.len() > 20);
    assert!(now.iter().all(|(_, q)| (q.place[0] - 0.875).abs() < 1e-3));
    assert!(
        alive(&p, &[fast], &[e], 10.5)
            .iter()
            .all(|(_, q)| q.place[0] == 1.0)
    );
}

/// A fast trail flying from the origin to (4, 2) from 5 s to 5.5 s.
fn trail() -> (KindRow, ParticleParams, EmitterRow) {
    let fast = KindRow {
        emission: [40.0, 0.0, 1.0, 1.0],
        ..kind()
    };
    let e = EmitterRow {
        to: [4.0, 2.0],
        span: [5.0, 5.5],
        flags: emitter_flags(EMITTER_TRAIL, 0, 1.0),
        ..emitter(0, 6, [0.0; 2])
    };
    (fast, params(), e)
}

#[test]
fn a_trail_emits_nothing_before_its_flight() {
    let (fast, p, e) = trail();
    assert!(alive(&p, &[fast], &[e], 4.9).is_empty());
}

#[test]
fn a_trail_leaves_its_particles_along_its_flight() {
    let (fast, p, e) = trail();
    let behind = alive(&p, &[fast], &[e], 5.6);
    assert!(!behind.is_empty());
    for (_, q) in &behind {
        assert!((5.0..=5.5).contains(&q.birth));
        let along = (q.birth - 5.0) / 0.5;
        assert!(close(q.place, [4.0 * along, 2.0 * along]), "{:?}", q.place);
    }
}

/// Nothing is born after the flight, and what was born lives out its life.
#[test]
fn a_trail_emits_nothing_after_its_flight() {
    let (fast, p, e) = trail();
    assert!(alive(&p, &[fast], &[e], 6.6).is_empty());
}

/// An eased flight: ahead of the even one mid-way.
#[test]
fn an_eased_trail_is_ahead_of_an_even_one() {
    let (fast, p, e) = trail();
    let eased = EmitterRow {
        tint: [1.0, 1.0, 1.0, 0.25],
        ..e
    };
    let behind = alive(&p, &[fast], &[e], 5.6);
    let ahead = alive(&p, &[fast], &[eased], 5.6);
    assert_eq!(ahead.len(), behind.len());
    for ((_, even), (_, ahead)) in behind.iter().zip(&ahead) {
        assert!(ahead.place[0] >= even.place[0]);
    }
}

#[test]
fn leaning_follows_the_kind_or_the_particle() {
    let p = params();
    let e = burst_at(0, 2, [0.0; 2], 0.0);
    let rain = KindRow {
        emission: [0.0, 1.0, 1.0, 1.0],
        velocity: [-4.0, 16.0, 0.3, 1.5],
        flags: [looks(1, 1) | KIND_SHEAR, 1, 0, 0],
        ..kind()
    };
    // Sheared along the kind's velocity as written, in pixels: cells are half as wide as tall.
    let drop = evaluate(&p, &[rain], &e, at(0), 0.5).unwrap();
    assert!((drop.slant - (-4.0 * 10.0) / (16.0 * 20.0)).abs() < 1e-6);
    assert_eq!(drop.turn, [1.0, 0.0]);
    // Turned along its own motion: thrown right, then falling.
    let spark = KindRow {
        emission: [0.0, 1.0, 2.0, 2.0],
        velocity: [2.0, 0.0, 0.0, 0.0],
        forces: [1.0, 0.0, 0.35, 1.0],
        flags: [looks(1, 1) | KIND_TURN, 1, 0, 0],
        ..kind()
    };
    let thrown = evaluate(&p, &[spark], &e, at(0), 0.0).unwrap();
    assert!(close(thrown.turn, [1.0, 0.0]));
    // After a second it falls a cell height for each two widths: 20 px down for 20 across.
    let falling = evaluate(&p, &[spark], &e, at(0), 1.0).unwrap();
    assert!(
        close(falling.turn, [0.5f32.sqrt(), 0.5f32.sqrt()]),
        "{:?}",
        falling.turn
    );
    // One standing still is upright.
    let still = KindRow {
        velocity: [0.0; 4],
        forces: [0.0, 0.0, 0.35, 1.0],
        ..spark
    };
    assert_eq!(
        evaluate(&p, &[still], &e, at(0), 1.0).unwrap().turn,
        [1.0, 0.0]
    );
}

#[test]
fn a_steady_beat_has_each_emitter_on_its_own_phase() {
    let steady = KindRow {
        emission: [2.0, 0.0, 0.2, 0.2],
        forces: [0.0, 0.0, 0.35, 0.0],
        ..kind()
    };
    let p = params();
    let births = |key: u64| -> Vec<f32> {
        let e = emitter(0, key, [0.0; 2]);
        (0..40)
            .flat_map(|step| alive(&p, &[steady], &[e], step as f32 * 0.1))
            .map(|(_, q)| q.birth)
            .collect()
    };
    let (a, b) = (births(1), births(2));
    // Every birth of one emitter is a whole number of beats from its first.
    assert!(
        a.iter()
            .all(|t| ((t - a[0]) * 2.0 - ((t - a[0]) * 2.0).round()).abs() < 1e-3)
    );
    assert!(
        ((a[0] - b[0]) * 2.0).fract().abs() > 1e-3,
        "their own phases"
    );
}

/// The index in `draw` of the instance `at` of the emitter in row `row` at `time`: the
/// inverse of `instance` (emitters that are not fields).
fn index_of(
    kinds: &[KindRow],
    emitters: &[EmitterRow],
    draw: &ParticleDraw,
    (row, at): (usize, Instance),
    time: f32,
) -> u32 {
    let e = &emitters[row];
    let root = &kinds[e.kind as usize];
    let back = if root.emission[1] > 0.0 {
        at.slot
    } else {
        newest_slot(root, e.key, time) - at.slot
    };
    let (mut kind, mut digits) = (root, 0);
    for level in 1..=at.level {
        kind = &kinds[kind.flags[2] as usize - 1];
        digits = digits * kind.emission[1] as u32 + ((at.path >> (2 * (level - 1))) & 3);
    }
    (row as u32 - draw.first) * draw.slots * draw.counts + back as u32 * draw.counts + digits
}

#[test]
fn a_depth_three_chain_is_born_down_its_path_to_the_root() {
    // The firework of the design's section 6 (counts 1, 4, 2, 1), as bursts and as a stream
    // of two shells a second, three emitters each.
    let fire = firework(0);
    let stream = [
        KindRow {
            emission: [2.0, 0.0, 0.6, 0.6],
            ..fire[0]
        },
        fire[1],
        fire[2],
        fire[3],
    ];
    let keys = [3, 40, 977];
    let bursts: Vec<EmitterRow> = (keys.iter().enumerate())
        .map(|(i, k)| burst_at(0, *k, [i as f32 * 7.0, 4.0], 0.0))
        .collect();
    let streams: Vec<EmitterRow> = (keys.iter().enumerate())
        .map(|(i, k)| emitter(0, *k, [i as f32 * 7.0, 4.0]))
        .collect();
    let p = params();
    let mut found = [0u32; 4];
    for (kinds, rows, times) in [
        (fire, bursts, vec![0.3, 0.7, 0.9, 1.2, 1.5, 1.8, 2.1, 2.6]),
        (stream, streams, vec![10.0, 10.37, 11.2, 12.9, 13.05]),
    ] {
        let all = draws(&kinds, &rows, 3);
        let shape: Vec<_> = all.iter().map(|d| (d.level, d.counts)).collect();
        assert_eq!(shape, [(0, 1), (1, 4), (2, 8), (3, 8)]);
        for time in times {
            for draw in &all {
                let mut paths = std::collections::BTreeSet::new();
                let mut live = vec![0u32; rows.len()];
                for index in 0..draw.instances {
                    let named = instance(&kinds, &rows, draw, index, time).unwrap();
                    // The index decodes to the emitter, the root slot, and the path, and back.
                    assert_eq!(index_of(&kinds, &rows, draw, named, time), index);
                    assert!(paths.insert((named.0, named.1.slot, named.1.path)));
                    let (row, at) = named;
                    let Some(q) = evaluate(&p, &kinds, &rows[row], at, time) else {
                        continue;
                    };
                    live[row] += 1;
                    found[at.level as usize] += 1;
                    born_of_its_parents(&p, &kinds, &rows[row], at, q);
                }
                // No more alive at a level than its root slots times its counts, and the draw
                // holds every one: none of any other root slot or path is alive.
                for (row, e) in rows.iter().enumerate() {
                    assert!(live[row] <= draw.slots * draw.counts);
                    let newest = if kinds[0].emission[1] > 0.0 {
                        0
                    } else {
                        newest_slot(&kinds[0], e.key, time)
                    };
                    let level = draw.level;
                    let every = (newest - 12..newest + 12)
                        .flat_map(|slot| (0..1u32 << (2 * level)).map(move |path| (slot, path)))
                        .filter(|(slot, path)| {
                            let at = Instance {
                                slot: *slot,
                                level,
                                path: *path,
                                cell: 0,
                            };
                            evaluate(&p, &kinds, e, at, time).is_some()
                        })
                        .count();
                    assert_eq!(every as u32, live[row], "level {level} at {time}");
                }
            }
        }
    }
    assert!(
        found.iter().all(|n| *n > 10),
        "every level is seen: {found:?}"
    );
}

/// Checks that the particle `q`, the instance `at`, was born where and when its parent died,
/// and its parent where and when its own did, up to the root, each as `evaluate` computes it
/// on its own: in time exactly (a staggered burst: within its `stagger` after), in place but
/// for the child's own start (the spark's ring, the wisp's wander).
fn born_of_its_parents(
    p: &ParticleParams,
    kinds: &[KindRow],
    e: &EmitterRow,
    mut at: Instance,
    mut q: Particle,
) {
    let mut chain = vec![&kinds[e.kind as usize]];
    for _ in 0..at.level {
        chain.push(&kinds[chain[chain.len() - 1].flags[2] as usize - 1]);
    }
    while at.level > 0 {
        let stagger = chain[at.level as usize].look[3];
        let parent = Instance {
            level: at.level - 1,
            path: at.path & ((1 << (2 * (at.level - 1))) - 1),
            ..at
        };
        // Alive just before the child's earliest birth, which is its death.
        let up = evaluate(p, kinds, e, parent, q.birth - stagger - 1e-3).expect("its parent");
        let death = up.birth + up.life;
        if stagger == 0.0 {
            assert_eq!(q.birth, death, "{at:?}");
        } else {
            assert!(death <= q.birth && q.birth <= death + stagger, "{at:?}");
        }
        let last = evaluate(p, kinds, e, parent, death - 1e-4).unwrap().place;
        let first = evaluate(p, kinds, e, at, q.birth).unwrap().place;
        let d = [first[0] - last[0], first[1] - last[1]];
        match at.level {
            1 => assert!((arm(d)[0].hypot(arm(d)[1]) - 0.1).abs() < 2e-3, "{d:?}"),
            2 => assert!(d[0].abs() < 2e-3 && d[1].abs() < 2e-3, "{d:?}"),
            _ => assert!(d[0].abs() < 0.1 + 2e-3 && d[1].abs() < 2e-3, "{d:?}"),
        }
        (at, q) = (parent, up);
    }
    // The root was born in its emitter's span.
    assert!(e.span[0] <= q.birth && q.birth <= e.span[1]);
}
