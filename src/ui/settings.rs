use super::{Palette, Tone, button, drag_region};
use crate::format;
use crate::platform;
use crate::scan::store;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{AnyElement, ClickEvent, Context, FontWeight, IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled, Window, div, hsla, px};

pub const WIDTH: f32 = 460.0;
pub const HEIGHT: f32 = 214.0;

pub struct Settings {
    access: bool,
    cache: (usize, u64),
}

impl Settings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_window_activation(window, |settings, _, cx| {
            settings.refresh();
            cx.notify();
        })
        .detach();
        let mut settings = Self { access: false, cache: (0, 0) };
        settings.refresh();
        settings
    }

    fn refresh(&mut self) {
        self.access = platform::has_full_disk_access();
        self.cache = store::dir().map_or((0, 0), |dir| store::usage(&dir));
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        if let Some(dir) = store::dir() {
            store::clear(&dir);
        }
        self.refresh();
        cx.notify();
    }
}

fn section(title: &'static str, detail: SharedString, status: Option<bool>, action: AnyElement) -> impl IntoElement {
    let title_row = h_flex().gap_2().items_center().child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(Palette::ink()).child(title));
    let title_row = match status {
        Some(on) => title_row.child(super::dot(if on { hsla(0.36, 0.6, 0.52, 1.0) } else { hsla(0.11, 0.85, 0.58, 1.0) }, 7.0)),
        None => title_row,
    };
    h_flex()
        .px(px(18.))
        .py(px(14.))
        .gap_4()
        .items_center()
        .child(v_flex().flex_1().min_w_0().gap(px(3.)).child(title_row).child(div().text_size(px(11.5)).text_color(Palette::faint()).child(detail)))
        .child(action)
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let access_detail: SharedString = if self.access { "Granted. Every folder can be measured.".into() } else { "Not granted. Protected folders count as hidden space.".into() };
        let (count, bytes) = self.cache;
        let cache_detail: SharedString = format!("{count} saved scan{}, {}", if count == 1 { "" } else { "s" }, format::size(bytes)).into();
        v_flex()
            .size_full()
            .bg(Palette::canvas())
            .text_color(Palette::ink())
            .child(
                drag_region("settings-title")
                    .h(px(40.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(Palette::muted())
                    .child("Settings"),
            )
            .child(
                v_flex()
                    .mx(px(14.))
                    .rounded(px(10.))
                    .bg(Palette::panel())
                    .border_1()
                    .border_color(Palette::line())
                    .child(section(
                        "Full Disk Access",
                        access_detail,
                        Some(self.access),
                        button("open-access", "Open Settings", Tone::Plain).on_click(|_: &ClickEvent, _, _| platform::open_full_disk_access()).into_any_element(),
                    ))
                    .child(div().mx(px(18.)).h(px(1.)).bg(Palette::line()))
                    .child(section(
                        "Saved scans",
                        cache_detail,
                        None,
                        button("clear-cache", "Clear", Tone::Plain).on_click(cx.listener(|settings, _: &ClickEvent, _, cx| settings.clear(cx))).into_any_element(),
                    )),
            )
    }
}
