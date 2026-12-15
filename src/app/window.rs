use gpui_kit::{Bounds, Pixels, TitlebarOptions, WindowBounds, WindowOptions, point, px};

pub fn options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Lazy Disk".into()), appears_transparent: true, traffic_light_position: Some(point(px(16.), px(14.))) }),
        is_resizable: false,
        ..Default::default()
    }
}
