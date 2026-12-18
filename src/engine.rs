use crate::{
    cache,
    schedule::{City, Month, OBLIGATORY, month_after},
    scraper::Source,
    settings::{DisplayMode, PrayerLanguage, Settings},
};
use chrono::{DateTime, Datelike, Duration, FixedOffset, TimeZone, Utc};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::Instant,
};
#[derive(Clone, Debug)]
pub struct NextPrayer {
    pub event: usize,
    pub at: DateTime<Utc>,
}
pub fn next_prayer(months: &[Month], now: DateTime<Utc>) -> Option<NextPrayer> {
    let reference = months.first()?;
    let today = now.with_timezone(&reference.offset()).date_naive();
    let tomorrow = today.succ_opt()?;
    if !months
        .iter()
        .any(|m| m.schedule.iter().any(|d| d.date == today))
    {
        return None;
    }
    months
        .iter()
        .filter(|m| {
            m.source_city_key == reference.source_city_key
                && m.offset_seconds == reference.offset_seconds
        })
        .flat_map(|m| {
            m.schedule
                .iter()
                .filter(move |d| d.date == today || d.date == tomorrow)
                .flat_map(move |d| {
                    OBLIGATORY.into_iter().map(move |event| NextPrayer {
                        event,
                        at: m
                            .offset()
                            .from_local_datetime(&d.date.and_time(d.times()[event]))
                            .single()
                            .unwrap()
                            .with_timezone(&Utc),
                    })
                })
        })
        .filter(|p| p.at > now)
        .min_by_key(|p| p.at)
}
pub fn countdown(seconds: i64, with_seconds: bool) -> String {
    let s = seconds.max(0);
    if with_seconds {
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        let m = (s + 59) / 60;
        format!("{:02}:{:02}", m / 60, m % 60)
    }
}
pub fn menu_title(
    mode: DisplayMode,
    next: Option<&NextPrayer>,
    now: DateTime<Utc>,
    offset: FixedOffset,
) -> String {
    menu_title_in(mode, next, now, offset, PrayerLanguage::default())
}
pub fn menu_title_in(
    mode: DisplayMode,
    next: Option<&NextPrayer>,
    now: DateTime<Utc>,
    offset: FixedOffset,
    language: PrayerLanguage,
) -> String {
    let Some(p) = next else {
        return String::new();
    };
    let name = language.names()[p.event];
    let time = p.at.with_timezone(&offset).format("%H:%M");
    let remaining = countdown(((p.at - now).num_milliseconds() + 999) / 1000, false);
    match mode {
        DisplayMode::Icon => String::new(),
        DisplayMode::Time => format!(" {name} {time}"),
        DisplayMode::Countdown => format!(" {name} {remaining}"),
        DisplayMode::TimeCountdown => format!(" {name} {time} · {remaining}"),
    }
}
struct FetchResult {
    generation: u64,
    city: City,
    result: std::result::Result<(Vec<Month>, Vec<City>), String>,
}
pub struct Engine {
    pub root: PathBuf,
    pub settings: Settings,
    pub cities: Vec<City>,
    pub months: Vec<Month>,
    pub status: String,
    pub loading: bool,
    pub revision: u64,
    generation: u64,
    receiver: Option<Receiver<FetchResult>>,
    retry_at: DateTime<Utc>,
    failures: usize,
    last_manual: Option<Instant>,
}
impl Engine {
    pub fn new(root: PathBuf) -> Self {
        let settings = Settings::load(&root.join("settings.json"));
        let cities = cache::read_json(&root.join("cache/cities.json"))
            .unwrap_or_else(|_| vec![settings.city.clone()]);
        let mut s = Self {
            root,
            settings,
            cities,
            months: Vec::new(),
            status: "Jadwal tidak tersedia".into(),
            loading: false,
            revision: 0,
            generation: 0,
            receiver: None,
            retry_at: Utc::now(),
            failures: 0,
            last_manual: None,
        };
        s.load_cache();
        s
    }
    pub fn offset(&self) -> FixedOffset {
        self.months
            .first()
            .map(Month::offset)
            .unwrap_or_else(|| FixedOffset::east_opt(25200).unwrap())
    }
    pub fn load_cache(&mut self) {
        self.months.clear();
        let now = Utc::now().with_timezone(&self.offset());
        let date = now.date_naive().with_day(1).unwrap();
        for d in [
            date.checked_sub_months(chrono::Months::new(1)),
            Some(date),
            date.checked_add_months(chrono::Months::new(1)),
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(m) = cache::read_month(&self.root, &self.settings.city, d.year(), d.month()) {
                self.months.push(m);
            }
        }
        self.status = if self.months.is_empty() {
            "Jadwal tidak tersedia"
        } else {
            "Cache lokal"
        }
        .into();
        self.revision += 1;
    }
    pub fn change_city(&mut self, city: City) {
        self.generation += 1;
        self.settings.city = city;
        self.months.clear();
        self.failures = 0;
        self.retry_at = Utc::now();
        self.load_cache();
        self.save();
        self.refresh(false);
    }
    pub fn save(&mut self) {
        if cache::atomic_json(&self.root.join("settings.json"), &self.settings).is_err() {
            self.status = "Pengaturan gagal disimpan".into();
        }
        self.revision += 1;
    }
    pub fn refresh(&mut self, manual: bool) {
        if self.loading {
            return;
        }
        if manual && self.last_manual.is_some_and(|t| t.elapsed().as_secs() < 60) {
            self.status = "Tunggu 60 detik sebelum memperbarui".into();
            return;
        }
        if manual {
            self.last_manual = Some(Instant::now());
        }
        self.loading = true;
        self.status = "Memperbarui jadwal…".into();
        let city = self.settings.city.clone();
        let generation = self.generation;
        let now = Utc::now().with_timezone(&self.offset());
        let year = now.year();
        let month = now.month();
        let offset = self.months.first().map(|m| m.offset_seconds);
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> crate::Result<(Vec<Month>, Vec<City>)> {
                let source = Source::new()?;
                let cities = source.discover()?;
                if !cities.contains(&city) {
                    return Err("Kota tidak ditemukan pada sumber".into());
                }
                let current = source.fetch(&city, year, month, offset)?;
                let mut months = vec![current];
                if now.day() + 7 > crate::schedule::days_in_month(year, month)? {
                    let (y, m) = month_after(year, month)?;
                    months.push(source.fetch(&city, y, m, Some(months[0].offset_seconds))?);
                }
                Ok((months, cities))
            })();
            let _ = tx.send(FetchResult {
                generation,
                city,
                result: result.map_err(|e| e.to_string()),
            });
        });
    }
    pub fn poll(&mut self) {
        if let Some(message) = self.receiver.as_ref().and_then(|r| r.try_recv().ok()) {
            self.loading = false;
            self.receiver = None;
            if message.generation != self.generation || message.city != self.settings.city {
                self.refresh(false);
                return;
            }
            match message.result {
                Ok((months, cities)) => {
                    let mut saved = true;
                    for m in &months {
                        if cache::save_month(&self.root, &self.settings.city, m).is_err() {
                            saved = false;
                        }
                    }
                    let _ = cache::atomic_json(&self.root.join("cache/cities.json"), &cities);
                    self.cities = cities;
                    for m in months {
                        self.months
                            .retain(|old| (old.year, old.month) != (m.year, m.month));
                        self.months.push(m);
                    }
                    self.status = if saved {
                        "Tersinkron"
                    } else {
                        "Jadwal tersedia; cache gagal disimpan"
                    }
                    .into();
                    self.failures = 0;
                    self.retry_at = Utc::now() + Duration::hours(24);
                    self.revision += 1;
                    cache::log(&self.root, "Schedule refresh succeeded");
                }
                Err(e) => {
                    self.status =
                        "Offline / gagal memperbarui; menggunakan cache jika tersedia".into();
                    let delays = [300, 1800, 7200, 86400];
                    self.retry_at = Utc::now() + Duration::seconds(delays[self.failures.min(3)]);
                    self.failures += 1;
                    cache::log(&self.root, &format!("Schedule refresh failed: {e}"));
                }
            }
        }
        let now = Utc::now();
        let fresh = self
            .months
            .iter()
            .filter(|m| m.source_city_key == self.settings.city.key)
            .map(|m| m.fetched_at_utc)
            .max()
            .is_some_and(|t| now - t < Duration::hours(24));
        let local = now.with_timezone(&self.offset());
        let current_covered = self
            .months
            .iter()
            .any(|m| m.year == local.year() && m.month == local.month());
        let next_missing = month_after(local.year(), local.month()).is_ok_and(|(y, m)| {
            local.day() + 7
                > crate::schedule::days_in_month(local.year(), local.month()).unwrap_or(31)
                && !self
                    .months
                    .iter()
                    .any(|month| month.year == y && month.month == m)
        });
        if !self.loading && now >= self.retry_at && (!fresh || !current_covered || next_missing) {
            self.refresh(false);
        }
    }
    pub fn last_sync(&self) -> String {
        let lang = self.settings.ui_language;
        self.months
            .iter()
            .map(|m| m.fetched_at_utc)
            .max()
            .map(|t| {
                format!(
                    "{}: {}{}",
                    lang.text("Sinkron"),
                    t.with_timezone(&self.offset()).format("%d/%m %H:%M"),
                    if Utc::now() - t >= Duration::hours(24) {
                        lang.text(" · usang")
                    } else {
                        ""
                    }
                )
            })
            .unwrap_or_else(|| lang.text("Belum pernah sinkron").into())
    }
}
