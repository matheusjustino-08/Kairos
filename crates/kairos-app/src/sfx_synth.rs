use std::f32::consts::TAU;
use std::io::Cursor;

use hound::{SampleFormat, WavSpec, WavWriter};

pub const SFX_SAMPLE_RATE: u32 = 44_100;
/// -1.5 dB linear amplitude (`10^(-1.5 / 20)`).
pub const TARGET_PEAK_LINEAR: f32 = 0.841_395;

struct XorNoise(u32);

impl XorNoise {
    fn next_bipolar(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x.max(1);
        ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }
}

/// Simple deterministic state-variable filter for warm noise sculpting.
struct SvFilter {
    lp: f32,
    bp: f32,
}

impl SvFilter {
    const fn new() -> Self {
        Self { lp: 0.0, bp: 0.0 }
    }

    #[inline]
    fn step(&mut self, input: f32, cutoff_hz: f32, resonance_q: f32, sr: f32) -> (f32, f32, f32) {
        let f = (2.0 * (std::f32::consts::PI * cutoff_hz.clamp(30.0, sr * 0.42) / sr).sin())
            .min(0.92);
        let q = resonance_q.clamp(0.5, 12.0);
        let hp = input - self.lp - self.bp / q;
        self.bp += f * hp;
        self.lp += f * self.bp;
        (self.lp, self.bp, hp)
    }
}

#[inline]
fn sample_len(secs: f32) -> usize {
    ((SFX_SAMPLE_RATE as f32) * secs).round().max(1.0) as usize
}

/// Applies optional 2 ms edge fades, removes DC offset, and normalizes peak to `target_peak`.
pub fn condition_audio_buffer(
    samples: &mut [f32],
    sample_rate: u32,
    target_peak_linear: f32,
    apply_2ms_fades: bool,
) {
    if samples.is_empty() {
        return;
    }

    for s in samples.iter_mut() {
        if !s.is_finite() {
            *s = 0.0;
        }
    }

    if apply_2ms_fades {
        let fade_samples = (((sample_rate.max(8_000) as f32) * 0.002).round() as usize)
            .max(1)
            .min(samples.len() / 2);
        for (i, s) in samples.iter_mut().take(fade_samples).enumerate() {
            let t = (i as f32) / (fade_samples as f32);
            *s *= t;
        }
        let len = samples.len();
        for (i, s) in samples.iter_mut().skip(len - fade_samples).enumerate() {
            let t = ((fade_samples.saturating_sub(i + 1)) as f32) / (fade_samples as f32);
            *s *= t.max(0.0);
        }
    }

    let sum: f64 = samples.iter().map(|&s| s as f64).sum();
    let mean = (sum / (samples.len() as f64)) as f32;
    for s in samples.iter_mut() {
        *s -= mean;
    }

    let peak = samples
        .iter()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak > 1e-6 && target_peak_linear > 0.0 {
        let scale = target_peak_linear / peak;
        for s in samples.iter_mut() {
            *s = (*s * scale).clamp(-1.0, 1.0);
        }
    }
}

fn finish_sfx(mut samples: Vec<f32>, peak: f32) -> Vec<f32> {
    condition_audio_buffer(&mut samples, SFX_SAMPLE_RATE, peak, true);
    samples
}

/// Light whoosh: fast dry air cut (no white-noise hiss tail).
pub fn synth_whoosh_light() -> Vec<f32> {
    let n = sample_len(0.095);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x9E37_79B9);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let env = (t / 0.14).min(1.0) * (1.0 - t).powf(2.1);
        let center_hz = 1600.0 * (-t * 2.8).exp() + 280.0;
        let (_, bp, _) = svf.step(rng.next_bipolar(), center_hz, 2.2, sr);
        let f_tone = 310.0 - 210.0 * t;
        phase += TAU * f_tone / sr;
        out.push((bp * 1.15 + phase.sin() * 0.28) * env);
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.85)
}

/// Heavy whoosh: deeper displaced mass + fast low-mid air sweep.
pub fn synth_whoosh_heavy() -> Vec<f32> {
    let n = sample_len(0.155);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x7B19_A4C3);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let env = (t / 0.18).min(1.0) * (1.0 - t).powf(1.85);
        let center_hz = 950.0 * (-t * 2.4).exp() + 180.0;
        let (lp, bp, _) = svf.step(rng.next_bipolar(), center_hz, 1.8, sr);
        let f_sub = 135.0 * (-t * 1.6).exp() + 55.0;
        phase += TAU * f_sub / sr;
        out.push(((lp * 0.45 + bp * 0.95) + (phase.sin() * 1.25).tanh() * 0.45) * env);
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.90)
}

/// Light hit: dry crisp snap transient + tight punch body.
pub fn synth_hit_light() -> Vec<f32> {
    let n = sample_len(0.092);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x1F2E_3D4C);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let freq = 64.0 + 180.0 * (-sec * 52.0).exp();
        phase += TAU * freq / sr;
        let body = (phase.sin() * 1.35).tanh() * (-sec * 28.0).exp();
        let (_, bp, _) = svf.step(rng.next_bipolar(), 1950.0 * (-sec * 25.0).exp() + 420.0, 1.6, sr);
        let snap = bp * (-sec * 75.0).exp() * 0.95;
        let transient_ping = (TAU * 920.0 * sec).sin() * (-sec * 160.0).exp() * 0.65;
        out.push((body * 0.85 + snap + transient_ping).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.94)
}

/// Medium hit: double-textured meaty snap + low punch tail.
pub fn synth_hit_medium() -> Vec<f32> {
    let n = sample_len(0.145);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x3E4D_5C6B);
    let mut svf = SvFilter::new();
    let mut phase_sub = 0.0_f32;
    let mut phase_mid = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let f_sub = 52.0 + 165.0 * (-sec * 38.0).exp();
        phase_sub += TAU * f_sub / sr;
        phase_mid += TAU * (215.0 + 90.0 * (-sec * 48.0).exp()) / sr;
        let (lp, bp, _) = svf.step(rng.next_bipolar(), 1450.0 * (-sec * 22.0).exp() + 300.0, 1.4, sr);
        let sub = (phase_sub.sin() * 1.5).tanh() * (-sec * 18.0).exp();
        let crack = (bp * 0.85 + phase_mid.sin() * 0.35 + lp * 0.25) * (-sec * 42.0).exp();
        let atk = (sec / 0.0012).min(1.0);
        out.push(((sub * 0.90 + crack * 0.85) * atk).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.96)
}

/// Heavy hit: authoritative 60-105 Hz sub-bass chest thump + sharp physical impact + warm tail.
pub fn synth_hit_heavy() -> Vec<f32> {
    let n = sample_len(0.22);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xA55A_3131);
    let mut svf_crack = SvFilter::new();
    let mut svf_tail = SvFilter::new();
    let mut phase_sub = 0.0_f32;
    let mut phase_body = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        // Layered sub punch 115 Hz -> 48 Hz
        let f_sub = 48.0 + 125.0 * (-sec * 28.0).exp();
        let f_body = 96.0 + 180.0 * (-sec * 45.0).exp();
        phase_sub += TAU * f_sub / sr;
        phase_body += TAU * f_body / sr;

        let noise = rng.next_bipolar();
        let (_, crack_bp, _) = svf_crack.step(noise, 1750.0 * (-sec * 30.0).exp() + 360.0, 1.5, sr);
        let (tail_lp, _, _) = svf_tail.step(noise, 380.0, 0.8, sr);

        let sub_layer = (phase_sub.sin() * 1.75).tanh() * (-sec * 11.5).exp();
        let punch_layer = (phase_body.sin() * 1.3).tanh() * (-sec * 26.0).exp() * 0.65;
        let transient = crack_bp * (-sec * 52.0).exp() * 1.15;
        let tail = tail_lp * (-sec * 14.0).exp() * 0.42;
        out.push((sub_layer * 0.95 + punch_layer + transient + tail).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR)
}

/// Block: firm damped wood/iron knock (zero shrill ringing).
pub fn synth_block() -> Vec<f32> {
    let n = sample_len(0.11);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xCAFE_BEEF);
    let mut svf = SvFilter::new();
    let mut phase_sub = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        phase_sub += TAU * (82.0 + 95.0 * (-sec * 65.0).exp()) / sr;
        let modes = (TAU * 192.0 * sec).sin() * 0.55
            + (TAU * 342.0 * sec).sin() * 0.35
            + (TAU * 528.0 * sec).sin() * 0.20;
        let (lp, _, _) = svf.step(rng.next_bipolar(), 620.0, 1.0, sr);
        let knock = modes * (-sec * 38.0).exp();
        let thud = phase_sub.sin() * (-sec * 34.0).exp() * 0.72;
        let grit = lp * (-sec * 70.0).exp() * 0.55;
        out.push((knock + thud + grit).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.88)
}

/// Perfect Parry: signature crystalline metallic clash + bright harmonic ring + sub drop.
pub fn synth_perfect_parry() -> Vec<f32> {
    let n = sample_len(0.295);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x41AA_9077);
    let mut svf = SvFilter::new();
    let mut phase_sub = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        // 1) Crisp metallic strike transient + chime partials
        let mod_fm = (TAU * 680.0 * sec).sin() * 2.2 * (-sec * 42.0).exp();
        let ring = (TAU * 1360.0 * sec + mod_fm).sin() * (-sec * 9.5).exp() * 0.85
            + (TAU * 2045.0 * sec).sin() * (-sec * 12.0).exp() * 0.58
            + (TAU * 3190.0 * sec).sin() * (-sec * 20.0).exp() * 0.42
            + (TAU * 4620.0 * sec).sin() * (-sec * 34.0).exp() * 0.22;

        // 2) Spark noise burst at impact moment
        let (_, hp_spark, _) = svf.step(rng.next_bipolar(), 3400.0, 2.0, sr);
        let spark = hp_spark * (-sec * 65.0).exp() * 0.55;

        // 3) Tight sub drop anchoring the parry
        let f_sub = 52.0 + 130.0 * (-sec * 32.0).exp();
        phase_sub += TAU * f_sub / sr;
        let sub_drop = (phase_sub.sin() * 1.4).tanh() * (-sec * 18.0).exp() * 0.65;

        out.push((ring + spark + sub_drop).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.98)
}

/// Guard Break: multi-burst shield fracture + deep bass crater impact.
pub fn synth_guard_break() -> Vec<f32> {
    let n = sample_len(0.34);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xDEAD_7741);
    let mut svf_crack = SvFilter::new();
    let mut phase_sub = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let f_sub = 38.0 + 125.0 * (-sec * 17.0).exp();
        phase_sub += TAU * f_sub / sr;
        let boom = (phase_sub.sin() * 1.8).tanh() * (-sec * 7.8).exp() * 0.85;

        // Staggered fracture impulses at 0ms, 38ms, 74ms
        let burst_env = (-sec * 28.0).exp()
            + if sec > 0.038 {
                (-(sec - 0.038) * 32.0).exp() * 0.72
            } else {
                0.0
            }
            + if sec > 0.074 {
                (-(sec - 0.074) * 36.0).exp() * 0.55
            } else {
                0.0
            };
        let (_, crack, _) = svf_crack.step(rng.next_bipolar(), 2200.0, 1.8, sr);
        let ring = ((TAU * 485.0 * sec).sin() * 0.5 + (TAU * 790.0 * sec).sin() * 0.4) * (-sec * 16.0).exp();
        out.push((boom + crack * burst_env * 0.75 + ring * 0.42).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR)
}

/// Snap-Step: fast pressurized directional dash (~120 ms).
pub fn synth_snap_step() -> Vec<f32> {
    let n = sample_len(0.115);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x5512_88AA);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let sec = (i as f32) / sr;
        let freq = 105.0 + 230.0 * (1.0 - t).powf(2.2);
        phase += TAU * freq / sr;
        let (_, bp, _) = svf.step(rng.next_bipolar(), 1100.0 * (1.0 - t * 0.65), 1.5, sr);
        let air = bp * (t / 0.10).min(1.0) * (1.0 - t).powf(1.6) * 0.95;
        let core = (phase.sin() * 1.2).tanh() * (-sec * 34.0).exp() * 0.58;
        out.push((air + core).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.84)
}

/// Kairós Cancel: crisp mechanical time-lock snap + upward harmonic surge + clean 80Hz sub pulse.
pub fn synth_kairos_cancel() -> Vec<f32> {
    let n = sample_len(0.225);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x9090_1234);
    let mut svf = SvFilter::new();
    let mut phase_a = 0.0_f32;
    let mut phase_b = 0.0_f32;
    let mut phase_sub = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let sec = (i as f32) / sr;
        let fa = 240.0 + 720.0 * t.powf(0.55);
        let fb = 1080.0 - 520.0 * t;
        phase_a += TAU * fa / sr;
        phase_b += TAU * fb / sr;
        phase_sub += TAU * (78.0 + 60.0 * (-sec * 42.0).exp()) / sr;

        let (_, bp, _) = svf.step(rng.next_bipolar(), 2600.0, 2.2, sr);
        let tick = bp * (-sec * 95.0).exp() * 0.75;
        let sweep = (phase_a.sin() * 0.52 + phase_b.sin() * 0.36) * (-sec * 10.5).exp();
        let sub = (phase_sub.sin() * 1.5).tanh() * (-sec * 22.0).exp() * 0.75;
        out.push((tick + sweep + sub).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.95)
}

/// Round announcement: deep resonant arena strike.
pub fn synth_round_announce() -> Vec<f32> {
    let n = sample_len(0.26);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let f1 = (TAU * 185.0 * sec).sin() * 0.62 * (-sec * 7.5).exp();
        let f2 = (TAU * 370.0 * sec).sin() * 0.30 * (-sec * 11.0).exp();
        let sub = (TAU * 92.5 * sec).sin() * 0.45 * (-sec * 9.0).exp();
        out.push((f1 + f2 + sub).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.88)
}

/// Fight cue: sharp blade draw + confident mid-low strike.
pub fn synth_fight_slash() -> Vec<f32> {
    let n = sample_len(0.205);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x51A5_7788);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let t = (sec / 0.205).min(1.0);
        phase += TAU * (220.0 + 680.0 * t.powf(0.7)) / sr;
        let (_, bp, _) = svf.step(rng.next_bipolar(), 2400.0 * (1.0 - t * 0.4), 1.8, sr);
        let cut = bp * (-sec * 18.0).exp() * 0.72;
        let tonal = phase.sin() * (-sec * 10.5).exp() * 0.52;
        out.push((cut + tonal).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.92)
}

/// KO Boom: heavy sub-bass detonation + filtered debris tail.
pub fn synth_ko_boom() -> Vec<f32> {
    let n = sample_len(0.58);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xDE4D_BEEF);
    let mut svf = SvFilter::new();
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let pitch = 34.0 + 115.0 * (-sec * 7.2).exp();
        phase += TAU * pitch / sr;
        let sub = (phase.sin() * 1.9).tanh() * (-sec * 3.4).exp();
        let (lp_crunch, bp_snap, _) =
            svf.step(rng.next_bipolar(), 850.0 * (-sec * 6.0).exp() + 140.0, 1.1, sr);
        let tail = lp_crunch * (-sec * 5.2).exp() * 0.65 + bp_snap * (-sec * 18.0).exp() * 0.55;
        out.push((sub * 0.92 + tail).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR)
}

/// UI Hover: subtle ultra-dry mechanical micro-tick (no piercing beep).
pub fn synth_ui_hover() -> Vec<f32> {
    let n = sample_len(0.022);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x1122_3344);
    let mut svf = SvFilter::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let (_, bp, _) = svf.step(rng.next_bipolar(), 1900.0, 2.4, sr);
        let body = (TAU * 360.0 * sec).sin() * (-sec * 190.0).exp() * 0.55;
        let tick = bp * (-sec * 240.0).exp() * 0.65;
        out.push(body + tick);
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.45)
}

/// UI Confirm: modern tactile two-stage damped switch latch.
pub fn synth_ui_confirm() -> Vec<f32> {
    let n = sample_len(0.058);
    let sr = SFX_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x4455_6677);
    let mut svf = SvFilter::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let (_, bp, _) = svf.step(rng.next_bipolar(), 1600.0, 2.0, sr);
        let latch_a = ((TAU * 420.0 * sec).sin() * 0.6 + bp * 0.4) * (-sec * 95.0).exp();
        let latch_b = if sec >= 0.018 {
            let d = sec - 0.018;
            (TAU * 630.0 * d).sin() * (-d * 78.0).exp() * 0.72
        } else {
            0.0
        };
        out.push((latch_a + latch_b).tanh());
    }
    finish_sfx(out, TARGET_PEAK_LINEAR * 0.68)
}

pub fn encode_wav_i16_bytes(samples: &[f32], sample_rate: u32) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::<u8>::new());
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    {
        let mut writer =
            WavWriter::new(&mut cursor, spec).map_err(|e| format!("wav header: {e}"))?;
        for &s in samples {
            let clamped = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let q = (clamped * (i16::MAX as f32)).round() as i16;
            writer
                .write_sample(q)
                .map_err(|e| format!("wav write_sample: {e}"))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("wav finalize: {e}"))?;
    }
    Ok(cursor.into_inner())
}
