use block2::{DynBlock, RcBlock};
use chrono::{Datelike, NaiveDate, Timelike, Utc};
use objc2::{
    AnyThread, define_class,
    rc::Retained,
    runtime::{Bool, ProtocolObject},
};
use objc2_foundation::{
    NSArray, NSBundle, NSCalendar, NSCalendarIdentifierGregorian, NSDateComponents, NSError,
    NSObject, NSObjectProtocol, NSString, NSTimeZone,
};
use objc2_user_notifications::*;
use std::{
    collections::HashSet,
    ptr::NonNull,
    sync::mpsc::{self, Receiver, Sender},
};
use waktusholat::{
    engine::{Engine, NextPrayer},
    reminders::{AdhanQueue, Reminder, plan},
    settings::SoundMode,
};

// macOS can call this delegate on a background queue. Never touch AppKit here.
define_class!(
    #[unsafe(super(NSObject))]
    struct Presenter;
    unsafe impl NSObjectProtocol for Presenter {}
    unsafe impl UNUserNotificationCenterDelegate for Presenter {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn present(
            &self,
            _center: &UNUserNotificationCenter,
            note: &UNNotification,
            done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let mut options =
                UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List;
            if note.request().content().sound().is_some() {
                options |= UNNotificationPresentationOptions::Sound;
            }
            done.call((options,));
        }
    }
);

enum Reply {
    Permission(UNAuthorizationStatus, bool),
    Requested(bool),
    Pending(u64, HashSet<String>),
    Failed(String),
}

pub struct Notifications {
    center: Option<Retained<UNUserNotificationCenter>>,
    _presenter: Retained<Presenter>,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
    permission: Option<UNAuthorizationStatus>,
    pub status: &'static str,
    pub feedback: Option<String>,
    key: Option<(u64, NaiveDate)>,
    generation: u64,
    pending: usize,
    pub audio: AdhanQueue,
    reminders: Vec<Reminder>,
}

impl Notifications {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let presenter: Retained<Presenter> =
            unsafe { objc2::msg_send![<Presenter as objc2::ClassType>::class(), new] };
        let center = NSBundle::mainBundle()
            .bundleIdentifier()
            .map(|_| UNUserNotificationCenter::currentNotificationCenter());
        if let Some(c) = &center {
            c.setDelegate(Some(ProtocolObject::from_ref(&*presenter)));
        }
        let mut this = Self {
            center,
            _presenter: presenter,
            tx,
            rx,
            permission: None,
            status: "Jalankan dari WaktuSholat.app",
            feedback: None,
            key: None,
            generation: 0,
            pending: 0,
            audio: AdhanQueue::default(),
            reminders: vec![],
        };
        this.check();
        this
    }
    pub fn cancel(&self) {
        if let Some(c) = &self.center {
            c.removeAllPendingNotificationRequests();
        }
    }
    pub fn busy(&self) -> bool {
        self.pending > 0
    }
    pub fn check(&mut self) {
        let Some(c) = &self.center else { return };
        if self.permission.is_none() {
            self.status = "Memeriksa izin macOS…";
        }
        let tx = self.tx.clone();
        self.pending += 1;
        c.getNotificationSettingsWithCompletionHandler(&RcBlock::new(
            move |settings: NonNull<UNNotificationSettings>| {
                let s = unsafe { settings.as_ref() };
                let _ = tx.send(Reply::Permission(
                    s.authorizationStatus(),
                    s.soundSetting() == UNNotificationSetting::Enabled,
                ));
            },
        ));
    }
    pub fn authorize(&mut self) {
        let Some(c) = &self.center else { return };
        if self.permission == Some(UNAuthorizationStatus::Denied) {
            self.feedback = Some("Aktifkan WaktuSholat di Pengaturan Sistem → Notifikasi.".into());
            return;
        }
        let tx = self.tx.clone();
        self.pending += 1;
        c.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &RcBlock::new(move |_: Bool, error: *mut NSError| {
                let _ = tx.send(Reply::Requested(error.is_null()));
            }),
        );
    }
    fn allowed(&self) -> bool {
        matches!(
            self.permission,
            Some(UNAuthorizationStatus::Authorized | UNAuthorizationStatus::Provisional)
        )
    }
    pub fn test(&mut self, mode: SoundMode, lang: waktusholat::language::UiLanguage) {
        if !self.allowed() {
            self.feedback = Some("Izinkan notifikasi di macOS terlebih dahulu.".into());
            return;
        }
        let request = make_request(
            "test",
            "WaktuSholat",
            lang.text("Notifikasi tes berhasil."),
            mode != SoundMode::Silent,
            None,
        );
        self.submit(&request);
        self.feedback = Some("Notifikasi tes dikirim.".into());
    }
    fn submit(&self, request: &UNNotificationRequest) {
        let tx = self.tx.clone();
        let callback = RcBlock::new(move |err: *mut NSError| {
            if let Some(error) = unsafe { err.as_ref() } {
                let _ = tx.send(Reply::Failed(error.localizedDescription().to_string()));
            }
        });
        if let Some(c) = &self.center {
            c.addNotificationRequest_withCompletionHandler(request, Some(&callback));
        }
    }
    pub fn update(&mut self, engine: &Engine, force: bool) -> Option<NextPrayer> {
        let now = Utc::now();
        let key = (
            engine.revision,
            now.with_timezone(&engine.offset()).date_naive(),
        );
        let mut refresh = force || self.key != Some(key);
        let mut existing = None;
        while let Ok(reply) = self.rx.try_recv() {
            if !matches!(reply, Reply::Failed(_)) {
                self.pending = self.pending.saturating_sub(1);
            }
            match reply {
                Reply::Requested(ok) => {
                    if !ok {
                        self.feedback = Some("Gagal meminta izin notifikasi macOS.".into());
                    }
                    self.check();
                }
                Reply::Permission(status, sound) => {
                    refresh |= self.permission != Some(status);
                    self.permission = Some(status);
                    self.status = match status {
                        UNAuthorizationStatus::Authorized if sound => "Diizinkan",
                        UNAuthorizationStatus::Authorized => "Diizinkan · suara macOS mati",
                        UNAuthorizationStatus::Provisional => "Diizinkan tanpa bunyi",
                        UNAuthorizationStatus::Denied => "Diblokir di Pengaturan Sistem",
                        _ => "Belum diizinkan · klik Izinkan",
                    };
                }
                Reply::Pending(generation, ids) if generation == self.generation => {
                    existing = Some(ids)
                }
                Reply::Pending(..) => (),
                Reply::Failed(reason) => {
                    self.feedback = Some(format!("Notifikasi gagal: {reason}"))
                }
            }
        }
        let play = self.audio.due(now).filter(|_| {
            self.key
                .is_some_and(|(revision, _)| revision == engine.revision)
        });
        if refresh {
            self.key = Some(key);
            self.reminders = plan(&engine.months, &engine.settings, now);
            self.audio.replace(&self.reminders);
            self.generation += 1;
            if let Some(c) = &self.center {
                let generation = self.generation;
                let tx = self.tx.clone();
                self.pending += 1;
                c.getPendingNotificationRequestsWithCompletionHandler(&RcBlock::new(
                    move |requests: NonNull<NSArray<UNNotificationRequest>>| {
                        let ids = unsafe { requests.as_ref() }
                            .to_vec()
                            .iter()
                            .map(|r| r.identifier().to_string())
                            .filter(|s| s.starts_with("ws."))
                            .collect();
                        let _ = tx.send(Reply::Pending(generation, ids));
                    },
                ));
            }
        } else if let Some(ids) = existing {
            self.reconcile(engine, ids);
        }
        play
    }
    fn reconcile(&self, engine: &Engine, mut stale: HashSet<String>) {
        let Some(c) = &self.center else { return };
        if self.permission.is_none() {
            return;
        }
        let city = &engine.settings.city;
        let mut missing = vec![];
        if self.allowed() {
            for r in &self.reminders {
                let id = r.id(&city.key);
                if r.at > Utc::now() && !stale.remove(&id) {
                    missing.push((id, r));
                }
            }
        }
        if !stale.is_empty() {
            let ids: Vec<_> = stale.iter().map(|id| NSString::from_str(id)).collect();
            c.removePendingNotificationRequestsWithIdentifiers(&NSArray::from_retained_slice(&ids));
        }
        for (id, r) in missing {
            let body = format!(
                "{} · {} {}",
                city.label,
                r.language.names()[r.event],
                r.time.format("%H:%M")
            );
            self.submit(&make_request(
                &id,
                &r.title(),
                &body,
                r.sound == SoundMode::System,
                Some(r),
            ));
        }
    }
}

fn make_request(
    id: &str,
    title: &str,
    body: &str,
    sound: bool,
    reminder: Option<&Reminder>,
) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    if sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let trigger = reminder.map(|r| {
        let at = r.at;
        let date = NSDateComponents::new();
        let calendar = NSCalendar::initWithCalendarIdentifier(NSCalendar::alloc(), unsafe {
            NSCalendarIdentifierGregorian
        });
        date.setCalendar(calendar.as_deref());
        date.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
        date.setYear(at.year() as isize);
        date.setMonth(at.month() as isize);
        date.setDay(at.day() as isize);
        date.setHour(at.hour() as isize);
        date.setMinute(at.minute() as isize);
        date.setSecond(at.second() as isize);
        UNCalendarNotificationTrigger::triggerWithDateMatchingComponents_repeats(&date, false)
    });
    UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(id),
        &content,
        trigger.as_deref().map(|t| &**t),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_trigger_keeps_absolute_time_and_sound_choice() {
        objc2::rc::autoreleasepool(|_| {
            let at = (Utc::now() + chrono::Duration::hours(12))
                .with_nanosecond(0)
                .unwrap();
            let r = Reminder {
                at,
                time: at.time(),
                event: 1,
                early: 10,
                sound: SoundMode::System,
                language: Default::default(),
                ui_language: Default::default(),
            };
            let req = make_request(&r.id("308"), &r.title(), "Jakarta", true, Some(&r));
            assert!(req.content().sound().is_some());
            let trigger = req
                .trigger()
                .unwrap()
                .downcast::<UNCalendarNotificationTrigger>()
                .unwrap();
            assert_eq!(
                trigger.nextTriggerDate().unwrap().timeIntervalSince1970() as i64,
                at.timestamp()
            );
            let silent = make_request("test", "Uji", "Tanpa suara", false, None);
            assert!(silent.content().sound().is_none());
            assert!(silent.trigger().is_none());
        });
    }
}
