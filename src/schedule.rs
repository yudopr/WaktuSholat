use crate::Result;
use chrono::{DateTime, Datelike, FixedOffset, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};

pub const EVENTS: [&str; 8] = [
    "Imsyak", "Subuh", "Terbit", "Dhuha", "Dzuhur", "Ashar", "Maghrib", "Isya",
];
pub const OBLIGATORY: [usize; 5] = [1, 4, 5, 6, 7];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct City {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Day {
    pub date: NaiveDate,
    #[serde(with = "time_format")]
    pub imsyak: NaiveTime,
    #[serde(with = "time_format")]
    pub subuh: NaiveTime,
    #[serde(with = "time_format")]
    pub terbit: NaiveTime,
    #[serde(with = "time_format")]
    pub dhuha: NaiveTime,
    #[serde(with = "time_format")]
    pub dzuhur: NaiveTime,
    #[serde(with = "time_format")]
    pub ashar: NaiveTime,
    #[serde(with = "time_format")]
    pub maghrib: NaiveTime,
    #[serde(with = "time_format")]
    pub isya: NaiveTime,
}
impl Day {
    pub fn times(&self) -> [NaiveTime; 8] {
        [
            self.imsyak,
            self.subuh,
            self.terbit,
            self.dhuha,
            self.dzuhur,
            self.ashar,
            self.maghrib,
            self.isya,
        ]
    }
    pub fn new(date: NaiveDate, t: [NaiveTime; 8]) -> Self {
        Self {
            date,
            imsyak: t[0],
            subuh: t[1],
            terbit: t[2],
            dhuha: t[3],
            dzuhur: t[4],
            ashar: t[5],
            maghrib: t[6],
            isya: t[7],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Month {
    pub schema_version: u32,
    pub source_url: String,
    pub source_city_key: String,
    pub city_label: String,
    pub offset_seconds: i32,
    pub year: i32,
    pub month: u32,
    pub fetched_at_utc: DateTime<Utc>,
    pub schedule: Vec<Day>,
}
impl Month {
    pub fn offset(&self) -> FixedOffset {
        FixedOffset::east_opt(self.offset_seconds).expect("validated offset")
    }
    pub fn validate(&self, city: &City, year: i32, month: u32, offset: Option<i32>) -> Result<()> {
        if self.schema_version != 1
            || self.source_city_key != city.key
            || self.city_label != city.label
            || self.year != year
            || self.month != month
        {
            return Err("Identitas jadwal tidak cocok".into());
        }
        if ![25200, 28800, 32400].contains(&self.offset_seconds)
            || offset.is_some_and(|o| o != self.offset_seconds)
        {
            return Err("Zona waktu tidak cocok atau tidak didukung".into());
        }
        if self.schedule.len() != days_in_month(year, month)? as usize {
            return Err("Bulan tidak lengkap".into());
        }
        for (i, d) in self.schedule.iter().enumerate() {
            if d.date
                != NaiveDate::from_ymd_opt(year, month, i as u32 + 1)
                    .ok_or("Tanggal tidak valid")?
                || !d.times().windows(2).all(|t| t[0] < t[1])
            {
                return Err("Tanggal duplikat, tidak berurutan, atau waktu tidak wajar".into());
            }
        }
        Ok(())
    }
}
pub fn days_in_month(year: i32, month: u32) -> Result<u32> {
    let start = NaiveDate::from_ymd_opt(year, month, 1).ok_or("Bulan tidak valid")?;
    let end = start
        .checked_add_months(chrono::Months::new(1))
        .ok_or("Bulan di luar rentang")?;
    Ok((end - start).num_days() as u32)
}
pub fn parse_time(value: &str) -> Result<NaiveTime> {
    let b = value.as_bytes();
    if b.len() != 5 || b[2] != b':' || ![b[0], b[1], b[3], b[4]].iter().all(u8::is_ascii_digit) {
        return Err("Waktu harus HH:MM".into());
    }
    Ok(NaiveTime::parse_from_str(value, "%H:%M")?)
}
mod time_format {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        t: &NaiveTime,
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&t.format("%H:%M").to_string())
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<NaiveTime, D::Error> {
        parse_time(&String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}
pub fn month_after(year: i32, month: u32) -> Result<(i32, u32)> {
    let d = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or("Bulan tidak valid")?
        .checked_add_months(chrono::Months::new(1))
        .ok_or("Bulan di luar rentang")?;
    Ok((d.year(), d.month()))
}
