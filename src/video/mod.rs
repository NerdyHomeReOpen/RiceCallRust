//! Videos of YouTube, Twitch and Kick in messages and announcements.
//!
//! The App draws a card. Only when the user presses play, a web view of the system (WebView2 on Windows, WKWebView on macOS) is made
//! and laid over the card; it is destroyed as soon as the card is gone or the video is closed. One video plays at a time.

use std::{cell::RefCell, sync::mpsc};

use eframe::egui::{self, Color32, Context, Id, Rect, Shape, Stroke, ViewportId, vec2};

use crate::{
    app::App,
    dom::{El, Event, div},
    i18n::t,
    text::html::Element,
    views::open_url,
};

pub mod field;
#[cfg(all(feature = "video", any(windows, target_os = "macos")))]
mod page;
#[cfg(all(feature = "video", target_os = "macos"))]
#[path = "macos.rs"]
mod view;
#[cfg(all(feature = "video", windows))]
#[path = "windows.rs"]
mod view;

/// Without a web view the video opens in the browser.
#[cfg(not(all(feature = "video", any(windows, target_os = "macos"))))]
mod view {
    pub struct View;

    impl View {
        pub fn new(_: &super::Video, _: &super::Place, _: &impl Sized, _: super::Tell, _: bool) -> Result<Self, String> {
            Err("this version plays no videos".to_owned())
        }

        pub fn put(&mut self, _: &super::Place) {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
    YouTube,
    Twitch,
    Kick,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Video {
    pub site: Site,
    /// The video at YouTube, the channel at the others.
    pub id: String,
    /// Width and height; without them a video is as wide as the text allows.
    pub size: Option<(u32, u32)>,
}

impl Video {
    pub fn new(site: Site, id: &str) -> Option<Self> {
        let is_plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
        is_plain.then(|| Self { site, id: id.to_owned(), size: None })
    }

    /// Reads `<yt data-yt="…">`, `<tw data-tw="…">` and `<kick data-kick="…">`.
    pub fn from_tag(element: &Element) -> Option<Self> {
        let (_, attribute, site) = field::TAGS.into_iter().find(|(name, ..)| *name == element.name)?;
        let size = element.attribute("width").zip(element.attribute("height")).and_then(|(width, height)| field::read_size(width, height));
        Some(Self { size, ..Self::new(site, element.attribute(attribute)?)? })
    }

    /// Its page for people.
    pub fn address(&self) -> String {
        let site = match self.site {
            Site::YouTube => "https://www.youtube.com/watch?v=",
            Site::Twitch => "https://www.twitch.tv/",
            Site::Kick => "https://kick.com/",
        };
        format!("{site}{}", self.id)
    }

    fn site_name(&self) -> &'static str {
        match self.site {
            Site::YouTube => "YouTube",
            Site::Twitch => "Twitch",
            Site::Kick => "Kick",
        }
    }
}

/// Where a card has room for its video, as of this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: Id,
    pub video: Video,
    pub rect: Rect,
    /// The part of `rect` that the lists around it do not cut off.
    pub visible: Rect,
    /// What is drawn over it, like menus: the area and the radius of its corners.
    pub covers: Vec<(Rect, f32)>,
}

/// Says from inside the page how far the user turned the wheel over it, in points.
pub struct Tell {
    wheel: mpsc::Sender<f32>,
    ctx: Context,
}

#[cfg_attr(not(all(feature = "video", any(windows, target_os = "macos"))), allow(dead_code))]
impl Tell {
    fn wheel(&self, message: &str) {
        const MOST: f32 = 1000.0;
        if let Some(delta) = message.parse::<f32>().ok().filter(|delta| delta.is_finite()) {
            let _ = self.wheel.send(delta.clamp(-MOST, MOST));
            self.ctx.request_repaint();
        }
    }
}

struct Playing {
    video: Video,
    /// The card, once it is known which of those with this video it is.
    card: Option<Id>,
    /// Where the user pressed play.
    pressed: Rect,
    view: Option<view::View>,
    /// The part of the window that shows it.
    visible: Rect,
    wheel: Option<mpsc::Receiver<f32>>,
}

#[derive(Default)]
pub struct Videos {
    playing: Option<Playing>,
    /// Nobody watches: videos make no sound and tell the terminal how they are doing.
    pub is_test: bool,
}

thread_local! {
    /// What plays, for the cards, which are made without the [`App`].
    static SHOWN: RefCell<Option<Video>> = const { RefCell::new(None) };
}

impl Videos {
    pub fn play(&mut self, video: Video, pressed: Rect) {
        self.stop();
        SHOWN.set(Some(video.clone()));
        self.playing = Some(Playing { video, card: None, pressed, view: None, visible: Rect::NOTHING, wheel: None });
    }

    /// Destroys the web view with everything that belongs to it.
    pub fn stop(&mut self) {
        self.playing = None;
        SHOWN.set(None);
    }

    /// Adds to what happened since the last frame what the web view kept for itself.
    pub fn add_events(&self, input: &mut egui::RawInput, ctx: &Context) {
        let Some(Playing { visible, wheel: Some(wheel), .. }) = &self.playing else { return };
        let delta: f32 = wheel.try_iter().sum();
        if delta == 0.0 {
            return;
        }
        // The window may not know that the mouse is over the video.
        if !ctx.input(|i| i.pointer.latest_pos()).is_some_and(|pos| visible.contains(pos)) {
            input.events.push(egui::Event::PointerMoved(visible.center()));
        }
        input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -delta),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        });
    }

    /// Lays the web view over its card. Without the card there is no video any more.
    #[cfg_attr(not(all(feature = "video", any(windows, target_os = "macos"))), allow(unused_variables))]
    pub fn follow(&mut self, places: &[Place], window: &eframe::Frame, ctx: &Context) {
        let is_test = self.is_test;
        let Some(playing) = &mut self.playing else { return };
        let same = || places.iter().filter(|place| place.video == playing.video);
        // A card gets another id when the list around it changes, but it is still there.
        let place = match playing.card {
            Some(id) => same().find(|place| place.id == id).or_else(|| same().next()),
            None => same().find(|place| place.rect.expand(1.0).contains(playing.pressed.center())),
        };
        let Some(place) = place else { return self.stop() };
        playing.card = Some(place.id);
        playing.visible = place.visible;
        if let Some(view) = &mut playing.view {
            return view.put(place);
        }
        let (wheel, wheels) = mpsc::channel();
        match view::View::new(&playing.video, place, window, Tell { wheel, ctx: ctx.clone() }, is_test) {
            Ok(view) => (playing.view, playing.wheel) = (Some(view), Some(wheels)),
            Err(problem) => {
                eprintln!("the video opens in the browser: {problem}");
                open_url(ctx, &playing.video.address());
                self.stop();
            }
        }
    }
}

/// The card: which video it is and a button to play it.
pub fn card(video: Video) -> El {
    let is_playing = SHOWN.with_borrow(|shown| shown.as_ref() == Some(&video));
    let color = match video.site {
        Site::YouTube => "bg-[#ff0033]",
        Site::Twitch => "bg-[#9146ff]",
        Site::Kick => "bg-[#1a8f0a]",
    };
    let address = video.address();
    let head = div("flex items-center gap-[6px] h-[24px] px-[6px] text-[12px] text-[#ffffff]")
        .child(div("shrink-0 px-[5px] rounded-[3px] text-[11px]").class(color).text(video.site_name()))
        .child(div("flex-1 min-w-0 truncate cursor-pointer hover:underline").text(video.id.clone()).title(address.clone()).click(move |_, event| open_url(&event.ctx, &address)))
        .when(is_playing, |head| head.child(div("shrink-0 px-[4px] cursor-pointer hover:underline").text(t("close")).click(|app: &mut App, _: &Event| app.videos.stop())));
    let button = div("flex items-center justify-center w-[52px] h-[36px] rounded-[8px]").class(color).child(div("w-[14px] h-[16px]").paint(|painter, rect| {
        painter.add(Shape::convex_polygon(vec![rect.left_top(), rect.right_center(), rect.left_bottom()], Color32::WHITE, Stroke::NONE));
    }));
    // Without a size it is as wide as the text allows.
    let (width, shape) = match video.size {
        Some((width, height)) => (format!("w-[{width}px] max-w-[98%]"), format!("aspect-[{width}/{height}]")),
        None => ("w-[90%] max-w-[1024px]".to_owned(), "aspect-[16/9]".to_owned()),
    };
    let screen = div("flex items-center justify-center w-full rounded-b-[5px] bg-[#000000]").class(&shape).video(video.clone());
    let screen = if is_playing {
        screen
    } else {
        screen.class("cursor-pointer").child(button).click(move |app, event| {
            // Only the main window has room for a web view.
            if event.ctx.viewport_id() == ViewportId::ROOT { app.videos.play(video, event.rect) } else { open_url(&event.ctx, &video.address()) }
        })
    };
    div("flex flex-col m-[5px] rounded-[5px] overflow-hidden bg-[#18181b]").class(&width).child(head).child(screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_names_become_videos() {
        assert_eq!(Video::new(Site::YouTube, "M7lc1UVf-VE").unwrap().address(), "https://www.youtube.com/watch?v=M7lc1UVf-VE");
        for id in ["", "a b", "a?autoplay=1", "../a", "a\"b"] {
            assert_eq!(Video::new(Site::Twitch, id), None, "{id}");
        }
    }

    #[test]
    fn a_page_can_only_turn_the_wheel() {
        let (wheel, wheels) = mpsc::channel();
        let tell = Tell { wheel, ctx: Context::default() };
        for message in ["12.5", "NaN", "inf", "alert(1)", "", "-1e9"] {
            tell.wheel(message);
        }
        assert_eq!(wheels.try_iter().collect::<Vec<_>>(), [12.5, -1000.0]);
    }
}
