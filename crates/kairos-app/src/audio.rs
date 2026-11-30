use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use kairos_sim::{SimEvent, SimEventKind};

use crate::settings::{AudioChannel, AudioSettings};

pub const SYNTH_SAMPLE_RATE: u32 = 44_100;
const MAX_ACTIVE_VOICES: usize = 16;

/// Procedural combat and UI SFX catalog synthesized entirely in memory at startup.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SfxId {
    Whoosh,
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
    UiHover,
    UiConfirm,
}

impl SfxId {
    pub const ALL: [Self; 14] = [
        Self::Whoosh,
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
        Self::UiHover,
        Self::UiConfirm,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Whoosh => "sfx_whoosh",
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
            Self::UiHover => "sfx_ui_hover",
            Self::UiConfirm => "sfx_ui_confirm",
        }
    }

    fn bank_index(self) -> usize {
        match self {
            Self::Whoosh => 0,
            Self::HitLight => 1,
            Self::HitMedium => 2,
            Self::HitHeavy => 3,
            Self::Block => 4,
            Self::PerfectParry => 5,
            Self::GuardBreak => 6,
            Self::SnapStep => 7,
            Self::KairosCancel => 8,
            Self::RoundAnnounce => 9,
            Self::FightSlash => 10,
            Self::KoBoom => 11,
            Self::UiHover => 12,
            Self::UiConfirm => 13,
        }
    }
}

struct SfxBank {
    buffers: [Arc<[f32]>; 14],
}

impl SfxBank {
    fn generate() -> Self {
        Self {
            buffers: [
                Arc::from(synth_whoosh()),
                Arc::from(synth_hit_light()),
                Arc::from(synth_hit_medium()),
                Arc::from(synth_hit_heavy()),
                Arc::from(synth_block()),
                Arc::from(synth_perfect_parry()),
                Arc::from(synth_guard_break()),
                Arc::from(synth_snap_step()),
                Arc::from(synth_kairos_cancel()),
                Arc::from(synth_round_announce()),
                Arc::from(synth_fight_slash()),
                Arc::from(synth_ko_boom()),
                Arc::from(synth_ui_hover()),
                Arc::from(synth_ui_confirm()),
            ],
        }
    }

    pub fn buffer(&self, id: SfxId) -> Arc<[f32]> {
        Arc::clone(&self.buffers[id.bank_index()])
    }
}

struct ActiveVoice {
    samples: Arc<[f32]>,
    cursor: f64,
    step: f64,
    gain: f32,
}

/// Lock-guarded polyphonic resampler + soft limiter fed by both gameplay events and UI interactions.
#[derive(Default)]
pub struct VoiceMixer {
    voices: Vec<ActiveVoice>,
}

impl VoiceMixer {
    pub fn push_voice(&mut self, samples: Arc<[f32]>, out_sample_rate: u32, pitch: f32, gain: f32) {
        if samples.is_empty() || gain <= 0.0001 {
            return;
        }
        if self.voices.len() >= MAX_ACTIVE_VOICES {
            self.voices.remove(0);
        }
        let step = ((SYNTH_SAMPLE_RATE as f64) / (out_sample_rate.max(8_000) as f64))
            * (pitch.clamp(0.5, 2.0) as f64);
        self.voices.push(ActiveVoice {
            samples,
            cursor: 0.0,
            step,
            gain: gain.clamp(0.0, 2.0),
        });
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn render_mono_sample(&mut self) -> f32 {
        if self.voices.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0_f32;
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
            sum += (s0 + (s1 - s0) * frac) * v.gain;
            v.cursor += v.step;
            if (v.cursor as usize) >= v.samples.len() {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        (sum * 0.85).tanh()
    }
}

/// Lightweight native audio synthesizer & mixer backed by `cpal` (falls back silently when headless).
pub struct AudioEngine {
    bank: SfxBank,
    mixer: Arc<Mutex<VoiceMixer>>,
    _stream: Option<Stream>,
    device_sample_rate: u32,
}

impl AudioEngine {
    /// Initializes audio output using the default system device, falling back cleanly to silent mode if unavailable.
    pub fn new() -> Self {
        let bank = SfxBank::generate();
        let mixer = Arc::new(Mutex::new(VoiceMixer::default()));
        let (stream, device_sample_rate) = match init_cpal_stream(Arc::clone(&mixer)) {
            Some((s, sr)) => (Some(s), sr),
            None => (None, SYNTH_SAMPLE_RATE),
        };
        Self {
            bank,
            mixer,
            _stream: stream,
            device_sample_rate,
        }
    }

    /// Creates an offline/silent audio engine without opening hardware output devices (ideal for headless tests/CI).
    pub fn new_headless() -> Self {
        Self {
            bank: SfxBank::generate(),
            mixer: Arc::new(Mutex::new(VoiceMixer::default())),
            _stream: None,
            device_sample_rate: SYNTH_SAMPLE_RATE,
        }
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

    /// Plays a synthesized SFX routed through the specified [`AudioChannel`] and `AudioSettings`.
    pub fn play_sfx(
        &self,
        id: SfxId,
        channel: AudioChannel,
        audio: &AudioSettings,
        window_focused: bool,
        pitch: f32,
    ) {
        let gain = audio.effective_gain(channel, window_focused);
        if gain <= 0.0001 {
            return;
        }
        let buf = self.bank.buffer(id);
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.push_voice(buf, self.device_sample_rate, pitch, gain);
        }
    }

    /// Pure mapping from deduplicated simulation event kind to procedural `(SfxId, pitch_scale)`.
    pub fn sfx_for_sim_event(kind: &SimEventKind) -> Option<(SfxId, f32)> {
        match kind {
            SimEventKind::AttackStarted { .. } | SimEventKind::ProjectileSpawned { .. } => {
                Some((SfxId::Whoosh, 1.0))
            }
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
            SimEventKind::PerfectParry { .. } => Some((SfxId::PerfectParry, 1.0)),
            SimEventKind::GuardBroken { .. } => Some((SfxId::GuardBreak, 1.0)),
            SimEventKind::DashStarted { .. } | SimEventKind::DodgeStarted { .. } => {
                Some((SfxId::SnapStep, 1.0))
            }
            SimEventKind::KairosCancel { .. } => Some((SfxId::KairosCancel, 1.0)),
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

    /// Triggers procedural combat SFX exclusively from deduplicated [`SimEvent`]s.
    pub fn ingest_sim_events(
        &self,
        events: &[SimEvent],
        audio: &AudioSettings,
        window_focused: bool,
    ) {
        if events.is_empty() {
            return;
        }
        for evt in events {
            if let Some((id, base_pitch)) = Self::sfx_for_sim_event(&evt.kind) {
                let micro_var = 1.0 + (((evt.seq % 5) as f32 - 2.0) * 0.015);
                self.play_sfx(
                    id,
                    AudioChannel::Sfx,
                    audio,
                    window_focused,
                    base_pitch * micro_var,
                );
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
                    fill_audio_frames(data.len() / channels, &mixer, |idx, sample| {
                        let base = idx * channels;
                        for ch in 0..channels {
                            if let Some(slot) = data.get_mut(base + ch) {
                                *slot = sample;
                            }
                        }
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
                    fill_audio_frames(data.len() / channels, &mixer, |idx, sample| {
                        let s = (sample.clamp(-1.0, 1.0) * (i16::MAX as f32)) as i16;
                        let base = idx * channels;
                        for ch in 0..channels {
                            if let Some(slot) = data.get_mut(base + ch) {
                                *slot = s;
                            }
                        }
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
                    fill_audio_frames(data.len() / channels, &mixer, |idx, sample| {
                        let s = ((sample.clamp(-1.0, 1.0) * 0.5 + 0.5) * (u16::MAX as f32)) as u16;
                        let base = idx * channels;
                        for ch in 0..channels {
                            if let Some(slot) = data.get_mut(base + ch) {
                                *slot = s;
                            }
                        }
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

fn fill_audio_frames(
    frame_count: usize,
    mixer: &Arc<Mutex<VoiceMixer>>,
    mut write_frame: impl FnMut(usize, f32),
) {
    if let Ok(mut guard) = mixer.lock() {
        for idx in 0..frame_count {
            let s = guard.render_mono_sample();
            write_frame(idx, s);
        }
    } else {
        for idx in 0..frame_count {
            write_frame(idx, 0.0);
        }
    }
}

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

fn finish_buffer(mut samples: Vec<f32>, target_peak: f32) -> Vec<f32> {
    let peak = samples
        .iter()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    if peak > 1e-5 {
        let scale = target_peak / peak;
        for s in &mut samples {
            *s = (*s * scale).clamp(-0.95, 0.95);
        }
    }
    samples
}

fn sample_len(secs: f32) -> usize {
    ((SYNTH_SAMPLE_RATE as f32) * secs).round().max(1.0) as usize
}

fn synth_whoosh() -> Vec<f32> {
    let n = sample_len(0.115);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x9E37_79B9);
    let mut lp = 0.0_f32;
    let mut prev_lp = 0.0_f32;
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let env = (t / 0.16).min(1.0) * (1.0 - t).powf(1.8);
        let cutoff = 0.08 + 0.42 * (1.0 - t);
        lp += cutoff * (rng.next_bipolar() - lp);
        let bp = lp - prev_lp * 0.72;
        prev_lp = lp;
        phase += TAU * (260.0 - 170.0 * t) / sr;
        out.push((bp * 1.45 + phase.sin() * 0.25) * env);
    }
    finish_buffer(out, 0.68)
}

fn synth_hit_light() -> Vec<f32> {
    let n = sample_len(0.095);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x1F2E_3D4C);
    let mut phase = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let freq = 58.0 + 145.0 * (-sec * 42.0).exp();
        phase += TAU * freq / sr;
        let body = phase.sin() * (-sec * 24.0).exp();
        let snap = rng.next_bipolar() * (-sec * 85.0).exp() * 0.65;
        let click = if i < 24 { 0.85 * (1.0 - i as f32 / 24.0) } else { 0.0 };
        out.push((body * 0.9 + snap + click).tanh());
    }
    finish_buffer(out, 0.82)
}

fn synth_hit_medium() -> Vec<f32> {
    let n = sample_len(0.145);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x3E4D_5C6B);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let freq = 46.0 + 135.0 * (-sec * 34.0).exp();
        phase += TAU * freq / sr;
        lp += 0.34 * (rng.next_bipolar() - lp);
        let body = (phase.sin() * 1.35).tanh() * (-sec * 18.0).exp();
        let crunch = lp * (-sec * 42.0).exp() * 0.72;
        let transient = if i < 32 { 0.80 * (1.0 - i as f32 / 32.0) } else { 0.0 };
        out.push((body * 0.92 + crunch + transient).tanh());
    }
    finish_buffer(out, 0.87)
}

fn synth_hit_heavy() -> Vec<f32> {
    let n = sample_len(0.21);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xA55A_3131);
    let mut phase_sub = 0.0_f32;
    let mut phase_mid = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let f_sub = 36.0 + 120.0 * (-sec * 26.0).exp();
        phase_sub += TAU * f_sub / sr;
        phase_mid += TAU * 230.0 / sr;
        lp += 0.28 * (rng.next_bipolar() - lp);
        let sub = (phase_sub.sin() * 1.65).tanh() * (-sec * 12.0).exp();
        let crunch = (phase_mid.sin() * 0.45 + lp * 0.85) * (-sec * 28.0).exp();
        out.push((sub * 0.9 + crunch).tanh());
    }
    finish_buffer(out, 0.92)
}

fn synth_block() -> Vec<f32> {
    let n = sample_len(0.115);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xCAFE_BEEF);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let ring = (TAU * 420.0 * sec).sin() * 0.55 + (TAU * 685.0 * sec).sin() * 0.45;
        let thud = (TAU * 95.0 * sec).sin() * (-sec * 42.0).exp() * 0.65;
        let transient = rng.next_bipolar() * (-sec * 110.0).exp() * 0.45;
        out.push(ring * (-sec * 34.0).exp() + thud + transient);
    }
    finish_buffer(out, 0.78)
}

fn synth_perfect_parry() -> Vec<f32> {
    let n = sample_len(0.28);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let fm = (TAU * 590.0 * sec).sin() * 1.8 * (-sec * 30.0).exp();
        let p1 = (TAU * 1180.0 * sec + fm).sin() * (-sec * 11.0).exp();
        let p2 = (TAU * 1770.0 * sec).sin() * 0.65 * (-sec * 14.0).exp();
        let p3 = (TAU * 2910.0 * sec).sin() * 0.45 * (-sec * 24.0).exp();
        let sub_snap = (TAU * 165.0 * sec).sin() * (-sec * 55.0).exp() * 0.40;
        let atk = (sec / 0.0025).min(1.0);
        out.push((p1 + p2 + p3 + sub_snap) * atk);
    }
    finish_buffer(out, 0.88)
}

fn synth_guard_break() -> Vec<f32> {
    let n = sample_len(0.32);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0xDEAD_7741);
    let mut phase_low = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let f_low = 30.0 + 95.0 * (-sec * 16.0).exp();
        phase_low += TAU * f_low / sr;
        lp += 0.35 * (rng.next_bipolar() - lp);
        let crack = (TAU * 310.0 * sec + (TAU * 473.0 * sec).sin() * 2.5).sin() * (-sec * 15.0).exp();
        let shatter = lp * (-sec * 11.0).exp();
        let boom = (phase_low.sin() * 1.8).tanh() * (-sec * 8.0).exp();
        out.push((boom * 0.75 + crack * 0.55 + shatter * 0.60).tanh());
    }
    finish_buffer(out, 0.92)
}

fn synth_snap_step() -> Vec<f32> {
    let n = sample_len(0.085);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut rng = XorNoise(0x5512_88AA);
    let mut phase = 0.0_f32;
    let mut lp = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let sec = (i as f32) / sr;
        let freq = 120.0 + 210.0 * (1.0 - t).powf(2.0);
        phase += TAU * freq / sr;
        lp += 0.32 * (rng.next_bipolar() - lp);
        let air = lp * (1.0 - t).powf(1.5) * 0.65;
        let servo = phase.sin() * (-sec * 36.0).exp() * 0.55;
        out.push(air + servo);
    }
    finish_buffer(out, 0.74)
}

fn synth_kairos_cancel() -> Vec<f32> {
    let n = sample_len(0.24);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut phase_a = 0.0_f32;
    let mut phase_b = 0.0_f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f32) / (n as f32);
        let sec = (i as f32) / sr;
        let fa = 220.0 + 660.0 * t.powf(0.65);
        let fb = 880.0 - 440.0 * t;
        phase_a += TAU * fa / sr;
        phase_b += TAU * fb / sr;
        let env = (sec / 0.004).min(1.0) * (-sec * 9.5).exp();
        let sub_lock = (TAU * 90.0 * sec).sin() * (-sec * 48.0).exp() * 0.60;
        out.push((phase_a.sin() * 0.55 + phase_b.sin() * 0.45) * env + sub_lock);
    }
    finish_buffer(out, 0.86)
}

fn synth_ui_hover() -> Vec<f32> {
    let n = sample_len(0.025);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let click = (TAU * 1420.0 * sec).sin() * (-sec * 150.0).exp();
        out.push(click);
    }
    finish_buffer(out, 0.45)
}

fn synth_ui_confirm() -> Vec<f32> {
    let n = sample_len(0.075);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let step1 = (TAU * 740.0 * sec).sin() * (-sec * 62.0).exp();
        let step2 = if sec >= 0.024 {
            (TAU * 1110.0 * (sec - 0.024)).sin() * (-(sec - 0.024) * 52.0).exp()
        } else {
            0.0
        };
        out.push(step1 * 0.55 + step2 * 0.70);
    }
    finish_buffer(out, 0.62)
}

fn synth_round_announce() -> Vec<f32> {
    let n = sample_len(0.28);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let bell = (TAU * 220.0 * sec).sin() * 0.55 + (TAU * 440.0 * sec).sin() * 0.30;
        let tail = (-sec * 7.2).exp();
        out.push(bell * tail);
    }
    finish_buffer(out, 0.80)
}

fn synth_fight_slash() -> Vec<f32> {
    let n = sample_len(0.22);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    let mut rng = XorNoise(0x51A5_7788);
    for i in 0..n {
        let sec = (i as f32) / sr;
        let t = (sec / 0.22).min(1.0);
        let freq = 260.0 + 780.0 * t;
        let noise = rng.next_bipolar() * (-sec * 16.0).exp() * 0.45;
        let sweep = (TAU * freq * sec).sin() * (-sec * 9.5).exp() * 0.65;
        out.push(sweep + noise);
    }
    finish_buffer(out, 0.85)
}

fn synth_ko_boom() -> Vec<f32> {
    let n = sample_len(0.65);
    let sr = SYNTH_SAMPLE_RATE as f32;
    let mut out = Vec::with_capacity(n);
    let mut rng = XorNoise(0xDE4D_BEEF);
    let mut phase = 0.0_f32;
    for i in 0..n {
        let sec = (i as f32) / sr;
        let pitch = 135.0 * (-sec * 5.0).exp() + 34.0;
        phase += TAU * pitch / sr;
        let sub = phase.sin() * (-sec * 2.8).exp() * 0.85;
        let crunch = rng.next_bipolar() * (-sec * 11.0).exp() * 0.55;
        out.push(sub + crunch);
    }
    finish_buffer(out, 0.92)
}

#[cfg(test)]
mod tests {
    use super::*;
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
            let mut sq_sum = 0.0_f32;
            for &s in buf.iter() {
                assert!(s.is_finite(), "{} produced non-finite sample", id.slug());
                assert!(
                    (-1.0..=1.0).contains(&s),
                    "{} exceeded normalized range: {s}",
                    id.slug()
                );
                peak = peak.max(s.abs());
                sq_sum += s * s;
            }
            let rms = (sq_sum / (buf.len() as f32)).sqrt();
            assert!(
                peak >= 0.15 && rms > 0.01,
                "{} signal too weak: peak={peak}, rms={rms}",
                id.slug()
            );
        }
    }

    #[test]
    fn mixer_combines_voices_respects_unfocused_mute_and_soft_limits() {
        let engine = AudioEngine::new_headless();
        let mut settings = AudioSettings::default();
        settings.mute_unfocused = true;

        // Unfocused window must mute events completely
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

        // Focused window queues SFX from deduplicated SimEvents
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
}
