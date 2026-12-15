use super::layout::{Piece, RINGS, Segment};
use std::f32::consts::TAU;
use std::time::Duration;

pub const ZOOM: Duration = Duration::from_millis(460);
pub const REVEAL: Duration = Duration::from_millis(820);
pub const HOVER: Duration = Duration::from_millis(150);
const STAGGER: f32 = 0.07;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Span {
    pub start: f32,
    pub end: f32,
    pub depth: u8,
}

impl Span {
    pub fn of(segment: &Segment) -> Self {
        Self { start: segment.start, end: segment.end, depth: segment.depth }
    }

    fn width(&self) -> f32 {
        (self.end - self.start).max(1e-4)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    Still,
    Reveal,
    ZoomIn(Span),
    ZoomOut(Span),
}

impl Motion {
    pub fn duration(&self) -> Duration {
        match self {
            Self::Still => Duration::ZERO,
            Self::Reveal => REVEAL,
            Self::ZoomIn(_) | Self::ZoomOut(_) => ZOOM,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placed {
    pub start: f32,
    pub end: f32,
    pub inner: f32,
    pub outer: f32,
    pub alpha: f32,
}

pub fn ease_out(t: f32) -> f32 {
    let rest = 1.0 - t.clamp(0.0, 1.0);
    1.0 - rest * rest * rest
}

pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let rest = -2.0 * t + 2.0;
        1.0 - rest * rest * rest / 2.0
    }
}

fn lerp(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

pub fn place(motion: Motion, segment: &Segment, t: f32) -> Option<Placed> {
    let depth = f32::from(segment.depth);
    let still = Placed { start: segment.start, end: segment.end, inner: depth - 1.0, outer: depth, alpha: 1.0 };
    if segment.piece == Piece::More {
        return (motion == Motion::Still || t >= 1.0).then_some(still);
    }
    let placed = match motion {
        Motion::Still => still,
        Motion::Reveal => reveal(segment, t),
        Motion::ZoomIn(span) => zoom_in(span, segment, ease_in_out(t)),
        Motion::ZoomOut(span) => zoom_out(span, segment, ease_in_out(t)),
    };
    (placed.end - placed.start > 1e-4 && placed.outer > placed.inner && placed.alpha > 0.0).then_some(placed)
}

fn reveal(segment: &Segment, t: f32) -> Placed {
    let depth = f32::from(segment.depth);
    let room = 1.0 - STAGGER * f32::from(RINGS - 1);
    let local = ease_out(((t - (depth - 1.0) * STAGGER) / room).clamp(0.0, 1.0));
    let sweep = ease_out((t * 1.25).min(1.0));
    Placed { start: segment.start * sweep, end: segment.end * sweep, inner: depth - 1.0, outer: depth - 1.0 + local, alpha: local }
}

fn zoom_in(span: Span, segment: &Segment, e: f32) -> Placed {
    let depth = f32::from(segment.depth);
    let lift = f32::from(span.depth) * (1.0 - e);
    let squeeze = |angle: f32| span.start + angle / TAU * span.width();
    Placed { start: lerp(squeeze(segment.start), segment.start, e), end: lerp(squeeze(segment.end), segment.end, e), inner: depth - 1.0 + lift, outer: depth + lift, alpha: 1.0 }
}

fn zoom_out(span: Span, segment: &Segment, e: f32) -> Placed {
    let depth = f32::from(segment.depth);
    let sink = f32::from(span.depth) * (1.0 - e);
    let stretch = |angle: f32| (angle - span.start) / span.width() * TAU;
    let start = lerp(stretch(segment.start), segment.start, e).clamp(0.0, TAU);
    let end = lerp(stretch(segment.end), segment.end, e).clamp(0.0, TAU);
    let inside = segment.start >= span.start - 1e-4 && segment.end <= span.end + 1e-4;
    Placed { start, end, inner: (depth - 1.0 - sink).max(0.0), outer: depth - sink, alpha: if inside { 1.0 } else { e } }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(depth: u8, start: f32, end: f32) -> Segment {
        Segment { id: 1, piece: Piece::Item, depth, start, end, hue: 0.0, file: false }
    }

    #[test]
    fn every_motion_ends_where_the_layout_is() {
        let seg = segment(2, 1.0, 2.0);
        let span = Span { start: 0.5, end: 1.5, depth: 1 };
        for motion in [Motion::Reveal, Motion::ZoomIn(span), Motion::ZoomOut(span)] {
            let end = place(motion, &seg, 1.0).unwrap();
            assert!((end.start - 1.0).abs() < 1e-4 && (end.end - 2.0).abs() < 1e-4, "{motion:?}");
            assert!((end.inner - 1.0).abs() < 1e-4 && (end.outer - 2.0).abs() < 1e-4, "{motion:?}");
        }
    }

    #[test]
    fn zooming_in_starts_inside_the_clicked_slice() {
        let span = Span { start: 1.0, end: 2.0, depth: 2 };
        let start = place(Motion::ZoomIn(span), &segment(1, 0.0, TAU), 0.0).unwrap();
        assert!((start.start - 1.0).abs() < 1e-4 && (start.end - 2.0).abs() < 1e-4);
        assert!((start.inner - 2.0).abs() < 1e-4);
    }

    #[test]
    fn a_reveal_starts_empty() {
        assert!(place(Motion::Reveal, &segment(1, 0.0, 1.0), 0.0).is_none());
    }

    #[test]
    fn easing_keeps_its_ends() {
        for ease in [ease_out, ease_in_out] {
            assert!(ease(0.0).abs() < 1e-6 && (ease(1.0) - 1.0).abs() < 1e-6);
        }
    }
}
