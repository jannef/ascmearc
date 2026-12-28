//! The performances that are not to be made again ([`Kept`]): a passage is performed whole before it
//! sounds, which takes longer than a start may, and a piece that was left goes on where it was.

use alloc::collections::BTreeMap;
use alloc::sync::Arc;

use crate::sing::{Line, Performance};

/// The most bytes of them: some four hours of one player.
const KEPT: usize = 16 << 20;

/// What was performed by the artists of one [`Cast`](crate::Cast), in every piece; of the oldest, those
/// not asked for the longest, it lets go for new ones. Its clones are one and the same, but without the
/// `std` feature, which has no lock: there each is its own.
#[derive(Clone, Debug, Default)]
pub(crate) struct Kept(
    #[cfg(feature = "std")] Arc<std::sync::Mutex<Store>>,
    #[cfg(not(feature = "std"))] Store,
);

#[derive(Clone, Debug, Default)]
struct Store {
    /// Each with when it was asked for last.
    all: BTreeMap<u64, (u64, Arc<Performance>)>,
    bytes: usize,
    asked: u64,
}

impl Kept {
    fn with<T>(&mut self, what: impl FnOnce(&mut Store) -> T) -> T {
        #[cfg(feature = "std")]
        return what(&mut self.0.lock().unwrap_or_else(|held| held.into_inner()));
        #[cfg(not(feature = "std"))]
        what(&mut self.0)
    }

    /// The performance of a [`key`].
    pub(crate) fn find(&mut self, key: u64) -> Option<Arc<Performance>> {
        self.with(|store| {
            store.asked += 1;
            let (asked, performance) = store.all.get_mut(&key)?;
            *asked = store.asked;
            Some(Arc::clone(performance))
        })
    }

    pub(crate) fn keep(&mut self, key: u64, performance: Performance) {
        self.with(|store| {
            store.asked += 1;
            store.bytes += size(&performance);
            let new = (store.asked, Arc::new(performance));
            let mut gone = store.all.insert(key, new);
            loop {
                store.bytes -= gone.map_or(0, |(_, performance)| size(&performance));
                if store.bytes <= KEPT {
                    return;
                }
                let oldest = store.all.iter().min_by_key(|(_, (asked, _))| *asked);
                let oldest = oldest.map(|(key, _)| *key);
                gone = oldest.and_then(|key| store.all.remove(&key));
            }
        });
    }
}

fn size(performance: &Performance) -> usize {
    size_of_val(performance.moments.as_slice())
}

/// All that the performance of `line` depends on, but for which of the artists of a name it is, and
/// how many draws. In `line` is what a cue changes, and the breath's own chance.
pub(crate) fn key(line: &Line, (name, which): (&str, usize), draws: usize) -> u64 {
    let Line {
        notes,
        manner,
        vibrato,
        loud,
        course,
        // Told in `manner`.
        dynamics: _,
        // Of the voice alone.
        back: _,
        vowels: _,
        tones: _,
        consonants: _,
        end: _,
        seed,
    } = line;
    let counts = [
        notes.len(),
        manner.len(),
        vibrato.len(),
        course.len(),
        draws,
        which,
    ];
    let notes = notes.iter().flat_map(|n| [n.on, n.off, n.key]);
    let numbers = notes
        .chain(manner.iter().copied())
        .chain(vibrato.iter().copied())
        .chain(course.iter().flatten().copied());
    // FNV-1a.
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut hear = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    hear(&seed.to_le_bytes());
    counts
        .iter()
        .for_each(|count| hear(&(*count as u64).to_le_bytes()));
    numbers
        .chain([*loud])
        .for_each(|x| hear(&x.to_bits().to_le_bytes()));
    hear(name.as_bytes());
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    use ascmearc_neural::{Moment, Note};

    /// There is room for so many bytes, and who was not asked for the longest goes; one that comes twice,
    /// as in a loop shorter than the time ahead, counts once.
    #[test]
    fn the_oldest_goes() {
        let mut kept = Kept::default();
        let moment = Moment {
            key: 60.0,
            level: 0.0,
            bright: 0.0,
        };
        let moments = vec![moment; KEPT / size_of_val(&moment) / 3];
        let one = Performance {
            first: 0.0,
            moments,
        };
        for key in [0, 1, 1, 2] {
            kept.keep(key, one.clone());
        }
        assert!(kept.clone().find(0).is_some());
        kept.keep(3, one);
        let left: Vec<u64> = (0..4).filter(|key| kept.find(*key).is_some()).collect();
        assert_eq!(left, [0, 2, 3]);
    }

    /// Whatever changes a performance changes its key, and what only the voice is told does not.
    #[test]
    fn a_key_is_of_all_that_counts() {
        let note = |on| Note {
            on,
            off: 1.0,
            key: 60.0,
        };
        let line = Line {
            notes: vec![note(0.0)],
            manner: vec![0.5],
            vibrato: vec![1.0],
            tones: Vec::new(),
            loud: 0.0,
            course: vec![[0.0, 0.0]],
            dynamics: Vec::new(),
            back: Vec::new(),
            vowels: Vec::new(),
            consonants: Vec::new(),
            end: 1.0,
            seed: 1,
        };
        let one = |change: fn(&mut Line)| {
            let mut line = line.clone();
            change(&mut line);
            key(&line, ("a", 0), 4)
        };
        let same = one(|_| {});
        assert_eq!(same, one(|line| line.vowels.push([1.0; 5])));
        let mut keys = vec![
            same,
            one(|line| line.notes[0].on = 0.1),
            one(|line| line.notes[0].off = 0.9),
            one(|line| line.notes[0].key = 61.0),
            one(|line| line.notes.push(line.notes[0])),
            one(|line| line.manner[0] = 0.6),
            one(|line| line.vibrato[0] = 0.0),
            one(|line| line.vibrato.clear()),
            one(|line| line.loud = 1.0),
            one(|line| line.course[0][1] = 1.0),
            one(|line| line.course.push([1.0, 0.0])),
            one(|line| line.seed = 2),
            key(&line, ("b", 0), 4),
            key(&line, ("a", 1), 4),
            key(&line, ("a", 0), 5),
        ];
        let many = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), many);
    }
}
