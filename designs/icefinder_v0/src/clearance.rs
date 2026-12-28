// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! How much air is between two things. It is measured on outlines and heights, before anything is built.

use crate::flat::{Span, Xy, distance, sides};
use cad::python::hypot;

/// Two sides cross only when each has its ends clearly on both sides of the other. Outlines may touch.
const TOUCH: f64 = 1e-12;
/// Farther apart than this it is enough to know the distance of the boxes around two outlines, which is never more than
/// their own.
const FAR: f64 = 3.0;

/// Something upright: an outline, and in height.
#[derive(Clone, Debug, PartialEq)]
pub struct Prism {
    /// Seen from the front.
    pub outline: Vec<Xy>,
    /// From where to where in height.
    pub z: Span,
}

impl Prism {
    /// Puts both together.
    pub fn new(outline: Vec<Xy>, z: Span) -> Prism {
        Prism { outline, z }
    }

    /// The air to another one, below zero when both are in the same place.
    pub fn air_to(&self, other: &Prism) -> f64 {
        let above = f64::max(other.z[0] - self.z[1], self.z[0] - other.z[1]);
        if above >= FAR {
            return above;
        }
        let boxes = between_boxes(&self.outline, &other.outline);
        let beside = if boxes > FAR { boxes } else { gap(&self.outline, &other.outline) };
        match (above >= 0.0, beside > 0.0) {
            (true, true) => hypot(above, beside),
            (true, false) => above,
            (false, true) => beside,
            (false, false) => above.min(beside),
        }
    }
}

/// The distance of two outlines, 0 when they cross. When corners of one lie inside the other, it is below zero: how far
/// the deepest of them is from the edge.
pub fn gap(one: &[Xy], other: &[Xy]) -> f64 {
    let depth = |corners: &[Xy], outline: &[Xy]| {
        let inside = corners.iter().filter(|corner| contains(outline, **corner));
        inside.map(|corner| to_edge(*corner, outline)).fold(0.0, f64::max)
    };
    let deepest = f64::max(depth(one, other), depth(other, one));
    if deepest > 0.0 {
        return -deepest;
    }
    between_edges(one, other)
}

/// How far an outline stays inside another one, below zero when it does not. Then it is how far its first corner outside
/// is from the edge.
pub fn margin(inner: &[Xy], outer: &[Xy]) -> f64 {
    match inner.iter().find(|corner| !contains(outer, **corner)) {
        Some(corner) => -to_edge(*corner, outer),
        None => between_edges(inner, outer),
    }
}

/// Whether no two sides of an outline cross, and none is without length.
pub fn is_simple(outline: &[Xy]) -> bool {
    let all: Vec<(Xy, Xy)> = sides(outline).collect();
    let crosses_a_later_one = |(i, side): (usize, &(Xy, Xy))| {
        // The next side begins where this one ends.
        all.iter().enumerate().skip(i + 2).any(|(j, other)| (j + 1) % all.len() != i && cross(*side, *other))
    };
    all.iter().all(|(a, b)| distance(*a, *b) >= 1e-9) && !all.iter().enumerate().any(crosses_a_later_one)
}

/// Whether a point lies inside: a line from it to the right crosses the edge an odd number of times.
pub fn contains(outline: &[Xy], [x, y]: Xy) -> bool {
    let crossed = |(a, b): &(Xy, Xy)| (a[1] > y) != (b[1] > y) && x < b[0] + (y - b[1]) * (a[0] - b[0]) / (a[1] - b[1]);
    sides(outline).filter(crossed).count() % 2 == 1
}

/// The distance of a point from one side.
pub fn to_side(point: Xy, (a, b): (Xy, Xy)) -> f64 {
    let along = [b[0] - a[0], b[1] - a[1]];
    let square = along[0] * along[0] + along[1] * along[1];
    if square == 0.0 {
        return distance(point, a);
    }
    let share = ((point[0] - a[0]) * along[0] + (point[1] - a[1]) * along[1]) / square;
    let share = share.clamp(0.0, 1.0);
    distance(point, [a[0] + share * along[0], a[1] + share * along[1]])
}

/// The distance of a point from the nearest side.
pub fn to_edge(point: Xy, outline: &[Xy]) -> f64 {
    sides(outline).map(|side| to_side(point, side)).fold(f64::INFINITY, f64::min)
}

fn between_edges(one: &[Xy], other: &[Xy]) -> f64 {
    let mut least = f64::INFINITY;
    for a in sides(one) {
        for b in sides(other) {
            if cross(a, b) {
                return 0.0;
            }
            let ends = [to_side(a.0, b), to_side(a.1, b), to_side(b.0, a), to_side(b.1, a)];
            least = ends.into_iter().fold(least, f64::min);
        }
    }
    least
}

fn cross((a, b): (Xy, Xy), (c, d): (Xy, Xy)) -> bool {
    /// Above zero when `r` is to the left of the way from `p` to `q`.
    fn left(p: Xy, q: Xy, r: Xy) -> f64 {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    }
    let apart = |one: f64, other: f64| (one > TOUCH && other < -TOUCH) || (one < -TOUCH && other > TOUCH);
    apart(left(a, b, c), left(a, b, d)) && apart(left(c, d, a), left(c, d, b))
}

fn between_boxes(one: &[Xy], other: &[Xy]) -> f64 {
    let ends = |outline: &[Xy], axis: usize| {
        let along = outline.iter().map(|point| point[axis]);
        (along.clone().fold(f64::INFINITY, f64::min), along.fold(f64::NEG_INFINITY, f64::max))
    };
    let apart = |axis: usize| {
        let ((from, to), (other_from, other_to)) = (ends(one, axis), ends(other, axis));
        f64::max(0.0, from.max(other_from) - to.min(other_to))
    };
    hypot(apart(0), apart(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flat::rectangle;

    fn square(x: f64, y: f64, size: f64) -> Vec<Xy> {
        rectangle([x, y], size, size, 0.0)
    }

    #[test]
    fn outlines_are_apart_touch_or_lie_in_each_other() {
        let middle = square(0.0, 0.0, 2.0);
        assert_eq!(gap(&middle, &square(4.0, 0.0, 2.0)), 2.0);
        assert!((gap(&middle, &square(5.0, 6.0, 2.0)) - 5.0).abs() < 1e-12);
        assert_eq!(gap(&middle, &square(2.0, 0.0, 2.0)), 0.0);
        assert_eq!(gap(&middle, &square(1.5, 1.5, 2.0)), -0.5);
        assert_eq!(gap(&middle, &square(0.0, 0.0, 6.0)), -2.0);
        // They cross like a plus: no corner lies in the other one.
        let (flat, upright) = (rectangle([0.0, 0.0], 6.0, 1.0, 0.0), rectangle([0.0, 0.0], 1.0, 6.0, 0.0));
        assert_eq!(gap(&flat, &upright), 0.0);
    }

    #[test]
    fn a_margin_is_the_way_to_the_edge_from_inside() {
        let outer = square(0.0, 0.0, 10.0);
        assert_eq!(margin(&square(0.0, 1.0, 2.0), &outer), 3.0);
        assert_eq!(margin(&square(8.0, 0.0, 2.0), &outer), -2.0);
        assert_eq!(margin(&square(5.0, 0.0, 2.0), &outer), -1.0);
    }

    #[test]
    fn a_figure_of_eight_is_not_simple() {
        assert!(is_simple(&square(0.0, 0.0, 1.0)));
        assert!(!is_simple(&[[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]));
        assert!(!is_simple(&[[0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 1.0]]));
    }

    #[test]
    fn height_counts_too() {
        let low = Prism::new(square(0.0, 0.0, 2.0), [0.0, 1.0]);
        let air = |x: f64, z: Span| low.air_to(&Prism::new(square(x, 0.5, 2.0), z));
        assert_eq!(air(0.0, [1.5, 2.0]), 0.5);
        assert_eq!(air(5.0, [4.0, 5.0]), 3.0);
        assert_eq!(air(6.0, [2.0, 3.0]), hypot(1.0, 4.0));
        assert_eq!(air(3.0, [0.5, 2.0]), 1.0);
        assert_eq!(air(1.5, [0.8, 2.0]), -0.5);
        assert_eq!(air(1.5, [-3.0, 0.8]), -0.8);
    }
}
