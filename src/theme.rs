//! Colour tokens of `globals.css` (`:root`). `main-color` changes with the selected theme.

use std::cell::RefCell;

use eframe::egui::{Color32, Rgba};

#[derive(Clone, PartialEq)]
pub struct Theme {
    pub main: Color32,
    pub secondary: Color32,
    pub header: Header,
}

/// What is drawn over the main colour in the title bars.
#[derive(Clone, PartialEq)]
pub enum Header {
    Plain,
    Image(String),
    /// From top to bottom.
    Gradient(Color32, Color32),
}

impl Default for Theme {
    fn default() -> Self {
        Self { main: rgb(0x0073c6), secondary: Color32::WHITE, header: Header::Plain }
    }
}

thread_local! {
    static THEME: RefCell<Theme> = RefCell::default();
}

pub fn current() -> Theme {
    THEME.with_borrow(Clone::clone)
}

pub fn set(theme: Theme) {
    THEME.set(theme);
}

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn rgba(hex: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((hex >> 24) as u8, (hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Parses `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`.
pub fn hex(value: &str) -> Option<Color32> {
    let digits = value.strip_prefix('#')?;
    let digits = if digits.len() <= 4 { digits.chars().flat_map(|c| [c, c]).collect() } else { digits.to_owned() };
    let number = u32::from_str_radix(&digits, 16).ok()?;
    match digits.len() {
        6 => Some(rgb(number)),
        8 => Some(rgba(number)),
        _ => None,
    }
}

/// Looks up a CSS variable of `:root` by its name without the leading `--`.
pub fn var(name: &str) -> Option<Color32> {
    Some(match name {
        "main-color" => THEME.with_borrow(|t| t.main),
        "secondary-color" => THEME.with_borrow(|t| t.secondary),
        "transparent" => Color32::TRANSPARENT,
        "black" => Color32::BLACK,
        "white" | "text-inverse" => Color32::WHITE,
        "background" => rgb(0xfbfbfb),
        "background-secondary" => rgb(0xf4f4f4),
        "sidebar" => rgb(0xf0f2f4),
        "border" => rgb(0xd6d6d6),
        "border-secondary" => rgb(0x999999),
        "hover" => rgba(0x00000010),
        "selected" => rgba(0x00000020),
        "footer-background" => rgb(0xeeeff1),
        "text-color" => rgb(0x000000),
        "text-color-secondary" => rgb(0x333333),
        "text-color-tertiary" => rgb(0x444444),
        "text-color-quaternary" => rgb(0x666666),
        "text-color-quinary" => rgb(0x999999),
        "text-color-senary" => rgb(0xa8a8a8),
        "text-color-septenary" => rgb(0xcccccc),
        "text-color-octonary" => rgb(0xeeeeee),
        "text-warning" => rgb(0xff0000),
        "text-link" | "text-link-hover" => rgb(0x0059a1),
        "text-username" => rgb(0x2f94db),
        "text-username-hover" => rgb(0x1d4ed8),
        "text-vip-name" => rgb(0xe4493e),
        "text-vip-name-hover" => rgb(0x9c3028),
        "text-nickname" => rgb(0x6e849b),
        "notification-toaster-border" => rgb(0xf9c55d),
        "notification-toaster-background" => rgb(0xfefee4),
        "button-background" => rgb(0xfdfdfd),
        "button-background-end" => rgb(0xededed),
        "button-primary" => rgb(0x4aabf0),
        "button-primary-hover" => rgb(0x53b6f3),
        "button-primary-active" => rgb(0x49aaef),
        "button-primary-border" => rgb(0x50a1db),
        "button-success" => rgb(0x0fb11f),
        "button-success-hover" => rgb(0x12bc23),
        "button-success-active" => rgb(0x0fac1e),
        "button-success-border" => rgb(0x0d9e1b),
        "button-auth" => rgb(0x1680ce),
        "button-auth-hover" => rgb(0x419ddd),
        "popup-background" => rgb(0xf7f7f7),
        "popup-tab-active" => rgb(0xa7c0e9),
        "popup-sidebar-border" => rgb(0xb4dbec),
        "select-gradient-start" => rgb(0xffffff),
        "select-gradient-mid" => rgb(0xf3f3f3),
        "select-gradient-end" => rgb(0xe0e0e0),
        "text-muted" => rgb(0x808080),
        "text-permission" => rgb(0x25476a),
        "text-official" => rgb(0x0084e3),
        "text-friend-server" => rgb(0x3a9abe),
        "text-server-tips" => rgb(0x436da1),
        "border-subtle" => rgba(0x0000001f),
        "header-text-glow" => rgba(0xffffff99),
        "header-text-glow-hover" => Color32::WHITE,
        "border-highlight" => rgb(0x20a5d8),
        "scrollbar-thumb" => rgba(0x6d6d6d0f),
        "scrollbar-thumb-border" => rgba(0x6d6d6d26),
        "scrollbar-thumb-hover" => rgba(0x6d6d6d38),
        "overlay-backdrop" => rgba(0x00000080),
        "overlay-control" => rgba(0x00000066),
        "overlay-control-hover" => rgba(0x000000b3),
        "surface-light-hover" => rgba(0xffffff4d),
        "surface-light-active" => rgba(0xffffff96),
        "header-hover" => rgba(0xffffff1f),
        "header-active" => rgba(0xffffff36),
        "banner-background" => rgb(0xe6f1f9),
        "unread-badge" => rgb(0xff3b3b),
        "unread-badge-hover" => rgb(0xcc2121),
        "status-mic-taken" => rgb(0x62a35b),
        "status-mic-queuing" => rgb(0xdda11e),
        "status-mic-idle" => rgb(0x2594ca),
        "status-success" => rgb(0x0fb11f),
        "status-warning" => rgb(0xf0a020),
        "status-join" => rgb(0x0f8318),
        "status-leave" => rgb(0xcc2121),
        "xp-bar-track" => rgb(0xe5e7eb),
        "xp-bar-border" => rgb(0xb6b6b6),
        "xp-bar-fill" => rgb(0xf6b03b),
        "badge-general" => rgb(0x005cbf),
        "badge-general-bg" => rgb(0xe7f3ff),
        "badge-update" => rgb(0xc85a17),
        "badge-update-bg" => rgb(0xfff0e6),
        "badge-system" => rgb(0xe72525),
        "badge-system-bg" => rgb(0xfae6e6),
        "badge-event" => rgb(0x1e7e34),
        "badge-event-bg" => rgb(0xe6ffed),
        "badge-staff-owner" => rgba(0xd83f3fcc),
        "badge-staff-official" => rgba(0x4dad93cc),
        "badge-staff-developer" => rgba(0xd8a63fcc),
        "badge-staff-network" => rgba(0x3fa6d8cc),
        "badge-staff-default" => rgba(0x73a4d5b3),
        "brand-github" => rgb(0x464646),
        "brand-discord" => rgb(0x7289da),
        "focus-ring" => rgba(0x6496fa4d),
        _ => return None,
    })
}

/// Like [`var`], for names written in this code base.
pub fn color(name: &str) -> Color32 {
    var(name).unwrap_or_else(|| panic!("unknown colour token: {name}"))
}

/// How much `color` stands out against white, 1..21.
fn contrast_with_white(color: Color32) -> f32 {
    1.05 / (luminance(color) + 0.05)
}

fn linear(color: Color32) -> [f32; 3] {
    let [r, g, b, _] = Rgba::from(color).to_array();
    [r, g, b]
}

fn luminance(color: Color32) -> f32 {
    let [r, g, b] = linear(color);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Below this contrast, white text on a colour is hard to read.
const MIN_CONTRAST: f32 = 3.0;

impl Theme {
    /// The theme of one colour. A pale colour is made darker where it stands for the main colour.
    pub fn of_color(color: Color32, header: Header) -> Self {
        let is_pale = contrast_with_white(color) < MIN_CONTRAST;
        let main = if is_pale {
            let scale = (1.05 / MIN_CONTRAST - 0.05) / luminance(color);
            let [r, g, b] = linear(color).map(|part| (part * scale).min(1.0));
            Color32::from(Rgba::from_rgb(r, g, b))
        } else {
            color
        };
        Self { main, secondary: if is_pale { Color32::BLACK } else { Color32::WHITE }, header }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pale_colour_becomes_darker_and_gets_black_text() {
        let theme = Theme::of_color(rgb(0xffee88), Header::Plain);
        assert_eq!(theme.secondary, Color32::BLACK);
        assert!((contrast_with_white(theme.main) - MIN_CONTRAST).abs() < 0.05);
        let theme = Theme::of_color(rgb(0x102030), Header::Plain);
        assert_eq!((theme.main, theme.secondary), (rgb(0x102030), Color32::WHITE));
    }
}
