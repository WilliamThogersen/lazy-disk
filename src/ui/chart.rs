use super::Palette;
use crate::app::LazyDisk;
use crate::chart::motion::{self, Motion, Placed};
use crate::chart::{Layout, Piece, Rings, Segment, angle_of};
use crate::format;
use crate::scan::Id;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, Bounds, ClickEvent, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _, Path,
    PathBuilder, Pixels, Point, StatefulInteractiveElement as _, Styled, Window, canvas, div, hsla, point, px,
};
use std::cell::{Cell, RefCell};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

const MARGIN: f32 = 18.0;
const MAX_STEP: f32 = PI / 10.0;
const GAP: f32 = 0.5;
const LABEL_FADE: Duration = Duration::from_millis(380);

type Painted = (Bounds<Pixels>, Vec<Option<Path>>);

pub struct Chart {
    pub layout: Layout,
    motion: Motion,
    started: Cell<Option<Instant>>,
    bounds: Cell<Option<Bounds<Pixels>>>,
    paths: RefCell<Option<Painted>>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    Center,
    Segment(Segment),
}

#[derive(Clone)]
pub struct Marks {
    pub hover: Option<(Id, Piece)>,
    pub previous: Option<(Id, Piece)>,
    pub hover_at: Instant,
    pub highlight: Option<Id>,
    pub collected: Vec<Id>,
}

impl Marks {
    fn mix(&self) -> f32 {
        (self.hover_at.elapsed().as_secs_f32() / motion::HOVER.as_secs_f32()).min(1.0)
    }

    fn weight(&self, key: (Id, Piece)) -> f32 {
        let mix = motion::ease_out(self.mix());
        if self.hover == Some(key) {
            mix
        } else if self.previous == Some(key) {
            1.0 - mix
        } else {
            0.0
        }
    }
}

struct Frame {
    x: f32,
    y: f32,
    rings: Rings,
}

fn frame(bounds: Bounds<Pixels>) -> Frame {
    let (w, h) = (bounds.size.width / px(1.0), bounds.size.height / px(1.0));
    let outer = (w.min(h) / 2.0 - MARGIN).max(20.0);
    Frame { x: bounds.origin.x / px(1.0) + w / 2.0, y: bounds.origin.y / px(1.0) + h / 2.0, rings: Rings::new(outer) }
}

impl Chart {
    pub fn new(layout: Layout, motion: Motion) -> Self {
        Self { layout, motion, started: Cell::new(None), bounds: Cell::new(None), paths: RefCell::new(None) }
    }

    pub fn hit(&self, position: Point<Pixels>) -> Option<Hit> {
        let frame = frame(self.bounds.get()?);
        let (dx, dy) = (position.x / px(1.0) - frame.x, position.y / px(1.0) - frame.y);
        let depth = frame.rings.depth_at(dx.hypot(dy))?;
        if depth == 0 {
            return Some(Hit::Center);
        }
        self.layout.at(depth, angle_of(dx, dy)).map(Hit::Segment)
    }

    fn progress(&self) -> Option<f32> {
        let total = self.motion.duration();
        if total.is_zero() {
            return None;
        }
        let started = self.started.get().unwrap_or_else(|| {
            let now = Instant::now();
            self.started.set(Some(now));
            now
        });
        let t = started.elapsed().as_secs_f32() / total.as_secs_f32();
        (t < 1.0).then_some(t)
    }

    fn paint(&self, bounds: Bounds<Pixels>, marks: &Marks, window: &mut Window) {
        let frame = frame(bounds);
        match self.progress() {
            Some(t) => {
                self.paint_moving(&frame, t, marks, window);
                window.request_animation_frame();
            }
            None => self.paint_still(bounds, &frame, marks, window),
        }
        if marks.mix() < 1.0 {
            window.request_animation_frame();
        }
        let hole = frame.rings.hole() - GAP;
        if let Some(path) = disc(frame.x, frame.y, hole) {
            let shade = 0.14 + 0.05 * marks.weight((self.layout.root, Piece::Item));
            window.paint_path(path, hsla(0.0, 0.0, shade, 1.0));
        }
    }

    fn paint_still(&self, bounds: Bounds<Pixels>, frame: &Frame, marks: &Marks, window: &mut Window) {
        let mut cache = self.paths.borrow_mut();
        if cache.as_ref().is_none_or(|(at, _)| *at != bounds) {
            let paths = self.layout.segments.iter().map(|s| still_sector(frame, s)).collect();
            *cache = Some((bounds, paths));
        }
        let Some((_, paths)) = cache.as_ref() else { return };
        for (segment, path) in self.layout.segments.iter().zip(paths) {
            if let Some(path) = path {
                window.paint_path(path.clone(), color(segment, marks, 1.0));
            }
        }
    }

    fn paint_moving(&self, frame: &Frame, t: f32, marks: &Marks, window: &mut Window) {
        let rim = frame.rings.rim();
        for segment in &self.layout.segments {
            let Some(placed) = motion::place(self.motion, segment, t) else { continue };
            let inner = frame.rings.edge(placed.inner).min(rim);
            let outer = frame.rings.edge(placed.outer).min(rim);
            if outer - inner < 1.0 {
                continue;
            }
            if let Some(path) = sector(frame, inner, outer, placed) {
                window.paint_path(path, color(segment, marks, placed.alpha));
            }
        }
    }
}

fn color(segment: &Segment, marks: &Marks, alpha: f32) -> Hsla {
    let hovered = marks.weight((segment.id, segment.piece));
    match segment.piece {
        Piece::Rest => hsla(0.0, 0.0, 0.24 + 0.1 * hovered, alpha),
        Piece::More => Palette::more().opacity(alpha),
        Piece::Item => {
            let depth = f32::from(segment.depth);
            let saturation = if segment.file { 0.42 } else { 0.78 };
            let mut lightness = 0.56 + 0.028 * depth - 0.16 * hovered;
            if marks.highlight == Some(segment.id) {
                lightness += 0.12;
            }
            let faded = if marks.collected.contains(&segment.id) { 0.3 } else { 1.0 };
            hsla(segment.hue, saturation, lightness.min(0.9), alpha * faded)
        }
    }
}

fn at(frame: &Frame, radius: f32, angle: f32) -> Point<Pixels> {
    point(px(frame.x + radius * angle.sin()), px(frame.y - radius * angle.cos()))
}

fn arc(builder: &mut PathBuilder, frame: &Frame, radius: f32, from: f32, to: f32) {
    let span = to - from;
    let steps = (1u8..=24).find(|&n| span.abs() / f32::from(n) <= MAX_STEP).unwrap_or(24);
    let step = span / f32::from(steps);
    let reach = radius / (step / 2.0).cos();
    for index in 0..steps {
        let start = from + step * f32::from(index);
        builder.curve_to(at(frame, radius, start + step), at(frame, reach, start + step / 2.0));
    }
}

fn still_sector(frame: &Frame, segment: &Segment) -> Option<Path> {
    let (inner, outer) = frame.rings.ring(segment.depth);
    sector(frame, inner, outer, Placed { start: segment.start, end: segment.end, inner: 0.0, outer: 0.0, alpha: 1.0 })
}

fn sector(frame: &Frame, inner: f32, outer: f32, placed: Placed) -> Option<Path> {
    let (inner, outer) = (inner + GAP, outer - GAP);
    let span = placed.end - placed.start;
    let full = span >= TAU - 1e-4;
    let inset = |radius: f32| if full || span * radius < 4.0 * GAP { 0.0 } else { GAP / radius };
    let (outer_from, outer_to) = (placed.start + inset(outer), placed.end - inset(outer));
    let (inner_from, inner_to) = (placed.start + inset(inner), placed.end - inset(inner));
    let mut builder = PathBuilder::fill();
    builder.move_to(at(frame, outer, outer_from));
    arc(&mut builder, frame, outer, outer_from, outer_to);
    if full {
        builder.close();
        builder.move_to(at(frame, inner, inner_to));
    } else {
        builder.line_to(at(frame, inner, inner_to));
    }
    arc(&mut builder, frame, inner, inner_to, inner_from);
    builder.close();
    builder.build().ok()
}

pub fn annulus(x: f32, y: f32, radii: (f32, f32), start: f32, end: f32) -> Option<Path> {
    let frame = Frame { x, y, rings: Rings::new(0.0) };
    sector(&frame, radii.0, radii.1, Placed { start, end, inner: 0.0, outer: 0.0, alpha: 1.0 })
}

pub fn disc(x: f32, y: f32, radius: f32) -> Option<Path> {
    let frame = Frame { x, y, rings: Rings::new(0.0) };
    let mut builder = PathBuilder::fill();
    builder.move_to(at(&frame, radius, 0.0));
    arc(&mut builder, &frame, radius, 0.0, TAU);
    builder.close();
    builder.build().ok()
}

pub fn view(app: &LazyDisk, cx: &mut Context<LazyDisk>) -> impl IntoElement + use<> {
    let Some(explore) = app.explore() else { return div().into_any_element() };
    let chart = Rc::clone(&explore.chart);
    let painter = Rc::clone(&explore.chart);
    let key = |s: crate::chart::Segment| (s.id, s.piece);
    let marks = Marks { hover: explore.hover.map(key), previous: explore.previous.map(key), hover_at: explore.hover_at, highlight: explore.highlight, collected: explore.collected.clone() };
    let center = explore.tree.node(explore.root).size;
    let dragged = explore.hover.filter(|s| s.piece == Piece::Item && s.id != explore.root).map(|s| super::drag::Dragged {
        id: s.id,
        name: explore.tree.name(s.id).into_owned(),
        size: explore.tree.node(s.id).size,
        color: super::legend::hue_color(explore, s.id),
    });
    let center_color = if explore.root == crate::scan::ROOT { Palette::ink() } else { hsla(explore.layout().root_hue, 0.7, 0.72, 1.0) };
    div()
        .id("chart")
        .relative()
        .size_full()
        .child(canvas(move |bounds, _, _| chart.bounds.set(Some(bounds)), move |bounds, (), window, _| painter.paint(bounds, &marks, window)).size_full())
        .child(center_label(explore.root, center, center_color))
        .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| app.chart_hover(event.position, cx)))
        .on_hover(cx.listener(|app, hovered: &bool, _, cx| {
            if !*hovered {
                app.chart_leave(cx);
            }
        }))
        .on_click(cx.listener(|app, event: &ClickEvent, _, cx| app.chart_click(event.position(), cx)))
        .on_mouse_down(MouseButton::Right, cx.listener(|app, event: &MouseDownEvent, _, cx| app.chart_collect(event.position, cx)))
        .when_some(dragged, |el, item| el.on_drag(item, super::drag::chip))
        .into_any_element()
}

fn center_label(root: Id, bytes: u64, color: Hsla) -> impl IntoElement {
    let text = format::size(bytes);
    let (number, unit) = text.split_once(' ').map_or((text.clone(), String::new()), |(n, u)| (n.to_string(), u.to_string()));
    div().absolute().top_0().left_0().size_full().flex().flex_col().items_center().justify_center().child(
        div()
            .flex()
            .flex_col()
            .items_center()
            .text_color(color)
            .child(div().text_size(px(22.)).font_weight(FontWeight::LIGHT).child(number))
            .child(div().text_size(px(15.)).child(unit))
            .with_animation(super::eid("center", root), Animation::new(LABEL_FADE).with_easing(motion::ease_out), |el, t| el.opacity(t).mt(px(8.0 * (1.0 - t)))),
    )
}
