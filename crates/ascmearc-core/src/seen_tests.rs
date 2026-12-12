//! The cells seen as run lengths (`seen.rs`): the runs give back the bits, a grid written and
//! read back is the grid, and runs that do not fit their grid are a damaged save.

use super::*;
use proptest::prelude::*;

fn bits(words: &[u64], n: usize) -> Vec<bool> {
    (0..n).map(|i| words[i / 64] >> (i % 64) & 1 == 1).collect()
}

proptest! {
    #[test]
    fn run_lengths_give_back_the_bits(on in prop::collection::vec(any::<bool>(), 0..300)) {
        let mut words = vec![0u64; on.len().div_ceil(64)];
        for (i, _) in on.iter().enumerate().filter(|(_, b)| **b) {
            words[i / 64] |= 1 << (i % 64);
        }
        let back = from_runs(&runs(&words, on.len()), on.len()).expect("they fit");
        prop_assert_eq!(bits(&back, on.len()), on);
    }
}

fn read_back(seen: &Seen) -> Seen {
    let text = serde_json::to_string(seen).expect("writes");
    serde_json::from_str(&text).expect("reads")
}

#[test]
fn a_dense_grid_read_back_from_its_runs_is_the_grid() {
    let mut seen = Seen::dense(13, 7);
    for p in [
        Pos::new(0, 0),
        Pos::new(12, 0),
        Pos::new(5, 3),
        Pos::new(12, 6),
    ] {
        assert!(seen.set(p, true));
    }
    assert_eq!(read_back(&seen), seen);
}

#[test]
fn a_chunked_grid_read_back_from_its_runs_is_the_grid() {
    let mut seen = Seen::chunked(3 * CHUNK, 2 * CHUNK);
    let (a, b) = (Chunk::new(0, 1), Chunk::new(2, 0));
    seen.load(a, vec![0; CHUNK_WORDS]);
    seen.load(b, vec![0; CHUNK_WORDS]);
    let o = b.origin();
    for p in [a.origin(), Pos::new(o.x + CHUNK - 1, o.y + CHUNK - 1)] {
        assert!(seen.set(p, true));
    }
    assert_eq!(read_back(&seen), seen);
}

#[test]
fn runs_longer_than_their_grid_are_refused() {
    let text = r#"{"width": 4, "height": 2, "runs": [3, 6]}"#;
    assert!(serde_json::from_str::<Seen>(text).is_err());
}

/// Cells seen of a grid larger than any level (a damaged or crafted size) are refused as they
/// are read, before room is made for its bits or its chunks' slots (#3283).
#[test]
fn refuses_a_grid_beyond_any_levels() {
    let side = 50_000 * CHUNK;
    let chunked = RawSeen {
        width: side,
        height: side,
        runs: None,
        chunks: Some(Vec::new()),
    };
    let bytes = postcard::to_allocvec(&chunked).expect("bytes");
    assert!(postcard::from_bytes::<Seen>(&bytes).is_err());
    let dense = RawSeen {
        width: 1 << 20,
        height: 1 << 20,
        runs: Some(vec![1 << 31, 1 << 31]),
        chunks: None,
    };
    let bytes = postcard::to_allocvec(&dense).expect("bytes");
    assert!(postcard::from_bytes::<Seen>(&bytes).is_err());
}
