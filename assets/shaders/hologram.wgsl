#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Scanline effect based on world Y position (use clip position Y as proxy)
    let scanline = step(0.5, fract(in.position.y * 0.1 + t * 0.5));
    let flicker = 0.6 + 0.4 * sin(t * 7.3);
    let color = vec3<f32>(0.1, 0.7, 1.0);
    return vec4<f32>(color, (0.4 + 0.3 * scanline) * flicker);
}
