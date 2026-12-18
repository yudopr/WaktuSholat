use super::{rect, theme::*};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Sel},
    sel,
};
use objc2_app_kit::*;
use objc2_foundation::{
    NSAttributedString, NSMutableDictionary, NSNumber, NSObjectProtocol, NSPoint, NSRect, NSString,
};
use std::cell::Cell;

#[derive(Clone, Copy, PartialEq)]
pub enum ButtonKind {
    Icon,
    Today,
    Chip,
    Secondary,
    Primary,
    Circle,
    Link,
}
pub struct ButtonState {
    kind: ButtonKind,
    hover: Cell<bool>,
    pinned: Cell<bool>,
}
define_class!(
    #[unsafe(super(NSButton, NSControl, NSView, NSResponder, objc2_foundation::NSObject))]
    #[thread_kind=MainThreadOnly]
    #[ivars=ButtonState]
    pub struct StyledButton;
    unsafe impl NSObjectProtocol for StyledButton {}
    impl StyledButton {
        #[unsafe(method(canBecomeKeyView))]
        fn can_tab(&self) -> bool { self.isEnabled() && !self.isHiddenOrHasHiddenAncestor() }
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_focus(&self) -> bool { self.isEnabled() }
        #[unsafe(method(mouseEntered:))]
        fn entered(&self,_event:&NSEvent){self.ivars().hover.set(true);self.restyle();}
        #[unsafe(method(mouseExited:))]
        fn exited(&self,_event:&NSEvent){self.ivars().hover.set(false);self.restyle();}
        #[unsafe(method(chipChanged:))]
        fn changed(&self,_sender:Option<&AnyObject>){self.restyle();}
    }
);
impl StyledButton {
    pub fn new(
        mtm: MainThreadMarker,
        parent: &NSView,
        title: &str,
        frame: NSRect,
        kind: ButtonKind,
        target: Option<(&AnyObject, Sel)>,
    ) -> Retained<Self> {
        let allocated = Self::alloc(mtm).set_ivars(ButtonState {
            kind,
            hover: Cell::new(false),
            pinned: Cell::new(false),
        });
        let b: Retained<Self> = unsafe { msg_send![super(allocated),initWithFrame:frame] };
        if !matches!(
            kind,
            ButtonKind::Icon | ButtonKind::Today | ButtonKind::Circle
        ) {
            b.setTitle(&NSString::from_str(title));
        }
        b.setBordered(false);
        b.setFont(Some(&font(13.5, false, false)));
        if kind == ButtonKind::Chip {
            b.setButtonType(NSButtonType::PushOnPushOff);
        }
        unsafe {
            if let Some((target, action)) = target {
                b.setTarget(Some(target));
                b.setAction(Some(action));
            } else {
                b.setTarget(Some(&b));
                b.setAction(Some(sel!(chipChanged:)));
            }
            let area = NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                b.bounds(),
                NSTrackingAreaOptions::MouseEnteredAndExited
                    | NSTrackingAreaOptions::ActiveAlways
                    | NSTrackingAreaOptions::InVisibleRect,
                Some(&b),
                None,
            );
            b.addTrackingArea(&area);
        }
        b.setAccessibilityLabel(Some(&NSString::from_str(title)));
        b.setToolTip(Some(&NSString::from_str(title)));
        b.restyle();
        parent.addSubview(&b);
        b
    }
    pub fn set_on(&self, on: bool) {
        self.setState(isize::from(on));
        self.restyle();
    }
    pub fn pin(&self, on: bool) {
        self.ivars().pinned.set(on);
        self.restyle();
    }
    pub fn restyle(&self) {
        let s = self.ivars();
        if s.kind == ButtonKind::Circle {
            return;
        }
        let active = s.kind == ButtonKind::Chip && self.state() == 1;
        let (bg, ink, radius) = match s.kind {
            ButtonKind::Chip => (
                Some(if active { ACCENT } else { FIELD }),
                if active { CARD } else { ICON },
                17.0,
            ),
            ButtonKind::Primary => (Some(ACCENT), CARD, 10.0),
            ButtonKind::Secondary => (Some(if s.hover.get() { HOVER } else { FIELD }), ICON, 10.0),
            ButtonKind::Icon => (
                if s.hover.get() || s.pinned.get() {
                    Some(HOVER)
                } else {
                    None
                },
                ICON,
                10.0,
            ),
            ButtonKind::Today => (if s.hover.get() { Some(HOVER) } else { None }, ACCENT, 10.0),
            ButtonKind::Circle => (None, ACCENT, 11.0),
            ButtonKind::Link => (None, ACCENT_DEEP, 0.0),
        };
        surface(self, bg, radius, None);
        self.setContentTintColor(Some(&rgb(ink)));
        if matches!(s.kind, ButtonKind::Icon | ButtonKind::Today) {
            self.setImagePosition(NSCellImagePosition::ImageOnly);
            return;
        }
        let size = if s.kind == ButtonKind::Link {
            12.5
        } else {
            13.5
        };
        self.setAttributedTitle(&attributed(
            &self.title().to_string(),
            size,
            ink,
            active || s.kind == ButtonKind::Primary,
            false,
            0.0,
        ));
    }
}
pub fn symbol(button: &NSButton, name: &str, size: f64) {
    if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        Some(&button.title()),
    ) {
        image.setSize(objc2_foundation::NSSize::new(size, size));
        button.setImage(Some(&image));
        button.setImagePosition(if button.title().is_empty() {
            NSCellImagePosition::ImageOnly
        } else {
            NSCellImagePosition::ImageLeft
        });
    }
}
pub fn icon(
    parent: &NSView,
    name: &str,
    label: &str,
    x: f64,
    y: f64,
    target: &AnyObject,
    action: Sel,
) -> Retained<StyledButton> {
    let b = StyledButton::new(
        parent.mtm(),
        parent,
        label,
        rect(x, y, 34.0, 34.0),
        ButtonKind::Icon,
        Some((target, action)),
    );
    symbol(&b, name, 18.0);
    b.setImagePosition(NSCellImagePosition::ImageOnly);
    b
}
pub fn text(
    parent: &NSView,
    value: &str,
    frame: NSRect,
    size: f64,
    color: u32,
    bold: bool,
    digits: bool,
) -> Retained<NSTextField> {
    let l = NSTextField::labelWithString(&NSString::from_str(value), parent.mtm());
    l.setFrame(frame);
    l.setFont(Some(&font(size, bold, digits)));
    l.setTextColor(Some(&rgb(color)));
    l.setMaximumNumberOfLines(1);
    parent.addSubview(&l);
    l
}
pub fn attributed(
    value: &str,
    size: f64,
    color: u32,
    bold: bool,
    digits: bool,
    tracking: f64,
) -> Retained<NSAttributedString> {
    let attributes = NSMutableDictionary::<NSString, AnyObject>::new();
    attributes.insert(&*NSString::from_str("NSFont"), &*font(size, bold, digits));
    attributes.insert(&*NSString::from_str("NSColor"), &*rgb(color));
    attributes.insert(
        &*NSString::from_str("NSKern"),
        &*NSNumber::new_f64(tracking),
    );
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(value),
            Some(&attributes),
        )
    }
}
// Include enabled controls in AppKit's Tab loop even with keyboard navigation off.
macro_rules! keyboard_control {
    ($name:ident, $base:ident $(, $ancestor:ident)*) => {
        define_class!(
            #[unsafe(super($base, $($ancestor,)* NSControl, NSView, NSResponder, objc2_foundation::NSObject))]
            #[thread_kind=MainThreadOnly]
            pub struct $name;
            unsafe impl NSObjectProtocol for $name {}
            impl $name {
                #[unsafe(method(canBecomeKeyView))]
                fn can_tab(&self) -> bool { self.isEnabled() && !self.isHiddenOrHasHiddenAncestor() }
                #[unsafe(method(acceptsFirstResponder))]
                fn accepts_focus(&self) -> bool { self.isEnabled() }
            }
        );
        impl $name {
            pub fn with_frame(mtm: MainThreadMarker, frame: NSRect) -> Retained<$base> {
                let control: Retained<Self> = unsafe { msg_send![super(Self::alloc(mtm).set_ivars(())), initWithFrame:frame] };
                control.into_super()
            }
        }
    };
}
keyboard_control!(ModeControl, NSSegmentedControl);
keyboard_control!(SoundControl, NSPopUpButton, NSButton);
keyboard_control!(ReminderSwitch, NSSwitch);

// Native controls retain mouse, keyboard and accessibility behavior under this decorative view.
enum Face {
    Switch(Retained<NSSwitch>),
    Modes(Retained<NSSegmentedControl>),
}
define_class!(
    #[unsafe(super(NSView,NSResponder,objc2_foundation::NSObject))]
    #[thread_kind=MainThreadOnly]
    #[ivars=Face]
    struct ControlFace;
    unsafe impl NSObjectProtocol for ControlFace {}
    impl ControlFace {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self,_point:NSPoint)->*mut NSView {std::ptr::null_mut()}
        #[unsafe(method(changed:))]
        fn changed(&self,_sender:&NSControl){self.setNeedsDisplay(true);}
        #[unsafe(method(drawRect:))]
        fn draw(&self,_dirty:NSRect){self.paint();}
    }
);
impl ControlFace {
    fn attach(
        mtm: MainThreadMarker,
        parent: &NSView,
        control: &NSControl,
        frame: NSRect,
        face: Face,
    ) {
        let allocated = Self::alloc(mtm).set_ivars(face);
        let overlay: Retained<Self> = unsafe { msg_send![super(allocated),initWithFrame:frame] };
        overlay.setAccessibilityElement(false);
        unsafe {
            control.setTarget(Some(&overlay));
            control.setAction(Some(sel!(changed:)));
        }
        parent.addSubview(&overlay);
    }
    fn paint(&self) {
        let bounds = self.bounds();
        rgb(CARD).setFill();
        NSBezierPath::fillRect(bounds);
        match self.ivars() {
            Face::Switch(control) => {
                let on = control.state() == 1;
                rgb(if on { ACCENT } else { SWITCH_OFF }).setFill();
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                    rect(7.0, 3.0, 44.0, 26.0),
                    13.0,
                    13.0,
                )
                .fill();
                rgb(CARD).setFill();
                NSBezierPath::bezierPathWithOvalInRect(rect(
                    if on { 27.0 } else { 9.0 },
                    5.0,
                    22.0,
                    22.0,
                ))
                .fill();
            }
            Face::Modes(control) => {
                rgb(FIELD).setFill();
                NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, 10.0, 10.0).fill();
                let width = bounds.size.width / 4.0;
                for i in 0..4 {
                    let selected = control.selectedSegment() == i;
                    let x = i as f64 * width;
                    if selected {
                        rgb(CARD).setFill();
                        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                            rect(x + 2.0, 2.0, width - 4.0, bounds.size.height - 4.0),
                            8.0,
                            8.0,
                        )
                        .fill();
                    }
                    let title = control.labelForSegment(i).unwrap_or_default();
                    let label = attributed(
                        &title.to_string(),
                        12.0,
                        if selected { ACCENT_DEEP } else { ICON },
                        selected,
                        false,
                        0.0,
                    );
                    let size = label.size();
                    label.drawAtPoint(NSPoint::new(
                        x + (width - size.width) / 2.0,
                        (bounds.size.height - size.height) / 2.0,
                    ));
                }
            }
        }
    }
}
pub fn style_modes(mtm: MainThreadMarker, parent: &NSView, control: &Retained<NSSegmentedControl>) {
    ControlFace::attach(
        mtm,
        parent,
        control,
        control.frame(),
        Face::Modes(control.clone()),
    );
}
pub fn switch(
    mtm: MainThreadMarker,
    parent: &NSView,
    label: &str,
    x: f64,
    y: f64,
    on: bool,
) -> Retained<NSSwitch> {
    let control = ReminderSwitch::with_frame(mtm, rect(x, y, 44.0, 28.0));
    control.setState(isize::from(on));
    control.setAccessibilityLabel(Some(&NSString::from_str(label)));
    parent.addSubview(&control);
    ControlFace::attach(
        mtm,
        parent,
        &control,
        rect(x - 7.0, y - 2.0, 58.0, 32.0),
        Face::Switch(control.clone()),
    );
    control
}
pub struct Card {
    pub view: Retained<NSView>,
    pub stack: Retained<NSStackView>,
}
impl Card {
    pub fn new(mtm: MainThreadMarker, parent: &NSView, title: &str, frame: NSRect) -> Self {
        let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
        surface(&view, Some(CARD), 16.0, Some((BORDER, 1.0)));
        parent.addSubview(&view);
        let stack = NSStackView::initWithFrame(
            NSStackView::alloc(mtm),
            rect(
                16.0,
                14.0,
                frame.size.width - 32.0,
                frame.size.height - 28.0,
            ),
        );
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        let arabic = title
            .chars()
            .any(|c| ('\u{0600}'..='\u{06ff}').contains(&c));
        stack.setAlignment(if arabic {
            NSLayoutAttribute::Trailing
        } else {
            NSLayoutAttribute::Leading
        });
        stack.setSpacing(12.0);
        view.addSubview(&stack);
        let heading = NSTextField::labelWithString(&NSString::from_str(&title.to_uppercase()), mtm);
        heading.setAttributedStringValue(&attributed(
            &title.to_uppercase(),
            12.0,
            MUTED,
            true,
            false,
            if arabic { 0.0 } else { 0.96 },
        ));
        stack.addArrangedSubview(&heading);
        Self { view, stack }
    }
    pub fn content(&self, mtm: MainThreadMarker, height: f64) -> Retained<NSView> {
        let view = NSView::initWithFrame(
            NSView::alloc(mtm),
            rect(0.0, 0.0, self.view.frame().size.width - 32.0, height),
        );
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        view.widthAnchor()
            .constraintEqualToConstant(self.view.frame().size.width - 32.0)
            .setActive(true);
        view.heightAnchor()
            .constraintEqualToConstant(height)
            .setActive(true);
        self.stack.addArrangedSubview(&view);
        view
    }
}

// Flip only the manually positioned children. AppKit owns the subviews of controls.
pub fn mirror(view: &NSView, language: waktusholat::language::UiLanguage) {
    if language != waktusholat::language::UiLanguage::Arabic {
        return;
    }
    let width = view.bounds().size.width;
    for child in view.subviews().to_vec() {
        let frame = child.frame();
        child.setFrameOrigin(NSPoint::new(
            width - frame.origin.x - frame.size.width,
            frame.origin.y,
        ));
        if let Some(text) = child.downcast_ref::<NSTextField>() {
            if text.alignment() != NSTextAlignment::Center {
                text.setAlignment(if text.alignment() == NSTextAlignment::Right {
                    NSTextAlignment::Left
                } else {
                    NSTextAlignment::Right
                });
            }
        }
    }
}
