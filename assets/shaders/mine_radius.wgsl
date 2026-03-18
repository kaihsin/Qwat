#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Rapid danger pulse at 8 Hz
    let pulse = 0.5 + 0.5 * sin(t * 8.0 * 3.14159265);
    let red = vec3<f32>(1.0, 0.08 + pulse * 0.15, 0.0);
    return vec4<f32>(red, (0.6 + 0.35 * pulse) * 0.9);
}
