use super::{Palette, dot};
use crate::format;
use crate::scan::Id;
use gpui_kit::component::h_flex;
use gpui_kit::{App, AppContext as _, BoxShadow, Context, Entity, FontWeight, Hsla, IntoElement, ParentElement as _, Pixels, Point, Render, Styled, Window, div, hsla, point, px};

#[derive(Clone)]
pub struct Dragged {
    pub id: Id,
    pub name: String,
    pub size: u64,
    pub color: Hsla,
}

pub struct Chip(Dragged);

pub fn chip(item: &Dragged, _: Point<Pixels>, _: &mut Window, cx: &mut App) -> Entity<Chip> {
    cx.new(|_| Chip(item.clone()))
}

impl Render for Chip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let shadow = BoxShadow { color: hsla(0.0, 0.0, 0.0, 0.45), offset: point(px(0.), px(6.)), blur_radius: px(18.), spread_radius: px(0.), inset: false };
        h_flex()
            .max_w(px(280.))
            .h(px(30.))
            .px(px(12.))
            .gap_2()
            .items_center()
            .rounded(px(15.))
            .bg(Palette::raised())
            .border_1()
            .border_color(Palette::line())
            .shadow(vec![shadow])
            .opacity(0.96)
            .child(dot(self.0.color, 8.0))
            .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(Palette::ink()).child(self.0.name.clone()))
            .child(div().text_size(px(12.)).text_color(Palette::muted()).child(format::size(self.0.size)))
    }
}
