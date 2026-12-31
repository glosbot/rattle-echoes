// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The middle lines of areas with round and spline borders. A place of a middle line is as far from one of its two
//! sides as from the other, and nothing of the border is nearer: that is checked against the border sampled finely.

use crate::make::*;
use geom::{Curve, Frame, Segment, Spline};
use num::Vec3;
use sketch::{AxisEdge, Border, MedialAxis, Side};
use std::sync::Arc;

/// So many places of each curve of a border are looked at, and so many again around each that may be the nearest.
const FIRST: u32 = 1000;
const THEN: u32 = 2000;

fn area(shared: area2d::Area) -> sketch::Area {
    let area2d::Area { mut borders, size, centre } = shared;
    // Each curve gets a number of its own: the sides of the middle line are told by them
    for (number, curve) in (0..).zip(borders.iter_mut().flatten()) {
        curve.0 = number;
    }
    sketch::Area { place: Frame::WORLD, borders, size, centre: at(centre.x, centre.y) }
}

/// The curves of the borders, each with its number and places along it.
struct Sides(Vec<(u32, Segment, Vec<Vec3>)>);

impl Sides {
    fn new(borders: &[Border]) -> Sides {
        let curve = |(number, segment): &(u32, Segment)| {
            let places = (0..=FIRST).map(|i| place(segment, f64::from(i) / f64::from(FIRST))).collect();
            (*number, segment.clone(), places)
        };
        Sides(borders.iter().flatten().map(curve).collect())
    }

    fn curve(&self, number: u32) -> &(u32, Segment, Vec<Vec3>) {
        self.0.iter().find(|curve| curve.0 == number).expect("a curve")
    }

    /// How far a side of the middle line is from a place.
    fn to(&self, p: Vec3, side: Side) -> f64 {
        match side {
            Side::Curve(number) => distance(p, self.curve(number)),
            Side::Corner(number) => (p - self.curve(number).1.end_point()).length(),
        }
    }

    fn all(&self, p: Vec3) -> f64 {
        self.0.iter().map(|curve| distance(p, curve)).fold(f64::INFINITY, f64::min)
    }
}

/// The place at a part of the way along a piece, from 0 to 1.
fn place(segment: &Segment, part: f64) -> Vec3 {
    segment.curve.point(segment.start + (segment.end - segment.start) * part)
}

fn distance(p: Vec3, (_, segment, places): &(u32, Segment, Vec<Vec3>)) -> f64 {
    let far: Vec<f64> = places.iter().map(|q| (*q - p).length()).collect();
    let least = far.iter().copied().fold(f64::INFINITY, f64::min);
    // No place between two of the first ones is nearer than them by more than their distance
    let apart = places.windows(2).map(|pair| (pair[1] - pair[0]).length()).fold(0.0, f64::max);
    let mut found = least;
    let step = 1.0 / f64::from(FIRST);
    for (i, &d) in far.iter().enumerate() {
        let before = i == 0 || d <= far[i - 1];
        let after = i + 1 == far.len() || d < far[i + 1];
        if before && after && d <= least + apart {
            let from = (i as f64 - 1.0).max(0.0) * step;
            let to = ((i as f64 + 1.0) * step).min(1.0);
            let near =
                (0..=THEN).map(|k| (place(segment, from + (to - from) * f64::from(k) / f64::from(THEN)) - p).length());
            found = near.fold(found, f64::min);
        }
    }
    found
}

fn along(edge: &AxisEdge, count: u32) -> impl Iterator<Item = Vec3> {
    let Segment { curve, start, end } = &edge.curve;
    (0..=count).map(move |i| curve.point(start + (end - start) * f64::from(i) / f64::from(count)))
}

/// Every place of every line is as far from both its sides, and no other part of the border is nearer.
fn check(what: &str, sides: &Sides, axis: &MedialAxis) {
    assert!(!axis.edges.is_empty(), "{what}: no line");
    for edge in &axis.edges {
        for p in along(edge, 24) {
            let [left, right] = edge.sides.map(|side| sides.to(p, side));
            near(&format!("{what}: both sides at {p:?}"), left, right, 1e-5);
            near(&format!("{what}: the border at {p:?}"), sides.all(p), left, 1e-5);
        }
    }
    for node in &axis.nodes {
        near(&format!("{what}: a node at {:?}", node.place), sides.all(node.place), node.radius, 1e-5);
    }
}

/// The middle line of an area, checked. The places of its lines.
fn middle(what: &str, shared: Vec<area2d::Area>) -> (MedialAxis, Vec<Vec3>) {
    assert_eq!(shared.len(), 1, "{what}");
    let area = area(shared[0].clone());
    let (axis, _) = timed(what, || sketch::medial_axis(&area));
    let axis = axis.unwrap_or_else(|error| panic!("{what}: {error:?}"));
    check(what, &Sides::new(&area.borders), &axis);
    let places = axis.edges.iter().flat_map(|edge| along(edge, 24)).collect();
    (axis, places)
}

fn discs(of: &[(Vec3, f64)]) -> Vec<Border> {
    of.iter().map(|&(centre, r)| circle(centre, r)).collect()
}

/// Where two circles cross, above the line of their centres, which lie on the x axis, one at 0.
fn crossing(r: f64, s: f64, d: f64) -> Vec3 {
    let x = (d * d + r * r - s * s) / (2.0 * d);
    at(x, (r * r - x * x).sqrt())
}

fn ends_at(places: &[Vec3], corner: Vec3) {
    for end in [corner, at(corner.x, -corner.y)] {
        assert!(places.iter().any(|p| (*p - end).length() < 1e-6), "no end at {end:?}: {places:?}");
    }
}

/// What two discs share: the middle line runs from corner to corner, and |p| - |p - c| = r - s on it, one branch of a
/// hyperbola, a straight line when the discs are equal.
#[test]
fn the_middle_of_a_lens() {
    for (r, s, d) in [(20.0, 20.0, 30.0), (20.0, 14.0, 30.0), (20.0, 20.0, 10.0)] {
        let all = discs(&[(Vec3::ZERO, r), (at(d, 0.0), s)]);
        let (_, places) = middle("a lens", area2d::common(&all[..1], &all[1..]).unwrap());
        for p in &places {
            near("the hyperbola", p.length() - (*p - at(d, 0.0)).length(), r - s, 1e-6);
        }
        ends_at(&places, crossing(r, s, d));
    }
}

/// A disc without another: |p| + |p - c| = r + s, an ellipse with its foci in the two centres, from corner to corner.
#[test]
fn the_middle_of_a_crescent() {
    let (r, s, d) = (20.0, 14.0, 20.0);
    let all = discs(&[(Vec3::ZERO, r), (at(d, 0.0), s)]);
    let (_, places) = middle("a crescent", area2d::cut(&all[..1], &all[1..]).unwrap());
    for p in &places {
        near("the ellipse", p.length() + (*p - at(d, 0.0)).length(), r + s, 1e-6);
    }
    ends_at(&places, crossing(r, s, d));
}

/// What two or three discs cover together: straight lines from centre to centre, equally far from the two corners where
/// the circles cross, and nowhere else.
#[test]
fn the_middle_of_discs_together() {
    let cases: [&[(Vec3, f64)]; 3] = [
        &[(Vec3::ZERO, 20.0), (at(30.0, 0.0), 20.0)],
        &[(Vec3::ZERO, 20.0), (at(30.0, 0.0), 14.0)],
        &[(Vec3::ZERO, 20.0), (at(30.0, 0.0), 14.0), (at(5.0, 28.0), 14.0)],
    ];
    for of in cases {
        let (axis, places) = middle("discs together", area2d::join(&discs(of)).unwrap());
        let mut length = 0.0;
        for edge in &axis.edges {
            let points: Vec<Vec3> = along(edge, 24).collect();
            length += points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum::<f64>();
        }
        let wanted: f64 = of[1..].iter().map(|(centre, _)| centre.length()).sum();
        near("length", length, wanted, 1e-6);
        for p in &places {
            let on = of[1..].iter().any(|&(c, _)| (p.length() + (*p - c).length() - c.length()).abs() < 1e-6);
            assert!(on, "{p:?} is beside the lines between the centres");
        }
        for &(centre, r) in of {
            let node = axis.nodes.iter().find(|node| (node.place - centre).length() < 1e-6);
            near("the ball at a centre", node.expect("a node at each centre").radius, r, 1e-6);
        }
    }
}

/// The oak leaf of two splines, with its two lower bays `deeper` mm deeper and the whole leaf `wider` times as wide.
fn leaf(deeper: f64, wider: f64) -> Border {
    let half: [(f64, f64); 16] = [
        (0.0, -86.0),
        (6.0, -70.0),
        (18.0, -56.0),
        (42.0, -50.0),
        (40.0, -36.0),
        (18.0, -27.0),
        (52.0, -18.0),
        (62.0, -2.0),
        (50.0, 8.0),
        (20.0, 14.0),
        (49.0, 30.0),
        (48.0, 46.0),
        (30.0, 48.0),
        (14.0, 56.0),
        (24.0, 72.0),
        (0.0, 88.0),
    ];
    let right = half.map(|(x, y)| {
        let bay = (y == -27.0 || y == 14.0) && x < 30.0;
        at((if bay { x - deeper } else { x }) * wider, y)
    });
    let mut left: Vec<Vec3> = right.iter().map(|p| at(-p.x, p.y)).collect();
    left.reverse();
    let spline = |places: &[Vec3]| {
        let curve = Spline::fitted(places, false, [None, None]).unwrap();
        let (start, end) = (curve.knots[0], *curve.knots.last().unwrap());
        Segment { curve: Curve::Spline(Arc::new(curve)), start, end }
    };
    border([spline(&right), spline(&left)])
}

/// The middle line of each leaf, checked. All refused ones are named.
fn leaves(of: &[(f64, f64)]) {
    let mut refused = Vec::new();
    for &(deeper, wider) in of {
        let what = format!("a leaf, bays {deeper}, width {wider}");
        let made = area2d::join(&[leaf(deeper, wider)]).unwrap();
        assert_eq!(made.len(), 1, "{what}");
        let area = area(made[0].clone());
        let (axis, _) = timed(&what, || sketch::medial_axis(&area));
        match axis {
            Ok(axis) => check(&what, &Sides::new(&area.borders), &axis),
            Err(error) => refused.push((what, error.text)),
        }
    }
    assert!(refused.is_empty(), "{} of {} refused: {refused:#?}", refused.len(), of.len());
}

/// The leaf of the report and three that were refused: a spline that bends most right beside one of its knots.
#[test]
fn the_middle_of_an_oak_leaf() {
    leaves(&[(0.0, 1.0), (-4.0, 0.9), (-4.0, 0.95), (4.0, 1.05)]);
}

#[test]
#[ignore = "25 outlines of two splines take 160 s"]
fn the_middle_of_twenty_five_oak_leaves() {
    let widths = [0.9, 0.95, 1.0, 1.05, 1.1];
    let all: Vec<(f64, f64)> =
        [-4.0, -2.0, 0.0, 2.0, 4.0].iter().flat_map(|&deeper| widths.map(|wider| (deeper, wider))).collect();
    leaves(&all);
}
