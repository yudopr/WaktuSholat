use crate::{
    Result,
    schedule::{City, Month},
};
use chrono::{Datelike, Utc};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
pub fn support_dir() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("HOME").ok_or("HOME tidak tersedia")?)
            .join("Library/Application Support/WaktuSholat"),
    )
}
pub fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path.parent().ok_or("Direktori tidak tersedia")?;
    fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        ".waktusholat-{}-{}.tmp",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| -> Result<()> {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(value)?)?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&fs::read(path)?)?)
}
pub fn month_path(root: &Path, city: &City, year: i32, month: u32) -> Result<PathBuf> {
    if city.key.is_empty() || !city.key.bytes().all(|b| b.is_ascii_digit()) {
        return Err("ID kota tidak aman".into());
    }
    Ok(root
        .join("cache")
        .join(format!("{}-{year:04}-{month:02}.json", city.key)))
}
pub fn read_month(root: &Path, city: &City, year: i32, month: u32) -> Result<Month> {
    let m: Month = read_json(&month_path(root, city, year, month)?)?;
    m.validate(city, year, month, None)?;
    Ok(m)
}
pub fn save_month(root: &Path, city: &City, m: &Month) -> Result<()> {
    m.validate(city, m.year, m.month, None)?;
    atomic_json(&month_path(root, city, m.year, m.month)?, m)?;
    // Prune only this city's older months after an atomic successful replacement.
    let now = Utc::now().with_timezone(&m.offset());
    let current = now.year() * 12 + now.month() as i32;
    let prefix = format!("{}-", city.key);
    for entry in fs::read_dir(root.join("cache"))?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&prefix) && name.ends_with(".json") {
            if let Ok(old) = read_json::<Month>(&entry.path()) {
                let index = old.year * 12 + old.month as i32;
                if index < current - 1 && old.source_city_key == city.key {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
    }
    Ok(())
}
pub fn log(root: &Path, message: &str) {
    let dir = root.join("logs");
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("app.log");
    if fs::metadata(&path).is_ok_and(|m| m.len() > 128 * 1024) {
        let _ = fs::rename(&path, dir.join("app.previous.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {}", Utc::now().to_rfc3339(), message);
    }
}
