// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! From where one looks at a body, and how curves lie on a plane behind it.

use super::follow::line;
use geom::{Curve, Frame, Segment, Spline, Surface};
use num::{Error, Result, Vec3, root};
use std::sync::Arc;

/// Below this sine a direction runs along another one: 1e-7 mm on 100 mm.
const ALONG: f64 = 1e-9;
/// A curve that lies this flat on a line is seen as that line, in millimetres.
const FLAT: f64 = 1e-6;
/// Two radii this close together are one, in millimetres.
const ROUND: f64 = 1e-9;
/// So many places of each piece of a spline are looked at to find where it turns back.
const LOOKS: usize = 16;

/// How one looks at a body, or how light falls on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    /// From far away, in one direction: from the viewer to the body. It need not have length 1.
    Along(Vec3),
    /// From a point, in millimetres, outside of the body.
    From(Vec3),
}

impl Look {
    /// A piece of a curve as it falls onto the plane z = 0 of a frame, in the coordinates of that frame: one piece, or
    /// several lines that go to and fro where the curve is seen from its side, and none where it is seen from its end.
    /// Lines stay exact, and with [`Look::Along`] so do circles and ellipses; everything else is an exact spline.
    ///
    /// Refused for a plane along which one looks, and for a curve that is not wholly before the viewer.
    pub fn throw(self, place: &Frame, curve: &Segment) -> Result<Vec<Segment>> {
        let screen = Screen::new(self.checked()?, place)?;
        curve.check().map_err(Error::refused)?;
        let before = curve.to_spline().points.iter().all(|&p| screen.is_before(p));
        if !before {
            return Err(Error::refused("a curve reaches behind the place from which one looks"));
        }
        Ok(screen.thrown(curve))
    }

    /// The way from the viewer to a point, not of length 1.
    pub(crate) fn at(self, p: Vec3) -> Vec3 {
        match self {
            Look::Along(way) => way,
            Look::From(eye) => p - eye,
        }
    }

    /// The same look with a direction of length 1. An argument without a direction or without numbers is refused.
    pub(crate) fn checked(self) -> Result<Look> {
        match self {
            Look::Along(way) => way
                .unit()
                .map(Look::Along)
                .ok_or_else(|| Error::argument("the direction in which one looks has no length")),
            Look::From(eye) if eye.length().is_finite() => Ok(self),
            Look::From(_) => Err(Error::argument("the place from which one looks is not a number")),
        }
    }

    /// The curves with a name on which a surface only touches the look. None where they have no name, or there are none.
    pub(crate) fn turns(self, surface: &Surface) -> Vec<Curve> {
        match (surface, self) {
            (Surface::Cylinder { frame, radius }, _) => self.lines(frame, *radius, 0.0),
            (Surface::Cone { frame, radius, half_angle }, _) => self.lines(frame, *radius, *half_angle),
            (Surface::Sphere { frame, radius }, Look::Along(way)) => {
                let around = Frame::around(frame.origin, way);
                around.map(|frame| Curve::Circle { frame, radius: *radius }).into_iter().collect()
            }
            (Surface::Sphere { frame, radius }, Look::From(eye)) => {
                let way = eye - frame.origin;
                let far = way.length();
                if far <= *radius {
                    return Vec::new();
                }
                // The sine of the angle under which the ball is seen
                let sine = radius / far;
                let around = Frame::around(frame.origin + way * (sine * sine), way);
                let radius = radius * (1.0 - sine * sine).sqrt();
                around.map(|frame| Curve::Circle { frame, radius }).into_iter().collect()
            }
            (Surface::Torus { frame, major, minor }, Look::Along(way)) if frame.z.cross(way).length() <= ALONG => {
                let radii = [major + minor, major - minor].into_iter().filter(|&radius| radius > 0.0);
                radii.map(|radius| Curve::Circle { frame: *frame, radius }).collect()
            }
            (Surface::Torus { frame, major, minor }, Look::Along(way)) if frame.z.dot(way).abs() <= ALONG => {
                // Around the tube on both sides, and along the ring at its highest and its lowest places
                let side = frame.z.cross(way);
                let around = [side, -side].map(|side| Frame::new(frame.origin + side * *major, way, side));
                let over = [*minor, -*minor].map(|up| Some(Frame { origin: frame.origin + frame.z * up, ..*frame }));
                let circle = |radius: f64| move |frame: Frame| Curve::Circle { frame, radius };
                let tubes = around.into_iter().flatten().map(circle(*minor));
                tubes.chain(over.into_iter().flatten().map(circle(*major))).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Where the curves of `turns` cross each other: on a ring that is seen from its side.
    pub(crate) fn knots(self, surface: &Surface) -> Vec<Vec3> {
        match (surface, self) {
            (Surface::Torus { frame, major, minor }, Look::Along(way)) if frame.z.dot(way).abs() <= ALONG => {
                let side = frame.z.cross(way) * *major;
                let up = frame.z * *minor;
                [side + up, side - up, up - side, -side - up].map(|by| frame.origin + by).to_vec()
            }
            _ => Vec::new(),
        }
    }

    /// The two straight lines along a cylinder or a cone. None when it is seen from inside its own angle.
    fn lines(self, frame: &Frame, radius: f64, half_angle: f64) -> Vec<Curve> {
        // The normal at the angle u is e(u) cos - z sin. At right angles to the look: a cos u + b sin u = c.
        let (a, b, c) = match self {
            Look::Along(way) => (way.dot(frame.x), way.dot(frame.y), half_angle.tan() * way.dot(frame.z)),
            Look::From(eye) => {
                let p = frame.local(eye);
                (p.x, p.y, radius + half_angle.tan() * p.z)
            }
        };
        let cosine = c / a.hypot(b);
        if !(cosine.abs() < 1.0) || a.hypot(b) <= ALONG {
            return Vec::new();
        }
        let (middle, aside) = (b.atan2(a), cosine.acos());
        let line = |angle: f64| {
            let out = frame.x * angle.cos() + frame.y * angle.sin();
            let direction = frame.z * half_angle.cos() + out * half_angle.sin();
            Curve::Line { origin: frame.origin + out * radius, direction }
        };
        vec![line(middle + aside), line(middle - aside)]
    }
}

/// A plane on which curves are thrown, straight along the look.
pub(crate) struct Screen {
    look: Look,
    place: Frame,
}

impl Screen {
    /// The plane z = 0 of a frame. Refused when one looks along it, an argument when the frame is none.
    pub fn new(look: Look, place: &Frame) -> Result<Screen> {
        place.check().map_err(Error::argument)?;
        let is_along = match look {
            Look::Along(way) => way.dot(place.z).abs() <= ALONG,
            Look::From(eye) => (eye - place.origin).dot(place.z).abs() <= FLAT,
        };
        if is_along {
            return Err(Error::refused("nothing can be thrown onto a plane along which one looks"));
        }
        Ok(Screen { look, place: *place })
    }

    /// Whether a point lies between the viewer and what is behind them, so that it can be thrown.
    pub fn is_before(&self, p: Vec3) -> bool {
        match self.look {
            Look::Along(_) => true,
            Look::From(eye) => {
                let (from, to) = (self.place.local(eye).z, self.place.local(p).z);
                (from - to) * from.signum() > FLAT
            }
        }
    }

    /// Where a point falls, in the coordinates of the plane.
    pub fn point(&self, p: Vec3) -> Vec3 {
        let (at, weight) = self.weighted(p);
        at / weight
    }

    /// The same before the division, so that the points of a spline can be thrown one by one.
    fn weighted(&self, p: Vec3) -> (Vec3, f64) {
        let p = self.place.local(p);
        match self.look {
            Look::Along(way) => {
                let way = Vec3::new(way.dot(self.place.x), way.dot(self.place.y), way.dot(self.place.z));
                let share = p.z / way.z;
                (Vec3::new(p.x - way.x * share, p.y - way.y * share, 0.0), 1.0)
            }
            Look::From(eye) => {
                let eye = self.place.local(eye);
                let weight = (eye.z - p.z) / eye.z;
                (Vec3::new(p.x - eye.x * p.z / eye.z, p.y - eye.y * p.z / eye.z, 0.0), weight)
            }
        }
    }

    /// Where a piece of a curve falls: one piece, or several lines when it is seen from its side and turns back. None
    /// when it is seen from its end.
    pub fn thrown(&self, segment: &Segment) -> Vec<Segment> {
        let ends = [self.point(segment.start_point()), self.point(segment.end_point())];
        if let Curve::Line { .. } = segment.curve {
            return line(ends[0], ends[1]).into_iter().collect();
        }
        if let (Look::Along(_), Some((frame, major, minor))) = (self.look, axes(&segment.curve))
            && let Some(curve) = self.oval(frame, major, minor)
        {
            // The parameter is an angle that only begins elsewhere, and may count the other way
            let at = |t: f64| self.point(segment.curve.point(t));
            let start = curve.nearest(at(segment.start));
            let count = (((segment.end - segment.start).abs() / 0.5).ceil() as usize).max(1);
            let end = (1..=count).fold(start, |angle, i| {
                let t = segment.start + (segment.end - segment.start) * i as f64 / count as f64;
                geom::angle_near(curve.nearest(at(t)), angle)
            });
            return vec![Segment { curve, start, end }];
        }
        let spline = self.spline(&segment.to_spline());
        match flat(&spline) {
            Some(lines) => lines,
            None => {
                let (start, end) = spline.domain();
                vec![Segment { curve: Curve::Spline(Arc::new(spline)), start, end }]
            }
        }
    }

    /// A circle or an ellipse as it falls. `None` when it is seen from its side.
    fn oval(&self, frame: &Frame, major: f64, minor: f64) -> Option<Curve> {
        // Two radii that are no longer at right angles. The longest and the shortest lie this angle after them.
        let origin = self.point(frame.origin);
        let p = self.point(frame.origin + frame.x * major) - origin;
        let q = self.point(frame.origin + frame.y * minor) - origin;
        let angle = (2.0 * p.dot(q)).atan2(p.dot(p) - q.dot(q)) / 2.0;
        let (sine, cosine) = angle.sin_cos();
        let (long, short) = (p * cosine + q * sine, q * cosine - p * sine);
        let (major, minor) = (long.length(), short.length());
        let x = long.unit().filter(|_| minor > FLAT)?;
        let frame = Frame { origin, x, y: Vec3::Z.cross(x), z: Vec3::Z };
        Some(if major - minor <= ROUND {
            Curve::Circle { frame, radius: major }
        } else {
            Curve::Ellipse { frame, major, minor }
        })
    }

    fn spline(&self, spline: &Spline) -> Spline {
        let weight = |i: usize| spline.weights.get(i).copied().unwrap_or(1.0);
        let thrown: Vec<(Vec3, f64)> = spline.points.iter().map(|&p| self.weighted(p)).collect();
        let points = thrown.iter().map(|(at, w)| *at / *w).collect();
        let is_plain = spline.weights.is_empty() && matches!(self.look, Look::Along(_));
        let weights = thrown.iter().enumerate().map(|(i, (_, w))| w * weight(i)).collect();
        Spline { points, weights: if is_plain { Vec::new() } else { weights }, ..spline.clone() }
    }
}

fn axes(curve: &Curve) -> Option<(&Frame, f64, f64)> {
    match curve {
        Curve::Circle { frame, radius } => Some((frame, *radius, *radius)),
        Curve::Ellipse { frame, major, minor } => Some((frame, *major, *minor)),
        _ => None,
    }
}

/// A spline whose points all lie on one line, as lines from one turn to the next. `None` for any other one.
fn flat(spline: &Spline) -> Option<Vec<Segment>> {
    let from = spline.points[0];
    let far = |p: &&Vec3| (**p - from).length();
    let farthest = *spline.points.iter().max_by(|a, b| far(a).total_cmp(&far(b)))?;
    let Some(way) = (farthest - from).unit().filter(|_| (farthest - from).length() > FLAT) else {
        return Some(Vec::new());
    };
    if spline.points.iter().any(|&p| (p - from).cross(way).length() > FLAT) {
        return None;
    }
    let mut knots = spline.knots.clone();
    knots.dedup();
    let speed = |t: f64| {
        let [_, first, second] = spline.derivatives(t);
        (first.dot(way), second.dot(way))
    };
    let (start, end) = spline.domain();
    let mut stops = vec![start];
    for pair in knots.windows(2).filter(|pair| pair[0] >= start && pair[1] <= end) {
        let at = |i: usize| pair[0] + (pair[1] - pair[0]) * i as f64 / LOOKS as f64;
        stops.extend((0..LOOKS).filter_map(|i| root(speed, at(i), at(i + 1))));
        stops.push(pair[1]);
    }
    let on_line = |t: f64| from + way * (spline.point(t) - from).dot(way);
    let mut points: Vec<Vec3> = Vec::new();
    for p in stops.into_iter().map(on_line) {
        // Only where the way turns back a new line begins
        let goes_on = |[a, b]: [Vec3; 2]| (b - a).dot(p - b) >= 0.0;
        while points.len() > 1 && goes_on([points[points.len() - 2], points[points.len() - 1]]) {
            points.pop();
        }
        points.push(p);
    }
    Some(points.windows(2).filter_map(|pair| line(pair[0], pair[1])).collect())
}
