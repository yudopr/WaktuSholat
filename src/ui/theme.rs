use objc2::{msg_send, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSColor, NSFont, NSView};

pub const BG: u32 = 0xF7F5EF;
pub const CARD: u32 = 0xFFFFFF;
pub const BORDER: u32 = 0xE4E0D6;
pub const INK: u32 = 0x1C2321;
pub const MUTED: u32 = 0x5B6662;
pub const ICON: u32 = 0x4A5551;
pub const ACCENT: u32 = 0x0F6B5C;
pub const ACCENT_DEEP: u32 = 0x0B4F45;
pub const NEXT_ROW: u32 = 0xDDEFE9;
pub const FIELD: u32 = 0xF1EEE6;
pub const HOVER: u32 = 0xE9E5DA;
pub const SUN: u32 = 0xF6B94A;
pub const HERO_SUBTEXT: u32 = 0xDDF1EB;
pub const HERO_LABEL: u32 = 0xBFE6DC;
pub const RING_TODO: u32 = 0xB9B4A6;
pub const SWITCH_OFF: u32 = 0xCFCABC;

pub fn rgb(hex: u32) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from((hex >> 16) & 255) / 255.0,
        f64::from((hex >> 8) & 255) / 255.0,
        f64::from(hex & 255) / 255.0,
        1.0,
    )
}
pub fn font(size: f64, bold: bool, digits: bool) -> Retained<NSFont> {
    let weight = if bold { 0.4 } else { 0.0 };
    if digits {
        NSFont::monospacedDigitSystemFontOfSize_weight(size, weight)
    } else {
        NSFont::systemFontOfSize_weight(size, weight)
    }
}
pub fn surface(view: &NSView, color: Option<u32>, radius: f64, border: Option<(u32, f64)>) {
    view.setWantsLayer(true);
    // NSView owns this CALayer. Color setters retain their CGColor arguments.
    unsafe {
        let layer: Retained<AnyObject> = msg_send![view, layer];
        let color = color.map(rgb).unwrap_or_else(NSColor::clearColor);
        let cg = color.CGColor();
        let _: () = msg_send![&*layer, setBackgroundColor: &*cg];
        let _: () = msg_send![&*layer, setCornerRadius: radius];
        let _: () = msg_send![&*layer, setMasksToBounds: true];
        let (hex, width) = border.unwrap_or((BORDER, 0.0));
        let color = rgb(hex);
        let cg = color.CGColor();
        let _: () = msg_send![&*layer, setBorderColor: &*cg];
        let _: () = msg_send![&*layer, setBorderWidth: width];
    }
}
