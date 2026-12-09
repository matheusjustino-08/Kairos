use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use kairos_mod::{BaseModPack, SfxConfig, SoundtrackConfig};
use kairos_sim::{SimConfig, SimEvent, SimEventKind};
use lewton::inside_ogg::OggStreamReader;

use crate::settings::{AudioChannel, AudioSettings};
use crate::sfx_synth::{
    SFX_SAMPLE_RATE, TARGET_PEAK_LINEAR, condition_audio_buffer, synth_block, synth_fight_slash,
    synth_guard_break, synth_hit_heavy, synth_hit_light, synth_hit_medium, synth_kairos_cancel,
    synth_ko_boom, synth_perfect_parry, synth_round_announce, synth_snap_step, synth_ui_confirm,
    synth_ui_hover, synth_whoosh_heavy, synth_whoosh_light,
};

pub const SYNTH_SAMPLE_RATE: u32 = SFX_SAMPLE_RATE;
const MAX_ACTIVE_VOICES: usize = 20;
const MAX_SAME_SFX_ACTIVE: usize = 2;
const MAX_DECODED_SAMPLES: usize = (SYNTH_SAMPLE_RATE as usize) * 600;
const BGM_CROSSFADE_SECS: f32 = 0.45;
const BGM_DUCK_FACTOR: f32 = 0.75;
const BGM_DUCK_HOLD_SECS: f32 = 0.18;
/// -4.5 dB headroom-friendly ceiling for background music so combat/UI SFX breathe cleanly.
const BGM_TARGET_PEAK_LINEAR: f32 = 0.595_662;

/// Layered physical/modal combat and UI SFX catalog.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SfxId {
    Whoosh,
    WhooshHeavy,
    HitLight,
    HitMedium,
    HitHeavy,
    Block,
    PerfectParry,
    GuardBreak,
    SnapStep,
    KairosCancel,
    RoundAnnounce,
    FightSlash,
    KoBoom,
    SuperFlash,
    UiHover,
    UiConfirm,
}

impl SfxId {
    pub const ALL: [Self; 16] = [
        Self::Whoosh,
        Self::WhooshHeavy,
        Self::HitLight,
        Self::HitMedium,
        Self::HitHeavy,
        Self::Block,
        Self::PerfectParry,
        Self::GuardBreak,
        Self::SnapStep,
        Self::KairosCancel,
        Self::RoundAnnounce,
        Self::FightSlash,
        Self::KoBoom,
        Self::SuperFlash,
        Self::UiHover,
        Self::UiConfirm,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Whoosh => "sfx_whoosh",
            Self::WhooshHeavy => "sfx_whoosh_heavy",
            Self::HitLight => "sfx_hit_light",
            Self::HitMedium => "sfx_hit_medium",
            Self::HitHeavy => "sfx_hit_heavy",
            Self::Block => "sfx_block",
            Self::PerfectParry => "sfx_perfect_parry",
            Self::GuardBreak => "sfx_guard_break",
            Self::SnapStep => "sfx_snap_step",
            Self::KairosCancel => "sfx_kairos_cancel",
            Self::RoundAnnounce => "sfx_round_announce",
            Self::FightSlash => "sfx_fight_slash",
            Self::KoBoom => "sfx_ko_boom",
            Self::SuperFlash => "sfx_super_flash",
            Self::UiHover => "sfx_ui_hover",
            Self::UiConfirm => "sfx_ui_confirm",
        }
    }

    fn config_aliases(self) -> &'static [&'static str] {
        match self {
            Self::Whoosh => &["whoosh_light", "whoosh", "sfx_whoosh"],
            Self::WhooshHeavy => &["whoosh_heavy", "sfx_whoosh_heavy"],
            Self::HitLight => &["hit_light", "sfx_hit_light"],
            Self::HitMedium => &["hit_medium", "sfx_hit_medium"],
            Self::HitHeavy => &["hit_heavy", "sfx_hit_heavy"],
            Self::Block => &["block", "sfx_block"],
            Self::PerfectParry => &["perfect_parry", "sfx_perfect_parry"],
            Self::GuardBreak => &["guard_break", "sfx_guard_break"],
            Self::SnapStep => &["snap_step", "sfx_snap_step"],
            Self::KairosCancel => &["kairos_cancel", "sfx_kairos_cancel"],
            Self::RoundAnnounce => &["round_announce", "sfx_round_announce"],
            Self::FightSlash => &["fight_slash", "sfx_fight_slash"],
            Self::KoBoom => &["ko_boom", "sfx_ko_boom"],
            Self::SuperFlash => &["super_flash", "sfx_super_flash"],
            Self::UiHover => &["ui_hover", "sfx_ui_hover"],
            Self::UiConfirm => &["ui_confirm", "sfx_ui_confirm"],
        }
    }

    fn bank_index(self) -> usize {
        match self {
            Self::Whoosh => 0,
            Self::WhooshHeavy => 1,
            Self::HitLight => 2,
            Self::HitMedium => 3,
            Self::HitHeavy => 4,
            Self::Block => 5,
            Self::PerfectParry => 6,
            Self::GuardBreak => 7,
            Self::SnapStep => 8,
            Self::KairosCancel => 9,
            Self::RoundAnnounce => 10,
            Self::FightSlash => 11,
            Self::KoBoom => 12,
            Self::SuperFlash => 13,
            Self::UiHover => 14,
            Self::UiConfirm => 15,
        }
    }

    /// Pitch and gain variation half-ranges `(pitch_spread, gain_spread)`.
    pub const fn dynamic_variation(self) -> (f32, f32) {
        match self {
            Self::Whoosh
            | Self::WhooshHeavy
            | Self::HitLight
            | Self::HitMedium
            | Self::Block
            | Self::SnapStep => (0.065, 0.06),
            Self::HitHeavy
            | Self::PerfectParry
            | Self::GuardBreak
            | Self::KairosCancel
            | Self::RoundAnnounce
            | Self::FightSlash
            | Self::KoBoom
            | Self::SuperFlash => (0.03, 0.04),
            Self::UiHover | Self::UiConfirm => (0.015, 0.02),
        }
    }

    pub const fn triggers_bgm_duck(self) -> bool {
        matches!(
            self,
            Self::PerfectParry
                | Self::GuardBreak
                | Self::KairosCancel
                | Self::KoBoom
                | Self::SuperFlash
        )
    }
}

#[derive(Clone)]
struct AudioClip {
    samples: Arc<[f32]>,
    sample_rate: u32,
}

#[derive(Clone)]
struct StereoClip {
    left: Arc<[f32]>,
    right: Arc<[f32]>,
    sample_rate: u32,
}

struct SfxBank {
    clips: [AudioClip; 16],
    gains: [f32; 16],
    pitches: [f32; 16],
}

impl SfxBank {
    fn generate() -> Self {
        let clip = |buf: Vec<f32>| AudioClip {
            samples: Arc::from(buf),
            sample_rate: SYNTH_SAMPLE_RATE,
        };
        Self {
            clips: [
                clip(synth_whoosh_light()),
                clip(synth_whoosh_heavy()),
                clip(synth_hit_light()),
                clip(synth_hit_medium()),
                clip(synth_hit_heavy()),
                clip(synth_block()),
                clip(synth_perfect_parry()),
                clip(synth_guard_break()),
                clip(synth_snap_step()),
                clip(synth_kairos_cancel()),
                clip(synth_round_announce()),
                clip(synth_fight_slash()),
                clip(synth_ko_boom()),
                clip(synth_kairos_cancel()),
                clip(synth_ui_hover()),
                clip(synth_ui_confirm()),
            ],
            gains: [1.0; 16],
            pitches: [1.0; 16],
        }
    }

    pub fn buffer(&self, id: SfxId) -> Arc<[f32]> {
        Arc::clone(&self.clips[id.bank_index()].samples)
    }

    pub fn clip(&self, id: SfxId) -> &AudioClip {
        &self.clips[id.bank_index()]
    }

    pub fn entry_scale(&self, id: SfxId) -> (f32, f32) {
        let idx = id.bank_index();
        (self.gains[idx], self.pitches[idx])
    }

    pub fn with_overrides(
        &self,
        pack: &BaseModPack,
        sfx_cfg: &SfxConfig,
        target_sample_rate: u32,
    ) -> Self {
        let mut out = Self {
            clips: self.clips.clone(),
            gains: [1.0; 16],
            pitches: [1.0; 16],
        };
        let target_sr = target_sample_rate.max(8_000);
        for id in SfxId::ALL {
            let entry = id
                .config_aliases()
                .iter()
                .find_map(|key| sfx_cfg.entries.get(*key));
            if let Some(entry) = entry {
                if !entry.path.is_empty()
                    && let Some((_, bytes)) = pack.resolve_audio_bytes(&entry.path)
                    && let Some(decoded) =
                        decode_audio_bytes_to_mono_resampled(&bytes, target_sr, false)
                {
                    out.clips[id.bank_index()] = AudioClip {
                        samples: Arc::from(decoded),
                        sample_rate: target_sr,
                    };
                }
                out.gains[id.bank_index()] = entry.gain.clamp(0.0, 2.0);
                out.pitches[id.bank_index()] = entry.pitch.clamp(0.5, 2.0);
            }
        }
        out
    }
}

/// High-level screen/combat soundtrack selection state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BgmCue {
    Silent,
    Menu,
    FighterSelect,
    Battle {
        arena_id: String,
        fighter_id: Option<String>,
        round_seed: u64,
    },
    Victory,
}

/// Fast audio-thread-only SplitMix64 PRNG for non-repetitive SFX jitter.
struct AudioRng(u64);

impl AudioRng {
    fn next_signed(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let unit = ((z >> 40) as f32) / 16_777_215.0;
        unit * 2.0 - 1.0
    }
}

struct ActiveVoice {
    id: Option<SfxId>,
    samples: Arc<[f32]>,
    cursor: f64,
    step: f64,
    gain: f32,
}

struct BgmLayer {
    left: Arc<[f32]>,
    right: Arc<[f32]>,
    sample_rate: u32,
    cursor: f64,
    step: f64,
    env: f32,
    fading_out: bool,
}

/// Lock-guarded polyphonic resampler + looping stereo BGM mixer + ducking + soft limiter.
pub struct VoiceMixer {
    voices: Vec<ActiveVoice>,
    bgm_active: Option<BgmLayer>,
    bgm_fading: Option<BgmLayer>,
    bgm_current_key: Option<String>,
    bgm_target_gain: f32,
    bgm_current_gain: f32,
    duck_hold_samples: u32,
    duck_gain: f32,
    out_sample_rate: u32,
    rng: AudioRng,
}

impl Default for VoiceMixer {
    fn default() -> Self {
        Self {
            voices: Vec::new(),
            bgm_active: None,
            bgm_fading: None,
            bgm_current_key: None,
            bgm_target_gain: 0.56,
            bgm_current_gain: 0.56,
            duck_hold_samples: 0,
            duck_gain: 1.0,
            out_sample_rate: SYNTH_SAMPLE_RATE,
            rng: AudioRng(0xCAFE_4B41_4952_0123),
        }
    }
}

#[inline]
fn soft_limit_sample(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < 1e-6 {
        return 0.0;
    }
    let a = x.abs();
    if a <= 0.78 {
        x
    } else {
        x.signum() * (0.78 + 0.20 * ((a - 0.78) / 0.20).tanh()).min(0.98)
    }
}

impl VoiceMixer {
    pub fn set_out_sample_rate(&mut self, sr: u32) {
        self.out_sample_rate = sr.max(8_000);
        if let Some(layer) = &mut self.bgm_active {
            layer.step = (layer.sample_rate.max(8_000) as f64) / (self.out_sample_rate as f64);
        }
        if let Some(layer) = &mut self.bgm_fading {
            layer.step = (layer.sample_rate.max(8_000) as f64) / (self.out_sample_rate as f64);
        }
    }

    pub fn trigger_bgm_duck(&mut self) {
        self.duck_hold_samples =
            ((self.out_sample_rate as f32) * BGM_DUCK_HOLD_SECS).round().max(1.0) as u32;
    }

    pub fn bgm_duck_gain(&self) -> f32 {
        self.duck_gain
    }

    pub fn push_voice(&mut self, samples: Arc<[f32]>, out_sample_rate: u32, pitch: f32, gain: f32) {
        self.push_voice_with_meta(samples, SYNTH_SAMPLE_RATE, out_sample_rate, pitch, gain, None);
    }

    fn push_voice_with_meta(
        &mut self,
        samples: Arc<[f32]>,
        buf_sample_rate: u32,
        out_sample_rate: u32,
        pitch: f32,
        gain: f32,
        id: Option<SfxId>,
    ) -> (f32, f32) {
        if samples.is_empty() || gain <= 0.0001 {
            return (pitch, gain);
        }

        // Prevent UI hover/confirm stacking blast (monophonic per UI SFX cue).
        if matches!(id, Some(SfxId::UiHover | SfxId::UiConfirm)) {
            self.voices.retain(|v| v.id != id);
        } else if let Some(target_id) = id {
            let mut active_same = self.voices.iter().filter(|v| v.id == Some(target_id)).count();
            while active_same >= MAX_SAME_SFX_ACTIVE {
                if let Some(pos) = self.voices.iter().position(|v| v.id == Some(target_id)) {
                    self.voices.remove(pos);
                    active_same -= 1;
                } else {
                    break;
                }
            }
        }

        if self.voices.len() >= MAX_ACTIVE_VOICES {
            self.voices.remove(0);
        }

        let (pitch_spread, gain_spread) = id.map(SfxId::dynamic_variation).unwrap_or((0.0, 0.0));
        let jitter_pitch = 1.0 + self.rng.next_signed() * pitch_spread;
        let jitter_gain = 1.0 + self.rng.next_signed() * gain_spread;

        if id.is_some_and(SfxId::triggers_bgm_duck) {
            self.trigger_bgm_duck();
        }

        let final_pitch = (pitch * jitter_pitch).clamp(0.5, 2.0);
        let final_gain = (gain * jitter_gain).clamp(0.0, 2.0);
        let step = ((buf_sample_rate.max(8_000) as f64) / (out_sample_rate.max(8_000) as f64))
            * (final_pitch as f64);

        self.voices.push(ActiveVoice {
            id,
            samples,
            cursor: 0.0,
            step,
            gain: final_gain,
        });
        (final_pitch, final_gain)
    }

    pub fn set_bgm_gain(&mut self, gain: f32) {
        self.bgm_target_gain = if gain.is_finite() {
            gain.clamp(0.0, 1.5)
        } else {
            0.0
        };
    }

    pub fn switch_bgm(&mut self, key: &str, clip: Option<(Arc<[f32]>, Arc<[f32]>, u32)>) {
        if self.bgm_current_key.as_deref() == Some(key) {
            return;
        }
        self.bgm_current_key = Some(key.to_owned());
        if let Some(mut old) = self.bgm_active.take() {
            old.fading_out = true;
            self.bgm_fading = Some(old);
        }
        if let Some((left, right, buf_sr)) = clip.filter(|(l, r, _)| !l.is_empty() && !r.is_empty())
        {
            let sr = buf_sr.max(8_000);
            let step = (sr as f64) / (self.out_sample_rate.max(8_000) as f64);
            self.bgm_active = Some(BgmLayer {
                left,
                right,
                sample_rate: sr,
                cursor: 0.0,
                step,
                env: 0.0,
                fading_out: false,
            });
        }
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn has_active_bgm(&self) -> bool {
        self.bgm_active.is_some()
    }

    fn step_bgm_layer(layer: &mut BgmLayer, fade_delta: f32) -> (f32, f32, bool) {
        let len = layer.left.len().min(layer.right.len());
        if len == 0 {
            return (0.0, 0.0, true);
        }
        if layer.fading_out {
            layer.env = (layer.env - fade_delta).max(0.0);
        } else {
            layer.env = (layer.env + fade_delta).min(1.0);
        }
        let idx = (layer.cursor as usize) % len;
        let next_idx = (idx + 1) % len;
        let frac = (layer.cursor - layer.cursor.floor()) as f32;
        let l0 = layer.left[idx];
        let l1 = layer.left[next_idx];
        let r0 = layer.right[idx];
        let r1 = layer.right[next_idx];
        let out_l = (l0 + (l1 - l0) * frac) * layer.env;
        let out_r = (r0 + (r1 - r0) * frac) * layer.env;
        layer.cursor += layer.step;
        if layer.cursor >= len as f64 {
            layer.cursor -= len as f64;
        }
        let finished = layer.fading_out && layer.env <= 0.0001;
        (out_l, out_r, finished)
    }

    pub fn render_stereo_frame(&mut self) -> (f32, f32) {
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        let sr_f = self.out_sample_rate.max(8_000) as f32;
        let gain_slew = 1.0 / (sr_f * 0.05).max(1.0);
        self.bgm_current_gain += (self.bgm_target_gain - self.bgm_current_gain) * gain_slew;

        // Smooth BGM ducking envelope: 4 ms down during hold, 80 ms recovery after hold expires.
        let duck_target = if self.duck_hold_samples > 0 {
            self.duck_hold_samples -= 1;
            BGM_DUCK_FACTOR
        } else {
            1.0
        };
        let duck_slew = if duck_target < self.duck_gain {
            1.0 / (sr_f * 0.004).max(1.0)
        } else {
            1.0 / (sr_f * 0.080).max(1.0)
        };
        self.duck_gain += (duck_target - self.duck_gain) * duck_slew;

        let effective_bgm_gain = self.bgm_current_gain * self.duck_gain * 0.44;
        let fade_delta = 1.0 / (sr_f * BGM_CROSSFADE_SECS).max(1.0);
        if let Some(layer) = &mut self.bgm_active {
            let (sl, sr_sample, _) = Self::step_bgm_layer(layer, fade_delta);
            sum_l += sl * effective_bgm_gain;
            sum_r += sr_sample * effective_bgm_gain;
        }
        if let Some(layer) = &mut self.bgm_fading {
            let (sl, sr_sample, done) = Self::step_bgm_layer(layer, fade_delta);
            sum_l += sl * effective_bgm_gain;
            sum_r += sr_sample * effective_bgm_gain;
            if done {
                self.bgm_fading = None;
            }
        }

        let mut i = 0usize;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            let idx = v.cursor as usize;
            if idx >= v.samples.len() {
                self.voices.swap_remove(i);
                continue;
            }
            let frac = (v.cursor - (idx as f64)) as f32;
            let s0 = v.samples[idx];
            let s1 = v.samples.get(idx + 1).copied().unwrap_or(0.0);
            let sfx = (s0 + (s1 - s0) * frac) * v.gain;
            sum_l += sfx;
            sum_r += sfx;
            v.cursor += v.step;
            if (v.cursor as usize) >= v.samples.len() {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        (soft_limit_sample(sum_l), soft_limit_sample(sum_r))
    }

    pub fn render_mono_sample(&mut self) -> f32 {
        let (l, r) = self.render_stereo_frame();
        (l + r) * 0.5
    }
}

/// Decodes `.wav` (`hound`) or `.ogg` Vorbis (`lewton`) into stereo `target_sample_rate` `f32` PCM
/// using 4-point Catmull-Rom cubic resampling, shared-peak normalization, and smooth loop-seam edges for BGM.
pub fn decode_audio_bytes_to_stereo_resampled(
    bytes: &[u8],
    target_sample_rate: u32,
    is_bgm: bool,
) -> Option<(Vec<f32>, Vec<f32>)> {
    if bytes.len() < 16 {
        return None;
    }
    let dst_sr = target_sample_rate.max(8_000);
    let (raw_l, raw_r, src_rate) = if bytes.starts_with(b"RIFF") {
        decode_wav_raw_stereo(bytes)?
    } else if bytes.starts_with(b"OggS") {
        decode_ogg_raw_stereo(bytes)?
    } else {
        decode_ogg_raw_stereo(bytes).or_else(|| decode_wav_raw_stereo(bytes))?
    };

    let mut left = resample_cubic(&raw_l, src_rate, dst_sr);
    let mut right = resample_cubic(&raw_r, src_rate, dst_sr);
    let peak_target = if is_bgm {
        BGM_TARGET_PEAK_LINEAR
    } else {
        TARGET_PEAK_LINEAR
    };
    condition_stereo_buffers(&mut left, &mut right, dst_sr, peak_target, is_bgm);
    Some((left, right))
}

fn condition_stereo_buffers(
    left: &mut [f32],
    right: &mut [f32],
    sample_rate: u32,
    target_peak_linear: f32,
    is_bgm_loop: bool,
) {
    let len = left.len().min(right.len());
    if len == 0 {
        return;
    }
    for s in left.iter_mut().chain(right.iter_mut()) {
        if !s.is_finite() {
            *s = 0.0;
        }
    }
    if is_bgm_loop {
        // Gentle 8 ms fade on loop boundaries only if start/end differ significantly, keeping loops click-free.
        let seam_delta = (left[0] - left[len - 1])
            .abs()
            .max((right[0] - right[len - 1]).abs());
        if seam_delta > 0.01 {
            let fade = (((sample_rate.max(8_000) as f32) * 0.008).round() as usize)
                .max(1)
                .min(len / 4);
            for i in 0..fade {
                let gain_in = (i as f32) / (fade as f32);
                let gain_out = ((fade - i - 1) as f32) / (fade as f32);
                left[i] *= gain_in;
                right[i] *= gain_in;
                left[len - fade + i] *= gain_out;
                right[len - fade + i] *= gain_out;
            }
        }
    }

    for buf in [&mut *left, &mut *right] {
        let sum: f64 = buf.iter().map(|&s| s as f64).sum();
        let mean = (sum / (buf.len() as f64)) as f32;
        for s in buf.iter_mut() {
            *s -= mean;
        }
    }

    let shared_peak = left
        .iter()
        .chain(right.iter())
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if shared_peak > 1e-6 && target_peak_linear > 0.0 {
        let scale = target_peak_linear / shared_peak;
        for s in left.iter_mut().chain(right.iter_mut()) {
            *s = (*s * scale).clamp(-1.0, 1.0);
        }
    }
}

/// Decodes `.wav` (`hound`) or `.ogg` Vorbis (`lewton`) into mono `target_sample_rate` `f32` PCM.
/// Applies DC offset removal, peak normalization (-1.5 dB), and 2 ms edge fades on SFX clips.
pub fn decode_audio_bytes_to_mono_resampled(
    bytes: &[u8],
    target_sample_rate: u32,
    is_bgm: bool,
) -> Option<Vec<f32>> {
    if bytes.len() < 16 {
        return None;
    }
    let dst_sr = target_sample_rate.max(8_000);
    let (raw_l, raw_r, src_rate) = if bytes.starts_with(b"RIFF") {
        decode_wav_raw_stereo(bytes)?
    } else if bytes.starts_with(b"OggS") {
        decode_ogg_raw_stereo(bytes)?
    } else {
        decode_ogg_raw_stereo(bytes).or_else(|| decode_wav_raw_stereo(bytes))?
    };

    let mono: Vec<f32> = raw_l
        .iter()
        .zip(raw_r.iter())
        .map(|(&l, &r)| (l + r) * 0.5)
        .collect();
    let mut resampled = resample_cubic(&mono, src_rate, dst_sr);
    if is_bgm {
        condition_audio_buffer(&mut resampled, dst_sr, BGM_TARGET_PEAK_LINEAR, false);
    } else {
        condition_audio_buffer(&mut resampled, dst_sr, TARGET_PEAK_LINEAR, true);
    }
    Some(resampled)
}

/// Convenience helper decoding `.wav`/`.ogg` into mono 44.1 kHz `f32` PCM.
pub fn decode_audio_bytes_to_mono_44k(bytes: &[u8]) -> Option<Vec<f32>> {
    decode_audio_bytes_to_mono_resampled(bytes, SYNTH_SAMPLE_RATE, false)
}

fn decode_wav_raw_stereo(bytes: &[u8]) -> Option<(Vec<f32>, Vec<f32>, u32)> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).ok()?;
    let spec = reader.spec();
    let channels = (spec.channels as usize).max(1);
    let src_rate = spec.sample_rate.max(8_000);
    let mut left = Vec::new();
    let mut right = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Float => {
            let mut frame_l = 0.0_f32;
            let mut frame_r = 0.0_f32;
            let mut ch = 0usize;
            for s in reader.into_samples::<f32>().flatten() {
                let sample = if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                if ch == 0 {
                    frame_l = sample;
                    if channels == 1 {
                        frame_r = sample;
                    }
                } else if ch == 1 {
                    frame_r = sample;
                }
                ch += 1;
                if ch == channels {
                    left.push(frame_l);
                    right.push(frame_r);
                    frame_l = 0.0;
                    frame_r = 0.0;
                    ch = 0;
                    if left.len() >= MAX_DECODED_SAMPLES {
                        break;
                    }
                }
            }
        }
        hound::SampleFormat::Int => {
            let max_val = ((1_i64 << (spec.bits_per_sample.clamp(8, 31) - 1)) as f32).max(1.0);
            let mut frame_l = 0.0_f32;
            let mut frame_r = 0.0_f32;
            let mut ch = 0usize;
            for s in reader.into_samples::<i32>().flatten() {
                let sample = ((s as f32) / max_val).clamp(-1.0, 1.0);
                if ch == 0 {
                    frame_l = sample;
                    if channels == 1 {
                        frame_r = sample;
                    }
                } else if ch == 1 {
                    frame_r = sample;
                }
                ch += 1;
                if ch == channels {
                    left.push(frame_l);
                    right.push(frame_r);
                    frame_l = 0.0;
                    frame_r = 0.0;
                    ch = 0;
                    if left.len() >= MAX_DECODED_SAMPLES {
                        break;
                    }
                }
            }
        }
    }
    if left.is_empty() {
        return None;
    }
    Some((left, right, src_rate))
}

fn decode_ogg_raw_stereo(bytes: &[u8]) -> Option<(Vec<f32>, Vec<f32>, u32)> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let channels = (reader.ident_hdr.audio_channels as usize).max(1);
    let src_rate = reader.ident_hdr.audio_sample_rate.max(8_000);
    let mut left = Vec::new();
    let mut right = Vec::new();
    while let Some(pkt) = reader.read_dec_packet_itl().ok()? {
        for frame in pkt.chunks_exact(channels) {
            let l = ((frame[0] as f32) / 32768.0).clamp(-1.0, 1.0);
            let r = if channels >= 2 {
                ((frame[1] as f32) / 32768.0).clamp(-1.0, 1.0)
            } else {
                l
            };
            left.push(l);
            right.push(r);
            if left.len() >= MAX_DECODED_SAMPLES {
                break;
            }
        }
        if left.len() >= MAX_DECODED_SAMPLES {
            break;
        }
    }
    if left.is_empty() {
        return None;
    }
    Some((left, right, src_rate))
}

/// High-fidelity 4-point Catmull-Rom cubic spline resampler (eliminates high-frequency linear aliasing).
pub fn resample_cubic(src: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src.is_empty() || src_rate == dst_rate {
        return src.to_vec();
    }
    let ratio = (src_rate as f64) / (dst_rate as f64);
    let out_len = ((src.len() as f64) / ratio)
        .round()
        .clamp(1.0, MAX_DECODED_SAMPLES as f64) as usize;
    let last = src.len() - 1;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = (pos as usize).min(last);
        let t = (pos - (idx as f64)) as f32;
        let y0 = src[idx.saturating_sub(1)];
        let y1 = src[idx];
        let y2 = src[(idx + 1).min(last)];
        let y3 = src[(idx + 2).min(last)];
        let t2 = t * t;
        let t3 = t2 * t;
        let sample = 0.5
            * ((2.0 * y1)
                + (-y0 + y2) * t
                + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
                + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3);
        out.push(sample.clamp(-1.0, 1.0));
    }
    out
}

pub fn resample_mono_linear(src: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    if src.is_empty() || src_rate == dst_rate {
        return src.to_vec();
    }
    let ratio = (src_rate as f64) / (dst_rate as f64);
    let out_len = ((src.len() as f64) / ratio)
        .round()
        .clamp(1.0, MAX_DECODED_SAMPLES as f64) as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = (pos as usize).min(src.len() - 1);
        let next = (idx + 1).min(src.len() - 1);
        let frac = (pos - (idx as f64)) as f32;
        out.push(src[idx] + (src[next] - src[idx]) * frac);
    }
    out
}

/// Hybrid audio engine decoding mod `.wav`/`.ogg` assets via `ModVfs` with procedural fallback.
pub struct AudioEngine {
    synth_bank: SfxBank,
    bank: SfxBank,
    soundtrack: SoundtrackConfig,
    bgm_cache: BTreeMap<String, StereoClip>,
    mixer: Arc<Mutex<VoiceMixer>>,
    last_bgm_state: Mutex<Option<(String, u32)>>,
    _stream: Option<Stream>,
    device_sample_rate: u32,
}

impl AudioEngine {
    /// Initializes audio output using the default system device, falling back cleanly to silent mode if unavailable.
    pub fn new() -> Self {
        let synth_bank = SfxBank::generate();
        let bank = SfxBank {
            clips: synth_bank.clips.clone(),
            gains: synth_bank.gains,
            pitches: synth_bank.pitches,
        };
        let mixer = Arc::new(Mutex::new(VoiceMixer::default()));
        let (stream, device_sample_rate) = match init_cpal_stream(Arc::clone(&mixer)) {
            Some((s, sr)) => {
                if let Ok(mut guard) = mixer.lock() {
                    guard.set_out_sample_rate(sr);
                }
                (Some(s), sr)
            }
            None => (None, SYNTH_SAMPLE_RATE),
        };
        Self {
            synth_bank,
            bank,
            soundtrack: SoundtrackConfig::default(),
            bgm_cache: BTreeMap::new(),
            mixer,
            last_bgm_state: Mutex::new(None),
            _stream: stream,
            device_sample_rate,
        }
    }

    /// Creates an offline/silent audio engine without opening hardware output devices (ideal for headless tests/CI).
    pub fn new_headless() -> Self {
        Self::new_headless_with_rate(SYNTH_SAMPLE_RATE)
    }

    pub fn new_headless_with_rate(sample_rate: u32) -> Self {
        let synth_bank = SfxBank::generate();
        let bank = SfxBank {
            clips: synth_bank.clips.clone(),
            gains: synth_bank.gains,
            pitches: synth_bank.pitches,
        };
        let mut mixer_inner = VoiceMixer::default();
        mixer_inner.set_out_sample_rate(sample_rate.max(8_000));
        Self {
            synth_bank,
            bank,
            soundtrack: SoundtrackConfig::default(),
            bgm_cache: BTreeMap::new(),
            mixer: Arc::new(Mutex::new(mixer_inner)),
            last_bgm_state: Mutex::new(None),
            _stream: None,
            device_sample_rate: sample_rate.max(8_000),
        }
    }

    /// Loads SFX overrides (`sfx.toml`) and soundtrack stereo `.wav`/`.ogg` tracks from `ModVfs`.
    pub fn load_pack_audio(&mut self, pack: &BaseModPack, active_fighter_id: Option<&str>) {
        let sfx_cfg = pack.effective_sfx_for(active_fighter_id);
        self.bank = self
            .synth_bank
            .with_overrides(pack, &sfx_cfg, self.device_sample_rate);
        self.soundtrack = pack.soundtrack.clone().clamped();
        self.bgm_cache.clear();

        let mut paths: Vec<String> = Vec::new();
        for opt in [
            self.soundtrack.menu.as_ref(),
            self.soundtrack.fighter_select.as_ref(),
            self.soundtrack.battle.as_ref(),
            self.soundtrack.victory.as_ref(),
        ] {
            if let Some(p) = opt {
                paths.push(p.clone());
            }
        }
        paths.extend(self.soundtrack.battle_playlist.iter().cloned());
        paths.extend(self.soundtrack.arena_overrides.values().cloned());
        paths.extend(self.soundtrack.fighter_themes.values().cloned());
        paths.sort();
        paths.dedup();

        for rel in paths {
            if let Some((_, bytes)) = pack.resolve_audio_bytes(&rel)
                && let Some((left, right)) =
                    decode_audio_bytes_to_stereo_resampled(&bytes, self.device_sample_rate, true)
            {
                self.bgm_cache.insert(
                    rel,
                    StereoClip {
                        left: Arc::from(left),
                        right: Arc::from(right),
                        sample_rate: self.device_sample_rate,
                    },
                );
            }
        }
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.bgm_current_key = None;
        }
        if let Ok(mut cached) = self.last_bgm_state.lock() {
            *cached = None;
        }
    }

    pub fn decoded_bgm_count(&self) -> usize {
        self.bgm_cache.len()
    }

    fn resolve_bgm_path(&self, cue: &BgmCue) -> Option<&str> {
        match cue {
            BgmCue::Silent => None,
            BgmCue::Menu => self
                .soundtrack
                .menu
                .as_deref()
                .or(self.soundtrack.fighter_select.as_deref()),
            BgmCue::FighterSelect => self
                .soundtrack
                .fighter_select
                .as_deref()
                .or(self.soundtrack.menu.as_deref()),
            BgmCue::Victory => self
                .soundtrack
                .victory
                .as_deref()
                .or(self.soundtrack.menu.as_deref()),
            BgmCue::Battle {
                arena_id,
                fighter_id,
                round_seed,
            } => {
                if let Some(fid) = fighter_id
                    && let Some(theme) = self.soundtrack.fighter_themes.get(fid)
                    && self.bgm_cache.contains_key(theme)
                {
                    return Some(theme.as_str());
                }
                if let Some(arena_bgm) = self.soundtrack.arena_overrides.get(arena_id)
                    && self.bgm_cache.contains_key(arena_bgm)
                {
                    return Some(arena_bgm.as_str());
                }
                if !self.soundtrack.battle_playlist.is_empty() {
                    let idx = (*round_seed as usize) % self.soundtrack.battle_playlist.len();
                    let cand = &self.soundtrack.battle_playlist[idx];
                    if self.bgm_cache.contains_key(cand) {
                        return Some(cand.as_str());
                    }
                }
                self.soundtrack
                    .battle
                    .as_deref()
                    .filter(|p| self.bgm_cache.contains_key(*p))
            }
        }
    }

    /// Updates continuous looping soundtrack playback and smooth crossfade for the active screen/focus.
    /// Skips locking the audio callback mutex unless track key or gain actually changed.
    pub fn update_bgm(&self, cue: &BgmCue, audio: &AudioSettings, window_focused: bool) {
        let gain = audio.effective_gain(AudioChannel::Bgm, window_focused)
            * self.soundtrack.volume_scale.clamp(0.0, 2.0);
        let quantized_gain = (gain.clamp(0.0, 2.0) * 10_000.0).round() as u32;
        let target_path = self.resolve_bgm_path(cue);
        let key = target_path.unwrap_or("__silent__");

        if let Ok(mut cached) = self.last_bgm_state.lock() {
            if let Some((prev_key, prev_gain)) = cached.as_ref()
                && prev_key == key
                && *prev_gain == quantized_gain
            {
                return;
            }
            *cached = Some((key.to_owned(), quantized_gain));
        }

        let clip = target_path
            .and_then(|p| self.bgm_cache.get(p))
            .map(|c| (Arc::clone(&c.left), Arc::clone(&c.right), c.sample_rate));
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_bgm_gain(gain);
            mixer.switch_bgm(key, clip);
        }
    }

    pub fn has_bgm_playing(&self) -> bool {
        self.mixer
            .lock()
            .map(|m| m.has_active_bgm())
            .unwrap_or(false)
    }

    pub fn bgm_duck_gain(&self) -> f32 {
        self.mixer.lock().map(|m| m.bgm_duck_gain()).unwrap_or(1.0)
    }

    pub fn has_output_device(&self) -> bool {
        self._stream.is_some()
    }

    pub fn buffer(&self, id: SfxId) -> Arc<[f32]> {
        self.bank.buffer(id)
    }

    pub fn active_voice_count(&self) -> usize {
        self.mixer
            .lock()
            .map(|m| m.active_voice_count())
            .unwrap_or(0)
    }

    pub fn render_sample_for_test(&self) -> f32 {
        self.mixer
            .lock()
            .map(|mut m| m.render_mono_sample())
            .unwrap_or(0.0)
    }

    pub fn render_stereo_for_test(&self) -> (f32, f32) {
        self.mixer
            .lock()
            .map(|mut m| m.render_stereo_frame())
            .unwrap_or((0.0, 0.0))
    }

    /// Plays a decoded or synthesized SFX routed through [`AudioChannel`] and `AudioSettings`.
    pub fn play_sfx(
        &self,
        id: SfxId,
        channel: AudioChannel,
        audio: &AudioSettings,
        window_focused: bool,
        pitch: f32,
    ) {
        let _ = self.play_sfx_measured(id, channel, audio, window_focused, pitch);
    }

    fn play_sfx_measured(
        &self,
        id: SfxId,
        channel: AudioChannel,
        audio: &AudioSettings,
        window_focused: bool,
        pitch: f32,
    ) -> Option<(f32, f32)> {
        let (entry_gain, entry_pitch) = self.bank.entry_scale(id);
        let gain = audio.effective_gain(channel, window_focused) * entry_gain;
        if gain <= 0.0001 {
            return None;
        }
        let clip = self.bank.clip(id);
        if let Ok(mut mixer) = self.mixer.lock() {
            return Some(mixer.push_voice_with_meta(
                Arc::clone(&clip.samples),
                clip.sample_rate,
                self.device_sample_rate,
                pitch * entry_pitch,
                gain,
                Some(id),
            ));
        }
        None
    }

    /// Pure mapping from deduplicated simulation event kind to `(SfxId, pitch_scale)`.
    pub fn sfx_for_sim_event(kind: &SimEventKind) -> Option<(SfxId, f32)> {
        Self::sfx_for_sim_event_with_cfg(kind, None)
    }

    /// Mapping from simulation event to `(SfxId, pitch_scale)`, optionally inspecting `SimConfig` move weight.
    pub fn sfx_for_sim_event_with_cfg(
        kind: &SimEventKind,
        cfg: Option<&SimConfig>,
    ) -> Option<(SfxId, f32)> {
        match kind {
            SimEventKind::AttackStarted { player, move_id } => {
                let heavy = cfg
                    .and_then(|c| c.fighter_move(*player as usize, *move_id))
                    .is_some_and(|m| m.damage >= 105 || m.guard_damage >= 240);
                if heavy {
                    Some((SfxId::WhooshHeavy, 1.0))
                } else {
                    Some((SfxId::Whoosh, 1.0))
                }
            }
            SimEventKind::ProjectileSpawned { .. } => Some((SfxId::Whoosh, 1.0)),
            SimEventKind::AttackHit { damage, .. } => {
                if *damage >= 110 {
                    Some((SfxId::HitHeavy, 1.0))
                } else if *damage >= 85 {
                    Some((SfxId::HitMedium, 1.0))
                } else {
                    Some((SfxId::HitLight, 1.0))
                }
            }
            SimEventKind::RingOut { .. } => Some((SfxId::HitHeavy, 0.88)),
            SimEventKind::AttackBlocked { .. } | SimEventKind::ProjectileClash { .. } => {
                Some((SfxId::Block, 1.0))
            }
            SimEventKind::PerfectParry { .. } | SimEventKind::ThrowTech { .. } => {
                Some((SfxId::PerfectParry, 1.0))
            }
            SimEventKind::GuardBroken { .. } => Some((SfxId::GuardBreak, 1.0)),
            SimEventKind::DashStarted { .. }
            | SimEventKind::DodgeStarted { .. }
            | SimEventKind::ThrowStarted { .. } => Some((SfxId::SnapStep, 1.0)),
            SimEventKind::KairosCancel { .. } | SimEventKind::ExActivated { .. } => {
                Some((SfxId::KairosCancel, 1.0))
            }
            SimEventKind::SuperActivated { .. } => Some((SfxId::SuperFlash, 1.0)),
            SimEventKind::ThrowCompleted { .. } | SimEventKind::GroundBounce { .. } => {
                Some((SfxId::HitHeavy, 1.0))
            }
            SimEventKind::Trade { .. } => Some((SfxId::HitMedium, 1.0)),
            SimEventKind::RoundStart { .. } => Some((SfxId::RoundAnnounce, 1.0)),
            SimEventKind::FightStart { .. } => Some((SfxId::FightSlash, 1.0)),
            SimEventKind::RoundKo { .. } | SimEventKind::TimeOver { .. } => {
                Some((SfxId::KoBoom, 1.0))
            }
            SimEventKind::MatchOver { .. }
            | SimEventKind::WallContact { .. }
            | SimEventKind::ModCustom { .. }
            | SimEventKind::None => None,
        }
    }

    /// Triggers combat SFX exclusively from deduplicated [`SimEvent`]s.
    pub fn ingest_sim_events(
        &self,
        events: &[SimEvent],
        audio: &AudioSettings,
        window_focused: bool,
    ) {
        self.ingest_sim_events_with_cfg(events, None, audio, window_focused);
    }

    pub fn ingest_sim_events_with_cfg(
        &self,
        events: &[SimEvent],
        cfg: Option<&SimConfig>,
        audio: &AudioSettings,
        window_focused: bool,
    ) {
        if events.is_empty() {
            return;
        }
        for evt in events {
            if let Some((id, base_pitch)) = Self::sfx_for_sim_event_with_cfg(&evt.kind, cfg) {
                self.play_sfx(id, AudioChannel::Sfx, audio, window_focused, base_pitch);
            }
        }
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn init_cpal_stream(mixer: Arc<Mutex<VoiceMixer>>) -> Option<(Stream, u32)> {
    let host = cpal::default_host();
    let device = host.default_output_device()?;
    let supported = device.default_output_config().ok()?;
    let sample_format = supported.sample_format();
    let config: StreamConfig = supported.into();
    let sample_rate = config.sample_rate;
    let channels = (config.channels as usize).max(1);

    let err_fn = |_err| {};
    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_output_stream(
                config,
                move |data: &mut [f32], _| {
                    fill_audio_frames(data.len() / channels, &mixer, |idx, l, r| {
                        write_stereo_slots(data, idx, channels, l, r, |v| v);
                    });
                },
                err_fn,
                None,
            )
            .ok()?,
        SampleFormat::I16 => device
            .build_output_stream(
                config,
                move |data: &mut [i16], _| {
                    fill_audio_frames(data.len() / channels, &mixer, |idx, l, r| {
                        write_stereo_slots(data, idx, channels, l, r, |v| {
                            (v.clamp(-1.0, 1.0) * (i16::MAX as f32)) as i16
                        });
                    });
                },
                err_fn,
                None,
            )
            .ok()?,
        SampleFormat::U16 => device
            .build_output_stream(
                config,
                move |data: &mut [u16], _| {
                    fill_audio_frames(data.len() / channels, &mixer, |idx, l, r| {
                        write_stereo_slots(data, idx, channels, l, r, |v| {
                            ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * (u16::MAX as f32)) as u16
                        });
                    });
                },
                err_fn,
                None,
            )
            .ok()?,
        _ => return None,
    };
    stream.play().ok()?;
    Some((stream, sample_rate))
}

#[inline]
fn write_stereo_slots<T: Copy>(
    data: &mut [T],
    frame_idx: usize,
    channels: usize,
    l: f32,
    r: f32,
    convert: impl Fn(f32) -> T,
) {
    let base = frame_idx * channels;
    if channels == 1 {
        if let Some(slot) = data.get_mut(base) {
            *slot = convert((l + r) * 0.5);
        }
        return;
    }
    let sl = convert(l);
    let sr = convert(r);
    for ch in 0..channels {
        if let Some(slot) = data.get_mut(base + ch) {
            *slot = if ch % 2 == 0 { sl } else { sr };
        }
    }
}

fn fill_audio_frames(
    frame_count: usize,
    mixer: &Arc<Mutex<VoiceMixer>>,
    mut write_frame: impl FnMut(usize, f32, f32),
) {
    if let Ok(mut guard) = mixer.lock() {
        for idx in 0..frame_count {
            let (l, r) = guard.render_stereo_frame();
            write_frame(idx, l, r);
        }
    } else {
        for idx in 0..frame_count {
            write_frame(idx, 0.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::TAU;

    use super::*;
    use crate::sfx_synth::encode_wav_i16_bytes;
    use hound::{WavSpec, WavWriter};
    use kairos_math::Vec3Fix;
    use kairos_sim::KairosCancelKind;

    #[test]
    fn all_ten_procedural_sfx_buffers_are_finite_bounded_and_audible() {
        let engine = AudioEngine::new_headless();
        for id in SfxId::ALL {
            let buf = engine.buffer(id);
            assert!(
                buf.len() > 500,
                "{} must contain audible PCM samples, len={}",
                id.slug(),
                buf.len()
            );
            let mut peak = 0.0_f32;
            let mut sum = 0.0_f64;
            let mut sq_sum = 0.0_f64;
            for &s in buf.iter() {
                assert!(s.is_finite(), "{} produced non-finite sample", id.slug());
                assert!(
                    (-1.0..=1.0).contains(&s),
                    "{} exceeded normalized range: {s}",
                    id.slug()
                );
                peak = peak.max(s.abs());
                sum += s as f64;
                sq_sum += (s as f64) * (s as f64);
            }
            let mean = (sum / (buf.len() as f64)).abs();
            let rms = (sq_sum / (buf.len() as f64)).sqrt();
            assert!(
                mean < 1e-3 && peak <= 0.86 && peak >= 0.15 && rms > 0.01,
                "{} failed audio conditioning: peak={peak}, rms={rms}, mean={mean}",
                id.slug()
            );
            // Edge fades avoid click/pop transients at start and end.
            assert!(buf[0].abs() < 0.05 && buf[buf.len() - 1].abs() < 0.05);
        }
    }

    #[test]
    fn resampler_accurately_converts_48k_to_44k_and_stereo_to_mono() {
        // Stereo 48 kHz sine WAV (Left=+A, Right=+0.5*A -> Mono avg = +0.75*A) resampled to 44.1 kHz.
        let src_rate = 48_000_u32;
        let frames = 4_800_usize; // 0.1s
        let mut cursor = Cursor::new(Vec::new());
        let spec = WavSpec {
            channels: 2,
            sample_rate: src_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        {
            let mut w = WavWriter::new(&mut cursor, spec).unwrap();
            for i in 0..frames {
                let s = (TAU * 440.0 * (i as f32) / (src_rate as f32)).sin();
                let l = (s * 0.8 * (i16::MAX as f32)) as i16;
                let r = (s * 0.4 * (i16::MAX as f32)) as i16;
                w.write_sample(l).unwrap();
                w.write_sample(r).unwrap();
            }
            w.finalize().unwrap();
        }
        let decoded = decode_audio_bytes_to_mono_44k(&cursor.into_inner()).expect("stereo 48k wav");
        // Expected 0.1s at 44.1 kHz = ~4410 samples (within +-2 samples)
        assert!(
            (decoded.len() as isize - 4410).abs() <= 2,
            "expected ~4410 resampled samples, got {}",
            decoded.len()
        );
        assert!(decoded.iter().all(|s| s.is_finite() && s.abs() <= 0.85));

        // 22.05 kHz -> 48 kHz roundtrip check via encoder
        let half_sr = 22_050_u32;
        let tone: Vec<f32> = (0..2205)
            .map(|i| (TAU * 330.0 * (i as f32) / (half_sr as f32)).sin() * 0.7)
            .collect();
        let bytes = encode_wav_i16_bytes(&tone, half_sr).unwrap();
        let up = decode_audio_bytes_to_mono_resampled(&bytes, 48_000, false).unwrap();
        assert!((up.len() as isize - 4800).abs() <= 2);
    }

    #[test]
    fn dynamic_pitch_gain_jitter_and_bgm_ducking_trigger_on_parry() {
        let engine = AudioEngine::new_headless();
        let settings = AudioSettings::default();
        let base_gain = settings.effective_gain(AudioChannel::Sfx, true);

        let mut pitches = Vec::new();
        let mut gains = Vec::new();
        for _ in 0..8 {
            let (p, g) = engine
                .play_sfx_measured(SfxId::HitLight, AudioChannel::Sfx, &settings, true, 1.0)
                .unwrap();
            let rel_g = g / base_gain;
            assert!((0.93..=1.07).contains(&p), "pitch variation out of range: {p}");
            assert!(
                (0.93..=1.07).contains(&rel_g),
                "gain variation out of range: {rel_g} (abs {g}, base {base_gain})"
            );
            pitches.push(p);
            gains.push(g);
        }
        let first_p = pitches[0];
        assert!(
            pitches.iter().any(|&p| (p - first_p).abs() > 0.002),
            "repeated hits must vary pitch dynamically"
        );

        // Perfect Parry triggers temporary ~25% BGM ducking.
        engine.play_sfx(SfxId::PerfectParry, AudioChannel::Sfx, &settings, true, 1.0);
        for _ in 0..400 {
            let _ = engine.render_sample_for_test();
        }
        assert!(
            engine.bgm_duck_gain() < 0.85,
            "PerfectParry should duck BGM gain (got {})",
            engine.bgm_duck_gain()
        );
        // After 0.35s without impact events, duck gain smoothly recovers back toward 1.0.
        for _ in 0..16_000 {
            let _ = engine.render_sample_for_test();
        }
        assert!(
            engine.bgm_duck_gain() > 0.96,
            "BGM ducking should release smoothly (got {})",
            engine.bgm_duck_gain()
        );
    }

    #[test]
    fn mixer_combines_voices_respects_unfocused_mute_and_soft_limits() {
        let engine = AudioEngine::new_headless();
        let mut settings = AudioSettings::default();
        settings.mute_unfocused = true;

        engine.ingest_sim_events(
            &[SimEvent {
                frame: 10,
                seq: 1,
                kind: SimEventKind::PerfectParry {
                    attacker: 1,
                    defender: 0,
                    move_id: 0,
                },
                pos: Vec3Fix::ZERO,
            }],
            &settings,
            false,
        );
        assert_eq!(engine.active_voice_count(), 0);

        engine.ingest_sim_events(
            &[
                SimEvent {
                    frame: 12,
                    seq: 2,
                    kind: SimEventKind::AttackHit {
                        attacker: 0,
                        defender: 1,
                        move_id: 0,
                        damage: 140,
                    },
                    pos: Vec3Fix::ZERO,
                },
                SimEvent {
                    frame: 13,
                    seq: 3,
                    kind: SimEventKind::KairosCancel {
                        player: 0,
                        kind: KairosCancelKind::Offensive,
                    },
                    pos: Vec3Fix::ZERO,
                },
                SimEvent {
                    frame: 14,
                    seq: 4,
                    kind: SimEventKind::DashStarted {
                        player: 0,
                        homing: false,
                    },
                    pos: Vec3Fix::ZERO,
                },
            ],
            &settings,
            true,
        );
        assert_eq!(engine.active_voice_count(), 3);

        let mut max_out = 0.0_f32;
        for _ in 0..256 {
            let s = engine.render_sample_for_test();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
            max_out = max_out.max(s.abs());
        }
        assert!(max_out > 0.05, "mixed combat voices must render audible output");
    }

    #[test]
    fn decodes_cc0_wav_and_ogg_from_base_mod_pack_and_loops_bgm() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let wav_names = [
            "whoosh_light.wav",
            "whoosh_heavy.wav",
            "hit_light.wav",
            "hit_medium.wav",
            "hit_heavy.wav",
            "block.wav",
            "perfect_parry.wav",
            "guard_break.wav",
            "snap_step.wav",
            "kairos_cancel.wav",
            "round_announce.wav",
            "fight_slash.wav",
            "ko_boom.wav",
            "ui_hover.wav",
            "ui_confirm.wav",
        ];
        for name in wav_names {
            let rel = format!("audio/sfx/{name}");
            let (_, bytes) = pack
                .resolve_audio_bytes(&rel)
                .unwrap_or_else(|| panic!("missing base sfx file {rel}"));
            let pcm = decode_audio_bytes_to_mono_44k(&bytes).expect("wav decode");
            let peak = pcm.iter().fold(0.0_f32, |a, &b| a.max(b.abs()));
            let mean = (pcm.iter().map(|&v| v as f64).sum::<f64>() / (pcm.len() as f64)).abs();
            assert!(
                pcm.len() > 500
                    && pcm.iter().all(|s| s.is_finite() && s.abs() <= 1.0)
                    && peak > 0.10
                    && peak <= 0.86
                    && mean < 1e-3,
                "{rel} failed PCM quality gate: len={}, peak={peak}, mean={mean}",
                pcm.len()
            );
        }

        let mut engine = AudioEngine::new_headless();
        engine.load_pack_audio(&pack, Some("kuro"));
        assert!(
            engine.decoded_bgm_count() >= 2,
            "base pack should decode at least menu and battle CC0 BGM tracks"
        );

        let settings = AudioSettings::default();
        engine.update_bgm(&BgmCue::Menu, &settings, true);
        assert!(engine.has_bgm_playing());
        let mut menu_peak = 0.0_f32;
        for _ in 0..1024 {
            let s = engine.render_sample_for_test();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
            menu_peak = menu_peak.max(s.abs());
        }
        assert!(menu_peak > 0.0005, "looping BGM must produce audible output");

        engine.update_bgm(
            &BgmCue::Battle {
                arena_id: "default".to_owned(),
                fighter_id: Some("kuro".to_owned()),
                round_seed: 7,
            },
            &settings,
            true,
        );
        assert!(engine.has_bgm_playing());
        for _ in 0..512 {
            let s = engine.render_sample_for_test();
            assert!(s.is_finite() && (-1.0..=1.0).contains(&s));
        }

        engine.update_bgm(&BgmCue::Menu, &settings, false);
        assert!(engine.has_bgm_playing());
    }

    #[test]
    fn rapid_ui_confirm_does_not_stack_or_clip_blast() {
        let engine = AudioEngine::new_headless();
        let settings = AudioSettings::default();
        for _ in 0..30 {
            engine.play_sfx(SfxId::UiConfirm, AudioChannel::Ui, &settings, true, 1.0);
        }
        assert!(
            engine.active_voice_count() <= 1,
            "UI confirm must replace instead of stacking 20 voices (got {})",
            engine.active_voice_count()
        );
        let mut peak = 0.0_f32;
        for _ in 0..2048 {
            let s = engine.render_sample_for_test();
            assert!(s.is_finite());
            peak = peak.max(s.abs());
        }
        assert!(peak > 0.05 && peak <= 0.90, "unexpected UI confirm peak {peak}");
    }

    #[test]
    fn stereo_bgm_renders_true_stereo_and_update_bgm_caches_cleanly() {
        let mut engine = AudioEngine::new_headless_with_rate(48_000);
        let pack = BaseModPack::load_default().expect("mods/base");
        engine.load_pack_audio(&pack, Some("kuro"));
        let mut settings = AudioSettings::default();
        engine.update_bgm(&BgmCue::Menu, &settings, true);
        assert!(engine.has_bgm_playing());

        let mut max_diff = 0.0_f32;
        for _ in 0..4_000 {
            let (l, r) = engine.render_stereo_for_test();
            assert!(l.is_finite() && r.is_finite());
            max_diff = max_diff.max((l - r).abs());
        }
        assert!(
            max_diff > 0.0005,
            "stereo BGM should preserve L/R width (max_diff={max_diff})"
        );

        // Repeated calls with unchanged settings hit cache cleanly
        engine.update_bgm(&BgmCue::Menu, &settings, true);
        settings.bgm_volume = 35;
        engine.update_bgm(&BgmCue::Menu, &settings, true);
        assert!(engine.has_bgm_playing());
    }
}
