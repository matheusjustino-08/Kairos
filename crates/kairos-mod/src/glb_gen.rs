use std::f32::consts::FRAC_PI_2;

struct GlbBuilder {
    bin: Vec<u8>,
    buffer_views: Vec<serde_json::Value>,
    accessors: Vec<serde_json::Value>,
}

impl GlbBuilder {
    fn new() -> Self {
        Self {
            bin: Vec::new(),
            buffer_views: Vec::new(),
            accessors: Vec::new(),
        }
    }

    fn push_bytes(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let idx = self.buffer_views.len();
        let mut obj = serde_json::json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        });
        if let Some(t) = target {
            obj["target"] = serde_json::json!(t);
        }
        self.buffer_views.push(obj);
        idx
    }

    fn push_accessor(
        &mut self,
        bytes: &[u8],
        target: Option<u32>,
        component_type: u32,
        count: usize,
        acc_type: &str,
        min_max: Option<([f32; 3], [f32; 3])>,
    ) -> usize {
        let bv = self.push_bytes(bytes, target);
        let acc = self.accessors.len();
        let mut val = serde_json::json!({
            "bufferView": bv,
            "componentType": component_type,
            "count": count,
            "type": acc_type,
        });
        if let Some((min_v, max_v)) = min_max {
            val["min"] = serde_json::json!(min_v);
            val["max"] = serde_json::json!(max_v);
        }
        self.accessors.push(val);
        acc
    }

    fn push_time_acc(&mut self, times: &[f32]) -> usize {
        let bytes = flatten_scalars(times);
        let bv = self.push_bytes(&bytes, None);
        let acc = self.accessors.len();
        self.accessors.push(serde_json::json!({
            "bufferView": bv,
            "componentType": 5126,
            "count": times.len(),
            "type": "SCALAR",
            "min": [times[0]],
            "max": [*times.last().unwrap_or(&times[0])],
        }));
        acc
    }

    fn push_vec3_acc(&mut self, vals: &[[f32; 3]]) -> usize {
        let bytes = flatten_f32(vals);
        self.push_accessor(&bytes, None, 5126, vals.len(), "VEC3", None)
    }

    fn push_quat_acc(&mut self, vals: &[[f32; 4]]) -> usize {
        let bytes = flatten_f32_vec4(vals);
        self.push_accessor(&bytes, None, 5126, vals.len(), "VEC4", None)
    }
}

/// Visual & animation preset for generated procedural `.glb` fighters.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum HumanoidStyle {
    Balanced,
    Rushdown,
}

/// Generates a deterministic articulated glTF 2.0 binary (`.glb`) fighter mesh
/// with a 10-bone skeleton and 60Hz animations (`idle`, `run`, `jump`, `dash`,
/// `guard`, `dodge`, `hitstun`, `blockstun`, `guard_break`, and Core Pack moves).
pub fn generate_base_humanoid_glb() -> Vec<u8> {
    generate_styled_humanoid_glb(HumanoidStyle::Balanced)
}

pub fn generate_styled_humanoid_glb(style: HumanoidStyle) -> Vec<u8> {
    let mut b = GlbBuilder::new();

    // Build stylized humanoid geometry attached to joints 1..=9 (joint 0 is Root).
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut joints: Vec<[u16; 4]> = Vec::new();
    let mut weights: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u16> = Vec::new();

    // Joint bind-pose world positions (local +X = forward, +Y = up, +Z = right)
    let joint_bind_positions: [[f32; 3]; 10] = [
        [0.00, 0.00, 0.00], // 0: Root
        [0.00, 0.90, 0.00], // 1: Pelvis
        [0.00, 1.15, 0.00], // 2: Spine
        [0.00, 1.60, 0.00], // 3: Head
        [0.00, 1.45, -0.26], // 4: ArmL
        [0.00, 1.17, -0.26], // 5: ForearmL
        [0.00, 1.45, 0.26],  // 6: ArmR
        [0.00, 1.17, 0.26],  // 7: ForearmR
        [0.00, 0.80, -0.14], // 8: LegL
        [0.00, 0.80, 0.14],  // 9: LegR
    ];

    let mut append_box = |center: [f32; 3], half: [f32; 3], joint: u16| {
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            // +X
            ([1.0, 0.0, 0.0], [[1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]]),
            // -X
            ([-1.0, 0.0, 0.0], [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [-1.0, 1.0, -1.0], [-1.0, -1.0, -1.0]]),
            // +Y
            ([0.0, 1.0, 0.0], [[-1.0, 1.0, -1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, -1.0]]),
            // -Y
            ([0.0, -1.0, 0.0], [[-1.0, -1.0, 1.0], [-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0]]),
            // +Z
            ([0.0, 0.0, 1.0], [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]]),
            // -Z
            ([0.0, 0.0, -1.0], [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]]),
        ];
        for (n, corners) in faces {
            let base = positions.len() as u16;
            for c in corners {
                positions.push([
                    center[0] + c[0] * half[0],
                    center[1] + c[1] * half[1],
                    center[2] + c[2] * half[2],
                ]);
                normals.push(n);
                joints.push([joint, 0, 0, 0]);
                weights.push([1.0, 0.0, 0.0, 0.0]);
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    };

    let width_scale = match style {
        HumanoidStyle::Balanced => 1.0_f32,
        HumanoidStyle::Rushdown => 0.86_f32,
    };

    // Torso, Pelvis, Head
    append_box([0.0, 0.96, 0.0], [0.14 * width_scale, 0.14, 0.18 * width_scale], 1);
    append_box([0.0, 1.32, 0.0], [0.16 * width_scale, 0.22, 0.21 * width_scale], 2);
    append_box([0.02, 1.66, 0.0], [0.12, 0.13, 0.11], 3);
    // Arms (Left = 4,5; Right = 6,7)
    append_box([0.0, 1.31, -0.26], [0.06 * width_scale, 0.14, 0.06 * width_scale], 4);
    append_box([0.02, 1.04, -0.26], [0.06, 0.15, 0.06], 5);
    append_box([0.0, 1.31, 0.26], [0.06 * width_scale, 0.14, 0.06 * width_scale], 6);
    append_box([0.02, 1.04, 0.26], [0.07, 0.15, 0.07], 7);
    // Legs (Left = 8; Right = 9)
    append_box([0.0, 0.42, -0.14], [0.09 * width_scale, 0.42, 0.08 * width_scale], 8);
    append_box([0.0, 0.42, 0.14], [0.09 * width_scale, 0.42, 0.08 * width_scale], 9);

    let mut min_pos = [f32::MAX; 3];
    let mut max_pos = [f32::MIN; 3];
    for p in &positions {
        for i in 0..3 {
            min_pos[i] = min_pos[i].min(p[i]);
            max_pos[i] = max_pos[i].max(p[i]);
        }
    }

    // Serialize mesh attribute buffers
    let pos_bytes = flatten_f32(&positions);
    let pos_acc = b.push_accessor(
        &pos_bytes,
        Some(34962),
        5126,
        positions.len(),
        "VEC3",
        Some((min_pos, max_pos)),
    );

    let norm_bytes = flatten_f32(&normals);
    let norm_acc = b.push_accessor(&norm_bytes, Some(34962), 5126, normals.len(), "VEC3", None);

    let jnt_bytes = flatten_u16_vec4(&joints);
    let jnt_acc = b.push_accessor(&jnt_bytes, Some(34962), 5123, joints.len(), "VEC4", None);

    let wgt_bytes = flatten_f32_vec4(&weights);
    let wgt_acc = b.push_accessor(&wgt_bytes, Some(34962), 5126, weights.len(), "VEC4", None);

    let idx_bytes = flatten_u16(&indices);
    let idx_acc = b.push_accessor(&idx_bytes, Some(34963), 5123, indices.len(), "SCALAR", None);

    // Inverse bind matrices for the 10 joints
    let mut ibm_bytes = Vec::with_capacity(10 * 16 * 4);
    for bp in &joint_bind_positions {
        let mat: [f32; 16] = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            -bp[0], -bp[1], -bp[2], 1.0,
        ];
        for v in mat {
            ibm_bytes.extend_from_slice(&v.to_le_bytes());
        }
    }
    let ibm_acc = b.push_accessor(&ibm_bytes, None, 5126, 10, "MAT4", None);

    // Animations
    let q_id = [0.0, 0.0, 0.0, 1.0];
    let q_guard_arm = quat_z(0.55);
    let q_guard_forearm = quat_z(0.95);
    let q_punch_arm = quat_z(FRAC_PI_2);
    let q_punch_forearm = quat_z(0.05);
    let q_hit_spine = quat_z(-0.38);

    let mut animations = Vec::new();

    // 1. idle
    {
        let t_acc = b.push_time_acc(&[0.0, 0.5, 1.0]);
        let r_arm_acc = b.push_quat_acc(&[q_guard_arm, quat_z(0.62), q_guard_arm]);
        let r_fore_acc = b.push_quat_acc(&[q_guard_forearm, quat_z(1.02), q_guard_forearm]);
        let l_arm_acc = b.push_quat_acc(&[quat_z(0.45), quat_z(0.52), quat_z(0.45)]);
        animations.push(serde_json::json!({
            "name": "idle",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": r_arm_acc },
                { "input": t_acc, "interpolation": "LINEAR", "output": r_fore_acc },
                { "input": t_acc, "interpolation": "LINEAR", "output": l_arm_acc },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 7, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 2. run
    {
        let t_acc = b.push_time_acc(&[0.0, 0.20, 0.40]);
        let leg_l = b.push_quat_acc(&[quat_z(0.50), quat_z(-0.50), quat_z(0.50)]);
        let leg_r = b.push_quat_acc(&[quat_z(-0.50), quat_z(0.50), quat_z(-0.50)]);
        let spine = b.push_quat_acc(&[quat_z(-0.22), quat_z(-0.25), quat_z(-0.22)]);
        animations.push(serde_json::json!({
            "name": "run",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": leg_l },
                { "input": t_acc, "interpolation": "LINEAR", "output": leg_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 8, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 9, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 2, "path": "rotation" } },
            ],
        }));
    }

    // 3. jump
    {
        let t_acc = b.push_time_acc(&[0.0, 0.25]);
        let leg_l = b.push_quat_acc(&[quat_z(0.35), quat_z(0.20)]);
        let leg_r = b.push_quat_acc(&[quat_z(-0.15), quat_z(-0.30)]);
        animations.push(serde_json::json!({
            "name": "jump",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": leg_l },
                { "input": t_acc, "interpolation": "LINEAR", "output": leg_r },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 8, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 9, "path": "rotation" } },
            ],
        }));
    }

    // 4. dash
    {
        let t_acc = b.push_time_acc(&[0.0, 0.20]);
        let spine = b.push_quat_acc(&[quat_z(-0.48), quat_z(-0.48)]);
        let arm_r = b.push_quat_acc(&[quat_z(-0.70), quat_z(-0.70)]);
        let arm_l = b.push_quat_acc(&[quat_z(-0.70), quat_z(-0.70)]);
        animations.push(serde_json::json!({
            "name": "dash",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 2, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 5. guard
    {
        let t_acc = b.push_time_acc(&[0.0, 0.20]);
        let arm_r = b.push_quat_acc(&[quat_z(1.25), quat_z(1.25)]);
        let arm_l = b.push_quat_acc(&[quat_z(1.15), quat_z(1.15)]);
        animations.push(serde_json::json!({
            "name": "guard",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 6. dodge
    {
        let t_acc = b.push_time_acc(&[0.0, 0.15, 0.30]);
        let spine = b.push_quat_acc(&[q_id, quat_x(0.32), q_id]);
        animations.push(serde_json::json!({
            "name": "dodge",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 2, "path": "rotation" } },
            ],
        }));
    }

    // 7. jab (22 frames at 60Hz -> 0.0 .. 21/60s, Root Motion lunge +0.18m during startup)
    {
        let t0 = 0.0_f32;
        let t_active = 7.0_f32 / 60.0;
        let t_active_end = 10.0_f32 / 60.0;
        let t_end = 21.0_f32 / 60.0;
        let t_acc = b.push_time_acc(&[t0, t_active, t_active_end, t_end]);
        let root_trans = b.push_vec3_acc(&[
            [0.0, 0.0, 0.0],
            [0.18, 0.0, 0.0],
            [0.18, 0.0, 0.0],
            [0.18, 0.0, 0.0],
        ]);
        let arm_r = b.push_quat_acc(&[q_guard_arm, q_punch_arm, q_punch_arm, q_guard_arm]);
        let fore_r = b.push_quat_acc(&[q_guard_forearm, q_punch_forearm, q_punch_forearm, q_guard_forearm]);
        let spine = b.push_quat_acc(&[q_id, quat_y(-0.22), quat_y(-0.22), q_id]);
        animations.push(serde_json::json!({
            "name": "jab",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": root_trans },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": fore_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 7, "path": "rotation" } },
                { "sampler": 3, "target": { "node": 2, "path": "rotation" } },
            ],
        }));
    }

    // 8. energy_blast (26 frames at 60Hz -> double-palm thrust)
    {
        let t_acc = b.push_time_acc(&[0.0, 10.0 / 60.0, 25.0 / 60.0]);
        let root_trans = b.push_vec3_acc(&[[0.0, 0.0, 0.0], [-0.04, 0.0, 0.0], [0.0, 0.0, 0.0]]);
        let arm_r = b.push_quat_acc(&[q_guard_arm, q_punch_arm, q_guard_arm]);
        let arm_l = b.push_quat_acc(&[q_guard_arm, q_punch_arm, q_guard_arm]);
        animations.push(serde_json::json!({
            "name": "energy_blast",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": root_trans },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 9. hitstun
    {
        let t_acc = b.push_time_acc(&[0.0, 0.20]);
        let spine = b.push_quat_acc(&[q_hit_spine, q_hit_spine]);
        animations.push(serde_json::json!({
            "name": "hitstun",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 2, "path": "rotation" } },
            ],
        }));
    }

    // 10. blockstun
    {
        let t_acc = b.push_time_acc(&[0.0, 0.20]);
        let arm_r = b.push_quat_acc(&[quat_z(1.2), quat_z(1.2)]);
        let arm_l = b.push_quat_acc(&[quat_z(1.1), quat_z(1.1)]);
        animations.push(serde_json::json!({
            "name": "blockstun",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 11. guard_break
    {
        let t_acc = b.push_time_acc(&[0.0, 0.25]);
        let spine = b.push_quat_acc(&[quat_z(-0.55), quat_z(-0.55)]);
        let arm_r = b.push_quat_acc(&[quat_z(-0.45), quat_z(-0.45)]);
        let arm_l = b.push_quat_acc(&[quat_z(-0.45), quat_z(-0.45)]);
        animations.push(serde_json::json!({
            "name": "guard_break",
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 2, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 4, "path": "rotation" } },
            ],
        }));
    }

    // 12.. Additional Core Pack & Template move clips with 60Hz Root Motion
    let extra_moves: &[(&str, f32, f32, f32)] = &[
        ("cross_slash", 6.0 / 60.0, 19.0 / 60.0, 0.22),
        ("air_kick", 6.0 / 60.0, 20.0 / 60.0, 0.08),
        ("dash_lunge", 6.0 / 60.0, 22.0 / 60.0, 0.36),
        ("guard_crusher", 14.0 / 60.0, 32.0 / 60.0, 0.26),
        ("cyclone_combo", 5.0 / 60.0, 18.0 / 60.0, 0.28),
        ("air_dive", 5.0 / 60.0, 19.0 / 60.0, 0.14),
        ("flash_dash_strike", 5.0 / 60.0, 20.0 / 60.0, 0.44),
        ("shatter_palm", 12.0 / 60.0, 29.0 / 60.0, 0.24),
        ("wind_kunai", 8.0 / 60.0, 20.0 / 60.0, -0.02),
        ("air_strike", 6.0 / 60.0, 20.0 / 60.0, 0.10),
        ("dash_strike", 6.0 / 60.0, 22.0 / 60.0, 0.30),
        ("guard_break_strike", 13.0 / 60.0, 30.0 / 60.0, 0.22),
        ("energy_orb", 9.0 / 60.0, 24.0 / 60.0, -0.03),
    ];
    for &(clip_name, t_act, t_end, lunge_x) in extra_moves {
        let t_acc = b.push_time_acc(&[0.0, t_act, t_end]);
        let root_trans = b.push_vec3_acc(&[[0.0, 0.0, 0.0], [lunge_x, 0.0, 0.0], [lunge_x, 0.0, 0.0]]);
        let arm_r = b.push_quat_acc(&[q_guard_arm, q_punch_arm, q_guard_arm]);
        let arm_l = b.push_quat_acc(&[q_guard_arm, quat_z(1.1), q_guard_arm]);
        let spine = b.push_quat_acc(&[q_id, quat_y(-0.30), q_id]);
        animations.push(serde_json::json!({
            "name": clip_name,
            "samplers": [
                { "input": t_acc, "interpolation": "LINEAR", "output": root_trans },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_r },
                { "input": t_acc, "interpolation": "LINEAR", "output": arm_l },
                { "input": t_acc, "interpolation": "LINEAR", "output": spine },
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 0, "path": "translation" } },
                { "sampler": 1, "target": { "node": 6, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 4, "path": "rotation" } },
                { "sampler": 3, "target": { "node": 2, "path": "rotation" } },
            ],
        }));
    }

    while !b.bin.len().is_multiple_of(4) {
        b.bin.push(0);
    }

    let nodes = serde_json::json!([
        { "name": "Root", "translation": [0.0, 0.0, 0.0], "children": [1] },
        { "name": "Pelvis", "translation": [0.0, 0.90, 0.0], "children": [2, 8, 9] },
        { "name": "Spine", "translation": [0.0, 0.25, 0.0], "children": [3, 4, 6] },
        { "name": "Head", "translation": [0.0, 0.45, 0.0] },
        { "name": "ArmL", "translation": [0.0, 0.30, -0.26], "children": [5] },
        { "name": "ForearmL", "translation": [0.0, -0.28, 0.0] },
        { "name": "ArmR", "translation": [0.0, 0.30, 0.26], "children": [7] },
        { "name": "ForearmR", "translation": [0.0, -0.28, 0.0] },
        { "name": "LegL", "translation": [0.0, -0.10, -0.14] },
        { "name": "LegR", "translation": [0.0, -0.10, 0.14] },
        { "name": "FighterMesh", "mesh": 0, "skin": 0 }
    ]);

    let gltf_json = serde_json::json!({
        "asset": {
            "version": "2.0",
            "generator": "kairos-mod glb_gen"
        },
        "scene": 0,
        "scenes": [{ "nodes": [0, 10] }],
        "nodes": nodes,
        "skins": [{
            "name": "HumanoidRig",
            "skeleton": 0,
            "joints": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
            "inverseBindMatrices": ibm_acc,
        }],
        "meshes": [{
            "name": "KuroMesh",
            "primitives": [{
                "attributes": {
                    "POSITION": pos_acc,
                    "NORMAL": norm_acc,
                    "JOINTS_0": jnt_acc,
                    "WEIGHTS_0": wgt_acc,
                },
                "indices": idx_acc,
                "mode": 4
            }]
        }],
        "animations": animations,
        "buffers": [{ "byteLength": b.bin.len() }],
        "bufferViews": b.buffer_views,
        "accessors": b.accessors,
    });

    let mut json_bytes = serde_json::to_vec(&gltf_json).expect("valid glTF JSON");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(0x20);
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + b.bin.len();
    let mut glb = Vec::with_capacity(total_len);
    // GLB header
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    // JSON chunk
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json_bytes);
    // BIN chunk
    glb.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(&b.bin);
    glb
}

fn quat_x(rad: f32) -> [f32; 4] {
    let h = rad * 0.5;
    [h.sin(), 0.0, 0.0, h.cos()]
}

fn quat_y(rad: f32) -> [f32; 4] {
    let h = rad * 0.5;
    [0.0, h.sin(), 0.0, h.cos()]
}

fn quat_z(rad: f32) -> [f32; 4] {
    let h = rad * 0.5;
    [0.0, 0.0, h.sin(), h.cos()]
}

fn flatten_scalars(vals: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 4);
    for &v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn flatten_f32(vals: &[[f32; 3]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 12);
    for v in vals {
        for &c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out
}

fn flatten_f32_vec4(vals: &[[f32; 4]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 16);
    for v in vals {
        for &c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out
}

fn flatten_u16(vals: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 2);
    for &v in vals {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn flatten_u16_vec4(vals: &[[u16; 4]]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vals.len() * 8);
    for v in vals {
        for &c in v {
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
    out
}
