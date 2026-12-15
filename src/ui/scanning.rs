use super::{Palette, Tone, button, drag_region};
use crate::app::{LazyDisk, Scanning};
use crate::chart::{motion, ratio};
use crate::format;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, Bounds, ClickEvent, Context, FontWeight, IntoElement, ParentElement as _, Pixels, StatefulInteractiveElement as _, Styled, Window, canvas, div, hsla, px,
};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

const SPINNER: f32 = 124.0;
const BAND: f32 = 10.0;
const RADII: [f32; 3] = [37.0, 47.5, 57.0];
const SPEEDS: [f32; 3] = [0.55, -0.35, 0.22];
const SHARES: [&[f32]; 3] = [&[0.38, 0.27, 0.2, 0.15], &[0.24, 0.19, 0.16, 0.14, 0.12, 0.09], &[0.17, 0.15, 0.13, 0.12, 0.11, 0.09, 0.08, 0.06]];
const TRACK: f32 = 61.5;
const FADE_IN: Duration = Duration::from_millis(420);

pub fn view(scanning: &Scanning, cx: &mut Context<LazyDisk>) -> AnyElement {
    let shown = scanning.shown();
    let (bytes, files, dirs) = (shown.bytes, shown.files, shown.dirs);
    let elapsed = shown.at.duration_since(scanning.started).as_secs_f64();
    let share = scanning.target.volume.as_ref().map(|v| ratio(bytes, v.used()).min(0.99));
    let started = scanning.started;
    let center = if scanning.opening { String::new() } else { format::size(bytes) };
    let details = if scanning.opening { opening_details() } else { scan_details(files, dirs, elapsed) };
    v_flex()
        .size_full()
        .child(drag_region("scan-title").h(px(40.)).flex_shrink_0().w_full())
        .child(
            h_flex()
                .flex_1()
                .pl(px(34.))
                .pr(px(24.))
                .pb(px(14.))
                .gap(px(30.))
                .items_center()
                .child(spinner(started, share, &center))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(14.))
                        .child(
                            v_flex()
                                .gap(px(2.))
                                .child(div().text_size(px(11.)).font_weight(FontWeight::MEDIUM).text_color(Palette::faint()).child(heading(scanning.opening, share)))
                                .child(div().truncate().text_size(px(18.)).font_weight(FontWeight::MEDIUM).text_color(Palette::ink()).child(scanning.target.name.clone())),
                        )
                        .child(details),
                )
                .child(button("cancel", "Cancel", Tone::Plain).flex_shrink_0().on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.cancel_scan(cx)))),
        )
        .with_animation("scan-in", Animation::new(FADE_IN).with_easing(motion::ease_out), Styled::opacity)
        .into_any_element()
}

fn spinner(started: Instant, share: Option<f32>, center: &str) -> impl IntoElement {
    let (number, unit) = center.split_once(' ').map_or((center.to_string(), String::new()), |(n, u)| (n.to_string(), u.to_string()));
    div().relative().size(px(SPINNER)).flex_shrink_0().child(canvas(|_, _, _| (), move |bounds, (), window, _| paint_spinner(bounds, started, share, window)).size_full()).child(
        v_flex()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .items_center()
            .justify_center()
            .child(div().text_size(px(17.)).font_weight(FontWeight::LIGHT).text_color(Palette::ink()).child(number))
            .child(div().text_size(px(10.)).text_color(Palette::muted()).child(unit)),
    )
}

fn heading(opening: bool, share: Option<f32>) -> String {
    match (opening, share) {
        (true, _) => "OPENING".into(),
        (false, Some(share)) => format!("SCANNING · {:.0}% OF USED SPACE", share * 100.0),
        (false, None) => "SCANNING".into(),
    }
}

fn stat(value: String, label: &'static str) -> impl IntoElement {
    v_flex().gap(px(1.)).child(div().text_size(px(14.)).text_color(Palette::ink()).child(value)).child(div().text_size(px(10.5)).text_color(Palette::faint()).child(label))
}

fn scan_details(files: u64, dirs: u64, elapsed: f64) -> AnyElement {
    let rate = if elapsed > 0.2 { format!("{}/s", format::short(per_second(files, elapsed))) } else { "-".into() };
    h_flex()
        .gap(px(18.))
        .child(stat(format::short(files), "items"))
        .child(stat(format::short(dirs), "folders"))
        .child(stat(rate, "speed"))
        .child(stat(format::seconds(elapsed), "elapsed"))
        .into_any_element()
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss, reason = "a display rate, rounded and never negative")]
fn per_second(count: u64, seconds: f64) -> u64 {
    (count as f64 / seconds).round() as u64
}

fn opening_details() -> AnyElement {
    div().text_size(px(12.5)).text_color(Palette::faint()).child("Loading the saved scan").into_any_element()
}

fn paint_spinner(bounds: Bounds<Pixels>, started: Instant, share: Option<f32>, window: &mut Window) {
    let seconds = started.elapsed().as_secs_f32();
    let grow = motion::ease_out((seconds / 0.9).min(1.0));
    let (w, h) = (bounds.size.width / px(1.0), bounds.size.height / px(1.0));
    let (x, y) = (bounds.origin.x / px(1.0) + w / 2.0, bounds.origin.y / px(1.0) + h / 2.0);
    for (ring, ((radius, speed), shares)) in RADII.iter().zip(SPEEDS).zip(SHARES).enumerate() {
        let depth = f32::from(u8::try_from(ring).unwrap_or(0));
        let turn = seconds * speed * TAU;
        let mut start = 0.0;
        for piece in shares {
            let span = piece * TAU * grow;
            let hue = (0.30 + (start / TAU) * 0.92 + depth * 0.03).rem_euclid(1.0);
            let color = hsla(hue, 0.7, 0.6 + 0.045 * depth, 1.0);
            if let Some(path) = super::chart::annulus(x, y, (radius - BAND / 2.0, radius + BAND / 2.0), turn + start, turn + start + span) {
                window.paint_path(path, color);
            }
            start += span;
        }
    }
    if let Some(path) = super::chart::disc(x, y, RADII[0] - BAND / 2.0 - 1.0) {
        window.paint_path(path, hsla(0.0, 0.0, 0.14, 1.0));
    }
    if let Some(share) = share {
        for (to, color) in [(TAU, hsla(0.0, 0.0, 1.0, 0.07)), (TAU * share.max(0.005), Palette::accent())] {
            if let Some(path) = super::chart::annulus(x, y, (TRACK - 1.5, TRACK + 1.5), 0.0, to) {
                window.paint_path(path, color);
            }
        }
    }
    window.request_animation_frame();
}
