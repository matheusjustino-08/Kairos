use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};
use gltf::Gltf;
use gltf::animation::util::ReadOutputs;
use kairos_mod::{AnimMapConfig, VisualConfig, resolve_anim_inventory};
use kairos_sim::{Fighter, FighterState, MoveKind, RoundPhase, SimConfig};

use crate::RenderError;
use crate::camera::{fix_to_f32, vec3_fix_to_glam};

pub const MAX_JOINTS: usize = 64;
pub const ATTACK_BLEND_DURATION_SECS: f32 = 0.05;
pub const LOCO_BLEND_DURATION_SECS: f32 = 0.08;
pub const POSE_BLEND_DURATION_SECS: f32 = LOCO_BLEND_DURATION_SECS;

/// Interpolatable local bone pose (translation, rotation, scale) prior to forward kinematics.
#[derive(Clone, Debug, Default)]
pub struct BoneLocalPose {
    t: Vec<Vec3>,
    r: Vec<Quat>,
    s: Vec<Vec3>,
}

impl BoneLocalPose {
    #[inline]
    fn matches_node_count(&self, count: usize) -> bool {
        self.t.len() == count && self.r.len() == count && self.s.len() == count
    }

    fn copy_from(&mut self, other: &Self) {
        self.t.clear();
        self.t.extend_from_slice(&other.t);
        self.r.clear();
        self.r.extend_from_slice(&other.r);
        self.s.clear();
        self.s.extend_from_slice(&other.s);
    }

    fn lerp_into(&self, target: &Self, alpha: f32, out: &mut Self) {
        let n = self.t.len().min(target.t.len());
        let a = alpha.clamp(0.0, 1.0);
        out.t.clear();
        out.r.clear();
        out.s.clear();
        out.t.reserve(n);
        out.r.reserve(n);
        out.s.reserve(n);
        for i in 0..n {
            out.t.push(self.t[i].lerp(target.t[i], a));
            out.r.push(self.r[i].slerp(target.r[i], a).normalize());
            out.s.push(self.s[i].lerp(target.s[i], a));
        }
    }
}

/// Render-only rotation, lean, scratch buffers & pose-to-pose crossfade state per fighter
/// (never affects `kairos-sim`).
#[derive(Clone, Debug, Default)]
pub struct FighterVisualSmoothing {
    pub yaw_rad: Option<f32>,
    pub lean_pitch: f32,
    pub bank_roll: f32,
    pub active_clip: String,
    pub last_pose: Option<BoneLocalPose>,
    pub blend_from_pose: Option<BoneLocalPose>,
    pub blend_elapsed: f32,
    pub blend_duration: f32,
    target_pose_scratch: BoneLocalPose,
    blended_pose_scratch: BoneLocalPose,
    locals_scratch: Vec<Mat4>,
    globals_scratch: Vec<Option<Mat4>>,
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct SkinnedVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
    pub color: [f32; 4],
}

impl SkinnedVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Uint32x4,
            3 => Float32x4,
            4 => Float32x4,
        ],
    };
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct SkinUniform {
    pub model: [[f32; 4]; 4],
    pub base_color: [f32; 4],
    pub outline_params: [f32; 4],
    pub cel_params: [f32; 4],
    pub joints: [[[f32; 4]; 4]; MAX_JOINTS],
}

impl SkinUniform {
    /// Writes client-only Toon outline and Cel-Shading parameters into the GPU uniform.
    pub fn apply_visuals(&mut self, visuals: &VisualConfig) {
        let [r, g, b] = visuals.outline_rgb_f32();
        let thickness = if visuals.outline_enabled {
            visuals.outline_thickness
        } else {
            0.0
        };
        self.outline_params = [r, g, b, thickness];
        self.cel_params = [
            visuals.cel_bands as f32,
            visuals.cel_smoothness,
            visuals.rim_strength,
            visuals.shadow_intensity,
        ];
    }
}

impl Default for SkinUniform {
    fn default() -> Self {
        let mut out = Self {
            model: Mat4::IDENTITY.to_cols_array_2d(),
            base_color: [1.0, 1.0, 1.0, 1.0],
            outline_params: [0.04, 0.05, 0.08, 0.022],
            cel_params: [3.0, 0.08, 0.32, 0.35],
            joints: [Mat4::IDENTITY.to_cols_array_2d(); MAX_JOINTS],
        };
        out.apply_visuals(&VisualConfig::default());
        out
    }
}

#[derive(Clone, Debug)]
struct NodeBind {
    parent: Option<usize>,
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
}

#[derive(Clone, Debug)]
struct DecodedRgbaTexture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl DecodedRgbaTexture {
    fn sample_rgba(&self, uv: [f32; 2]) -> [f32; 4] {
        if self.width == 0 || self.height == 0 || self.rgba.len() < 4 {
            return [1.0, 1.0, 1.0, 1.0];
        }
        let u = uv[0].rem_euclid(1.0);
        let v = uv[1].rem_euclid(1.0);
        let px = ((u * (self.width as f32 - 1.0)).round() as u32).min(self.width - 1);
        let py = ((v * (self.height as f32 - 1.0)).round() as u32).min(self.height - 1);
        let idx = ((py * self.width + px) as usize) * 4;
        if idx + 3 >= self.rgba.len() {
            return [1.0, 1.0, 1.0, 1.0];
        }
        [
            self.rgba[idx] as f32 / 255.0,
            self.rgba[idx + 1] as f32 / 255.0,
            self.rgba[idx + 2] as f32 / 255.0,
            self.rgba[idx + 3] as f32 / 255.0,
        ]
    }
}

#[derive(Clone, Debug)]
enum AnimTrackValues {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}

#[derive(Clone, Debug)]
struct AnimChannelData {
    node_idx: usize,
    times: Vec<f32>,
    interpolation: gltf::animation::Interpolation,
    values: AnimTrackValues,
}

#[derive(Clone, Debug)]
struct AnimClip {
    duration: f32,
    channels: Vec<AnimChannelData>,
}

/// CPU-side parsed glTF mesh, skeleton, and animation clips ready for GPU upload & pose evaluation.
#[derive(Clone, Debug)]
pub struct SkinnedModelAsset {
    pub vertices: Vec<SkinnedVertex>,
    pub indices: Vec<u32>,
    pub has_material_colors: bool,
    pub rig_correction: Mat4,
    nodes: Vec<NodeBind>,
    root_motion_node: Option<usize>,
    joint_nodes: Vec<usize>,
    inverse_bind_matrices: Vec<Mat4>,
    animations: BTreeMap<String, AnimClip>,
}

impl SkinnedModelAsset {
    pub fn load_from_glb(path: &Path) -> Result<Self, RenderError> {
        let bytes = fs::read(path).map_err(|e| RenderError::ModelLoad(format!("{}: {e}", path.display())))?;
        let anim_map = path
            .parent()
            .and_then(|dir| AnimMapConfig::load_optional(&dir.join("anim_map.toml")).ok().flatten());
        Self::from_glb_bytes_with_anim_map(&bytes, anim_map.as_ref())
    }

    pub fn from_glb_bytes(bytes: &[u8]) -> Result<Self, RenderError> {
        Self::from_glb_bytes_with_anim_map(bytes, None)
    }

    pub fn from_glb_bytes_with_anim_map(
        bytes: &[u8],
        anim_map: Option<&AnimMapConfig>,
    ) -> Result<Self, RenderError> {
        let gltf = Gltf::from_slice(bytes)
            .map_err(|e| RenderError::ModelLoad(format!("invalid glTF/GLB: {e}")))?;
        let blob = gltf
            .blob
            .as_deref()
            .ok_or_else(|| RenderError::ModelLoad("GLB missing binary chunk".into()))?;

        // 1. Parse node hierarchy and local bind transforms.
        let mut nodes: Vec<NodeBind> = gltf
            .nodes()
            .map(|n| {
                let (t, r, s) = n.transform().decomposed();
                NodeBind {
                    parent: None,
                    translation: Vec3::from_array(t),
                    rotation: Quat::from_xyzw(r[0], r[1], r[2], r[3]).normalize(),
                    scale: Vec3::from_array(s),
                }
            })
            .collect();
        for node in gltf.nodes() {
            let p_idx = node.index();
            for child in node.children() {
                if let Some(c) = nodes.get_mut(child.index()) {
                    c.parent = Some(p_idx);
                }
            }
        }

        // Compute bind-pose global transforms per node for rigid attachment binding & bounds.
        let bind_locals: Vec<Mat4> = nodes
            .iter()
            .map(|n| Mat4::from_scale_rotation_translation(n.scale, n.rotation, n.translation))
            .collect();
        let mut bind_globals_opt: Vec<Option<Mat4>> = vec![None; nodes.len()];
        fn eval_bind_global(
            idx: usize,
            nodes: &[NodeBind],
            locals: &[Mat4],
            cache: &mut [Option<Mat4>],
        ) -> Mat4 {
            if let Some(m) = cache[idx] {
                return m;
            }
            let m = match nodes[idx].parent {
                Some(p) if p < nodes.len() => eval_bind_global(p, nodes, locals, cache) * locals[idx],
                _ => locals[idx],
            };
            cache[idx] = Some(m);
            m
        }
        let bind_globals: Vec<Mat4> = (0..nodes.len())
            .map(|i| eval_bind_global(i, &nodes, &bind_locals, &mut bind_globals_opt))
            .collect();

        // 2. Parse skin joints + inverse bind matrices.
        let mut joint_nodes = Vec::new();
        let mut inverse_bind_matrices = Vec::new();
        let mut root_motion_node = None;

        if let Some(skin) = gltf.skins().next() {
            root_motion_node = skin
                .skeleton()
                .map(|n| n.index())
                .or_else(|| skin.joints().next().map(|n| n.index()));
            for j in skin.joints() {
                joint_nodes.push(j.index());
            }
            let reader = skin.reader(|b| if b.index() == 0 { Some(blob) } else { None });
            if let Some(ibms) = reader.read_inverse_bind_matrices() {
                for m in ibms {
                    inverse_bind_matrices.push(Mat4::from_cols_array_2d(&m));
                }
            }
        }
        while inverse_bind_matrices.len() < joint_nodes.len() {
            inverse_bind_matrices.push(Mat4::IDENTITY);
        }
        let mut joint_slot_by_node = BTreeMap::new();
        for (slot, &j_node) in joint_nodes.iter().enumerate() {
            joint_slot_by_node.insert(j_node, slot);
        }

        // Decode embedded PNG textures for vertex-baked palette materials.
        let textures = decode_glb_textures(&gltf, blob);

        // 3. Parse mesh primitives via scene node hierarchy (skinned meshes + ancestor-joint rigid attachments).
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut has_material_colors = false;

        let attachment_filter: Option<Vec<String>> = anim_map.and_then(|m| {
            if m.attachments.is_empty() {
                None
            } else {
                Some(
                    m.attachments
                        .iter()
                        .map(|s| s.trim().to_ascii_lowercase())
                        .collect(),
                )
            }
        });

        for node in gltf.nodes() {
            let Some(mesh) = node.mesh() else {
                continue;
            };
            let rigid_attach: Option<(usize, Mat4, glam::Mat3)> =
                if node.skin().is_some() || joint_nodes.is_empty() {
                    None
                } else {
                    let node_name = node.name().unwrap_or("").trim().to_ascii_lowercase();
                    let mesh_name = mesh.name().unwrap_or("").trim().to_ascii_lowercase();
                    let allowed = match &attachment_filter {
                        None => true,
                        Some(list) => list.iter().any(|a| *a == node_name || *a == mesh_name),
                    };
                    if !allowed {
                        continue;
                    }
                    let mut cur = nodes.get(node.index()).and_then(|n| n.parent);
                    let mut found_slot = None;
                    while let Some(p_idx) = cur {
                        if let Some(&slot) = joint_slot_by_node.get(&p_idx) {
                            found_slot = Some(slot);
                            break;
                        }
                        cur = nodes.get(p_idx).and_then(|n| n.parent);
                    }
                    let Some(slot) = found_slot else {
                        continue;
                    };
                    let j_node = joint_nodes[slot];
                    let rel_to_joint = bind_globals[j_node].inverse() * bind_globals[node.index()];
                    let attach_xform = inverse_bind_matrices[slot].inverse() * rel_to_joint;
                    let norm_mat = glam::Mat3::from_mat4(attach_xform).inverse().transpose();
                    Some((slot, attach_xform, norm_mat))
                };

            for prim in mesh.primitives() {
                let reader = prim.reader(|b| if b.index() == 0 { Some(blob) } else { None });
                let Some(pos_iter) = reader.read_positions() else {
                    continue;
                };
                let positions: Vec<[f32; 3]> = pos_iter.collect();
                let normals: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|it| it.collect())
                    .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; positions.len()]);
                let joints: Vec<[u16; 4]> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect())
                    .unwrap_or_else(|| vec![[0, 0, 0, 0]; positions.len()]);
                let weights: Vec<[f32; 4]> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; positions.len()]);

                let pbr = prim.material().pbr_metallic_roughness();
                let base_factor = pbr.base_color_factor();
                let tex_and_uvs: Option<(&DecodedRgbaTexture, Vec<[f32; 2]>)> = pbr
                    .base_color_texture()
                    .and_then(|info| {
                        let tex = textures.get(&info.texture().index())?;
                        let uvs: Vec<[f32; 2]> =
                            reader.read_tex_coords(info.tex_coord())?.into_f32().collect();
                        Some((tex, uvs))
                    });
                let vcols: Option<Vec<[f32; 4]>> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().collect());

                let base_vertex = vertices.len() as u32;
                for i in 0..positions.len() {
                    let raw_p = Vec3::from_array(positions[i]);
                    let raw_n = Vec3::from_array(normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
                    let (final_p, final_n, final_j, final_w) =
                        if let Some((slot, xform, nmat)) = rigid_attach {
                            let tp = xform.transform_point3(raw_p).to_array();
                            let tn = (nmat * raw_n).normalize_or(Vec3::Y).to_array();
                            (tp, tn, [slot as u32, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
                        } else {
                            let j = joints.get(i).copied().unwrap_or([0; 4]);
                            let w = weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                            (
                                raw_p.to_array(),
                                raw_n.to_array(),
                                [j[0] as u32, j[1] as u32, j[2] as u32, j[3] as u32],
                                w,
                            )
                        };

                    let tex_c = tex_and_uvs
                        .as_ref()
                        .and_then(|(tex, uvs)| uvs.get(i).map(|uv| tex.sample_rgba(*uv)))
                        .unwrap_or([1.0, 1.0, 1.0, 1.0]);
                    let vc = vcols
                        .as_ref()
                        .and_then(|cs| cs.get(i).copied())
                        .unwrap_or([1.0, 1.0, 1.0, 1.0]);
                    let tint_rgb = anim_map.and_then(|m| m.palette_tint).unwrap_or([1.0, 1.0, 1.0]);
                    let tint_strength = anim_map
                        .and_then(|m| m.palette_tint_strength)
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let mut color = [
                        tex_c[0] * base_factor[0] * vc[0],
                        tex_c[1] * base_factor[1] * vc[1],
                        tex_c[2] * base_factor[2] * vc[2],
                        tex_c[3] * base_factor[3] * vc[3],
                    ];
                    if tint_strength > 0.0 {
                        for c in 0..3 {
                            let target = (color[c] * tint_rgb[c].clamp(0.0, 2.0)).clamp(0.0, 1.0);
                            color[c] = color[c] * (1.0 - tint_strength) + target * tint_strength;
                        }
                    }
                    if (color[0] - 1.0).abs() > 0.02
                        || (color[1] - 1.0).abs() > 0.02
                        || (color[2] - 1.0).abs() > 0.02
                    {
                        has_material_colors = true;
                    }

                    vertices.push(SkinnedVertex {
                        pos: final_p,
                        normal: final_n,
                        joints: final_j,
                        weights: final_w,
                        color,
                    });
                }

                if let Some(ind_iter) = reader.read_indices() {
                    for idx in ind_iter.into_u32() {
                        indices.push(base_vertex + idx);
                    }
                } else {
                    for i in 0..positions.len() as u32 {
                        indices.push(base_vertex + i);
                    }
                }
            }
        }

        if vertices.is_empty() || indices.is_empty() {
            return Err(RenderError::ModelLoad(
                "GLB contains no renderable mesh primitives".into(),
            ));
        }

        // Compute optional rig normalization (ground min_y -> uniform scale -> yaw alignment).
        let rig_correction = compute_rig_correction(
            &vertices,
            &bind_globals,
            &joint_nodes,
            &inverse_bind_matrices,
            anim_map,
        );

        // 4. Parse animations + resolve Mixamo/Quaternius/KayKit aliases & anim_map.toml.
        let mut animations = BTreeMap::new();
        let mut raw_names = Vec::new();
        for anim in gltf.animations() {
            let name = anim
                .name()
                .map(str::to_owned)
                .unwrap_or_else(|| format!("anim_{}", anim.index()));
            raw_names.push(name.clone());
            let mut channels = Vec::new();
            let mut duration = 0.0_f32;

            for ch in anim.channels() {
                let reader = ch.reader(|b| if b.index() == 0 { Some(blob) } else { None });
                let Some(times_iter) = reader.read_inputs() else {
                    continue;
                };
                let times: Vec<f32> = times_iter.collect();
                if times.is_empty() {
                    continue;
                }
                if let Some(&last_t) = times.last() {
                    duration = duration.max(last_t);
                }

                let values = match reader.read_outputs() {
                    Some(ReadOutputs::Translations(it)) => {
                        AnimTrackValues::Translation(it.map(Vec3::from_array).collect())
                    }
                    Some(ReadOutputs::Rotations(it)) => AnimTrackValues::Rotation(
                        it.into_f32()
                            .map(|q| Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize())
                            .collect(),
                    ),
                    Some(ReadOutputs::Scales(it)) => {
                        AnimTrackValues::Scale(it.map(Vec3::from_array).collect())
                    }
                    _ => continue,
                };

                channels.push(AnimChannelData {
                    node_idx: ch.target().node().index(),
                    times,
                    interpolation: ch.sampler().interpolation(),
                    values,
                });
            }

            animations.insert(name, AnimClip { duration, channels });
        }

        let inv = resolve_anim_inventory(&raw_names, anim_map);
        for (canonical, src_raw) in inv.resolved_sources {
            if !animations.contains_key(&canonical)
                && let Some(src_clip) = animations.get(&src_raw).cloned()
            {
                animations.insert(canonical, src_clip);
            }
        }

        Ok(Self {
            vertices,
            indices,
            has_material_colors,
            rig_correction,
            nodes,
            root_motion_node,
            joint_nodes,
            inverse_bind_matrices,
            animations,
        })
    }

    pub fn animation_names(&self) -> impl Iterator<Item = &str> {
        self.animations.keys().map(String::as_str)
    }

    /// Computes bind-pose AABB `(min, max)` after applying `rig_correction`.
    pub fn bind_pose_world_bounds(&self) -> (Vec3, Vec3) {
        let bind_locals: Vec<Mat4> = self
            .nodes
            .iter()
            .map(|n| Mat4::from_scale_rotation_translation(n.scale, n.rotation, n.translation))
            .collect();
        let mut cache: Vec<Option<Mat4>> = vec![None; self.nodes.len()];
        fn eval_bind(
            idx: usize,
            nodes: &[NodeBind],
            locals: &[Mat4],
            cache: &mut [Option<Mat4>],
        ) -> Mat4 {
            if let Some(m) = cache[idx] {
                return m;
            }
            let m = match nodes[idx].parent {
                Some(p) if p < nodes.len() => eval_bind(p, nodes, locals, cache) * locals[idx],
                _ => locals[idx],
            };
            cache[idx] = Some(m);
            m
        }
        let bind_joints: Vec<Mat4> = self
            .joint_nodes
            .iter()
            .enumerate()
            .map(|(slot, &j_node)| {
                let g = if j_node < self.nodes.len() {
                    eval_bind(j_node, &self.nodes, &bind_locals, &mut cache)
                } else {
                    Mat4::IDENTITY
                };
                let ibm = self.inverse_bind_matrices.get(slot).copied().unwrap_or(Mat4::IDENTITY);
                g * ibm
            })
            .collect();
        eval_bounds_with_rig(&self.vertices, &bind_joints, self.rig_correction)
    }

    /// Computes animated pose AABB `(min, max)` at `(clip_name, time_sec)` after `rig_correction`.
    pub fn animated_pose_world_bounds(&self, clip_name: &str, time_sec: f32) -> (Vec3, Vec3) {
        let pose = self.sample_local_pose(clip_name, time_sec, true);
        let raw_joints = self.joint_matrices_from_pose(&pose);
        let joints: Vec<Mat4> = raw_joints
            .iter()
            .take(self.joint_nodes.len().max(1))
            .map(|cols| Mat4::from_cols_array_2d(cols))
            .collect();
        eval_bounds_with_rig(&self.vertices, &joints, self.rig_correction)
    }

    /// Evaluates GPU skinning uniform data for a fighter at `sim_frame`.
    pub fn build_skin_uniform(
        &self,
        fighter: &Fighter,
        cfg: &SimConfig,
        sim_frame: u32,
        player_idx: usize,
    ) -> SkinUniform {
        let mut scratch = FighterVisualSmoothing::default();
        self.build_skin_uniform_smoothed(
            fighter,
            cfg,
            sim_frame,
            player_idx,
            &mut scratch,
            1.0,
            Vec3::ZERO,
        )
    }

    /// Evaluates GPU skinning uniform data with render-only yaw smoothing, run/dash body lean,
    /// and impact hit-shake offset.
    #[allow(clippy::too_many_arguments)]
    pub fn build_skin_uniform_smoothed(
        &self,
        fighter: &Fighter,
        cfg: &SimConfig,
        sim_frame: u32,
        player_idx: usize,
        smooth: &mut FighterVisualSmoothing,
        dt: f32,
        hit_shake_offset: Vec3,
    ) -> SkinUniform {
        let pos = vec3_fix_to_glam(fighter.pos);
        let raw_fwd = Vec3::new(
            fix_to_f32(fighter.facing.x),
            0.0,
            fix_to_f32(fighter.facing.z),
        )
        .normalize_or(Vec3::X);
        let target_yaw = raw_fwd.z.atan2(raw_fwd.x);
        self.build_skin_uniform_smoothed_at(
            fighter,
            cfg,
            sim_frame,
            player_idx,
            smooth,
            dt,
            pos,
            target_yaw,
            hit_shake_offset,
        )
    }

    /// Zero-allocation GPU skinning evaluation at an interpolated visual position and facing yaw.
    #[allow(clippy::too_many_arguments)]
    pub fn build_skin_uniform_smoothed_at(
        &self,
        fighter: &Fighter,
        cfg: &SimConfig,
        sim_frame: u32,
        player_idx: usize,
        smooth: &mut FighterVisualSmoothing,
        dt: f32,
        interp_pos: Vec3,
        target_yaw: f32,
        hit_shake_offset: Vec3,
    ) -> SkinUniform {
        self.build_skin_uniform_with_phase_at(
            fighter,
            cfg,
            sim_frame,
            player_idx,
            smooth,
            dt,
            interp_pos,
            target_yaw,
            hit_shake_offset,
            None,
        )
    }

    /// RoundPhase-aware GPU skinning evaluation driving intro/victory/guard-break poses and impact lean.
    #[allow(clippy::too_many_arguments)]
    pub fn build_skin_uniform_with_phase_at(
        &self,
        fighter: &Fighter,
        cfg: &SimConfig,
        sim_frame: u32,
        player_idx: usize,
        smooth: &mut FighterVisualSmoothing,
        dt: f32,
        interp_pos: Vec3,
        target_yaw: f32,
        hit_shake_offset: Vec3,
        round_phase: Option<RoundPhase>,
    ) -> SkinUniform {
        let pos = interp_pos + hit_shake_offset;
        let dt_safe = dt.clamp(1.0 / 240.0, 0.25);
        let yaw_alpha = if dt >= 0.99 {
            1.0
        } else {
            (1.0 - (-20.0 * dt_safe).exp()).clamp(0.0, 1.0)
        };
        let (smoothed_yaw, yaw_delta) = if let Some(prev) = smooth.yaw_rad {
            let mut diff = (target_yaw - prev).rem_euclid(std::f32::consts::TAU);
            if diff > std::f32::consts::PI {
                diff -= std::f32::consts::TAU;
            }
            (prev + diff * yaw_alpha, diff)
        } else {
            (target_yaw, 0.0)
        };
        smooth.yaw_rad = Some(smoothed_yaw);

        let fwd = Vec3::new(smoothed_yaw.cos(), 0.0, smoothed_yaw.sin()).normalize_or(Vec3::X);
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);

        let target_pitch = match fighter.state {
            FighterState::Dash { .. } => 0.22,
            FighterState::Run => 0.10,
            FighterState::Hitstun { .. } => -0.18,
            FighterState::GuardBreak { .. } | FighterState::Knockdown { .. } => -0.28,
            _ => 0.0,
        };
        let target_roll = match fighter.state {
            FighterState::Run | FighterState::Dash { .. } => (yaw_delta * 1.4).clamp(-0.18, 0.18),
            FighterState::Hitstun { .. } => 0.08 * if player_idx == 0 { 1.0 } else { -1.0 },
            _ => 0.0,
        };
        let lean_alpha = (1.0 - (-16.0 * dt_safe).exp()).clamp(0.0, 1.0);
        smooth.lean_pitch += (target_pitch - smooth.lean_pitch) * lean_alpha;
        smooth.bank_roll += (target_roll - smooth.bank_roll) * lean_alpha;

        let basis = Mat4::from_cols(
            Vec4::from((fwd, 0.0)),
            Vec4::new(0.0, 1.0, 0.0, 0.0),
            Vec4::from((right, 0.0)),
            Vec4::W,
        );
        let lean = Mat4::from_rotation_z(-smooth.lean_pitch) * Mat4::from_rotation_x(smooth.bank_roll);
        let model = Mat4::from_translation(pos) * basis * lean * self.rig_correction;

        let base_color = if self.has_material_colors {
            match (player_idx, fighter.state) {
                (_, FighterState::GuardBreak { .. }) | (_, FighterState::Knockdown { .. }) => {
                    [1.0, 0.20, 0.38, 0.56]
                }
                (_, FighterState::Hitstun { .. }) => [1.0, 0.42, 0.25, 0.48],
                (_, FighterState::Blockstun { .. }) | (_, FighterState::Guard) => {
                    [0.95, 0.80, 0.22, 0.38]
                }
                (_, FighterState::Dodge { .. }) => [0.40, 0.92, 0.96, 0.42],
                (0, _) => [0.97, 1.00, 1.03, 0.0],
                (_, _) => [1.03, 0.97, 0.95, 0.0],
            }
        } else {
            match (player_idx, fighter.state) {
                (_, FighterState::GuardBreak { .. }) | (_, FighterState::Knockdown { .. }) => {
                    [1.0, 0.20, 0.38, 1.0]
                }
                (_, FighterState::Hitstun { .. }) => [1.0, 0.42, 0.25, 1.0],
                (_, FighterState::Blockstun { .. }) | (_, FighterState::Guard) => {
                    [0.95, 0.80, 0.22, 1.0]
                }
                (_, FighterState::Dodge { .. }) => [0.40, 0.92, 0.96, 1.0],
                (0, _) => [0.78, 0.86, 0.94, 1.0],
                (_, _) => [0.94, 0.48, 0.24, 1.0],
            }
        };

        let expected_nodes = self.nodes.len();
        if smooth
            .last_pose
            .as_ref()
            .is_some_and(|p| !p.matches_node_count(expected_nodes))
            || smooth
                .blend_from_pose
                .as_ref()
                .is_some_and(|p| !p.matches_node_count(expected_nodes))
        {
            smooth.last_pose = None;
            smooth.blend_from_pose = None;
            smooth.active_clip.clear();
        }

        let (clip_name, time_sec, looping) =
            self.resolve_anim_clip_in_round(fighter, cfg, sim_frame, player_idx, round_phase);

        if smooth.active_clip != clip_name {
            if !smooth.active_clip.is_empty()
                && let Some(prev_pose) = smooth.last_pose.as_ref()
            {
                let mut blend_buf = smooth.blend_from_pose.take().unwrap_or_default();
                blend_buf.copy_from(prev_pose);
                smooth.blend_from_pose = Some(blend_buf);
                smooth.blend_elapsed = 0.0;
                smooth.blend_duration = if matches!(fighter.state, FighterState::Attack { .. }) {
                    ATTACK_BLEND_DURATION_SECS
                } else {
                    LOCO_BLEND_DURATION_SECS
                };
            }
            smooth.active_clip.clear();
            smooth.active_clip.push_str(clip_name);
        } else if smooth.blend_from_pose.is_some() {
            smooth.blend_elapsed += dt_safe;
        }

        self.sample_local_pose_into(clip_name, time_sec, looping, &mut smooth.target_pose_scratch);
        let blend_valid = smooth
            .blend_from_pose
            .as_ref()
            .is_some_and(|p| p.matches_node_count(expected_nodes));
        if !blend_valid {
            smooth.blend_from_pose = None;
        }
        let active_pose = if let Some(ref prev_pose) = smooth.blend_from_pose {
            let dur = if smooth.blend_duration > 0.005 {
                smooth.blend_duration
            } else {
                LOCO_BLEND_DURATION_SECS
            };
            let alpha = (smooth.blend_elapsed / dur).clamp(0.0, 1.0);
            if alpha >= 1.0 {
                smooth.blend_from_pose = None;
                &smooth.target_pose_scratch
            } else {
                prev_pose.lerp_into(
                    &smooth.target_pose_scratch,
                    alpha,
                    &mut smooth.blended_pose_scratch,
                );
                &smooth.blended_pose_scratch
            }
        } else {
            &smooth.target_pose_scratch
        };
        let mut last_buf = smooth.last_pose.take().unwrap_or_default();
        last_buf.copy_from(active_pose);
        let joints = self.joint_matrices_from_pose_with_scratch(
            &last_buf,
            &mut smooth.locals_scratch,
            &mut smooth.globals_scratch,
        );
        smooth.last_pose = Some(last_buf);
        let mut uni = SkinUniform {
            model: model.to_cols_array_2d(),
            base_color,
            joints,
            ..SkinUniform::default()
        };
        uni.apply_visuals(&VisualConfig::default());
        uni
    }

    /// Resolves `(clip_name, time_sec, looping)` including Intro/Victory/KO round phase animations.
    pub fn resolve_anim_clip_in_round<'a>(
        &'a self,
        fighter: &Fighter,
        cfg: &'a SimConfig,
        sim_frame: u32,
        player_idx: usize,
        round_phase: Option<RoundPhase>,
    ) -> (&'a str, f32, bool) {
        match round_phase {
            Some(RoundPhase::Intro { remaining_frames }) => {
                let elapsed = 90u16.saturating_sub(remaining_frames) as f32 / 60.0;
                if self.animations.contains_key("intro") {
                    return ("intro", elapsed, false);
                }
                if self.animations.contains_key("guard") {
                    return ("guard", elapsed, true);
                }
            }
            Some(RoundPhase::Ko {
                remaining_frames,
                winner,
                ..
            }) => {
                let elapsed = 120u16.saturating_sub(remaining_frames) as f32 / 60.0;
                if winner == Some(player_idx as u8) {
                    if self.animations.contains_key("victory") {
                        return ("victory", elapsed, true);
                    }
                    return ("idle", elapsed, true);
                } else if fighter.hp <= 0 || winner.is_some() {
                    if self.animations.contains_key("guard_break") {
                        return ("guard_break", elapsed, false);
                    }
                    return ("hitstun", elapsed, false);
                }
            }
            Some(RoundPhase::MatchOver { winner }) => {
                let t = sim_frame as f32 / 60.0;
                if winner == Some(player_idx as u8) {
                    if self.animations.contains_key("victory") {
                        return ("victory", t, true);
                    }
                    return ("idle", t, true);
                } else if fighter.hp <= 0 || winner.is_some() {
                    if self.animations.contains_key("guard_break") {
                        return ("guard_break", 1.2, false);
                    }
                    return ("hitstun", 0.5, false);
                }
            }
            _ => {}
        }
        self.resolve_anim_clip(fighter, cfg, sim_frame, player_idx)
    }

    /// Resolves `(clip_name, time_sec, looping)` for a fighter's current simulation state.
    pub fn resolve_anim_clip<'a>(
        &'a self,
        fighter: &Fighter,
        cfg: &'a SimConfig,
        sim_frame: u32,
        player_idx: usize,
    ) -> (&'a str, f32, bool) {
        match fighter.state {
            FighterState::Idle => ("idle", sim_frame as f32 / 60.0, true),
            FighterState::Run => ("run", sim_frame as f32 / 60.0, true),
            FighterState::Jump => ("jump", sim_frame as f32 / 60.0, true),
            FighterState::Dash { elapsed, .. } => ("dash", elapsed as f32 / 60.0, false),
            FighterState::Guard => ("guard", sim_frame as f32 / 60.0, true),
            FighterState::Dodge { elapsed, .. } => ("dodge", elapsed as f32 / 60.0, false),
            FighterState::Attack {
                move_id, elapsed, ..
            } => {
                let clip = cfg
                    .fighter_move(player_idx, move_id)
                    .map(|mv| {
                        let tag = mv.anim_name();
                        if !tag.is_empty() && self.animations.contains_key(tag) {
                            tag
                        } else if mv.kind == MoveKind::Projectile
                            && self.animations.contains_key("energy_blast")
                        {
                            "energy_blast"
                        } else {
                            "jab"
                        }
                    })
                    .unwrap_or("jab");
                (clip, elapsed as f32 / 60.0, false)
            }
            FighterState::Hitstun { remaining } => ("hitstun", remaining as f32 / 60.0, true),
            FighterState::Blockstun { remaining } => ("blockstun", remaining as f32 / 60.0, true),
            FighterState::GuardBreak { remaining } => ("guard_break", remaining as f32 / 60.0, true),
            FighterState::Knockdown { remaining } => {
                let track = if self.animations.contains_key("knockdown") {
                    "knockdown"
                } else if self.animations.contains_key("guard_break") {
                    "guard_break"
                } else {
                    "hitstun"
                };
                (track, remaining as f32 / 60.0, false)
            }
            FighterState::Thrown { remaining, .. } => ("hitstun", remaining as f32 / 60.0, true),
        }
    }

    pub fn sample_joint_matrices(
        &self,
        clip_name: &str,
        time_sec: f32,
        looping: bool,
    ) -> [[[f32; 4]; 4]; MAX_JOINTS] {
        let pose = self.sample_local_pose(clip_name, time_sec, looping);
        self.joint_matrices_from_pose(&pose)
    }

    pub fn sample_local_pose(&self, clip_name: &str, time_sec: f32, looping: bool) -> BoneLocalPose {
        let mut out = BoneLocalPose::default();
        self.sample_local_pose_into(clip_name, time_sec, looping, &mut out);
        out
    }

    pub fn sample_local_pose_into(
        &self,
        clip_name: &str,
        time_sec: f32,
        looping: bool,
        out: &mut BoneLocalPose,
    ) {
        out.t.clear();
        out.r.clear();
        out.s.clear();
        out.t.reserve(self.nodes.len());
        out.r.reserve(self.nodes.len());
        out.s.reserve(self.nodes.len());
        for n in &self.nodes {
            out.t.push(n.translation);
            out.r.push(n.rotation);
            out.s.push(n.scale);
        }

        if let Some(clip) = self
            .animations
            .get(clip_name)
            .or_else(|| self.animations.get("idle"))
            .or_else(|| self.animations.values().next())
        {
            let t = if looping && clip.duration > 1e-5 {
                time_sec.rem_euclid(clip.duration)
            } else {
                time_sec.clamp(0.0, clip.duration)
            };

            for ch in &clip.channels {
                if ch.node_idx >= self.nodes.len() {
                    continue;
                }
                match &ch.values {
                    AnimTrackValues::Translation(vals) => {
                        out.t[ch.node_idx] = sample_vec3(&ch.times, vals, t, ch.interpolation);
                    }
                    AnimTrackValues::Rotation(vals) => {
                        out.r[ch.node_idx] = sample_quat(&ch.times, vals, t, ch.interpolation);
                    }
                    AnimTrackValues::Scale(vals) => {
                        out.s[ch.node_idx] = sample_vec3(&ch.times, vals, t, ch.interpolation);
                    }
                }
            }
        }

        // Root Motion horizontal translation is already driven deterministically in `fighter.pos`
        // from `baked_motion.bin`, so zero XZ offset on the root bone to prevent double movement.
        if let Some(root_idx) = self.root_motion_node
            && root_idx < out.t.len()
        {
            out.t[root_idx].x = 0.0;
            out.t[root_idx].z = 0.0;
        }
    }

    pub fn joint_matrices_from_pose(&self, pose: &BoneLocalPose) -> [[[f32; 4]; 4]; MAX_JOINTS] {
        let mut locals = Vec::new();
        let mut globals = Vec::new();
        self.joint_matrices_from_pose_with_scratch(pose, &mut locals, &mut globals)
    }

    pub fn joint_matrices_from_pose_with_scratch(
        &self,
        pose: &BoneLocalPose,
        locals: &mut Vec<Mat4>,
        globals: &mut Vec<Option<Mat4>>,
    ) -> [[[f32; 4]; 4]; MAX_JOINTS] {
        let mut out = [Mat4::IDENTITY.to_cols_array_2d(); MAX_JOINTS];
        locals.clear();
        locals.reserve(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            let s = pose.s.get(i).copied().unwrap_or(node.scale);
            let r = pose.r.get(i).copied().unwrap_or(node.rotation);
            let t = pose.t.get(i).copied().unwrap_or(node.translation);
            locals.push(Mat4::from_scale_rotation_translation(s, r, t));
        }
        globals.clear();
        globals.resize(self.nodes.len(), None);

        fn compute_global(
            idx: usize,
            nodes: &[NodeBind],
            locals: &[Mat4],
            globals: &mut [Option<Mat4>],
        ) -> Mat4 {
            if let Some(cached) = globals[idx] {
                return cached;
            }
            let mat = match nodes[idx].parent {
                Some(p) if p < nodes.len() => compute_global(p, nodes, locals, globals) * locals[idx],
                _ => locals[idx],
            };
            globals[idx] = Some(mat);
            mat
        }

        for (slot, &joint_node) in self.joint_nodes.iter().take(MAX_JOINTS).enumerate() {
            if joint_node < self.nodes.len() {
                let global = compute_global(joint_node, &self.nodes, locals, globals);
                let ibm = self
                    .inverse_bind_matrices
                    .get(slot)
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                out[slot] = (global * ibm).to_cols_array_2d();
            }
        }

        out
    }
}

fn decode_glb_textures(gltf: &Gltf, blob: &[u8]) -> BTreeMap<usize, DecodedRgbaTexture> {
    let mut images_rgba: BTreeMap<usize, DecodedRgbaTexture> = BTreeMap::new();
    for img in gltf.images() {
        let gltf::image::Source::View { view, mime_type } = img.source() else {
            continue;
        };
        if !mime_type.eq_ignore_ascii_case("image/png") {
            continue;
        }
        let start = view.offset();
        let end = start.saturating_add(view.length());
        let Some(slice) = blob.get(start..end) else {
            continue;
        };
        let mut decoder = png::Decoder::new(std::io::Cursor::new(slice));
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let Ok(mut reader) = decoder.read_info() else {
            continue;
        };
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let Ok(info) = reader.next_frame(&mut buf) else {
            continue;
        };
        let raw = &buf[..info.buffer_size()];
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw.to_vec(),
            png::ColorType::Rgb => {
                let mut out = Vec::with_capacity(raw.len() / 3 * 4);
                for ch in raw.chunks_exact(3) {
                    out.extend_from_slice(&[ch[0], ch[1], ch[2], 255]);
                }
                out
            }
            png::ColorType::GrayscaleAlpha => {
                let mut out = Vec::with_capacity(raw.len() * 2);
                for ch in raw.chunks_exact(2) {
                    out.extend_from_slice(&[ch[0], ch[0], ch[0], ch[1]]);
                }
                out
            }
            png::ColorType::Grayscale => {
                let mut out = Vec::with_capacity(raw.len() * 4);
                for &g in raw {
                    out.extend_from_slice(&[g, g, g, 255]);
                }
                out
            }
            png::ColorType::Indexed => continue,
        };
        images_rgba.insert(
            img.index(),
            DecodedRgbaTexture {
                width: info.width,
                height: info.height,
                rgba,
            },
        );
    }

    let mut out = BTreeMap::new();
    for tex in gltf.textures() {
        if let Some(decoded) = images_rgba.get(&tex.source().index()) {
            out.insert(tex.index(), decoded.clone());
        }
    }
    out
}

fn eval_bounds_with_rig(
    vertices: &[SkinnedVertex],
    bind_joints: &[Mat4],
    rig_correction: Mat4,
) -> (Vec3, Vec3) {
    let mut min_v = Vec3::splat(f32::MAX);
    let mut max_v = Vec3::splat(f32::MIN);
    for v in vertices {
        let w_sum = v.weights[0] + v.weights[1] + v.weights[2] + v.weights[3];
        let skin_mat = if w_sum > 1e-4 && !bind_joints.is_empty() {
            let mut m = Mat4::ZERO;
            for k in 0..4 {
                let w = v.weights[k];
                if w > 0.0 {
                    let j_mat = bind_joints
                        .get(v.joints[k] as usize)
                        .copied()
                        .unwrap_or(Mat4::IDENTITY);
                    m += j_mat * w;
                }
            }
            m
        } else {
            Mat4::IDENTITY
        };
        let p = rig_correction.transform_point3(skin_mat.transform_point3(Vec3::from_array(v.pos)));
        min_v = min_v.min(p);
        max_v = max_v.max(p);
    }
    if min_v.x > max_v.x {
        (Vec3::ZERO, Vec3::ZERO)
    } else {
        (min_v, max_v)
    }
}

fn compute_rig_correction(
    vertices: &[SkinnedVertex],
    bind_globals: &[Mat4],
    joint_nodes: &[usize],
    inverse_bind_matrices: &[Mat4],
    anim_map: Option<&AnimMapConfig>,
) -> Mat4 {
    let target_h = anim_map.and_then(|m| m.target_height).filter(|h| *h > 0.05);
    let width_scale = anim_map
        .and_then(|m| m.width_scale)
        .map(|w| w.clamp(0.6, 1.6))
        .unwrap_or(1.0);
    let yaw_deg = anim_map.and_then(|m| m.yaw_offset_deg);
    if target_h.is_none() && yaw_deg.is_none() && (width_scale - 1.0).abs() <= 1e-4 {
        return Mat4::IDENTITY;
    }

    let bind_joints: Vec<Mat4> = joint_nodes
        .iter()
        .enumerate()
        .map(|(slot, &j_node)| {
            let g = bind_globals.get(j_node).copied().unwrap_or(Mat4::IDENTITY);
            let ibm = inverse_bind_matrices.get(slot).copied().unwrap_or(Mat4::IDENTITY);
            g * ibm
        })
        .collect();

    let mut mat = Mat4::IDENTITY;
    let uniform_y = if let Some(th) = target_h {
        let (min_b, max_b) = eval_bounds_with_rig(vertices, &bind_joints, Mat4::IDENTITY);
        let cur_h = (max_b.y - min_b.y).max(0.1);
        mat = Mat4::from_translation(Vec3::new(0.0, -min_b.y, 0.0));
        th / cur_h
    } else {
        1.0
    };
    mat = Mat4::from_scale(Vec3::new(
        uniform_y * width_scale,
        uniform_y,
        uniform_y * width_scale,
    )) * mat;
    if let Some(deg) = yaw_deg {
        mat = Mat4::from_rotation_y(deg.to_radians()) * mat;
    }
    mat
}

fn find_keyframe(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let mut idx = 0;
    while idx + 1 < times.len() && times[idx + 1] <= t {
        idx += 1;
    }
    let t0 = times[idx];
    let t1 = times[idx + 1];
    let alpha = if (t1 - t0).abs() > 1e-6 {
        ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (idx, idx + 1, alpha)
}

fn sample_vec3(
    times: &[f32],
    vals: &[Vec3],
    t: f32,
    interp: gltf::animation::Interpolation,
) -> Vec3 {
    let (i0, i1, alpha) = find_keyframe(times, t);
    if interp == gltf::animation::Interpolation::Step || i0 == i1 {
        vals[i0]
    } else {
        vals[i0].lerp(vals[i1], alpha)
    }
}

fn sample_quat(
    times: &[f32],
    vals: &[Quat],
    t: f32,
    interp: gltf::animation::Interpolation,
) -> Quat {
    let (i0, i1, alpha) = find_keyframe(times, t);
    if interp == gltf::animation::Interpolation::Step || i0 == i1 {
        vals[i0]
    } else {
        vals[i0].slerp(vals[i1], alpha)
    }
}

/// Resolves the expected animation track label even when no skinned model is currently loaded.
pub fn fallback_anim_track_name(fighter: &Fighter, cfg: &SimConfig, player_idx: usize) -> String {
    match fighter.state {
        FighterState::Idle => "idle".to_owned(),
        FighterState::Run => "run".to_owned(),
        FighterState::Jump => "jump".to_owned(),
        FighterState::Dash { .. } => "dash".to_owned(),
        FighterState::Guard => "guard".to_owned(),
        FighterState::Dodge { .. } => "dodge".to_owned(),
        FighterState::Attack { move_id, .. } => cfg
            .fighter_move(player_idx, move_id)
            .map(|mv| {
                let tag = mv.anim_name();
                if !tag.is_empty() {
                    tag.to_owned()
                } else if mv.kind == MoveKind::Projectile {
                    "energy_blast".to_owned()
                } else {
                    "jab".to_owned()
                }
            })
            .unwrap_or_else(|| "jab".to_owned()),
        FighterState::Hitstun { .. } => "hitstun".to_owned(),
        FighterState::Blockstun { .. } => "blockstun".to_owned(),
        FighterState::GuardBreak { .. } => "guard_break".to_owned(),
        FighterState::Knockdown { .. } => "knockdown".to_owned(),
        FighterState::Thrown { .. } => "hitstun".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::generate_base_humanoid_glb;

    #[test]
    fn loads_skinned_mesh_and_evaluates_jab_pose() {
        let bytes = generate_base_humanoid_glb();
        let asset = SkinnedModelAsset::from_glb_bytes(&bytes).expect("valid skinned GLB");
        assert!(!asset.vertices.is_empty());
        assert!(!asset.indices.is_empty());
        assert_eq!(asset.joint_nodes.len(), 10);
        assert!(asset.animations.contains_key("jab"));
        assert!(asset.animations.contains_key("idle"));

        let pose_0 = asset.sample_joint_matrices("jab", 0.0, false);
        let pose_active = asset.sample_joint_matrices("jab", 7.0 / 60.0, false);
        // Right arm joint (6) must rotate visibly between frame 0 and active frame 7
        assert_ne!(pose_0[6], pose_active[6]);
        // Root joint (0) XZ translation must remain zeroed to stay synced with baked sim pos
        assert_eq!(pose_active[0][3][0], 0.0);
        assert_eq!(pose_active[0][3][2], 0.0);
    }

    #[test]
    fn skin_uniform_alignment_and_visual_config_apply() {
        assert_eq!(size_of::<SkinUniform>() % 16, 0);
        let mut uni = SkinUniform::default();
        let mut visuals = VisualConfig::default();
        visuals.outline_enabled = true;
        visuals.outline_thickness = 0.04;
        visuals.outline_color = "#FF0080".to_owned();
        visuals.cel_bands = 4;
        visuals.cel_smoothness = 0.12;
        visuals.rim_strength = 0.55;
        visuals.shadow_intensity = 0.6;
        uni.apply_visuals(&visuals);
        assert!((uni.outline_params[0] - 1.0).abs() < 1e-4);
        assert!(uni.outline_params[1].abs() < 1e-4);
        assert!((uni.outline_params[3] - 0.04).abs() < 1e-6);
        assert_eq!(uni.cel_params[0], 4.0);

        visuals.outline_enabled = false;
        uni.apply_visuals(&visuals);
        assert_eq!(uni.outline_params[3], 0.0);
    }

    #[test]
    fn anim_map_aliases_and_unknown_track_fallback_never_panic() {
        let bytes = generate_base_humanoid_glb();
        let mut custom_map = AnimMapConfig::default();
        custom_map
            .aliases
            .insert("jab".to_owned(), "mixamo_punch_alias".to_owned());

        let asset = SkinnedModelAsset::from_glb_bytes_with_anim_map(&bytes, Some(&custom_map))
            .expect("loads GLB with anim_map overrides");
        assert!(asset.animations.contains_key("idle"));
        assert!(asset.animations.contains_key("mixamo_punch_alias"));

        // Unknown track falls back safely to idle without panicking.
        let fallback_pose = asset.sample_joint_matrices("nonexistent_track", 0.25, true);
        let idle_pose = asset.sample_joint_matrices("idle", 0.25, true);
        assert_eq!(fallback_pose, idle_pose);
    }

    #[test]
    fn skin_uniform_model_preserves_translation_and_unit_w_axis() {
        let bytes = generate_base_humanoid_glb();
        let asset = SkinnedModelAsset::from_glb_bytes(&bytes).expect("valid skinned GLB");
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let mut fighter = kairos_sim::GameState::new(&cfg).fighters[0].clone();
        fighter.pos = kairos_math::Vec3Fix::new(
            kairos_math::Fix::lit("2.5"),
            kairos_math::Fix::lit("0.75"),
            kairos_math::Fix::lit("-1.5"),
        );
        fighter.facing = kairos_math::Vec3Fix::new(
            kairos_math::Fix::ZERO,
            kairos_math::Fix::ZERO,
            kairos_math::Fix::ONE,
        );

        let uni = asset.build_skin_uniform(&fighter, &cfg, 12, 0);
        let model = Mat4::from_cols_array_2d(&uni.model);
        assert!((model.w_axis.x - 2.5).abs() < 1e-4);
        assert!((model.w_axis.y - 0.75).abs() < 1e-4);
        assert!((model.w_axis.z - (-1.5)).abs() < 1e-4);
        assert!((model.w_axis.w - 1.0).abs() < 1e-5);

        let world_p = model * Vec4::new(1.0, 0.0, 0.0, 1.0);
        assert!((world_p.x - 2.5).abs() < 1e-4);
        assert!((world_p.y - 0.75).abs() < 1e-4);
        assert!((world_p.z - (-0.5)).abs() < 1e-4);
        assert!((world_p.w - 1.0).abs() < 1e-5);
    }

    #[test]
    fn pose_to_pose_blending_interpolates_joint_transitions_within_70ms() {
        let bytes = generate_base_humanoid_glb();
        let asset = SkinnedModelAsset::from_glb_bytes(&bytes).expect("valid skinned GLB");
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let mut fighter = kairos_sim::GameState::new(&cfg).fighters[0].clone();
        let mut smooth = FighterVisualSmoothing::default();

        // Start in idle for a couple frames so last_pose is populated
        let idle_uni = asset.build_skin_uniform_smoothed(
            &fighter,
            &cfg,
            6,
            0,
            &mut smooth,
            1.0 / 60.0,
            Vec3::ZERO,
        );
        assert_eq!(smooth.active_clip, "idle");

        // Switch immediately to attack: first transition frame starts blend at alpha = 0 (near idle)
        fighter.state = FighterState::Attack {
            move_id: 0,
            elapsed: 4,
            has_connected: false,
        };
        let target_only = asset.sample_joint_matrices("jab", 4.0 / 60.0, false);
        let t0 = asset.build_skin_uniform_smoothed(
            &fighter,
            &cfg,
            7,
            0,
            &mut smooth,
            1.0 / 60.0,
            Vec3::ZERO,
        );
        assert!(smooth.blend_from_pose.is_some());
        let start_diff: f32 = t0
            .joints
            .iter()
            .flatten()
            .flatten()
            .zip(idle_uni.joints.iter().flatten().flatten())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(start_diff < 1e-4, "blend start must preserve previous pose, diff={start_diff}");

        // Advance half the attack blend duration (0.025s of 0.05s): joint pose must be strictly intermediate
        let mid = asset.build_skin_uniform_smoothed(
            &fighter,
            &cfg,
            7,
            0,
            &mut smooth,
            0.025,
            Vec3::ZERO,
        );
        assert!(smooth.blend_from_pose.is_some());
        let diff_mid_from_idle: f32 = mid
            .joints
            .iter()
            .flatten()
            .flatten()
            .zip(idle_uni.joints.iter().flatten().flatten())
            .map(|(a, b)| (a - b).abs())
            .sum();
        let diff_mid_from_target: f32 = mid
            .joints
            .iter()
            .flatten()
            .flatten()
            .zip(target_only.iter().flatten().flatten())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(diff_mid_from_idle > 0.01);
        assert!(diff_mid_from_target > 0.01);

        // Finish past POSE_BLEND_DURATION_SECS (0.07s): blend completes smoothly to exact target pose
        let done = asset.build_skin_uniform_smoothed(
            &fighter,
            &cfg,
            7,
            0,
            &mut smooth,
            0.05,
            Vec3::ZERO,
        );
        assert!(smooth.blend_from_pose.is_none());
        let residual: f32 = done
            .joints
            .iter()
            .flatten()
            .flatten()
            .zip(target_only.iter().flatten().flatten())
            .map(|(a, b)| (a - b).abs())
            .sum();
        assert!(residual < 1e-3);
    }

    #[test]
    fn real_cc0_core_pack_glbs_load_with_normalized_bounds_and_24_anims() {
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        for (fighter_id, min_h, max_h) in [
            ("kuro", 1.72_f32, 1.84_f32),
            ("kaze", 1.62_f32, 1.74_f32),
            ("tetsuo", 1.88_f32, 2.02_f32),
            ("vex", 1.65_f32, 1.78_f32),
        ] {
            let glb_path = mod_dir.join(format!("fighters/{fighter_id}/model.glb"));
            assert!(glb_path.is_file(), "missing real CC0 model at {}", glb_path.display());
            let asset = SkinnedModelAsset::load_from_glb(&glb_path)
                .expect("real CC0 core pack GLB must parse cleanly with anim_map.toml");
            assert!(
                asset.vertices.len() > 1000 && asset.indices.len() > 3000,
                "{fighter_id} mesh unexpectedly small: {} verts, {} indices",
                asset.vertices.len(),
                asset.indices.len()
            );
            assert!(
                asset.has_material_colors,
                "{fighter_id} should decode palette texture colors"
            );
            for track in kairos_mod::EXPECTED_KAIROS_ANIMS {
                assert!(
                    asset.animation_names().any(|n| n == track),
                    "{fighter_id} missing canonical track `{track}`"
                );
            }
            let (min_b, max_b) = asset.bind_pose_world_bounds();
            let height = max_b.y - min_b.y;
            assert!(
                min_b.y >= -0.05 && min_b.y <= 0.05,
                "{fighter_id} feet must rest cleanly near y=0, got min_y={}",
                min_b.y
            );
            assert!(
                height >= min_h && height <= max_h,
                "{fighter_id} height {height} out of expected [{min_h}, {max_h}]"
            );

            // Animated idle stance also rests on Y = 0 and faces +X (forward extents balanced).
            let (idle_min, idle_max) = asset.animated_pose_world_bounds("idle", 0.0);
            assert!(
                idle_min.y >= -0.08 && idle_min.y <= 0.08,
                "{fighter_id} idle feet must rest near y=0, got idle_min_y={}",
                idle_min.y
            );
            assert!(
                idle_max.x > 0.15 && idle_min.x < -0.10,
                "{fighter_id} idle silhouette must span +X/-X forward axis: [{}, {}]",
                idle_min.x,
                idle_max.x
            );

            // Primary animations must actively deform joint matrices without locking in T-pose.
            let bind_pose = asset.joint_matrices_from_pose(&BoneLocalPose {
                t: asset.nodes.iter().map(|n| n.translation).collect(),
                r: asset.nodes.iter().map(|n| n.rotation).collect(),
                s: asset.nodes.iter().map(|n| n.scale).collect(),
            });
            for track in ["idle", "run", "jump", "jab", "guard", "hitstun"] {
                let p0 = asset.sample_joint_matrices(track, 0.0, false);
                let p1 = asset.sample_joint_matrices(track, 0.18, false);
                assert!(
                    p0 != bind_pose || p1 != bind_pose,
                    "{fighter_id} track `{track}` must deform skeleton away from T-pose"
                );
                if matches!(track, "idle" | "run" | "jab") {
                    assert_ne!(
                        p0, p1,
                        "{fighter_id} track `{track}` must animate between t=0.0s and t=0.18s"
                    );
                }
            }
        }
    }

    #[test]
    fn swapping_models_across_all_four_core_fighters_with_shared_smoothing_never_panics() {
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let assets: Vec<SkinnedModelAsset> = ["kuro", "kaze", "tetsuo", "vex"]
            .into_iter()
            .map(|id| {
                SkinnedModelAsset::load_from_glb(&mod_dir.join(format!("fighters/{id}/model.glb")))
                    .expect("valid core fighter GLB")
            })
            .collect();

        let mut fighter = kairos_sim::GameState::new(&cfg).fighters[0].clone();
        let mut smooth = FighterVisualSmoothing::default();

        // Cycle forward and backward across skeletons with different node counts mid-crossfade.
        for idx in [0usize, 1, 2, 3, 2, 1, 0, 3, 0, 2] {
            let asset = &assets[idx];
            fighter.state = FighterState::Idle;
            let _ = asset.build_skin_uniform_smoothed(
                &fighter,
                &cfg,
                10,
                0,
                &mut smooth,
                1.0 / 60.0,
                Vec3::ZERO,
            );
            fighter.state = FighterState::Attack {
                move_id: 0,
                elapsed: 2,
                has_connected: false,
            };
            let _ = asset.build_skin_uniform_smoothed(
                &fighter,
                &cfg,
                11,
                0,
                &mut smooth,
                0.016,
                Vec3::ZERO,
            );
        }
    }
}
