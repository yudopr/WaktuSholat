use crate::{
    Result,
    schedule::{City, Day, Month, parse_time},
};
use chrono::{NaiveDate, Utc};
use scraper::{ElementRef, Html, Selector};
use std::{collections::HashSet, io::Read, time::Duration};

pub const SOURCE: &str = "https://www.jadwalsholat.org/jadwal-sholat/monthly.php";
const MONTHS: [&str; 12] = [
    "januari",
    "februari",
    "maret",
    "april",
    "mei",
    "juni",
    "juli",
    "agustus",
    "september",
    "oktober",
    "november",
    "desember",
];
fn selector(s: &str) -> Selector {
    Selector::parse(s).expect("static selector")
}
fn text(e: ElementRef<'_>) -> String {
    e.text()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
fn one(doc: &Html, s: &str) -> Result<String> {
    let sel = selector(s);
    let v: Vec<_> = doc.select(&sel).collect();
    if v.len() != 1 {
        return Err(format!("Konteks HTML tidak unik: {s}").into());
    }
    Ok(text(v[0]))
}
pub fn catalog(html: &str) -> Result<Vec<City>> {
    let doc = Html::parse_document(html);
    let mut seen = HashSet::new();
    let mut cities = Vec::new();
    for e in doc.select(&selector("select[name=kota] option")) {
        let key = e.value().attr("value").ok_or("ID kota hilang")?.to_string();
        let label = text(e);
        if key.is_empty()
            || !key.bytes().all(|b| b.is_ascii_digit())
            || !seen.insert(key.clone())
            || label.is_empty()
        {
            return Err("Katalog kota tidak valid".into());
        }
        cities.push(City { key, label });
    }
    if cities.is_empty() {
        return Err("Katalog kota tidak tersedia".into());
    }
    Ok(cities)
}
pub fn context(html: &str) -> Result<(String, i32, i32, u32)> {
    let doc = Html::parse_document(html);
    let h = one(&doc, "h1")?;
    let h = h
        .strip_prefix("Jadwal Sholat untuk ")
        .ok_or("Halaman bukan jadwal")?;
    let (city, offset) = h.rsplit_once(", GMT ").ok_or("Zona waktu hilang")?;
    let offset = match offset {
        "+7" => 25200,
        "+8" => 28800,
        "+9" => 32400,
        _ => return Err("Offset tidak didukung".into()),
    };
    let title = one(&doc, "h2")?.to_lowercase();
    let parts: Vec<_> = title.split_whitespace().collect();
    if parts.len() != 2 {
        return Err("Judul bulan tidak valid".into());
    }
    let month = MONTHS
        .iter()
        .position(|m| *m == parts[0])
        .ok_or("Bulan tidak dikenal")? as u32
        + 1;
    Ok((city.to_string(), offset, parts[1].parse()?, month))
}
pub fn parse(
    html: &str,
    city: &City,
    year: i32,
    month: u32,
    expected_offset: Option<i32>,
    url: &str,
) -> Result<Month> {
    let (label, offset, y, m) = context(html)?;
    if label != city.label || y != year || m != month {
        return Err("Kota atau bulan respons berbeda dari permintaan".into());
    }
    let doc = Html::parse_document(html);
    let selected = doc
        .select(&selector("select[name=kota] option[selected]"))
        .collect::<Vec<_>>();
    if selected.len() != 1
        || selected[0].value().attr("value") != Some(city.key.as_str())
        || text(selected[0]) != city.label
    {
        return Err("Pilihan kota respons tidak cocok".into());
    }
    let names = [
        "tanggal", "imsyak", "subuh", "terbit", "dhuha", "dzuhur", "ashar", "maghrib", "isya",
    ];
    let mut headers = None;
    for row in doc.select(&selector("tr")) {
        let cells: Vec<_> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| matches!(e.value().name(), "td" | "th"))
            .collect();
        let normalized: Vec<_> = cells
            .iter()
            .map(|e| match text(*e).to_lowercase().as_str() {
                "shubuh" => "subuh".into(),
                "ashr" => "ashar".into(),
                s => s.to_string(),
            })
            .collect();
        if normalized.iter().any(|n| n == "tanggal") {
            if headers.is_some()
                || normalized.len() != 9
                || !names
                    .iter()
                    .all(|n| normalized.iter().filter(|v| *v == n).count() == 1)
            {
                return Err("Header tidak dikenal atau duplikat".into());
            }
            let order: Vec<_> = names
                .iter()
                .map(|n| normalized.iter().position(|s| s == n).unwrap())
                .collect();
            headers = Some((row, order));
        }
    }
    let (header, order) = headers.ok_or("Tabel jadwal tidak ditemukan")?;
    let mut schedule = Vec::new();
    for node in header.next_siblings().filter_map(ElementRef::wrap) {
        if node.value().name() != "tr" {
            continue;
        }
        let cells: Vec<_> = node
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| matches!(e.value().name(), "td" | "th"))
            .map(text)
            .collect();
        if cells.len() == 1 && cells[0].starts_with("::") {
            break;
        }
        if cells.len() != 9 {
            return Err("Baris jadwal tidak lengkap".into());
        }
        let date = NaiveDate::from_ymd_opt(year, month, cells[order[0]].parse()?)
            .ok_or("Tanggal tidak valid")?;
        let times = order[1..]
            .iter()
            .map(|i| parse_time(&cells[*i]))
            .collect::<Result<Vec<_>>>()?;
        schedule.push(Day::new(
            date,
            times.try_into().map_err(|_| "Jumlah waktu tidak valid")?,
        ));
    }
    let result = Month {
        schema_version: 1,
        source_url: url.into(),
        source_city_key: city.key.clone(),
        city_label: city.label.clone(),
        offset_seconds: offset,
        year,
        month,
        fetched_at_utc: Utc::now(),
        schedule,
    };
    result.validate(city, year, month, expected_offset)?;
    Ok(result)
}

pub struct Source {
    client: reqwest::blocking::Client,
}
impl Source {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(15))
                .user_agent(
                    "WaktuSholat/1.0 (native macOS prayer reminder; bounded schedule refresh)",
                )
                .redirect(reqwest::redirect::Policy::custom(|a| {
                    if a.previous().len() >= 3 {
                        a.error("Too many redirects")
                    } else if a.url().scheme() == "https"
                        && a.url().host_str() == Some("www.jadwalsholat.org")
                    {
                        a.follow()
                    } else {
                        a.error("Unexpected redirect origin")
                    }
                }))
                .build()?,
        })
    }
    pub fn get(&self, url: &str) -> Result<String> {
        let response = self.client.get(url).send()?.error_for_status()?;
        let content = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");
        if !content.to_ascii_lowercase().starts_with("text/html") {
            return Err("Respons bukan HTML".into());
        }
        let mut bytes = Vec::new();
        response.take(1_000_001).read_to_end(&mut bytes)?;
        if bytes.len() > 1_000_000 {
            return Err("Respons terlalu besar".into());
        }
        Ok(String::from_utf8(bytes)?)
    }
    pub fn discover(&self) -> Result<Vec<City>> {
        catalog(&self.get(SOURCE)?)
    }
    pub fn fetch(&self, city: &City, year: i32, month: u32, offset: Option<i32>) -> Result<Month> {
        if city.key.is_empty() || !city.key.bytes().all(|b| b.is_ascii_digit()) {
            return Err("ID kota tidak valid".into());
        }
        let mut url = format!("{SOURCE}?id={}", city.key);
        let mut html = self.get(&url)?;
        // Follow only freshly returned ordinary navigation links; never invent opaque tokens.
        for step in 0..=2 {
            let (label, _, y, m) = context(&html)?;
            if label != city.label {
                return Err("Kota respons berbeda".into());
            }
            if (y, m) == (year, month) {
                return parse(&html, city, year, month, offset, &url);
            }
            if step == 2 {
                break;
            }
            let direction = if (year, month) > (y, m) {
                "sesudah"
            } else {
                "sebelum"
            };
            let doc = Html::parse_document(&html);
            let sel = selector(&format!("a[title={direction}]"));
            let href = doc
                .select(&sel)
                .next()
                .and_then(|a| a.value().attr("href"))
                .ok_or("Navigasi bulan tidak ditemukan")?;
            let next = reqwest::Url::parse(SOURCE)?.join(href)?;
            if next.scheme() != "https"
                || next.host_str() != Some("www.jadwalsholat.org")
                || next.path() != "/jadwal-sholat/monthly.php"
            {
                return Err("Navigasi sumber tidak aman".into());
            }
            url = next.to_string();
            html = self.get(&url)?;
        }
        Err("Bulan di luar jangkauan navigasi terbatas".into())
    }
}
