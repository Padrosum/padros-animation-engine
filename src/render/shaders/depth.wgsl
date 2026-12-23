override LOCAL: bool = false;
@vertex fn vs_depth(@location(0) pos: vec3f, @location(3) kind: f32) -> @builtin(position) vec4f {
    // Dış çizgi kabuğu gölge düşürmez.
    if i32(kind) == 3 { return vec4f(0., 0., 2., 1.); }
    if LOCAL { return g.local_sun * vec4f(pos, 1.); }
    return g.solar * vec4f(pos, 1.);
}
