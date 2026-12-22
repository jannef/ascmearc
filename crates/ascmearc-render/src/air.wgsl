// The air over what the map's light lights, joined before the console and the free glyphs, whose
// `params` hold its look (`air_dim`, `air_color`, `air_glow`).

// A lit colour seen through `air` of the air, top-down: what lies in it dimmed by the
// air's transmittance, and the air's own glow added over it, the point lights' light reaching
// the pixel (`sources_at`: their colour, flicker, falloff, and shadows; never the sun's, the
// moons', or the ambient, so a lit day stays clear) scattered back by it, eased toward its
// most by its brightest channel (`p / (1 + max p)`, the hue kept) so the air on a fire or a
// lamp's own cell glows without burning white.
fn through_air(color: vec3<f32>, air: f32, points: vec3<f32>) -> vec3<f32> {
    let scattered = points / (1.0 + max(points.r, max(points.g, points.b)));
    return color * exp(-params.air_dim * air) + params.air_color.rgb * scattered * (params.air_glow * air);
}
