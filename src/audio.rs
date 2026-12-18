use objc2::{AnyThread, rc::Retained};
use objc2_app_kit::NSSound;
use objc2_foundation::NSString;
use std::path::Path;
use waktusholat::settings::SoundMode;

pub fn load(path: Option<&Path>) -> Result<Retained<NSSound>, &'static str> {
    let Some(file) = path.filter(|f| f.is_file()).and_then(Path::to_str) else {
        return Err("Pilih file adzan lokal yang tersedia.");
    };
    NSSound::initWithContentsOfFile_byReference(NSSound::alloc(), &NSString::from_str(file), true)
        .ok_or("File audio tidak dapat dibuka. Pilih file audio lain.")
}

#[derive(Default)]
pub struct Player(Option<Retained<NSSound>>);
impl Player {
    pub fn play_adhan(&mut self, path: Option<&Path>) -> Result<Retained<NSSound>, &'static str> {
        self.play(SoundMode::Adhan, path)?;
        self.0.clone().ok_or("Audio gagal diputar.")
    }
    pub fn stop(&mut self) {
        if let Some(sound) = self.0.take() {
            sound.stop();
        }
    }
    pub fn play(
        &mut self,
        mode: SoundMode,
        path: Option<&Path>,
    ) -> Result<&'static str, &'static str> {
        self.stop();
        let sound = match mode {
            SoundMode::Silent => return Ok("Mode senyap aktif."),
            SoundMode::System => NSSound::soundNamed(&NSString::from_str("Glass"))
                .ok_or("Suara sistem tidak tersedia.")?,
            SoundMode::Adhan => load(path)?,
        };
        if !sound.play() {
            return Err("Audio gagal diputar.");
        }
        self.0 = Some(sound);
        Ok("Memutar audio.")
    }
}
