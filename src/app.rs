use crate::ui::{self, Ui};
use chrono::{Timelike, Utc};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, ProtocolObject},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol, NSString, NSTimer, NSURL,
};
use std::cell::RefCell;
use waktusholat::{
    Result, cache,
    engine::{Engine, next_prayer},
    language::UiLanguage,
    settings::{DisplayMode, SoundMode},
};

pub struct State {
    engine: Engine,
    notices: crate::notifications::Notifications,
    player: crate::audio::Player,
    ui: Option<Ui>,
    timer: Option<Retained<NSTimer>>,
    outside_clicks: Vec<Retained<AnyObject>>,
}
define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<State>]
    pub struct App;
    unsafe impl NSObjectProtocol for App {}
    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish(&self,_notification:&NSNotification){
            if self.ivars().borrow().ui.as_ref().unwrap().preferences.is_none(){
                unsafe {NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.25,self,sel!(showSchedule:),None,false);}
            }
        }
        #[unsafe(method(applicationDidResignActive:))]
        fn resigned(&self,_note:&NSNotification){self.close_unpinned();}
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn reopen(&self,_app:&NSApplication,_visible:bool)->bool { self.show_schedule(sel!(showSchedule:),None); false }
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn keep_running(&self,_app:&NSApplication)->bool { false }
    }
    impl App {
        #[unsafe(method(adhanTick:))]
        fn adhan_tick(&self,_timer:&NSTimer){
            let Ok(mut s)=self.ivars().try_borrow_mut() else{return};
            let State{ui,engine,..}=&mut *s;
            ui.as_mut().unwrap().tick_adhan(engine);
        }
        #[unsafe(method(tick:))] fn tick(&self,_sender:Option<&AnyObject>){self.update();}
        #[unsafe(method(reconcile:))] fn reconcile(&self,note:&NSNotification){
            let Ok(mut s)=self.ivars().try_borrow_mut() else {return};
            s.notices.check();
            if let Some(p)=s.ui.as_ref().and_then(|ui|ui.preferences.as_ref()){
                if p.login_initial.get()==(p.login.state()==1){ p.sync_login(crate::login::enabled()); }
            }
            drop(s);
            self.update_state(note.name().to_string()!="NSApplicationDidBecomeActiveNotification");
        }
        #[unsafe(method(showSchedule:))]
        fn show_schedule(&self,_sender:Option<&AnyObject>){
            let shown=self.ivars().borrow().ui.as_ref().unwrap().popover.isShown();
            if !shown {self.toggle(sel!(toggle:),None);}
        }
        #[unsafe(method(toggle:))] fn toggle(&self,_sender:Option<&AnyObject>){
            let (popover,button)={let s=self.ivars().borrow();let ui=s.ui.as_ref().unwrap();(ui.popover.clone(),ui.status.button(self.mtm()).unwrap())};
            if popover.isShown(){unsafe{popover.performClose(None);}}else{
                NSApplication::sharedApplication(self.mtm()).activate();
                popover.showRelativeToRect_ofView_preferredEdge(button.bounds(),&button,objc2_foundation::NSRectEdge::MinY);
                if let Some(window)=popover.contentViewController().and_then(|v|v.view().window()){window.setTitle(&NSString::from_str("WaktuSholat"));window.makeKeyAndOrderFront(None);
                    self.watch_outside_clicks(&popover,window.windowNumber(),button.window().map(|w|w.windowNumber()));}
            }
            self.update();
        }
        #[unsafe(method(popoverClosed:))]
        fn popover_closed(&self,_note:&NSNotification){
            for token in self.ivars().borrow_mut().outside_clicks.drain(..){
                unsafe {NSEvent::removeMonitor(&token);}
            }
        }
        #[unsafe(method(languageChanged:))]
        fn language_changed(&self,_sender:&AnyObject){
            if let Some(p)=self.ivars().borrow().ui.as_ref().unwrap().preferences.as_ref(){p.preview_names();}
        }
        #[unsafe(method(earlyChoice:))] fn early_choice(&self,sender:&NSButton){if let Some(p)=&self.ivars().borrow().ui.as_ref().unwrap().preferences{p.choose_early(sender);}}
        #[unsafe(method(pin:))] fn pin(&self,_sender:Option<&AnyObject>){self.ivars().borrow().ui.as_ref().unwrap().panel.pin();}
        #[unsafe(method(calendar:))]
        fn calendar(&self,_sender:&AnyObject){
            let s=self.ivars().borrow();
            s.ui.as_ref().unwrap().panel.toggle_calendar(&s.engine);
        }
        #[unsafe(method(openCalendar:))]
        fn open_calendar(&self,_sender:&AnyObject){
            self.show_schedule(sel!(showSchedule:),None);
            let s=self.ivars().borrow();
            s.ui.as_ref().unwrap().panel.calendar(&s.engine,true);
        }
        #[unsafe(method(calendarChanged:))]
        fn calendar_changed(&self,_sender:&NSDatePicker){
            {let mut s=self.ivars().borrow_mut();let State{engine,ui,..}=&mut *s;
            ui.as_mut().unwrap().panel.select_date(engine);}
            self.update();
        }
        #[unsafe(method(previousDay:))] fn previous_day(&self,_sender:Option<&AnyObject>){self.browse(-1);}
        #[unsafe(method(nextDay:))] fn next_day(&self,_sender:Option<&AnyObject>){self.browse(1);}
        #[unsafe(method(today:))] fn today(&self,_sender:Option<&AnyObject>){self.browse(0);}
        #[unsafe(method(markPrayer:))] fn mark_prayer(&self,sender:&NSButton){
            {let mut s=self.ivars().borrow_mut();let State{engine,ui,..}=&mut *s;ui.as_mut().unwrap().panel.mark(engine,sender.tag() as usize);}self.update();
        }
        #[unsafe(method(refresh:))] fn refresh(&self,_sender:Option<&AnyObject>){self.ivars().borrow_mut().engine.refresh(true);self.update();}
        #[unsafe(method(preferences:))] fn preferences(&self,_sender:Option<&AnyObject>){
            self.close_unpinned();
            let window={let mut s=self.ivars().borrow_mut();
                if let Some(old)=s.ui.as_ref().unwrap().preferences.as_ref(){old.window.orderOut(None);}
                let p=ui::preferences::Preferences::new(self.mtm(),self,&s.engine);s.notices.check();let window=p.window.clone();s.ui.as_mut().unwrap().preferences=Some(p);window};
            NSApplication::sharedApplication(self.mtm()).activate();window.makeKeyAndOrderFront(None);self.update();
        }
        #[unsafe(method(apply:))] fn apply(&self,_sender:Option<&AnyObject>){
            self.apply_settings();
        }
        #[unsafe(method(pickAudio:))] fn pick_audio(&self,_sender:Option<&AnyObject>){
            self.choose_audio();
        }
        #[unsafe(method(previewAudio:))] fn preview_audio(&self,_sender:Option<&AnyObject>){
            let mut s=self.ivars().borrow_mut();
            let State{player,ui,engine,..}=&mut *s;
            ui.as_mut().unwrap().end_adhan(engine);
            if let Some(p)=ui.as_ref().and_then(|ui|ui.preferences.as_ref()){
                let result=player.play(p.sound_mode(),p.audio_path.borrow().as_deref());
                p.feedback.setStringValue(&NSString::from_str(engine.settings.ui_language.text(result.unwrap_or_else(|e|e))));
            }
        }
        #[unsafe(method(stopAudio:))] fn stop_audio(&self,_sender:Option<&AnyObject>){
            {let mut s=self.ivars().borrow_mut();
            let State{player,ui,engine,..}=&mut *s;
            player.stop();
            ui.as_mut().unwrap().end_adhan(engine);}
            self.feedback("Pemutaran dihentikan.");
        }
        #[unsafe(method(authorize:))] fn authorize(&self,_sender:Option<&AnyObject>){
            self.ivars().borrow_mut().notices.authorize();
            self.update();
        }
        #[unsafe(method(testNotification:))] fn test_notification(&self,_sender:Option<&AnyObject>){
            {let mut s=self.ivars().borrow_mut();
            let mode=s.ui.as_ref().unwrap().preferences.as_ref().unwrap().sound_mode();
            let lang=s.engine.settings.ui_language;s.notices.test(mode,lang);}
            self.update();
        }
        #[unsafe(method(source:))] fn source(&self,_sender:Option<&AnyObject>){let url=NSURL::URLWithString(&NSString::from_str(waktusholat::scraper::SOURCE)).unwrap();NSWorkspace::sharedWorkspace().openURL(&url);}
        #[unsafe(method(quit:))] fn quit(&self,_sender:Option<&AnyObject>){{
                let mut s=self.ivars().borrow_mut();
                if let Some(t)=s.timer.take(){t.invalidate();}
                s.player.stop();
                s.notices.cancel();
                s.engine.save();
            }
            NSApplication::sharedApplication(self.mtm()).terminate(None);}
    }
);
impl App {
    fn apply_settings(&self) {
        let mut s = self.ivars().borrow_mut();
        let State {
            engine,
            ui,
            notices,
            player,
            ..
        } = &mut *s;
        let p = ui.as_ref().unwrap().preferences.as_ref().unwrap();
        let lang = engine.settings.ui_language;
        let name = p.city.stringValue().to_string();
        let Some(city) = engine.cities.iter().find(|c| c.label == name).cloned() else {
            p.feedback.setStringValue(&NSString::from_str(
                lang.text("Pilih kota dari katalog sumber yang tersedia."),
            ));
            return;
        };
        let mut settings = engine.settings.clone();
        settings.display_mode = match p.mode.selectedSegment() {
            0 => DisplayMode::Icon,
            1 => DisplayMode::Time,
            3 => DisplayMode::TimeCountdown,
            _ => DisplayMode::Countdown,
        };
        settings.ui_language = p.ui_language();
        settings.prayer_language = p.prayer_language();
        settings.early_minutes = p.early_minutes();
        settings.on_time = p.on_time.state() == 1;
        for (i, b) in p.events.iter().enumerate() {
            settings.enabled_events[i] = b.state() == 1;
        }
        settings.sound_mode = p.sound_mode();
        settings.audio_path = p.audio_path.borrow().clone();
        if settings.sound_mode == SoundMode::Adhan {
            if let Err(error) = crate::audio::load(settings.audio_path.as_deref()) {
                p.feedback
                    .setStringValue(&NSString::from_str(lang.text(error)));
                return;
            }
        }
        let login = crate::login::apply(p.login_initial.get(), p.login.state() == 1);
        settings.launch_at_login = login
            .as_ref()
            .copied()
            .unwrap_or_else(|_| crate::login::enabled());
        p.sync_login(settings.launch_at_login);
        let changed = city != settings.city;
        engine.settings = settings;
        if changed {
            engine.change_city(city);
        } else {
            engine.save();
        }
        player.stop();
        notices.check();
        let message = login.err().unwrap_or_else(|| {
            if engine.status == "Pengaturan gagal disimpan" {
                engine.status.clone()
            } else {
                "Pengaturan disimpan.".into()
            }
        });
        let selected = engine.settings.ui_language;
        drop(s);
        if selected != lang {
            let popover = self.ivars().borrow().ui.as_ref().unwrap().popover.clone();
            let reopen = popover.isShown();
            if reopen {
                popover.close();
            }
            self.ivars()
                .borrow_mut()
                .ui
                .as_mut()
                .unwrap()
                .set_language(self.mtm(), self, selected);
            install_menu(self, selected);
            self.preferences(sel!(preferences:), None);
            if reopen {
                self.show_schedule(sel!(showSchedule:), None);
            }
        }
        self.feedback(&message);
        self.update();
    }
    fn choose_audio(&self) {
        let lang = self.ivars().borrow().engine.settings.ui_language;
        let panel = NSOpenPanel::openPanel(self.mtm());
        panel.setTitle(Some(&NSString::from_str(lang.text("Pilih audio adzan"))));
        panel.setPrompt(Some(&NSString::from_str(lang.text("Pilih"))));
        panel.setCanChooseFiles(true);
        #[allow(deprecated)]
        panel.setAllowedFileTypes(Some(&objc2_foundation::NSArray::from_retained_slice(&[
            NSString::from_str("public.audio"),
        ])));
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        if panel.runModal() != NSModalResponseOK {
            return;
        }
        let Some(path) = panel
            .URL()
            .and_then(|u| u.path())
            .map(|p| std::path::PathBuf::from(p.to_string()))
        else {
            return;
        };
        if let Err(error) = crate::audio::load(Some(&path)) {
            self.feedback(error);
            return;
        }
        if let Some(p) = self
            .ivars()
            .borrow()
            .ui
            .as_ref()
            .unwrap()
            .preferences
            .as_ref()
        {
            p.select_audio(path);
        }
    }
    fn close_unpinned(&self) {
        let Some(popover) = self
            .ivars()
            .try_borrow()
            .ok()
            .and_then(|s| s.ui.as_ref().map(|ui| ui.popover.clone()))
        else {
            return;
        };
        if popover.isShown() && popover.behavior() == NSPopoverBehavior::Transient {
            popover.close();
        }
    }
    fn watch_outside_clicks(
        &self,
        popover: &Retained<NSPopover>,
        window: isize,
        status: Option<isize>,
    ) {
        let mask =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        let panel = popover.clone();
        let global = block2::RcBlock::new(move |_: std::ptr::NonNull<NSEvent>| {
            if panel.isShown() && panel.behavior() == NSPopoverBehavior::Transient {
                panel.close();
            }
        });
        let panel = popover.clone();
        let local = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
            let target = unsafe { event.as_ref() }.windowNumber();
            // Leave the status button's toggle action to AppKit.
            if target != window
                && Some(target) != status
                && panel.isShown()
                && panel.behavior() == NSPopoverBehavior::Transient
            {
                panel.close();
            }
            event.as_ptr()
        });
        let mut s = self.ivars().borrow_mut();
        s.outside_clicks
            .extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
                mask, &global,
            ));
        s.outside_clicks
            .extend(unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) });
    }
    fn browse(&self, days: i64) {
        {
            let mut s = self.ivars().borrow_mut();
            let State { engine, ui, .. } = &mut *s;
            ui.as_mut().unwrap().panel.browse(engine, days);
        }
        self.update();
    }
    fn feedback(&self, message: &str) {
        let s = self.ivars().borrow();
        if let Some(p) = &s.ui.as_ref().unwrap().preferences {
            p.feedback.setStringValue(&NSString::from_str(
                &s.engine.settings.ui_language.message(message),
            ));
        }
    }
    fn update(&self) {
        self.update_state(false);
    }
    fn update_state(&self, force: bool) {
        let mut s = self.ivars().borrow_mut();
        s.engine.poll();
        let State {
            engine,
            ui,
            notices,
            player,
            ..
        } = &mut *s;
        if let Some(prayer) = notices.update(engine, force) {
            match player.play_adhan(engine.settings.audio_path.as_deref()) {
                Ok(sound) => ui
                    .as_mut()
                    .unwrap()
                    .start_adhan(self, engine, &prayer, sound),
                Err(error) => {
                    cache::log(&engine.root, error);
                    notices.feedback = Some(error.into());
                    let _ = player.play(SoundMode::System, None);
                }
            }
        }
        ui.as_mut().unwrap().update(engine);
        if let Some(p) = ui.as_ref().and_then(|ui| ui.preferences.as_ref()) {
            let lang = engine.settings.ui_language;
            if p.permission.stringValue().to_string() != lang.text(notices.status) {
                p.permission
                    .setStringValue(&NSString::from_str(lang.text(notices.status)));
            }
            if let Some(message) = notices.feedback.take() {
                p.feedback
                    .setStringValue(&NSString::from_str(&lang.message(&message)));
            }
        }
        if let Some(t) = s.timer.take() {
            t.invalidate();
        }
        let now = Utc::now();
        let seconds_to_prayer = next_prayer(&s.engine.months, now)
            .map(|p| (p.at - now).num_milliseconds() as f64 / 1000.0)
            .unwrap_or(60.0);
        let interval = if s.notices.busy() {
            0.25
        } else if s.engine.loading || s.ui.as_ref().unwrap().popover.isShown() {
            1.0
        } else {
            (60.0 - now.second() as f64 - f64::from(now.nanosecond()) / 1_000_000_000.0)
                .min(seconds_to_prayer)
                .clamp(0.1, 60.0)
        };
        s.timer = Some(unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                interval,
                self,
                sel!(tick:),
                None,
                false,
            )
        });
    }
}
fn install_menu(delegate: &App, lang: UiLanguage) {
    let mtm = delegate.mtm();
    let application = NSApplication::sharedApplication(mtm);
    let menu = NSMenu::new(mtm);
    for (title, items) in [
        ("WaktuSholat", vec![("Keluar", sel!(quit:), "q")]),
        (
            "Edit",
            vec![
                ("Potong", sel!(cut:), "x"),
                ("Salin", sel!(copy:), "c"),
                ("Tempel", sel!(paste:), "v"),
                ("Pilih Semua", sel!(selectAll:), "a"),
            ],
        ),
    ] {
        let item = NSMenuItem::new(mtm);
        let submenu =
            NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(lang.text(title)));
        for (label, action, key) in items {
            let entry = unsafe {
                submenu.addItemWithTitle_action_keyEquivalent(
                    &NSString::from_str(lang.text(label)),
                    Some(action),
                    &NSString::from_str(key),
                )
            };
            if key == "q" {
                unsafe {
                    entry.setTarget(Some(delegate));
                }
            }
        }
        item.setSubmenu(Some(&submenu));
        menu.addItem(&item);
    }
    application.setMainMenu(Some(&menu));
}
pub fn run() -> Result<()> {
    let mtm = MainThreadMarker::new().ok_or("AppKit harus berjalan pada main thread")?;
    let application = NSApplication::sharedApplication(mtm);
    let instances = NSRunningApplication::runningApplicationsWithBundleIdentifier(
        &NSString::from_str("com.helpertools.waktusholat"),
    );
    if instances.len() > 1 {
        return Ok(());
    }
    application.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let root = cache::support_dir()?;
    let first = !root.join("settings.json").exists();
    let state = State {
        engine: Engine::new(root),
        notices: crate::notifications::Notifications::new(),
        player: crate::audio::Player::default(),
        ui: None,
        timer: None,
        outside_clicks: Vec::new(),
    };
    let allocated = App::alloc(mtm).set_ivars(RefCell::new(state));
    let delegate: Retained<App> = unsafe { msg_send![super(allocated), init] };
    application.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let lang = delegate.ivars().borrow().engine.settings.ui_language;
    install_menu(&delegate, lang);
    delegate.ivars().borrow_mut().ui = Some(Ui::new(mtm, &delegate, lang));
    let center = NSNotificationCenter::defaultCenter();
    unsafe {
        center.addObserver_selector_name_object(
            &delegate,
            sel!(popoverClosed:),
            Some(&NSString::from_str("NSPopoverDidCloseNotification")),
            Some(&delegate.ivars().borrow().ui.as_ref().unwrap().popover),
        );
    }
    for name in [
        "NSSystemClockDidChangeNotification",
        "NSSystemTimeZoneDidChangeNotification",
        "NSCalendarDayChangedNotification",
        "NSApplicationDidBecomeActiveNotification",
    ] {
        unsafe {
            center.addObserver_selector_name_object(
                &delegate,
                sel!(reconcile:),
                Some(&NSString::from_str(name)),
                None,
            );
        }
    }
    let workspace = NSWorkspace::sharedWorkspace();
    unsafe {
        workspace
            .notificationCenter()
            .addObserver_selector_name_object(
                &delegate,
                sel!(reconcile:),
                Some(&NSString::from_str("NSWorkspaceDidWakeNotification")),
                None,
            );
    }
    delegate.update();
    if first {
        delegate.preferences(sel!(preferences:), None);
    }
    application.run();
    Ok(())
}
