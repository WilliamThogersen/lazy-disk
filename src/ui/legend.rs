use super::{Palette, dot, icon};
use crate::app::{Explore, LazyDisk};
use crate::format;
use crate::scan::{Id, ROOT};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, ClickEvent, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled,
    div, hsla, px,
};

const MAX_ROWS: usize = 30;
const FADE: std::time::Duration = std::time::Duration::from_millis(200);
const ROW_H: f32 = 22.0;

pub fn hue_color(explore: &Explore, id: Id) -> Hsla {
    if id == explore.root {
        return if id == ROOT { Palette::ink() } else { hsla(explore.layout().root_hue, 0.75, 0.66, 1.0) };
    }
    explore.layout().find(id).map_or(Palette::faint(), |s| hsla(s.hue, if s.file { 0.42 } else { 0.78 }, 0.64, 1.0))
}

pub fn view(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> AnyElement {
    let Some(explore) = app.explore() else { return div().into_any_element() };
    let focus = explore.focus();
    let tree = &explore.tree;
    let node = tree.node(focus);
    let mut rows: Vec<AnyElement> = Vec::new();
    let mut shown = 0u64;
    for &child in tree.children(focus).iter().take(MAX_ROWS) {
        let size = tree.node(child).size;
        if size == 0 {
            break;
        }
        shown += size;
        rows.push(row(explore, child, cx));
    }
    let rest = node.size.saturating_sub(shown);
    if rest > 0 && node.is_dir() {
        rows.push(plain_row("rest", Palette::rest(), "smaller objects…", rest, Palette::faint()));
    }
    let mut extra: Vec<AnyElement> = Vec::new();
    if focus == explore.root {
        if let Some(hidden) = explore.hidden() {
            extra.push(plain_row("hidden", hsla(0.78, 0.35, 0.45, 1.0), "hidden space…", hidden, hsla(0.80, 0.45, 0.68, 1.0)));
        }
        if let Some(free) = explore.free() {
            extra.push(plain_row("free", hsla(0.0, 0.0, 0.85, 1.0), "free space", free, Palette::muted()));
        }
    }
    v_flex()
        .w(px(360.))
        .flex_1()
        .min_h_0()
        .flex_shrink_0()
        .pt(px(16.))
        .pr(px(22.))
        .pl(px(6.))
        .child(header(explore, focus))
        .child(div().h(px(8.)))
        .child(
            v_flex()
                .id("legend-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(rows)
                .when(!extra.is_empty(), |el| el.child(div().my(px(8.)).h(px(1.)).bg(Palette::line())).children(extra))
                .with_animation(super::eid("legend", focus), Animation::new(FADE).with_easing(crate::chart::motion::ease_out), |el, t| el.opacity(0.25 + 0.75 * t)),
        )
        .into_any_element()
}

fn header(explore: &Explore, focus: Id) -> impl IntoElement {
    let tree = &explore.tree;
    let path = tree.path(focus).display().to_string();
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(dot(hue_color(explore, focus), 11.0))
                .child(div().flex_1().min_w_0().truncate().text_size(px(19.)).text_color(Palette::ink()).child(tree.name(focus).into_owned()))
                .child(div().text_size(px(19.)).font_weight(FontWeight::LIGHT).text_color(Palette::ink()).child(format::size(tree.node(focus).size))),
        )
        .child(div().pl(px(19.)).truncate().text_size(px(11.)).text_color(Palette::faint()).child(path))
}

fn row(explore: &Explore, id: Id, cx: &mut Context<LazyDisk>) -> AnyElement {
    let tree = &explore.tree;
    let node = tree.node(id);
    let collected = explore.is_collected(id);
    let highlighted = explore.highlight == Some(id);
    let name_color = if collected { Palette::faint() } else { Palette::ink() };
    let group: SharedString = format!("row-{id}").into();
    h_flex()
        .id(super::eid("row", id))
        .group(group.clone())
        .h(px(ROW_H))
        .px(px(6.))
        .gap_2()
        .rounded(px(5.))
        .items_center()
        .when(highlighted, |el| el.bg(Palette::raised()))
        .when(node.is_dir(), Styled::cursor_pointer)
        .on_hover(cx.listener(move |app, hovered: &bool, _, cx| app.legend_hover(id, *hovered, cx)))
        .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.open(id, cx)))
        .on_drag(super::drag::Dragged { id, name: tree.name(id).into_owned(), size: node.size, color: hue_color(explore, id) }, super::drag::chip)
        .child(dot(hue_color(explore, id), 7.0))
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).text_color(name_color).when(collected, Styled::line_through).child(tree.name(id).into_owned()))
        .child(
            h_flex()
                .gap_1()
                .invisible()
                .group_hover(group, Styled::visible)
                .child(action(
                    super::eid("reveal", id),
                    IconName::FolderSearch,
                    cx.listener(move |app, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        app.reveal(id);
                    }),
                ))
                .child(action(
                    super::eid("collect", id),
                    if collected { IconName::Minus } else { IconName::Plus },
                    cx.listener(move |app, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        app.toggle_collect(id, cx);
                    }),
                )),
        )
        .child(div().text_size(px(13.)).text_color(name_color).child(format::size(node.size)))
        .into_any_element()
}

fn action(id: gpui_kit::ElementId, name: IconName, listener: impl Fn(&ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static) -> impl IntoElement {
    div()
        .id(id)
        .size(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .cursor_pointer()
        .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.12)))
        .child(icon(name, 12.0, Palette::muted()))
        .on_click(listener)
}

fn plain_row(id: &'static str, color: Hsla, label: &'static str, size: u64, text: Hsla) -> AnyElement {
    h_flex()
        .id(id)
        .h(px(ROW_H))
        .px(px(6.))
        .gap_2()
        .items_center()
        .child(dot(color, 7.0))
        .child(div().flex_1().text_size(px(13.)).text_color(text).child(label))
        .child(div().text_size(px(13.)).text_color(text).child(format::size(size)))
        .into_any_element()
}
