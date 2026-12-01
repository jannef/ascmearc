//! A WAV file of a rendering: mono, 32-bit float, the samples' own bits (so the file holds the
//! rendering exactly, and its hash can be taken from it again).

/// The format tag of IEEE float samples (`WAVE_FORMAT_IEEE_FLOAT`).
const FLOAT: u16 = 3;

/// The file's bytes. A format that is not integer PCM takes the long `fmt ` chunk (with its
/// empty extension) and a `fact` chunk saying how many samples there are.
pub(super) fn encode(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = samples.len() as u32 * 4;
    let mut out = Vec::with_capacity(58 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(50 + data).to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&18_u32.to_le_bytes());
    out.extend_from_slice(&FLOAT.to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes()); // channels
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes()); // bytes a second
    out.extend_from_slice(&4_u16.to_le_bytes()); // bytes a frame
    out.extend_from_slice(&32_u16.to_le_bytes()); // bits a sample
    out.extend_from_slice(&0_u16.to_le_bytes()); // no extension

    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&(samples.len() as u32).to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
    }

    #[test]
    fn the_file_is_a_float_wav_of_the_samples_bits() {
        let samples = [0.0_f32, 0.5, -0.25, f32::MIN_POSITIVE, -1.0];
        let bytes = encode(&samples, 48000);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(u32_at(&bytes, 4) as usize, bytes.len() - 8);
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u32_at(&bytes, 16), 18);
        // Float, one channel, the rate, four bytes a frame, 32 bits.
        assert_eq!(bytes[20..24], [3, 0, 1, 0]);
        assert_eq!(u32_at(&bytes, 24), 48000);
        assert_eq!(u32_at(&bytes, 28), 192_000);
        assert_eq!(bytes[32..38], [4, 0, 32, 0, 0, 0]);
        assert_eq!(&bytes[38..42], b"fact");
        assert_eq!((u32_at(&bytes, 42), u32_at(&bytes, 46)), (4, 5));
        assert_eq!(&bytes[50..54], b"data");
        assert_eq!(u32_at(&bytes, 54), 20);
        // The samples, bit for bit.
        let back: Vec<f32> = bytes[58..]
            .chunks(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().expect("four bytes")))
            .collect();
        assert_eq!(back, samples);
    }
}
