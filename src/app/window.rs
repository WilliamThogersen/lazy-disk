use gpui_kit::{Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, point, px};

pub fn options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Lazy Disk".into()), appears_transparent: true, traffic_light_position: Some(point(px(16.), px(14.))) }),
        is_resizable: false,
        ..Default::default()
    }
}

fn clamp(start: Pixels, length: Pixels, area_start: Pixels, area_length: Pixels) -> Pixels {
    let end = area_start + area_length - length;
    if end < area_start { area_start } else { start.clamp(area_start, end) }
}

pub fn around(current: Bounds<Pixels>, target: Size<Pixels>, area: Option<Bounds<Pixels>>) -> Bounds<Pixels> {
    let center = current.center();
    let origin = point(center.x - target.width / 2.0, center.y - target.height / 2.0);
    let Some(area) = area else { return Bounds { origin, size: target } };
    let x = clamp(origin.x, target.width, area.origin.x, area.size.width);
    let y = clamp(origin.y, target.height, area.origin.y, area.size.height);
    Bounds { origin: point(x, y), size: target }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::size;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) }
    }

    #[test]
    fn grows_around_the_center() {
        let placed = around(rect(400.0, 300.0, 640.0, 200.0), size(px(1180.0), px(800.0)), Some(rect(0.0, 0.0, 2000.0, 1400.0)));
        assert_eq!(placed, rect(130.0, 0.0, 1180.0, 800.0));
    }

    #[test]
    fn stays_on_the_screen() {
        let placed = around(rect(1300.0, 1100.0, 640.0, 200.0), size(px(1180.0), px(800.0)), Some(rect(0.0, 25.0, 1728.0, 1092.0)));
        assert_eq!(placed, rect(548.0, 317.0, 1180.0, 800.0));
    }

    #[test]
    fn keeps_the_top_left_when_too_big() {
        let placed = around(rect(100.0, 100.0, 640.0, 200.0), size(px(1180.0), px(800.0)), Some(rect(0.0, 25.0, 1000.0, 600.0)));
        assert_eq!(placed.origin, point(px(0.0), px(25.0)));
    }
}
