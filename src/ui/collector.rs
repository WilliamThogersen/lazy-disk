use super::drag::Dragged;
use super::legend::hue_color;
use super::{Palette, Tone, button, dot, icon};
use crate::app::{Explore, LazyDisk};
use crate::chart::motion;
use crate::format;
use crate::scan::Id;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _, Styled, div, hsla, px,
};
use std::f32::consts::PI;
use std::time::Duration;

const SHOWN: usize = 5;
const BIN: f32 = 42.0;
const POP: Duration = Duration::from_millis(320);

pub fn view(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> AnyElement {
    let Some(explore) = app.explore() else { return div().into_any_element() };
    let accent = Palette::accent();
    let bar = h_flex()
        .id("collector")
        .h(px(62.))
        .flex_shrink_0()
        .px(px(14.))
        .gap(px(14.))
        .items_center()
        .border_t_1()
        .border_color(Palette::line())
        .bg(Palette::panel())
        .drag_over::<Dragged>(move |style, _, _, _| style.bg(accent.opacity(0.10)))
        .on_drop(cx.listener(|app, item: &Dragged, _, cx| app.collect(item.id, cx)))
        .child(bin(explore.collected.len()));
    if explore.collected.is_empty() {
        return bar.child(empty_hint(app)).into_any_element();
    }
    let mut chips: Vec<AnyElement> = explore.collected.iter().take(SHOWN).map(|&id| collected_chip(explore, id, cx)).collect();
    if explore.collected.len() > SHOWN {
        chips.push(div().text_size(px(12.)).text_color(Palette::muted()).child(format!("+{} more", explore.collected.len() - SHOWN)).into_any_element());
    }
    let busy = explore.trashing;
    bar.child(
        v_flex()
            .flex_shrink_0()
            .child(div().text_size(px(16.)).font_weight(FontWeight::MEDIUM).text_color(Palette::ink()).child(format::size(explore.collected_size())))
            .child(div().text_size(px(11.)).text_color(Palette::faint()).child(format!("{} item{}", explore.collected.len(), if explore.collected.len() == 1 { "" } else { "s" }))),
    )
    .child(h_flex().flex_1().min_w_0().gap_1p5().overflow_hidden().children(chips))
    .child(button("clear", "Clear", Tone::Plain).on_click(cx.listener(|app, _: &ClickEvent, _, cx| app.clear_collected(cx))))
    .child(button("trash", if busy { "Removing…" } else { "Remove…" }, Tone::Danger).on_click(cx.listener(|app, _: &ClickEvent, window, cx| app.trash(window, cx))))
    .into_any_element()
}

fn bin(count: usize) -> impl IntoElement {
    let accent = Palette::accent();
    let filled = count > 0;
    div()
        .id("bin")
        .relative()
        .size(px(BIN))
        .flex_shrink_0()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .border_2()
        .border_color(if filled { Palette::danger().opacity(0.7) } else { hsla(0.0, 0.0, 1.0, 0.12) })
        .bg(if filled { Palette::danger().opacity(0.15) } else { hsla(0.0, 0.0, 0.0, 0.2) })
        .drag_over::<Dragged>(move |style, _, _, _| style.border_color(accent).bg(accent.opacity(0.3)))
        .child(icon(IconName::Trash, 18.0, if filled { Palette::ink() } else { Palette::muted() }))
        .when(filled, |el| {
            el.child(
                div()
                    .absolute()
                    .top(px(-4.))
                    .right(px(-6.))
                    .min_w(px(18.))
                    .h(px(18.))
                    .px(px(5.))
                    .rounded_full()
                    .bg(Palette::danger())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(hsla(0.0, 0.0, 1.0, 1.0))
                    .child(count.to_string()),
            )
        })
        .with_animation(super::eid("bin-pop", u32::try_from(count).unwrap_or(u32::MAX)), Animation::new(POP).with_easing(motion::ease_out), |el, t| {
            let swell = 1.0 + 0.16 * (PI * t).sin();
            el.size(px(BIN * swell))
        })
}

fn empty_hint(app: &LazyDisk) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(div().text_size(px(13.)).text_color(Palette::muted()).child("Drag items here to clean up"))
        .child(div().truncate().text_size(px(11.5)).text_color(Palette::faint()).child(app.notice.clone().unwrap_or_else(|| "From the list or the chart, or right-click a slice".into())))
}

fn collected_chip(explore: &Explore, id: Id, cx: &mut Context<LazyDisk>) -> AnyElement {
    let tree = &explore.tree;
    h_flex()
        .id(super::eid("chip", id))
        .flex_shrink_0()
        .max_w(px(200.))
        .h(px(26.))
        .pl(px(10.))
        .pr(px(4.))
        .gap_1p5()
        .items_center()
        .rounded(px(13.))
        .bg(Palette::raised())
        .child(dot(hue_color(explore, id), 7.0))
        .child(div().min_w_0().truncate().text_size(px(12.)).text_color(Palette::ink()).child(tree.name(id).into_owned()))
        .child(
            div()
                .id(super::eid("unchip", id))
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .hover(|s| s.bg(hsla(0.0, 0.0, 1.0, 0.12)))
                .child(icon(IconName::X, 11.0, Palette::muted()))
                .on_click(cx.listener(move |app, _: &ClickEvent, _, cx| app.toggle_collect(id, cx))),
        )
        .with_animation(super::eid("chip-in", id), Animation::new(POP).with_easing(motion::ease_out), gpui_kit::Styled::opacity)
        .into_any_element()
}
