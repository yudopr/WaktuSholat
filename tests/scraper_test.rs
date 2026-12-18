use waktusholat::{
    schedule::{City, days_in_month},
    scraper::{SOURCE, catalog, context, parse},
};

fn city() -> City {
    City {
        key: "308".into(),
        label: "Jakarta Pusat".into(),
    }
}
fn fixture(year: i32, month: u32, reorder: bool) -> String {
    let months = [
        "Januari",
        "Februari",
        "Maret",
        "April",
        "Mei",
        "Juni",
        "Juli",
        "Agustus",
        "September",
        "Oktober",
        "November",
        "Desember",
    ];
    let mut s = format!(
        "<h1>Jadwal Sholat untuk Jakarta Pusat, GMT +7</h1><h2>{} {year}</h2><select name=kota><option value=308 selected>Jakarta Pusat</option><option value=66>Denpasar</option></select><table><tr><td>Unrelated</td></tr></table><table><tr>",
        months[(month - 1) as usize]
    );
    let mut headers = vec![
        "Tanggal", "Imsyak", "Shubuh", "Terbit", "Dhuha", "Dzuhur", "Ashr", "Maghrib", "Isya",
    ];
    let mut times = vec![
        "03:58", "04:08", "05:29", "05:53", "11:47", "15:14", "18:02", "19:18",
    ];
    if reorder {
        headers.swap(1, 2);
        times.swap(0, 1);
    }
    for h in headers {
        s.push_str(&format!("<th>\n {h} </th>"));
    }
    s.push_str("</tr>");
    for d in 1..=days_in_month(year, month).unwrap() {
        s.push_str(&format!("<tr><td>{d:02}</td>"));
        for t in &times {
            s.push_str(&format!("<td>{t}</td>"));
        }
        s.push_str("</tr>");
    }
    s.push_str("<tr><td colspan=9>:: Parameter</td></tr></table>");
    s
}
#[test]
fn complete_months_and_reordered_columns() {
    for (y, m, n) in [
        (2025, 2, 28),
        (2024, 2, 29),
        (2026, 4, 30),
        (2026, 12, 31),
        (2027, 1, 31),
    ] {
        for reordered in [false, true] {
            let result = parse(
                &fixture(y, m, reordered),
                &city(),
                y,
                m,
                Some(25200),
                SOURCE,
            )
            .unwrap();
            assert_eq!(result.schedule.len(), n);
            assert_eq!(result.schedule[0].subuh.to_string(), "04:08:00");
        }
    }
}
#[test]
fn rejects_bad_context_and_rows() {
    let original = fixture(2026, 12, false);
    for malformed in [
        original.replace("GMT +7", "GMT +8"),
        original.replace("GMT +7", "GMT +7.5"),
        original.replace("Jakarta Pusat", "Denpasar"),
        original.replace("Desember 2026", "Januari 2027"),
        original.replace("value=308 selected", "value=66 selected"),
        original.replace("<td>31</td>", "<td>30</td>"),
        original.replace("03:58", "3:58"),
        original.replace("03:58", "25:58"),
        original.replace("03:58", "05:58"),
        original.replace("Shubuh", "Unknown"),
        original.replace("<td>19:18</td>", ""),
        "<html>challenge</html>".into(),
    ] {
        assert!(parse(&malformed, &city(), 2026, 12, Some(25200), SOURCE).is_err());
    }
    let truncated = original.split("<tr><td>31").next().unwrap();
    assert!(parse(truncated, &city(), 2026, 12, None, SOURCE).is_err());
}
#[test]
fn catalog_and_timezone() {
    let html = fixture(2026, 12, false);
    assert_eq!(catalog(&html).unwrap().len(), 2);
    let bali = html
        .replace("Jakarta Pusat", "Denpasar")
        .replace("GMT +7", "GMT +8")
        .replace("value=308 selected", "value=66 selected");
    assert_eq!(context(&bali).unwrap().1, 28800);
    assert!(
        parse(
            &bali,
            &City {
                key: "66".into(),
                label: "Denpasar".into()
            },
            2026,
            12,
            Some(28800),
            SOURCE
        )
        .is_ok()
    );
}
#[test]
fn malformed_html_recovery_and_json_validation() {
    let s = fixture(2026, 12, false).replace("</td>", "");
    let m = parse(&s, &city(), 2026, 12, None, SOURCE).unwrap();
    let json = serde_json::to_string(&m).unwrap();
    assert!(json.contains("\"subuh\":\"04:08\""));
    let decoded: waktusholat::schedule::Month = serde_json::from_str(&json).unwrap();
    decoded.validate(&city(), 2026, 12, None).unwrap();
    assert!(
        serde_json::from_str::<waktusholat::schedule::Month>(&json.replace("04:08", "04:08:00"))
            .is_err()
    );
}
#[test]
#[ignore = "opt-in live network verification"]
fn live_two_cities_and_next_month() {
    use chrono::Datelike;
    let source = waktusholat::scraper::Source::new().unwrap();
    let cities = source.discover().unwrap();
    let now = chrono::Utc::now().with_timezone(&chrono::FixedOffset::east_opt(25200).unwrap());
    for (key, offset) in [("308", 25200), ("66", 28800)] {
        let city = cities.iter().find(|c| c.key == key).unwrap();
        source
            .fetch(city, now.year(), now.month(), Some(offset))
            .unwrap();
        let (y, m) = waktusholat::schedule::month_after(now.year(), now.month()).unwrap();
        source.fetch(city, y, m, Some(offset)).unwrap();
    }
}
