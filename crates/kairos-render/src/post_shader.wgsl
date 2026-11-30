struct PostUniform {
    // x = preset (0=None, 1=SwissBrutalist, 2=AnimeCel, 3=ComicHalftone)
    // y = texel_x (1.0 / width), z = texel_y (1.0 / height)
    // w = impact_frame_mode (0=None, 1=DarkSilhouette, 2=BrutalistFlash, 3=KairosFlash)
    params: vec4<f32>,
};

@group(0) @binding(0)
var scene_tex: texture_2d<f32>;

@group(0) @binding(1)
var scene_sampler: sampler;

@group(0) @binding(2)
var<uniform> u_post: PostUniform;

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOutput {
    let x = f32((vid << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vid & 2u) * 2.0 - 1.0;
    var out: VertexOutput;
    out.clip_pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = u_post.params.yz;
    let c = textureSampleLevel(scene_tex, scene_sampler, in.uv, 0.0);
    let cl = textureSampleLevel(scene_tex, scene_sampler, in.uv - vec2<f32>(texel.x, 0.0), 0.0).rgb;
    let cr = textureSampleLevel(scene_tex, scene_sampler, in.uv + vec2<f32>(texel.x, 0.0), 0.0).rgb;
    let cu = textureSampleLevel(scene_tex, scene_sampler, in.uv - vec2<f32>(0.0, texel.y), 0.0).rgb;
    let cd = textureSampleLevel(scene_tex, scene_sampler, in.uv + vec2<f32>(0.0, texel.y), 0.0).rgb;

    let edge = length(cr - cl) + length(cd - cu);
    let preset = i32(u_post.params.x + 0.5);
    var rgb = c.rgb;

    if (preset == 1) {
        // Swiss Brutalist: crisp architectural contrast + restrained edge ink + vignette
        let gray = vec3<f32>(luma(rgb));
        rgb = mix(gray, rgb, 1.08);
        rgb = smoothstep(vec3<f32>(0.03), vec3<f32>(0.96), rgb);
        let ink = smoothstep(0.18, 0.48, edge) * 0.35;
        rgb = mix(rgb, vec3<f32>(0.02, 0.03, 0.05), ink);
        let vig_d = length(in.uv - vec2<f32>(0.5, 0.5));
        rgb *= 1.0 - smoothstep(0.45, 0.92, vig_d) * 0.16;
    } else if (preset == 2) {
        // Anime Cel: vivid saturation + clean highlight lift + crisp Sobel ink
        let gray = vec3<f32>(luma(rgb));
        rgb = mix(gray, rgb, 1.24);
        rgb = pow(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.94));
        let ink = smoothstep(0.14, 0.38, edge) * 0.72;
        rgb = mix(rgb, vec3<f32>(0.03, 0.04, 0.08), ink);
    } else if (preset == 3) {
        // Comic Halftone: angled dot screen in shadow/midtone + bold dark ink line
        let y_lum = luma(rgb);
        let px = in.clip_pos.xy;
        let rot = mat2x2<f32>(vec2<f32>(0.866, 0.5), vec2<f32>(-0.5, 0.866)) * px;
        let cell = fract(rot / 5.5) - vec2<f32>(0.5, 0.5);
        let dot_r = length(cell);
        let dot_mask = step(dot_r, (1.0 - y_lum) * 0.42);
        rgb = mix(rgb * 1.06, rgb * 0.76, dot_mask * 0.65);
        let ink = smoothstep(0.12, 0.32, edge) * 0.85;
        rgb = mix(rgb, vec3<f32>(0.02, 0.02, 0.03), ink);
    }

    let impact_mode = i32(u_post.params.w + 0.5);
    if (impact_mode == 1) {
        // Dark ink silhouette flash (Swiss Brutalist hitstop invert)
        let lum = luma(rgb);
        let blk = step(0.58, lum);
        let inv_col = mix(vec3<f32>(0.02, 0.02, 0.04), vec3<f32>(0.92, 0.94, 0.98), blk * 0.25);
        let rim_edge = smoothstep(0.08, 0.28, edge);
        rgb = mix(inv_col, vec3<f32>(1.0, 1.0, 1.0), rim_edge * 0.85);
    } else if (impact_mode == 2) {
        // High-contrast brutalist impact frame (stark white/black/crimson flash)
        let lum = luma(rgb);
        let flash = step(0.32, lum);
        rgb = mix(vec3<f32>(0.03, 0.03, 0.05), vec3<f32>(0.97, 0.97, 0.95), flash);
        let slash_edge = smoothstep(0.10, 0.30, edge);
        rgb = mix(rgb, vec3<f32>(0.92, 0.16, 0.24), slash_edge * 0.72);
    } else if (impact_mode == 3) {
        // Kairos cyan/white high-contrast flash
        let lum = luma(rgb);
        let flash = step(0.34, lum);
        rgb = mix(vec3<f32>(0.02, 0.08, 0.14), vec3<f32>(0.88, 0.98, 1.0), flash);
        let arc_edge = smoothstep(0.10, 0.30, edge);
        rgb = mix(rgb, vec3<f32>(0.0, 0.88, 0.82), arc_edge * 0.75);
    }

    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
}
