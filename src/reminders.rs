use crate::{
    engine::NextPrayer,
    language::UiLanguage,
    schedule::Month,
    settings::{PrayerLanguage, Settings, SoundMode},
};
use chrono::{DateTime, Duration, NaiveTime, TimeZone, Utc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    pub at: DateTime<Utc>,
    pub time: NaiveTime,
    pub event: usize,
    pub early: u32,
    pub sound: SoundMode,
    pub language: PrayerLanguage,
    pub ui_language: UiLanguage,
}

impl Reminder {
    pub fn id(&self, city: &str) -> String {
        format!(
            "ws.{city}.{}.{}.{}.{:?}.{:?}.{:?}",
            self.at.timestamp(),
            self.event,
            self.early,
            self.sound,
            self.language,
            self.ui_language
        )
    }
    pub fn title(&self) -> String {
        let name = self.language.names()[self.event];
        match (self.ui_language, self.early) {
            (UiLanguage::Indonesian, 0) => format!("Waktu {name}"),
            (UiLanguage::Indonesian, m) => format!("{name} dalam {m} menit"),
            (UiLanguage::English, 0) => format!("Time for {name}"),
            (UiLanguage::English, m) => format!("{name} in {m} minutes"),
            (UiLanguage::Arabic, 0) => format!("حان وقت {name}"),
            (UiLanguage::Arabic, m @ (5 | 10)) => format!("بقيت {m} دقائق على {name}"),
            (UiLanguage::Arabic, m) => format!("بقيت {m} دقيقة على {name}"),
        }
    }
}

// A rolling three-day window stays within 48 requests even with all eight events enabled.
pub fn plan(months: &[Month], settings: &Settings, now: DateTime<Utc>) -> Vec<Reminder> {
    let mut out = Vec::new();
    for month in months
        .iter()
        .filter(|m| m.source_city_key == settings.city.key)
    {
        let offset = month.offset();
        let today = now.with_timezone(&offset).date_naive();
        for day in month
            .schedule
            .iter()
            .filter(|day| (0..3).contains(&(day.date - today).num_days()))
        {
            for (event, time) in day.times().into_iter().enumerate() {
                if !settings.enabled_events[event] {
                    continue;
                }
                let when = offset
                    .from_local_datetime(&day.date.and_time(time))
                    .unwrap()
                    .to_utc();
                for early in [settings.early_minutes, settings.on_time.then_some(0)]
                    .into_iter()
                    .flatten()
                {
                    let at = when - Duration::minutes(i64::from(early));
                    if at <= now {
                        continue;
                    }
                    let sound = match (settings.sound_mode, early) {
                        (SoundMode::Adhan, 1..) => SoundMode::System,
                        (mode, _) => mode,
                    };
                    out.push(Reminder {
                        at,
                        time,
                        event,
                        early,
                        sound,
                        language: settings.prayer_language,
                        ui_language: settings.ui_language,
                    });
                }
            }
        }
    }
    out.sort_unstable_by_key(|r| (r.at, r.event, r.early));
    out.dedup();
    out
}

#[derive(Default)]
pub struct AdhanQueue {
    next: Vec<NextPrayer>,
    last_played: Option<DateTime<Utc>>,
}

impl AdhanQueue {
    pub fn replace(&mut self, reminders: &[Reminder]) {
        self.next = reminders
            .iter()
            .filter(|r| r.sound == SoundMode::Adhan)
            .map(|r| NextPrayer {
                event: r.event,
                at: r.at,
            })
            .collect();
    }

    // Discard stale events after sleep and never replay a boundary on repeated ticks.
    pub fn due(&mut self, now: DateTime<Utc>) -> Option<NextPrayer> {
        let count = self.next.partition_point(|p| p.at <= now);
        let prayer = self.next.drain(..count).next_back()?;
        let at = prayer.at;
        if now - at > Duration::seconds(15) || self.last_played.is_some_and(|last| last >= at) {
            return None;
        }
        self.last_played = Some(at);
        Some(prayer)
    }
}
