pub mod popover;
pub mod preferences;
pub mod theme;
pub mod widgets;
use chrono::Utc;
use objc2::{AnyThread, MainThreadMarker, rc::Retained, runtime::AnyObject, sel};
use objc2_app_kit::*;
use objc2_foundation::{
    NSAttributedString, NSMutableDictionary, NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes,
    NSSize, NSString, NSTimer,
};
use std::time::Instant;
use waktusholat::engine::{Engine, NextPrayer, menu_title_in, next_prayer};
use waktusholat::language::UiLanguage;
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}
pub struct Ui {
    pub status: Retained<NSStatusItem>,
    pub popover: Retained<NSPopover>,
    pub panel: popover::Popover,
    pub preferences: Option<preferences::Preferences>,
    last_title: String,
    mute: Retained<NSStatusItem>,
    adhan: Option<AdhanStatus>,
}
struct AdhanStatus {
    sound: Retained<NSSound>,
    title: String,
    started: Instant,
    timer: Retained<NSTimer>,
}

impl Drop for AdhanStatus {
    fn drop(&mut self) {
        self.timer.invalidate();
    }
}

fn pulse_alpha(seconds: f64) -> f64 {
    0.65 + 0.35 * (seconds * std::f64::consts::TAU / 2.4).cos()
}

impl Ui {
    pub fn new(mtm: MainThreadMarker, target: &AnyObject, lang: UiLanguage) -> Self {
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        status.setVisible(true);
        let b = status.button(mtm).expect("status button");
        if let Some(icon) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("moon.stars"),
            Some(&NSString::from_str("WaktuSholat")),
        ) {
            icon.setTemplate(true);
            icon.setSize(NSSize::new(18.0, 18.0));
            b.setImage(Some(&icon));
            b.setImagePosition(NSCellImagePosition::ImageLeft);
        }
        unsafe {
            b.setTarget(Some(target));
            b.setAction(Some(sel!(toggle:)));
        }
        let mute = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        mute.setVisible(false);
        let stop = mute.button(mtm).expect("mute button");
        let label = NSString::from_str(lang.text("Hentikan adzan"));
        if let Some(icon) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
            &NSString::from_str("speaker.slash.fill"),
            Some(&label),
        ) {
            icon.setTemplate(true);
            icon.setSize(NSSize::new(17.0, 17.0));
            stop.setImage(Some(&icon));
            stop.setImagePosition(NSCellImagePosition::ImageOnly);
        } else {
            stop.setTitle(&label);
        }
        Self::localize_buttons(&b, &stop, lang);
        unsafe {
            stop.setTarget(Some(target));
            stop.setAction(Some(sel!(stopAudio:)));
        }
        let panel = popover::Popover::new(mtm, target, lang, NSPopover::new(mtm));
        Self {
            status,
            popover: panel.native.clone(),
            panel,
            preferences: None,
            last_title: String::new(),
            mute,
            adhan: None,
        }
    }
    fn localize_buttons(b: &NSStatusBarButton, stop: &NSStatusBarButton, lang: UiLanguage) {
        b.setAccessibilityLabel(Some(&NSString::from_str(
            lang.text("WaktuSholat — buka jadwal"),
        )));
        b.setToolTip(Some(&NSString::from_str(
            lang.text("WaktuSholat — jadwal sholat"),
        )));
        let label = NSString::from_str(lang.text("Hentikan adzan"));
        stop.setAccessibilityLabel(Some(&label));
        stop.setToolTip(Some(&label));
        if stop.image().is_none() {
            stop.setTitle(&label);
        }
    }
    pub fn set_language(&mut self, mtm: MainThreadMarker, target: &AnyObject, lang: UiLanguage) {
        Self::localize_buttons(
            &self.status.button(mtm).unwrap(),
            &self.mute.button(mtm).unwrap(),
            lang,
        );
        let pinned = self.popover.behavior() == NSPopoverBehavior::ApplicationDefined;
        let date = self.panel.selected_date;
        self.panel = popover::Popover::new(mtm, target, lang, self.popover.clone());
        self.panel.selected_date = date;
        self.panel.set_adhan_playing(self.adhan.is_some());
        if pinned {
            self.panel.pin();
        }
    }
    pub fn start_adhan(
        &mut self,
        target: &AnyObject,
        engine: &Engine,
        prayer: &NextPrayer,
        sound: Retained<NSSound>,
    ) {
        let title = menu_title_in(
            engine.settings.display_mode,
            Some(prayer),
            prayer.at,
            engine.offset(),
            engine.settings.prayer_language,
        );
        let timer = unsafe {
            let timer = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                0.1,
                target,
                sel!(adhanTick:),
                None,
                true,
            );
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
            timer
        };
        self.adhan = Some(AdhanStatus {
            sound,
            title,
            started: Instant::now(),
            timer,
        });
        self.mute.setVisible(true);
        self.panel.set_adhan_playing(true);
        self.draw_adhan();
    }
    fn draw_adhan(&self) {
        let Some(active) = &self.adhan else { return };
        if active.title.is_empty() {
            return;
        }
        let fields = NSMutableDictionary::<NSString, AnyObject>::new();
        let color = NSColor::systemGreenColor()
            .colorWithAlphaComponent(pulse_alpha(active.started.elapsed().as_secs_f64()));
        fields.insert(&*NSString::from_str("NSColor"), &*color);
        fields.insert(
            &*NSString::from_str("NSFont"),
            &*NSFont::menuBarFontOfSize(0.0),
        );
        let title = unsafe {
            NSAttributedString::initWithString_attributes(
                NSAttributedString::alloc(),
                &NSString::from_str(&active.title),
                Some(&fields),
            )
        };
        self.status
            .button(MainThreadMarker::new().unwrap())
            .unwrap()
            .setAttributedTitle(&title);
    }
    pub fn tick_adhan(&mut self, engine: &Engine) {
        if self.adhan.as_ref().is_some_and(|a| a.sound.isPlaying()) {
            self.draw_adhan();
        } else {
            self.end_adhan(engine);
        }
    }
    pub fn end_adhan(&mut self, engine: &Engine) {
        if self.adhan.take().is_some() {
            self.mute.setVisible(false);
            self.panel.set_adhan_playing(false);
            self.update_title(engine, true);
        }
    }
    fn update_title(&mut self, engine: &Engine, restore: bool) {
        let now = Utc::now();
        let next = next_prayer(&engine.months, now);
        let title = menu_title_in(
            engine.settings.display_mode,
            next.as_ref(),
            now,
            engine.offset(),
            engine.settings.prayer_language,
        );
        if restore || title != self.last_title {
            let button = self
                .status
                .button(MainThreadMarker::new().unwrap())
                .unwrap();
            if restore {
                button.setAttributedTitle(&NSAttributedString::initWithString(
                    NSAttributedString::alloc(),
                    &NSString::new(),
                ));
            }
            button.setTitle(&NSString::from_str(&title));
            self.last_title = title;
        }
    }
    pub fn update(&mut self, engine: &Engine) {
        if self.adhan.is_none() {
            self.update_title(engine, false);
        }
        if self.popover.isShown() {
            self.panel.update(engine);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn green_pulse_stays_visible_and_repeats_slowly() {
        assert_eq!(super::pulse_alpha(0.0), 1.0);
        assert!((super::pulse_alpha(1.2) - 0.3).abs() < 1e-6);
        assert_eq!(super::pulse_alpha(2.4), 1.0);
    }
}
