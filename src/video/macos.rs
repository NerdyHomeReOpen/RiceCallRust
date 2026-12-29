//! The web view in a window of macOS. It lies in a frame that cuts off what the lists around the card cut off,
//! and that has holes where the App draws something over it, like menus.

use std::{cell::Cell, ffi::c_void, ptr::NonNull};

use eframe::egui::{self, Rect};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::NSView;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGMutablePath;
use objc2_quartz_core::{CAShapeLayer, CATransaction, kCAFillRuleEvenOdd};
use wry::{
    WebView, WebViewBuilder, WebViewExtMacOS,
    raw_window_handle::{AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle},
};

use super::{Place, Tell, Video, page};

define_class!(
    // SAFETY: NSView has no rules for subclasses that this one breaks, and it has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Cell<bool>]
    struct Frame;

    impl Frame {
        /// While a menu is open the mouse belongs to the App, so that a click on the video closes the menu.
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, point: CGPoint) -> *mut NSView {
            if self.ivars().get() { std::ptr::null_mut() } else { unsafe { msg_send![super(self), hitTest: point] } }
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl HasWindowHandle for Frame {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = AppKitWindowHandle::new(NonNull::from(self).cast::<c_void>());
        // SAFETY: the view lives as long as the borrow.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(handle)) })
    }
}

pub struct View {
    web: WebView,
    frame: Retained<Frame>,
    place: Option<Place>,
}

/// Runs in each page and frame of a test: once per second it tells what the video does, or what the page says instead.
const REPORT: &str = r#"
setInterval(() => {
    const video = document.querySelector('video');
    const text = (document.body?.innerText ?? '').replace(/\s+/g, ' ').trim().slice(0, 160);
    const state = video ? `${video.paused ? 'paused' : 'plays'} at ${video.currentTime.toFixed(1)} s, ${video.videoWidth}x${video.videoHeight}` : 'no video';
    const page = `${innerWidth}x${innerHeight} ${document.visibilityState}`;
    if (location.hostname !== 'localhost') window.webkit.messageHandlers.ipc.postMessage(`report ${location.hostname}: ${state}, page ${page}: ${text}`);
}, 1000);
"#;

impl View {
    pub fn new(video: &Video, place: &Place, window: &impl HasWindowHandle, tell: Tell, is_test: bool) -> Result<Self, String> {
        let main = MainThreadMarker::new().ok_or("not on the main thread")?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().map_err(|error| error.to_string())?.as_raw() else { return Err("no window".to_owned()) };
        // SAFETY: eframe gives the view of its window, and this is the main thread.
        let parent: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let frame = Frame::alloc(main).set_ivars(Cell::new(false));
        let frame: Retained<Frame> = unsafe { msg_send![super(frame), initWithFrame: CGRect::ZERO] };
        frame.setWantsLayer(true);
        frame.setClipsToBounds(true);
        parent.addSubview(&frame);

        let mut builder = page::show(WebViewBuilder::new(), video, tell)?;
        if is_test {
            builder = builder.with_initialization_script_for_main_only(REPORT, false);
        }
        let web = builder.build_as_child(&*frame).map_err(|error| error.to_string())?;
        if is_test {
            // Not public functions, and only used for tests: no sound, and it plays also when nobody can see the window.
            const AUDIO: usize = 1;
            let web = web.webview();
            let _: () = unsafe { msg_send![&web, _setPageMuted: AUDIO] };
            let _: () = unsafe { msg_send![&web, _setWindowOcclusionDetectionEnabled: false] };
            // It looks again whether it can be seen.
            web.setHidden(true);
            web.setHidden(false);
        }
        let mut view = Self { web, frame, place: None };
        view.put(place);
        Ok(view)
    }

    pub fn put(&mut self, place: &Place) {
        if self.place.as_ref() == Some(place) {
            return;
        }
        let visible = if place.visible.is_positive() { place.visible } else { Rect::from_min_size(place.rect.min, egui::Vec2::ZERO) };
        self.frame.setFrame(rect(visible, egui::Pos2::ZERO));
        self.web.webview().setFrame(rect(place.rect, visible.min));

        let holes: Vec<CGRect> = place.covers.iter().map(|(cover, _)| rect(*cover, visible.min)).collect();
        // SAFETY: the paths and layers are made and used here, on the main thread.
        let mask = (!holes.is_empty()).then(|| unsafe {
            let path = CGMutablePath::new();
            CGMutablePath::add_rect(Some(&path), std::ptr::null(), rect(visible, visible.min));
            for (hole, (_, radius)) in holes.iter().zip(&place.covers) {
                let radius = f64::from(*radius).min(hole.size.width / 2.0).min(hole.size.height / 2.0);
                CGMutablePath::add_rounded_rect(Some(&path), std::ptr::null(), *hole, radius, radius);
            }
            let mask = CAShapeLayer::new();
            mask.setFillRule(kCAFillRuleEvenOdd);
            mask.setPath(Some(&path));
            mask
        });
        if let Some(layer) = self.frame.layer() {
            CATransaction::begin();
            CATransaction::setDisableActions(true);
            // SAFETY: a new layer without another parent.
            unsafe { layer.setMask(mask.as_deref().map(|mask| &**mask)) };
            CATransaction::commit();
        }
        self.frame.ivars().set(!holes.is_empty());
        self.place = Some(place.clone());
    }
}

impl Drop for View {
    fn drop(&mut self) {
        let _ = self.web.focus_parent();
        self.frame.removeFromSuperview();
    }
}

fn rect(rect: Rect, origin: egui::Pos2) -> CGRect {
    let (min, size) = (rect.min - origin, rect.size());
    CGRect::new(CGPoint::new(min.x.into(), min.y.into()), CGSize::new(size.x.into(), size.y.into()))
}
