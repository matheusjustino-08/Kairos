struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_eye: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u_camera: CameraUniform;

struct SkinUniform {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    // xyz = outline RGB, w = outline thickness in world units
    outline_params: vec4<f32>,
    // x = cel_bands, y = cel_smoothness, z = rim_strength, w = shadow_intensity
    cel_params: vec4<f32>,
    joints: array<mat4x4<f32>, 64>,
};

@group(1) @binding(0)
var<uniform> u_skin: SkinUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) joints: vec4<u32>,
    @location(3) weights: vec4<f32>,
    @location(4) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) color: vec4<f32>,
};

fn bayer4x4(frag_xy: vec2<f32>) -> f32 {
    let x = i32(floor(frag_xy.x)) & 3;
    let y = i32(floor(frag_xy.y)) & 3;
    let idx = y * 4 + x;
    var threshold = 0.0;
    switch idx {
        case 0:  { threshold =  0.0; }
        case 1:  { threshold =  8.0; }
        case 2:  { threshold =  2.0; }
        case 3:  { threshold = 10.0; }
        case 4:  { threshold = 12.0; }
        case 5:  { threshold =  4.0; }
        case 6:  { threshold = 14.0; }
        case 7:  { threshold =  6.0; }
        case 8:  { threshold =  3.0; }
        case 9:  { threshold = 11.0; }
        case 10: { threshold =  1.0; }
        case 11: { threshold =  9.0; }
        case 12: { threshold = 15.0; }
        case 13: { threshold =  7.0; }
        case 14: { threshold = 13.0; }
        default: { threshold =  5.0; }
    }
    return (threshold + 0.5) / 16.0;
}

fn compute_skin_mat(in: VertexInput) -> mat4x4<f32> {
    let w_sum = in.weights.x + in.weights.y + in.weights.z + in.weights.w;
    if (w_sum > 0.0001) {
        return
            u_skin.joints[min(in.joints.x, 63u)] * in.weights.x +
            u_skin.joints[min(in.joints.y, 63u)] * in.weights.y +
            u_skin.joints[min(in.joints.z, 63u)] * in.weights.z +
            u_skin.joints[min(in.joints.w, 63u)] * in.weights.w;
    }
    return mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
}

fn safe_world_normal(skin_mat: mat4x4<f32>, local_normal: vec3<f32>) -> vec3<f32> {
    let raw_n = (u_skin.model * (skin_mat * vec4<f32>(local_normal, 0.0))).xyz;
    return select(vec3<f32>(0.0, 1.0, 0.0), normalize(raw_n), dot(raw_n, raw_n) > 1e-8);
}

fn close_camera_dither_discard(world_pos: vec3<f32>, clip_xy: vec2<f32>) {
    // 4x4 Bayer ordered dithering when camera gets very close to obstacles/fighters.
    let dist_to_cam = length(world_pos - u_camera.camera_eye.xyz);
    if (dist_to_cam < 2.2) {
        let fade = clamp((dist_to_cam - 0.85) / 1.35, 0.0, 1.0);
        if (fade < bayer4x4(clip_xy)) {
            discard;
        }
    }
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let skin_mat = compute_skin_mat(in);
    let world_p = u_skin.model * (skin_mat * vec4<f32>(in.pos, 1.0));
    let world_n = safe_world_normal(skin_mat, in.normal);

    var out: VertexOutput;
    out.clip_pos = u_camera.view_proj * world_p;
    out.world_normal = world_n;
    out.world_pos = world_p.xyz;
    out.color = in.color;
    return out;
}

@vertex
fn vs_outline(in: VertexInput) -> VertexOutput {
    let skin_mat = compute_skin_mat(in);
    let world_p = u_skin.model * (skin_mat * vec4<f32>(in.pos, 1.0));
    let world_n = safe_world_normal(skin_mat, in.normal);
    let extruded = vec4<f32>(world_p.xyz + world_n * u_skin.outline_params.w, 1.0);

    var out: VertexOutput;
    out.clip_pos = u_camera.view_proj * extruded;
    out.world_normal = world_n;
    out.world_pos = extruded.xyz;
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    close_camera_dither_discard(in.world_pos, in.clip_pos.xy);

    let n = normalize(in.world_normal);
    let view_vec = u_camera.camera_eye.xyz - in.world_pos;
    let view_dir = select(vec3<f32>(0.0, 0.0, 1.0), normalize(view_vec), dot(view_vec, view_vec) > 1e-8);

    let key_dir = normalize(vec3<f32>(0.45, 0.85, 0.35));
    let fill_dir = normalize(vec3<f32>(-0.55, 0.35, -0.45));
    let key_ndotl = clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0);
    let fill_diff = max(dot(n, fill_dir), 0.0) * 0.16;

    // Multi-band Cel-Shading with configurable smoothness edge
    let bands = max(u_skin.cel_params.x, 2.0);
    let cel_smooth = clamp(u_skin.cel_params.y, 0.002, 0.5);
    let shadow_intensity = clamp(u_skin.cel_params.w, 0.0, 1.0);
    let rim_strength = clamp(u_skin.cel_params.z, 0.0, 1.0);

    let scaled = key_ndotl * (bands - 1.0);
    let band_idx = floor(scaled);
    let band_frac = fract(scaled);
    let cel_step = (band_idx + smoothstep(0.5 - cel_smooth, 0.5 + cel_smooth, band_frac)) / (bands - 1.0);

    let shadow_floor = 1.0 - shadow_intensity * 0.78;
    let cel_lit = mix(shadow_floor, 1.05, cel_step) + fill_diff;

    let fresnel = pow(1.0 - max(dot(n, view_dir), 0.0), 3.0);
    let rim = smoothstep(0.35, 0.78, fresnel) * rim_strength * (0.35 + cel_step * 0.65);

    let albedo = mix(in.color.rgb * u_skin.base_color.rgb, u_skin.base_color.rgb, u_skin.base_color.a);
    let final_rgb = albedo * cel_lit + vec3<f32>(rim);
    return vec4<f32>(final_rgb, 1.0);
}

@fragment
fn fs_outline(in: VertexOutput) -> @location(0) vec4<f32> {
    close_camera_dither_discard(in.world_pos, in.clip_pos.xy);
    return vec4<f32>(u_skin.outline_params.rgb, 1.0);
}
