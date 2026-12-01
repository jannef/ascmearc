//! The pictures as files: a PNG, a Windows `.ico`, and a macOS `.icns`.

use crate::Image;

impl Image {
    /// The picture as a PNG file.
    pub fn png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.size, self.size);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Writing to a `Vec` cannot fail, and the picture is as large as its header says.
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&self.rgba);
        }
        out
    }
}

/// A Windows icon file holding `images` (each at most 256 pixels wide): a bitmap for each
/// below 256 pixels, a PNG for that one, as Windows itself writes them.
pub fn ico(images: &[Image]) -> Result<Vec<u8>, String> {
    if images.is_empty() || images.iter().any(|i| i.size == 0 || i.size > 256) {
        return Err("an .ico holds pictures of 1 to 256 pixels".into());
    }
    let entries: Vec<Vec<u8>> = (images.iter())
        .map(|image| match image.size {
            256 => image.png(),
            _ => bitmap(image),
        })
        .collect();
    let mut out = vec![0, 0, 1, 0];
    out.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (image, entry) in images.iter().zip(&entries) {
        // A side of 256 is written as 0.
        let side = (image.size % 256) as u8;
        out.extend([side, side, 0, 0, 1, 0, 32, 0]);
        out.extend((entry.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += entry.len();
    }
    out.extend(entries.into_iter().flatten());
    Ok(out)
}

/// An icon's bitmap: a `BITMAPINFOHEADER` twice the picture's height, the rows bottom-up as
/// BGRA, then the (empty) 1-bit mask, its rows padded to four bytes.
fn bitmap(image: &Image) -> Vec<u8> {
    let side = image.size as usize;
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend((side as u32).to_le_bytes());
    out.extend((side as u32 * 2).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend([0; 24]);
    for row in image.rgba.chunks_exact(side * 4).rev() {
        for pixel in row.as_chunks::<4>().0 {
            out.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    out.resize(out.len() + side * side.div_ceil(32) * 4, 0);
    out
}

/// A macOS icon file from `images`, which are 16, 32, 64, 128, 256, 512, and 1024 pixels wide
/// (any of them; another size is an error). Each is stored for every slot it fills: the size
/// itself and the half size at 2x.
pub fn icns(images: &[Image]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    for image in images {
        let slots: &[&[u8; 4]] = match image.size {
            16 => &[b"ic04"],
            32 => &[b"ic05", b"ic11"],
            64 => &[b"ic12"],
            128 => &[b"ic07"],
            256 => &[b"ic08", b"ic13"],
            512 => &[b"ic09", b"ic14"],
            1024 => &[b"ic10"],
            other => return Err(format!("an .icns has no slot for {other} pixels")),
        };
        for slot in slots {
            // The two small 1x slots are packed ARGB; every other is a PNG.
            let data = match *slot {
                b"ic04" | b"ic05" => argb(image),
                _ => image.png(),
            };
            body.extend(*slot);
            body.extend((data.len() as u32 + 8).to_be_bytes());
            body.extend(data);
        }
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    Ok(out)
}

/// The `ARGB` form of the small slots: each channel on its own, in runs. A run here is always
/// literal (a count byte below 128, then count + 1 bytes), which every reader takes.
fn argb(image: &Image) -> Vec<u8> {
    let mut out = b"ARGB".to_vec();
    for channel in [3, 0, 1, 2] {
        let plane: Vec<u8> = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[channel])
            .collect();
        for run in plane.chunks(128) {
            out.push(run.len() as u8 - 1);
            out.extend(run);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(size: u32) -> Image {
        Image {
            size,
            rgba: [10, 20, 30, 255].repeat((size * size) as usize),
        }
    }

    #[test]
    fn a_png_reads_back_as_the_picture() {
        let image = flat(5);
        let decoder = png::Decoder::new(std::io::Cursor::new(image.png()));
        let mut reader = decoder.read_info().expect("a PNG");
        let mut pixels = vec![0; 5 * 5 * 4];
        let info = reader.next_frame(&mut pixels).expect("its pixels");
        assert_eq!((info.width, info.height), (5, 5));
        assert_eq!(pixels, image.rgba);
    }

    #[test]
    fn an_ico_lists_its_pictures_where_they_are() {
        let file = ico(&[flat(16), flat(48), flat(256)]).expect("an icon");
        assert_eq!(&file[..6], [0, 0, 1, 0, 3, 0]);
        let entry = |i: usize| &file[6 + 16 * i..22 + 16 * i];
        let number = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four")) as usize;
        assert_eq!(entry(0)[..2], [16, 16]);
        assert_eq!(entry(2)[..2], [0, 0]);
        // A bitmap: the header, the pixels, the mask.
        assert_eq!(number(&entry(0)[8..12]), 40 + 16 * 16 * 4 + 16 * 4);
        assert_eq!(number(&entry(1)[8..12]), 40 + 48 * 48 * 4 + 48 * 8);
        let first = number(&entry(0)[12..16]);
        assert_eq!(first, 6 + 3 * 16);
        // Bottom-up BGRA.
        assert_eq!(file[first + 40..first + 44], [30, 20, 10, 255]);
        let last = number(&entry(2)[12..16]);
        assert_eq!(&file[last + 1..last + 4], b"PNG");
        assert_eq!(last + number(&entry(2)[8..12]), file.len());
        assert!(ico(&[flat(512)]).is_err());
        assert!(ico(&[]).is_err());
    }

    #[test]
    fn an_icns_holds_a_slot_for_each_use_of_a_size() {
        let file = icns(&[flat(16), flat(32), flat(256)]).expect("an icon");
        assert_eq!(&file[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(file[4..8].try_into().expect("four")) as usize,
            file.len()
        );
        let mut slots = Vec::new();
        let mut at = 8;
        while at < file.len() {
            slots.push(String::from_utf8_lossy(&file[at..at + 4]).into_owned());
            at += u32::from_be_bytes(file[at + 4..at + 8].try_into().expect("four")) as usize;
        }
        assert_eq!(slots, ["ic04", "ic05", "ic11", "ic08", "ic13"]);
        // 16 pixels: four channels of 256 bytes, each in two literal runs.
        assert_eq!(&file[16..20], b"ARGB");
        assert_eq!(file[20], 127);
        assert_eq!(file[21], 255, "alpha first");
        assert!(icns(&[flat(48)]).is_err());
    }
}
