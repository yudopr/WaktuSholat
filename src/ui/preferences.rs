use super::{
    rect,
    theme::*,
    widgets::{self, ButtonKind, Card, StyledButton},
};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained, runtime::AnyObject, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSString};
use waktusholat::{
    engine::Engine,
    language::UiLanguage,
    settings::{DisplayMode, PrayerLanguage, SoundMode},
};
pub struct Preferences {
    pub window: Retained<NSWindow>,
    pub city: Retained<NSComboBox>,
    pub mode: Retained<NSSegmentedControl>,
    language: Retained<NSPopUpButton>,
    interface: Retained<NSPopUpButton>,
    lang: UiLanguage,
    pub early: Vec<Retained<StyledButton>>,
    pub on_time: Retained<NSSwitch>,
    pub events: Vec<Retained<StyledButton>>,
    pub sound: Retained<NSPopUpButton>,
    pub login: Retained<NSSwitch>,
    pub login_initial: std::cell::Cell<bool>,
    pub feedback: Retained<NSTextField>,
    pub audio: Retained<NSTextField>,
    pub audio_path: std::cell::RefCell<Option<std::path::PathBuf>>,
    pub permission: Retained<NSTextField>,
}
impl Preferences {
    pub fn new(mtm: MainThreadMarker, target: &AnyObject, engine: &Engine) -> Self {
        let lang = engine.settings.ui_language;
        let height = NSScreen::mainScreen(mtm)
            .map(|s| (s.visibleFrame().size.height - 80.0).min(981.0))
            .unwrap_or(820.0);
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, 500.0, height),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe {
            window.setReleasedWhenClosed(false);
        }
        window.setTitle(&NSString::from_str(lang.text("Pengaturan")));
        window.setBackgroundColor(Some(&rgb(BG)));
        window.setAppearance(
            NSAppearance::appearanceNamed(&NSString::from_str("NSAppearanceNameAqua")).as_deref(),
        );
        window.center();
        let root = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, 500.0, height));
        surface(&root, Some(BG), 0.0, None);
        window.setContentView(Some(&root));
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(mtm),
            rect(0.0, 82.0, 500.0, height - 82.0),
        );
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        root.addSubview(&scroll);
        let content = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, 500.0, 899.0));
        scroll.setDocumentView(Some(&content));
        widgets::text(
            &content,
            lang.text("Pengaturan"),
            rect(24.0, 849.0, 452.0, 30.0),
            22.0,
            INK,
            true,
            false,
        );
        let location = Card::new(
            mtm,
            &content,
            lang.text("Lokasi & tampilan"),
            rect(20.0, 619.0, 460.0, 216.0),
        );
        let body = location.content(mtm, 161.0);
        let field = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 123.0, 428.0, 38.0));
        surface(&field, Some(FIELD), 10.0, None);
        body.addSubview(&field);
        let search = NSButton::initWithFrame(NSButton::alloc(mtm), rect(10.0, 9.0, 20.0, 20.0));
        search.setBordered(false);
        search.setTitle(&NSString::new());
        widgets::symbol(&search, "magnifyingglass", 17.0);
        search.setContentTintColor(Some(&rgb(MUTED)));
        search.setEnabled(false);
        field.addSubview(&search);
        let city = NSComboBox::initWithFrame(NSComboBox::alloc(mtm), rect(34.0, 5.0, 384.0, 28.0));
        city.setBordered(false);
        city.setBezeled(false);
        city.setDrawsBackground(false);
        city.setFont(Some(&font(13.5, false, false)));
        city.setTextColor(Some(&rgb(INK)));
        city.setCompletes(true);
        city.setAccessibilityLabel(Some(&NSString::from_str(lang.text("Cari kota"))));
        for c in &engine.cities {
            unsafe {
                city.addItemWithObjectValue(&NSString::from_str(&c.label));
            }
        }
        city.setStringValue(&NSString::from_str(&engine.settings.city.label));
        field.addSubview(&city);
        let mode = widgets::ModeControl::with_frame(mtm, rect(0.0, 82.0, 428.0, 33.0));
        mode.setSegmentCount(4);
        mode.setTrackingMode(NSSegmentSwitchTracking::SelectOne);
        mode.setSegmentStyle(NSSegmentStyle::Rounded);
        mode.setSelectedSegmentBezelColor(Some(&rgb(CARD)));
        mode.setFont(Some(&font(12.0, true, false)));
        surface(&mode, Some(FIELD), 10.0, None);
        for (i, title) in [
            lang.text("Ikon saja"),
            lang.text("Sholat + waktu"),
            lang.text("Hitung mundur"),
            lang.text("Waktu + mundur"),
        ]
        .iter()
        .enumerate()
        {
            mode.setLabel_forSegment(&NSString::from_str(title), i as isize);
            mode.setWidth_forSegment(105.0, i as isize);
            mode.setToolTip_forSegment(
                Some(&NSString::from_str(
                    [
                        lang.text("Ikon saja"),
                        lang.text("Sholat + waktu"),
                        lang.text("Sholat + hitung mundur"),
                        lang.text("Sholat + waktu + hitung mundur"),
                    ][i],
                )),
                i as isize,
            );
        }
        mode.setSelectedSegment(match engine.settings.display_mode {
            DisplayMode::Icon => 0,
            DisplayMode::Time => 1,
            DisplayMode::Countdown => 2,
            DisplayMode::TimeCountdown => 3,
        });
        mode.setAccessibilityLabel(Some(&NSString::from_str(lang.text("Tampilan menu bar"))));
        body.addSubview(&mode);
        widgets::style_modes(mtm, &body, &mode);
        let selector = |label: &str, y: f64, choices: &[&str]| {
            widgets::text(
                &body,
                label,
                rect(0.0, y + 5.0, 220.0, 22.0),
                13.5,
                INK,
                false,
                false,
            );
            let control = widgets::SoundControl::with_frame(mtm, rect(234.0, y, 194.0, 33.0));
            control.setBordered(false);
            surface(&control, Some(FIELD), 10.0, None);
            control.setFont(Some(&font(13.5, false, false)));
            control.setAccessibilityLabel(Some(&NSString::from_str(label)));
            for title in choices {
                control.addItemWithTitle(&NSString::from_str(title));
            }
            body.addSubview(&control);
            control
        };
        let interface = selector(lang.text("Bahasa aplikasi"), 41.0, &UiLanguage::OPTIONS);
        interface.selectItemAtIndex(lang as isize);
        let language = selector(lang.text("Bahasa nama sholat"), 0.0, &UiLanguage::OPTIONS);
        language.selectItemAtIndex(engine.settings.prayer_language as isize);
        unsafe {
            language.setTarget(Some(target));
            language.setAction(Some(sel!(languageChanged:)));
        }
        widgets::mirror(&field, lang);
        widgets::mirror(&body, lang);
        let reminder = Card::new(
            mtm,
            &content,
            lang.text("Pengingat"),
            rect(20.0, 363.0, 460.0, 244.0),
        );
        let body = reminder.content(mtm, 189.0);
        let early_label = widgets::text(
            &body,
            lang.text("Ingatkan lebih\nawal"),
            rect(0.0, 151.0, 128.0, 38.0),
            13.5,
            INK,
            false,
            false,
        );
        early_label.setMaximumNumberOfLines(2);
        let mut early = Vec::new();
        for (i, minutes) in [5, 10, 15, 30].into_iter().enumerate() {
            let b = StyledButton::new(
                mtm,
                &body,
                &format!("{minutes} {}", lang.text("mnt")),
                rect(128.0 + i as f64 * 76.0, 153.0, 70.0, 34.0),
                ButtonKind::Chip,
                Some((target, sel!(earlyChoice:))),
            );
            b.setTag(minutes);
            b.set_on(engine.settings.early_minutes == Some(minutes as u32));
            early.push(b);
        }
        widgets::text(
            &body,
            lang.text("Bunyikan saat waktunya"),
            rect(0.0, 112.0, 330.0, 24.0),
            13.5,
            INK,
            false,
            false,
        );
        let on_time = widgets::switch(
            mtm,
            &body,
            lang.text("Bunyikan saat waktunya"),
            384.0,
            110.0,
            engine.settings.on_time,
        );
        widgets::text(
            &body,
            lang.text("Waktu yang diingatkan"),
            rect(0.0, 82.0, 428.0, 20.0),
            12.5,
            MUTED,
            false,
            false,
        );
        let mut events = Vec::new();
        let mut x = 0.0;
        let mut y = 42.0;
        for (i, name) in engine.settings.prayer_language.names().iter().enumerate() {
            let width = [70.0, 64.0, 78.0, 65.0, 70.0, 64.0, 80.0, 64.0][i];
            if x + width > 428.0 {
                x = 0.0;
                y = 0.0;
            }
            let b = StyledButton::new(
                mtm,
                &body,
                name,
                rect(x, y, width, 34.0),
                ButtonKind::Chip,
                None,
            );
            b.set_on(engine.settings.enabled_events[i]);
            events.push(b);
            x += width + 7.0;
        }
        widgets::mirror(&body, lang);
        let sound_card = Card::new(
            mtm,
            &content,
            lang.text("Suara"),
            rect(20.0, 166.0, 460.0, 185.0),
        );
        let body = sound_card.content(mtm, 130.0);
        let sound = widgets::SoundControl::with_frame(mtm, rect(0.0, 92.0, 428.0, 38.0));
        sound.setBordered(false);
        surface(&sound, Some(FIELD), 10.0, None);
        sound.setFont(Some(&font(13.5, false, false)));
        sound.setContentTintColor(Some(&rgb(INK)));
        for title in [
            lang.text("Senyap"),
            lang.text("Suara sistem"),
            lang.text("Adzan lokal"),
        ] {
            sound.addItemWithTitle(&NSString::from_str(title));
        }
        sound.selectItemAtIndex(match engine.settings.sound_mode {
            SoundMode::Silent => 0,
            SoundMode::System => 1,
            SoundMode::Adhan => 2,
        });
        sound.setAccessibilityLabel(Some(&NSString::from_str(lang.text("Suara pengingat"))));
        body.addSubview(&sound);
        StyledButton::new(
            mtm,
            &body,
            lang.text("Pilih audio…"),
            rect(0.0, 44.0, 118.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(pickAudio:))),
        );
        let preview = StyledButton::new(
            mtm,
            &body,
            lang.text("Pratinjau"),
            rect(126.0, 44.0, 124.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(previewAudio:))),
        );
        widgets::symbol(&preview, "play.fill", 11.0);
        let stop = StyledButton::new(
            mtm,
            &body,
            lang.text("Hentikan"),
            rect(258.0, 44.0, 124.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(stopAudio:))),
        );
        widgets::symbol(&stop, "stop.fill", 10.0);
        let audio = widgets::text(
            &body,
            "",
            rect(0.0, 17.0, 428.0, 18.0),
            12.5,
            MUTED,
            false,
            false,
        );
        audio.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        Self::set_audio_label(lang, &audio, engine.settings.audio_path.as_deref());
        widgets::text(
            &body,
            lang.text("Adzan penuh hanya ketika app berjalan dan Mac terjaga."),
            rect(0.0, 0.0, 428.0, 17.0),
            12.0,
            MUTED,
            false,
            false,
        );
        widgets::mirror(&body, lang);
        let system = Card::new(
            mtm,
            &content,
            lang.text("Sistem"),
            rect(20.0, 20.0, 460.0, 134.0),
        );
        let body = system.content(mtm, 79.0);
        widgets::text(
            &body,
            lang.text("Buka saat login"),
            rect(0.0, 51.0, 330.0, 24.0),
            13.5,
            INK,
            false,
            false,
        );
        let login_initial = crate::login::enabled();
        let login = widgets::switch(
            mtm,
            &body,
            lang.text("Buka saat login"),
            384.0,
            49.0,
            login_initial,
        );
        widgets::text(
            &body,
            lang.text("Notifikasi"),
            rect(0.0, 20.0, 245.0, 21.0),
            13.5,
            INK,
            false,
            false,
        );
        let permission = widgets::text(
            &body,
            lang.text("Memeriksa izin macOS…"),
            rect(0.0, 0.0, 270.0, 18.0),
            12.5,
            MUTED,
            false,
            false,
        );
        StyledButton::new(
            mtm,
            &body,
            lang.text("Izinkan"),
            rect(294.0, 0.0, 78.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(authorize:))),
        );
        StyledButton::new(
            mtm,
            &body,
            lang.text("Tes"),
            rect(380.0, 0.0, 48.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(testNotification:))),
        );
        widgets::mirror(&body, lang);
        let source = StyledButton::new(
            mtm,
            &root,
            lang.text("Sumber: JadwalSholat.org"),
            rect(20.0, 14.0, 192.0, 36.0),
            ButtonKind::Link,
            Some((target, sel!(source:))),
        );
        source.setFont(Some(&font(12.5, false, false)));
        StyledButton::new(
            mtm,
            &root,
            lang.text("Lihat jadwal"),
            rect(220.0, 14.0, 120.0, 36.0),
            ButtonKind::Secondary,
            Some((target, sel!(openCalendar:))),
        );
        StyledButton::new(
            mtm,
            &root,
            lang.text("Terapkan"),
            rect(350.0, 14.0, 130.0, 36.0),
            ButtonKind::Primary,
            Some((target, sel!(apply:))),
        );
        let feedback = widgets::text(
            &root,
            "",
            rect(20.0, 53.0, 460.0, 23.0),
            11.5,
            MUTED,
            false,
            false,
        );
        feedback.setMaximumNumberOfLines(2);
        widgets::mirror(&content, lang);
        widgets::mirror(&root, lang);
        content.scrollPoint(NSPoint::new(0.0, (899.0 - (height - 82.0)).max(0.0)));
        window.setInitialFirstResponder(Some(&city));
        window.recalculateKeyViewLoop();
        Self {
            window,
            city,
            mode,
            language,
            interface,
            lang,
            early,
            on_time,
            events,
            sound,
            login,
            login_initial: std::cell::Cell::new(login_initial),
            feedback,
            audio,
            audio_path: std::cell::RefCell::new(engine.settings.audio_path.clone()),
            permission,
        }
    }
    pub fn sync_login(&self, enabled: bool) {
        self.login_initial.set(enabled);
        self.login.setState(isize::from(enabled));
        if let Some(parent) = unsafe { self.login.superview() } {
            parent.setNeedsDisplay(true);
        }
    }
    fn set_audio_label(lang: UiLanguage, label: &NSTextField, path: Option<&std::path::Path>) {
        let text = match path {
            Some(path) => {
                label.setToolTip(Some(&NSString::from_str(&path.to_string_lossy())));
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if path.is_file() {
                    format!("{} · {name}", lang.text("Audio lokal"))
                } else {
                    format!("{} · {name}", lang.text("File tidak ditemukan"))
                }
            }
            None => lang.text("Belum ada audio lokal").into(),
        };
        label.setStringValue(&NSString::from_str(&text));
    }
    pub fn select_audio(&self, path: std::path::PathBuf) {
        let lang = self.lang;
        Self::set_audio_label(lang, &self.audio, Some(&path));
        self.audio_path.replace(Some(path));
        self.sound.selectItemAtIndex(2);
        self.feedback.setStringValue(&NSString::from_str(
            lang.text("Klik Terapkan untuk menyimpan pilihan audio."),
        ));
    }
    pub fn ui_language(&self) -> UiLanguage {
        UiLanguage::from_index(self.interface.indexOfSelectedItem())
    }
    pub fn prayer_language(&self) -> PrayerLanguage {
        PrayerLanguage::from_index(self.language.indexOfSelectedItem())
    }
    pub fn preview_names(&self) {
        for (button, name) in self.events.iter().zip(self.prayer_language().names()) {
            let name = NSString::from_str(name);
            button.setTitle(&name);
            button.setAccessibilityLabel(Some(&name));
            button.setToolTip(Some(&name));
            button.restyle();
        }
    }
    pub fn sound_mode(&self) -> SoundMode {
        match self.sound.indexOfSelectedItem() {
            0 => SoundMode::Silent,
            2 => SoundMode::Adhan,
            _ => SoundMode::System,
        }
    }
    pub fn early_minutes(&self) -> Option<u32> {
        self.early
            .iter()
            .find(|b| b.state() == 1)
            .map(|b| b.tag() as u32)
    }
    pub fn choose_early(&self, sender: &NSButton) {
        for b in &self.early {
            if b.tag() != sender.tag() {
                b.set_on(false);
            } else {
                b.restyle();
            }
        }
    }
}
