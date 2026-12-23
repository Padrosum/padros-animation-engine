@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var lin: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.), uv);
}
@fragment fn fs(i: Out) -> @location(0) vec4f { return textureSampleLevel(tex, lin, i.uv, 0.); }
