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
    crate::assets::forget_tinted();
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
        "secondary-color" => THEME.with_borrow(Theme::tab),
        "transparent" => Color32::TRANSPARENT,
        "black" => Color32::BLACK,
        "white" | "text-inverse" => Color32::WHITE,
        "title-color" => THEME.with_borrow(Theme::title),
        // What follows the theme, see [`tint`].
        "text-tab-selected" => THEME.with_borrow(Theme::selected_tab),
        "tinted-user-card-border" => tint(rgb(0xb6cedc)),
        "tinted-user-card-badges" => tint(rgb(0xdee5eb)),
        "background" => rgb(0xfbfbfb),
        "background-secondary" => rgb(0xf4f4f4),
        "sidebar" => rgb(0xf1f2f5),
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
        "text-warning" => rgb(0xff0000),
        "text-link" => rgb(0x0059a1),
        "text-link-hover" => rgb(0x0059a1),
        "text-username" => rgb(0x2f94db),
        "text-username-hover" => rgb(0x1d4ed8),
        "text-vip-name" => rgb(0xe4493e),
        "text-vip-name-hover" => rgb(0x9c3028),
        "text-nickname" => rgb(0x6e849b),
        "auth-footer" => rgb(0xf4f4f5),
        "auth-footer-line" => rgb(0xe3e3e5),
        "text-auth" => rgb(0x777777),
        "text-auth-loading" => rgb(0x555555),
        "text-auth-link" => rgb(0x888888),
        "text-auth-link-hover" => rgb(0x0073c6),
        "text-auth-hint" => rgb(0xacacac),
        "popup-background" => rgb(0xf7f7f7),
        "popup-box-border" => rgb(0xb6cadc),
        "popup-box-title" => rgb(0xf4f7fc),
        "setting-line" => rgb(0xd3d8db),
        "setting-table-header" => rgb(0xe9ebec),
        "setting-table-line" => rgb(0xdcdcdc),
        "setting-avatar-border" => rgb(0xb7cceb),
        "text-setting-link" => rgb(0x007eff),
        "popup-line" => rgb(0xcdd5e5),
        "popup-line-member" => rgb(0xd6e0f1),
        "message-window-line" => rgb(0xd0dce6),
        "floating-border" => rgb(0xababab),
        "floating-selected" => rgb(0xe9e9e9),
        "floating-note" => rgb(0x888888),
        "floating-line" => rgb(0xdfdfdf),
        "user-card-name" => rgb(0x006599),
        "user-card-role" => rgb(0x004884),
        "user-card-note" => rgb(0x808080),
        "user-card-background" => rgb(0xf5f6fa),
        "badge-card-title" => rgb(0x002945),
        "event-line" => rgb(0xeeeff1),
        "notice-menu" => rgb(0xf3f3f3),
        "notice-menu-hover" => rgb(0xe0e1e3),
        "request-background" => rgb(0xfcfcfc),
        "request-line" => rgb(0xe2e2e2),
        "request-avatar-border" => rgb(0x999999),
        "request-time" => rgb(0xb6b6b6),
        "request-box" => rgb(0xf5f4f4),
        "request-box-border" => rgb(0xd4d4d4),
        "invite-list" => rgb(0xf9f9f9),
        "profile-line" => rgb(0xe5e2df),
        "profile-card" => rgb(0xf6f6f6),
        "profile-card-border" => rgb(0xeeeeee),
        "profile-arrow" => rgb(0x4b7598),
        "profile-arrow-disabled" => rgb(0xb8b8b8),
        "history-title" => rgb(0xfafcff),
        "history-line" => rgb(0xbcdaf4),
        "history-content-line" => rgb(0xb6cedc),
        "history-message-hover" => rgb(0xe5effd),
        "history-page-hover" => rgb(0xbbefff),
        "popup-page" => rgb(0xffffff),
        "popup-steps" => rgb(0xf0f0f0),
        "popup-step" => rgb(0xa7c0e9),
        "popup-tip" => rgb(0xfdfde3),
        "popup-tip-border" => rgb(0xfec551),
        "popup-announcement-border" => rgb(0xb3b9c2),
        "popup-announcement-bar" => rgb(0xf2f5fa),
        "popup-announcement-line" => rgb(0xd6dce8),
        "text-popup-hint" => rgb(0x777777),
        "text-popup-link" => rgb(0x3a91d0),
        "text-popup-name" => rgb(0x215693),
        "text-popup-error" => rgb(0xfe3301),
        "text-popup-step" => rgb(0x002842),
        "text-popup-question" => rgb(0x646464),
        "text-muted" => rgb(0x808080),
        "text-permission" => rgb(0x25476a),
        "text-official" => rgb(0x0084e3),
        "text-friend-server" => rgb(0x3a91d0),
        "text-server-tips" => rgb(0x436da1),
        "text-menu" => rgb(0x1e1e1e),
        "text-menu-disabled" => rgb(0xb4b4b4),
        "text-button-disabled" => rgb(0xc5c5c5),
        "text-field-disabled" => rgb(0x777777),
        "text-field-error" => rgb(0xf23939),
        "text-tooltip" => rgb(0x5f5f5f),
        "text-toolbar" => rgb(0x888888),
        "text-bottom-bar" => rgb(0x6e7c7e),
        "text-section-title" => rgb(0x2f2f31),
        "text-server-search" => rgb(0x828282),
        "text-friend-search" => rgb(0x777777),
        "text-friend-name" => rgb(0x002945),
        "text-channel-tab" => rgb(0xa0a0a0),
        "text-channel-tab-hover" => rgb(0x5b94b6),
        "text-channel-tab-selected" => rgb(0x555555),
        "text-channel-user" => rgb(0x777777),
        "text-message-name" => rgb(0x4873bd),
        "text-message-time" => rgb(0x888888),
        "text-message-prompt" => rgb(0x333333),
        "text-shadow-light" => rgb(0xffffff),
        "border-subtle" => rgba(0x0000001f),
        "border-highlight" => rgb(0x20a5d8),
        "list-border" => rgb(0xd3d8db),
        "list-hover" => rgb(0xe9eef3),
        "list-selected" => rgb(0xdee5eb),
        "theme-slot" => rgb(0xebebeb),
        "palette-background" => rgb(0xffffff),
        "palette-border" => rgb(0x323232),
        "palette-button-hover" => rgb(0xc8c8c8),
        "main-tab-selected" => rgb(0xfdfdfd),
        "home-background" => rgb(0xf5f6fa),
        "card-background" => rgb(0xffffff),
        "card-border" => rgb(0xd8d9db),
        "expand-button" => rgb(0xf0f1f5),
        "expand-button-border" => rgb(0xe1e1e8),
        "avatar-frame" => rgb(0xb6cce9),
        "friend-background" => rgb(0xf5f6fa),
        "friend-tabs" => rgb(0xdfe2e5),
        "friend-activity-title" => rgb(0xf4f7fc),
        "friend-activity-line" => rgb(0xe8eaee),
        "server-card" => rgb(0xecedf1),
        "server-card-border" => rgb(0xd6d9db),
        "server-card-edge" => rgb(0xfbfcfc),
        "announcement-border" => rgb(0xd9dada),
        "channel-chat" => rgb(0xf6f6f6),
        "channel-chat-border" => rgb(0xd5d6d7),
        "text-channel-chat" => rgb(0xa0a1a3),
        "voice-mode-selected" => rgb(0xf0f0f0),
        "mic-mode-line" => rgb(0xf2f2f2),
        "bottom-bar" => rgb(0xeeeff1),
        "bottom-bar-border" => rgb(0xdfe2e5),
        "overlay-backdrop" => rgba(0x00000080),
        "overlay-control" => rgba(0x00000066),
        "overlay-control-hover" => rgba(0x000000b3),
        "header-hover" => rgba(0xffffff1f),
        "header-active" => rgba(0xffffff36),
        "header-text-glow" => rgba(0xffffff99),
        "header-text-glow-hover" => rgb(0xffffff),
        "banner-background" => rgb(0xe6f1f9),
        "unread-badge" => rgb(0xff3b3b),
        "unread-badge-hover" => rgb(0xcc2121),
        "tab-close-shadow" => rgba(0xffffff59),
        "status-mic-taken" => rgb(0x62a35b),
        "status-mic-queuing" => rgb(0xdda11e),
        "status-mic-idle" => rgb(0x29a0da),
        "status-success" => rgb(0x0fb11f),
        "status-warning" => rgb(0xf0a020),
        "status-join" => rgb(0x15880f),
        "status-leave" => rgb(0xb22828),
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
        "badge-staff-default" => rgba(0x73a4d5b2),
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

/// The colour of the pictures as they are.
const DEFAULT_MAIN: Color32 = rgb(0x0073c6);

/// The main colour that pictures and texts of the theme take, `None` while they keep their own.
pub fn tinted_with() -> Option<Color32> {
    THEME.with_borrow(Theme::tint)
}

/// A colour that follows the theme.
fn tint(color: Color32) -> Color32 {
    tinted_with().map_or(color, |main| tint_with(color, main))
}

/// Gives a colour the hue and the saturation of the main colour (as in HSL) and leaves it as light as it was, so a grey becomes coloured too.
pub fn tint_with(color: Color32, main: Color32) -> Color32 {
    let range = |color: Color32| {
        let [r, g, b, _] = color.to_array().map(f32::from);
        (r.min(g).min(b), r.max(g).max(b))
    };
    let ((main_low, main_high), (low, high)) = (range(main), range(color));
    let (main_sum, sum) = (main_low + main_high, low + high);
    let [r, g, b, _] = main.to_array().map(|channel| {
        // The main colour at a lightness of 50%, from 0 to 1. Every other lightness lies on a straight line from it to black or to white.
        let middle = if main_low == main_high { 0.5 } else { 0.5 + (f32::from(channel) - main_sum / 2.0) / (255.0 - (main_sum - 255.0).abs()) };
        (if sum <= 255.0 { sum * middle } else { 255.0 - (510.0 - sum) * (1.0 - middle) } + 0.5).floor() as u8
    });
    Color32::from_rgb(r, g, b)
}

fn contrast_with_white(color: Color32) -> f32 {
    1.05 / (luminance(color) + 0.05)
}

/// The same colour, only as dark as it must be for this contrast with white.
fn visible(color: Color32, contrast: f32) -> Color32 {
    let (light, most) = (luminance(color), 1.05 / contrast - 0.05);
    if light <= most {
        return color;
    }
    let [r, g, b] = linear(color).map(|channel| channel * most / light);
    Rgba::from_rgb(r, g, b).into()
}

fn readable_on(background: Color32) -> Color32 {
    if contrast_with_white(background) < MIN_CONTRAST { Color32::BLACK } else { Color32::WHITE }
}

impl Theme {
    fn tint(&self) -> Option<Color32> {
        (self.main != DEFAULT_MAIN).then_some(self.main)
    }

    /// The title of a window is black, and white only where black would be too hard to read on the main colour.
    fn title(&self) -> Color32 {
        if (luminance(self.main) + 0.05) / 0.05 < MIN_CONTRAST { Color32::WHITE } else { Color32::BLACK }
    }

    /// The tabs of the title bar have the colour of the theme, black or white, and the other one only where that would be too hard to read.
    fn tab(&self) -> Color32 {
        let (text, background) = (contrast_with_white(self.secondary), contrast_with_white(self.main));
        if text.max(background) / text.min(background) < MIN_CONTRAST { readable_on(self.main) } else { self.secondary }
    }

    /// The name of the selected tab, which has the same light background in every theme.
    fn selected_tab(&self) -> Color32 {
        const TEXT: Color32 = rgb(0x3790ce);
        let Some(main) = self.tint() else { return TEXT };
        let (color, contrast) = (tint_with(TEXT, main), MIN_CONTRAST * contrast_with_white(rgb(0xfdfdfd)));
        // A little darker than needed, since rounding can make it lighter again.
        if contrast_with_white(color) < contrast { visible(color, contrast * 1.01) } else { color }
    }

    /// The theme of one colour. A pale colour is made darker where it stands for the main colour.
    pub fn of_color(color: Color32, header: Header) -> Self {
        Self { main: visible(color, MIN_CONTRAST), secondary: readable_on(color), header }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers come from the App's own `color.ts`.
    #[test]
    fn pictures_and_texts_follow_the_theme_like_in_the_app() {
        let table = [
            (0x6d95da, [0xa9c0e9, 0xd5e0f4, 0x386fcd], 0x386fcd),
            (0x91b719, [0xdef2a0, 0xeff9d0, 0xb4e124], 0x7e9e16),
            (0xf3c89a, [0xf4ca9e, 0xf9e5d0, 0xe58620], 0xd67d1d),
            (0xae6b73, [0xd9b9bd, 0xecdddf, 0xa75e67], 0xa75e67),
            (0x313131, [0xc9c9c9, 0xe5e5e5, 0x838383], 0x838383),
        ];
        for (main, tinted, tab) in table {
            assert_eq!([0xb6cedc, 0xdee5eb, 0x3790ce].map(|color| tint_with(rgb(color), rgb(main))), tinted.map(rgb));
            assert_eq!([Color32::WHITE, Color32::BLACK].map(|color| tint_with(color, rgb(main))), [Color32::WHITE, Color32::BLACK]);
            assert_eq!(Theme { main: rgb(main), ..Default::default() }.selected_tab(), rgb(tab));
        }
        // The default theme shows everything as it is.
        assert_eq!(Theme::default().selected_tab(), rgb(0x3790ce));
    }

    #[test]
    fn titles_can_be_read_on_every_theme() {
        let theme = |main, secondary| Theme { main: rgb(main), secondary: rgb(secondary), header: Header::Plain };
        assert_eq!([0x0073c6, 0x91b719, 0x313131].map(|main| theme(main, 0).title()), [Color32::BLACK, Color32::BLACK, Color32::WHITE]);
        assert_eq!([0x0073c6, 0x91b719, 0xae6b73].map(|main| theme(main, 0xffffff).tab()), [Color32::WHITE, Color32::BLACK, Color32::WHITE]);
        assert_eq!([0x91b719, 0x313131].map(|main| theme(main, 0).tab()), [Color32::BLACK, Color32::WHITE]);
    }

    #[test]
    fn a_pale_colour_becomes_darker_and_gets_black_text() {
        let theme = Theme::of_color(rgb(0xffee88), Header::Plain);
        assert_eq!(theme.secondary, Color32::BLACK);
        assert!((contrast_with_white(theme.main) - MIN_CONTRAST).abs() < 0.05);
        let theme = Theme::of_color(rgb(0x102030), Header::Plain);
        assert_eq!((theme.main, theme.secondary), (rgb(0x102030), Color32::WHITE));
    }
}
