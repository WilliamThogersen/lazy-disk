use crate::scan::{Id, Kind, ROOT, Tree};
use std::f32::consts::TAU;

pub const RINGS: u8 = 7;
const MIN_ANGLE: f32 = 0.004;
const FIRST_HUE: f32 = 0.30;
const HUE_SWEEP: f32 = 0.92;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece {
    Item,
    Rest,
    More,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Segment {
    pub id: Id,
    pub piece: Piece,
    pub depth: u8,
    pub start: f32,
    pub end: f32,
    pub hue: f32,
    pub file: bool,
}

pub struct Layout {
    pub root: Id,
    pub root_hue: f32,
    pub segments: Vec<Segment>,
}

impl Layout {
    pub fn at(&self, depth: u8, angle: f32) -> Option<Segment> {
        self.segments.iter().find(|s| s.depth == depth && s.piece != Piece::More && angle >= s.start && angle < s.end).copied()
    }

    pub fn find(&self, id: Id) -> Option<Segment> {
        self.segments.iter().find(|s| s.id == id && s.piece == Piece::Item).copied()
    }
}

#[derive(Clone, Copy)]
struct Open {
    id: Id,
    depth: u8,
    start: f32,
    end: f32,
    abs_start: f32,
    abs_end: f32,
}

#[expect(clippy::cast_precision_loss, clippy::cast_possible_truncation, reason = "a share of a circle needs no more than f32 precision")]
pub fn ratio(part: u64, whole: u64) -> f32 {
    if whole == 0 { 0.0 } else { (part as f64 / whole as f64) as f32 }
}

fn hue(position: f32) -> f32 {
    (FIRST_HUE + position * HUE_SWEEP).rem_euclid(1.0)
}

pub fn layout(tree: &Tree, root: Id) -> Layout {
    let (abs_start, abs_end) = absolute_span(tree, root);
    let mut segments = Vec::new();
    let mut open = vec![Open { id: root, depth: 0, start: 0.0, end: TAU, abs_start, abs_end }];
    while let Some(item) = open.pop() {
        lay_children(tree, item, &mut segments, &mut open);
    }
    Layout { root, root_hue: hue(f32::midpoint(abs_start, abs_end)), segments }
}

fn lay_children(tree: &Tree, item: Open, segments: &mut Vec<Segment>, open: &mut Vec<Open>) {
    let total = tree.node(item.id).size;
    if total == 0 {
        return;
    }
    let span = item.end - item.start;
    let abs_span = item.abs_end - item.abs_start;
    let depth = item.depth + 1;
    let mut used = 0u64;
    for &child in tree.children(item.id) {
        let node = tree.node(child);
        let share = ratio(node.size, total);
        if node.kind == Kind::Gone || span * share < MIN_ANGLE {
            break;
        }
        let offset = ratio(used, total);
        let next = Open {
            id: child,
            depth,
            start: item.start + span * offset,
            end: item.start + span * (offset + share),
            abs_start: item.abs_start + abs_span * offset,
            abs_end: item.abs_start + abs_span * (offset + share),
        };
        let segment = Segment { id: child, piece: Piece::Item, depth, start: next.start, end: next.end, hue: hue(f32::midpoint(next.abs_start, next.abs_end)), file: !node.is_dir() };
        segments.push(segment);
        if node.is_dir() && node.child_count > 0 {
            if depth < RINGS {
                open.push(next);
            } else {
                segments.push(Segment { piece: Piece::More, depth: depth + 1, ..segment });
            }
        }
        used = used.saturating_add(node.size);
    }
    let rest = item.start + span * ratio(used, total);
    if item.end - rest >= MIN_ANGLE {
        segments.push(Segment { id: item.id, piece: Piece::Rest, depth, start: rest, end: item.end, hue: 0.0, file: false });
    }
}

fn absolute_span(tree: &Tree, id: Id) -> (f32, f32) {
    if id == ROOT {
        return (0.0, 1.0);
    }
    let (mut start, mut end) = (0.0f32, 1.0f32);
    for pair in tree.lineage(id).windows(2) {
        let &[parent, child] = pair else { continue };
        let total = tree.node(parent).size;
        let before: u64 = tree.children(parent).iter().take_while(|&&c| c != child).map(|&c| tree.node(c).size).sum();
        let width = end - start;
        start += width * ratio(before, total);
        end = start + width * ratio(tree.node(child).size, total);
    }
    (start, end)
}
