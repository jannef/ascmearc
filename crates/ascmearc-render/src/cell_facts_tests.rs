//! The cell facts against their shader (`cell_facts.wgsl`): the structs laid out as their WGSL
//! twins, each fact packed where the shader's constants say, and on a real device every accessor
//! reading back what the client sent, off the planes nothing.

use super::*;
use crate::shaders::FACTS as CELL_FACTS;
use crate::shaders::tests::{compile, layout, shader_uint};
use ascmearc_engine::{Casters, CellMask, Light};
use std::mem::offset_of;

/// Writes what every accessor reads of row 0's cells from x = -1 to 2 (`facts`), and every byte
/// as the hardware and the shaders decode it (`decode`).
const PROBE: &str = r"
@group(0) @binding(0) var<storage, read_write> out: array<u32>;
@group(0) @binding(1) var srgb: texture_2d<f32>;
@group(0) @binding(2) var linear: texture_2d<f32>;
var<private> next: u32 = 0u;

fn put(v: f32) {
    out[next] = bitcast<u32>(v);
    next += 1u;
}

fn put4(v: vec4<f32>) {
    put(v.x); put(v.y); put(v.z); put(v.w);
}

@compute @workgroup_size(1)
fn facts() {
    for (var x = -1; x <= 2; x++) {
        let c = vec2(x, 0);
        let d = draw_cell(c);
        put(f32(cell_slot(d))); put(f32(standing_slot(d))); put(f32(cell_flow(d))); put(f32(cell_blur(d)));
        put4(cell_fg(d));
        put4(cell_bg(d));
        put(f32(cell_anim(d))); put(f32(cell_phase(d))); put(cell_glow(d));
        put4(vec4<f32>(vec4(cell_snow(d), cell_glyph_noise(d), u32(cell_petals(d)))));
        put(f32(cell_bg_noise(d))); put(cell_trodden(d));
        put4(cell_stain(d)); put(f32(cell_stained(d))); put(f32(cell_snowy(d))); put(f32(cell_meets(d)));
        put(cell_damp(d));
        put(f32(light_flags(c))); put(light_saturation(c)); put(f32(light_field(c)));
        let reach = light_reach(c);
        put4(vec4<f32>(reach));
        put4(vec4(reach_shares(reach), 0.0));
        put4(vec4(light_base(c), 0.0));
        put4(light_sky(c));
        put4(vec4(light_ease(c), 0.0));
        put(f32(is_solid(c))); put(own_air(c)); put(f32(air_word(c))); put(height_noise(c));
        put(cell_heat(c));
        put(f32(cast_quarters(c))); put(f32(cast_join(c))); put(f32(casts_drop(c)));
        put(f32(creature_glyph(c))); put4(vec4<f32>(vec4(creature_place(c), mask_bits(c), cast_slot(c))));
    }
}

@compute @workgroup_size(256)
fn decode(@builtin(local_invocation_index) i: u32) {
    let word = i * 0x01010101u;
    let hw = textureLoad(srgb, vec2(i32(i), 0), 0);
    let ours = srgb_texel(word);
    let at = 6u * i;
    out[at] = bitcast<u32>(hw.r);
    out[at + 1u] = bitcast<u32>(ours.r);
    out[at + 2u] = bitcast<u32>(hw.a);
    out[at + 3u] = bitcast<u32>(ours.a);
    out[at + 4u] = bitcast<u32>(textureLoad(linear, vec2(i32(i), 0), 0).r);
    out[at + 5u] = bitcast<u32>(unpack4x8unorm(word).r);
}
";

/// Byte `i` of cell `c` of every grid: the first cell a different value in every byte, the
/// second every byte at its largest.
fn byte(c: usize, i: usize) -> u8 {
    [i as u8 + 1, 0xff][c]
}

fn bytes(n: usize, from: usize) -> Vec<u8> {
    (0..2)
        .flat_map(|c| (from..from + n).map(move |i| byte(c, i)))
        .collect()
}

/// The light's floats of each cell, and the reach's words.
const FLOATS: [[f32; 4]; 2] = [[0.5, -1.25, 3.0e9, 1.0e-30], [f32::MAX; 4]];
const REACH: [[u32; 4]; 2] = [[0x0403_0201, 0x8000_0001, 7, 0x8040_2001], [u32::MAX; 4]];
/// The solid cells' bytes: solid, air, casts, height noise, creature's place, heat; the air's
/// words and the creature's glyphs.
const SOLID: [[u8; 6]; 2] = [
    [7, 9, 0x21 | 0x40, 37, 0x58, 11],
    [0xff, 0xff, 0xff, 100, 0xff, 0xff],
];
const SOLID_WORDS: [[u16; 3]; 2] = [[0x1234, 0x0302, 0x0504], [0xffff; 3]];

/// Two cells of each grid the client sends.
struct Fixture {
    cells: Cells,
    light: Light,
    solid: Solid,
    mask: CellMask,
}

fn fixture() -> Fixture {
    let ne =
        |v: &[[f32; 4]]| -> Vec<u8> { v.iter().flatten().flat_map(|f| f.to_ne_bytes()).collect() };
    let solid = |i: usize| -> Vec<u8> { SOLID.iter().map(|s| s[i]).collect() };
    Fixture {
        cells: Cells {
            size: [2, 1],
            glyphs: bytes(4, 0),
            fg: bytes(4, 0),
            bg: bytes(4, 4),
            anims: bytes(4, 0),
            ground: bytes(12, 0),
            shiny: Vec::new(),
        },
        light: Light {
            size: [2, 1],
            margin: 1,
            flags: bytes(4, 0),
            cells: Some(LightCells {
                base: ne(&FLOATS),
                reach: Some(
                    REACH
                        .iter()
                        .flatten()
                        .flat_map(|w| w.to_ne_bytes())
                        .collect(),
                ),
                sky: Some(ne(&[FLOATS[1], FLOATS[0]])),
                ease: Some(bytes(4, 0)),
                casters: Casters::default(),
            }),
        },
        solid: Solid {
            size: [2, 1],
            before: [0; 2],
            cells: solid(0),
            air: solid(1),
            air_spread: SOLID_WORDS.iter().map(|w| w[0]).collect(),
            casts: solid(2),
            height_noise: solid(3),
            creatures: solid(4),
            creature_glyphs: SOLID_WORDS.iter().map(|w| w[1]).collect(),
            cast_glyphs: SOLID_WORDS.iter().map(|w| w[2]).collect(),
            heat: solid(5),
        },
        mask: CellMask {
            size: [2, 1],
            bits: bytes(2, 0),
        },
    }
}

/// Each struct is its WGSL twin: the same members at the same offsets, as long; and each plane's
/// cells start where [`HEAD`] says.
#[test]
fn the_facts_are_laid_out_as_their_wgsl_twins() {
    let module = compile("cell facts", &format!("{CELL_FACTS}\n{PROBE}"));
    let twin = |name, fields: &[(&str, usize)], size| {
        let fields = fields.iter().map(|&(n, at)| (n.to_string(), at)).collect();
        assert_eq!(layout(&module, name), (fields, size), "{name}");
    };
    let draw = [
        ("glyph", offset_of!(DrawFacts, glyph)),
        ("fg", offset_of!(DrawFacts, fg)),
        ("bg", offset_of!(DrawFacts, bg)),
        ("anim", offset_of!(DrawFacts, anim)),
        ("ground", offset_of!(DrawFacts, ground)),
        ("tread", offset_of!(DrawFacts, tread)),
        ("stain", offset_of!(DrawFacts, stain)),
    ];
    twin("DrawFacts", &draw, size_of::<DrawFacts>());
    let light = [
        ("base", offset_of!(LightFacts, base)),
        ("sky", offset_of!(LightFacts, sky)),
        ("ease", offset_of!(LightFacts, ease)),
    ];
    twin("LightFacts", &light, size_of::<LightFacts>());
    let solid = [
        ("cell", offset_of!(SolidFacts, cell)),
        ("stands", offset_of!(SolidFacts, stands)),
        ("heat", offset_of!(SolidFacts, heat)),
    ];
    twin("SolidFacts", &solid, size_of::<SolidFacts>());
    for plane in [
        "DrawPlane",
        "LightPlane",
        "SolidPlane",
        "WordPlane",
        "ReachPlane",
    ] {
        let (members, _) = layout(&module, plane);
        let head = [
            ("before".to_string(), 8),
            ("cells".to_string(), HEAD as usize),
        ];
        assert_eq!(members[1..], head, "{plane}");
    }
}

/// Each fact the client sends packed lands in the bits the shader's constants name, the largest
/// whole; a grid the client leaves empty is zeros.
#[test]
fn each_fact_is_packed_where_the_shader_reads_it() {
    let f = fixture();
    let at = |word: u32, shift: &str, bits: &str| {
        (word >> shader_uint(CELL_FACTS, shift)) & shader_uint(CELL_FACTS, bits)
    };
    for (c, cell) in draw(&f.cells).iter().enumerate() {
        let b = |i| u32::from(byte(c, i));
        assert_eq!(cell.glyph & 0xffff, b(0) | b(1) << 8);
        assert_eq!(at(cell.glyph, "FLOW_SHIFT", "BYTE"), b(2));
        assert_eq!(at(cell.glyph, "BLUR_SHIFT", "BYTE"), b(3));
        assert_eq!(cell.fg.to_le_bytes(), [0, 1, 2, 3].map(|i| byte(c, i)));
        assert_eq!(cell.bg.to_le_bytes(), [4, 5, 6, 7].map(|i| byte(c, i)));
        assert_eq!(cell.anim & 0xff, b(0));
        assert_eq!(at(cell.anim, "PHASE_SHIFT", "BYTE"), b(1));
        assert_eq!(at(cell.anim, "GLOW_SHIFT", "BYTE"), b(2));
        let hidden = u32::from(ascmearc_engine::HIDDEN);
        assert_eq!(at(cell.anim, "HIDDEN_SHIFT", "HIDDEN"), b(3) & hidden);
        assert_eq!(cell.ground & 0xff, b(0));
        assert_eq!(at(cell.ground, "SNOW_MODE_SHIFT", "BYTE"), b(1));
        assert_eq!(at(cell.ground, "GLYPH_NOISE_SHIFT", "BYTE"), b(2));
        assert_eq!(at(cell.ground, "BG_NOISE_SHIFT", "BYTE"), b(3));
        assert_eq!(at(cell.tread, "MEETS_SHIFT", "BYTE"), b(5));
        assert_eq!(cell.tread, b(4) | b(5) << 8 | b(6) << 16 | b(7) << 24);
        assert_eq!(at(cell.stain, "STAIN_SHARE_SHIFT", "BYTE"), b(11));
        assert_eq!(cell.stain.to_le_bytes(), [8, 9, 10, 11].map(|i| byte(c, i)));
    }
    let no_ground = Cells {
        ground: Vec::new(),
        ..f.cells
    };
    assert!(
        draw(&no_ground)
            .iter()
            .all(|c| (c.ground, c.tread, c.stain) == (0, 0, 0))
    );

    let facts = super::light(f.light.cells.as_ref().expect("cells"), 2);
    for (c, cell) in facts.iter().enumerate() {
        let [r, g, b, _] = FLOATS[c];
        assert_eq!(cell.base, [r, g, b]);
        assert_eq!(cell.sky, FLOATS[1 - c]);
        assert_eq!(cell.ease.to_le_bytes(), [0, 1, 2, 3].map(|i| byte(c, i)));
    }

    let words = |name| shader_uint(CELL_FACTS, name);
    for (rust, name) in [
        (HEIGHT_NOISE_SHIFT, "HEIGHT_NOISE_SHIFT"),
        (u32::from(HEIGHT_NOISE_BITS), "HEIGHT_NOISE_BITS"),
        (OWN_AIR_SHIFT, "OWN_AIR_SHIFT"),
        (AIR_WORD_SHIFT, "AIR_WORD_SHIFT"),
        (CASTS_SHIFT, "CASTS_SHIFT"),
        (PLACE_SHIFT, "PLACE_SHIFT"),
        (CAST_GLYPH_SHIFT, "CAST_GLYPH_SHIFT"),
    ] {
        assert_eq!(rust, words(name), "{name}");
    }
    let [first, largest] = [0, 1].map(|c| super::solid(&f.solid)[c]);
    assert_eq!(first.cell & words("SOLID_BIT"), 1);
    assert_eq!(
        at(first.cell, "HEIGHT_NOISE_SHIFT", "HEIGHT_NOISE_BITS"),
        37
    );
    assert_eq!(at(first.cell, "OWN_AIR_SHIFT", "BYTE"), 9);
    assert_eq!(first.cell >> AIR_WORD_SHIFT, 0x1234);
    assert_eq!(first.stands & words("SLOT_BITS"), 0x0302);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_HEIGHT"), 0x01);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_JOIN"), 0x20 | 0x40);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_DROP"), 0);
    assert_eq!(first.stands >> PLACE_SHIFT, 0x58);
    assert_eq!(first.heat, 11 | 0x0504 << 16);
    assert_eq!(largest.cell, 1 | 100 << 1 | 0xff << 8 | 0xffff << 16);
    assert_eq!(largest.stands, u32::MAX);
}

/// What [`PROBE`]'s `facts` writes for cell `c` of [`fixture`], in its order: as exact words,
/// floats near enough.
fn expected(c: usize) -> Vec<f32> {
    let b = |i| f32::from(byte(c, i));
    let colour = |from: usize| [0, 1, 2].map(|i| srgb(byte(c, from + i))).into_iter();
    let [solid, air, casts, noise, place, heat] = SOLID[c].map(u32::from);
    let [spread, glyph, caster] = SOLID_WORDS[c].map(f32::from);
    let shares = REACH[c][3].to_le_bytes().map(|s| f32::from(s) / 128.0);
    let [base, sky] = [FLOATS[c], FLOATS[1 - c]];
    // The first cell's glyph is drawn, the second's hidden.
    let slot = b(0) + 256.0 * b(1);
    let mut out = vec![[slot, 0.0][c], slot, b(2), b(3)];
    out.extend(colour(0).chain([b(3) / 255.0]));
    out.extend(colour(4).chain([b(7) / 255.0]));
    out.extend([b(0), b(1), b(2) / 255.0]);
    let [noise_glyph, petals] = [byte(c, 2) & 0x7f, byte(c, 2) >> 7].map(f32::from);
    out.extend([b(0), b(1), noise_glyph, petals, b(3), b(4) / 255.0]);
    out.extend(colour(8).chain([b(11) / 255.0, 1.0, 1.0, b(5), b(6) / 255.0]));
    out.extend([b(0), b(1) / 255.0, b(2) + 256.0 * b(3)]);
    out.extend(REACH[c].map(|w| w as f32));
    out.extend([shares[0], shares[1], shares[2], 0.0]);
    out.extend([base[0], base[1], base[2], 0.0]);
    out.extend(sky);
    out.extend([b(0) / 255.0, b(1) / 255.0, b(2) / 255.0, 0.0]);
    let solid = f32::from(u8::from(solid != 0));
    out.extend([solid, air as f32 / 255.0, spread, noise as f32 / 100.0]);
    out.push(heat as f32 / 255.0);
    out.extend([casts & 31, casts & 96, casts >> 7].map(|x| x as f32));
    out.extend([
        glyph,
        (place & 15) as f32,
        (place >> 4) as f32,
        b(0) + 256.0 * b(1),
        caster,
    ]);
    out
}

/// Runs the probe's `entry` once with these bindings of group 0 (past `out`) and group 1, and
/// reads back the first `n` words of `out`.
fn run(
    gpu: &Gpu,
    entry: &str,
    own: &[wgpu::BindGroupEntry],
    facts: &[wgpu::BindGroupEntry],
    n: usize,
) -> Vec<u32> {
    let source = format!("{CELL_FACTS}\n{PROBE}");
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cell facts probe"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
    let pipeline = (gpu.device).create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module: &module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    });
    let len = 4 * n as u64;
    let buffer = |label, usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: len,
            usage,
            mapped_at_creation: false,
        })
    };
    use wgpu::BufferUsages as Use;
    let out = buffer("probe out", Use::STORAGE | Use::COPY_SRC);
    let back = buffer("probe back", Use::COPY_DST | Use::MAP_READ);
    let out_entry = wgpu::BindGroupEntry {
        binding: 0,
        resource: out.as_entire_binding(),
    };
    let own = [&[out_entry][..], own].concat();
    let mut encoder = (gpu.device).create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        for (index, entries) in [own.as_slice(), facts].into_iter().enumerate() {
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(index as u32),
                entries,
            });
            pass.set_bind_group(index as u32, &group, &[]);
        }
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&out, 0, &back, 0, len);
    gpu.queue.submit([encoder.finish()]);
    back.map_async(wgpu::MapMode::Read, .., |r| r.expect("mapped"));
    (gpu.device)
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finished");
    let words = back.get_mapped_range(..).expect("mapped");
    bytemuck::cast_slice(&words).to_vec()
}

/// On a real device every accessor reads what the client sent of a cell, through the planes as
/// the renderer uploads them, and off each plane nothing.
#[test]
#[ignore = "draws on the GPU: see test_gpu.rs"]
fn every_accessor_reads_its_fact_on_the_gpu() {
    let Some(gpu) = crate::test_gpu::shared() else {
        return;
    };
    let f = fixture();
    let light = f.light.cells.as_ref().expect("cells");
    let mut planes = [
        Plane::new::<DrawFacts>(&gpu.device, "draw"),
        Plane::new::<u32>(&gpu.device, "flags"),
        Plane::new::<SolidFacts>(&gpu.device, "solid"),
        Plane::new::<u16>(&gpu.device, "mask"),
        Plane::new::<LightFacts>(&gpu.device, "light"),
        Plane::new::<[u32; 4]>(&gpu.device, "reach"),
    ];
    let _ = planes[0].set(&gpu, [2, 1], &draw(&f.cells));
    let _ = planes[1].set(&gpu, [2, 1], &f.light.flags);
    let _ = planes[2].set(&gpu, [2, 1], &super::solid(&f.solid));
    let _ = planes[3].set(&gpu, [2, 1], &f.mask.bits);
    let _ = planes[4].set(&gpu, [2, 1], &super::light(light, 2));
    let _ = planes[5].set(&gpu, [2, 1], light.reach.as_deref().expect("reach"));
    let table = srgb_table(&gpu.device);
    let mut facts: Vec<_> = [15, 9, 14, 17, 18, 20]
        .iter()
        .zip(&planes)
        .map(|(&binding, plane)| wgpu::BindGroupEntry {
            binding,
            resource: plane.binding(),
        })
        .collect();
    facts.push(wgpu::BindGroupEntry {
        binding: 19,
        resource: table.as_entire_binding(),
    });
    let on = [expected(0), expected(1)];
    let off = vec![0.0; on[0].len()];
    let expected = [&off[..], &on[0], &on[1], &off].concat();
    let read = run(&gpu, "facts", &[], &facts, expected.len());
    for (i, (&got, want)) in read.iter().zip(expected).enumerate() {
        let got = f32::from_bits(got);
        let near = (got - want).abs() <= 1e-6 * want.abs().max(1.0);
        assert!(near || got == want, "value {i}: {got} for {want}");
    }
}

/// The shaders decode a colour byte as the sRGB standard says, bit for bit, and less than half an
/// 8-bit step of drawn colour from the hardware's `Rgba8UnormSrgb` texel, which may approximate
/// the standard (lavapipe's is a third of a step off it, Metal's two fifths), so a colour drawn
/// unlit moves a level at most, within the goldens' tolerance; alpha and an `Rgba8Unorm` texel
/// through `unpack4x8unorm` are the hardware's to a unit in the last place.
#[test]
#[ignore = "draws on the GPU: see test_gpu.rs"]
fn the_shaders_decode_colours_as_the_hardware_does() {
    let Some(gpu) = crate::test_gpu::shared() else {
        return;
    };
    let texels: Vec<u8> = (0..=255u8).flat_map(|b| [b; 4]).collect();
    let texture = |format| {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("every byte"),
            size: wgpu::Extent3d {
                width: 256,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &texels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * 256),
                rows_per_image: None,
            },
            texture.size(),
        );
        texture.create_view(&Default::default())
    };
    use wgpu::TextureFormat::{Rgba8Unorm, Rgba8UnormSrgb};
    let views = [Rgba8UnormSrgb, Rgba8Unorm].map(texture);
    let entries: Vec<_> = (views.iter().zip(1..))
        .map(|(view, binding)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        })
        .collect();
    let table = srgb_table(&gpu.device);
    let decode = [wgpu::BindGroupEntry {
        binding: 19,
        resource: table.as_entire_binding(),
    }];
    let read = run(&gpu, "decode", &entries, &decode, 6 * 256);
    // An 8-bit step of what a linear colour is drawn as.
    let steps = |linear: f32| {
        let c = f64::from(linear);
        255.0
            * if c <= 0.003_130_8 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
    };
    let mut worst = 0.0f64;
    for (byte, words) in read.as_chunks::<6>().0.iter().enumerate() {
        let [hw, ours, hw_a, ours_a, hw_unorm, ours_unorm] = words.map(f32::from_bits);
        let exact = srgb(byte as u8);
        assert_eq!(
            ours.to_bits(),
            exact.to_bits(),
            "byte {byte}: {ours} for {exact}"
        );
        worst = worst.max((steps(hw) - steps(ours)).abs());
        let unorm = byte as f32 / 255.0;
        for (what, hw, ours) in [("alpha", hw_a, ours_a), ("unorm", hw_unorm, ours_unorm)] {
            let ulp = |x: f32| (x.to_bits() as i64 - unorm.to_bits() as i64).abs();
            assert!(
                ulp(ours) <= 1 && ulp(hw) <= 1,
                "{what} {byte}: {hw}, ours {ours}"
            );
        }
    }
    let _ = std::io::Write::write_fmt(
        &mut std::io::stderr(),
        format_args!("sRGB decode: at most {worst:.5} of an 8-bit step from the hardware's\n"),
    );
    assert!(worst < 0.5, "{worst} of a step from the hardware's");
}
