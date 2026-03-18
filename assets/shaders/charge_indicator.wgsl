#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::globals

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time;
    let pulse = 0.5 + 0.5 * sin(t * 3.14159265 * 2.0);
    let color = vec3<f32>(0.2, 0.6, 1.0);
    return vec4<f32>(color, (0.5 + 0.4 * pulse) * 0.85);
}
