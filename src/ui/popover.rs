use super::{
    rect,
    theme::*,
    widgets::{self, ButtonKind, StyledButton},
};
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject, sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    NSDate, NSLocale, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimeZone,
};
use std::{cell::Cell, collections::BTreeMap};
use waktusholat::{
    cache,
    engine::{Engine, countdown, next_prayer},
    language::UiLanguage,
    schedule::{EVENTS, OBLIGATORY},
};

define_class!(
    #[unsafe(super(NSView,NSResponder,NSObject))]
    #[thread_kind=MainThreadOnly]
    #[ivars=Cell<f64>]
    pub struct SunArc;
    unsafe impl NSObjectProtocol for SunArc {}
    impl SunArc {
        #[unsafe(method(drawRect:))]
        fn draw(&self,_dirty:NSRect){
            let size=self.bounds().size;
            let point=|t:f64|{let u=1.0-t;NSPoint::new(size.width*(0.07*u*u+2.0*0.5*u*t+0.93*t*t),size.height*(0.13*u*u+2.0*1.43*u*t+0.13*t*t))};
            rgb(CARD).colorWithAlphaComponent(0.25).setStroke();
            let horizon=NSBezierPath::bezierPath();horizon.moveToPoint(point(0.0));horizon.lineToPoint(point(1.0));horizon.setLineWidth(1.0);horizon.stroke();
            let path=NSBezierPath::bezierPath();path.moveToPoint(point(0.0));
            path.curveToPoint_controlPoint1_controlPoint2(point(1.0),NSPoint::new(size.width*(0.07+0.43*2.0/3.0),size.height*(0.13+1.3*2.0/3.0)),NSPoint::new(size.width*(0.93-0.43*2.0/3.0),size.height*(0.13+1.3*2.0/3.0)));
            path.setLineWidth(2.5);path.setLineCapStyle(NSLineCapStyle::Round);unsafe{path.setLineDash_count_phase([2.0,7.0].as_ptr(),2,0.0);}rgb(CARD).colorWithAlphaComponent(0.35).setStroke();path.stroke();
            let progress=self.ivars().get().clamp(0.0,1.0);let partial=NSBezierPath::bezierPath();partial.moveToPoint(point(0.0));
            for i in 1..=80{partial.lineToPoint(point(progress*f64::from(i)/80.0));}partial.setLineWidth(3.0);partial.setLineCapStyle(NSLineCapStyle::Round);rgb(SUN).setStroke();partial.stroke();
            let sun=point(progress);rgb(SUN).colorWithAlphaComponent(0.25).setFill();NSBezierPath::bezierPathWithOvalInRect(rect(sun.x-15.0,sun.y-15.0,30.0,30.0)).fill();rgb(SUN).setFill();NSBezierPath::bezierPathWithOvalInRect(rect(sun.x-9.0,sun.y-9.0,18.0,18.0)).fill();
        }
    }
);
impl SunArc {
    fn new(mtm: MainThreadMarker, parent: &NSView) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(Cell::new(0.0));
        let view: Retained<Self> =
            unsafe { msg_send![super(allocated),initWithFrame:rect(12.0,33.0,292.0,84.0)] };
        parent.addSubview(&view);
        view
    }
    fn progress(&self, value: f64) {
        self.ivars().set(value);
        self.setNeedsDisplay(true);
    }
}
struct PrayerRow {
    view: Retained<NSView>,
    circle: Retained<StyledButton>,
    name: Retained<NSTextField>,
    time: Retained<NSTextField>,
    badge: Retained<NSTextField>,
}
pub struct Popover {
    pub native: Retained<NSPopover>,
    pub selected_date: Option<NaiveDate>,
    city: Retained<NSTextField>,
    date: Retained<NSTextField>,
    hero: Retained<NSView>,
    calendar: Retained<NSView>,
    picker: Retained<NSDatePicker>,
    calendar_button: Retained<StyledButton>,
    hero_label: Retained<NSTextField>,
    countdown: Retained<NSTextField>,
    previous: Retained<NSTextField>,
    next: Retained<NSTextField>,
    arc: Retained<SunArc>,
    rows: Vec<PrayerRow>,
    sync: Retained<NSTextField>,
    stop_adhan: Retained<StyledButton>,
    pin: Retained<StyledButton>,
    row_key: Option<(NaiveDate, u64, Option<usize>, u8)>,
    marks: BTreeMap<String, [bool; 5]>,
    marks_loaded: bool,
}
impl Popover {
    pub fn new(
        mtm: MainThreadMarker,
        target: &AnyObject,
        lang: UiLanguage,
        native: Retained<NSPopover>,
    ) -> Self {
        native.setBehavior(NSPopoverBehavior::Transient);
        native.setAnimates(false);
        native.setContentSize(NSSize::new(340.0, 572.0));
        let controller = NSViewController::new(mtm);
        let view = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, 340.0, 572.0));
        surface(&view, Some(BG), 16.0, None);
        view.setAppearance(
            NSAppearance::appearanceNamed(&NSString::from_str("NSAppearanceNameAqua")).as_deref(),
        );
        controller.setView(&view);
        native.setContentViewController(Some(&controller));
        let city = widgets::text(
            &view,
            "",
            rect(18.0, 537.0, 204.0, 22.0),
            17.0,
            INK,
            true,
            false,
        );
        city.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let date = widgets::text(
            &view,
            "",
            rect(18.0, 517.0, 220.0, 18.0),
            12.5,
            MUTED,
            false,
            false,
        );
        widgets::icon(
            &view,
            if lang == UiLanguage::Arabic {
                "chevron.right"
            } else {
                "chevron.left"
            },
            lang.text("Hari sebelumnya"),
            228.0,
            525.0,
            target,
            sel!(previousDay:),
        );
        let today = StyledButton::new(
            mtm,
            &view,
            lang.text("Hari ini"),
            rect(262.0, 525.0, 34.0, 34.0),
            ButtonKind::Today,
            Some((target, sel!(today:))),
        );
        widgets::symbol(&today, "circle.fill", 12.0);
        today.setImagePosition(NSCellImagePosition::ImageOnly);
        today.setContentTintColor(Some(&rgb(ACCENT)));
        widgets::icon(
            &view,
            if lang == UiLanguage::Arabic {
                "chevron.left"
            } else {
                "chevron.right"
            },
            lang.text("Hari berikutnya"),
            296.0,
            525.0,
            target,
            sel!(nextDay:),
        );
        let hero = NSView::initWithFrame(NSView::alloc(mtm), rect(12.0, 304.0, 316.0, 202.0));
        surface(&hero, Some(ACCENT_DEEP), 22.0, None);
        view.addSubview(&hero);
        let calendar = NSView::initWithFrame(NSView::alloc(mtm), hero.frame());
        surface(&calendar, Some(CARD), 22.0, Some((BORDER, 1.0)));
        calendar.setHidden(true);
        view.addSubview(&calendar);
        let picker = NSDatePicker::initWithFrame(NSDatePicker::alloc(mtm), calendar.bounds());
        picker.setDatePickerStyle(NSDatePickerStyle::ClockAndCalendar);
        picker.setDatePickerElements(NSDatePickerElementFlags::YearMonthDay);
        picker.setDatePickerMode(NSDatePickerMode::Single);
        picker.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(
            &NSString::from_str(lang.locale()),
        )));
        picker.setBordered(false);
        picker.setDrawsBackground(false);
        picker.setAccessibilityLabel(Some(&NSString::from_str(lang.text("Pilih tanggal jadwal"))));
        picker.sizeToFit();
        let size = picker.frame().size;
        picker.setFrameOrigin(NSPoint::new(
            (316.0 - size.width) / 2.0,
            (202.0 - size.height) / 2.0,
        ));
        unsafe {
            picker.setTarget(Some(target));
            picker.setAction(Some(sel!(calendarChanged:)));
        }
        calendar.addSubview(&picker);
        let hero_label = widgets::text(
            &hero,
            lang.text("JADWAL TIDAK TERSEDIA"),
            rect(18.0, 170.0, 280.0, 18.0),
            11.5,
            HERO_LABEL,
            true,
            false,
        );
        let countdown = widgets::text(
            &hero,
            "—",
            rect(16.0, 111.0, 285.0, 60.0),
            46.0,
            CARD,
            true,
            true,
        );
        let arc = SunArc::new(mtm, &hero);
        let previous = widgets::text(
            &hero,
            "—",
            rect(18.0, 10.0, 140.0, 20.0),
            13.0,
            HERO_SUBTEXT,
            false,
            true,
        );
        let next = widgets::text(
            &hero,
            "—",
            rect(158.0, 10.0, 140.0, 20.0),
            13.0,
            CARD,
            true,
            true,
        );
        next.setAlignment(NSTextAlignment::Right);
        let mut rows = Vec::new();
        for (i, event) in OBLIGATORY.into_iter().enumerate() {
            let row = NSView::initWithFrame(
                NSView::alloc(mtm),
                rect(10.0, 250.0 - i as f64 * 48.0, 320.0, 46.0),
            );
            view.addSubview(&row);
            let circle = StyledButton::new(
                mtm,
                &row,
                &format!("{} {}", lang.text("Tandai"), EVENTS[event]),
                rect(12.0, 12.0, 22.0, 22.0),
                ButtonKind::Circle,
                Some((target, sel!(markPrayer:))),
            );
            circle.setTag(i as isize);
            circle.setTitle(&NSString::new());
            let name = widgets::text(
                &row,
                EVENTS[event],
                rect(46.0, 12.0, 94.0, 22.0),
                15.0,
                INK,
                false,
                false,
            );
            let badge = widgets::text(
                &row,
                lang.text("Berikutnya"),
                rect(119.0, 13.0, 80.0, 20.0),
                11.0,
                CARD,
                true,
                false,
            );
            badge.setAlignment(NSTextAlignment::Center);
            surface(&badge, Some(ACCENT), 10.0, None);
            badge.setHidden(true);
            let time = widgets::text(
                &row,
                "—",
                rect(226.0, 12.0, 82.0, 22.0),
                15.0,
                ICON,
                false,
                true,
            );
            time.setAlignment(NSTextAlignment::Right);
            widgets::mirror(&row, lang);
            rows.push(PrayerRow {
                view: row,
                circle,
                name,
                time,
                badge,
            });
        }
        let border = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 51.0, 340.0, 1.0));
        surface(&border, Some(BORDER), 0.0, None);
        view.addSubview(&border);
        widgets::icon(
            &view,
            "arrow.clockwise",
            lang.text("Perbarui jadwal"),
            10.0,
            9.0,
            target,
            sel!(refresh:),
        );
        let sync = widgets::text(
            &view,
            lang.text("Belum sinkron"),
            rect(45.0, 16.0, 144.0, 18.0),
            11.5,
            MUTED,
            false,
            false,
        );
        sync.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let stop_adhan = StyledButton::new(
            mtm,
            &view,
            lang.text("Hentikan adzan"),
            rect(46.0, 9.0, 140.0, 34.0),
            ButtonKind::Primary,
            Some((target, sel!(stopAudio:))),
        );
        widgets::symbol(&stop_adhan, "stop.fill", 10.0);
        stop_adhan.setHidden(true);
        let pin = widgets::icon(
            &view,
            "pin",
            lang.text("Sematkan"),
            190.0,
            9.0,
            target,
            sel!(pin:),
        );
        let calendar_button = widgets::icon(
            &view,
            "calendar",
            lang.text("Lihat jadwal"),
            225.0,
            9.0,
            target,
            sel!(calendar:),
        );
        widgets::icon(
            &view,
            "gearshape",
            lang.text("Pengaturan"),
            260.0,
            9.0,
            target,
            sel!(preferences:),
        );
        let quit = widgets::icon(
            &view,
            "power",
            lang.text("Keluar dari WaktuSholat"),
            295.0,
            9.0,
            target,
            sel!(quit:),
        );
        quit.setToolTip(Some(&NSString::from_str(&format!(
            "{} (⌘Q)",
            lang.text("Keluar dari WaktuSholat")
        ))));
        widgets::mirror(&view, lang);
        if lang == UiLanguage::Arabic {
            hero_label.setAlignment(NSTextAlignment::Right);
            countdown.setAlignment(NSTextAlignment::Right);
        }
        Self {
            native,
            selected_date: None,
            city,
            date,
            hero,
            calendar,
            picker,
            calendar_button,
            hero_label,
            countdown,
            previous,
            next,
            arc,
            rows,
            sync,
            stop_adhan,
            pin,
            row_key: None,
            marks: BTreeMap::new(),
            marks_loaded: false,
        }
    }
    pub fn set_adhan_playing(&self, playing: bool) {
        self.sync.setHidden(playing);
        self.stop_adhan.setHidden(!playing);
    }
    pub fn pin(&self) {
        let pinned = self.native.behavior() != NSPopoverBehavior::ApplicationDefined;
        self.native.setBehavior(if pinned {
            NSPopoverBehavior::ApplicationDefined
        } else {
            NSPopoverBehavior::Transient
        });
        self.pin.pin(pinned);
    }
    pub fn calendar(&self, engine: &Engine, open: bool) {
        let lang = engine.settings.ui_language;
        self.hero.setHidden(open);
        self.calendar.setHidden(!open);
        self.calendar_button.pin(open);
        let action = NSString::from_str(if open {
            lang.text("Kembali ke hitung mundur")
        } else {
            lang.text("Lihat jadwal")
        });
        self.calendar_button.setToolTip(Some(&action));
        self.calendar_button.setAccessibilityLabel(Some(&action));
        if !open {
            return;
        }
        let offset = engine.offset();
        let date = self
            .selected_date
            .unwrap_or_else(|| Utc::now().with_timezone(&offset).date_naive());
        self.picker
            .setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(
                offset.local_minus_utc() as isize,
            )));
        let native_date = |date: NaiveDate, hour| {
            let instant = offset
                .from_local_datetime(&date.and_hms_opt(hour, 0, 0).unwrap())
                .unwrap();
            NSDate::dateWithTimeIntervalSince1970(instant.timestamp() as f64)
        };
        let days = engine
            .months
            .iter()
            .flat_map(|m| m.schedule.iter().map(|d| d.date));
        let min = days.clone().min().map(|d| native_date(d, 0));
        let max = days.max().map(|d| native_date(d, 23));
        self.picker.setMinDate(None);
        self.picker.setMaxDate(max.as_deref());
        self.picker.setMinDate(min.as_deref());
        self.picker.setDateValue(&native_date(date, 12));
    }
    pub fn toggle_calendar(&self, engine: &Engine) {
        self.calendar(engine, self.calendar.isHidden());
    }
    pub fn select_date(&mut self, engine: &Engine) {
        let offset = engine.offset();
        if let Some(date) =
            DateTime::from_timestamp(self.picker.dateValue().timeIntervalSince1970() as i64, 0)
        {
            let date = date.with_timezone(&offset).date_naive();
            self.selected_date =
                (date != Utc::now().with_timezone(&offset).date_naive()).then_some(date);
        }
    }
    pub fn browse(&mut self, engine: &Engine, days: i64) {
        let today = Utc::now().with_timezone(&engine.offset()).date_naive();
        let date = self.selected_date.unwrap_or(today) + Duration::days(days);
        self.selected_date = if days == 0 || date == today {
            None
        } else {
            Some(date)
        };
        if !self.calendar.isHidden() {
            self.calendar(engine, days != 0);
        }
        self.row_key = None;
    }
    fn mark_key(engine: &Engine, date: NaiveDate) -> String {
        format!("{}-{date}", engine.settings.city.key)
    }
    pub fn mark(&mut self, engine: &Engine, index: usize) {
        let today = Utc::now().with_timezone(&engine.offset()).date_naive();
        let lang = engine.settings.ui_language;
        if index >= 5 || self.selected_date.is_some_and(|d| d != today) {
            return;
        }
        let marks = self.marks.entry(Self::mark_key(engine, today)).or_default();
        marks[index] = !marks[index];
        if cache::atomic_json(&engine.root.join("state/ui-prayer-marks.json"), &self.marks).is_err()
        {
            marks_rollback(&mut self.marks, Self::mark_key(engine, today), index);
            self.sync.setToolTip(Some(&NSString::from_str(
                lang.text("Tanda sholat gagal disimpan"),
            )));
        }
        self.row_key = None;
    }
    pub fn update(&mut self, engine: &Engine) {
        if !self.marks_loaded {
            self.marks = cache::read_json(&engine.root.join("state/ui-prayer-marks.json"))
                .unwrap_or_default();
            self.marks_loaded = true;
        }
        let lang = engine.settings.ui_language;
        let names = engine.settings.prayer_language.names();
        let now = Utc::now();
        let local = now.with_timezone(&engine.offset());
        let date = self.selected_date.unwrap_or(local.date_naive());
        self.city
            .setStringValue(&NSString::from_str(&engine.settings.city.label));
        self.city
            .setToolTip(Some(&NSString::from_str(&engine.settings.city.label)));
        self.date
            .setStringValue(&NSString::from_str(&date_label(date, lang)));
        let next = next_prayer(&engine.months, now);
        let previous = engine
            .months
            .iter()
            .flat_map(|m| {
                m.schedule.iter().flat_map(move |d| {
                    OBLIGATORY.into_iter().map(move |event| {
                        (
                            event,
                            m.offset()
                                .from_local_datetime(&d.date.and_time(d.times()[event]))
                                .single()
                                .unwrap()
                                .with_timezone(&Utc),
                        )
                    })
                })
            })
            .filter(|(_, at)| *at <= now)
            .max_by_key(|(_, at)| *at);
        if let Some(ref p) = next {
            self.hero_label
                .setAttributedStringValue(&widgets::attributed(
                    &format!(
                        "{} · {}",
                        lang.text("SEBENTAR LAGI"),
                        names[p.event].to_uppercase()
                    ),
                    11.5,
                    HERO_LABEL,
                    true,
                    false,
                    if lang == UiLanguage::Arabic
                        || engine.settings.prayer_language
                            == waktusholat::settings::PrayerLanguage::Arabic
                    {
                        0.0
                    } else {
                        1.2
                    },
                ));
            self.countdown
                .setAttributedStringValue(&widgets::attributed(
                    &countdown((p.at - now).num_seconds(), true),
                    46.0,
                    CARD,
                    true,
                    true,
                    -0.92,
                ));
            self.next.setStringValue(&NSString::from_str(&format!(
                "{} {}",
                names[p.event],
                p.at.with_timezone(&engine.offset()).format("%H:%M")
            )));
            self.arc.progress(
                previous
                    .map(|(_, at)| arc_progress(at, p.at, now))
                    .unwrap_or(0.0),
            );
        } else {
            self.hero_label
                .setStringValue(&NSString::from_str(lang.text("JADWAL TIDAK TERSEDIA")));
            self.countdown.setStringValue(&NSString::from_str("—"));
            self.next.setStringValue(&NSString::from_str("—"));
            self.arc.progress(0.0);
        }
        self.previous.setStringValue(&NSString::from_str(
            &previous
                .map(|(event, at)| {
                    format!(
                        "{} {}",
                        names[event],
                        at.with_timezone(&engine.offset()).format("%H:%M")
                    )
                })
                .unwrap_or_else(|| "—".into()),
        ));
        let marks = *self
            .marks
            .get(&Self::mark_key(engine, date))
            .unwrap_or(&[false; 5]);
        let next_event = next
            .filter(|p| p.at.with_timezone(&engine.offset()).date_naive() == date)
            .map(|p| p.event);
        let day = engine
            .months
            .iter()
            .flat_map(|m| &m.schedule)
            .find(|d| d.date == date);
        let elapsed_bits = day
            .map(|d| {
                OBLIGATORY.iter().enumerate().fold(0, |mask, (i, event)| {
                    mask | u8::from(
                        date < local.date_naive()
                            || (date == local.date_naive() && d.times()[*event] <= local.time()),
                    ) << i
                })
            })
            .unwrap_or(0);
        let key = (date, engine.revision, next_event, elapsed_bits);
        if self.row_key != Some(key) {
            for (i, row) in self.rows.iter().enumerate() {
                let event = OBLIGATORY[i];
                let is_next = next_event == Some(event);
                let done = elapsed_bits & (1 << i) != 0 && marks[i];
                surface(
                    &row.view,
                    if is_next { Some(NEXT_ROW) } else { None },
                    14.0,
                    None,
                );
                surface(
                    &row.circle,
                    if done { Some(ACCENT) } else { None },
                    11.0,
                    if done {
                        None
                    } else {
                        Some((if is_next { ACCENT } else { RING_TODO }, 2.0))
                    },
                );
                row.circle.setImage(None);
                if done {
                    widgets::symbol(&row.circle, "checkmark", 12.0);
                    row.circle.setImagePosition(NSCellImagePosition::ImageOnly);
                }
                row.circle.setContentTintColor(Some(&rgb(CARD)));
                row.circle
                    .setEnabled(date == local.date_naive() && day.is_some());
                row.circle
                    .setAccessibilityLabel(Some(&NSString::from_str(&format!(
                        "{} — {}",
                        names[event],
                        if done {
                            lang.text("Ditandai")
                        } else {
                            lang.text("Belum ditandai")
                        }
                    ))));
                row.name.setStringValue(&NSString::from_str(names[event]));
                row.circle.setToolTip(Some(&NSString::from_str(&format!(
                    "{} {}",
                    lang.text("Tandai"),
                    names[event]
                ))));
                row.name.setFont(Some(&font(15.0, is_next, false)));
                row.name
                    .setTextColor(Some(&rgb(if done { MUTED } else { INK })));
                row.time.setFont(Some(&font(15.0, is_next, true)));
                row.time
                    .setTextColor(Some(&rgb(if is_next { ACCENT_DEEP } else { ICON })));
                row.time.setStringValue(&NSString::from_str(
                    &day.map(|d| d.times()[event].format("%H:%M").to_string())
                        .unwrap_or_else(|| "—".into()),
                ));
                row.badge.setHidden(!is_next);
            }
            self.row_key = Some(key);
        }
        let fetched = engine.months.iter().map(|m| m.fetched_at_utc).max();
        let sync = fetched
            .map(|t| {
                format!(
                    "{} · {}",
                    t.with_timezone(&engine.offset()).format("%H:%M"),
                    if engine.loading {
                        lang.text("memperbarui")
                    } else if engine.status.starts_with("Offline") {
                        lang.text("offline")
                    } else {
                        lang.text("cache lokal")
                    }
                )
            })
            .unwrap_or_else(|| {
                if engine.loading {
                    lang.text("Memperbarui…").into()
                } else {
                    lang.text("Belum sinkron").into()
                }
            });
        self.sync.setStringValue(&NSString::from_str(&sync));
        self.sync.setToolTip(Some(&NSString::from_str(&format!(
            "{}\n{}",
            engine.last_sync(),
            lang.text(&engine.status)
        ))));
    }
}
fn marks_rollback(marks: &mut BTreeMap<String, [bool; 5]>, key: String, index: usize) {
    if let Some(day) = marks.get_mut(&key) {
        day[index] = !day[index];
    }
}
fn arc_progress(previous: DateTime<Utc>, next: DateTime<Utc>, now: DateTime<Utc>) -> f64 {
    let span = (next - previous).num_milliseconds();
    if span <= 0 {
        0.0
    } else {
        ((now - previous).num_milliseconds() as f64 / span as f64).clamp(0.0, 1.0)
    }
}
fn date_label(date: NaiveDate, lang: UiLanguage) -> String {
    let days = [
        "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu", "Minggu",
    ];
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
    let day = date.weekday().num_days_from_monday() as usize;
    let month = date.month0() as usize;
    match lang {
        UiLanguage::Indonesian => format!(
            "{}, {} {} {}",
            days[day],
            date.day(),
            months[month],
            date.year()
        ),
        UiLanguage::English => date.format("%A, %B %-d, %Y").to_string(),
        UiLanguage::Arabic => {
            let days = [
                "الاثنين",
                "الثلاثاء",
                "الأربعاء",
                "الخميس",
                "الجمعة",
                "السبت",
                "الأحد",
            ];
            let months = [
                "يناير",
                "فبراير",
                "مارس",
                "أبريل",
                "مايو",
                "يونيو",
                "يوليو",
                "أغسطس",
                "سبتمبر",
                "أكتوبر",
                "نوفمبر",
                "ديسمبر",
            ];
            format!(
                "{}، {} {} {}",
                days[day],
                date.day(),
                months[month],
                date.year()
            )
        }
    }
}
