//! Lanes: a voice's frame is `[f64; N]`, one lane or two (#2451).
//!
//! A layer, a note, and their stages are written once over `N` lanes, and made for `N` = 1 or 2
//! when the voice is made (a patch or a layer is two lanes only when its unison copies are
//! spread, `unison::spread`), so no sample branches on it and each width is its own compiled
//! code. Each lane keeps its own state (a filter's, a formant's, a band's top's, a DC
//! blocker's) with the arithmetic one lane always had; what does not differ between lanes is
//! worked once for all of them (a moving corner's coefficients, the envelope, the breath, every
//! copy's wave). So **one lane is the voice as it was, to the bit** (every golden hash), and two
//! lanes of a layer are the same numbers as the two renderings, one for each ear, that a spread
//! layer used to be.
//!
//! **Panning is in one place**: a copy's pan puts it into the two lanes (`unison.rs`, at the
//! pan law of a sound's layer, `voice::pan_gains`, so a centred copy is 1 in each lane), and
//! the player places a note's lanes on its two channels by [`place`]: one lane by its
//! channel's pan, two by the mixer's law for a stereo buffer (docs/design/audio.md §6.2), its
//! channel's pan a balance on the note's own image. Speaker layouts are not a voice's concern:
//! the mixer maps the two channels to the device (§6.7).

use std::f64::consts::FRAC_1_SQRT_2;

/// What a note's lanes, `lanes` times `gain`, add to the player's left and right, for a
/// channel's pan gains `(left, right)` (constant power, `√½` each in the middle). With `mono`
/// (the Mono setting) every pan is the middle and a note of two lanes is heard by its mid.
///
/// One lane is the pan of a mono buffer: `value × left`, `value × right`. Two lanes are the
/// mixer's stereo buffer at width 1, `L × left` and `R × right`: a balance, the left lane
/// heard more as the channel moves left; with `mono`, its width 0, `(L + R) / 2` times `√½`
/// in each ear.
pub(crate) fn place<const N: usize>(
    lanes: [f64; N],
    gain: f64,
    (left, right): (f64, f64),
    mono: bool,
) -> (f64, f64) {
    if N == 1 {
        let value = lanes[0] * gain;
        let (to_left, to_right) = if mono {
            (FRAC_1_SQRT_2, FRAC_1_SQRT_2)
        } else {
            (left, right)
        };
        (value * to_left, value * to_right)
    } else {
        let (l, r) = (lanes[0] * gain, lanes[N - 1] * gain);
        if mono {
            let mid = (0.5 * l + 0.5 * r) * FRAC_1_SQRT_2;
            (mid, mid)
        } else {
            (l * left, r * right)
        }
    }
}
