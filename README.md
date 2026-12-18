# WaktuSholat

**Built by [OpenAI Codex](https://openai.com/codex/) with direction from [@yudopr](https://github.com/yudopr).**

[Visit the WaktuSholat website](https://yudopr.github.io/WaktuSholat/)

WaktuSholat shows prayer times for Indonesian cities in the macOS menu bar.
It uses Rust and native AppKit and runs on Apple silicon and Intel Macs.

- See the countdown, browse dates and review saved schedules offline.
- Set early reminders and play your own local adhan while the app is running and your Mac is awake.
- Choose English, Indonesian or Arabic separately for the interface and prayer names.

## Download for Mac

[Download WaktuSholat 1.0.0 (ZIP)](https://raw.githubusercontent.com/yudopr/WaktuSholat/main/dist/WaktuSholat-1.0.0-universal.zip)
· [SHA-256 checksum](dist/WaktuSholat-1.0.0-universal.zip.sha256)

Requires macOS 13 or later on Apple silicon or Intel. This build is ad-hoc signed
and has not been notarized by Apple. macOS may block it from opening.

Unzip the download and move `WaktuSholat.app` to Applications. Open it from there
and look for the crescent in the menu bar. No audio or downloaded schedules are
included.

## Build and inspect

Requires macOS 13+, Xcode Command Line Tools and stable Rust with both macOS
targets. On a new checkout with rustup, install both targets before building.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
scripts/build.sh
xcrun lipo -archs dist/WaktuSholat.app/Contents/MacOS/waktusholat
```

The script combines both architectures and ad-hoc signs `dist/WaktuSholat.app`.
It uses release optimizations by default. Run `BUILD_MODE=debug scripts/build.sh`
for a debug build. If present, the project-local rustup installation under
`target/universal-tools` takes precedence during packaging.
Open it with Finder. On first launch, preferences show the default Jakarta Pusat.
Use the gear icon to reopen settings. Select a verified city and click Terapkan.
The editable city box supports autocomplete. The configured menu bar display
mode and reminder preferences are saved locally.

The `--fetch-only` CLI prints validated JSON without starting AppKit:

```sh
cargo run --locked -- --fetch-only 308 2026 12
cargo run --locked -- --fetch-only 66 2027 1
```

These are dated verification examples. Supported fetch navigation is limited to
two months from the source's current month. No schedule is embedded as fallback.
Offline tests use synthetic data; the opt-in live test makes actual source requests:

```sh
cargo test --locked --test scraper_test live_two_cities_and_next_month -- --ignored
```

## Data and offline behavior

Source: [JadwalSholat.org](https://www.jadwalsholat.org/jadwal-sholat/monthly.php).
The parser checks source city, full calendar month, timezone and all eight daily
times. It applies no extra time correction. See [source contract](docs/SOURCE-CONTRACT.md).
Permission for automated access and reuse of the provider's schedule data remains unresolved.

Settings, JSON caches and bounded diagnostic logs live under
`~/Library/Application Support/WaktuSholat/`. Valid cache coverage can be used offline
even if old; freshness is separate from calendar coverage. Missing coverage suppresses
the next-prayer result. Failed fetches preserve valid cached data. City changes
discard obsolete worker results. Fetch/parsing occurs on a worker, not AppKit's thread.

If refresh fails, inspect `logs/app.log`. Manual refresh has a 60-second cooldown;
automatic retries back off. Do not disable Gatekeeper or change macOS security
settings to launch this development build. Ad-hoc signing is not notarization.

## Remove the development build

If enabled, disable Open at Login and apply the change. Quit WaktuSholat,
then remove the app bundle. Optionally remove the local support folder to
erase its settings and cache.
