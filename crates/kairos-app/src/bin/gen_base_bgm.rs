use std::f32::consts::TAU;
use std::fs;
use std::path::Path;

use hound::{SampleFormat, WavSpec, WavWriter};

const BGM_SR: u32 = 32_000;
const BGM_SR_F: f32 = BGM_SR as f32;

#[derive(Copy, Clone)]
struct LowPass2 {
    lp: f32,
    bp: f32,
}

impl LowPass2 {
    const fn new() -> Self {
        Self { lp: 0.0, bp: 0.0 }
    }

    #[inline]
    fn step(&mut self, input: f32, cutoff_hz: f32, q: f32) -> f32 {
        let f = (2.0 * (std::f32::consts::PI * cutoff_hz.clamp(40.0, BGM_SR_F * 0.40) / BGM_SR_F).sin())
            .min(0.85);
        let q_c = q.clamp(0.55, 4.0);
        let hp = input - self.lp - self.bp / q_c;
        self.bp += f * hp;
        self.lp += f * self.bp;
        self.lp
    }
}

struct StereoDelay {
    buf_l: Vec<f32>,
    buf_r: Vec<f32>,
    idx: usize,
    lp_l: LowPass2,
    lp_r: LowPass2,
}

impl StereoDelay {
    fn new(delay_secs: f32) -> Self {
        let len = ((delay_secs * BGM_SR_F).round() as usize).max(16);
        Self {
            buf_l: vec![0.0; len],
            buf_r: vec![0.0; len],
            idx: 0,
            lp_l: LowPass2::new(),
            lp_r: LowPass2::new(),
        }
    }

    #[inline]
    fn process(&mut self, in_l: f32, in_r: f32, feedback: f32, cutoff_hz: f32, wet: f32) -> (f32, f32) {
        let tap_l = self.buf_l[self.idx];
        let tap_r = self.buf_r[self.idx];
        let filt_l = self.lp_l.step(tap_l, cutoff_hz, 0.75);
        let filt_r = self.lp_r.step(tap_r, cutoff_hz, 0.75);
        // Cross-feedback ping-pong with gentle damping
        self.buf_l[self.idx] = (in_l + filt_r * feedback).clamp(-1.5, 1.5);
        self.buf_r[self.idx] = (in_r + filt_l * feedback).clamp(-1.5, 1.5);
        self.idx = (self.idx + 1) % self.buf_l.len();
        (filt_l * wet, filt_r * wet)
    }
}

struct NoiseGen(u32);

impl NoiseGen {
    #[inline]
    fn next_signed(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x.max(1);
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }
}

#[inline]
fn midi_hz(note: f32) -> f32 {
    440.0 * 2.0_f32.powf((note - 69.0) / 12.0)
}

#[inline]
fn tri_wave(phase_01: f32) -> f32 {
    let p = phase_01.fract();
    1.0 - 4.0 * (p - 0.5).abs()
}

#[inline]
fn warm_pad_osc(phase_01: f32) -> f32 {
    // Rich warm analog voice: fundamental + subtle 2nd + soft 3rd harmonic, zero harsh Nyquist buzz
    let p = phase_01 * TAU;
    p.sin() * 0.68 + (p * 2.0).sin() * 0.22 + tri_wave(phase_01) * 0.18
}

#[inline]
fn plucked_koto(t_sec: f32, freq: f32) -> f32 {
    if t_sec < 0.0 || t_sec > 1.8 {
        return 0.0;
    }
    let attack = (t_sec / 0.008).min(1.0);
    let body_env = (-t_sec * 4.2).exp();
    let bright_env = (-t_sec * 18.0).exp();
    let vib = (TAU * 4.5 * t_sec).sin() * 0.0025 * (t_sec * 3.0).min(1.0);
    let w = TAU * freq * (1.0 + vib) * t_sec;
    let tone = w.sin() * 0.72 + (w * 2.0).sin() * 0.24 * bright_env + (w * 3.0).sin() * 0.12 * bright_env;
    tone * attack * body_env
}

#[inline]
fn sub_bass(phase_01: f32) -> f32 {
    let w = phase_01 * TAU;
    w.sin() * 0.85 + (w * 2.0).sin() * 0.20 + (w * 3.0).sin() * 0.06
}

fn finalize_seamless_stereo(
    raw_l: Vec<f32>,
    raw_r: Vec<f32>,
    preroll_samples: usize,
    loop_samples: usize,
    target_peak: f32,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = raw_l[preroll_samples..preroll_samples + loop_samples].to_vec();
    let mut right = raw_r[preroll_samples..preroll_samples + loop_samples].to_vec();

    // Smoothly blend last 16ms across seam with pre-roll boundary so loop wrap has zero discontinuity
    let seam_len = ((BGM_SR_F * 0.016).round() as usize).min(loop_samples / 8);
    for i in 0..seam_len {
        let blend = (i as f32) / (seam_len as f32);
        let tail_idx = loop_samples - seam_len + i;
        let pre_idx = preroll_samples - seam_len + i;
        left[tail_idx] = left[tail_idx] * (1.0 - blend) + raw_l[pre_idx] * blend;
        right[tail_idx] = right[tail_idx] * (1.0 - blend) + raw_r[pre_idx] * blend;
    }

    for buf in [&mut left, &mut right] {
        let mean = (buf.iter().map(|&s| s as f64).sum::<f64>() / (buf.len() as f64)) as f32;
        for s in buf.iter_mut() {
            *s -= mean;
        }
    }

    let peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f32, |a, &b| a.max(b.abs()));
    if peak > 1e-5 {
        let scale = target_peak / peak;
        for s in left.iter_mut().chain(right.iter_mut()) {
            *s = (*s * scale).clamp(-0.98, 0.98);
        }
    }
    (left, right)
}

/// Menu Theme: 100 BPM, 8 bars (19.2 s), D Minor / Dorian Neo-Dojo Lounge.
fn synth_bgm_menu() -> (Vec<f32>, Vec<f32>) {
    let bpm = 100.0_f32;
    let beats_per_bar = 4.0_f32;
    let beat_secs = 60.0 / bpm; // 0.60s
    let bar_samples = (beat_secs * beats_per_bar * BGM_SR_F).round() as usize;
    let preroll_bars = 2usize;
    let loop_bars = 8usize;
    let total_samples = (preroll_bars + loop_bars) * bar_samples;

    // 4 chords spanning 2 bars each: Dm9 -> Bbmaj7 -> Gm9 -> A7sus4
    let chords: [[f32; 4]; 4] = [
        [50.0, 57.0, 64.0, 65.0], // Dm9 (D3, A3, E4, F4)
        [46.0, 53.0, 57.0, 62.0], // Bbmaj7 (Bb2, F3, A3, D4)
        [43.0, 50.0, 57.0, 58.0], // Gm9 (G2, D3, A3, Bb3)
        [45.0, 52.0, 55.0, 62.0], // A7sus4 (A2, E3, G3, D4)
    ];
    let bass_notes: [f32; 4] = [38.0, 34.0, 31.0, 33.0]; // D2, Bb1, G1, A1

    // Sparse meditative pentatonic motif (step = 1/8th beat = 0.30s; 16 steps per 2-bar chord)
    let motif: [Option<f32>; 16] = [
        Some(74.0), None, Some(69.0), None, Some(72.0), None, Some(76.0), None,
        Some(77.0), None, Some(76.0), Some(74.0), Some(69.0), None, Some(72.0), None,
    ];

    let mut pad_phases_l = [0.0_f32; 4];
    let mut pad_phases_r = [0.25_f32; 4];
    let mut sub_phase = 0.0_f32;
    let mut kick_phase = 0.0_f32;
    let mut lp_pad_l = LowPass2::new();
    let mut lp_pad_r = LowPass2::new();
    let mut lp_shaker = LowPass2::new();
    let mut delay = StereoDelay::new(beat_secs * 0.75);
    let mut rng = NoiseGen(0x8833_2211);

    let mut out_l = Vec::with_capacity(total_samples);
    let mut out_r = Vec::with_capacity(total_samples);

    let eighth_samples = (beat_secs * 0.5 * BGM_SR_F).round() as usize;
    let beat_samples = (beat_secs * BGM_SR_F).round() as usize;

    for i in 0..total_samples {
        let bar_idx = (i / bar_samples) % loop_bars;
        let prog_idx = (bar_idx / 2) % 4;
        let chord = chords[prog_idx];
        let chord_sample = i % (bar_samples * 2);
        let chord_t = (chord_sample as f32) / ((bar_samples * 2) as f32);

        // Soft pad breath & stereo detune
        let pad_env = ((chord_t / 0.05).min(1.0) * ((1.0 - chord_t) / 0.04).min(1.0)).max(0.25);
        let beat_frac = ((i % beat_samples) as f32) / (beat_samples as f32);
        let sidechain = 0.72 + 0.28 * beat_frac.min(0.4) / 0.4;

        let mut p_l = 0.0_f32;
        let mut p_r = 0.0_f32;
        for (vi, &midi) in chord.iter().enumerate() {
            let base_f = midi_hz(midi);
            let detune = 1.0 + (vi as f32 - 1.5) * 0.0022;
            pad_phases_l[vi] = (pad_phases_l[vi] + base_f * detune / BGM_SR_F).fract();
            pad_phases_r[vi] = (pad_phases_r[vi] + base_f / detune / BGM_SR_F).fract();
            let pan_l = 0.38 + 0.14 * ((vi as f32) / 3.0);
            let pan_r = 0.62 - 0.14 * ((vi as f32) / 3.0);
            p_l += warm_pad_osc(pad_phases_l[vi]) * pan_l * 0.22;
            p_r += warm_pad_osc(pad_phases_r[vi]) * pan_r * 0.22;
        }
        let pad_cutoff = 560.0 + 240.0 * (TAU * (i as f32) / (bar_samples as f32 * 4.0)).sin();
        let pad_l = lp_pad_l.step(p_l, pad_cutoff, 0.70) * pad_env * sidechain;
        let pad_r = lp_pad_r.step(p_r, pad_cutoff, 0.70) * pad_env * sidechain;

        // Velvety sub-bass
        let sub_f = midi_hz(bass_notes[prog_idx]);
        sub_phase = (sub_phase + sub_f / BGM_SR_F).fract();
        let sub = sub_bass(sub_phase) * 0.26 * (0.68 + 0.32 * sidechain);

        // Soft warm dojo kick on beat 1 and gentle syncopated beat 2.5
        let pos_in_bar = i % bar_samples;
        let kick_hit = if pos_in_bar < beat_samples / 2 {
            pos_in_bar as f32 / BGM_SR_F
        } else {
            let sync_start = (beat_samples as f32 * 2.5) as usize;
            if pos_in_bar >= sync_start && pos_in_bar < sync_start + beat_samples / 2 {
                (pos_in_bar - sync_start) as f32 / BGM_SR_F
            } else {
                1.0
            }
        };
        let kick = if kick_hit < 0.20 {
            let f_k = 44.0 + 52.0 * (-kick_hit * 28.0).exp();
            kick_phase = (kick_phase + f_k / BGM_SR_F).fract();
            (kick_phase * TAU).sin() * (-kick_hit * 14.0).exp() * (kick_hit / 0.004).min(1.0) * 0.34
        } else {
            kick_phase = 0.0;
            0.0
        };

        // Delicate brushed off-beat pulse
        let eighth_pos = (i % eighth_samples) as f32 / BGM_SR_F;
        let eighth_idx = (i / eighth_samples) % 8;
        let shaker_env = if eighth_idx % 2 == 1 {
            (-eighth_pos * 34.0).exp() * (eighth_pos / 0.003).min(1.0) * 0.045
        } else {
            0.0
        };
        let shaker = lp_shaker.step(rng.next_signed(), 2_200.0, 0.75) * shaker_env;

        // Koto/Bell pentatonic melody with stereo ping-pong delay
        let step_idx = (i / eighth_samples) % 16;
        let note_t = (i % eighth_samples) as f32 / BGM_SR_F;
        let melody_raw = motif[step_idx]
            .map(|m| plucked_koto(note_t, midi_hz(m)) * 0.22)
            .unwrap_or(0.0);
        let (wet_l, wet_r) = delay.process(melody_raw * 0.65, melody_raw * 0.45, 0.38, 1_350.0, 0.55);

        let mix_l = pad_l + sub + kick + shaker * 0.8 + melody_raw * 0.6 + wet_l;
        let mix_r = pad_r + sub + kick + shaker * 1.1 + melody_raw * 0.45 + wet_r;
        out_l.push((mix_l * 0.85).tanh());
        out_r.push((mix_r * 0.85).tanh());
    }

    finalize_seamless_stereo(
        out_l,
        out_r,
        preroll_bars * bar_samples,
        loop_bars * bar_samples,
        0.74,
    )
}

/// Arena Combat Theme: 120 BPM, 8 bars (16.0 s), D Phrygian Cyber-Dojo Drive.
fn synth_bgm_arena() -> (Vec<f32>, Vec<f32>) {
    let bpm = 120.0_f32;
    let beat_secs = 60.0 / bpm; // 0.50s
    let bar_samples = (beat_secs * 4.0 * BGM_SR_F).round() as usize;
    let preroll_bars = 2usize;
    let loop_bars = 8usize;
    let total_samples = (preroll_bars + loop_bars) * bar_samples;

    // 8 bars Phrygian progression (1 chord per bar): Dm -> Eb -> Dm -> C -> Dm -> Eb -> Bb -> A7sus4
    let bass_roots: [f32; 8] = [38.0, 39.0, 38.0, 36.0, 38.0, 39.0, 34.0, 33.0];
    let pads: [[f32; 3]; 8] = [
        [50.0, 57.0, 65.0],
        [51.0, 58.0, 67.0],
        [50.0, 57.0, 64.0],
        [48.0, 55.0, 62.0],
        [50.0, 57.0, 65.0],
        [51.0, 58.0, 67.0],
        [46.0, 53.0, 62.0],
        [45.0, 52.0, 64.0],
    ];

    // Energetic 16-step per bar melodic hook alternating across 2-bar phrases
    let lead_a: [Option<f32>; 16] = [
        Some(62.0), None, Some(65.0), None, Some(69.0), None, Some(70.0), None,
        Some(69.0), None, Some(65.0), Some(64.0), Some(62.0), None, Some(60.0), None,
    ];
    let lead_b: [Option<f32>; 16] = [
        Some(63.0), None, Some(67.0), None, Some(70.0), None, Some(74.0), None,
        Some(72.0), None, Some(69.0), Some(67.0), Some(64.0), None, Some(65.0), None,
    ];

    let sixteenth_samples = (beat_secs * 0.25 * BGM_SR_F).round() as usize;
    let beat_samples = (beat_secs * BGM_SR_F).round() as usize;

    let mut pad_ph_l = [0.0_f32; 3];
    let mut pad_ph_r = [0.2_f32; 3];
    let mut bass_ph = 0.0_f32;
    let mut kick_ph = 0.0_f32;
    let mut snare_ph = 0.0_f32;
    let mut lp_pad_l = LowPass2::new();
    let mut lp_pad_r = LowPass2::new();
    let mut lp_bass = LowPass2::new();
    let mut lp_snare = LowPass2::new();
    let mut lp_hat = LowPass2::new();
    let mut delay = StereoDelay::new(beat_secs * 0.75);
    let mut rng = NoiseGen(0x55AA_7733);

    let mut out_l = Vec::with_capacity(total_samples);
    let mut out_r = Vec::with_capacity(total_samples);

    for i in 0..total_samples {
        let bar_idx = (i / bar_samples) % loop_bars;
        let pos_in_bar = i % bar_samples;
        let step16 = (pos_in_bar / sixteenth_samples) % 16;
        let step_t = (pos_in_bar % sixteenth_samples) as f32 / BGM_SR_F;

        // Rolling 16th octave bassline
        let root_m = bass_roots[bar_idx];
        let oct_up = matches!(step16, 2 | 5 | 7 | 10 | 13 | 15);
        let bass_f = midi_hz(root_m + if oct_up { 12.0 } else { 0.0 });
        bass_ph = (bass_ph + bass_f / BGM_SR_F).fract();
        let bass_gate = (-step_t * 11.0).exp() * (step_t / 0.003).min(1.0);
        let bass_raw = sub_bass(bass_ph) + tri_wave(bass_ph) * 0.22;
        let bass_cut = 420.0 + 480.0 * (-step_t * 14.0).exp();
        let bass = lp_bass.step(bass_raw, bass_cut, 0.90) * bass_gate * 0.40;

        // Warm wide arena pad chords with quarter-note pump
        let beat_frac = (i % beat_samples) as f32 / (beat_samples as f32);
        let pump = 0.68 + 0.32 * (beat_frac / 0.35).min(1.0);
        let chord = pads[bar_idx];
        let mut p_l = 0.0_f32;
        let mut p_r = 0.0_f32;
        for (vi, &m) in chord.iter().enumerate() {
            let f = midi_hz(m);
            let det = 1.0 + (vi as f32 - 1.0) * 0.0028;
            pad_ph_l[vi] = (pad_ph_l[vi] + f * det / BGM_SR_F).fract();
            pad_ph_r[vi] = (pad_ph_r[vi] + f / det / BGM_SR_F).fract();
            p_l += warm_pad_osc(pad_ph_l[vi]) * 0.24;
            p_r += warm_pad_osc(pad_ph_r[vi]) * 0.24;
        }
        let pad_l = lp_pad_l.step(p_l, 980.0, 0.72) * pump;
        let pad_r = lp_pad_r.step(p_r, 980.0, 0.72) * pump;

        // Driving punchy kick on beats 1, 2, 3, 4 (with extra ghost kick on step 14 in bars 3 & 7)
        let is_kick_step = matches!(step16, 0 | 4 | 8 | 12) || (matches!(bar_idx, 3 | 7) && step16 == 14);
        let kick = if is_kick_step && step_t < 0.14 {
            let kf = 46.0 + 95.0 * (-step_t * 36.0).exp();
            kick_ph = (kick_ph + kf / BGM_SR_F).fract();
            (kick_ph * TAU).sin() * (-step_t * 18.0).exp() * (step_t / 0.002).min(1.0) * 0.44
        } else {
            if step_t < 0.001 {
                kick_ph = 0.0;
            }
            0.0
        };

        // Crisp dark snare on beats 2 & 4 (steps 4 & 12)
        let is_snare_step = matches!(step16, 4 | 12);
        let snare = if is_snare_step && step_t < 0.14 {
            let sf = 175.0 + 90.0 * (-step_t * 42.0).exp();
            snare_ph = (snare_ph + sf / BGM_SR_F).fract();
            let body = (snare_ph * TAU).sin() * (-step_t * 24.0).exp() * 0.20;
            let burst = lp_snare.step(rng.next_signed(), 2_200.0, 0.85) * (-step_t * 28.0).exp() * 0.18;
            (body + burst) * (step_t / 0.002).min(1.0)
        } else {
            0.0
        };

        // Soft rhythmic hats on offbeats
        let hat = if step16 % 2 == 1 {
            let env = (-step_t * 55.0).exp() * (step_t / 0.0015).min(1.0) * 0.055;
            lp_hat.step(rng.next_signed(), 3_600.0, 0.9) * env
        } else {
            0.0
        };

        // Phrygian hero pluck hook + ping-pong delay
        let motif = if bar_idx % 2 == 0 { &lead_a } else { &lead_b };
        let lead_raw = motif[step16]
            .map(|m| plucked_koto(step_t, midi_hz(m)) * 0.28)
            .unwrap_or(0.0);
        let (wet_l, wet_r) = delay.process(lead_raw * 0.45, lead_raw * 0.65, 0.34, 1_700.0, 0.48);

        let mix_l = pad_l + bass + kick + snare * 0.95 + hat * 0.85 + lead_raw * 0.65 + wet_l;
        let mix_r = pad_r + bass + kick + snare * 1.05 + hat * 1.15 + lead_raw * 0.50 + wet_r;
        out_l.push((mix_l * 0.82).tanh());
        out_r.push((mix_r * 0.82).tanh());
    }

    finalize_seamless_stereo(
        out_l,
        out_r,
        preroll_bars * bar_samples,
        loop_bars * bar_samples,
        0.78,
    )
}

fn write_stereo_wav(path: &Path, left: &[f32], right: &[f32]) -> Result<(), Box<dyn std::error::Error>> {
    let spec = WavSpec {
        channels: 2,
        sample_rate: BGM_SR,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::create(path, spec)?;
    for (&l, &r) in left.iter().zip(right.iter()) {
        let li = (l.clamp(-1.0, 1.0) * (i16::MAX as f32)) as i16;
        let ri = (r.clamp(-1.0, 1.0) * (i16::MAX as f32)) as i16;
        writer.write_sample(li)?;
        writer.write_sample(ri)?;
    }
    writer.finalize()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = Path::new("mods/base/audio/bgm");
    fs::create_dir_all(out_dir)?;

    let (menu_l, menu_r) = synth_bgm_menu();
    let menu_path = out_dir.join("bgm_menu_01.wav");
    write_stereo_wav(&menu_path, &menu_l, &menu_r)?;
    println!(
        "wrote {} ({} stereo frames @ {} Hz, {:.1}s)",
        menu_path.display(),
        menu_l.len(),
        BGM_SR,
        menu_l.len() as f32 / BGM_SR_F
    );

    let (arena_l, arena_r) = synth_bgm_arena();
    let arena_path = out_dir.join("bgm_arena_01.wav");
    write_stereo_wav(&arena_path, &arena_l, &arena_r)?;
    println!(
        "wrote {} ({} stereo frames @ {} Hz, {:.1}s)",
        arena_path.display(),
        arena_l.len(),
        BGM_SR,
        arena_l.len() as f32 / BGM_SR_F
    );

    Ok(())
}
