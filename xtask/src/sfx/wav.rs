//! A WAV file of a rendering: one, two, three, or six channels of 32-bit float, the samples' own
//! bits (so the file holds the rendering exactly, and its hash can be taken from it again).

/// The format tag of IEEE float samples (`WAVE_FORMAT_IEEE_FLOAT`).
const FLOAT: u16 = 3;
/// The format tag of a file that names its speakers (`WAVE_FORMAT_EXTENSIBLE`).
const EXTENSIBLE: u16 = 0xFFFE;
/// The IEEE float subformat's GUID, as an extensible file writes it.
const FLOAT_GUID: [u8; 16] = [
    3, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71,
];
/// Front left, front right, and the LFE: the speakers of a 2.1 file.
const TWO_ONE: u32 = 0x0B;
/// And the centre and the back pair: the speakers of a 5.1 file.
const FIVE_ONE: u32 = 0x3F;

/// The file's bytes: `channels` (each of one length) interleaved. One or two are a plain
/// float file; three are left, right, and the LFE feed, and six 5.1 in the WAVE order (left,
/// right, centre, LFE, the back pair), in the extensible form, which names
/// its speakers. A format that is not integer PCM takes the long `fmt ` chunk and a `fact`
/// chunk saying how many frames there are.
pub(crate) fn encode_channels(channels: &[&[f32]], rate: u32) -> Vec<u8> {
    assert!(
        matches!(channels.len(), 1 | 2 | 3 | 6),
        "one, two, three, or six channels"
    );
    let extensible = channels.len() > 2;
    let count = channels.len() as u16;
    let frames = channels[0].len();
    let data = (frames * channels.len() * 4) as u32;
    let fmt: u32 = if extensible { 40 } else { 18 };
    let mut out = Vec::with_capacity(48 + fmt as usize + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(4 + 8 + fmt + 12 + 8 + data).to_le_bytes());
    out.extend_from_slice(b"WAVE");

    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&fmt.to_le_bytes());
    out.extend_from_slice(&(if extensible { EXTENSIBLE } else { FLOAT }).to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4 * u32::from(count)).to_le_bytes()); // bytes a second
    out.extend_from_slice(&(4 * count).to_le_bytes()); // bytes a frame
    out.extend_from_slice(&32_u16.to_le_bytes()); // bits a sample
    if extensible {
        out.extend_from_slice(&22_u16.to_le_bytes()); // the extension's size
        out.extend_from_slice(&32_u16.to_le_bytes()); // valid bits
        let mask = if count == 3 { TWO_ONE } else { FIVE_ONE };
        out.extend_from_slice(&mask.to_le_bytes());
        out.extend_from_slice(&FLOAT_GUID);
    } else {
        out.extend_from_slice(&0_u16.to_le_bytes()); // no extension
    }

    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4_u32.to_le_bytes());
    out.extend_from_slice(&(frames as u32).to_le_bytes());

    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for frame in 0..frames {
        for channel in channels {
            out.extend_from_slice(&channel[frame].to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
    }

    fn floats(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks(4)
            .map(|chunk| f32::from_le_bytes(chunk.try_into().expect("four bytes")))
            .collect()
    }

    #[test]
    fn the_file_is_a_float_wav_of_the_samples_bits() {
        let samples = [0.0_f32, 0.5, -0.25, f32::MIN_POSITIVE, -1.0];
        let bytes = encode_channels(&[&samples], 48000);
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
        assert_eq!(floats(&bytes[58..]), samples);
    }

    #[test]
    fn two_channels_are_interleaved_and_three_name_their_speakers() {
        let (left, right, feed) = ([0.5_f32, 0.25], [-0.5_f32, -0.25], [0.125_f32, 0.0]);
        let stereo = encode_channels(&[&left, &right], 44100);
        assert_eq!(u32_at(&stereo, 4) as usize, stereo.len() - 8);
        assert_eq!(stereo[20..24], [3, 0, 2, 0]);
        assert_eq!(u32_at(&stereo, 28), 44100 * 8);
        assert_eq!(stereo[32..34], [8, 0]);
        assert_eq!(u32_at(&stereo, 46), 2, "frames");
        assert_eq!(floats(&stereo[58..]), [0.5, -0.5, 0.25, -0.25]);

        let two_one = encode_channels(&[&left, &right, &feed], 44100);
        assert_eq!(u32_at(&two_one, 4) as usize, two_one.len() - 8);
        assert_eq!(u32_at(&two_one, 16), 40);
        assert_eq!(two_one[20..24], [0xFE, 0xFF, 3, 0]);
        assert_eq!(two_one[32..34], [12, 0]);
        assert_eq!(u32_at(&two_one, 40), TWO_ONE);
        assert_eq!(two_one[44..60], FLOAT_GUID);
        assert_eq!(&two_one[60..64], b"fact");
        assert_eq!(u32_at(&two_one, 68), 2, "frames");
        assert_eq!(&two_one[72..76], b"data");
        assert_eq!(floats(&two_one[80..]), [0.5, -0.5, 0.125, 0.25, -0.25, 0.0]);
    }
}
