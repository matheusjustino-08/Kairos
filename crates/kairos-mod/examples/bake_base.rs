use std::fs;
use std::path::Path;

use kairos_mod::{
    BaseModPack, BudgetConfig, HumanoidStyle, bake_glb_to_file, generate_styled_humanoid_glb,
};

fn bake_fighter_dir(dir: &Path, style: HumanoidStyle) {
    if !dir.is_dir() {
        return;
    }
    let glb_path = dir.join("model.glb");
    let bin_path = dir.join("baked_motion.bin");

    let glb_bytes = generate_styled_humanoid_glb(style);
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

fn main() {
    let base_dir = BaseModPack::find_base_mod_dir().expect("mods/base dir");
    let fighters_dir = base_dir.join("fighters");
    if fighters_dir.is_dir() {
        bake_fighter_dir(&fighters_dir.join("kuro"), HumanoidStyle::Balanced);
        bake_fighter_dir(&fighters_dir.join("kaze"), HumanoidStyle::Rushdown);
    } else {
        bake_fighter_dir(&base_dir, HumanoidStyle::Balanced);
    }

    if let Some(mods_root) = base_dir.parent() {
        bake_fighter_dir(&mods_root.join("template"), HumanoidStyle::Balanced);
    }
}
