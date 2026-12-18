use waktusholat::{Result, scraper::Source};
#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod audio;
#[cfg(target_os = "macos")]
mod login;
#[cfg(target_os = "macos")]
mod notifications;
#[cfg(target_os = "macos")]
mod ui;
fn main() {
    if let Err(e) = run() {
        eprintln!("WaktuSholat: {e}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() == 5 && args[1] == "--fetch-only" {
        let source = Source::new()?;
        let city = source
            .discover()?
            .into_iter()
            .find(|c| c.key == args[2])
            .ok_or("Kota tidak ditemukan")?;
        let result = source.fetch(&city, args[3].parse()?, args[4].parse()?, None)?;
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    if args.len() == 1 {
        #[cfg(target_os = "macos")]
        return app::run();
    }
    Err("Penggunaan: waktusholat [--fetch-only CITY_ID YEAR MONTH]".into())
}
