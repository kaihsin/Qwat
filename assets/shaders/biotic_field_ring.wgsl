#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    // Gentle pulse at 2 Hz
    let pulse = 0.65 + 0.35 * sin(t * 2.0 * 3.14159);
    // Gold-green colour
    let color = vec3<f32>(0.45, 1.0, 0.15);
    return vec4<f32>(color, pulse * 0.9);
}
