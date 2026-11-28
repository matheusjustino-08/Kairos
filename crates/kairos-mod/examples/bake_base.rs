use std::fs;

use kairos_mod::{BaseModPack, BudgetConfig, bake_glb_to_file, generate_base_humanoid_glb};

fn main() {
    let dir = BaseModPack::find_base_mod_dir().expect("mods/base dir");
    let glb_path = dir.join("model.glb");
    let bin_path = dir.join("baked_motion.bin");

    let glb_bytes = generate_base_humanoid_glb();
    fs::write(&glb_path, &glb_bytes).expect("write model.glb");

    let (report, tracks) =
        bake_glb_to_file(&glb_path, &bin_path, &BudgetConfig::default()).expect("bake model.glb");
    println!(
        "Baked {} ({} tris, {} bones, {} anim tracks) -> {}",
        glb_path.display(),
        report.triangle_count,
        report.bone_count,
        tracks.len(),
        bin_path.display()
    );
}
