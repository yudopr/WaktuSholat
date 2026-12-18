use crate::{Result, schedule::City};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DisplayMode {
    Icon,
    Time,
    #[default]
    Countdown,
    TimeCountdown,
}
pub use crate::language::UiLanguage as PrayerLanguage;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum SoundMode {
    Silent,
    #[default]
    System,
    Adhan,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub city: City,
    pub display_mode: DisplayMode,
    pub ui_language: crate::language::UiLanguage,
    pub prayer_language: PrayerLanguage,
    pub early_minutes: Option<u32>,
    pub on_time: bool,
    pub enabled_events: [bool; 8],
    pub sound_mode: SoundMode,
    pub audio_path: Option<PathBuf>,
    pub launch_at_login: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: 1,
            city: City {
                key: "308".into(),
                label: "Jakarta Pusat".into(),
            },
            display_mode: DisplayMode::Countdown,
            ui_language: Default::default(),
            prayer_language: PrayerLanguage::default(),
            early_minutes: Some(10),
            on_time: true,
            enabled_events: [false, true, false, false, true, true, true, true],
            sound_mode: SoundMode::System,
            audio_path: None,
            launch_at_login: false,
        }
    }
}
impl Settings {
    pub fn load(path: &Path) -> Self {
        let parsed = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok());
        match parsed {
            Some(mut s) if s.schema_version <= 1 => {
                s.schema_version = 1;
                if !matches!(s.early_minutes, None | Some(5 | 10 | 15 | 30)) {
                    s.early_minutes = Some(10);
                }
                if s.city.key.is_empty()
                    || !s.city.key.bytes().all(|b| b.is_ascii_digit())
                    || s.city.label.is_empty()
                {
                    s.city = Self::default().city;
                }
                s
            }
            _ => Self::default(),
        }
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        crate::cache::atomic_json(path, self)
    }
}
