use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

pub const DEFAULT_SETTINGS_PATH: &str = "settings.toml";
pub const DEFAULT_CONTROLS_PATH: &str = "controls.toml";

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowMode {
    #[default]
    Windowed,
    BorderlessFullscreen,
    Fullscreen,
}

impl WindowMode {
    pub fn next(self) -> Self {
        match self {
            Self::Windowed => Self::BorderlessFullscreen,
            Self::BorderlessFullscreen => Self::Fullscreen,
            Self::Fullscreen => Self::Windowed,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Windowed => Self::Fullscreen,
            Self::BorderlessFullscreen => Self::Windowed,
            Self::Fullscreen => Self::BorderlessFullscreen,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Windowed => "settings.win_windowed",
            Self::BorderlessFullscreen => "settings.win_borderless",
            Self::Fullscreen => "settings.win_fullscreen",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FpsLimit {
    Fps60,
    #[default]
    Fps120,
    Fps144,
    Unlimited,
}

impl FpsLimit {
    pub fn next(self) -> Self {
        match self {
            Self::Fps60 => Self::Fps120,
            Self::Fps120 => Self::Fps144,
            Self::Fps144 => Self::Unlimited,
            Self::Unlimited => Self::Fps60,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Fps60 => Self::Unlimited,
            Self::Fps120 => Self::Fps60,
            Self::Fps144 => Self::Fps120,
            Self::Unlimited => Self::Fps144,
        }
    }

    pub fn frame_interval(self) -> Option<Duration> {
        match self {
            Self::Fps60 => Some(Duration::from_nanos(16_666_667)),
            Self::Fps120 => Some(Duration::from_nanos(8_333_333)),
            Self::Fps144 => Some(Duration::from_nanos(6_944_444)),
            Self::Unlimited => None,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Fps60 => "settings.fps_60",
            Self::Fps120 => "settings.fps_120",
            Self::Fps144 => "settings.fps_144",
            Self::Unlimited => "settings.fps_unlimited",
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsQuality {
    Low,
    Medium,
    #[default]
    High,
}

impl GraphicsQuality {
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Low,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Self::Low => Self::High,
            Self::Medium => Self::Low,
            Self::High => Self::Medium,
        }
    }

    #[inline]
    pub fn vfx_density(self) -> f32 {
        match self {
            Self::Low => 0.4,
            Self::Medium => 0.75,
            Self::High => 1.0,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Low => "settings.qual_low",
            Self::Medium => "settings.qual_medium",
            Self::High => "settings.qual_high",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoSettings {
    #[serde(default)]
    pub window_mode: WindowMode,
    #[serde(default = "default_true")]
    pub vsync: bool,
    #[serde(default)]
    pub fps_limit: FpsLimit,
    #[serde(default)]
    pub quality: GraphicsQuality,
    #[serde(default)]
    pub show_fps: bool,
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            window_mode: WindowMode::Windowed,
            vsync: true,
            fps_limit: FpsLimit::Fps120,
            quality: GraphicsQuality::High,
            show_fps: false,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AudioChannel {
    Sfx,
    Bgm,
    Ui,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioSettings {
    #[serde(default = "default_vol_80")]
    pub master_volume: u8,
    #[serde(default = "default_vol_85")]
    pub sfx_volume: u8,
    #[serde(default = "default_vol_70")]
    pub bgm_volume: u8,
    #[serde(default = "default_vol_80")]
    pub ui_volume: u8,
    #[serde(default = "default_true")]
    pub mute_unfocused: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master_volume: 80,
            sfx_volume: 85,
            bgm_volume: 70,
            ui_volume: 80,
            mute_unfocused: true,
        }
    }
}

impl AudioSettings {
    pub fn clamped(mut self) -> Self {
        self.master_volume = self.master_volume.min(100);
        self.sfx_volume = self.sfx_volume.min(100);
        self.bgm_volume = self.bgm_volume.min(100);
        self.ui_volume = self.ui_volume.min(100);
        self
    }

    pub fn effective_gain(&self, channel: AudioChannel, window_focused: bool) -> f32 {
        if self.mute_unfocused && !window_focused {
            return 0.0;
        }
        let ch = match channel {
            AudioChannel::Sfx => self.sfx_volume,
            AudioChannel::Bgm => self.bgm_volume,
            AudioChannel::Ui => self.ui_volume,
        };
        (self.master_volume.min(100) as f32 / 100.0) * (ch.min(100) as f32 / 100.0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HudSettings {
    #[serde(default = "default_lang")]
    pub language: String,
    #[serde(default = "default_hud_scale")]
    pub hud_scale: f32,
    #[serde(default = "default_true")]
    pub show_footer_hints: bool,
    #[serde(default = "default_vol_85")]
    pub camera_shake_intensity: u8,
    #[serde(default = "default_true")]
    pub impact_frames_enabled: bool,
}

impl Default for HudSettings {
    fn default() -> Self {
        Self {
            language: default_lang(),
            hud_scale: 1.0,
            show_footer_hints: true,
            camera_shake_intensity: 85,
            impact_frames_enabled: true,
        }
    }
}

impl HudSettings {
    pub fn clamped(mut self) -> Self {
        self.hud_scale = self.hud_scale.clamp(0.80, 1.25);
        self.camera_shake_intensity = self.camera_shake_intensity.min(100);
        self
    }

    #[inline]
    pub fn shake_scale(&self) -> f32 {
        (self.camera_shake_intensity.min(100) as f32) / 100.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub video: VideoSettings,
    #[serde(default)]
    pub audio: AudioSettings,
    #[serde(default)]
    pub hud: HudSettings,
    #[serde(default)]
    pub network: kairos_net::NetworkIceConfig,
    #[serde(default)]
    pub survival_best_streak: u32,
    #[serde(default = "default_true")]
    pub telemetry_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            video: VideoSettings::default(),
            audio: AudioSettings::default(),
            hud: HudSettings::default(),
            network: kairos_net::NetworkIceConfig::default(),
            survival_best_streak: 0,
            telemetry_enabled: true,
        }
    }
}

impl AppSettings {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(txt) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut parsed: Self = toml::from_str(&txt).unwrap_or_default();
        parsed.audio = parsed.audio.clamped();
        parsed.hud = parsed.hud.clamped();
        parsed
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), std::io::Error> {
        let mut copy = self.clone();
        copy.audio = copy.audio.clamped();
        copy.hud = copy.hud.clamped();
        let text = toml::to_string_pretty(&copy).unwrap_or_default();
        fs::write(path, text)
    }

    pub fn restore_defaults(&mut self) {
        *self = Self::default();
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ControlAction {
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Jump,
    Dash,
    AttackLight,
    Guard,
    SkillGuardBreak,
    SkillProjectile,
    KairosCancel,
    Throw,
    LockOnToggle,
}

impl ControlAction {
    pub const ALL: [Self; 13] = [
        Self::MoveForward,
        Self::MoveBack,
        Self::MoveLeft,
        Self::MoveRight,
        Self::Jump,
        Self::Dash,
        Self::AttackLight,
        Self::Guard,
        Self::SkillGuardBreak,
        Self::SkillProjectile,
        Self::KairosCancel,
        Self::Throw,
        Self::LockOnToggle,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::MoveForward => "controls.act_forward",
            Self::MoveBack => "controls.act_back",
            Self::MoveLeft => "controls.act_left",
            Self::MoveRight => "controls.act_right",
            Self::Jump => "controls.act_jump",
            Self::Dash => "controls.act_dash",
            Self::AttackLight => "controls.act_light",
            Self::Guard => "controls.act_guard",
            Self::SkillGuardBreak => "controls.act_guard_break",
            Self::SkillProjectile => "controls.act_projectile",
            Self::KairosCancel => "controls.act_kairos_cancel",
            Self::Throw => "controls.act_throw",
            Self::LockOnToggle => "controls.act_lock_on",
        }
    }

    fn from_legacy_str(key: &str) -> Option<Self> {
        match key {
            "MoveForward" => Some(Self::MoveForward),
            "MoveBack" => Some(Self::MoveBack),
            "MoveLeft" => Some(Self::MoveLeft),
            "MoveRight" => Some(Self::MoveRight),
            "Jump" => Some(Self::Jump),
            "Dash" => Some(Self::Dash),
            "AttackLight" => Some(Self::AttackLight),
            "Guard" | "SecondaryMouse" => Some(Self::Guard),
            "SkillGuardBreak" => Some(Self::SkillGuardBreak),
            "SkillProjectile" => Some(Self::SkillProjectile),
            "KairosCancel" => Some(Self::KairosCancel),
            "Throw" => Some(Self::Throw),
            "LockOnToggle" => Some(Self::LockOnToggle),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "code")]
pub enum InputBinding {
    Key(String),
    Mouse(String),
}

impl InputBinding {
    pub fn from_key_code(code: KeyCode) -> Option<Self> {
        let name = keycode_to_name(code)?;
        Some(Self::Key(name.to_owned()))
    }

    pub fn from_mouse_button(btn: MouseButton) -> Option<Self> {
        let name = match btn {
            MouseButton::Left => "Left",
            MouseButton::Right => "Right",
            MouseButton::Middle => "Middle",
            MouseButton::Back => "Back",
            MouseButton::Forward => "Forward",
            _ => return None,
        };
        Some(Self::Mouse(name.to_owned()))
    }

    pub fn as_key_code(&self) -> Option<KeyCode> {
        match self {
            Self::Key(name) => name_to_keycode(name),
            Self::Mouse(_) => None,
        }
    }

    pub fn as_mouse_button(&self) -> Option<MouseButton> {
        match self {
            Self::Mouse(name) => match name.as_str() {
                "Left" => Some(MouseButton::Left),
                "Right" => Some(MouseButton::Right),
                "Middle" => Some(MouseButton::Middle),
                "Back" => Some(MouseButton::Back),
                "Forward" => Some(MouseButton::Forward),
                _ => None,
            },
            Self::Key(_) => None,
        }
    }

    pub fn short_label(&self) -> String {
        match self {
            Self::Mouse(m) => match m.as_str() {
                "Left" => "LMB".to_owned(),
                "Right" => "RMB".to_owned(),
                "Middle" => "MMB".to_owned(),
                other => other.to_uppercase(),
            },
            Self::Key(k) => k
                .strip_prefix("Key")
                .or_else(|| k.strip_prefix("Digit"))
                .unwrap_or(k)
                .to_uppercase(),
        }
    }
}

fn deserialize_bindings_lenient<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<ControlAction, InputBinding>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: BTreeMap<String, InputBinding> = BTreeMap::deserialize(deserializer)?;
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        if let Some(act) = ControlAction::from_legacy_str(&k) {
            out.insert(act, v);
        }
    }
    Ok(out)
}

fn deserialize_gamepad_bindings_lenient<'de, D>(
    deserializer: D,
) -> Result<BTreeMap<ControlAction, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw: BTreeMap<String, String> = BTreeMap::deserialize(deserializer)?;
    let mut out = BTreeMap::new();
    for (k, v) in raw {
        if let Some(act) = ControlAction::from_legacy_str(&k) {
            out.insert(act, v);
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlsConfig {
    #[serde(default = "default_mouse_sens")]
    pub mouse_sensitivity: f32,
    #[serde(default = "default_gamepad_deadzone")]
    pub gamepad_deadzone: f32,
    #[serde(default)]
    pub invert_mouse_y: bool,
    #[serde(default = "default_true")]
    pub rumble_enabled: bool,
    #[serde(
        default = "default_bindings",
        deserialize_with = "deserialize_bindings_lenient"
    )]
    pub bindings: BTreeMap<ControlAction, InputBinding>,
    #[serde(
        default = "default_gamepad_bindings",
        deserialize_with = "deserialize_gamepad_bindings_lenient"
    )]
    pub gamepad_bindings: BTreeMap<ControlAction, String>,
}

impl Default for ControlsConfig {
    fn default() -> Self {
        Self {
            mouse_sensitivity: default_mouse_sens(),
            gamepad_deadzone: default_gamepad_deadzone(),
            invert_mouse_y: false,
            rumble_enabled: true,
            bindings: default_bindings(),
            gamepad_bindings: default_gamepad_bindings(),
        }
    }
}

impl ControlsConfig {
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(txt) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut parsed: Self = toml::from_str(&txt).unwrap_or_default();
        parsed.mouse_sensitivity = parsed.mouse_sensitivity.clamp(0.1, 3.0);
        parsed.gamepad_deadzone = parsed.gamepad_deadzone.clamp(0.05, 0.35);
        for (k, v) in default_bindings() {
            parsed.bindings.entry(k).or_insert(v);
        }
        for (k, v) in default_gamepad_bindings() {
            parsed.gamepad_bindings.entry(k).or_insert(v);
        }
        parsed
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), std::io::Error> {
        let mut copy = self.clone();
        copy.mouse_sensitivity = copy.mouse_sensitivity.clamp(0.1, 3.0);
        copy.gamepad_deadzone = copy.gamepad_deadzone.clamp(0.05, 0.35);
        let text = toml::to_string_pretty(&copy).unwrap_or_default();
        fs::write(path, text)
    }

    pub fn restore_defaults(&mut self) {
        *self = Self::default();
    }

    pub fn binding_for(&self, action: ControlAction) -> Option<&InputBinding> {
        self.bindings.get(&action)
    }

    pub fn set_binding(&mut self, action: ControlAction, binding: InputBinding) {
        self.bindings.insert(action, binding);
    }

    pub fn gamepad_binding_for(&self, action: ControlAction) -> Option<&str> {
        self.gamepad_bindings.get(&action).map(String::as_str)
    }

    pub fn set_gamepad_binding(&mut self, action: ControlAction, btn_name: String) {
        self.gamepad_bindings.insert(action, btn_name);
    }
}

fn default_gamepad_bindings() -> BTreeMap<ControlAction, String> {
    let mut m = BTreeMap::new();
    m.insert(ControlAction::MoveForward, "DPadUp".into());
    m.insert(ControlAction::MoveBack, "DPadDown".into());
    m.insert(ControlAction::MoveLeft, "DPadLeft".into());
    m.insert(ControlAction::MoveRight, "DPadRight".into());
    m.insert(ControlAction::Jump, "South".into());
    m.insert(ControlAction::Dash, "RightTrigger2".into());
    m.insert(ControlAction::AttackLight, "West".into());
    m.insert(ControlAction::Guard, "LeftTrigger2".into());
    m.insert(ControlAction::SkillGuardBreak, "RightTrigger".into());
    m.insert(ControlAction::SkillProjectile, "North".into());
    m.insert(ControlAction::KairosCancel, "LeftTrigger".into());
    m.insert(ControlAction::Throw, "LeftThumb".into());
    m.insert(ControlAction::LockOnToggle, "RightThumb".into());
    m
}

fn default_bindings() -> BTreeMap<ControlAction, InputBinding> {
    let mut m = BTreeMap::new();
    m.insert(ControlAction::MoveForward, InputBinding::Key("KeyW".into()));
    m.insert(ControlAction::MoveBack, InputBinding::Key("KeyS".into()));
    m.insert(ControlAction::MoveLeft, InputBinding::Key("KeyA".into()));
    m.insert(ControlAction::MoveRight, InputBinding::Key("KeyD".into()));
    m.insert(ControlAction::Jump, InputBinding::Key("Space".into()));
    m.insert(ControlAction::Dash, InputBinding::Key("ShiftLeft".into()));
    m.insert(ControlAction::AttackLight, InputBinding::Mouse("Left".into()));
    m.insert(ControlAction::Guard, InputBinding::Mouse("Right".into()));
    m.insert(ControlAction::SkillGuardBreak, InputBinding::Key("KeyF".into()));
    m.insert(ControlAction::SkillProjectile, InputBinding::Key("KeyE".into()));
    m.insert(ControlAction::KairosCancel, InputBinding::Key("KeyQ".into()));
    m.insert(ControlAction::Throw, InputBinding::Key("KeyG".into()));
    m.insert(ControlAction::LockOnToggle, InputBinding::Key("Tab".into()));
    m
}

fn keycode_to_name(code: KeyCode) -> Option<&'static str> {
    Some(match code {
        KeyCode::KeyA => "KeyA",
        KeyCode::KeyB => "KeyB",
        KeyCode::KeyC => "KeyC",
        KeyCode::KeyD => "KeyD",
        KeyCode::KeyE => "KeyE",
        KeyCode::KeyF => "KeyF",
        KeyCode::KeyG => "KeyG",
        KeyCode::KeyH => "KeyH",
        KeyCode::KeyI => "KeyI",
        KeyCode::KeyJ => "KeyJ",
        KeyCode::KeyK => "KeyK",
        KeyCode::KeyL => "KeyL",
        KeyCode::KeyM => "KeyM",
        KeyCode::KeyN => "KeyN",
        KeyCode::KeyO => "KeyO",
        KeyCode::KeyP => "KeyP",
        KeyCode::KeyQ => "KeyQ",
        KeyCode::KeyR => "KeyR",
        KeyCode::KeyS => "KeyS",
        KeyCode::KeyT => "KeyT",
        KeyCode::KeyU => "KeyU",
        KeyCode::KeyV => "KeyV",
        KeyCode::KeyW => "KeyW",
        KeyCode::KeyX => "KeyX",
        KeyCode::KeyY => "KeyY",
        KeyCode::KeyZ => "KeyZ",
        KeyCode::Digit0 => "Digit0",
        KeyCode::Digit1 => "Digit1",
        KeyCode::Digit2 => "Digit2",
        KeyCode::Digit3 => "Digit3",
        KeyCode::Digit4 => "Digit4",
        KeyCode::Digit5 => "Digit5",
        KeyCode::Digit6 => "Digit6",
        KeyCode::Digit7 => "Digit7",
        KeyCode::Digit8 => "Digit8",
        KeyCode::Digit9 => "Digit9",
        KeyCode::Space => "Space",
        KeyCode::ShiftLeft => "ShiftLeft",
        KeyCode::ShiftRight => "ShiftRight",
        KeyCode::ControlLeft => "ControlLeft",
        KeyCode::ControlRight => "ControlRight",
        KeyCode::AltLeft => "AltLeft",
        KeyCode::Tab => "Tab",
        KeyCode::Enter => "Enter",
        KeyCode::ArrowUp => "ArrowUp",
        KeyCode::ArrowDown => "ArrowDown",
        KeyCode::ArrowLeft => "ArrowLeft",
        KeyCode::ArrowRight => "ArrowRight",
        _ => return None,
    })
}

fn name_to_keycode(name: &str) -> Option<KeyCode> {
    Some(match name {
        "KeyA" => KeyCode::KeyA,
        "KeyB" => KeyCode::KeyB,
        "KeyC" => KeyCode::KeyC,
        "KeyD" => KeyCode::KeyD,
        "KeyE" => KeyCode::KeyE,
        "KeyF" => KeyCode::KeyF,
        "KeyG" => KeyCode::KeyG,
        "KeyH" => KeyCode::KeyH,
        "KeyI" => KeyCode::KeyI,
        "KeyJ" => KeyCode::KeyJ,
        "KeyK" => KeyCode::KeyK,
        "KeyL" => KeyCode::KeyL,
        "KeyM" => KeyCode::KeyM,
        "KeyN" => KeyCode::KeyN,
        "KeyO" => KeyCode::KeyO,
        "KeyP" => KeyCode::KeyP,
        "KeyQ" => KeyCode::KeyQ,
        "KeyR" => KeyCode::KeyR,
        "KeyS" => KeyCode::KeyS,
        "KeyT" => KeyCode::KeyT,
        "KeyU" => KeyCode::KeyU,
        "KeyV" => KeyCode::KeyV,
        "KeyW" => KeyCode::KeyW,
        "KeyX" => KeyCode::KeyX,
        "KeyY" => KeyCode::KeyY,
        "KeyZ" => KeyCode::KeyZ,
        "Digit0" => KeyCode::Digit0,
        "Digit1" => KeyCode::Digit1,
        "Digit2" => KeyCode::Digit2,
        "Digit3" => KeyCode::Digit3,
        "Digit4" => KeyCode::Digit4,
        "Digit5" => KeyCode::Digit5,
        "Digit6" => KeyCode::Digit6,
        "Digit7" => KeyCode::Digit7,
        "Digit8" => KeyCode::Digit8,
        "Digit9" => KeyCode::Digit9,
        "Space" => KeyCode::Space,
        "ShiftLeft" => KeyCode::ShiftLeft,
        "ShiftRight" => KeyCode::ShiftRight,
        "ControlLeft" => KeyCode::ControlLeft,
        "ControlRight" => KeyCode::ControlRight,
        "AltLeft" => KeyCode::AltLeft,
        "Tab" => KeyCode::Tab,
        "Enter" => KeyCode::Enter,
        "ArrowUp" => KeyCode::ArrowUp,
        "ArrowDown" => KeyCode::ArrowDown,
        "ArrowLeft" => KeyCode::ArrowLeft,
        "ArrowRight" => KeyCode::ArrowRight,
        _ => return None,
    })
}

const fn default_true() -> bool {
    true
}
const fn default_vol_80() -> u8 {
    80
}
const fn default_vol_85() -> u8 {
    85
}
const fn default_vol_70() -> u8 {
    70
}
const fn default_hud_scale() -> f32 {
    1.0
}
const fn default_mouse_sens() -> f32 {
    1.0
}
const fn default_gamepad_deadzone() -> f32 {
    0.22
}
fn default_lang() -> String {
    "en".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_controls_roundtrip_toml_cleanly() {
        let dir = std::env::temp_dir().join(format!(
            "kairos_settings_test_{}_{}",
            std::process::id(),
            crate::i18n::Locale::En.as_code()
        ));
        let _ = fs::create_dir_all(&dir);
        let settings_path = dir.join("settings.toml");
        let controls_path = dir.join("controls.toml");

        let mut settings = AppSettings::default();
        assert!(!settings.video.show_fps);
        assert!(settings.telemetry_enabled);
        settings.video.window_mode = WindowMode::BorderlessFullscreen;
        settings.video.vsync = false;
        settings.video.fps_limit = FpsLimit::Fps144;
        settings.audio.master_volume = 60;
        settings.audio.sfx_volume = 50;
        settings.hud.language = "pt-BR".into();
        settings.hud.hud_scale = 1.15;
        settings.save_to_path(&settings_path).expect("save settings");

        let loaded = AppSettings::load_or_default(&settings_path);
        assert_eq!(loaded, settings);
        assert!((loaded.audio.effective_gain(AudioChannel::Sfx, true) - 0.30).abs() < 1e-5);
        assert_eq!(loaded.audio.effective_gain(AudioChannel::Sfx, false), 0.0);

        let mut controls = ControlsConfig::default();
        assert!(controls.rumble_enabled);
        assert_eq!(
            controls.binding_for(ControlAction::AttackLight),
            Some(&InputBinding::Mouse("Left".into()))
        );
        assert_eq!(controls.gamepad_binding_for(ControlAction::Jump), Some("South"));
        controls.set_binding(ControlAction::SkillProjectile, InputBinding::Key("KeyR".into()));
        controls.set_gamepad_binding(ControlAction::Jump, "North".into());
        controls.gamepad_deadzone = 0.14;
        controls.rumble_enabled = false;
        controls.save_to_path(&controls_path).expect("save controls");
        let loaded_ctrl = ControlsConfig::load_or_default(&controls_path);
        assert!(!loaded_ctrl.rumble_enabled);
        assert!((loaded_ctrl.gamepad_deadzone - 0.14).abs() < 1e-4);
        assert_eq!(
            loaded_ctrl.binding_for(ControlAction::SkillProjectile),
            Some(&InputBinding::Key("KeyR".into()))
        );
        assert_eq!(loaded_ctrl.gamepad_binding_for(ControlAction::Jump), Some("North"));

        let _ = fs::remove_dir_all(&dir);
    }
}
