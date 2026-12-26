//! The same program for `wasm.mjs`, which hands it the files and holds the clock.

use std::sync::Arc;

use crate::net::Weights;
use crate::performer::{Breath, Performer, Reader};
use crate::sound::{Desk, Tables};
use crate::voice::{SAMPLES, Song, Voice};

pub struct Choir {
    w: Weights,
    desk: Desk,
    voices: Vec<Voice>,
    hash: u64,
}

#[unsafe(no_mangle)]
pub extern "C" fn room(bytes: usize) -> *mut u8 {
    Box::leak(vec![0u8; bytes].into_boxed_slice()).as_mut_ptr()
}

/// # Safety
/// Both places come from `room`, with as many bytes as said.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn choir(
    w: *const u8,
    w_bytes: usize,
    song: *const u8,
    song_bytes: usize,
    voices: usize,
    copies: usize,
    whole: bool,
) -> *mut Choir {
    let (w, song) = unsafe {
        (
            std::slice::from_raw_parts(w, w_bytes),
            std::slice::from_raw_parts(song, song_bytes),
        )
    };
    let mut w = Weights::read(w);
    if whole {
        w.make_whole();
    }
    let song = Arc::new(Song::read(song, w.inputs));
    let tables = Arc::new(Tables::new(song.size));
    let voices = (0..voices)
        .map(|k| {
            let mut v = Voice::new(&w, song.clone(), tables.clone(), Some(k as u64 + 1));
            (0..copies).for_each(|c| {
                v.copy(
                    tables.clone(),
                    (100 * k + c) as u64,
                    1.0 + 0.004 * (c as f32 - 0.5),
                )
            });
            v
        })
        .collect();
    Box::leak(Box::new(Choir {
        w,
        desk: Desk::default(),
        voices,
        hash: 0xcbf2_9ce4_8422_2325,
    }))
}

/// Sings a block; false once the song is over.
#[unsafe(no_mangle)]
pub extern "C" fn block(c: &mut Choir) -> bool {
    let mut y = [0.0; SAMPLES];
    for v in &mut c.voices {
        v.block(&c.w, &mut c.desk, &mut y, None);
    }
    for v in &y {
        c.hash = (c.hash ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
    }
    !c.voices[0].over(&c.w)
}

#[unsafe(no_mangle)]
pub extern "C" fn hash(c: &Choir) -> u64 {
    c.hash
}

/// The blocks before the first sound.
#[unsafe(no_mangle)]
pub extern "C" fn silent(c: &Choir) -> usize {
    Voice::delay(&c.w) / SAMPLES
}

/// The same breaths as `live perform`, and its hash.
///
/// # Safety
/// Both places come from `room`, with as many bytes as said.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn perform(
    net: *const u8,
    net_bytes: usize,
    breaths: *const u8,
    bytes: usize,
    rounds: u32,
) -> u64 {
    let (net, breaths) = unsafe {
        (
            std::slice::from_raw_parts(net, net_bytes),
            std::slice::from_raw_parts(breaths, bytes),
        )
    };
    let net = Performer::read(net);
    let mut r = Reader(breaths);
    let breaths: Vec<_> = (0..r.count())
        .map(|_| {
            let b = Breath::read(&mut r);
            r.floats(3 * (b.steps() + 3));
            let n = r.count();
            r.floats(n);
            b
        })
        .collect();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for round in 0..u64::from(rounds) {
        for (k, b) in breaths.iter().enumerate() {
            for v in b
                .sing(&net, 1000 * round + k as u64, 0.0)
                .0
                .iter()
                .flatten()
            {
                hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    hash
}
