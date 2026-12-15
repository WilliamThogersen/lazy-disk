use super::{Palette, drag_region, icon, icon_button};
use crate::app::LazyDisk;
use crate::format;
use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled, div, px};

const TRAFFIC_LIGHTS: f32 = 78.0;

pub fn view(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> AnyElement {
    let Some(explore) = app.explore() else { return div().into_any_element() };
    let (can_back, can_forward) = (explore.can_back(), explore.can_forward());
    let crumbs = explore.crumbs();
    let last = crumbs.len().saturating_sub(1);
    let mut trail = vec![crumb("crumb-home", "Disks and Folders", false, cx.listener(|app, _: &ClickEvent, _, cx| app.go_home(cx))).into_any_element()];
    for (index, id) in crumbs.into_iter().enumerate() {
        trail.push(icon(IconName::ChevronRight, 11.0, Palette::faint()).into_any_element());
        let name = explore.tree.name(id).into_owned();
        trail.push(crumb(super::eid("crumb", id), name, index == last, cx.listener(move |app, _: &ClickEvent, _, cx| app.open(id, cx))).into_any_element());
    }
    let stats = format!("{} items · scanned {}", format::count(explore.stats.items), format::ago(explore.stats.scanned_at, crate::scan::store::now()));
    drag_region("topbar")
        .h(px(44.))
        .flex_shrink_0()
        .w_full()
        .pl(px(TRAFFIC_LIGHTS))
        .pr(px(14.))
        .flex()
        .items_center()
        .gap_1()
        .child(icon_button("back", IconName::ChevronLeft, can_back).when(can_back, |el| el.on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.back(cx)))))
        .child(icon_button("forward", IconName::ChevronRight, can_forward).when(can_forward, |el| el.on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.forward(cx)))))
        .child(h_flex().ml(px(8.)).gap_1().items_center().flex_1().min_w_0().overflow_hidden().children(trail))
        .child(div().text_size(px(11.5)).text_color(Palette::faint()).child(stats))
        .child(icon_button("rescan", IconName::RotateCw, true).ml(px(6.)).on_click(cx.listener(|app, _: &ClickEvent, window, cx| app.rescan(window, cx))))
        .into_any_element()
}

fn crumb(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<gpui_kit::SharedString>,
    current: bool,
    listener: impl Fn(&ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .flex_shrink_0()
        .text_size(px(12.5))
        .text_color(if current { Palette::ink() } else { Palette::muted() })
        .when(current, |el| el.bg(Palette::raised()).font_weight(FontWeight::MEDIUM))
        .when(!current, |el| el.cursor_pointer().hover(|s| s.bg(Palette::raised()).text_color(Palette::ink())))
        .child(label.into())
        .on_click(listener)
}
