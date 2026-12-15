pub mod chart;
pub mod collector;
pub mod drag;
pub mod home;
pub mod legend;
pub mod scanning;
pub mod settings;
pub mod topbar;

use gpui_kit::assets::IconName;
use gpui_kit::component::Icon;
use gpui_kit::{Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, SharedString, Stateful, Styled, div, hsla, px, rgb};

pub fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

pub struct Palette;

impl Palette {
    pub fn canvas() -> Hsla {
        hex(0x0029_2A2F)
    }

    pub fn panel() -> Hsla {
        hex(0x0023_2428)
    }

    pub fn raised() -> Hsla {
        hex(0x0036_373D)
    }

    pub fn line() -> Hsla {
        hsla(0.0, 0.0, 1.0, 0.07)
    }

    pub fn ink() -> Hsla {
        hex(0x00EC_ECEE)
    }

    pub fn muted() -> Hsla {
        hex(0x0098_99A0)
    }

    pub fn faint() -> Hsla {
        hex(0x0066_676E)
    }

    pub fn accent() -> Hsla {
        hex(0x0058_7BD8)
    }

    pub fn danger() -> Hsla {
        hex(0x00E0_5A4F)
    }

    pub fn rest() -> Hsla {
        hsla(0.0, 0.0, 0.24, 1.0)
    }

    pub fn more() -> Hsla {
        hsla(0.0, 0.0, 0.44, 1.0)
    }
}

pub fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

pub fn drag_region(id: &'static str) -> Stateful<Div> {
    div().id(id).on_mouse_down(MouseButton::Left, |event, window, _| {
        if event.click_count >= 2 {
            window.titlebar_double_click();
        } else {
            window.start_window_move();
        }
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Primary,
    Danger,
}

pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, tone: Tone) -> Stateful<Div> {
    let (bg, hover, text) = match tone {
        Tone::Plain => (Palette::raised(), hex(0x0042_434A), Palette::ink()),
        Tone::Primary => (Palette::accent(), hex(0x0067_8AE6), hex(0x00FF_FFFF)),
        Tone::Danger => (hex(0x00B8_4038), Palette::danger(), hex(0x00FF_FFFF)),
    };
    div()
        .id(id)
        .h(px(26.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(bg)
        .border_1()
        .border_color(Palette::line())
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

pub fn icon_button(id: impl Into<ElementId>, name: IconName, enabled: bool) -> Stateful<Div> {
    let color = if enabled { Palette::ink() } else { Palette::faint() };
    div().id(id).size(px(26.)).flex().items_center().justify_center().rounded(px(6.)).when_enabled(enabled).child(icon(name, 15.0, color))
}

trait WhenEnabled {
    fn when_enabled(self, enabled: bool) -> Self;
}

impl WhenEnabled for Stateful<Div> {
    fn when_enabled(self, enabled: bool) -> Self {
        if enabled { self.cursor_pointer().hover(|s| s.bg(Palette::raised())) } else { self }
    }
}

pub fn eid(name: &'static str, id: u32) -> ElementId {
    ElementId::NamedInteger(name.into(), u64::from(id))
}

pub fn dot(color: Hsla, size: f32) -> impl IntoElement {
    div().size(px(size)).flex_shrink_0().rounded_full().bg(color)
}
