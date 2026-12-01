use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use kairos_mod::{BaseModPack, SfxConfig, SoundtrackConfig};
use kairos_sim::{SimEvent, SimEventKind};
use lewton::inside_ogg::OggStreamReader;

use crate::settings::{AudioChannel, AudioSettings};

pub const SYNTH_SAMPLE_RATE: u32 = 44_100;
const MAX_ACTIVE_VOICES: usize = 16;
const MAX_DECODED_SAMPLES: usize = (SYNTH_SAMPLE_RATE as usize) * 600;
const BGM_CROSSFADE_SECS: f32 = 0.45;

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
    gains: [f32; 14],
    pitches: [f32; 14],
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
            gains: [1.0; 14],
            pitches: [1.0; 14],
        }
    }

    pub fn buffer(&self, id: SfxId) -> Arc<[f32]> {
        Arc::clone(&self.buffers[id.bank_index()])
    }

    pub fn entry_scale(&self, id: SfxId) -> (f32, f32) {
        let idx = id.bank_index();
        (self.gains[idx], self.pitches[idx])
    }

    pub fn with_overrides(&self, pack: &BaseModPack, sfx_cfg: &SfxConfig) -> Self {
        let mut out = Self {
            buffers: self.buffers.clone(),
            gains: [1.0; 14],
            pitches: [1.0; 14],
        };
        for id in SfxId::ALL {
            let full_slug = id.slug();
            let short_slug = full_slug.strip_prefix("sfx_").unwrap_or(full_slug);
            let entry = sfx_cfg
                .entries
                .get(short_slug)
                .or_else(|| sfx_cfg.entries.get(full_slug));
            if let Some(entry) = entry {
                if !entry.path.is_empty()
                    && let Some((_, bytes)) = pack.resolve_audio_bytes(&entry.path)
                    && let Some(decoded) = decode_audio_bytes_to_mono_44k(&bytes)
                {
                    out.buffers[id.bank_index()] = Arc::from(decoded);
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

struct ActiveVoice {
    samples: Arc<[f32]>,
    cursor: f64,
    step: f64,
    gain: f32,
}

struct BgmLayer {
    samples: Arc<[f32]>,
    cursor: f64,
    step: f64,
    env: f32,
    fading_out: bool,
}

/// Lock-guarded polyphonic resampler + looping BGM mixer + soft limiter.
pub struct VoiceMixer {
    voices: Vec<ActiveVoice>,
    bgm_active: Option<BgmLayer>,
    bgm_fading: Option<BgmLayer>,
    bgm_current_key: Option<String>,
    bgm_target_gain: f32,
    bgm_current_gain: f32,
    out_sample_rate: u32,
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
            out_sample_rate: SYNTH_SAMPLE_RATE,
        }
    }
}

impl VoiceMixer {
    pub fn set_out_sample_rate(&mut self, sr: u32) {
        self.out_sample_rate = sr.max(8_000);
        let step = (SYNTH_SAMPLE_RATE as f64) / (self.out_sample_rate as f64);
        if let Some(layer) = &mut self.bgm_active {
            layer.step = step;
        }
        if let Some(layer) = &mut self.bgm_fading {
            layer.step = step;
        }
    }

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

    pub fn set_bgm_gain(&mut self, gain: f32) {
        self.bgm_target_gain = if gain.is_finite() {
            gain.clamp(0.0, 1.5)
        } else {
            0.0
        };
    }

    pub fn switch_bgm(&mut self, key: &str, samples: Option<Arc<[f32]>>) {
        if self.bgm_current_key.as_deref() == Some(key) {
            return;
        }
        self.bgm_current_key = Some(key.to_owned());
        if let Some(mut old) = self.bgm_active.take() {
            old.fading_out = true;
            self.bgm_fading = Some(old);
        }
        if let Some(buf) = samples.filter(|b| !b.is_empty()) {
            let step = (SYNTH_SAMPLE_RATE as f64) / (self.out_sample_rate.max(8_000) as f64);
            self.bgm_active = Some(BgmLayer {
                samples: buf,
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

    fn step_bgm_layer(layer: &mut BgmLayer, fade_delta: f32) -> (f32, bool) {
        if layer.samples.is_empty() {
            return (0.0, true);
        }
        if layer.fading_out {
            layer.env = (layer.env - fade_delta).max(0.0);
        } else {
            layer.env = (layer.env + fade_delta).min(1.0);
        }
        let len = layer.samples.len();
        let idx = (layer.cursor as usize) % len;
        let next_idx = (idx + 1) % len;
        let frac = (layer.cursor - (layer.cursor.floor())) as f32;
        let s0 = layer.samples[idx];
        let s1 = layer.samples[next_idx];
        let sample = (s0 + (s1 - s0) * frac) * layer.env;
        layer.cursor += layer.step;
        if layer.cursor >= len as f64 {
            layer.cursor -= len as f64;
        }
        let finished = layer.fading_out && layer.env <= 0.0001;
        (sample, finished)
    }

    pub fn render_mono_sample(&mut self) -> f32 {
        let mut sum = 0.0_f32;
        let gain_slew = 1.0 / ((self.out_sample_rate as f32) * 0.05).max(1.0);
        self.bgm_current_gain += (self.bgm_target_gain - self.bgm_current_gain) * gain_slew;

        let fade_delta = 1.0 / ((self.out_sample_rate as f32) * BGM_CROSSFADE_SECS).max(1.0);
        if let Some(layer) = &mut self.bgm_active {
            let (s, _) = Self::step_bgm_layer(layer, fade_delta);
            sum += s * self.bgm_current_gain * 0.55;
        }
        if let Some(layer) = &mut self.bgm_fading {
            let (s, done) = Self::step_bgm_layer(layer, fade_delta);
            sum += s * self.bgm_current_gain * 0.55;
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
            sum += (s0 + (s1 - s0) * frac) * v.gain;
            v.cursor += v.step;
            if (v.cursor as usize) >= v.samples.len() {
                self.voices.swap_remove(i);
            } else {
                i += 1;
            }
        }
        if sum.abs() < 1e-6 {
            0.0
        } else {
            (sum * 0.85).tanh()
        }
    }
}

/// Decodes `.wav` (`hound`) or `.ogg` Vorbis (`lewton`) into mono 44.1 kHz `f32` PCM.
pub fn decode_audio_bytes_to_mono_44k(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.len() < 16 {
        return None;
    }
    if bytes.starts_with(b"RIFF") {
        decode_wav_mono_44k(bytes)
    } else if bytes.starts_with(b"OggS") {
        decode_ogg_mono_44k(bytes)
    } else {
        decode_ogg_mono_44k(bytes).or_else(|| decode_wav_mono_44k(bytes))
    }
}

fn decode_wav_mono_44k(bytes: &[u8]) -> Option<Vec<f32>> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).ok()?;
    let spec = reader.spec();
    let channels = (spec.channels as usize).max(1);
    let src_rate = spec.sample_rate.max(8_000);
    let mut mono = Vec::new();
    match spec.sample_format {
        hound::SampleFormat::Float => {
            let mut acc = 0.0_f32;
            let mut ch = 0usize;
            for s in reader.into_samples::<f32>().flatten() {
                acc += if s.is_finite() { s.clamp(-1.0, 1.0) } else { 0.0 };
                ch += 1;
                if ch == channels {
                    mono.push(acc / (channels as f32));
                    acc = 0.0;
                    ch = 0;
                    if mono.len() >= MAX_DECODED_SAMPLES {
                        break;
                    }
                }
            }
        }
        hound::SampleFormat::Int => {
            let max_val = ((1_i64 << (spec.bits_per_sample.clamp(8, 31) - 1)) as f32).max(1.0);
            let mut acc = 0.0_f32;
            let mut ch = 0usize;
            for s in reader.into_samples::<i32>().flatten() {
                acc += ((s as f32) / max_val).clamp(-1.0, 1.0);
                ch += 1;
                if ch == channels {
                    mono.push(acc / (channels as f32));
                    acc = 0.0;
                    ch = 0;
                    if mono.len() >= MAX_DECODED_SAMPLES {
                        break;
                    }
                }
            }
        }
    }
    if mono.is_empty() {
        return None;
    }
    Some(resample_mono_linear(&mono, src_rate, SYNTH_SAMPLE_RATE))
}

fn decode_ogg_mono_44k(bytes: &[u8]) -> Option<Vec<f32>> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).ok()?;
    let channels = (reader.ident_hdr.audio_channels as usize).max(1);
    let src_rate = reader.ident_hdr.audio_sample_rate.max(8_000);
    let mut mono = Vec::new();
    while let Some(pkt) = reader.read_dec_packet_itl().ok()? {
        for frame in pkt.chunks_exact(channels) {
            let sum: f32 = frame.iter().map(|&s| (s as f32) / 32768.0).sum();
            mono.push((sum / (channels as f32)).clamp(-1.0, 1.0));
            if mono.len() >= MAX_DECODED_SAMPLES {
                break;
            }
        }
        if mono.len() >= MAX_DECODED_SAMPLES {
            break;
        }
    }
    if mono.is_empty() {
        return None;
    }
    Some(resample_mono_linear(&mono, src_rate, SYNTH_SAMPLE_RATE))
}

fn resample_mono_linear(src: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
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
    bgm_cache: BTreeMap<String, Arc<[f32]>>,
    mixer: Arc<Mutex<VoiceMixer>>,
    _stream: Option<Stream>,
    device_sample_rate: u32,
}

impl AudioEngine {
    /// Initializes audio output using the default system device, falling back cleanly to silent mode if unavailable.
    pub fn new() -> Self {
        let synth_bank = SfxBank::generate();
        let bank = SfxBank {
            buffers: synth_bank.buffers.clone(),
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
            _stream: stream,
            device_sample_rate,
        }
    }

    /// Creates an offline/silent audio engine without opening hardware output devices (ideal for headless tests/CI).
    pub fn new_headless() -> Self {
        let synth_bank = SfxBank::generate();
        let bank = SfxBank {
            buffers: synth_bank.buffers.clone(),
            gains: synth_bank.gains,
            pitches: synth_bank.pitches,
        };
        Self {
            synth_bank,
            bank,
            soundtrack: SoundtrackConfig::default(),
            bgm_cache: BTreeMap::new(),
            mixer: Arc::new(Mutex::new(VoiceMixer::default())),
            _stream: None,
            device_sample_rate: SYNTH_SAMPLE_RATE,
        }
    }

    /// Loads SFX overrides (`sfx.toml`) and soundtrack `.wav`/`.ogg` tracks from `ModVfs`.
    pub fn load_pack_audio(&mut self, pack: &BaseModPack, active_fighter_id: Option<&str>) {
        let sfx_cfg = pack.effective_sfx_for(active_fighter_id);
        self.bank = self.synth_bank.with_overrides(pack, &sfx_cfg);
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
                && let Some(decoded) = decode_audio_bytes_to_mono_44k(&bytes)
            {
                self.bgm_cache.insert(rel, Arc::from(decoded));
            }
        }
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.bgm_current_key = None;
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
    pub fn update_bgm(&self, cue: &BgmCue, audio: &AudioSettings, window_focused: bool) {
        let gain = audio.effective_gain(AudioChannel::Bgm, window_focused)
            * self.soundtrack.volume_scale.clamp(0.0, 2.0);
        let target_path = self.resolve_bgm_path(cue);
        let key = target_path.unwrap_or("__silent__");
        let buf = target_path.and_then(|p| self.bgm_cache.get(p).cloned());
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_bgm_gain(gain);
            mixer.switch_bgm(key, buf);
        }
    }

    pub fn has_bgm_playing(&self) -> bool {
        self.mixer
            .lock()
            .map(|m| m.has_active_bgm())
            .unwrap_or(false)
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

    /// Plays a decoded or synthesized SFX routed through [`AudioChannel`] and `AudioSettings`.
    pub fn play_sfx(
        &self,
        id: SfxId,
        channel: AudioChannel,
        audio: &AudioSettings,
        window_focused: bool,
        pitch: f32,
    ) {
        let (entry_gain, entry_pitch) = self.bank.entry_scale(id);
        let gain = audio.effective_gain(channel, window_focused) * entry_gain;
        if gain <= 0.0001 {
            return;
        }
        let buf = self.bank.buffer(id);
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.push_voice(buf, self.device_sample_rate, pitch * entry_pitch, gain);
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

    #[test]
    fn decodes_cc0_wav_and_ogg_from_base_mod_pack_and_loops_bgm() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let (_, wav_bytes) = pack
            .resolve_audio_bytes("audio/sfx/ui_confirm.wav")
            .expect("cc0 wav must exist via ModVfs");
        let wav_pcm = decode_audio_bytes_to_mono_44k(&wav_bytes).expect("wav decode");
        assert!(wav_pcm.len() > 2000 && wav_pcm.iter().all(|s| s.is_finite()));

        let (_, ogg_bytes) = pack
            .resolve_audio_bytes("audio/sfx/whoosh.ogg")
            .expect("cc0 ogg must exist via ModVfs");
        let ogg_pcm = decode_audio_bytes_to_mono_44k(&ogg_bytes).expect("ogg decode");
        assert!(ogg_pcm.len() > 1000 && ogg_pcm.iter().all(|s| s.is_finite()));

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

        // Unfocused window fades BGM target gain down cleanly.
        engine.update_bgm(&BgmCue::Menu, &settings, false);
        assert!(engine.has_bgm_playing());
    }
}
