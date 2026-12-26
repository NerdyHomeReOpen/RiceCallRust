//! What the pictures of `--film` need from macOS: the window as it is on the screen, with the web view, and a mouse that belongs to nobody.
//!
//! `CGWindowListCreateImage` is deprecated, but what replaces it asks for permission even for the program's own windows.

#![allow(deprecated)]

use std::path::Path;

use eframe::egui::Pos2;
use objc2::{MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWindow};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGDataProvider, CGEvent, CGImage, CGScrollEventUnit, CGWindowImageOption, CGWindowListCreateImage, CGWindowListOption,
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

fn window(frame: &eframe::Frame) -> Option<(Retained<NSView>, Retained<NSWindow>)> {
    MainThreadMarker::new()?;
    let RawWindowHandle::AppKit(handle) = frame.window_handle().ok()?.as_raw() else { return None };
    // SAFETY: eframe gives the view of its window, and this is the main thread.
    let view: Retained<NSView> = unsafe { Retained::retain(handle.ns_view.as_ptr().cast()) }?;
    let window = view.window()?;
    Some((view, window))
}

/// Saves the window with everything the system draws in it.
pub fn picture(frame: &eframe::Frame, path: &Path) {
    let picture = window(frame).and_then(|(_, window)| {
        let image = CGWindowListCreateImage(
            CGRect::new(CGPoint::new(f64::INFINITY, f64::INFINITY), CGSize::ZERO),
            CGWindowListOption::OptionIncludingWindow,
            window.windowNumber() as u32,
            CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
        )?;
        let (width, height, row) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)), CGImage::bytes_per_row(Some(&image)));
        let bytes = CGDataProvider::data(CGImage::data_provider(Some(&image)).as_deref())?.to_vec();
        // Blue, green, red, alpha, with something at the end of each row.
        let pixels = bytes.chunks(row).take(height).flat_map(|row| row[..width * 4].as_chunks::<4>().0).flat_map(|[b, g, r, _]| [*r, *g, *b]).collect();
        image::RgbImage::from_raw(width as u32, height as u32, pixels)
    });
    match picture.map(|picture| picture.save(path)) {
        Some(Ok(())) => println!("{}", path.display()),
        problem => eprintln!("{}: {problem:?}", path.display()),
    }
}

/// Clicks there, or turns the wheel, and tells which view of the window it reached.
pub fn mouse(frame: &eframe::Frame, at: Pos2, wheel: Option<i32>) {
    let Some((view, window)) = window(frame) else { return };
    let point = view.convertPoint_toView(CGPoint::new(at.x.into(), at.y.into()), None);
    let parent = unsafe { view.superview() };
    let hit = view.hitTest(parent.map_or(point, |parent| parent.convertPoint_fromView(point, None)));
    let Some(hit) = hit else { return println!("the mouse at {at:?} reaches nothing") };
    println!("the mouse at {at:?} reaches {}", hit.class().name().to_string_lossy());
    if let Some(lines) = wheel {
        let Some(event) = CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, -lines, 0, 0) else { return };
        // An event without a window counts from the corner of the screen, and views take that for the corner of their window.
        CGEvent::set_location(Some(&event), CGPoint::ZERO);
        let top = NSEvent::eventWithCGEvent(&event).map_or(0.0, |event| event.locationInWindow().y);
        CGEvent::set_location(Some(&event), CGPoint::new(point.x, top - point.y));
        if let Some(event) = NSEvent::eventWithCGEvent(&event) {
            hit.scrollWheel(&event);
        }
        return;
    }
    for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            point,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        );
        if let Some(event) = event {
            window.sendEvent(&event);
        }
    }
}
