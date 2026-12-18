# Source contract — verified 11 December 2026

Gate A passed: actual curl and Rust reqwest requests returned valid Jakarta Pusat
(308, GMT +7) and Denpasar (66, GMT +8), December 2026 and January 2027.
Rust live acceptance: `cargo test --locked --test scraper_test live_two_cities_and_next_month -- --ignored`.
Verification logs and downloaded data are kept locally.

## Access and permission

HTTPS endpoint: https://www.jadwalsholat.org/jadwal-sholat/monthly.php .
`robots.txt` returned 200, `User-agent: *`, empty `Disallow:`; no crawl exclusions.
Homepage and schedule links exposed no terms/privacy/reuse policy. Robots is not a
reuse license. Automated-use and redistribution permission remains unclear and must
be resolved before public distribution. No authentication, cookies, challenge bypass,
or location/credentials were used. Original HTML is local diagnostic evidence only,
ignored by Git; offline fixtures are synthetic. No schedules are bundled as fallback.

Initial sandbox curl failed DNS (exit 6). Approved ordinary network access succeeded.
Requests use an identifiable WaktuSholat user agent, 15-second timeout and at most
three same-origin HTTPS redirects. Observed responses were 200 without redirects or
Set-Cookie. HTTP Content-Type is UTF-8; legacy XML/meta says ISO-8859-1. Actual tested
payloads decode as valid UTF-8. Unsupported invalid UTF-8 is rejected, not guessed.

## Supported navigation and selectors

`form[name=pilih]` has no method/action. Its `select[name=kota]` onchange executes
`window.location="?id="+document.pilih.kota.value`. Option values are numeric city
keys; selected option, label, and heading must agree. Default observed city is 308.

Fetch selected city using `monthly.php?id=KEY`. Read its current month, then follow
fresh `a[title=sesudah]` / `a[title=sebelum]` hrefs (at most two hops). The returned
links contain `type=2`, `id`, `m`, `y`, plus a changing opaque parameter. Its name and
value are never hardcoded. No claim is made that a synthesized month URL works.
Navigation is restricted to the same HTTPS host and monthly.php path.

`h1` is `Jadwal Sholat untuk CITY, GMT +N`; `h2` is Indonesian month + year.
Offsets +7/+8/+9 are supported fixed offsets, with no unverified IANA inference.
The table is found through unique normalized header names in a row, then sibling
data rows, ending at `:: Parameter`. No global table index is used. Shubuh→Subuh,
Ashr→Ashar. Column reorder and whitespace are supported; unknown/duplicate headers,
missing/duplicate days, bad times/order, wrong identities and offsets are rejected.

Gregorian full-month length is checked, including leap February and year rollover.
Source times are unchanged.
The source already applies its own Ihtiyati; the app adds no offset.
