// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! All places where two shapes are nearest to each other, or where the way between them is square to both.

use super::spots::{Pair, Patch, Root, Values, roots};
use crate::crossing::window_net;
use crate::spline::basis::{smooth_parts, spans};
use crate::spline::net::Piece;
use crate::{Curve, Segment, Spline, SplineSurface, Surface, angle_near};
use num::{Error, Result, Vec3};

/// Places of which both points are this near to those of another one are the same, in millimetres.
const SAME: f64 = 1e-6;
/// Where the shapes only nearly run side by side, one place is found several times, this far apart at most.
const BLURRED: f64 = 1e-2;

/// What `near` looks at.
#[derive(Clone, Copy, Debug)]
pub enum Shape<'a> {
    /// One point.
    Point(Vec3),
    /// A piece of a curve, with its ends.
    Curve(&'a Segment),
    /// The part of a surface between the first and last u and the first and last v, with its borders.
    Surface(&'a Surface, [f64; 4]),
}

/// A place on both shapes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The points on the first and on the second shape.
    pub points: [Vec3; 2],
    /// Their parameters: u and v on a surface, the parameter and 0 on a curve, twice 0 on a point.
    pub at: [[f64; 2]; 2],
    /// From one point to the other, in millimetres.
    pub distance: f64,
    /// The way between the points is square to both shapes.
    pub square: bool,
    /// Everything close by is farther apart, or as far.
    pub lowest: bool,
}

/// What `near` finds.
#[derive(Clone, Debug, PartialEq)]
pub struct Near {
    /// All places that are square, lowest or both, the nearest first.
    pub spots: Vec<Spot>,
    /// Examples of places in lines or areas where the distance stays the same, as between parallel lines or where two
    /// surfaces cross. Sorted in the same way.
    pub level: Vec<Spot>,
}

impl Near {
    /// Where both shapes are nearest to each other.
    pub fn nearest(&self) -> Option<&Spot> {
        let first = self.spots.first().into_iter().chain(self.level.first());
        first.min_by(|a, b| a.distance.total_cmp(&b.distance))
    }
}

/// Finds every place where two shapes are nearer to each other than everything around, borders and corners included, and
/// every place where the way between them is square to both, also when it is the longest one or a saddle.
///
/// The search drops only what the hulls of the control points prove to be empty, so nothing is lost by starting in the
/// wrong place. An error when the shapes run so closely side by side that it would take too long.
pub fn near(a: Shape, b: Shape) -> Result<Near> {
    let (nets, mut seen) = ([Net::new(a)?, Net::new(b)?], 0);
    let sides = [nets[0].side(), nets[1].side()];
    let mut found: Vec<(Spot, bool, bool)> = Vec::new();
    for one in sides[0].inner.iter().chain(&sides[0].border) {
        for two in sides[1].inner.iter().chain(&sides[1].border) {
            for Root { at, blurred, level } in roots([one, two], &mut seen)? {
                let places = [[at[0], at[1]], [at[2], at[3]]];
                let points = [nets[0].point(places[0]), nets[1].point(places[1])];
                let same = |k: usize, spot: &Spot| (spot.points[k] - points[k]).length() <= SAME;
                if found.iter().any(|(spot, vague, _)| same(0, spot) && same(1, spot) && (blurred || !vague)) {
                    continue;
                }
                let way = points[0] - points[1];
                let square = (0..2).all(|k| nets[k].is_square(places[k], way));
                let around = [sides[0].around(&nets[0], places[0]), sides[1].around(&nets[1], places[1])];
                let lowest = around[0].iter().all(|(one, u)| {
                    around[1].iter().all(|(two, v)| Pair::new([one, two]).is_lowest(&[u[0], u[1], v[0], v[1]]))
                });
                if square || lowest {
                    let at = [nets[0].own(places[0]), nets[1].own(places[1])];
                    found.push((Spot { points, at, distance: way.length(), square, lowest }, blurred, level));
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.distance.total_cmp(&b.0.distance));
    Ok(sorted(found))
}

/// Leaves one of each place that was found several times because it is blurred.
fn sorted(found: Vec<(Spot, bool, bool)>) -> Near {
    let mut near = Near { spots: Vec::new(), level: Vec::new() };
    let apart = |a: &Spot, b: &Spot| (0..2).map(|k| (a.points[k] - b.points[k]).length()).fold(0.0, f64::max);
    // The sharp ones first
    for (spot, blurred, level) in found.iter().filter(|f| !f.1).chain(found.iter().filter(|f| f.1)) {
        if *level {
            near.level.push(*spot);
        } else if !blurred || near.spots.iter().all(|other| apart(other, spot) > BLURRED) {
            near.spots.push(*spot);
        }
    }
    for list in [&mut near.spots, &mut near.level] {
        list.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    }
    near
}

/// A shape as an exact spline.
enum Net<'a> {
    Point(Vec3),
    Curve(&'a Segment, Spline),
    Surface(&'a Surface, SplineSurface),
}

/// The smooth pieces of a shape, and those of its borders and kinks: lines and points.
struct Side<'a> {
    inner: Vec<Patch<'a>>,
    border: Vec<Patch<'a>>,
}

impl<'a> Net<'a> {
    fn new(shape: Shape<'a>) -> Result<Net<'a>> {
        match shape {
            Shape::Point(point) if point.length().is_finite() => Ok(Net::Point(point)),
            Shape::Point(_) => Err(Error::refused("a point is not a number")),
            Shape::Curve(segment) => {
                segment.checked()?;
                let (low, high) = (segment.start.min(segment.end), segment.start.max(segment.end));
                if !(low.is_finite() && high.is_finite() && low < high) {
                    return Err(Error::refused("a curve needs two different ends"));
                }
                let net = Segment { curve: segment.curve.clone(), start: low, end: high }.to_spline();
                net.check().map_err(Error::refused)?;
                Ok(Net::Curve(segment, net))
            }
            Shape::Surface(surface, window) => {
                surface.check().map_err(Error::refused)?;
                let [a, b, c, d] = window;
                if window.iter().any(|x| !x.is_finite()) || a >= b || c >= d {
                    return Err(Error::refused("a surface needs a first and a last u and v"));
                }
                if let Surface::Spline(spline) = surface {
                    let ((from, to), (first, last)) = (spline.domain_u(), spline.domain_v());
                    if a < from || b > to || c < first || d > last {
                        return Err(Error::refused("the window leaves the spline surface"));
                    }
                }
                let net = window_net(surface, window);
                net.check().map_err(Error::refused)?;
                Ok(Net::Surface(surface, net))
            }
        }
    }

    fn point(&self, at: [f64; 2]) -> Vec3 {
        match self {
            Net::Point(point) => *point,
            Net::Curve(_, net) => net.point(at[0]),
            Net::Surface(_, net) => net.point(at[0], at[1]),
        }
    }

    /// The parameters of the shape itself: the net of a round one has nearly the angles.
    fn own(&self, at: [f64; 2]) -> [f64; 2] {
        match self {
            Net::Point(_) => [0.0; 2],
            Net::Curve(segment, net) => match &segment.curve {
                Curve::Line { .. } | Curve::Spline(_) => at,
                _ if at[0] == segment.start || at[0] == segment.end => at,
                curve => [angle_near(curve.nearest(net.point(at[0])), at[0]), 0.0],
            },
            Net::Surface(surface, net) => match surface {
                Surface::Plane { .. } | Surface::Spline(_) => at,
                surface => {
                    let foot = surface.nearest(net.point(at[0], at[1]));
                    // At a pole every angle is right
                    let v = if let Surface::Torus { .. } = surface { angle_near(foot.v, at[1]) } else { foot.v };
                    let u = angle_near(foot.u, at[0]);
                    if (surface.point(at[0], v) - surface.point(u, v)).length() <= 1e-12 { [at[0], v] } else { [u, v] }
                }
            },
        }
    }

    /// Is the way square to the shape at this place?
    fn is_square(&self, at: [f64; 2], way: Vec3) -> bool {
        let nothing = 1e-7 * way.length() + 1e-9;
        match self {
            Net::Point(_) => true,
            Net::Curve(_, net) => {
                let (first, last) = net.domain();
                let back = net.reversed().derivatives(first + last - at[0])[1];
                let sides = [net.derivatives(at[0])[1], back];
                sides.iter().all(|side| side.unit().is_some_and(|side| side.dot(way).abs() <= nothing))
            }
            Net::Surface(_, net) => match net.normal(at[0], at[1]) {
                Some(normal) => normal.cross(way).length() <= nothing,
                None => way.length() <= 1e-9,
            },
        }
    }

    fn side(&'a self) -> Side<'a> {
        let spot = |point: Vec3, at: [f64; 2]| {
            let net = vec![crate::spline::net::Weighted::new(point, 1.0)];
            let piece = Piece { net, count_u: 1, count_v: 1, window: [at[0], at[0], at[1], at[1]] };
            let mut values = [Vec3::ZERO; 6];
            values[0] = point;
            Patch { piece, at: Box::new(move |_| values) }
        };
        match self {
            Net::Point(point) => Side { inner: vec![spot(*point, [0.0; 2])], border: Vec::new() },
            Net::Curve(_, net) => {
                let ends = smooth_parts(&net.knots, net.degree);
                let border = ends.into_iter().map(|t| spot(net.point(t), [t, 0.0])).collect();
                Side { inner: line(net.clone(), None), border }
            }
            Net::Surface(_, net) => {
                let (us, vs) = (smooth_parts(&net.knots_u, net.degree_u), smooth_parts(&net.knots_v, net.degree_v));
                let mut border = Vec::new();
                for &u in &us {
                    border.extend(vs.iter().map(|&v| spot(net.point(u, v), [u, v])));
                    border.extend(line(net.line_at_u(u), Some((true, u))));
                }
                for &v in &vs {
                    border.extend(line(net.line_at_v(v), Some((false, v))));
                }
                // A side that is only a point is one already
                border.retain(|patch| {
                    let (u, v) = patch.piece.extent();
                    patch.piece.net.len() == 1 || u.max(v) > 1e-9
                });
                let pieces = net.pieces_net();
                let (spans_u, spans_v) = (pieces.spans_u.clone(), pieces.spans_v.clone());
                let mut inner = Vec::new();
                for (i, &a) in spans_u.iter().enumerate() {
                    for (j, &b) in spans_v.iter().enumerate() {
                        let at = move |[u, v]: [f64; 2]| -> Values {
                            let d = net.derivatives_in(a, b, u, v);
                            [d.point, d.u, d.v, d.uu, d.uv, d.vv]
                        };
                        inner.push(Patch { piece: pieces.piece(i, j), at: Box::new(at) });
                    }
                }
                Side { inner, border }
            }
        }
    }
}

/// The pieces of a curve. On a surface it runs along v at a fixed u (`true`), or along u at a fixed v.
fn line<'a>(net: Spline, fixed: Option<(bool, f64)>) -> Vec<Patch<'a>> {
    let steps = spans(&net.knots, net.degree);
    let pieces = net.pieces();
    let net = std::rc::Rc::new(net);
    let patch = |(mut piece, span): (Piece, usize)| {
        let net = net.clone();
        let along_v = matches!(fixed, Some((true, _)));
        if let Some((_, other)) = fixed {
            let [from, to, ..] = piece.window;
            piece.window = if along_v { [other, other, from, to] } else { [from, to, other, other] };
        }
        if along_v {
            (piece.count_u, piece.count_v) = (1, piece.count_u);
        }
        let at = move |at: [f64; 2]| -> Values {
            let [point, one, two] = net.derivatives_in(span, at[usize::from(along_v)]);
            let zero = Vec3::ZERO;
            if along_v { [point, zero, one, zero, zero, two] } else { [point, one, zero, two, zero, zero] }
        };
        Patch { piece, at: Box::new(at) }
    };
    pieces.into_iter().zip(steps).map(patch).collect()
}

impl<'a> Side<'a> {
    /// The pieces that hold a place, with its parameters there: at a knot, at the seam of a closed shape and at a pole
    /// there are several.
    fn around(&self, net: &Net, at: [f64; 2]) -> Vec<(&Patch<'a>, [f64; 2])> {
        let point = net.point(at);
        // The same place at the other end, when the shape is closed
        let ends = match net {
            Net::Point(_) => [None, None],
            Net::Curve(_, net) => [net.is_closed().then(|| net.domain()), None],
            Net::Surface(_, net) => {
                [net.is_closed_u().then(|| net.domain_u()), net.is_closed_v().then(|| net.domain_v())]
            }
        };
        let mut places = vec![at];
        for (k, end) in ends.iter().enumerate() {
            let Some((low, high)) = *end else { continue };
            let edge = 1e-9 * (high - low);
            for i in 0..places.len() {
                let mut other = places[i];
                if other[k] <= low + edge {
                    other[k] = high;
                } else if other[k] >= high - edge {
                    other[k] = low;
                } else {
                    continue;
                }
                places.push(other);
            }
        }
        let mut result = Vec::new();
        for patch in &self.inner {
            let [a, b, c, d] = patch.piece.window;
            let holds = |t: f64, low: f64, high: f64| {
                let edge = 1e-9 * (high - low);
                t >= low - edge && t <= high + edge
            };
            for place in &places {
                if holds(place[0], a, b) && holds(place[1], c, d) {
                    result.push((patch, *place));
                }
            }
            if patch.piece.count_v == 1 {
                continue;
            }
            // A side of the piece that is one point, and that point is the place
            let corners = [[[a, c], [b, c]], [[a, d], [b, d]], [[a, c], [a, d]], [[b, c], [b, d]]];
            for [from, to] in corners {
                let along = |share: f64| [from[0] + (to[0] - from[0]) * share, from[1] + (to[1] - from[1]) * share];
                if [0.0, 0.5, 1.0].iter().all(|&share| ((patch.at)(along(share))[0] - point).length() <= 1e-9) {
                    result.extend([0.0, 0.25, 0.5, 0.75, 1.0].map(|share| (patch, along(share))));
                }
            }
        }
        result
    }
}
