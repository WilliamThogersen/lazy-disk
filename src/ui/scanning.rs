use super::{Palette, Tone, button, drag_region};
use crate::app::{LazyDisk, Scanning};
use crate::chart::ratio;
use crate::format;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Bounds, ClickEvent, Context, FontWeight, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels, StatefulInteractiveElement as _, Styled, Window, canvas, div, hsla, point, px,
};
use std::f32::consts::TAU;
use std::sync::atomic::Ordering;
use std::time::Instant;

const SPINNER: f32 = 76.0;
const STROKE: f32 = 4.0;
const TURN_SECONDS: f32 = 1.1;

pub fn view(scanning: &Scanning, cx: &mut Context<LazyDisk>) -> AnyElement {
    let progress = &scanning.progress;
    let bytes = progress.bytes.load(Ordering::Relaxed);
    let files = progress.files.load(Ordering::Relaxed);
    let dirs = progress.dirs.load(Ordering::Relaxed);
    let elapsed = scanning.started.elapsed().as_secs_f64();
    let share = scanning.target.volume.as_ref().map(|v| ratio(bytes, v.used()).min(0.99));
    let started = scanning.started;
    let verb = if scanning.opening { "Opening" } else { "Scanning" };
    let numbers = if scanning.opening {
        v_flex().child(div().text_size(px(13.)).text_color(Palette::faint()).child("Loading the saved scan"))
    } else {
        v_flex()
            .child(div().text_size(px(32.)).font_weight(FontWeight::LIGHT).text_color(Palette::ink()).child(format::size(bytes)))
            .child(div().text_size(px(12.)).text_color(Palette::faint()).child(format!("{} items · {} folders · {}", format::count(files), format::count(dirs), format::seconds(elapsed))))
    };
    v_flex()
        .size_full()
        .child(drag_region("scan-title").h(px(40.)).flex_shrink_0().w_full())
        .child(
            h_flex()
                .flex_1()
                .px(px(36.))
                .gap(px(28.))
                .items_center()
                .child(canvas(|_, _, _| (), move |bounds, (), window, _| paint_spinner(bounds, started, share, window)).size(px(SPINNER)).flex_shrink_0())
                .child(v_flex().flex_1().min_w_0().gap_1().child(div().text_size(px(13.)).text_color(Palette::muted()).child(format!("{verb} {}", scanning.target.name))).child(numbers))
                .child(button("cancel", "Cancel", Tone::Plain).on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.cancel_scan(cx)))),
        )
        .into_any_element()
}

fn ring(bounds: Bounds<Pixels>, from: f32, to: f32, color: Hsla, window: &mut Window) {
    let (w, h) = (bounds.size.width / px(1.0), bounds.size.height / px(1.0));
    let (cx, cy) = (bounds.origin.x / px(1.0) + w / 2.0, bounds.origin.y / px(1.0) + h / 2.0);
    let radius = w.min(h) / 2.0 - STROKE;
    let at = |angle: f32| point(px(cx + radius * angle.sin()), px(cy - radius * angle.cos()));
    let steps = 48u8;
    let mut builder = PathBuilder::stroke(px(STROKE));
    builder.move_to(at(from));
    for index in 1..=steps {
        builder.line_to(at(from + (to - from) * f32::from(index) / f32::from(steps)));
    }
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

fn paint_spinner(bounds: Bounds<Pixels>, started: Instant, share: Option<f32>, window: &mut Window) {
    let seconds = started.elapsed().as_secs_f32();
    ring(bounds, 0.0, TAU, hsla(0.0, 0.0, 1.0, 0.07), window);
    if let Some(share) = share {
        ring(bounds, 0.0, TAU * share.max(0.01), Palette::accent().opacity(0.45), window);
    }
    let turn = (seconds / TURN_SECONDS).fract() * TAU;
    let length = TAU * (0.18 + 0.12 * (seconds * 2.2).sin().abs());
    ring(bounds, turn, turn + length, Palette::accent(), window);
    window.request_animation_frame();
}
