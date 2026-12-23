//! Blood and char on the map grid: a stained cell's colours shift toward
//! the blood's by how much lies there, before the grid shader lights them like the terrain they
//! lie on, so stains darken in the dark, show in darkvision's monochrome, and dim with the cell
//! when it is remembered. A floor's glyph and background give way to the blood (a soaked cell is
//! a dark pool, its dots drowned); a wall is tinted more lightly. Old blood dries darker and
//! browner over hours of game time.
//!
//! A scorched cell's colours shift toward its char ([`ascmearc_simulation::scorch`]: brown soot
//! where a little has burned, near black where it is charred through) in the same way; blood is
//! laid over it. Everything here reads the perception snapshot
//! ([`PerceptionView::blood`](ascmearc_simulation::perception::PerceptionView::blood),
//! [`PerceptionView::scorch`](ascmearc_simulation::perception::PerceptionView::scorch)); the
//! `blood` switch hides both.

use ascmearc_simulation::blood::{CAP, Stain};
use ascmearc_simulation::color::Rgb;
use ascmearc_simulation::time::GameTime;

/// Game seconds until spilled blood has dried (it darkens fastest at first).
const DRY_SECONDS: f32 = 6.0 * 3600.0;

/// How a kind of stain lies on a cell.
pub struct Lay {
    /// How far a soaked floor's glyph and background give way to it (0 to 1).
    floor: (f32, f32),
    /// The same on a wall: on its face it tints it.
    wall: (f32, f32),
    /// The background's stain: this much of the colour on the glyph.
    under: f32,
}

pub const BLOOD: Lay = Lay {
    floor: (0.9, 0.85),
    wall: (0.8, 0.7),
    under: 1.0,
};
/// Char on the ground is darker than the soot on the glyph, so even a little soot darkens the
/// ground rather than lighting it brown.
pub const CHAR: Lay = Lay {
    floor: (0.9, 0.7),
    wall: (0.7, 0.55),
    under: 0.35,
};

/// How strongly `stain` shows, 0 to 1: a little already reads, a soaked cell is all stain.
fn strength(stain: &Stain) -> f32 {
    (f32::from(stain.amount) / f32::from(CAP))
        .clamp(0.0, 1.0)
        .sqrt()
}

/// How dry `stain` is at `now`, 0 (fresh) to 1 (dry).
fn dryness(stain: &Stain, now: GameTime) -> f32 {
    let age = now.since(stain.spilled).as_seconds() as f32;
    (age / DRY_SECONDS).clamp(0.0, 1.0).sqrt()
}

/// The colour of `stain` at `now`: its blood as spilled, drying toward a darker brown.
pub fn color(stain: &Stain, now: GameTime) -> Rgb {
    let c = stain.color;
    let dried = Rgb::new(
        channel(f32::from(c.r) * 0.7 + 6.0),
        channel(f32::from(c.g) * 0.7 + 10.0),
        channel(f32::from(c.b) * 0.6 + 6.0),
    );
    lerp(c, dried, dryness(stain, now))
}

/// A cell's glyph and background colours (`fg`, `bg`) with `stain`, now of `color`, on it as
/// `lay` has it. On a `wall` the tint is lighter; with something `over` the terrain, only the
/// background takes it (the object lies in the blood).
pub fn laid(
    (fg, bg): (Rgb, Rgb),
    stain: &Stain,
    color: Rgb,
    lay: &Lay,
    wall: bool,
    over: bool,
) -> (Rgb, Rgb) {
    let s = strength(stain);
    let (to_fg, to_bg) = if wall { lay.wall } else { lay.floor };
    let fg = if over { fg } else { lerp(fg, color, to_fg * s) };
    (fg, lerp(bg, scale(color, lay.under), to_bg * s))
}

fn channel(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// `c` with each channel times `f`, rounded and held within 0 to 255.
fn scale(c: Rgb, f: f32) -> Rgb {
    Rgb::new(
        channel(f32::from(c.r) * f),
        channel(f32::from(c.g) * f),
        channel(f32::from(c.b) * f),
    )
}

/// `t` of the way from `a` to `b`, each channel rounded and held within 0 to 255.
fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let mix = |x: u8, y: u8| channel(f32::from(x) + (f32::from(y) - f32::from(x)) * t);
    Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascmearc_simulation::blood::RED;

    const FLOOR: (Rgb, Rgb) = (Rgb::new(0x6a, 0x6a, 0x72), Rgb::new(0x0d, 0x0d, 0x10));

    const CHARRED: Rgb = Rgb::new(0x0c, 0x0a, 0x08);

    fn stain(amount: u8) -> Stain {
        Stain::new(amount, RED, GameTime::from_seconds(1000), None)
    }

    fn lum(c: Rgb) -> u32 {
        u32::from(c.r) + u32::from(c.g) + u32::from(c.b)
    }

    fn redness(c: Rgb) -> i32 {
        i32::from(c.r) - (i32::from(c.g) + i32::from(c.b)) / 2
    }

    #[test]
    fn more_blood_reads_redder_and_a_pool_drowns_the_glyph() {
        let blood = |amount| laid(FLOOR, &stain(amount), RED, &BLOOD, false, false);
        let (few, pool) = (blood(9), blood(CAP));
        assert!(redness(few.1) > redness(FLOOR.1) && redness(pool.1) > redness(few.1));
        assert!(redness(few.0) > redness(FLOOR.0) && redness(pool.0) > redness(few.0));
        // A few drops stay subtle: the dots are still mostly the floor's.
        assert!(few.0.g > 0x50, "{:?}", few.0);
        // Soaked, glyph and background are close: one dark pool.
        assert!(
            i32::from(pool.0.r).abs_diff(i32::from(pool.1.r)) < 0x30,
            "{pool:?}"
        );
    }

    #[test]
    fn walls_tint_less_and_objects_keep_their_colour() {
        let blood = |wall, over| laid(FLOOR, &stain(50), RED, &BLOOD, wall, over);
        assert!(redness(blood(true, false).0) < redness(blood(false, false).0));
        assert_eq!(blood(false, true), (FLOOR.0, blood(false, false).1));
        let char = |wall, over| laid(FLOOR, &stain(60), CHARRED, &CHAR, wall, over);
        assert!(lum(char(true, false).0) > lum(char(false, false).0));
        assert_eq!(char(false, true), (FLOOR.0, char(false, false).1));
    }

    #[test]
    fn more_char_darkens_the_floor_s_dots() {
        let char = |amount, color| laid(FLOOR, &stain(amount), color, &CHAR, false, false);
        let soot = char(10, Rgb::new(0x3a, 0x2a, 0x1e));
        let through = char(CAP, CHARRED);
        assert!(lum(soot.0) < lum(FLOOR.0) && lum(through.0) < lum(soot.0));
        // A little soot stays subtle: the dots are still mostly the floor's.
        assert!(soot.0.g > 0x48, "{:?}", soot.0);
        // Browner where a little has burned (red over blue), and the ground no lighter.
        let warmth = |c: Rgb| i32::from(c.r) - i32::from(c.b);
        assert!(warmth(soot.0) > warmth(FLOOR.0));
        assert!(lum(soot.1) <= lum(FLOOR.1) + 3, "{:?}", soot.1);
    }

    #[test]
    fn blood_dries_darker_and_browner() {
        let s = stain(60);
        let fresh = color(&s, GameTime::from_seconds(1000));
        let hour = color(&s, GameTime::from_seconds(1000 + 3600));
        let dry = color(&s, GameTime::from_seconds(1000 + 24 * 3600));
        assert_eq!(fresh, RED);
        assert!(hour.r < fresh.r && dry.r < hour.r);
        assert_eq!(dry, color(&s, GameTime::from_seconds(1000 + 48 * 3600)));
        // Browner: green keeps more of itself than red does.
        let share = |c: Rgb| f32::from(c.g) / f32::from(c.r);
        assert!(share(dry) > share(fresh));
    }
}
