use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use gltf::Gltf;
use gltf::animation::util::ReadOutputs;
use kairos_math::{Fix, Vec3Fix};

use crate::ModError;
use crate::anim_map::{AnimInventoryReport, AnimMapConfig, resolve_anim_inventory};

/// Magic header for serialized 60Hz fixed-point baked root motion binaries (`baked_motion.bin`).
const BAKED_MAGIC: &[u8; 4] = b"KMB1";
const FIXED_FPS: f64 = 60.0;

/// Resource budget limits enforced by the Asset Baker per `docs/MODDING_SPEC.md`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BudgetConfig {
    pub warn_triangles: u32,
    pub max_bones: u32,
}

impl Default for BudgetConfig {
    fn default() -> Self {
        Self {
            warn_triangles: 30_000,
            max_bones: 128,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetWarning {
    TriangleCountExceeded { actual: u32, limit: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetReport {
    pub triangle_count: u32,
    pub bone_count: u32,
    pub warnings: Vec<BudgetWarning>,
}

/// Checks triangle and bone budgets on a parsed glTF 2.0 document.
pub fn check_budgets(gltf: &Gltf, config: &BudgetConfig) -> Result<BudgetReport, ModError> {
    let mut triangle_count: u32 = 0;
    for mesh in gltf.meshes() {
        for prim in mesh.primitives() {
            let tri = if let Some(idx_acc) = prim.indices() {
                idx_acc.count() / 3
            } else if let Some(pos_acc) = prim.get(&gltf::Semantic::Positions) {
                pos_acc.count() / 3
            } else {
                0
            };
            triangle_count = triangle_count.saturating_add(tri as u32);
        }
    }

    let skin_bones = gltf
        .skins()
        .map(|s| s.joints().count() as u32)
        .max()
        .unwrap_or(0);
    let bone_count = if skin_bones > 0 {
        skin_bones
    } else {
        gltf.nodes().count() as u32
    };

    if bone_count > config.max_bones {
        return Err(ModError::BoneBudgetExceeded {
            actual: bone_count,
            max: config.max_bones,
        });
    }

    let mut warnings = Vec::new();
    if triangle_count > config.warn_triangles {
        warnings.push(BudgetWarning::TriangleCountExceeded {
            actual: triangle_count,
            limit: config.warn_triangles,
        });
    }

    Ok(BudgetReport {
        triangle_count,
        bone_count,
        warnings,
    })
}

/// Samples Root Motion translation tracks at 60Hz from all animations inside a `.glb`
/// and quantizes frame-by-frame deltas to `Fix` (`I48F16`).
pub fn bake_root_motion_60hz(gltf: &Gltf) -> Result<BTreeMap<String, Vec<Vec3Fix>>, ModError> {
    let (tracks, _) = bake_root_motion_60hz_with_anim_map(gltf, None)?;
    Ok(tracks)
}

/// Samples Root Motion at 60Hz and also populates resolved canonical KAIROS track names
/// via optional `anim_map.toml`, built-in Mixamo/Quaternius/KayKit aliases, and safe fallback.
pub fn bake_root_motion_60hz_with_anim_map(
    gltf: &Gltf,
    anim_map: Option<&AnimMapConfig>,
) -> Result<(BTreeMap<String, Vec<Vec3Fix>>, AnimInventoryReport), ModError> {
    let blob = gltf.blob.as_deref().ok_or_else(|| {
        ModError::Validation("model.glb is missing embedded binary BIN chunk".into())
    })?;

    let root_node_idx = find_root_motion_node_index(gltf);
    let mut tracks: BTreeMap<String, Vec<Vec3Fix>> = BTreeMap::new();
    let mut raw_names: Vec<String> = Vec::new();

    for anim in gltf.animations() {
        let name = anim
            .name()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("anim_{}", anim.index()));
        raw_names.push(name.clone());

        let mut sampled_times: Option<Vec<f32>> = None;
        let mut sampled_translations: Option<Vec<[f32; 3]>> = None;
        let mut interpolation = gltf::animation::Interpolation::Linear;

        if let Some(root_idx) = root_node_idx {
            for channel in anim.channels() {
                if channel.target().node().index() == root_idx
                    && channel.target().property() == gltf::animation::Property::Translation
                {
                    interpolation = channel.sampler().interpolation();
                    let reader = channel.reader(|buffer| {
                        if buffer.index() == 0 {
                            Some(blob)
                        } else {
                            None
                        }
                    });
                    if let Some(inputs) = reader.read_inputs() {
                        sampled_times = Some(inputs.collect());
                    }
                    if let Some(ReadOutputs::Translations(trans)) = reader.read_outputs() {
                        sampled_translations = Some(trans.collect());
                    }
                    break;
                }
            }
        }

        let deltas = match (sampled_times, sampled_translations) {
            (Some(times), Some(values)) if !times.is_empty() && times.len() == values.len() => {
                let duration = (*times.last().unwrap_or(&0.0) as f64).max(0.0);
                let step_count = (duration * FIXED_FPS).round() as usize;
                let frame_count = step_count.saturating_add(1).max(1);

                let yaw_rad = anim_map
                    .and_then(|m| m.yaw_offset_deg)
                    .map(f32::to_radians)
                    .unwrap_or(0.0);
                let (cy, sy) = (yaw_rad.cos(), yaw_rad.sin());

                // Quantize cumulative positions at each 60Hz sample, then take exact deltas so
                // total displacement matches end-to-end without accumulated rounding drift.
                let mut cumulative = Vec::with_capacity(frame_count + 1);
                for f in 0..=frame_count {
                    let t = (f as f64 / FIXED_FPS) as f32;
                    let raw = sample_vec3(&times, &values, t, interpolation);
                    let p = if yaw_rad.abs() > 1e-6 {
                        [raw[0] * cy + raw[2] * sy, raw[1], -raw[0] * sy + raw[2] * cy]
                    } else {
                        raw
                    };
                    cumulative.push(vec3_f32_to_fix(p));
                }

                let mut out = Vec::with_capacity(frame_count);
                for f in 0..frame_count {
                    out.push(cumulative[f + 1] - cumulative[f]);
                }
                out
            }
            _ => Vec::new(),
        };

        tracks.insert(name, deltas);
    }

    let report = resolve_anim_inventory(&raw_names, anim_map);
    for (canonical, source_raw) in &report.resolved_sources {
        if !tracks.contains_key(canonical) {
            let src_deltas = tracks.get(source_raw).cloned().unwrap_or_default();
            tracks.insert(canonical.clone(), src_deltas);
        }
    }

    Ok((tracks, report))
}

/// Runs budget checks + 60Hz Root Motion baking on `glb_path` and writes `out_bin_path`.
pub fn bake_glb_to_file(
    glb_path: &Path,
    out_bin_path: &Path,
    budget: &BudgetConfig,
) -> Result<(BudgetReport, BTreeMap<String, Vec<Vec3Fix>>), ModError> {
    let (report, tracks, _) = bake_glb_to_file_with_anim_map(glb_path, out_bin_path, budget, None)?;
    Ok((report, tracks))
}

/// Runs budget checks + alias-aware 60Hz Root Motion baking and returns full inventory report.
pub fn bake_glb_to_file_with_anim_map(
    glb_path: &Path,
    out_bin_path: &Path,
    budget: &BudgetConfig,
    anim_map: Option<&AnimMapConfig>,
) -> Result<(BudgetReport, BTreeMap<String, Vec<Vec3Fix>>, AnimInventoryReport), ModError> {
    let glb_bytes = fs::read(glb_path).map_err(|source| ModError::Io {
        path: glb_path.to_path_buf(),
        source,
    })?;
    let gltf = Gltf::from_slice(&glb_bytes)
        .map_err(|e| ModError::Validation(format!("invalid glTF/GLB {}: {e}", glb_path.display())))?;

    let report = check_budgets(&gltf, budget)?;
    let (tracks, inv) = bake_root_motion_60hz_with_anim_map(&gltf, anim_map)?;
    save_baked_motion_bin(out_bin_path, &tracks)?;
    Ok((report, tracks, inv))
}

/// Writes baked 60Hz fixed-point Root Motion tracks into `baked_motion.bin`.
pub fn save_baked_motion_bin(
    path: &Path,
    tracks: &BTreeMap<String, Vec<Vec3Fix>>,
) -> Result<(), ModError> {
    let mut bytes = Vec::with_capacity(256);
    bytes.extend_from_slice(BAKED_MAGIC);
    bytes.extend_from_slice(&(tracks.len() as u32).to_le_bytes());

    for (name, deltas) in tracks {
        let name_bytes = name.as_bytes();
        bytes.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
        bytes.extend_from_slice(name_bytes);
        bytes.extend_from_slice(&(deltas.len() as u32).to_le_bytes());
        for d in deltas {
            bytes.extend_from_slice(&d.x.to_bits().to_le_bytes());
            bytes.extend_from_slice(&d.y.to_bits().to_le_bytes());
            bytes.extend_from_slice(&d.z.to_bits().to_le_bytes());
        }
    }

    fs::write(path, bytes).map_err(|source| ModError::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// Loads `baked_motion.bin` purely into `Fix` (`I48F16`) values without floating-point operations.
pub fn load_baked_motion_bin(path: &Path) -> Result<BTreeMap<String, Vec<Vec3Fix>>, ModError> {
    let data = fs::read(path).map_err(|source| ModError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    decode_baked_motion_bytes(&data)
}

pub fn decode_baked_motion_bytes(data: &[u8]) -> Result<BTreeMap<String, Vec<Vec3Fix>>, ModError> {
    if data.len() < 8 || &data[..4] != BAKED_MAGIC {
        return Err(ModError::Validation(
            "invalid baked_motion.bin magic header".into(),
        ));
    }

    let mut cursor = 4usize;
    let track_count = read_u32(data, &mut cursor)? as usize;
    let mut map = BTreeMap::new();

    for _ in 0..track_count {
        let name_len = read_u32(data, &mut cursor)? as usize;
        if cursor + name_len > data.len() {
            return Err(ModError::Validation(
                "truncated animation name in baked_motion.bin".into(),
            ));
        }
        let name = std::str::from_utf8(&data[cursor..cursor + name_len])
            .map_err(|e| ModError::Validation(format!("invalid UTF-8 in baked_motion.bin: {e}")))?
            .to_owned();
        cursor += name_len;

        let frame_count = read_u32(data, &mut cursor)? as usize;
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let x = Fix::from_bits(read_i64(data, &mut cursor)?);
            let y = Fix::from_bits(read_i64(data, &mut cursor)?);
            let z = Fix::from_bits(read_i64(data, &mut cursor)?);
            frames.push(Vec3Fix::new(x, y, z));
        }
        map.insert(name, frames);
    }

    Ok(map)
}

fn find_root_motion_node_index(gltf: &Gltf) -> Option<usize> {
    if let Some(skin) = gltf.skins().next() {
        if let Some(skel) = skin.skeleton() {
            return Some(skel.index());
        }
        if let Some(first_joint) = skin.joints().next() {
            return Some(first_joint.index());
        }
    }
    if let Some(root_named) = gltf
        .nodes()
        .find(|n| n.name().is_some_and(|name| name.eq_ignore_ascii_case("root")))
    {
        return Some(root_named.index());
    }
    gltf.default_scene()
        .and_then(|s| s.nodes().next())
        .map(|n| n.index())
}

fn sample_vec3(
    times: &[f32],
    values: &[[f32; 3]],
    t: f32,
    interp: gltf::animation::Interpolation,
) -> [f32; 3] {
    if t <= times[0] || times.len() == 1 {
        return values[0];
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return values[last];
    }

    let mut idx = 0;
    while idx + 1 < times.len() && times[idx + 1] <= t {
        idx += 1;
    }
    if interp == gltf::animation::Interpolation::Step {
        return values[idx];
    }

    let t0 = times[idx];
    let t1 = times[idx + 1];
    let alpha = if (t1 - t0).abs() > 1e-6 {
        ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let a = values[idx];
    let b = values[idx + 1];
    [
        a[0] + (b[0] - a[0]) * alpha,
        a[1] + (b[1] - a[1]) * alpha,
        a[2] + (b[2] - a[2]) * alpha,
    ]
}

#[inline]
fn vec3_f32_to_fix(v: [f32; 3]) -> Vec3Fix {
    let to_fix = |f: f32| -> Fix {
        let bits = (f as f64 * 65536.0).round() as i64;
        Fix::from_bits(bits)
    };
    Vec3Fix::new(to_fix(v[0]), to_fix(v[1]), to_fix(v[2]))
}

fn read_u32(data: &[u8], cursor: &mut usize) -> Result<u32, ModError> {
    if *cursor + 4 > data.len() {
        return Err(ModError::Validation("unexpected EOF in baked_motion.bin".into()));
    }
    let mut buf = [0u8; 4];
    buf.copy_from_slice(&data[*cursor..*cursor + 4]);
    *cursor += 4;
    Ok(u32::from_le_bytes(buf))
}

fn read_i64(data: &[u8], cursor: &mut usize) -> Result<i64, ModError> {
    if *cursor + 8 > data.len() {
        return Err(ModError::Validation("unexpected EOF in baked_motion.bin".into()));
    }
    let mut buf = [0u8; 8];
    buf.copy_from_slice(&data[*cursor..*cursor + 8]);
    *cursor += 8;
    Ok(i64::from_le_bytes(buf))
}
