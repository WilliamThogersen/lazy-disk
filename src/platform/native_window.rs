use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSWindow};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

const TITLE: &str = "Lazy Disk";

pub fn transition(width: f32, height: f32) -> bool {
    let Some(window) = main_window() else {
        return false;
    };
    let fixed = NSSize::new(f64::from(width), f64::from(height));
    window.setContentMinSize(fixed);
    window.setContentMaxSize(fixed);
    let frame = window.frameRectForContentRect(NSRect::new(NSPoint::new(0.0, 0.0), fixed));
    let current = window.frame();
    let target = match window.screen() {
        Some(screen) => inside(anchored(frame.size, current), screen.visibleFrame()),
        None => anchored(frame.size, current),
    };
    window.setFrame_display_animate(target, true, true);
    true
}

fn main_window() -> Option<Retained<NSWindow>> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    let title = NSString::from_str(TITLE);
    app.windows().iter().find(|w| w.title().isEqualToString(&title))
}

fn anchored(size: NSSize, current: NSRect) -> NSRect {
    let mid_x = current.origin.x + current.size.width / 2.0;
    let mid_y = current.origin.y + current.size.height / 2.0;
    NSRect::new(NSPoint::new(mid_x - size.width / 2.0, mid_y - size.height / 2.0), size)
}

fn inside(frame: NSRect, area: NSRect) -> NSRect {
    let right = area.origin.x + area.size.width - frame.size.width;
    let top = area.origin.y + area.size.height - frame.size.height;
    let x = frame.origin.x.min(right).max(area.origin.x);
    let y = frame.origin.y.min(top).max(area.origin.y);
    NSRect::new(NSPoint::new(x, y), frame.size)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    #[test]
    fn grows_around_the_middle() {
        let r = anchored(NSSize::new(1180.0, 800.0), rect(400.0, 300.0, 640.0, 200.0));
        assert!((r.origin.x - 130.0).abs() < 0.01 && r.origin.y.abs() < 0.01);
    }

    #[test]
    fn is_pushed_back_onto_the_screen() {
        let r = inside(rect(1500.0, -100.0, 1180.0, 800.0), rect(0.0, 40.0, 1920.0, 1040.0));
        assert!((r.origin.x - 740.0).abs() < 0.01 && (r.origin.y - 40.0).abs() < 0.01);
    }

    #[test]
    fn larger_than_the_screen_starts_at_its_corner() {
        let r = inside(rect(300.0, 300.0, 1280.0, 832.0), rect(0.0, 0.0, 1000.0, 600.0));
        assert!(r.origin.x.abs() < 0.01 && r.origin.y.abs() < 0.01);
    }
}
