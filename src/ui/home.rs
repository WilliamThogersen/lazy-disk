use super::{Palette, Tone, button, drag_region, icon};
use crate::app::{LazyDisk, Place};
use crate::chart::ratio;
use crate::format;
use crate::scan::store;
use crate::volumes::Volume;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, ClickEvent, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled, div, hsla, linear_color_stop,
    linear_gradient, px, relative,
};
use std::path::Path;

const METRIC_W: f32 = 168.0;
const BUTTON_W: f32 = 68.0;
const TEXT_INSET: f32 = 60.0;
const TILE: f32 = 34.0;

pub fn view(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> AnyElement {
    let now = store::now();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (index, place) in app.places.iter().enumerate() {
        if index > 0 {
            rows.push(div().ml(px(TEXT_INSET)).mr(px(12.)).h(px(1.)).bg(Palette::line()).into_any_element());
        }
        rows.push(row(app, index, place, now, cx));
    }
    v_flex()
        .size_full()
        .child(
            drag_region("home-title")
                .h(px(40.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(Palette::muted())
                .child("Lazy Disk"),
        )
        .child(v_flex().id("places").flex_1().min_h_0().overflow_y_scroll().px(px(6.)).pb(px(6.)).children(rows))
        .child(footer(app, cx))
        .into_any_element()
}

fn footer(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> impl IntoElement {
    h_flex()
        .h(px(46.))
        .flex_shrink_0()
        .px(px(18.))
        .gap_3()
        .items_center()
        .border_t_1()
        .border_color(Palette::line())
        .bg(Palette::panel())
        .child(button("scan-folder", "Scan Folder…", Tone::Plain).on_click(cx.listener(|_, _: &ClickEvent, window, cx| LazyDisk::pick_folder(window, cx))))
        .child(div().flex_1().min_w_0().truncate().text_size(px(12.)).text_color(Palette::danger()).child(app.notice.clone().unwrap_or_default()))
}

fn usage_color(volume: &Volume) -> Hsla {
    let used = ratio(volume.used(), volume.total);
    if used > 0.9 {
        hsla(0.01, 0.75, 0.58, 1.0)
    } else if used > 0.75 {
        hsla(0.11, 0.85, 0.58, 1.0)
    } else {
        hsla(0.36, 0.6, 0.52, 1.0)
    }
}

fn short_path(path: &Path) -> String {
    let text = path.display().to_string();
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(|rest| format!("~/{}", rest.display()))) {
        Some(short) => short,
        None => text,
    }
}

fn subtitle(place: &Place, now: u64) -> String {
    let what = match &place.target.volume {
        Some(volume) if volume.startup => "Startup disk".to_string(),
        Some(volume) if volume.removable => "Removable disk".to_string(),
        Some(_) => "Disk".to_string(),
        None => short_path(&place.target.path),
    };
    match &place.saved {
        Some(meta) => format!("{what} · scanned {}", format::ago(meta.scanned_at, now)),
        None => what,
    }
}

fn tile(folder: bool) -> impl IntoElement {
    let (from, to, name) = if folder { (0.57, 0.60, IconName::Folder) } else { (0.62, 0.66, IconName::HardDrive) };
    div()
        .size(px(TILE))
        .flex_shrink_0()
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .bg(linear_gradient(160., linear_color_stop(hsla(from, 0.55, 0.58, 1.0), 0.), linear_color_stop(hsla(to, 0.6, 0.42, 1.0), 1.)))
        .child(icon(name, 17.0, hsla(0.0, 0.0, 1.0, 0.95)))
}

fn metric(place: &Place) -> gpui_kit::Div {
    let column = v_flex().size_full().justify_center().gap(px(6.)).items_end();
    match (&place.target.volume, &place.saved) {
        (Some(volume), _) => {
            let color = usage_color(volume);
            column.child(div().w_full().h(px(5.)).rounded_full().bg(hsla(0.0, 0.0, 0.0, 0.4)).child(div().h_full().w(relative(ratio(volume.used(), volume.total))).rounded_full().bg(color))).child(
                h_flex()
                    .gap_1()
                    .text_size(px(11.5))
                    .child(div().text_color(Palette::ink()).child(format!("{} free", format::size(volume.free))))
                    .child(div().text_color(Palette::faint()).child(format!("of {}", format::size(volume.total)))),
            )
        }
        (None, Some(meta)) => column.child(div().text_size(px(15.)).font_weight(FontWeight::LIGHT).text_color(Palette::ink()).child(format::size(meta.bytes))),
        (None, None) => column,
    }
}

fn row(app: &LazyDisk, index: usize, place: &Place, now: u64, cx: &mut Context<LazyDisk>) -> AnyElement {
    let ready = place.saved.is_some() || app.in_memory(&place.target.path);
    let folder = place.target.volume.is_none();
    let group: SharedString = format!("place-{index}").into();
    let (open, rescan, forget) = (place.target.path.clone(), place.target.path.clone(), place.target.path.clone());
    let action = if ready { button(("view", index), "View", Tone::Primary) } else { button(("scan", index), "Scan", Tone::Plain) };
    h_flex()
        .id(("place", index))
        .group(group.clone())
        .h(px(60.))
        .px(px(12.))
        .gap(px(14.))
        .items_center()
        .rounded(px(8.))
        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.025)))
        .child(tile(folder))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(div().truncate().text_size(px(13.5)).font_weight(FontWeight::MEDIUM).text_color(Palette::ink()).child(place.target.name.clone()))
                .child(div().truncate().text_size(px(11.5)).text_color(Palette::faint()).child(subtitle(place, now))),
        )
        .child(
            div().relative().w(px(METRIC_W)).h_full().flex_shrink_0().child(metric(place).when(ready || folder, |el| el.group_hover(group.clone(), Styled::invisible))).child(
                h_flex()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .gap_1()
                    .items_center()
                    .invisible()
                    .group_hover(group, Styled::visible)
                    .when(ready, |el| {
                        el.child(tool(("rescan", index), IconName::RotateCw, "Scan again").on_click(cx.listener(move |app, _: &ClickEvent, window, cx| app.scan_path(&rescan, window, cx))))
                    })
                    .when(folder, |el| el.child(tool(("forget", index), IconName::X, "Forget").on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.forget(&forget, cx))))),
            ),
        )
        .child(action.w(px(BUTTON_W)).flex_shrink_0().on_click(cx.listener(move |app, _: &ClickEvent, window, cx| app.scan_or_view(&open, window, cx))))
        .into_any_element()
}

fn tool(id: (&'static str, usize), name: IconName, label: &'static str) -> gpui_kit::Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .h(px(26.))
        .px(px(8.))
        .gap_1p5()
        .items_center()
        .rounded(px(6.))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(Palette::muted())
        .hover(|s| s.bg(Palette::raised()).text_color(Palette::ink()))
        .child(icon(name, 12.0, Palette::muted()))
        .child(label)
}
