#import bevy_pbr::forward_io::VertexOutput

// params.x = elapsed time (updated each frame for animation)
@group(2) @binding(0) var<uniform> params: vec4<f32>;

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318530;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    // UV is (0,0)-(1,1) with center at (0.5,0.5) on the cylinder top cap
    let uv = in.uv * 2.0 - vec2<f32>(1.0, 1.0);
    let r = length(uv);

    // Discard outside the disc
    if r > 1.02 {
        discard;
    }

    let theta = atan2(uv.y, uv.x);
    let t = params.x;
    var brightness = 0.0;

    // Animated dashed outer ring
    let num_dashes = 18.0;
    let dash_phase = (theta / TAU + t * 0.08) * num_dashes;
    let dash = step(0.45, fract(dash_phase));
    let outer_ring = smoothstep(0.88, 0.92, r) * smoothstep(1.0, 0.96, r);
    brightness += dash * outer_ring * 1.5;

    // Solid inner accent ring
    let inner_ring = smoothstep(0.80, 0.82, r) * smoothstep(0.86, 0.84, r);
    brightness += inner_ring * 0.6;

    // Circuit grid lines inside inner ring
    let inside = smoothstep(0.82, 0.78, r);
    let scale = 4.5;
    let lx = 1.0 - smoothstep(0.015, 0.04, abs(fract(uv.x * scale + 0.5) - 0.5));
    let ly = 1.0 - smoothstep(0.015, 0.04, abs(fract(uv.y * scale + 0.5) - 0.5));
    brightness += (lx + ly) * inside * 0.2;

    // Subtle fill glow
    brightness += max(0.0, 0.85 - r) * 0.06;

    brightness = clamp(brightness, 0.0, 1.0);
    let gold = vec3<f32>(1.0, 0.78, 0.05);
    return vec4<f32>(gold, brightness * 0.95);
}
