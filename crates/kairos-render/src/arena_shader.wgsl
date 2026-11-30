struct CameraUniform {
    view_proj: mat4x4<f32>,
    camera_eye: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> u_camera: CameraUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    // x = kind (0.0 floor, 1.0 curb/pylon, 2.0 contact shadow)
    // y = edge distance in meters for floor (>= 0 inside, < 0 outer apron)
    @location(3) kind_dist: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) color: vec4<f32>,
    @location(3) kind_dist: vec2<f32>,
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
    var out: VertexOutput;
    out.clip_pos = u_camera.view_proj * vec4<f32>(in.pos, 1.0);
    out.world_pos = in.pos;
    out.world_normal = in.normal;
    out.color = in.color;
    out.kind_dist = in.kind_dist;
    return out;
}

fn grid_line_factor(coord: vec2<f32>, spacing: f32, width_px: f32) -> f32 {
    let scaled = coord / spacing;
    let deriv = max(fwidth(scaled), vec2<f32>(1e-4));
    let grid = abs(fract(scaled - 0.5) - 0.5) / deriv;
    let line_dist = min(grid.x, grid.y);
    return 1.0 - clamp(line_dist / width_px, 0.0, 1.0);
}

fn ring_factor(radius: f32, target_r: f32, width_m: f32) -> f32 {
    let fw = max(fwidth(radius), 0.015);
    let d = abs(radius - target_r);
    return 1.0 - smoothstep(width_m, width_m + fw * 1.4, d);
}

@fragment
fn fs_arena(in: VertexOutput) -> @location(0) vec4<f32> {
    let dist_to_cam = length(in.world_pos - u_camera.camera_eye.xyz);
    let kind = in.kind_dist.x;

    var rgb: vec3<f32>;
    if (kind < 0.5) {
        let xz = in.world_pos.xz;
        let edge_dist = in.kind_dist.y;
        let radial_dist = length(xz);

        if (edge_dist >= 0.0) {
            // Architectural dark slate concrete with crisp Swiss-Brutalist markings
            let minor_grid = grid_line_factor(xz, 1.0, 1.15);
            let major_grid = grid_line_factor(xz, 3.0, 1.55);
            let fw_xz = max(fwidth(xz), vec2<f32>(0.012));
            let axis_x = 1.0 - smoothstep(0.014, 0.014 + fw_xz.y * 1.3, abs(xz.y));
            let axis_z = 1.0 - smoothstep(0.014, 0.014 + fw_xz.x * 1.3, abs(xz.x));
            let cardinal = max(axis_x, axis_z) * 0.55;

            let rings = max(
                ring_factor(radial_dist, 3.0, 0.022),
                max(
                    ring_factor(radial_dist, 6.0, 0.026),
                    ring_factor(radial_dist, 9.0, 0.026)
                )
            );

            // Soft architectural radial tonal variation across floor slab
            let slab_grad = mix(vec3<f32>(0.088, 0.104, 0.134), vec3<f32>(0.062, 0.074, 0.098), clamp(radial_dist / 10.5, 0.0, 1.0));
            rgb = mix(slab_grad, vec3<f32>(0.145, 0.172, 0.218), minor_grid * 0.42);
            rgb = mix(rgb, vec3<f32>(0.245, 0.285, 0.345), major_grid * 0.55);
            rgb = mix(rgb, vec3<f32>(0.36, 0.42, 0.50), max(cardinal, rings * 0.72));

            // Perimeter danger gradient tinted by the sector's EdgeProp color
            let warn = (1.0 - smoothstep(0.0, 0.85, edge_dist)) * 0.42;
            rgb = mix(rgb, in.color.rgb, warn);
        } else {
            // Outer architectural void apron outside fighting platform
            let apron_grid = grid_line_factor(xz, 2.0, 1.0);
            let apron_base = vec3<f32>(0.028, 0.033, 0.044);
            rgb = mix(apron_base, vec3<f32>(0.055, 0.064, 0.084), apron_grid * 0.35);
        }
    } else {
        // Perimeter curbs & corner pylons: dither near camera so they never block view
        if (dist_to_cam < 2.1) {
            let fade = clamp((dist_to_cam - 0.75) / 1.35, 0.0, 1.0);
            if (fade < bayer4x4(in.clip_pos.xy)) {
                discard;
            }
        }
        let n = select(vec3<f32>(0.0, 1.0, 0.0), normalize(in.world_normal), dot(in.world_normal, in.world_normal) > 1e-6);
        let key_dir = normalize(vec3<f32>(0.45, 0.85, 0.35));
        let ndotl = clamp(dot(n, key_dir) * 0.5 + 0.5, 0.0, 1.0);
        let cel = mix(0.46, 1.04, smoothstep(0.38, 0.54, ndotl));
        rgb = in.color.rgb * cel;
    }

    // Horizon atmospheric fog toward background clear color
    let fog = clamp(1.0 - exp(-max(dist_to_cam - 12.0, 0.0) * 0.052), 0.0, 0.94);
    let fog_color = vec3<f32>(0.05, 0.06, 0.09);
    rgb = mix(rgb, fog_color, fog);
    return vec4<f32>(rgb, 1.0);
}

@fragment
fn fs_shadow(in: VertexOutput) -> @location(0) vec4<f32> {
    // Contact shadow quad packs local UV [-1, 1]^2 into normal.xz
    let r = length(in.world_normal.xz);
    if (r >= 1.0) {
        discard;
    }
    let falloff = 1.0 - smoothstep(0.20, 1.0, r);
    return vec4<f32>(in.color.rgb, falloff * in.color.a);
}
