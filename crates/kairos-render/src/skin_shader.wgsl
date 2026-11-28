struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_eye: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u_camera: CameraUniform;

struct SkinUniform {
    model: mat4x4<f32>,
    base_color: vec4<f32>,
    joints: array<mat4x4<f32>, 64>,
};

@group(1) @binding(0)
var<uniform> u_skin: SkinUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) joints: vec4<u32>,
    @location(3) weights: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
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

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let w_sum = in.weights.x + in.weights.y + in.weights.z + in.weights.w;
    var skin_mat = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0),
    );
    if (w_sum > 0.0001) {
        skin_mat =
            u_skin.joints[min(in.joints.x, 63u)] * in.weights.x +
            u_skin.joints[min(in.joints.y, 63u)] * in.weights.y +
            u_skin.joints[min(in.joints.z, 63u)] * in.weights.z +
            u_skin.joints[min(in.joints.w, 63u)] * in.weights.w;
    }

    let world_p = u_skin.model * (skin_mat * vec4<f32>(in.pos, 1.0));
    let world_n = normalize((u_skin.model * (skin_mat * vec4<f32>(in.normal, 0.0))).xyz);

    var out: VertexOutput;
    out.clip_pos = u_camera.view_proj * world_p;
    out.world_normal = world_n;
    out.world_pos = world_p.xyz;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // 4x4 Bayer ordered dithering when camera gets very close to obstacles/fighters.
    let dist_to_cam = length(in.world_pos - u_camera.camera_eye.xyz);
    if (dist_to_cam < 2.2) {
        let fade = clamp((dist_to_cam - 0.85) / 1.35, 0.0, 1.0);
        if (fade < bayer4x4(in.clip_pos.xy)) {
            discard;
        }
    }

    let n = normalize(in.world_normal);
    let key_dir = normalize(vec3<f32>(0.45, 0.85, 0.35));
    let fill_dir = normalize(vec3<f32>(-0.55, 0.35, -0.45));
    let key_diff = max(dot(n, key_dir), 0.0);
    let fill_diff = max(dot(n, fill_dir), 0.0) * 0.25;
    let lit = 0.28 + key_diff * 0.68 + fill_diff;
    return vec4<f32>(u_skin.base_color.rgb * lit, u_skin.base_color.a);
}
