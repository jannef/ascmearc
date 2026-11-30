//! Frames as bytes, and back: how the parity tool (`cargo xtask parity`; `docs/dev/client.md`,
//! "The parity tool") gets the very frames the Bevy host was given, to draw them with the
//! engine's renderer and compare the two pictures. A dev tool's format behind the `record`
//! feature: it has no version, and a recording is read by the build that wrote it.
//!
//! A recording is frames one after another, each its length in bytes (a `u32`) and then its
//! fields in the order [`write`] names them; numbers are little-endian. Everything a frame
//! carries is kept but [`Frame::capture`]'s path, which is the recorder's own business: a
//! frame that asked for a capture reads back asking for one at an empty path.

use crate::frontend::{
    Atlas, Bitmap, CaptureRequest, Cells, Console, ConsoleParams, Frame, FreeGlyphParams,
    FreeGlyphs, Glow, GlowAtlas, GlowParams, GlowVertex, GlyphVertex, GridAnim, GridAnims, Light,
    Post, Rect, Tint,
};
use std::io::{self, Read, Write};

/// Appends `frame` to a recording.
pub fn write(frame: &Frame, to: &mut impl Write) -> io::Result<()> {
    let mut out = Out(Vec::new());
    out.frame(frame);
    let length = u32::try_from(out.0.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    to.write_all(&length.to_le_bytes())?;
    to.write_all(&out.0)
}

/// The next frame of a recording; `None` at its end.
pub fn read(from: &mut impl Read) -> io::Result<Option<Frame>> {
    let mut length = [0; 4];
    match from.read_exact(&mut length) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let mut bytes = vec![0; u32::from_le_bytes(length) as usize];
    from.read_exact(&mut bytes)?;
    let mut input = In(&bytes);
    let frame = input.frame();
    match frame {
        Some(frame) if input.0.is_empty() => Ok(Some(frame)),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a frame this build recorded",
        )),
    }
}

struct Out(Vec<u8>);

impl Out {
    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }

    fn f32s(&mut self, v: &[f32]) {
        v.iter().for_each(|v| self.f32(*v));
    }

    fn u32s(&mut self, v: &[u32]) {
        v.iter().for_each(|v| self.u32(*v));
    }

    fn bytes(&mut self, v: &[u8]) {
        self.u32(v.len() as u32);
        self.0.extend(v);
    }

    /// An optional part: whether it is there, then the part.
    fn option<T>(&mut self, v: &Option<T>, part: impl FnOnce(&mut Self, &T)) {
        self.u32(u32::from(v.is_some()));
        if let Some(v) = v {
            part(self, v);
        }
    }

    fn list<T>(&mut self, v: &[T], item: impl Fn(&mut Self, &T)) {
        self.u32(v.len() as u32);
        v.iter().for_each(|v| item(self, v));
    }

    fn bitmap(&mut self, Bitmap { size, pixels }: &Bitmap) {
        self.u32s(size);
        self.bytes(pixels);
    }

    fn console(&mut self, Console { params, cells }: &Console) {
        let ConsoleParams {
            origin,
            cell_size,
            clip_min,
            clip_max,
            grid_size,
            atlas_columns,
            supersample,
            time,
            glow_gain,
            haze_px,
            level_origin,
            dim,
            blur_px,
        } = params;
        self.f32s(&[origin, cell_size, clip_min, clip_max].map(|v| *v).concat());
        self.u32s(&[grid_size[0], grid_size[1], *atlas_columns, *supersample]);
        self.f32s(&[*time, *glow_gain, *haze_px]);
        self.u32s(&level_origin.map(i32::cast_unsigned));
        self.f32s(&[*dim, *blur_px]);
        self.option(cells, |out, cells| {
            let Cells {
                size,
                glyphs,
                fg,
                bg,
                anims,
            } = cells;
            out.u32s(size);
            [glyphs, fg, bg, anims]
                .iter()
                .for_each(|texels| out.bytes(texels));
        });
    }

    fn frame(&mut self, frame: &Frame) {
        // Every field by name, so a new one fails to compile here until it is recorded.
        let Frame {
            atlas,
            anims,
            map,
            light,
            glow,
            glyphs,
            ui,
            post,
            quit,
            capture,
        } = frame;
        self.option(atlas, |out, Atlas { crisp, smooth }| {
            out.bitmap(crisp);
            out.bitmap(smooth);
        });
        self.option(anims, |out, anims| {
            for anim in anims.iter() {
                let GridAnim {
                    kind,
                    speed,
                    amount,
                    frame_count,
                    color,
                    frames,
                    glint,
                } = anim;
                out.u32s(&[*kind, *frame_count]);
                out.f32s(&[*speed, *amount, *glint]);
                out.f32s(color);
                out.u32s(frames);
            }
        });
        self.console(map);
        self.option(light, |out, light| {
            let Light { size, light, flags } = light;
            out.u32s(size);
            out.bytes(light);
            out.bytes(flags);
        });

        let Glow {
            params,
            vertices,
            atlas,
        } = glow;
        let GlowParams {
            clip_min,
            clip_max,
            grid_origin,
            cell_size,
            glyph_slot,
            glyph_pad,
            columns,
            glyph_square,
            bloom,
        } = params;
        self.f32s(
            &[clip_min, clip_max, grid_origin, cell_size]
                .map(|v| *v)
                .concat(),
        );
        self.u32s(&[*glyph_slot, *glyph_pad, *columns]);
        self.f32s(&[*glyph_square, *bloom]);
        self.option(vertices, |out, vertices| {
            out.list(vertices, |out, v| {
                let GlowVertex {
                    position,
                    local,
                    cell,
                    color,
                    glyph,
                } = v;
                out.f32s(position);
                out.f32s(local);
                out.f32s(cell);
                out.f32s(color);
                out.f32s(glyph);
            });
        });
        self.option(atlas, |out, GlowAtlas { size, pixels }| {
            out.u32s(size);
            out.bytes(pixels);
        });

        let FreeGlyphs {
            params,
            vertices,
            sky,
        } = glyphs;
        let FreeGlyphParams {
            clip_min,
            clip_max,
            cell_size,
            atlas_columns,
            supersample,
            ink,
            sky_origin,
            sky_cell,
        } = params;
        self.f32s(
            &[clip_min, clip_max, cell_size, ink, sky_origin, sky_cell]
                .map(|v| *v)
                .concat(),
        );
        self.u32s(&[*atlas_columns, *supersample]);
        self.option(vertices, |out, vertices| {
            out.list(vertices, |out, v| {
                let GlyphVertex {
                    position,
                    local,
                    color,
                    glyph,
                    bands,
                } = v;
                out.f32s(position);
                out.f32s(local);
                out.f32s(color);
                out.u32s(glyph);
                out.f32s(bands.as_flattened());
            });
        });
        self.option(sky, Self::bitmap);

        self.console(ui);
        let Post { bloom, tint } = post;
        self.u32(u32::from(*bloom));
        self.option(tint, |out, Tint { clip, color }| {
            out.f32s(&clip.min);
            out.f32s(&clip.max);
            out.f32s(color);
        });
        self.u32(u32::from(*quit));
        self.u32(u32::from(capture.is_some()));
    }
}

/// What is left of a frame's bytes. Every read gives `None` past the end, and so does the
/// frame.
struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*head)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Option<f32> {
        self.take().map(f32::from_le_bytes)
    }

    fn bool(&mut self) -> Option<bool> {
        Some(self.u32()? != 0)
    }

    fn f32s<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut values = [0.0; N];
        for v in &mut values {
            *v = self.f32()?;
        }
        Some(values)
    }

    fn u32s<const N: usize>(&mut self) -> Option<[u32; N]> {
        let mut values = [0; N];
        for v in &mut values {
            *v = self.u32()?;
        }
        Some(values)
    }

    fn bytes(&mut self) -> Option<Vec<u8>> {
        let length = self.u32()? as usize;
        let (head, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(head.to_vec())
    }

    fn option<T>(&mut self, part: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        if self.bool()? {
            part(self).map(Some)
        } else {
            Some(None)
        }
    }

    fn list<T>(&mut self, item: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..self.u32()?).map(|_| item(self)).collect()
    }

    fn bitmap(&mut self) -> Option<Bitmap> {
        Some(Bitmap {
            size: self.u32s()?,
            pixels: self.bytes()?,
        })
    }

    fn console(&mut self) -> Option<Console> {
        let [origin, cell_size, clip_min, clip_max] = [(); 4].map(|()| self.f32s());
        let [columns, rows, atlas_columns, supersample] = self.u32s()?;
        let [time, glow_gain, haze_px] = self.f32s()?;
        let level_origin = self.u32s::<2>()?.map(u32::cast_signed);
        let [dim, blur_px] = self.f32s()?;
        let params = ConsoleParams {
            origin: origin?,
            cell_size: cell_size?,
            clip_min: clip_min?,
            clip_max: clip_max?,
            grid_size: [columns, rows],
            atlas_columns,
            supersample,
            time,
            glow_gain,
            haze_px,
            level_origin,
            dim,
            blur_px,
        };
        let cells = self.option(|input| {
            Some(Cells {
                size: input.u32s()?,
                glyphs: input.bytes()?,
                fg: input.bytes()?,
                bg: input.bytes()?,
                anims: input.bytes()?,
            })
        })?;
        Some(Console { params, cells })
    }

    fn frame(&mut self) -> Option<Frame> {
        let atlas = self.option(|input| {
            Some(Atlas {
                crisp: input.bitmap()?,
                smooth: input.bitmap()?,
            })
        })?;
        let anims = self.option(|input| {
            let mut anims: Box<GridAnims> = Box::default();
            for anim in anims.iter_mut() {
                let [kind, frame_count] = input.u32s()?;
                let [speed, amount, glint] = input.f32s()?;
                *anim = GridAnim {
                    kind,
                    speed,
                    amount,
                    frame_count,
                    color: input.f32s()?,
                    frames: input.u32s()?,
                    glint,
                };
            }
            Some(anims)
        })?;
        let map = self.console()?;
        let light = self.option(|input| {
            Some(Light {
                size: input.u32s()?,
                light: input.bytes()?,
                flags: input.bytes()?,
            })
        })?;

        let [clip_min, clip_max, grid_origin, cell_size] = [(); 4].map(|()| self.f32s());
        let [glyph_slot, glyph_pad, columns] = self.u32s()?;
        let [glyph_square, bloom] = self.f32s()?;
        let glow = Glow {
            params: GlowParams {
                clip_min: clip_min?,
                clip_max: clip_max?,
                grid_origin: grid_origin?,
                cell_size: cell_size?,
                glyph_slot,
                glyph_pad,
                columns,
                glyph_square,
                bloom,
            },
            vertices: self.option(|input| {
                input.list(|input| {
                    Some(GlowVertex {
                        position: input.f32s()?,
                        local: input.f32s()?,
                        cell: input.f32s()?,
                        color: input.f32s()?,
                        glyph: input.f32s()?,
                    })
                })
            })?,
            atlas: self.option(|input| {
                Some(GlowAtlas {
                    size: input.u32s()?,
                    pixels: input.bytes()?,
                })
            })?,
        };

        let [clip_min, clip_max, cell_size, ink, sky_origin, sky_cell] =
            [(); 6].map(|()| self.f32s());
        let [atlas_columns, supersample] = self.u32s()?;
        let glyphs = FreeGlyphs {
            params: FreeGlyphParams {
                clip_min: clip_min?,
                clip_max: clip_max?,
                cell_size: cell_size?,
                atlas_columns,
                supersample,
                ink: ink?,
                sky_origin: sky_origin?,
                sky_cell: sky_cell?,
            },
            vertices: self.option(|input| {
                input.list(|input| {
                    Some(GlyphVertex {
                        position: input.f32s()?,
                        local: input.f32s()?,
                        color: input.f32s()?,
                        glyph: input.u32s()?,
                        bands: [input.f32s()?, input.f32s()?, input.f32s()?],
                    })
                })
            })?,
            sky: self.option(Self::bitmap)?,
        };

        let ui = self.console()?;
        let post = Post {
            bloom: self.bool()?,
            tint: self.option(|input| {
                Some(Tint {
                    clip: Rect {
                        min: input.f32s()?,
                        max: input.f32s()?,
                    },
                    color: input.f32s()?,
                })
            })?,
        };
        let quit = self.bool()?;
        let capture = self.bool()?.then(|| CaptureRequest {
            path: Default::default(),
        });
        Some(Frame {
            atlas,
            anims,
            map,
            light,
            glow,
            glyphs,
            ui,
            post,
            quit,
            capture,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with something in every field, each number another.
    fn full() -> Frame {
        let mut next = 0.0;
        let mut f = || {
            next += 1.0;
            next
        };
        let mut console = || Console {
            params: ConsoleParams {
                origin: [f(), f()],
                cell_size: [f(), f()],
                clip_min: [f(), f()],
                clip_max: [f(), f()],
                grid_size: [2, 1],
                atlas_columns: 3,
                supersample: 4,
                time: f(),
                glow_gain: f(),
                haze_px: f(),
                level_origin: [-5, 6],
                dim: f(),
                blur_px: f(),
            },
            cells: Some(Cells {
                size: [2, 1],
                glyphs: vec![1; 8],
                fg: vec![2; 8],
                bg: vec![3; 8],
                anims: vec![4; 8],
            }),
        };
        let (map, ui) = (console(), console());
        let mut anims: Box<GridAnims> = Box::default();
        anims[7] = GridAnim {
            kind: 3,
            speed: f(),
            amount: f(),
            frame_count: 2,
            color: [f(), f(), f(), f()],
            frames: [9, 8, 7, 6],
            glint: f(),
        };
        Frame {
            atlas: Some(Atlas {
                crisp: Bitmap {
                    size: [2, 2],
                    pixels: vec![1, 2, 3, 4],
                },
                smooth: Bitmap {
                    size: [4, 1],
                    pixels: vec![5, 6, 7, 8],
                },
            }),
            anims: Some(anims),
            map,
            light: Some(Light {
                size: [1, 1],
                light: vec![7; 16],
                flags: vec![1, 128, 0, 0],
            }),
            glow: Glow {
                params: GlowParams {
                    clip_min: [f(), f()],
                    clip_max: [f(), f()],
                    grid_origin: [f(), f()],
                    cell_size: [f(), f()],
                    glyph_slot: 11,
                    glyph_pad: 12,
                    columns: 13,
                    glyph_square: f(),
                    bloom: f(),
                },
                vertices: Some(vec![GlowVertex {
                    position: [f(), f()],
                    local: [f(), f()],
                    cell: [f(), f(), f(), f()],
                    color: [f(), f(), f(), f()],
                    glyph: [f(), f(), f()],
                }]),
                atlas: Some(GlowAtlas {
                    size: [1, 1],
                    pixels: vec![9; 4],
                }),
            },
            glyphs: FreeGlyphs {
                params: FreeGlyphParams {
                    clip_min: [f(), f()],
                    clip_max: [f(), f()],
                    cell_size: [f(), f()],
                    atlas_columns: 14,
                    supersample: 15,
                    ink: [f(), f()],
                    sky_origin: [f(), f()],
                    sky_cell: [f(), f()],
                },
                vertices: Some(vec![GlyphVertex {
                    position: [f(), f()],
                    local: [f(), f()],
                    color: [f(), f(), f(), f()],
                    glyph: [16, 17, 18, 19],
                    bands: [[f(); 4], [f(); 4], [f(); 4]],
                }]),
                sky: Some(Bitmap {
                    size: [1, 2],
                    pixels: vec![255, 0],
                }),
            },
            ui,
            post: Post {
                bloom: true,
                tint: Some(Tint {
                    clip: Rect {
                        min: [f(), f()],
                        max: [f(), f()],
                    },
                    color: [f(), f(), f(), f()],
                }),
            },
            quit: true,
            capture: Some(CaptureRequest {
                path: Default::default(),
            }),
        }
    }

    #[test]
    fn a_recording_reads_back_as_it_was_written() {
        let frames = [full(), Frame::default(), full()];
        let mut recording = Vec::new();
        for frame in &frames {
            write(frame, &mut recording).unwrap();
        }
        let mut from = recording.as_slice();
        for frame in &frames {
            assert_eq!(read(&mut from).unwrap().as_ref(), Some(frame));
        }
        assert_eq!(read(&mut from).unwrap(), None);
    }

    #[test]
    fn a_cut_recording_is_an_error() {
        let mut recording = Vec::new();
        write(&full(), &mut recording).unwrap();
        // Cut inside the frame, and a frame shorter than it says.
        assert!(read(&mut &recording[..recording.len() - 3]).is_err());
        let mut short = 8u32.to_le_bytes().to_vec();
        short.extend([0; 8]);
        assert!(read(&mut short.as_slice()).is_err());
    }
}
