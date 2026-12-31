// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a trial is made of, in numbers that our kernel, OpenCascade and OpenSCAD build alike.
//!
//! `cases/judges/ops/boolean-trials.py` reads the same numbers, so a word that changes here changes there.

use body::{Body, Shapes};
use feature::{Axis, End, Extrude};
use geom::{Curve, Frame, Segment, Spline};
use num::{Error, Result, Vec2, Vec3};
use sketch::Border;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// A solid: its kind, seven numbers for its place, then its sizes.
///
/// The place is the origin, the axis of a turn and its angle in degrees. All kinds stand on the plane z = 0 of their
/// place, but the ball and the ring, which lie around its origin.
///
/// | Kind | Sizes |
/// | --- | --- |
/// | `box` | x, y, z |
/// | `rod` | radius, height |
/// | `cone` | radius below, radius above, height |
/// | `ball` | radius |
/// | `ring` | radius of its middle, radius of the tube |
/// | `prism` | height, then x and y of each corner, counter-clockwise |
/// | `letter` | height, how many corners the outer border has, those, then those of a hole, all counter-clockwise |
/// | `slot` | height, radius of the ends, distance between their middles along x |
/// | `spline` | height, then x and y of the points that pull a closed curve of degree 3 with a corner at the first |
/// | `sector` | height, inner and outer radius, the angles in degrees where it begins and ends |
/// | `strip` | height, count of pull points, where the piece begins and ends on their curve, x and y of the points that
/// pull an open curve of degree 3, then corners from the end of the piece back to its start |
///
/// The judges do not know `sector` and `strip` yet; only the second list of families uses them.
#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub kind: String,
    pub numbers: Vec<f64>,
}

/// How many numbers the place takes.
pub const PLACE: usize = 7;

fn v(n: &[f64]) -> Vec3 {
    Vec3::new(n[0], n[1], n[2])
}

/// A vector turned around an axis of length 1. Quarters of a turn are exact.
pub fn turned(p: Vec3, axis: Vec3, degrees: f64) -> Vec3 {
    let (sin, cos) = match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        other => other.to_radians().sin_cos(),
    };
    p * cos + axis.cross(p) * sin + axis * (axis.dot(p) * (1.0 - cos))
}

impl Solid {
    pub fn new(kind: &str, sizes: &[f64]) -> Solid {
        let numbers = [&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], sizes].concat();
        Solid { kind: kind.to_string(), numbers }
    }

    pub fn sizes(&self) -> &[f64] {
        &self.numbers[PLACE..]
    }

    pub fn frame(&self) -> Frame {
        let axis = v(&self.numbers[3..]).unit().unwrap_or(Vec3::Z);
        let turn = |way: Vec3| turned(way, axis, self.numbers[6]);
        Frame { origin: v(&self.numbers), x: turn(Vec3::X), y: turn(Vec3::Y), z: turn(Vec3::Z) }
    }

    pub fn at(mut self, origin: Vec3) -> Solid {
        self.numbers[..3].copy_from_slice(&[origin.x, origin.y, origin.z]);
        self
    }

    pub fn shifted(&self, by: Vec3) -> Solid {
        self.clone().at(v(&self.numbers) + by)
    }

    /// Turned about the axis through its own origin.
    pub fn around(mut self, axis: Vec3, degrees: f64) -> Solid {
        self.numbers[3..PLACE].copy_from_slice(&[axis.x, axis.y, axis.z, degrees]);
        self
    }

    /// The same solid after a turn about an axis of length 1 through the origin of space.
    pub fn carried(&self, axis: Vec3, degrees: f64) -> Solid {
        // Two turns one after the other, as quaternions.
        let half = |axis: Vec3, degrees: f64| {
            let (sin, cos) = (degrees.to_radians() / 2.0).sin_cos();
            (cos, axis * sin)
        };
        let (a, u) = half(axis, degrees);
        let (b, w) = half(v(&self.numbers[3..]).unit().unwrap_or(Vec3::Z), self.numbers[6]);
        let (real, way) = (a * b - u.dot(w), w * a + u * b + u.cross(w));
        let angle = 2.0 * way.length().atan2(real);
        let moved = self.clone().at(turned(v(&self.numbers), axis, degrees));
        match way.unit() {
            Some(axis) if way.length() > 1e-12 => moved.around(axis, angle.to_degrees()),
            _ => moved.around(Vec3::Z, 0.0),
        }
    }

    pub fn build(&self, shapes: &mut Shapes) -> Result<Body> {
        let (place, n) = (self.frame(), self.sizes());
        let end = |height: f64, radius: f64| End { centre: place.point(Vec3::Z * height), radius };
        let raise = |shapes: &mut Shapes, borders: &[Border], height: f64| {
            let step = Extrude { place, borders, start: 0.0, end: height, taper: [0.0; 2], solid: true };
            feature::extrude(shapes, &step)
        };
        match self.kind.as_str() {
            "box" => raise(shapes, &[polygon(&[[0.0, 0.0], [n[0], 0.0], [n[0], n[1]], [0.0, n[1]]], true)], n[2]),
            "rod" => feature::cone(shapes, end(0.0, n[0]), end(n[1], n[0])),
            "cone" => feature::cone(shapes, end(0.0, n[0]), end(n[2], n[1])),
            "ball" => feature::sphere(shapes, place.origin, n[0]),
            "ring" => feature::torus(shapes, &Axis { origin: place.origin, direction: place.z }, n[0], n[1]),
            "prism" => raise(shapes, &[polygon(&corners(&n[1..]), true)], n[0]),
            "letter" => {
                let (outer, hole) = n[2..].split_at(2 * n[1] as usize);
                raise(shapes, &[polygon(&corners(outer), true), polygon(&corners(hole), false)], n[0])
            }
            "slot" => raise(shapes, &[slot(n[1], n[2])], n[0]),
            "spline" => raise(shapes, &[closed(&corners(&n[1..]))], n[0]),
            "sector" => raise(shapes, &[sector(n[1], n[2], n[3], n[4])], n[0]),
            "strip" => raise(shapes, &[strip(&n[1..])], n[0]),
            other => Err(Error::refused(format!("a solid of the kind {other}"))),
        }
    }
}

fn corners(n: &[f64]) -> Vec<[f64; 2]> {
    n.chunks(2).map(|p| [p[0], p[1]]).collect()
}

fn line(a: [f64; 2], b: [f64; 2]) -> Segment {
    let [a, b] = [a, b].map(|p| Vec3::new(p[0], p[1], 0.0));
    let direction = (b - a).unit().expect("no two corners of a trial are the same");
    Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() }
}

fn polygon(corners: &[[f64; 2]], outer: bool) -> Border {
    let mut corners = corners.to_vec();
    if !outer {
        corners.reverse();
    }
    let count = corners.len();
    (0..count).map(|i| (i as u32, line(corners[i], corners[(i + 1) % count]))).collect()
}

fn slot(r: f64, long: f64) -> Border {
    let arc = |x: f64, start: f64| {
        let frame = Frame { origin: Vec3::X * x, ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius: r }, start, end: start + PI }
    };
    let parts = [line([0.0, -r], [long, -r]), arc(long, -PI / 2.0), line([long, r], [0.0, r]), arc(0.0, PI / 2.0)];
    parts.into_iter().enumerate().map(|(i, part)| (i as u32, part)).collect()
}

/// Of degree 3, with knots at 0, 1, 2 ..., from the first point through the pull of the others back to the first.
fn closed(pull: &[[f64; 2]]) -> Border {
    let mut pull = pull.to_vec();
    pull.push(pull[0]);
    let spans = pull.len() - 3;
    vec![(0, Segment { curve: open(&pull), start: 0.0, end: spans as f64 })]
}

/// Of degree 3, with knots at 0, 1, 2 ..., from the first pull point to the last.
pub fn open(pull: &[[f64; 2]]) -> Curve {
    let points: Vec<Vec3> = pull.iter().map(|p| Vec3::new(p[0], p[1], 0.0)).collect();
    let spans = points.len() - 3;
    let knots = (0..points.len() + 4).map(|i| i.saturating_sub(3).min(spans) as f64).collect();
    Curve::Spline(Arc::new(Spline { degree: 3, knots, points, weights: Vec::new() }))
}

/// A piece of a ring-shaped area around the origin.
fn sector(r: f64, outer: f64, from: f64, to: f64) -> Border {
    let [from, to] = [from, to].map(f64::to_radians);
    let at = |r: f64, a: f64| [r * a.cos(), r * a.sin()];
    let arc = |radius: f64, start: f64, end: f64| Segment {
        curve: Curve::Circle { frame: Frame::WORLD, radius },
        start,
        end,
    };
    let parts =
        [line(at(r, from), at(outer, from)), arc(outer, from, to), line(at(outer, to), at(r, to)), arc(r, to, from)];
    parts.into_iter().enumerate().map(|(i, part)| (i as u32, part)).collect()
}

/// The piece of an open curve and straight lines from its end over the corners back to its start. The numbers are those
/// of a `strip` without the height.
fn strip(n: &[f64]) -> Border {
    let count = n[0] as usize;
    let (pull, back) = n[3..].split_at(2 * count);
    let curve = open(&corners(pull));
    let flat = |t: f64| {
        let p = curve.point(t);
        [p.x, p.y]
    };
    let mut way = vec![flat(n[2])];
    way.extend(corners(back));
    way.push(flat(n[1]));
    let mut parts = vec![Segment { curve: curve.clone(), start: n[1], end: n[2] }];
    parts.extend(way.windows(2).map(|two| line(two[0], two[1])));
    if strip_area(n) < 0.0 {
        parts.reverse();
        parts = parts.iter().map(Segment::reversed).collect();
    }
    parts.into_iter().enumerate().map(|(i, part)| (i as u32, part)).collect()
}

/// The area of a strip by Green's formula, positive when its border runs counter-clockwise. Along the curve x dy - y dx
/// is a polynomial of degree 5 between knots, which three points of Gauss give exactly.
fn strip_area(n: &[f64]) -> f64 {
    let count = n[0] as usize;
    let (pull, back) = n[3..].split_at(2 * count);
    let curve = open(&corners(pull));
    let (start, end) = (n[1], n[2]);
    let mut twice = 0.0;
    let mut from = start;
    while from < end {
        let to = (from.floor() + 1.0).min(end);
        let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
        for (place, weight) in [(-(0.6f64.sqrt()), 5.0 / 9.0), (0.0, 8.0 / 9.0), (0.6f64.sqrt(), 5.0 / 9.0)] {
            let [p, d, _] = curve.derivatives(middle + half * place);
            twice += weight * half * (p.x * d.y - p.y * d.x);
        }
        from = to;
    }
    let mut way = vec![curve.point(end)];
    way.extend(corners(back).iter().map(|c| Vec3::new(c[0], c[1], 0.0)));
    way.push(curve.point(start));
    twice += way.windows(2).map(|w| w[0].x * w[1].y - w[0].y * w[1].x).sum::<f64>();
    twice / 2.0
}

/// What an operation does with the solids: the first against the others, or all of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    Join,
    Cut,
    Common,
}

impl Work {
    pub const ALL: [Work; 3] = [Work::Join, Work::Cut, Work::Common];

    pub fn name(self) -> &'static str {
        match self {
            Work::Join => "join",
            Work::Cut => "cut",
            Work::Common => "common",
        }
    }

    pub fn run(self, shapes: &Shapes, bodies: &[&Body]) -> Result<Body> {
        match self {
            Work::Join => body::join(shapes, bodies),
            Work::Cut => body::cut(shapes, bodies[0], &bodies[1..]),
            Work::Common => body::common(shapes, bodies),
        }
    }
}

/// Several solids, and which kind of place they are in.
#[derive(Clone, Debug)]
pub struct Trial {
    /// The family and the number in it, `touching_17`.
    pub name: String,
    pub solids: Vec<Solid>,
}

impl Trial {
    /// Every solid with the table of all their surfaces.
    pub fn build(&self) -> Result<(Shapes, Vec<Body>)> {
        let mut shapes = Shapes::default();
        let bodies = self.solids.iter().map(|solid| solid.build(&mut shapes)).collect::<Result<_>>()?;
        Ok((shapes, bodies))
    }

    /// The name and the solids, one in each line, with every digit.
    pub fn text(&self) -> String {
        let mut text = format!("trial {}\n", self.name);
        for solid in &self.solids {
            let numbers: Vec<String> = solid.numbers.iter().map(|x| format!("{x:?}")).collect();
            text += &format!("solid {} {}\n", solid.kind, numbers.join(" "));
        }
        text
    }

    /// Back from the text.
    pub fn read(text: &str) -> Vec<Trial> {
        let mut trials: Vec<Trial> = Vec::new();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["trial", name] => trials.push(Trial { name: name.to_string(), solids: Vec::new() }),
                ["solid", kind, ref numbers @ ..] => {
                    let numbers = numbers.iter().map(|word| word.parse().expect("a number")).collect();
                    let solid = Solid { kind: kind.to_string(), numbers };
                    trials.last_mut().expect("a trial before its solids").solids.push(solid);
                }
                _ => {}
            }
        }
        trials
    }
}

/// The volume that a formula gives, for the solids that have one.
pub fn volume(solid: &Solid) -> Option<f64> {
    let n = solid.sizes();
    let area = |p: &[f64]| {
        let p = corners(p);
        let part = |i: usize| p[i][0] * p[(i + 1) % p.len()][1] - p[i][1] * p[(i + 1) % p.len()][0];
        (0..p.len()).map(part).sum::<f64>() / 2.0
    };
    Some(match solid.kind.as_str() {
        "box" => n[0] * n[1] * n[2],
        "rod" => PI * n[0] * n[0] * n[1],
        "cone" => PI * n[2] * (n[0] * n[0] + n[0] * n[1] + n[1] * n[1]) / 3.0,
        "ball" => 4.0 * PI * n[0].powi(3) / 3.0,
        "ring" => TAU * n[0] * PI * n[1] * n[1],
        "prism" => n[0] * area(&n[1..]),
        "letter" => {
            let (outer, hole) = n[2..].split_at(2 * n[1] as usize);
            n[0] * (area(outer) - area(hole))
        }
        "slot" => n[0] * (PI * n[1] * n[1] + 2.0 * n[1] * n[2]),
        "sector" => n[0] * (n[2] * n[2] - n[1] * n[1]) * (n[4] - n[3]).to_radians() / 2.0,
        "strip" => n[0] * strip_area(&n[1..]).abs(),
        _ => return None,
    })
}

/// How deep a point is in a solid, by formulas alone; negative outside. At least so far away is the surface. `None` for
/// a solid without a formula.
pub fn depth(solid: &Solid, p: Vec3) -> Option<f64> {
    let (n, p) = (solid.sizes(), solid.frame().local(p));
    let (out, flat) = (p.x.hypot(p.y), Vec2::new(p.x, p.y));
    let within = |height: f64, side: f64| p.z.min(height - p.z).min(side);
    Some(match solid.kind.as_str() {
        "box" => within(n[2], p.x.min(n[0] - p.x).min(p.y).min(n[1] - p.y)),
        "rod" => within(n[1], n[0] - out),
        "cone" => {
            let slope = (n[1] - n[0]) / n[2];
            within(n[2], (n[0] + slope * p.z - out) / slope.hypot(1.0))
        }
        "ball" => n[0] - p.length(),
        "ring" => n[1] - (out - n[0]).hypot(p.z),
        "prism" => within(n[0], beside(&corners(&n[1..]), flat)),
        "letter" => {
            let (outer, hole) = n[2..].split_at(2 * n[1] as usize);
            within(n[0], beside(&corners(outer), flat).min(-beside(&corners(hole), flat)))
        }
        "slot" => within(n[0], n[1] - (p.x - p.x.clamp(0.0, n[2])).hypot(p.y)),
        "sector" => {
            // How far the angle is from the nearer of the two flat sides; the distance to a side is at least this.
            let angle = (p.y.atan2(p.x).to_degrees() - n[3]).rem_euclid(360.0);
            let span = n[4] - n[3];
            let inside = angle <= span;
            let off = if inside { angle.min(span - angle) } else { (angle - span).min(360.0 - angle) };
            let side = out * off.min(90.0).to_radians().sin() * if inside { 1.0 } else { -1.0 };
            within(n[0], side.min(out - n[1]).min(n[2] - out))
        }
        _ => return None,
    })
}

/// How far a point is inside of a polygon; negative outside.
fn beside(corners: &[[f64; 2]], p: Vec2) -> f64 {
    let (mut inside, mut least) = (false, f64::INFINITY);
    for (i, from) in corners.iter().enumerate() {
        let to = corners[(i + 1) % corners.len()];
        let (a, b) = (Vec2::new(from[0], from[1]), Vec2::new(to[0], to[1]));
        let way = b - a;
        let t = ((p - a).dot(way) / way.dot(way)).clamp(0.0, 1.0);
        least = least.min((p - a - way * t).length());
        inside ^= (a.y > p.y) != (b.y > p.y) && p.x < a.x + way.x * (p.y - a.y) / way.y;
    }
    if inside { least } else { -least }
}
