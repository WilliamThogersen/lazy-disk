use super::layout::RINGS;
use std::f32::consts::TAU;

const HOLE: f32 = 0.18;
const SHRINK: f32 = 0.86;
const MORE_GAP: f32 = 2.0;
const MORE_WIDTH: f32 = 4.0;

pub struct Rings {
    bounds: Vec<f32>,
}

impl Rings {
    pub fn new(outer: f32) -> Self {
        let room = (outer - MORE_GAP - MORE_WIDTH).max(1.0);
        let hole = room * HOLE;
        let weights: Vec<f32> = (0..RINGS).map(|d| SHRINK.powi(i32::from(d))).collect();
        let sum: f32 = weights.iter().sum();
        let mut bounds = vec![hole];
        let mut at = hole;
        for weight in weights {
            at += (room - hole) * weight / sum;
            bounds.push(at);
        }
        bounds.push(at + MORE_GAP);
        bounds.push(at + MORE_GAP + MORE_WIDTH);
        Self { bounds }
    }

    pub fn hole(&self) -> f32 {
        self.bounds.first().copied().unwrap_or(0.0)
    }

    pub fn ring(&self, depth: u8) -> (f32, f32) {
        let index = usize::from(depth);
        let inner = self.bounds.get(index.saturating_sub(1)).copied().unwrap_or(0.0);
        let outer = self.bounds.get(index).copied().unwrap_or(inner);
        if depth > RINGS {
            let more = self.bounds.get(index + 1).copied().unwrap_or(outer);
            return (outer, more);
        }
        (inner, outer)
    }

    pub fn edge(&self, position: f32) -> f32 {
        let hole = self.hole();
        if position <= 0.0 {
            return hole * (1.0 + position).max(0.0);
        }
        let last = f32::from(RINGS);
        let (_, rim) = self.ring(RINGS);
        if position >= last {
            let (inner, _) = self.ring(RINGS);
            return rim + (position - last) * (rim - inner);
        }
        let below = (1..=RINGS).take_while(|&d| f32::from(d) <= position).last().unwrap_or(0);
        let start = if below == 0 { hole } else { self.ring(below).1 };
        let end = self.ring(below + 1).1;
        start + (end - start) * (position - f32::from(below))
    }

    pub fn rim(&self) -> f32 {
        self.ring(RINGS).1
    }

    pub fn depth_at(&self, radius: f32) -> Option<u8> {
        if radius < self.hole() {
            return Some(0);
        }
        (1..=RINGS).find(|&d| radius < self.ring(d).1)
    }
}

pub fn angle_of(dx: f32, dy: f32) -> f32 {
    dx.atan2(-dy).rem_euclid(TAU)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_cover_the_radius_in_order() {
        let rings = Rings::new(300.0);
        assert_eq!(rings.depth_at(10.0), Some(0));
        let mut last = rings.hole();
        for depth in 1..=RINGS {
            let (inner, outer) = rings.ring(depth);
            assert!((inner - last).abs() < 0.01 && outer > inner);
            assert_eq!(rings.depth_at(f32::midpoint(inner, outer)), Some(depth));
            last = outer;
        }
        assert_eq!(rings.depth_at(299.0), None);
        let (more_in, more_out) = rings.ring(RINGS + 1);
        assert!(more_in > last && more_out <= 300.0);
    }

    #[test]
    fn edges_follow_the_rings_between_whole_depths() {
        let rings = Rings::new(300.0);
        assert!((rings.edge(0.0) - rings.hole()).abs() < 1e-3);
        for depth in 1..=RINGS {
            assert!((rings.edge(f32::from(depth)) - rings.ring(depth).1).abs() < 1e-3);
        }
        let (inner, outer) = rings.ring(2);
        assert!((rings.edge(1.5) - f32::midpoint(inner, outer)).abs() < 1e-3);
        assert!(rings.edge(f32::from(RINGS) + 1.0) > rings.rim());
        assert!(rings.edge(-1.0).abs() < 1e-3);
    }

    #[test]
    fn angles_start_at_the_top_and_turn_clockwise() {
        assert!(angle_of(0.0, -1.0).abs() < 1e-6);
        assert!((angle_of(1.0, 0.0) - TAU / 4.0).abs() < 1e-6);
        assert!((angle_of(0.0, 1.0) - TAU / 2.0).abs() < 1e-6);
    }
}
