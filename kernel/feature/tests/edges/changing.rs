// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings whose radius changes along the edges. The cross-section at each place stands square to the edge, so sums
//! over such cross-sections are exact.

use crate::parts::*;
use crate::rounds::{corner, takes};
use body::{Body, Shapes};
use feature::{Radius, Rounding, fillet, tangent_run};
use geom::{Curve, Frame, Surface};
use num::{Fault, Result, Vec3};
use std::f64::consts::{PI, TAU};

const TOP: f64 = 10.0;

/// The first moment of the corner section about the face beside the edge, for each cube of the radius.
pub const MOMENT: f64 = 5.0 / 6.0 - PI / 4.0;

/// The radius at a share of the length, as the comment of `Radius::Along` says: a straight line between two places,
/// else a cubic after Fritsch and Carlson. Beyond the ends it goes on with the slope that it has there.
pub fn law(places: &[(f64, f64)], closed: bool) -> impl Fn(f64) -> f64 {
    let places = places.to_vec();
    let count = places.len();
    let width: Vec<f64> = places.windows(2).map(|p| p[1].0 - p[0].0).collect();
    let rise: Vec<f64> = places.windows(2).map(|p| (p[1].1 - p[0].1) / (p[1].0 - p[0].0)).collect();
    // Between the pieces a and b.
    let inner = |a: usize, b: usize| {
        if rise[a] * rise[b] <= 0.0 {
            return 0.0;
        }
        let (first, second) = (2.0 * width[b] + width[a], width[b] + 2.0 * width[a]);
        (first + second) / (first / rise[a] + second / rise[b])
    };
    // At an open end, with the piece there and the next one.
    let end = |a: usize, b: usize| {
        let slope = ((2.0 * width[a] + width[b]) * rise[a] - width[a] * rise[b]) / (width[a] + width[b]);
        if slope * rise[a] <= 0.0 {
            0.0
        } else if rise[a] * rise[b] < 0.0 && slope.abs() > 3.0 * rise[a].abs() {
            3.0 * rise[a]
        } else {
            slope
        }
    };
    let slopes: Vec<f64> = (0..count)
        .map(|i| match i {
            _ if count == 2 => rise[0],
            0 if closed => inner(count - 2, 0),
            i if closed && i == count - 1 => inner(count - 2, 0),
            0 => end(0, 1),
            i if i == count - 1 => end(count - 2, count - 3),
            i => inner(i - 1, i),
        })
        .collect();
    move |s: f64| {
        if s < 0.0 {
            return places[0].1 + slopes[0] * s;
        }
        if s > 1.0 {
            return places[count - 1].1 + slopes[count - 1] * (s - 1.0);
        }
        let i = (0..count - 2).find(|i| s <= places[i + 1].0).unwrap_or(count - 2);
        let ((from, low), (to, high)) = (places[i], places[i + 1]);
        let h = to - from;
        let t = (s - from) / h;
        let (square, cube) = (t * t, t * t * t);
        (2.0 * cube - 3.0 * square + 1.0) * low
            + (cube - 2.0 * square + t) * h * slopes[i]
            + (3.0 * square - 2.0 * cube) * high
            + (cube - square) * h * slopes[i + 1]
    }
}

/// The sum from one mark to the next, so that no step runs over a joint or a place.
pub fn parted(mut marks: Vec<f64>, height: impl Fn(f64, f64) -> f64) -> f64 {
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    marks.windows(2).map(|ends| sum(ends[0], ends[1], |s| height(s, (ends[0] + ends[1]) / 2.0))).sum()
}

pub fn shares(places: &[(f64, f64)]) -> Vec<f64> {
    places.iter().map(|place| place.0).collect()
}

/// What goes along a full circle with radius p: with side -1 the rim of a disc, with 1 the foot of a pin.
fn ring(p: f64, side: f64, places: &[(f64, f64)]) -> f64 {
    let radius = law(places, true);
    TAU * parted(shares(places), |s, _| p * corner(radius(s)) + side * MOMENT * radius(s).powi(3))
}

/// What goes along straight edges and arcs around corners of 3 mm, given in walking order as lengths, each with "is an
/// arc".
fn walked(pieces: &[(f64, bool)], closed: bool, places: &[(f64, f64)]) -> f64 {
    let radius = law(places, closed);
    let length: f64 = pieces.iter().map(|piece| piece.0).sum();
    let mut joints = vec![0.0];
    for piece in pieces {
        joints.push(joints[joints.len() - 1] + piece.0 / length);
    }
    let marks = [joints.clone(), shares(places)].concat();
    length
        * parted(marks, |s, middle| {
            let piece = (0..pieces.len()).find(|i| middle < joints[i + 1]).expect("a piece");
            let bent = if pieces[piece].1 { MOMENT * radius(s).powi(3) / 3.0 } else { 0.0 };
            corner(radius(s)) - bent
        })
}

pub fn rounding(edges: &[u32], places: &[(f64, f64)]) -> Rounding {
    Rounding { edges: edges.to_vec(), radius: Radius::Along(places.to_vec()), smooth: false }
}

pub fn try_along(part: &mut Part, edges: &[u32], places: &[(f64, f64)]) -> Result<Part> {
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &[rounding(edges, places)], true)?;
    let done = Part::new(part.shapes.clone(), body);
    lies_on_its_surfaces(&done);
    Ok(done)
}

/// As `Part::lies_on_its_surfaces`. On a spline surface it walks from one place to the next, and only where that does not
/// lead to a near place it looks everywhere.
#[track_caller]
fn lies_on_its_surfaces(part: &Part) {
    let mesh = &part.body.mesh;
    let mut last = vec![None; part.shapes.surfaces.len()];
    for (triangle, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        let exact = &part.shapes.surfaces[*surface as usize];
        for p in [a, b, c, (a + b) * 0.5, (b + c) * 0.5, (c + a) * 0.5, (a + b + c) * (1.0 / 3.0)] {
            let limit = if matches!(exact, Surface::Spline(_)) { 0.0021 } else { geom::DISTANCE + 1e-5 };
            let near = match (exact, last[*surface as usize]) {
                (Surface::Spline(net), Some((u, v))) => Some(net.nearest_from(p, u, v)),
                _ => None,
            };
            let foot = near.filter(|foot| foot.distance.abs() <= limit).unwrap_or_else(|| exact.nearest(p));
            last[*surface as usize] = Some((foot.u, foot.v));
            assert!(foot.distance.abs() <= limit, "{} mm beside surface {surface} at {p:?}", foot.distance);
        }
    }
}

#[track_caller]
pub fn along(part: &mut Part, edges: &[u32], places: &[(f64, f64)]) -> Part {
    try_along(part, edges, places).unwrap_or_else(|error| panic!("{error:?}"))
}

/// The places walked from the other side.
pub fn turned(places: &[(f64, f64)]) -> Vec<(f64, f64)> {
    places.iter().rev().map(|&(s, radius)| (1.0 - s, radius)).collect()
}

/// The edges at these middles, at the height of the top, in the order of the middles.
pub fn in_order(part: &Part, place: Frame, middles: &[(f64, f64)]) -> Vec<u32> {
    let at = |&(x, y): &(f64, f64)| {
        let found = part.edges(|p| (place.local(p) - v(x, y, TOP)).length() < 1e-6);
        assert_eq!(found.len(), 1, "an edge at {x} {y}");
        found[0]
    };
    middles.iter().map(at).collect()
}

/// A plate with one corner of 3 mm radius and three sharp ones. The chain of two lines and the arc between them ends
/// square at two walls.
fn bent_outline() -> sketch::Border {
    let quarter = TAU / 4.0;
    outline(vec![
        line(v(0.0, 0.0, 0.0), v(17.0, 0.0, 0.0)),
        arc(17.0, 3.0, 3.0, 3.0 * quarter, 4.0 * quarter),
        line(v(20.0, 3.0, 0.0), v(20.0, 20.0, 0.0)),
        line(v(20.0, 20.0, 0.0), v(0.0, 20.0, 0.0)),
        line(v(0.0, 20.0, 0.0), v(0.0, 0.0, 0.0)),
    ])
}

const BENT_PIECES: [(f64, bool); 3] = [(17.0, false), (1.5 * PI, true), (17.0, false)];

fn bent_middles() -> [(f64, f64); 3] {
    let out = 3.0 * (PI / 4.0).cos();
    [(8.5, 0.0), (17.0 + out, 3.0 - out), (20.0, 11.5)]
}

/// All around the top of `rounded(20.0, 30.0, 3.0)`, from the corner at (-7, -15) on.
fn plate_middles() -> [(f64, f64); 8] {
    let out = 3.0 * (PI / 4.0).cos();
    let (x, y) = (7.0 + out, 12.0 + out);
    [(0.0, -15.0), (x, -y), (10.0, 0.0), (x, y), (0.0, 15.0), (-x, y), (-10.0, 0.0), (-x, -y)]
}

fn plate_pieces() -> [(f64, bool); 8] {
    let bend = (1.5 * PI, true);
    [(14.0, false), bend, (24.0, false), bend, (14.0, false), bend, (24.0, false), bend]
}

fn disc() -> (Part, Vec<u32>) {
    let part = Part::prism(&[circle(1.0, 2.0, 15.0)], 0.0, TOP);
    let rim = part.edges(|p| p.z == TOP);
    assert_eq!(rim.len(), 1);
    (part, rim)
}

fn pin_on_a_plate() -> (Part, Vec<u32>) {
    let mut shapes = Shapes::default();
    let plate = prism(&mut shapes, &[rectangle(40.0, 30.0)], 0.0, 4.0);
    let pin = prism(&mut shapes, &[circle(8.0, 0.0, 5.0)], 4.0, TOP);
    let body = body::join(&shapes, &[&plate, &pin]).expect("a body");
    let part = Part::new(shapes, body);
    let foot = part.edges(|p| p.z == 4.0 && (p.x - 8.0).hypot(p.y) < 5.1);
    assert_eq!(foot.len(), 1);
    (part, foot)
}

/// The edge of 20 mm of a box.
fn box_edge() -> (Part, Vec<u32>) {
    let part = Part::prism(&[rectangle(20.0, 30.0)], 0.0, TOP);
    let edge = part.edges(|p| p.z == TOP && p.y == 15.0);
    assert_eq!(edge.len(), 1);
    (part, edge)
}

const RISE_AND_FALL: [(f64, f64); 3] = [(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)];

#[test]
fn a_square_edge_of_a_box() {
    // (1 - pi/4) L (r0² + r0 r1 + r1²) / 3
    let straight = (1.0 - PI / 4.0) * 20.0 * 7.0 / 3.0;
    close(straight, 10.014752);
    let lists: [&[(f64, f64)]; 4] = [
        &[(0.0, 1.0), (1.0, 2.0)],
        &[(0.0, 1.0), (0.25, 1.25), (1.0, 2.0)],
        &[(0.0, 1.0), (0.4, 1.6), (1.0, 2.0)],
        &RISE_AND_FALL,
    ];
    for places in lists {
        let radius = law(places, false);
        let wanted = 20.0 * parted(shares(places), |s, _| corner(radius(s)));
        let (mut part, edge) = box_edge();
        let done = along(&mut part, &edge, places);
        takes(&part, &done, wanted);
        assert_eq!(done.topology.faces.len(), 7);
    }
    // The two lists on a straight line give the number of the table.
    for places in &lists[..2] {
        let (mut part, edge) = box_edge();
        let done = along(&mut part, &edge, places);
        takes(&part, &done, straight);
    }
}

#[test]
fn the_rim_of_a_disc_and_the_foot_of_a_pin() {
    let (mut part, rim) = disc();
    let done = along(&mut part, &rim, &RISE_AND_FALL);
    takes(&part, &done, ring(15.0, -1.0, &RISE_AND_FALL));

    let (mut part, foot) = pin_on_a_plate();
    let done = along(&mut part, &foot, &RISE_AND_FALL);
    takes(&part, &done, -ring(5.0, 1.0, &RISE_AND_FALL));
}

#[test]
fn along_lines_and_an_arc() {
    let lists: [&[(f64, f64)]; 3] = [
        &[(0.0, 1.0), (1.0, 2.0)],
        &[(0.0, 1.0), (0.5, 2.0), (1.0, 1.5)],
        &[(0.0, 0.8), (0.3, 1.6), (0.7, 1.0), (1.0, 2.0)],
    ];
    for places in lists {
        let mut part = Part::prism(&[bent_outline()], 0.0, TOP);
        let chain = in_order(&part, Frame::WORLD, &bent_middles());
        let done = along(&mut part, &chain, places);
        takes(&part, &done, walked(&BENT_PIECES, false, places));
    }
}

#[test]
fn all_around_a_rounded_plate() {
    let places = [(0.0, 1.0), (0.25, 2.0), (0.6, 1.2), (1.0, 1.0)];
    let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, TOP);
    let chain = in_order(&part, Frame::WORLD, &plate_middles());
    let done = along(&mut part, &chain, &places);
    takes(&part, &done, walked(&plate_pieces(), true, &places));
}

#[test]
fn walked_from_the_other_side() {
    let cases: [(_, Vec<(f64, f64)>, &[(f64, f64)], bool); 2] = [
        (bent_outline(), bent_middles().to_vec(), &[(0.0, 0.8), (0.3, 1.6), (0.7, 1.0), (1.0, 2.0)], false),
        (rounded(20.0, 30.0, 3.0), plate_middles().to_vec(), &[(0.0, 1.0), (0.25, 2.0), (0.6, 1.2), (1.0, 1.0)], true),
    ];
    for (border, middles, places, closed) in cases {
        let pieces = if closed { plate_pieces().to_vec() } else { BENT_PIECES.to_vec() };
        let mut part = Part::prism(&[border], 0.0, TOP);
        let chain = in_order(&part, Frame::WORLD, &middles);
        let back: Vec<u32> = chain.iter().rev().copied().collect();
        let one = along(&mut part, &chain, places);
        let other = along(&mut part, &back, &turned(places));
        takes(&part, &one, walked(&pieces, closed, places));
        takes(&part, &other, walked(&pieces, closed, places));
        assert_eq!(one.topology.faces.len(), other.topology.faces.len());
    }
}

/// The same radius at all places, and one that is 1e-7 mm larger in one place, give what `Constant` gives.
#[track_caller]
fn as_constant(mut part: Part, edges: Vec<u32>, radius: f64, closed: bool) {
    let constant = part.round(edges.clone(), radius);
    let taken = (part.volume() - constant.volume()).abs();
    for more in [0.0, 1e-7] {
        let places = if closed {
            vec![(0.0, radius), (0.5, radius + more), (1.0, radius)]
        } else {
            vec![(0.0, radius), (1.0, radius + more)]
        };
        let done = along(&mut part, &edges, &places);
        let off = (done.volume() - constant.volume()).abs();
        assert!(off <= 2e-5 * taken + 5e-5, "{off} mm³ from the constant one, {more} more");
        assert_eq!(done.topology.faces.len(), constant.topology.faces.len(), "{more} more");
    }
}

#[test]
fn the_same_radius_everywhere_on_lines_and_circles() {
    for radius in [0.4, 2.0] {
        let (part, edge) = box_edge();
        as_constant(part, edge, radius, false);
    }
    let (part, rim) = disc();
    as_constant(part, rim, 1.2, true);

    // Left and right turns, as in `rounds`.
    let bends = [
        (0.0, 0.0, 2.0),
        (30.0, 0.0, 6.0),
        (30.0, 12.0, 2.5),
        (17.0, 9.0, 3.0),
        (12.0, 24.0, 4.0),
        (5.0, 20.0, 5.0),
        (0.0, 22.0, 2.0),
    ];
    let part = Part::prism(&[soft(&bends).0], 0.0, TOP);
    let top = part.edges(|p| p.z == TOP);
    let chain = tangent_run(&part.shapes, &part.topology, top[0]).expect("a run");
    assert_eq!(chain.len(), 14);
    as_constant(part, chain, 1.0, true);
}

/// A pin of 3 mm that stands on a slanted floor, or one that is cut off by a slanted plane, as in `seams`.
fn slanted_pin(stands: bool) -> (Part, Vec<u32>) {
    let slope: f64 = 0.5;
    let frame = Frame::new(Vec3::ZERO, v(-slope.sin(), 0.0, slope.cos()), v(slope.cos(), 0.0, slope.sin()));
    let frame = frame.expect("a frame");
    let mut shapes = Shapes::default();
    let body: Result<Body> = if stands {
        let floor = placed(&mut shapes, frame, &[rectangle(40.0, 40.0)], -8.0, 0.0);
        let pin = prism(&mut shapes, &[circle(0.0, 0.0, 3.0)], -4.0, 12.0);
        body::join(&shapes, &[&floor, &pin])
    } else {
        let air = placed(&mut shapes, frame, &[rectangle(40.0, 40.0)], 0.0, 30.0);
        let pin = prism(&mut shapes, &[circle(0.0, 0.0, 3.0)], -10.0, 5.0);
        body::cut(&shapes, &pin, &[&air])
    };
    let part = Part::new(shapes, body.expect("a body"));
    let all = part.topology.edges.iter().enumerate();
    let ellipses = all.filter(|(_, edge)| matches!(edge.curve.curve, Curve::Ellipse { .. }));
    let ellipses: Vec<u32> = ellipses.map(|(number, _)| number as u32).collect();
    assert_eq!(ellipses.len(), 1);
    (part, ellipses)
}

#[test]
fn the_same_radius_everywhere_on_other_curves() {
    for (stands, radius) in [(true, 1.0), (false, 0.2)] {
        let (part, edges) = slanted_pin(stands);
        as_constant(part, edges, radius, true);
    }
    // A quarter of a disc or so whose wall is a spline, as in `open`.
    let round = arc(0.0, 0.0, 10.0, 0.0, 1.2).to_spline();
    let (start, end) = round.domain();
    let (first, last) = (round.point(start), round.point(end));
    let wall = geom::Segment { curve: Curve::Spline(round.into()), start, end };
    let part = Part::prism(&[outline(vec![line(Vec3::ZERO, first), wall, line(last, Vec3::ZERO)])], 0.0, 5.0);
    let edge = part.edges(|p| p.z == 5.0 && (p.x.hypot(p.y) - 10.0).abs() < 1e-6);
    assert_eq!(edge.len(), 1);
    as_constant(part, edge, 1.5, false);
}

/// A place of an edge, with the two directions from it along the faces beside it, both square to the edge.
struct Section {
    at: Vec3,
    one: Vec3,
    other: Vec3,
}

impl Section {
    /// On the arc of the ball that rests here: 0 on the first face, a quarter turn on the other.
    fn point(&self, radius: f64, angle: f64) -> Vec3 {
        self.at + self.one * (radius * (1.0 - angle.sin())) + self.other * (radius * (1.0 - angle.cos()))
    }
}

/// The normal of the new face at p, out of the body. The point has to lie on one.
#[track_caller]
fn normal_at(done: &Part, p: Vec3) -> Vec3 {
    let new = done.topology.faces.iter().filter_map(|face| {
        let surface = &done.shapes.surfaces[face.surface as usize];
        if !matches!(surface, Surface::Spline(_)) {
            return None;
        }
        let foot = surface.nearest(p);
        let gap = (surface.point(foot.u, foot.v) - p).length();
        let normal = surface.normal(foot.u, foot.v)?;
        Some((gap, if face.reversed { normal * -1.0 } else { normal }))
    });
    let (gap, normal) = new.min_by(|a, b| a.0.total_cmp(&b.0)).expect("a new face");
    assert!(gap < 2e-5, "{p:?} is {gap} mm away from the rounding");
    normal
}

/// The faces just before and just after a place bend the same way, at a quarter, half and three quarters of the arc.
/// `section` and `radius` are given for the share of the length.
#[track_caller]
fn no_crease(done: &Part, length: f64, share: f64, section: impl Fn(f64) -> Section, radius: impl Fn(f64) -> f64) {
    for quarter in [1.0, 2.0, 3.0] {
        let angle = quarter * PI / 8.0;
        let [before, after] = [-1e-4, 1e-4].map(|way| {
            let s = (share + way / length).rem_euclid(1.0);
            normal_at(done, section(s).point(radius(s), angle))
        });
        let turn = before.cross(after).length().atan2(before.dot(after));
        assert!(turn < 1e-3, "a crease of {turn} at the share {share}, {quarter} quarters along the arc");
    }
}

/// The place of an edge at a share of its length, from the start of its curve.
fn place(part: &Part, edge: u32, share: f64) -> Vec3 {
    let curve = &part.topology.edges[edge as usize].curve;
    curve.curve.point(curve.start + (curve.end - curve.start) * share)
}

#[test]
fn no_crease_on_one_edge() {
    let down = v(0.0, 0.0, -1.0);
    let places = [(0.0, 1.0), (0.4, 1.6), (1.0, 2.0)];
    let (mut part, edge) = box_edge();
    let done = along(&mut part, &edge, &places);
    let section = |s| Section { at: place(&part, edge[0], s), one: v(0.0, -1.0, 0.0), other: down };
    for share in [0.4, 0.75] {
        no_crease(&done, 20.0, share, section, law(&places, false));
    }

    let (mut part, rim) = disc();
    let done = along(&mut part, &rim, &RISE_AND_FALL);
    let section = |s| {
        let at = place(&part, rim[0], s);
        let inward = v(1.0 - at.x, 2.0 - at.y, 0.0) * (1.0 / 15.0);
        Section { at, one: inward, other: down }
    };
    // Where the circle closes, a quarter of the way and halfway.
    for share in [0.0, 0.25, 0.5] {
        no_crease(&done, TAU * 15.0, share, section, law(&RISE_AND_FALL, true));
    }
}

/// The joints stand at places where the radius has its largest or smallest value: there its slope is 0. A line and an
/// arc meet with a crease where the radius changes, as their cross-sections turn about different axes.
#[test]
fn no_crease_at_a_joint() {
    let length = 34.0 + 1.5 * PI;
    let [first, second] = [17.0 / length, (17.0 + 1.5 * PI) / length];
    let places = [(0.0, 1.0), (first, 2.0), ((first + second) / 2.0, 1.5), (second, 1.0), (1.0, 2.0)];
    let mut part = Part::prism(&[bent_outline()], 0.0, TOP);
    let chain = in_order(&part, Frame::WORLD, &bent_middles());
    let done = along(&mut part, &chain, &places);
    takes(&part, &done, walked(&BENT_PIECES, false, &places));
    let section = |s: f64| {
        let walked = s * length;
        let (at, out) = if walked <= 17.0 {
            (v(walked, 0.0, TOP), v(0.0, -1.0, 0.0))
        } else if walked <= 17.0 + 1.5 * PI {
            let angle = (walked - 17.0) / 3.0 - PI / 2.0;
            let out = v(angle.cos(), angle.sin(), 0.0);
            (v(17.0, 3.0, TOP) + out * 3.0, out)
        } else {
            (v(20.0, 3.0 + walked - 17.0 - 1.5 * PI, TOP), v(1.0, 0.0, 0.0))
        };
        Section { at, one: out * -1.0, other: v(0.0, 0.0, -1.0) }
    };
    for share in [first, (first + second) / 2.0, second] {
        no_crease(&done, length, share, section, law(&places, false));
    }
}

#[test]
fn an_edge_that_ends_in_a_slanted_face_with_a_changing_radius() {
    // The wall at the end leans out by 0.6 mm for each mm away from the edge.
    let corners = [(0.0, 0.0), (20.0, 0.0), (26.0, 10.0), (0.0, 10.0)];
    for places in [&[(0.0, 1.0), (1.0, 2.0)][..], &[(0.0, 1.0), (0.5, 1.2), (1.0, 2.0)]] {
        let mut part = Part::prism(&[polygon(&corners)], 0.0, TOP);
        let edge = part.edges(|p| p.z == TOP && p.y == 0.0);
        assert_eq!(edge.len(), 1);
        // `places` count from x = 0. The radius goes on beyond x = 20.
        let at_x = law(places, false);
        let radius = |x: f64| at_x(x / 20.0);
        let from_far = part.topology.edges[edge[0] as usize].curve.start_point().x > 10.0;
        let given = if from_far { turned(places) } else { places.to_vec() };
        let done = along(&mut part, &edge, &given);

        let square = 20.0 * parted(shares(places), |s, _| corner(at_x(s)));
        // Where the wall meets the far end of the cross-section.
        let (mut low, mut high) = (20.0, 30.0);
        for _ in 0..60 {
            let middle = (low + high) / 2.0;
            if (middle - 20.0) / 0.6 < radius(middle) { low = middle } else { high = middle }
        }
        // Beyond x = 20 only the part of the cross-section from y = (x - 20) / 0.6 on is there. With w = r - y it is
        // the integral of r - sqrt(r² - w²) from 0 to u.
        let beyond = sum(20.0, low, |x| {
            let r = radius(x);
            let u = (r - (x - 20.0) / 0.6).max(0.0);
            r * u - (u * (r * r - u * u).sqrt() + r * r * (u / r).asin()) / 2.0
        });
        takes(&part, &done, square + beyond);
        assert_eq!(done.topology.faces.len(), 7);
        // Half a millimetre beyond the end the face still follows the radius.
        let section = Section { at: v(20.5, 0.0, TOP), one: v(0.0, 1.0, 0.0), other: v(0.0, 0.0, -1.0) };
        normal_at(&done, section.point(radius(20.5), PI / 8.0));
    }
}

#[test]
fn an_inner_edge_gets_material_with_a_changing_radius() {
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 5.0), (8.0, 5.0), (8.0, 18.0), (0.0, 18.0)];
    let mut part = Part::prism(&[polygon(&corners)], 0.0, TOP);
    let edge = part.edges(|p| p.x == 8.0 && p.y == 5.0);
    let done = along(&mut part, &edge, &[(0.0, 1.0), (1.0, 2.5)]);
    takes(&part, &done, -TOP * (1.0 - PI / 4.0) * (1.0 + 2.5 + 6.25) / 3.0);
    assert_eq!(done.topology.faces.len(), 9);
}

#[test]
fn turned_in_space() {
    let tilted = Frame::new(v(100.0, -50.0, 20.0), v(1.0, 2.0, 3.0), v(1.0, 1.0, -1.0)).expect("a frame");
    let on_it = |borders: &[sketch::Border]| {
        let mut shapes = Shapes::default();
        let body = placed(&mut shapes, tilted, borders, 0.0, TOP);
        Part::new(shapes, body)
    };

    let places = [(0.0, 0.8), (0.3, 1.6), (0.7, 1.0), (1.0, 2.0)];
    let run = || {
        let mut part = on_it(&[bent_outline()]);
        let chain = in_order(&part, tilted, &bent_middles());
        let done = along(&mut part, &chain, &places);
        takes(&part, &done, walked(&BENT_PIECES, false, &places));
        done.body
    };
    assert_eq!(run(), run());

    let mut part = on_it(&[circle(1.0, 2.0, 15.0)]);
    let rim = part.edges(|p| (tilted.local(p).z - TOP).abs() < 1e-6);
    let done = along(&mut part, &rim, &RISE_AND_FALL);
    takes(&part, &done, ring(15.0, -1.0, &RISE_AND_FALL));
}

/// The error of roundings that must not happen. The body stays as it is.
#[track_caller]
fn error_of(part: &mut Part, roundings: &[Rounding]) -> num::Error {
    let before = part.body.clone();
    let done = fillet(&mut part.shapes, &part.body, &part.topology, roundings, true);
    assert_eq!(part.body, before);
    done.err().expect("no rounding")
}

#[track_caller]
fn wrong(part: &mut Part, edges: &[u32], places: &[(f64, f64)]) {
    let error = error_of(part, &[rounding(edges, places)]);
    assert_eq!(error.fault, Fault::Argument, "{places:?} along {edges:?}: {error}");
}

#[test]
fn places_that_are_no_list() {
    let (mut part, edge) = box_edge();
    let lists: [&[(f64, f64)]; 8] = [
        &[],
        &[(0.0, 1.0)],
        &[(0.1, 1.0), (1.0, 2.0)],
        &[(0.0, 1.0), (0.9, 2.0)],
        &[(0.0, 1.0), (1.1, 2.0)],
        &[(0.0, 1.0), (0.5, 2.0), (0.5, 1.5), (1.0, 1.0)],
        &[(0.0, 1.0), (0.6, 2.0), (0.4, 1.5), (1.0, 1.0)],
        &[(0.0, 1.0), (f64::NAN, 2.0), (1.0, 1.0)],
    ];
    for places in lists {
        wrong(&mut part, &edge, places);
    }
}

#[test]
fn edges_that_are_no_chain() {
    let places = [(0.0, 1.0), (1.0, 2.0)];
    let (mut part, edge) = box_edge();
    let opposite = part.edges(|p| p.z == TOP && p.y.abs() == 15.0);
    assert_eq!(opposite.len(), 2);
    wrong(&mut part, &opposite, &places);
    wrong(&mut part, &[edge[0], edge[0]], &places);
    let twice = [rounding(&edge, &places), rounding(&edge, &places)];
    assert_eq!(error_of(&mut part, &twice).fault, Fault::Argument);

    let mut part = Part::prism(&[bent_outline()], 0.0, TOP);
    let chain = in_order(&part, Frame::WORLD, &bent_middles());
    wrong(&mut part, &[chain[0], chain[2], chain[1]], &places);

    let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, TOP);
    let mut chain = in_order(&part, Frame::WORLD, &plate_middles());
    chain.swap(2, 4);
    wrong(&mut part, &chain, &[(0.0, 1.0), (0.5, 2.0), (1.0, 1.0)]);
}

#[test]
fn a_closed_chain_with_different_ends() {
    let lists: [&[(f64, f64)]; 2] = [&[(0.0, 1.0), (1.0, 2.0)], &[(0.0, 1.0), (0.5, 2.0), (1.0, 1.5)]];
    for places in lists {
        let (mut part, rim) = disc();
        wrong(&mut part, &rim, places);
        let mut part = Part::prism(&[rounded(20.0, 30.0, 3.0)], 0.0, TOP);
        let chain = in_order(&part, Frame::WORLD, &plate_middles());
        wrong(&mut part, &chain, places);
    }
}

#[test]
fn a_radius_that_is_none() {
    let (mut part, edge) = box_edge();
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let lists: [&[(f64, f64)]; 3] =
            [&[(0.0, bad), (1.0, 1.0)], &[(0.0, 1.0), (1.0, bad)], &[(0.0, 1.0), (0.5, bad), (1.0, 1.0)]];
        for places in lists {
            let error = error_of(&mut part, &[rounding(&edge, places)]);
            assert_eq!(error.fault, Fault::Refused, "{places:?}: {error}");
            assert!(error.to_string().contains("a rounding with a radius of"), "{places:?}: {error}");
        }
    }
}

/// No ball of that size touches both faces, as with a constant radius: refused.
#[test]
fn a_changing_radius_larger_than_its_face() {
    // The wall below the edge is 6 mm high.
    let mut part = Part::prism(&[rectangle(40.0, 40.0)], 1.0, 7.0);
    let edge = part.edges(|p| p.z > 6.0 && p.y > 19.0);
    for places in [[(0.0, 6.1), (1.0, 6.1)], [(0.0, 1.0), (1.0, 6.5)]] {
        let error = error_of(&mut part, &[rounding(&edge, &places)]);
        assert_eq!(error.fault, Fault::Refused, "{places:?}: {error}");
    }
    // A ball larger than the disc.
    let mut part = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, TOP);
    let rim = part.edges(|p| p.z == TOP);
    let error = error_of(&mut part, &[rounding(&rim, &[(0.0, 5.5), (0.5, 5.6), (1.0, 5.5)])]);
    assert_eq!(error.fault, Fault::Refused, "{error}");
}
