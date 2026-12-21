//! The cell facts against their shader (`cell_facts.wgsl`): the structs laid out as their WGSL
//! twins, each fact packed where the shader's constants say, and on a real device every accessor
//! reading back what the client sent, off the planes nothing.

use super::*;
use crate::shaders::tests::{compile, layout, shader_uint};
use ascmearc_engine::LightCells;
use std::mem::offset_of;

const CELL_FACTS: &str = include_str!("cell_facts.wgsl");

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
        put(f32(cell_slot(d))); put(f32(cell_flow(d))); put(f32(cell_blur(d)));
        put4(cell_fg(d));
        put4(cell_bg(d));
        put(f32(cell_anim(d))); put(f32(cell_phase(d))); put(cell_glow(d)); put(cell_haze(d));
        put4(vec4<f32>(vec4(cell_snow(d), cell_glyph_noise(d), u32(cell_petals(d)))));
        put(f32(cell_bg_noise(d)));
        put(f32(light_flags(c))); put(light_saturation(c)); put(f32(light_field(c)));
        let reach = light_reach(c);
        put4(vec4<f32>(reach));
        put4(reach_shares(reach));
        let base = light_base(c);
        put(base.x); put(base.y); put(base.z);
        put4(light_sky(c));
        let ease = light_ease(c);
        put(ease.x); put(ease.y); put(ease.z);
        put(f32(is_solid(c))); put(own_air(c)); put(f32(air_word(c)));
        put(f32(cast_height(c))); put(f32(cast_join(c))); put(f32(casts_drop(c)));
        put(f32(creature_glyph(c))); put(f32(creature_place(c))); put(f32(mask_bits(c)));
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

/// Two cells of each grid: the first with a different value in every byte, the second with
/// every fact at its largest.
fn byte(cell: usize, i: usize) -> u8 {
    [i as u8 + 1, 0xff][cell]
}

fn bytes(n: usize) -> Vec<u8> {
    (0..2)
        .flat_map(|c| (0..n).map(move |i| byte(c, i)))
        .collect()
}

fn cells() -> Cells {
    Cells {
        size: [2, 1],
        glyphs: bytes(4),
        fg: bytes(4),
        bg: (0..2)
            .flat_map(|c| (0..4).map(move |i| byte(c, i + 4)))
            .collect(),
        anims: bytes(4),
        ground: bytes(4),
        shiny: Vec::new(),
    }
}

/// The light's floats: two of each cell's, and the largest.
const FLOATS: [[f32; 4]; 2] = [[0.5, -1.25, 3.0e9, 1.0e-30], [f32::MAX; 4]];

fn floats(cell: usize) -> Vec<u8> {
    FLOATS[cell].iter().flat_map(|f| f.to_ne_bytes()).collect()
}

fn light() -> Light {
    let words = |c: usize| [0x0403_0201 * (c as u32 + 1), 0x8000_0001, 7, u32::MAX][..].to_vec();
    let reach = [words(0), vec![u32::MAX; 4]].concat();
    Light {
        size: [2, 1],
        flags: bytes(4),
        cells: Some(LightCells {
            base: [floats(0), floats(1)].concat(),
            reach: Some(reach.iter().flat_map(|w| w.to_ne_bytes()).collect()),
            sky: Some([floats(1), floats(0)].concat()),
            ease: Some(bytes(4)),
        }),
    }
}

fn solid() -> Solid {
    Solid {
        size: [2, 1],
        cells: vec![7, 0xff],
        air: vec![9, 0xff],
        air_spread: vec![0x1234, 0xffff],
        casts: vec![0x21 | 0x40, 0xff],
        creatures: vec![0x58, 0xff],
        creature_glyphs: vec![0x0302, 0xffff],
    }
}

fn mask() -> CellMask {
    CellMask {
        size: [2, 1],
        bits: vec![0x34, 0x12, 0xff, 0xff],
    }
}

/// Each struct is its WGSL twin: the same members at the same offsets, as long; and each plane's
/// cells start where [`HEAD`] says.
#[test]
fn the_facts_are_laid_out_as_their_wgsl_twins() {
    let module = compile("cell facts", &format!("{CELL_FACTS}\n{PROBE}"));
    let members = |fields: &[(&str, usize)]| -> Vec<(String, usize)> {
        fields.iter().map(|&(n, at)| (n.to_string(), at)).collect()
    };
    let draw = [
        ("glyph", offset_of!(DrawFacts, glyph)),
        ("fg", offset_of!(DrawFacts, fg)),
        ("bg", offset_of!(DrawFacts, bg)),
        ("anim", offset_of!(DrawFacts, anim)),
        ("ground", offset_of!(DrawFacts, ground)),
    ];
    let light = [
        ("base", offset_of!(LightFacts, base)),
        ("sky", offset_of!(LightFacts, sky)),
        ("ease", offset_of!(LightFacts, ease)),
    ];
    let solid = [
        ("cell", offset_of!(SolidFacts, cell)),
        ("stands", offset_of!(SolidFacts, stands)),
    ];
    assert_eq!(
        layout(&module, "DrawFacts"),
        (members(&draw), size_of::<DrawFacts>())
    );
    assert_eq!(
        layout(&module, "LightFacts"),
        (members(&light), size_of::<LightFacts>())
    );
    assert_eq!(
        layout(&module, "SolidFacts"),
        (members(&solid), size_of::<SolidFacts>())
    );
    for plane in [
        "DrawPlane",
        "LightPlane",
        "SolidPlane",
        "WordPlane",
        "ReachPlane",
    ] {
        let (members, _) = layout(&module, plane);
        assert_eq!(members[1], ("cells".to_string(), HEAD as usize), "{plane}");
    }
}

/// Each fact the client sends lands in the bits the shader's constants name, the largest whole.
#[test]
fn each_fact_is_packed_where_the_shader_reads_it() {
    let at = |word: u32, shift: &str, bits: &str| {
        (word >> shader_uint(CELL_FACTS, shift)) & shader_uint(CELL_FACTS, bits)
    };
    for (c, cell) in draw(&cells()).iter().enumerate() {
        let b = |i| u32::from(byte(c, i));
        assert_eq!(cell.glyph & 0xffff, b(0) | b(1) << 8);
        assert_eq!(at(cell.glyph, "FLOW_SHIFT", "BYTE"), b(2));
        assert_eq!(at(cell.glyph, "BLUR_SHIFT", "BYTE"), b(3));
        assert_eq!(cell.fg.to_le_bytes(), [0, 1, 2, 3].map(|i| byte(c, i)));
        assert_eq!(cell.bg.to_le_bytes(), [4, 5, 6, 7].map(|i| byte(c, i)));
        assert_eq!(cell.anim & 0xff, b(0));
        assert_eq!(at(cell.anim, "PHASE_SHIFT", "BYTE"), b(1));
        assert_eq!(at(cell.anim, "GLOW_SHIFT", "BYTE"), b(2));
        assert_eq!(at(cell.anim, "HAZE_SHIFT", "BYTE"), b(3));
        assert_eq!(cell.ground & 0xff, b(0));
        assert_eq!(at(cell.ground, "SNOW_MODE_SHIFT", "BYTE"), b(1));
        assert_eq!(at(cell.ground, "GLYPH_NOISE_SHIFT", "BYTE"), b(2));
        assert_eq!(at(cell.ground, "BG_NOISE_SHIFT", "BYTE"), b(3));
    }
    let no_ground = Cells {
        ground: Vec::new(),
        ..cells()
    };
    assert!(draw(&no_ground).iter().all(|cell| cell.ground == 0));

    let facts = super::light(light().cells.as_ref().expect("cells"), 2);
    for (c, (cell, &flags)) in facts.iter().zip(&light_flags(&light())).enumerate() {
        let b = |i| u32::from(byte(c, i));
        assert_eq!(flags & 0xff, b(0));
        assert_eq!(at(flags, "SATURATION_SHIFT", "BYTE"), b(1));
        assert_eq!(
            flags >> shader_uint(CELL_FACTS, "FIELD_SHIFT"),
            b(2) | b(3) << 8
        );
        let [r, g, b_, _] = FLOATS[c];
        assert_eq!(cell.base, [r, g, b_]);
        assert_eq!(cell.sky, FLOATS[1 - c]);
        assert_eq!(cell.ease.to_le_bytes(), [0, 1, 2, 3].map(|i| byte(c, i)));
    }
    let reach = light_reach(light().cells.as_ref().expect("cells"), 2);
    assert_eq!(
        reach,
        [[0x0403_0201, 0x8000_0001, 7, u32::MAX], [u32::MAX; 4]]
    );

    let solid_facts = super::solid(&solid());
    let words = |name| shader_uint(CELL_FACTS, name);
    assert_eq!(OWN_AIR_SHIFT, words("OWN_AIR_SHIFT"));
    assert_eq!(AIR_WORD_SHIFT, words("AIR_WORD_SHIFT"));
    assert_eq!(CASTS_SHIFT, words("CASTS_SHIFT"));
    assert_eq!(PLACE_SHIFT, words("PLACE_SHIFT"));
    let [first, largest] = [solid_facts[0], solid_facts[1]];
    assert_eq!(first.cell & words("SOLID_BIT"), 1);
    assert_eq!(at(first.cell, "OWN_AIR_SHIFT", "BYTE"), 9);
    assert_eq!(first.cell >> AIR_WORD_SHIFT, 0x1234);
    assert_eq!(first.stands & words("SLOT_BITS"), 0x0302);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_HEIGHT"), 0x01);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_JOIN"), 0x20 | 0x40);
    assert_eq!(at(first.stands, "CASTS_SHIFT", "CAST_DROP"), 0);
    assert_eq!(first.stands >> PLACE_SHIFT, 0x58);
    assert_eq!(largest.cell, 1 | 0xff << 8 | 0xffff << 16);
    assert_eq!(largest.stands, u32::MAX);

    assert_eq!(super::mask(&mask()), [0x1234, 0xffff]);
}

/// What [`PROBE`]'s `facts` writes for each cell from x = -1 to 2 of row 0 (off, the
/// two cells, off), as exact words and floats near enough.
fn expected() -> Vec<f32> {
    let mut out = Vec::new();
    let light_facts = super::light(light().cells.as_ref().expect("cells"), 2);
    let flags = light_flags(&light());
    let reach = light_reach(light().cells.as_ref().expect("cells"), 2);
    let draws = draw(&cells());
    let solids = super::solid(&solid());
    let masks = super::mask(&mask());
    for x in -1i32..=2 {
        let c = usize::try_from(x).ok().filter(|&c| c < 2);
        let d = c.map_or(DrawFacts::default(), |c| draws[c]);
        let l = c.map_or(LightFacts::default(), |c| light_facts[c]);
        let f = c.map_or(0, |c| flags[c]);
        let r = c.map_or([0; 4], |c| reach[c]);
        let s = c.map_or(SolidFacts::default(), |c| solids[c]);
        let m = c.map_or(0, |c| masks[c]);
        let at = |w: u32, shift: u32, bits: u32| ((w >> shift) & bits) as f32;
        let colour = |w: u32| {
            let [r, g, b, a] = w.to_le_bytes().map(u32::from);
            [
                super::srgb(r as u8),
                super::srgb(g as u8),
                super::srgb(b as u8),
                a as f32 / 255.0,
            ]
        };
        out.extend([
            at(d.glyph, 0, 0xffff),
            at(d.glyph, 16, 0xff),
            at(d.glyph, 24, 0xff),
        ]);
        out.extend(colour(d.fg));
        out.extend(colour(d.bg));
        out.extend([at(d.anim, 0, 0xff), at(d.anim, 8, 0xff)]);
        out.extend([at(d.anim, 16, 0xff) / 255.0, at(d.anim, 24, 0xff) / 255.0]);
        out.extend([at(d.ground, 0, 0xff), at(d.ground, 8, 0xff)]);
        out.extend([
            at(d.ground, 16, 0x7f),
            at(d.ground, 23, 1),
            at(d.ground, 24, 0xff),
        ]);
        out.extend([at(f, 0, 0xff), at(f, 8, 0xff) / 255.0, at(f, 16, 0xffff)]);
        out.extend(r.map(|w| w as f32));
        let shares = r[3].to_le_bytes().map(|b| f32::from(b) / 128.0);
        out.extend(shares);
        out.extend(l.base);
        out.extend(l.sky);
        out.extend(
            l.ease.to_le_bytes()[..3]
                .iter()
                .map(|&b| f32::from(b) / 255.0),
        );
        out.extend([
            at(s.cell, 0, 1),
            at(s.cell, 8, 0xff) / 255.0,
            at(s.cell, 16, 0xffff),
        ]);
        out.extend([
            at(s.stands, 16, 31),
            at(s.stands, 16, 96),
            at(s.stands, 23, 1),
        ]);
        out.extend([at(s.stands, 0, 0xffff), at(s.stands, 24, 0xff), m as f32]);
    }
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
    let out = buffer(
        "probe out",
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let back = buffer(
        "probe back",
        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    );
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
            if entries.is_empty() {
                continue;
            }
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

/// On a real device every accessor reads what the client sent of a cell, through the planes the
/// renderer uploads, and off each plane nothing.
#[test]
#[ignore = "draws on the GPU: see test_gpu.rs"]
fn every_accessor_reads_its_fact_on_the_gpu() {
    let Some(gpu) = crate::test_gpu::shared() else {
        return;
    };
    let mut planes = [
        Plane::new::<DrawFacts>(&gpu.device, "draw"),
        Plane::new::<u32>(&gpu.device, "flags"),
        Plane::new::<SolidFacts>(&gpu.device, "solid"),
        Plane::new::<u32>(&gpu.device, "mask"),
        Plane::new::<LightFacts>(&gpu.device, "light"),
        Plane::new::<[u32; 4]>(&gpu.device, "reach"),
    ];
    let light_facts = super::light(light().cells.as_ref().expect("cells"), 2);
    let _ = planes[0].set(&gpu, [2, 1], &draw(&cells()));
    let _ = planes[1].set(&gpu, [2, 1], &light_flags(&light()));
    let _ = planes[2].set(&gpu, [2, 1], &super::solid(&solid()));
    let _ = planes[3].set(&gpu, [2, 1], &super::mask(&mask()));
    let _ = planes[4].set(&gpu, [2, 1], &light_facts);
    let reach = light_reach(light().cells.as_ref().expect("cells"), 2);
    let _ = planes[5].set(&gpu, [2, 1], &reach);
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
    let expected = expected();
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
    let srgb_view = texture(wgpu::TextureFormat::Rgba8UnormSrgb);
    let unorm_view = texture(wgpu::TextureFormat::Rgba8Unorm);
    let entries = [
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(&srgb_view),
        },
        wgpu::BindGroupEntry {
            binding: 2,
            resource: wgpu::BindingResource::TextureView(&unorm_view),
        },
    ];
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
        format_args!(
            "sRGB decode: at most {:.5} of an 8-bit step from the hardware's\n",
            worst
        ),
    );
    assert!(worst < 0.5, "{worst} of a step from the hardware's");
}
