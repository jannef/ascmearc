//! The numbers of a singer, each with its name and its range: the one list the loader's check, the
//! bank, and the flat list of a patch (`numbers.rs`) all walk, so none can miss one. And the rows of
//! formants a singer's vowels are given.

use crate::check::range::OVER as SECONDS;
use crate::check::{Fault, Problem, Range, in_range};
use crate::singer::{SAYS, most};
use crate::sound::{Formants, Layer, Part, Say, Singer, Sound, VowelRow, Wave};
use alloc::vec::Vec;

/// What each number of a formant is called, and its range.
const FORMANT: [(&str, &str, Range); 3] = [
    ("singer.formants.freq", "freq", Range::new(100.0, 8000.0)),
    ("singer.formants.level", "level", Range::new(-80.0, 12.0)),
    ("singer.formants.width", "width", Range::new(10.0, 1000.0)),
];

impl Sound {
    /// Each of its singers' vowels, their formants from `rows` ([`Singer::give`]).
    pub fn give_vowels(&mut self, rows: &[VowelRow]) {
        for singer in self.layers.iter_mut().filter_map(|x| x.singer.as_mut()) {
            singer.give(rows);
        }
    }
}

/// Which number of a singer [`Singer::numbers`] gives.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Which {
    /// One the singer has once.
    One,
    /// A number of vowel `.0`'s (0 the first) formant `.1`: the `.2`.
    Formant(usize, usize, &'static str),
    /// When vowel `.0` begins, or how long it takes to come: the `.1`.
    Say(usize, &'static str),
}

impl Singer {
    /// Calls `each` with every number of the singer: its field, which of that field's it is, its
    /// value, and its range. What the loader checks, what is written into a bank, and what a search
    /// moves (`numbers.rs`).
    pub(crate) fn numbers(&mut self, each: &mut impl FnMut(&'static str, Which, &mut f64, Range)) {
        let share = Range::new(0.0, 1.0);
        let r = Range::new;
        let hertz = r(0.05, 20.0);
        let Singer {
            life,
            growl,
            tract,
            glottis,
            wander,
            join,
            swing,
            register,
            ..
        } = self;
        for (name, value, range) in [
            ("singer.ring", &mut self.ring, r(-24.0, 24.0)),
            ("singer.top", &mut self.top, r(-80.0, 0.0)),
            ("singer.mouth", &mut self.mouth, r(0.0, 0.2)),
            ("singer.tuning", &mut self.tuning, r(0.0, 50.0)),
            ("singer.late", &mut self.late, r(0.0, 0.5)),
            ("singer.swell", &mut self.swell, SECONDS),
            ("singer.waver", &mut self.waver, r(0.0, 50.0)),
            ("singer.size", &mut self.size, r(0.7, 1.4)),
            ("singer.width", &mut self.width, r(0.5, 4.0)),
            ("singer.partial", &mut self.partial, r(1.0, 2.0)),
            ("singer.tract.over", &mut tract.over, r(0.5, 1.5)),
            ("singer.tract.apart", &mut tract.apart, r(1.05, 3.0)),
            ("singer.tract.upper", &mut tract.upper, r(1.05, 2.5)),
            ("singer.tract.spread", &mut tract.spread, r(0.05, 2.0)),
            ("singer.glottis.round", &mut glottis.round, r(-1.0, 2.0)),
            ("singer.glottis.tilt", &mut glottis.tilt, r(0.0, 36.0)),
            ("singer.glottis.lift", &mut glottis.lift, r(0.0, 200.0)),
            ("singer.glottis.widen", &mut glottis.widen, r(0.0, 600.0)),
            ("singer.glottis.tone", &mut glottis.tone, share),
            ("singer.glottis.shut", &mut glottis.shut, share),
            ("singer.join.over", &mut join.over, r(0.0, 0.5)),
            ("singer.join.vary", &mut join.vary, r(0.0, 0.9)),
            ("singer.join.miss", &mut join.miss, r(0.0, 100.0)),
            ("singer.join.settle", &mut join.settle, r(0.01, 0.5)),
            ("singer.join.dip", &mut join.dip, r(0.0, 12.0)),
            ("singer.swing.level", &mut swing.level, r(0.0, 12.0)),
            ("singer.swing.tilt", &mut swing.tilt, r(0.0, 12.0)),
            ("singer.swing.phase", &mut swing.phase, r(-0.5, 0.5)),
            ("singer.register.at", &mut register.at, r(50.0, 2000.0)),
            ("singer.register.open", &mut register.open, r(-0.4, 0.4)),
            ("singer.register.tilt", &mut register.tilt, r(-18.0, 18.0)),
            ("singer.register.ring", &mut register.ring, r(-18.0, 18.0)),
            ("singer.register.turn", &mut register.turn, r(50.0, 2000.0)),
            ("singer.register.over", &mut register.over, r(0.05, 2.0)),
            (
                "singer.register.turn_open",
                &mut register.turn_open,
                r(-0.4, 0.4),
            ),
            (
                "singer.register.turn_tilt",
                &mut register.turn_tilt,
                r(-24.0, 24.0),
            ),
            (
                "singer.register.turn_ring",
                &mut register.turn_ring,
                r(-24.0, 24.0),
            ),
            ("singer.wander.first", &mut wander.first, hertz),
            ("singer.wander.second", &mut wander.second, hertz),
            ("singer.wander.third", &mut wander.third, hertz),
            ("singer.wander.turns", &mut wander.turns, share),
            ("singer.wander.turns_rate", &mut wander.turns_rate, hertz),
            ("singer.wander.depth", &mut wander.depth, share),
            ("singer.wander.depth_rate", &mut wander.depth_rate, hertz),
            ("singer.life.rate", &mut life.rate, r(0.1, 5.0)),
            ("singer.life.step", &mut life.step, r(1.5, 3.0)),
            ("singer.life.fall", &mut life.fall, share),
            ("singer.life.own", &mut life.own, share),
            ("singer.life.level", &mut life.level, r(0.0, 6.0)),
            ("singer.life.tilt", &mut life.tilt, r(0.0, 12.0)),
            ("singer.life.open", &mut life.open, r(0.0, 0.2)),
            ("singer.life.press", &mut life.press, r(0.0, 18.0)),
            ("singer.life.pitch", &mut life.pitch, r(0.0, 50.0)),
            ("singer.life.vibrato", &mut life.vibrato, share),
            ("singer.life.mouth", &mut life.mouth, r(0.0, 0.1)),
            ("singer.life.heart", &mut life.heart, r(0.0, 20.0)),
            ("singer.life.beat", &mut life.beat, r(0.5, 3.0)),
            ("singer.life.pulse", &mut life.pulse, r(0.05, 1.0)),
            ("singer.life.skip", &mut life.skip, r(0.0, 0.5)),
            ("singer.life.slide", &mut life.slide, r(0.0, 4.0)),
            ("singer.life.jitter", &mut life.jitter, r(0.0, 0.1)),
            ("singer.life.shimmer", &mut life.shimmer, r(0.0, 0.5)),
            ("singer.life.puff", &mut life.puff, share),
            ("singer.growl.depth", &mut growl.depth, share),
            ("singer.growl.third", &mut growl.third, share),
            ("singer.growl.uneven", &mut growl.uneven, r(0.0, 0.3)),
            ("singer.growl.sway", &mut growl.sway, share),
            ("singer.growl.torn", &mut growl.torn, share),
            ("singer.growl.jitter", &mut growl.jitter, r(0.0, 0.3)),
            ("singer.growl.rough", &mut growl.rough, r(0.0, 8.0)),
            ("singer.growl.settle", &mut growl.settle, r(0.01, 2.0)),
        ] {
            each(name, Which::One, value, range);
        }
        let mut vowel = |k, formants: &mut Option<Formants>| {
            for (n, formant) in formants.iter_mut().flatten().enumerate() {
                for ((field, name, range), value) in FORMANT.into_iter().zip(formant) {
                    each(field, Which::Formant(k, n, name), value, range);
                }
            }
        };
        vowel(0, &mut self.formants);
        for (k, say) in self.vowels.iter_mut().enumerate() {
            vowel(k + 1, &mut say.formants);
        }
        for (k, say) in self.vowels.iter_mut().enumerate() {
            let at = Which::Say(k + 1, "at");
            each("singer.vowels.at", at, &mut say.at, r(0.0, 60.0));
            let over = Which::Say(k + 1, "over");
            each("singer.vowels.over", over, &mut say.over, SECONDS);
        }
    }

    /// Each vowel's formants, from the first of `rows` that is the singer's part on it; a vowel
    /// that has its own keeps them, and one no row has is left without (which the check refuses).
    pub fn give(&mut self, rows: &[VowelRow]) {
        let part = self.part;
        let find = |vowel| {
            (rows.iter())
                .find(|row| row.part == part && row.vowel == vowel)
                .map(|row| row.formants)
        };
        self.formants = self.formants.or_else(|| find(self.vowel));
        for say in &mut self.vowels {
            say.formants = say.formants.or_else(|| find(say.vowel));
        }
    }

    /// The singer's vowels: those the patch sings, as it sings them, then the others of `rows`.
    pub fn sings(&self, rows: &[VowelRow]) -> Vec<VowelRow> {
        let part = self.part;
        let own = core::iter::once((self.vowel, self.formants))
            .chain(self.vowels.iter().map(|say| (say.vowel, say.formants)))
            .filter_map(|(vowel, formants)| {
                Some(VowelRow {
                    part,
                    vowel,
                    formants: formants?,
                })
            });
        own.chain(rows.iter().filter(|row| row.part == part).copied())
            .collect()
    }

    /// How much shorter the singer's throat is than `than`'s, both by `rows`: the geometric mean of
    /// their vowels' formants' ratios, times the singer's size. Of the third formant and up, since
    /// the first two are the vowel's more than the throat's (Lammert and Narayanan, PLoS ONE 10(7),
    /// 2015). 1 where they have no vowel in common to tell by.
    pub fn shorter(&self, than: Part, rows: &[VowelRow]) -> f64 {
        let own = self.sings(rows);
        let (mut sum, mut count) = (0.0, 0.0);
        for theirs in rows.iter().filter(|row| row.part == than) {
            if let Some(own) = own.iter().find(|row| row.vowel == theirs.vowel) {
                for (own, theirs) in own.formants.iter().zip(&theirs.formants).skip(2) {
                    sum += libm::log2(own[0] / theirs[0]);
                    count += 1.0;
                }
            }
        }
        self.size * libm::exp2(sum / f64::max(count, 1.0))
    }
}

/// The `singer` of one layer (`check.rs`).
pub(crate) fn check(layer: &Layer) -> Result<(), Fault> {
    let Some(singer) = &layer.singer else {
        return Ok(());
    };
    if layer.wave != Wave::Glottal {
        let needs = "a glottal wave";
        return Err(("singer", Problem::Needs { needs }));
    }
    let says = singer.vowels.iter().map(|say| &say.formants);
    if core::iter::once(&singer.formants)
        .chain(says)
        .any(Option::is_none)
    {
        let needs = "the formants of its part on each of its vowels: a `[[vowel]]` row, or its own";
        return Err(("singer.formants", Problem::Needs { needs }));
    }
    let mut fault = Ok(());
    singer.clone().numbers(&mut |name, _, value, range| {
        if fault.is_ok() {
            fault = in_range(name, *value, range);
        }
    });
    fault?;
    let count = f64::from(singer.life.octaves);
    in_range("singer.life.octaves", count, Range::new(1.0, 6.0))?;
    let every = f64::from(singer.growl.every);
    in_range("singer.growl.every", every, Range::new(2.0, 3.0))?;
    if singer.vowels.len() > SAYS {
        let (count, min, max) = (singer.vowels.len(), 0, SAYS);
        return Err(("singer.vowels", Problem::Count { count, min, max }));
    }
    let mut last = 0.0;
    for Say { at, .. } in &singer.vowels {
        if *at < last {
            return Err(("singer.vowels.at", Problem::NotRising));
        }
        last = *at;
    }
    Ok(())
}

/// Semitones a singer's pitch is off either way: their tuning, their flutter, their slow drift, and
/// the deepest their vibrato wanders.
pub(crate) fn reach(layer: &Layer) -> f64 {
    let depth = layer.vibrato.map_or(0.0, |vibrato| vibrato.depth);
    layer.singer.as_ref().map_or(0.0, |singer| {
        let life = &singer.life;
        let most = most(life);
        let deep = (1.0 + singer.wander.depth) * (1.0 + most * life.vibrato) - 1.0;
        (singer.tuning + singer.waver + most * life.pitch + life.heart + singer.join.miss) / 100.0
            + depth * deep
    })
}
