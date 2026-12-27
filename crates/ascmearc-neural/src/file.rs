//! A network's file. What is not whole, or not a network of the kind asked for, is an error and
//! never a noise.
//!
//! All of it is little-endian: [`MARK`], [`VERSION`], [`INPUTS`], the [`Kind`], the sizes in the
//! order of their fields, each a `u32`; the weights in the order `new` takes them, each in the 16
//! bits of IEEE 754's binary16; and the 64-bit FNV-1a hash of every byte before it.
//!
//! Sixteen bits are enough: what rounding to them changes in a trained voice's sound lies some 66 dB
//! under it, and a performance moves by a thousandth of a semitone.

use alloc::vec::Vec;
use core::fmt;

use crate::network::{Network, Sizes};
use crate::performer::{Performer, Reach, Shape};
use crate::poser::Poser;

/// What every file begins with.
const MARK: [u8; 4] = *b"NEUR";
/// Goes up with every change of the format.
const VERSION: u32 = 2;
/// The list of inputs that the networks are taught with. Goes up when one of them moves or comes to
/// mean something else; more of them at the end only make a network larger.
const INPUTS: u32 = 1;

/// Which network a file holds.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Network = 1,
    Performer = 2,
    Poser = 3,
    /// A performer whose [`Reach`] is not the first ones': it follows the other sizes, the widest leap, its own
    /// distance, and 1 where its last layer hears that.
    Reaching = 4,
}

/// Why a file is no network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It is no file of this crate's.
    Foreign,
    /// It is of a version this crate does not read.
    Version(u32),
    /// It was taught with another list of inputs than this crate's.
    Inputs(u32),
    /// It is cut short or changed.
    Damaged,
    /// It holds another kind of network than the one asked for.
    Kind,
    /// It has another number of weights than its sizes ask for.
    Count {
        /// So many they ask for, or the most a `usize` holds.
        needed: usize,
        /// So many there are.
        found: usize,
    },
    /// The weight of this number, counted from 0, is not finite.
    Weight(usize),
    /// One of its sizes is 0, or odd, that may not be.
    Sizes,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Foreign => f.write_str("not a network's file"),
            Self::Version(version) => {
                write!(f, "a network's file of version {version}, not {VERSION}")
            }
            Self::Inputs(list) => {
                write!(
                    f,
                    "a network taught with list {list} of inputs, not {INPUTS}"
                )
            }
            Self::Damaged => f.write_str("a network's file that is cut short or changed"),
            Self::Kind => f.write_str("the file of another kind of network"),
            Self::Count { needed, found } => {
                write!(f, "a network of {needed} weights whose file has {found}")
            }
            Self::Weight(at) => write!(f, "a network whose weight {at} is not finite"),
            Self::Sizes => f.write_str("a network of a size that none can have"),
        }
    }
}

impl core::error::Error for Fault {}

impl Sizes {
    /// The file of a network of these sizes, its weights rounded to 16 bits, for [`Network::read`],
    /// which checks what is not checked here: that the weights are as many as they should be, and
    /// finite.
    #[must_use]
    pub fn file(&self, weights: &[f32]) -> Vec<u8> {
        let sizes = [self.inputs, self.nodes, self.layers, self.outputs];
        write(Kind::Network, &sizes, weights)
    }
}

impl Network {
    /// A network from its file.
    ///
    /// # Errors
    ///
    /// When the file is not whole, or no network's.
    pub fn read(file: &[u8]) -> Result<Self, Fault> {
        let ([inputs, nodes, layers, outputs], weights) = read(Kind::Network, file)?;
        let sizes = Sizes {
            inputs,
            nodes,
            layers,
            outputs,
        };
        counted(sizes.weights(), &weights)?;
        Self::new(sizes, &weights).ok_or(Fault::Sizes)
    }
}

impl Shape {
    /// The file of a performer of this shape, for [`Performer::read`], which checks what is not
    /// checked here: that the weights are as many as they should be, and finite.
    #[must_use]
    pub fn file(&self, weights: &[f32]) -> Vec<u8> {
        let Reach {
            leap,
            own,
            straight,
        } = self.reach;
        let straight = usize::from(straight);
        let sizes = [self.manner, self.place, self.nodes, self.layers, self.parts];
        if self.reach == Reach::default() {
            write(Kind::Performer, &sizes, weights)
        } else {
            let sizes = [&sizes[..], &[leap, own, straight]].concat();
            write(Kind::Reaching, &sizes, weights)
        }
    }
}

impl Performer {
    /// A performer from its file.
    ///
    /// # Errors
    ///
    /// When the file is not whole, or no performer's.
    pub fn read(file: &[u8]) -> Result<Self, Fault> {
        let (sizes, reach, weights) = match read(Kind::Performer, file) {
            Err(Fault::Kind) => {
                let ([a, b, c, d, e, leap, own, straight], weights) = read(Kind::Reaching, file)?;
                if leap == 0 || own == 0 || straight > 1 {
                    return Err(Fault::Sizes);
                }
                let straight = straight == 1;
                let reach = Reach {
                    leap,
                    own,
                    straight,
                };
                ([a, b, c, d, e], reach, weights)
            }
            first => {
                let (sizes, weights) = first?;
                (sizes, Reach::default(), weights)
            }
        };
        let [manner, place, nodes, layers, parts] = sizes;
        let shape = Shape {
            manner,
            place,
            nodes,
            layers,
            parts,
            reach,
        };
        counted(shape.weights(), &weights)?;
        Self::new(shape, &weights).ok_or(Fault::Sizes)
    }
}

impl Poser {
    /// The file of such a network, for [`Poser::read`], which checks what is not checked here: that
    /// the weights are as many as they should be, and finite.
    #[must_use]
    pub fn file(place: usize, nodes: usize, weights: &[f32]) -> Vec<u8> {
        write(Kind::Poser, &[place, nodes], weights)
    }

    /// A network from its file.
    ///
    /// # Errors
    ///
    /// When the file is not whole, or no such network's.
    pub fn read(file: &[u8]) -> Result<Self, Fault> {
        let ([place, nodes], weights) = read(Kind::Poser, file)?;
        counted(Self::weights(place, nodes), &weights)?;
        Self::new(place, nodes, &weights).ok_or(Fault::Sizes)
    }
}

fn write(kind: Kind, sizes: &[usize], weights: &[f32]) -> Vec<u8> {
    let sizes = sizes.iter().map(|size| *size as u32);
    let head = [VERSION, INPUTS, kind as u32].into_iter().chain(sizes);
    let mut file = MARK.to_vec();
    file.extend(head.flat_map(u32::to_le_bytes));
    file.extend(weights.iter().flat_map(|w| half(*w).to_le_bytes()));
    file.extend(hash(&file).to_le_bytes());
    file
}

/// The sizes and the weights of a whole file.
fn read<const N: usize>(kind: Kind, file: &[u8]) -> Result<([usize; N], Vec<f32>), Fault> {
    let rest = file.strip_prefix(&MARK).ok_or(Fault::Foreign)?;
    let (version, rest) = rest.split_first_chunk().ok_or(Fault::Damaged)?;
    let version = u32::from_le_bytes(*version);
    if version != VERSION {
        return Err(Fault::Version(version));
    }
    let (rest, sum) = rest.split_last_chunk().ok_or(Fault::Damaged)?;
    if hash(&file[..file.len() - sum.len()]) != u64::from_le_bytes(*sum) {
        return Err(Fault::Damaged);
    }
    let (list, rest) = rest.split_first_chunk().ok_or(Fault::Damaged)?;
    let list = u32::from_le_bytes(*list);
    if list != INPUTS {
        return Err(Fault::Inputs(list));
    }
    let (found, mut rest) = rest.split_first_chunk().ok_or(Fault::Damaged)?;
    if u32::from_le_bytes(*found) != kind as u32 {
        return Err(Fault::Kind);
    }
    let mut sizes = [0; N];
    for size in &mut sizes {
        let (first, more) = rest.split_first_chunk().ok_or(Fault::Damaged)?;
        (*size, rest) = (u32::from_le_bytes(*first) as usize, more);
    }
    let (weights, []) = rest.as_chunks() else {
        return Err(Fault::Damaged);
    };
    let weights: Vec<f32> = (weights.iter())
        .map(|w| whole(u16::from_le_bytes(*w)))
        .collect();
    if let Some(at) = weights.iter().position(|w| !w.is_finite()) {
        return Err(Fault::Weight(at));
    }
    Ok((sizes, weights))
}

/// The nearest number of 16 bits; past the largest, 65504, infinity.
fn half(x: f32) -> u16 {
    let sign = if x.is_sign_negative() { 1 << 15 } else { 0 };
    // Its power of two over the smallest that is written in full, 2^-14, whose step is 2^-24.
    let power = (x.abs().to_bits() >> 23).saturating_sub(113);
    if power > 29 {
        return sign | if x.is_nan() { 0x7e00 } else { 0x7c00 };
    }
    let steps = libm::rintf(x.abs() * f32::from_bits((127 + 24 - power) << 23));
    // The first bit, which is not written, adds one to the power, and so does one carried over.
    sign | ((power << 10) + steps as u32) as u16
}

/// The number that 16 bits hold.
fn whole(bits: u16) -> f32 {
    let (power, steps) = (u32::from(bits >> 10 & 31), f32::from(bits & 0x3ff));
    let size = match power {
        0 => steps * f32::from_bits((127 - 24) << 23),
        31 if steps == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1024.0 + steps) * f32::from_bits((power + 127 - 25) << 23),
    };
    if bits >> 15 == 0 { size } else { -size }
}

fn counted(needed: usize, weights: &[f32]) -> Result<(), Fault> {
    let found = weights.len();
    if found == needed {
        Ok(())
    } else {
        Err(Fault::Count { needed, found })
    }
}

/// FNV-1a.
fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::{Hearing, Room};
    use crate::performer::{Asked, Loudness, Note};
    use crate::test_support::made_up;
    use crate::voice::Wish;
    use alloc::vec;

    const SIZES: Sizes = Sizes {
        inputs: 3,
        nodes: 5,
        layers: 2,
        outputs: 4,
    };
    const SHAPE: Shape = Shape {
        manner: 2,
        place: 1,
        nodes: 5,
        layers: 4,
        parts: 3,
        reach: Reach {
            leap: 12,
            own: 8,
            straight: false,
        },
    };
    const WIDE: Shape = Shape {
        reach: Reach {
            leap: 24,
            own: 20,
            straight: true,
        },
        ..SHAPE
    };

    const WISH: Wish = Wish {
        hertz: 300.0,
        level: 22.0,
        bright: 0.0,
        voiced: 1.0,
        vowels: [1.0, 0.0, 0.0, 0.0, 0.0],
        life: 1.0,
        breath: 0.0,
    };

    /// Weights that a file holds as they are.
    fn weights(count: usize) -> Vec<f32> {
        let made = made_up(count, 1);
        made.iter().map(|w| whole(half(*w))).collect()
    }

    fn sizes_file() -> Vec<u8> {
        SIZES.file(&weights(SIZES.weights()))
    }

    #[test]
    fn sixteen_bits_hold_the_nearest_number() {
        for bits in 0..=u16::MAX {
            let x = whole(bits);
            assert!(x.is_nan() || half(x) == bits, "{bits:#x}: {x}");
            // Halfway to the next one the even one is nearer.
            let next = whole(bits.wrapping_add(1));
            if x.is_finite() && next.is_finite() && (x < 0.0) == (next < 0.0) {
                let between = |share: f32| half(x + (next - x) * share);
                assert_eq!([between(0.49), between(0.51)], [bits, bits + 1], "{x}");
                assert_eq!(between(0.5), bits + (bits & 1), "{x}");
            }
        }
        let known = [
            (1.0, 0x3c00),
            (-2.0, 0xc000),
            (65504.0, 0x7bff),
            (65519.0, 0x7bff),
            (65520.0, 0x7c00),
            (1e5, 0x7c00),
            (1e30, 0x7c00),
            (f32::NEG_INFINITY, 0xfc00),
            (6.103_515_6e-5, 0x0400),
            (5.960_464_5e-8, 0x0001),
            (1e-30, 0x0000),
        ];
        for (x, bits) in known {
            assert_eq!(half(x), bits, "{x}");
        }
    }

    #[test]
    fn a_network_and_a_performer_come_back_as_they_were() {
        let answer = |network: &Network| {
            let mut answer = [0.0; 8 * 4];
            let (mut voice, mut room) = (Hearing::new(network), Room::new(network));
            voice.step(network, 8, &made_up(8 * 3, 2), &mut answer, &mut room);
            answer
        };
        let network = Network::new(SIZES, &weights(SIZES.weights())).unwrap();
        assert_eq!(
            answer(&Network::read(&sizes_file()).unwrap()),
            answer(&network)
        );

        let made = weights(SHAPE.weights());
        let note = Note {
            on: 0.1,
            off: 0.5,
            key: 60.0,
        };
        let asked = Asked {
            manner: &[1.0, 0.0],
            loudness: Loudness::Untold,
            vibrato: &[],
            course: &[],
            place: &[0.5],
            loud: 0.0,
            brighter: 1.0,
            stray: 0.5,
            draws: 4,
        };
        let sing = |performer: Performer| {
            let mut phrase = performer.begin(&[note], 60, &asked, 1).unwrap();
            phrase.draw(&performer, usize::MAX);
            phrase.sung().unwrap()
        };
        let read = Performer::read(&SHAPE.file(&made)).unwrap();
        assert_eq!(sing(read), sing(Performer::new(SHAPE, &made).unwrap()));

        let made = weights(WIDE.weights());
        let read = Performer::read(&WIDE.file(&made)).unwrap();
        assert_eq!(read.shape(), WIDE);
        assert_eq!(sing(read), sing(Performer::new(WIDE, &made).unwrap()));

        let made = weights(Poser::weights(1, 4));
        let pose = |poser: Poser| {
            let mut posing = poser.begin(&[WISH; 3], &[0.5]).unwrap();
            posing.go_on(&poser, usize::MAX);
            posing.poses().to_vec()
        };
        let read = Poser::read(&Poser::file(1, 4, &made)).unwrap();
        assert_eq!(pose(read), pose(Poser::new(1, 4, &made).unwrap()));
    }

    #[test]
    fn a_file_cut_or_changed_anywhere_is_refused() {
        let file = sizes_file();
        for length in 0..file.len() {
            assert!(Network::read(&file[..length]).is_err(), "cut at {length}");
        }
        for at in 0..file.len() {
            let mut file = file.clone();
            file[at] ^= 0x10;
            let fault = match at {
                0..4 => Fault::Foreign,
                4..8 => Fault::Version(u32::from_le_bytes(file[4..8].try_into().unwrap())),
                _ => Fault::Damaged,
            };
            assert_eq!(Network::read(&file).unwrap_err(), fault, "changed at {at}");
        }
    }

    #[test]
    fn a_whole_file_of_something_else_is_refused() {
        let performer = SHAPE.file(&made_up(SHAPE.weights(), 1));
        assert_eq!(Network::read(&performer).unwrap_err(), Fault::Kind);
        assert_eq!(Performer::read(&sizes_file()).unwrap_err(), Fault::Kind);
        for [leap, own, straight] in [[0, 8, 0], [12, 0, 1], [12, 8, 2]] {
            let sizes = [2, 1, 5, 4, 3, leap, own, straight];
            let file = write(Kind::Reaching, &sizes, &weights(WIDE.weights()));
            assert_eq!(Performer::read(&file).unwrap_err(), Fault::Sizes);
        }

        let mut other = sizes_file();
        other[8] = 2;
        let whole = other.len() - 8;
        let sum = hash(&other[..whole]);
        other[whole..].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(Network::read(&other).unwrap_err(), Fault::Inputs(2));

        let mut weights = vec![0.0; SIZES.weights()];
        weights[7] = f32::NAN;
        assert_eq!(
            Network::read(&SIZES.file(&weights)).unwrap_err(),
            Fault::Weight(7)
        );
        let none = Sizes { nodes: 0, ..SIZES };
        let file = none.file(&vec![0.0; none.weights()]);
        assert_eq!(Network::read(&file).unwrap_err(), Fault::Sizes);
    }

    #[test]
    fn sizes_that_run_over_make_no_network() {
        // Among them such whose count of weights is more than a `usize` holds.
        let count = |fault| matches!(fault, Fault::Count { needed, found } if needed != found);
        let weights = made_up(SIZES.weights(), 1);
        for size in [0, 4, 1 << 16, 1 << 31, u32::MAX as usize] {
            for field in 0..4 {
                let mut of = [3, 5, 2, 4];
                if of[field] == size {
                    continue;
                }
                of[field] = size;
                let file = write(Kind::Network, &of, &weights);
                assert!(count(Network::read(&file).unwrap_err()), "{of:?}");
            }
            for field in 0..5 {
                let mut of = [2, 1, 5, 4, 3];
                if of[field] == size {
                    continue;
                }
                of[field] = size;
                let file = write(Kind::Performer, &of, &made_up(SHAPE.weights(), 1));
                assert!(count(Performer::read(&file).unwrap_err()), "{of:?}");
            }
        }
        for (place, nodes) in [(1 << 31, 4), (1, 1 << 31), (1, 0), (1, 6)] {
            let file = Poser::file(place, nodes, &made_up(Poser::weights(1, 4), 1));
            assert!(count(Poser::read(&file).unwrap_err()), "{place}, {nodes}");
        }
        let odd = Poser::file(1, 5, &made_up(Poser::weights(1, 5), 1));
        assert_eq!(Poser::read(&odd).unwrap_err(), Fault::Sizes);
        let most = usize::MAX;
        let huge = Sizes {
            inputs: most,
            nodes: most,
            layers: most,
            outputs: most,
        };
        assert_eq!(huge.weights(), most);
    }

    #[test]
    fn a_files_bytes_stay_what_they_are() {
        let performer = SHAPE.file(&made_up(SHAPE.weights(), 1));
        let poser = Poser::file(1, 4, &made_up(Poser::weights(1, 4), 1));
        let wide = WIDE.file(&made_up(WIDE.weights(), 1));
        let hashes = [&sizes_file(), &performer, &poser, &wide].map(|file| hash(file));
        let known = [
            0xbc8e_20e2_6304_c1ea,
            0x232d_0f60_9fe9_fddb,
            0x8dad_f10c_0270_ac29,
            0xf9cb_fc46_9649_5b0a,
        ];
        assert_eq!(hashes, known, "{hashes:#x?}");
    }
}
