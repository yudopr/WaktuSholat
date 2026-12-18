use chrono::{DateTime, Duration, NaiveDate, Utc};
use std::path::PathBuf;
use waktusholat::{
    cache,
    engine::{countdown, menu_title, next_prayer},
    schedule::{City, Day, Month, days_in_month, parse_time},
    settings::{DisplayMode, Settings},
};
fn now(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}
fn month(y: i32, m: u32) -> Month {
    let times = [
        "03:58", "04:08", "05:29", "05:53", "11:47", "15:14", "18:02", "19:18",
    ]
    .map(|t| parse_time(t).unwrap());
    Month {
        schema_version: 1,
        source_url: waktusholat::scraper::SOURCE.into(),
        source_city_key: "308".into(),
        city_label: "Jakarta Pusat".into(),
        offset_seconds: 25200,
        year: y,
        month: m,
        fetched_at_utc: now("2026-12-01T00:00:00Z"),
        schedule: (1..=days_in_month(y, m).unwrap())
            .map(|d| Day::new(NaiveDate::from_ymd_opt(y, m, d).unwrap(), times))
            .collect(),
    }
}
fn city() -> City {
    Settings::default().city
}
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "waktusholat-test-{}-{}-{}",
            NEXT.fetch_add(1, Ordering::Relaxed),
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        std::fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn prayer_boundaries_and_selected_timezone() {
    let months = vec![month(2026, 12)];
    for (instant, event) in [
        ("2026-12-10T20:00:00Z", 1),
        ("2026-12-10T21:08:00Z", 4),
        ("2026-12-11T05:00:00Z", 5),
        ("2026-12-11T12:19:00Z", 1),
        ("2026-12-11T17:00:00Z", 1),
    ] {
        assert_eq!(next_prayer(&months, now(instant)).unwrap().event, event);
    }
    let p = next_prayer(&months, now("2026-12-10T20:00:00Z")).unwrap();
    assert_eq!(p.at, now("2026-12-10T21:08:00Z"));
    let mut bali = months;
    bali[0].offset_seconds = 28800;
    assert_eq!(
        next_prayer(&bali, now("2026-12-10T20:00:00Z")).unwrap().at,
        now("2026-12-10T20:08:00Z")
    );
}
#[test]
fn rollover_missing_coverage_and_rollback() {
    let december = month(2026, 12);
    let january = month(2027, 1);
    let late = now("2026-12-31T13:00:00Z");
    assert!(next_prayer(std::slice::from_ref(&december), late).is_none());
    let months = vec![december, january];
    assert_eq!(
        next_prayer(&months, late).unwrap().at,
        now("2026-12-31T21:08:00Z")
    );
    assert!(next_prayer(&[month(2027, 1)], now("2026-12-15T00:00:00Z")).is_none());
    let forward = next_prayer(&months, now("2026-12-11T05:00:00Z")).unwrap();
    let backward = next_prayer(&months, now("2026-12-11T04:00:00Z")).unwrap();
    assert!(backward.at < forward.at);
}
#[test]
fn countdown_and_display_modes() {
    assert_eq!(countdown(61, false), "00:02");
    assert_eq!(countdown(60, false), "00:01");
    assert_eq!(countdown(-1, true), "00:00:00");
    assert_eq!(countdown(3661, true), "01:01:01");
    let m = month(2026, 12);
    let current = now("2026-12-11T04:46:00.500Z");
    let p = next_prayer(std::slice::from_ref(&m), current).unwrap();
    assert_eq!(
        menu_title(DisplayMode::Countdown, Some(&p), current, m.offset()),
        " Dzuhur 00:01"
    );
    assert_eq!(
        menu_title(DisplayMode::Time, Some(&p), current, m.offset()),
        " Dzuhur 11:47"
    );
    assert_eq!(
        menu_title(DisplayMode::Icon, Some(&p), current, m.offset()),
        ""
    );
    assert_eq!(
        menu_title(DisplayMode::TimeCountdown, Some(&p), current, m.offset()),
        " Dzuhur 11:47 · 00:01"
    );
    assert_eq!(
        menu_title(DisplayMode::Countdown, None, current, m.offset()),
        ""
    );
}
#[test]
fn stale_cache_is_usable_but_corruption_is_rejected() {
    let temp = Temp::new();
    let m = month(2026, 12);
    cache::save_month(&temp.0, &city(), &m).unwrap();
    let loaded = cache::read_month(&temp.0, &city(), 2026, 12).unwrap();
    assert!(Utc::now() - loaded.fetched_at_utc > Duration::hours(24));
    assert!(next_prayer(&[loaded], now("2026-12-11T04:00:00Z")).is_some());
    let path = cache::month_path(&temp.0, &city(), 2026, 12).unwrap();
    std::fs::write(&path, "invalid JSON").unwrap();
    assert!(cache::read_month(&temp.0, &city(), 2026, 12).is_err());
    let mut wrong = m;
    wrong.schedule.pop();
    assert!(cache::save_month(&temp.0, &city(), &wrong).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "invalid JSON");
    assert!(cache::read_month(&temp.0, &city(), 2027, 1).is_err());
}
#[test]
fn failed_atomic_replacement_preserves_destination() {
    let temp = Temp::new();
    let target = temp.0.join("existing");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("sentinel"), "preserve").unwrap();
    assert!(cache::atomic_json(&target, &Settings::default()).is_err());
    assert_eq!(
        std::fs::read_to_string(target.join("sentinel")).unwrap(),
        "preserve"
    );
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 1);
    assert!(
        cache::month_path(
            &temp.0,
            &City {
                key: "../../escape".into(),
                label: "bad".into()
            },
            2026,
            12
        )
        .is_err()
    );
}
#[test]
fn settings_defaults_migration_and_persistence() {
    let temp = Temp::new();
    let path = temp.0.join("settings.json");
    let s = Settings::load(&path);
    assert_eq!(s.city.label, "Jakarta Pusat");
    assert_eq!(s.early_minutes, Some(10));
    assert!(!s.launch_at_login);
    assert_eq!(
        s.enabled_events,
        [false, true, false, false, true, true, true, true]
    );
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).city, city());
    std::fs::write(&path, r#"{"schema_version":0,"early_minutes":12}"#).unwrap();
    assert_eq!(Settings::load(&path).early_minutes, Some(10));
    std::fs::write(&path, r#"{"schema_version":999}"#).unwrap();
    assert_eq!(Settings::load(&path).schema_version, 1);
    std::fs::write(&path, "broken").unwrap();
    assert_eq!(Settings::load(&path).city, city());
}

#[test]
fn reminder_choices_and_timezones() {
    use waktusholat::{reminders::plan, settings::SoundMode};
    let mut m = month(2026, 12);
    m.offset_seconds = 28800;
    let instant = now("2026-12-10T19:00:00Z");
    let mut s = Settings {
        enabled_events: [true; 8],
        sound_mode: SoundMode::Adhan,
        ..Settings::default()
    };
    for lead in [5, 10, 15, 30] {
        s.early_minutes = Some(lead);
        let reminders = plan(std::slice::from_ref(&m), &s, instant);
        assert_eq!(reminders.len(), 48);
        for event in 0..8 {
            let mut pair = reminders.iter().filter(|r| r.event == event);
            let (a, b) = (pair.next().unwrap(), pair.next().unwrap());
            assert_eq!(b.at - a.at, Duration::minutes(lead.into()));
            assert_eq!(
                (a.early, a.sound, b.early, b.sound),
                (lead, SoundMode::System, 0, SoundMode::Adhan)
            );
            assert_ne!(a.id("308"), b.id("308"));
        }
        assert_eq!(
            reminders
                .iter()
                .find(|r| r.event == 1 && r.early == 0)
                .unwrap()
                .at,
            now("2026-12-10T20:08:00Z")
        );
    }
    s.on_time = false;
    s.sound_mode = SoundMode::Silent;
    s.enabled_events = [false; 8];
    s.enabled_events[2] = true;
    let reminders = plan(std::slice::from_ref(&m), &s, instant);
    assert_eq!(reminders.len(), 3);
    assert!(
        reminders
            .iter()
            .all(|r| r.sound == SoundMode::Silent && r.event == 2 && r.early == 30)
    );
    s.early_minutes = None;
    assert!(plan(&[m], &s, instant).is_empty());
}

#[test]
fn reminders_roll_over_and_do_not_replay() {
    use waktusholat::{
        reminders::{AdhanQueue, plan},
        settings::SoundMode,
    };
    let mut s = Settings {
        early_minutes: None,
        sound_mode: SoundMode::Adhan,
        ..Settings::default()
    };
    let months = [month(2027, 1), month(2026, 12), month(2026, 12)];
    let instant = now("2026-12-31T12:17:59Z");
    let reminders = plan(&months, &s, instant);
    assert_eq!(reminders.len(), 11);
    assert_eq!(reminders[0].at, instant + Duration::seconds(1));
    assert_eq!(reminders[1].at, now("2026-12-31T21:08:00Z"));
    assert_eq!(plan(&months, &s, reminders[0].at).len(), 10);
    let mut queue = AdhanQueue::default();
    queue.replace(&reminders);
    assert!(queue.due(instant).is_none());
    let active = queue.due(reminders[0].at).unwrap();
    assert_eq!(active.event, 7);
    assert_eq!(next_prayer(&months, active.at).unwrap().event, 1);
    let title = menu_title(
        DisplayMode::Countdown,
        Some(&active),
        active.at + Duration::minutes(2),
        months[0].offset(),
    );
    assert_eq!(title, " Isya 00:00");
    queue.replace(&reminders);
    assert!(queue.due(reminders[0].at).is_none());
    assert!(queue.due(reminders[1].at + Duration::minutes(1)).is_none());
    s.city.key = "999".into();
    assert!(plan(&months, &s, instant).is_empty());
}

#[test]
fn prayer_language_changes_labels_without_changing_schedule() {
    use waktusholat::{
        engine::menu_title_in,
        reminders::plan,
        settings::{PrayerLanguage, SoundMode},
    };
    let temp = Temp::new();
    let path = temp.0.join("settings.json");
    std::fs::write(
        &path,
        r#"{"schema_version":1,"audio_path":"/tmp/uji adzan.mp3","sound_mode":"Adhan"}"#,
    )
    .unwrap();
    let mut settings = Settings::load(&path);
    assert_eq!(settings.prayer_language, PrayerLanguage::Indonesian);
    let months = [month(2026, 12)];
    let instant = now("2026-12-10T20:00:00Z");
    let original = plan(&months, &settings, instant);
    settings.prayer_language = PrayerLanguage::Arabic;
    settings.save(&path).unwrap();
    let saved = Settings::load(&path);
    assert_eq!(saved.prayer_language, PrayerLanguage::Arabic);
    assert_eq!(saved.sound_mode, SoundMode::Adhan);
    assert_eq!(saved.audio_path, Some(PathBuf::from("/tmp/uji adzan.mp3")));
    let next = next_prayer(&months, instant);
    let title = menu_title_in(
        DisplayMode::Time,
        next.as_ref(),
        instant,
        months[0].offset(),
        saved.prayer_language,
    );
    assert_eq!(title, " الفجر 04:08");
    let translated = plan(&months, &saved, instant);
    assert_eq!(original.len(), translated.len());
    assert_eq!(translated[0].title(), "الفجر dalam 10 menit");
    assert_eq!(translated[1].title(), "Waktu الفجر");
    for (old, new) in original.iter().zip(translated) {
        assert_eq!(
            (old.at, old.event, old.sound),
            (new.at, new.event, new.sound)
        );
        assert_ne!(old.id("308"), new.id("308"));
    }
}

#[test]
fn app_and_prayer_languages_are_independent() {
    use waktusholat::{language::UiLanguage, reminders::plan, settings::PrayerLanguage};
    let temp = Temp::new();
    let path = temp.0.join("settings.json");
    std::fs::write(&path, r#"{"prayer_language":"Arabic"}"#).unwrap();
    let previous = Settings::load(&path);
    assert_eq!(previous.ui_language, UiLanguage::Indonesian);
    assert_eq!(previous.prayer_language, PrayerLanguage::Arabic);
    let instant = now("2026-12-10T20:00:00Z");
    let months = [month(2026, 12)];
    let mut ids = std::collections::HashSet::new();
    assert_eq!(
        PrayerLanguage::English.names(),
        [
            "Imsak", "Fajr", "Sunrise", "Duha", "Dhuhr", "Asr", "Maghrib", "Isha"
        ]
    );
    for ui_language in UiLanguage::ALL {
        assert_eq!(UiLanguage::from_index(ui_language as isize), ui_language);
        for prayer_language in PrayerLanguage::ALL {
            let s = Settings {
                ui_language,
                prayer_language,
                ..Settings::default()
            };
            s.save(&path).unwrap();
            let loaded = Settings::load(&path);
            assert_eq!(
                (loaded.ui_language, loaded.prayer_language),
                (ui_language, prayer_language)
            );
            let reminders = plan(&months, &loaded, instant);
            let name = prayer_language.names()[1];
            assert_eq!(
                reminders[0].title(),
                match ui_language {
                    UiLanguage::English => format!("{name} in 10 minutes"),
                    UiLanguage::Indonesian => format!("{name} dalam 10 menit"),
                    UiLanguage::Arabic => format!("بقيت 10 دقائق على {name}"),
                }
            );
            assert!(reminders[1].title().contains(name));
            assert!(ids.insert(reminders[1].id(&s.city.key)));
        }
    }
}
