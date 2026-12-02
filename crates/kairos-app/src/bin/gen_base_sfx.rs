use std::fs;
use std::path::Path;

use kairos_app::sfx_synth::{
    SFX_SAMPLE_RATE, encode_wav_i16_bytes, synth_block, synth_fight_slash, synth_guard_break,
    synth_hit_heavy, synth_hit_light, synth_hit_medium, synth_kairos_cancel, synth_ko_boom,
    synth_perfect_parry, synth_round_announce, synth_snap_step, synth_ui_confirm, synth_ui_hover,
    synth_whoosh_heavy, synth_whoosh_light,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = Path::new("mods/base/audio/sfx");
    fs::create_dir_all(out_dir)?;

    let cues: [(&str, Vec<f32>); 15] = [
        ("whoosh_light.wav", synth_whoosh_light()),
        ("whoosh_heavy.wav", synth_whoosh_heavy()),
        ("hit_light.wav", synth_hit_light()),
        ("hit_medium.wav", synth_hit_medium()),
        ("hit_heavy.wav", synth_hit_heavy()),
        ("block.wav", synth_block()),
        ("perfect_parry.wav", synth_perfect_parry()),
        ("guard_break.wav", synth_guard_break()),
        ("snap_step.wav", synth_snap_step()),
        ("kairos_cancel.wav", synth_kairos_cancel()),
        ("round_announce.wav", synth_round_announce()),
        ("fight_slash.wav", synth_fight_slash()),
        ("ko_boom.wav", synth_ko_boom()),
        ("ui_hover.wav", synth_ui_hover()),
        ("ui_confirm.wav", synth_ui_confirm()),
    ];

    for (filename, samples) in cues {
        let wav_bytes = encode_wav_i16_bytes(&samples, SFX_SAMPLE_RATE)?;
        let path = out_dir.join(filename);
        fs::write(&path, wav_bytes)?;
        println!("wrote {} ({} samples @ {} Hz)", path.display(), samples.len(), SFX_SAMPLE_RATE);
    }
    Ok(())
}
