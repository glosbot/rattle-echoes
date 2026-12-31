// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves in the plane z = 0, and what flat areas ask of them.

use crate::arc::Arc;
use crate::boxes::Box2;
use crate::corners::SAME;
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Nothing in a flat area lies farther from the origin than this, in millimetres: beyond it the sums lose their meaning.
const REACH: f64 = 1e9;

/// Refuses a curve with a number that is none or beyond [`REACH`], and a spline whose knots, points and weights do not
/// fit each other. Everything else expects a curve that passes.
pub fn sound(segment: &Segment) -> Result<()> {
    let near = |p: Vec3| p.x.abs() <= REACH && p.y.abs() <= REACH && p.z.abs() <= REACH;
    let size = |r: f64| r.abs() <= REACH;
    let fits = match &segment.curve {
        Curve::Line { origin, direction } => near(*origin) && near(*direction),
        Curve::Circle { frame, radius } => near(frame.origin) && size(*radius),
        Curve::Ellipse { frame, major, minor } => near(frame.origin) && size(*major) && size(*minor),
        Curve::Spline(spline) => {
            spline.check().map_err(|wrong| Error::refused(format!("a spline in a flat area: {wrong}")))?;
            spline.points.iter().all(|&p| near(p))
        }
    };
    if fits && size(segment.start) && size(segment.end) {
        Ok(())
    } else {
        Err(Error::refused(format!("a curve in a flat area is infinite, not a number or beyond {REACH:e} mm")))
    }
}

/// A piece of a curve, walked from `start` to `end`. The functions that look for a parameter want start <= end.
#[derive(Clone, Copy, Debug)]
pub struct Flat<'a> {
    pub shape: Shape<'a>,
    pub start: f64,
    pub end: f64,
}

#[derive(Clone, Copy, Debug)]
pub enum Shape<'a> {
    Line {
        origin: Vec2,
        direction: Vec2,
    },
    /// The point at t is centre + (x cos t + y sin t) radius, with y at a right angle to x on either side.
    Circle {
        centre: Vec2,
        radius: f64,
        x: Vec2,
        y: Vec2,
    },
    /// Part of an ellipse or a spline that turns by at most a right angle.
    Arc(Arc<'a>),
}

/// The area that a way encloses, and the area times the place of its centre.
#[derive(Clone, Copy, Debug)]
pub struct Moments {
    pub area: f64,
    pub first: Vec2,
}

impl Moments {
    pub const NOTHING: Moments = Moments { area: 0.0, first: Vec2::ZERO };

    pub fn add(&mut self, area: f64, centre: Vec2) {
        self.area += area;
        self.first = self.first + centre * area;
    }

    /// Adds the triangle between a, b and the origin.
    pub fn add_triangle(&mut self, a: Vec2, b: Vec2) {
        self.add(a.cross(b) / 2.0, (a + b) / 3.0);
    }
}

pub fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.y)
}

fn upright(v: Vec2) -> Vec3 {
    Vec3::new(v.x, v.y, 0.0)
}

/// The same segment exactly in the plane z = 0, with start <= end whichever way it ran. One that leaves this plane by
/// more than `touch` is refused.
pub fn level(segment: &Segment, touch: f64) -> Result<Segment> {
    sound(segment)?;
    let (mut start, mut end) = (segment.start.min(segment.end), segment.start.max(segment.end));
    if !(start.is_finite() && end.is_finite()) {
        return Err(Error::refused("a curve in a flat area is infinite or not a number"));
    }
    let round = |end: f64| {
        if end - start > TAU * (1.0 + 1e-9) {
            return Err(Error::broken("an arc in a flat area goes round more than once"));
        }
        Ok(end.min(start + TAU))
    };
    let down = |v: Vec3| Vec3::new(v.x, v.y, 0.0);
    let turned = |frame: &Frame| Frame { origin: down(frame.origin), x: down(frame.x), y: down(frame.y), z: frame.z };
    let (curve, height) = match &segment.curve {
        Curve::Line { origin, direction } => {
            let height = (origin.z + direction.z * start).abs().max((origin.z + direction.z * end).abs());
            (Curve::Line { origin: down(*origin), direction: down(*direction) }, height)
        }
        Curve::Circle { frame, radius } => {
            end = round(end)?;
            if radius.is_nan() || *radius <= SAME {
                return Err(Error::refused("a circle in a flat area has no radius"));
            }
            let height = frame.origin.z.abs() + radius * (frame.x.z.abs() + frame.y.z.abs());
            (Curve::Circle { frame: turned(frame), radius: *radius }, height)
        }
        Curve::Ellipse { frame, major, minor } => {
            end = round(end)?;
            if !(*major > 0.0 && *minor > 0.0) {
                return Err(Error::refused("an ellipse in a flat area has no width"));
            }
            let height = frame.origin.z.abs() + major * frame.x.z.abs() + minor * frame.y.z.abs();
            (Curve::Ellipse { frame: turned(frame), major: *major, minor: *minor }, height)
        }
        Curve::Spline(spline) => {
            spline.check().map_err(|what| Error::refused(format!("a spline in a flat area: {what}")))?;
            let (first, last) = spline.domain();
            let slack = 1e-9 * (last - first);
            if start < first - slack || end > last + slack {
                return Err(Error::refused("a piece of a spline in a flat area goes beyond its ends"));
            }
            (start, end) = (start.max(first), end.min(last));
            let height = spline.points.iter().fold(0.0, |most: f64, p| most.max(p.z.abs()));
            let mut spline = spline.clone();
            if height > 0.0 {
                let points = &mut std::sync::Arc::make_mut(&mut spline).points;
                points.iter_mut().for_each(|p| *p = down(*p));
            }
            (Curve::Spline(spline), height)
        }
    };
    let level = Segment { curve, start, end };
    let ends = [level.start_point(), level.end_point()];
    if !(ends.iter().all(|p| p.x.is_finite() && p.y.is_finite()) && height.is_finite()) {
        return Err(Error::refused("a curve in a flat area is infinite or not a number"));
    }
    if height > touch {
        return Err(Error::refused("a curve in a flat area leaves the plane"));
    }
    Ok(level)
}

impl<'a> Flat<'a> {
    /// A segment that `level` made: in one piece when it is a line or part of a circle, others in arcs that turn by at
    /// most a right angle.
    pub fn all(segment: &'a Segment, found: &mut Vec<Flat<'a>>) {
        let &Segment { ref curve, start, end } = segment;
        let shape = match curve {
            Curve::Line { origin, direction } => Shape::Line { origin: flat(*origin), direction: flat(*direction) },
            Curve::Circle { frame, radius } => {
                Shape::Circle { centre: flat(frame.origin), radius: *radius, x: flat(frame.x), y: flat(frame.y) }
            }
            curve => {
                let arcs = Arc::all(curve, start, end);
                found.extend(arcs.into_iter().map(|(arc, start, end)| Flat { shape: Shape::Arc(arc), start, end }));
                return;
            }
        };
        found.push(Flat { shape, start, end });
    }

    /// `scale` times as large, for `geom`. With it the parameters of a line grow as well, but no others.
    pub fn segment(&self, scale: f64) -> Segment {
        let (mut start, mut end) = (self.start, self.end);
        let curve = match self.shape {
            Shape::Line { origin, direction } => {
                (start, end) = (start * scale, end * scale);
                Curve::Line { origin: upright(origin * scale), direction: upright(direction) }
            }
            Shape::Circle { centre, radius, x, y } => {
                let z = Vec3::new(0.0, 0.0, x.cross(y).signum());
                let frame = Frame { origin: upright(centre * scale), x: upright(x), y: upright(y), z };
                Curve::Circle { frame, radius: radius * scale }
            }
            Shape::Arc(arc) => arc.curve(scale),
        };
        Segment { curve, start, end }
    }

    pub fn part(&self, start: f64, end: f64) -> Flat<'a> {
        Flat { shape: self.shape, start, end }
    }

    pub fn point(&self, t: f64) -> Vec2 {
        match self.shape {
            Shape::Line { origin, direction } => origin + direction * t,
            Shape::Circle { centre, radius, x, y } => {
                let (sin, cos) = t.sin_cos();
                centre + (x * cos + y * sin) * radius
            }
            Shape::Arc(arc) => arc.point(t),
        }
    }

    pub fn ends(&self) -> [Vec2; 2] {
        [self.point(self.start), self.point(self.end)]
    }

    /// The length; for part of an ellipse or a spline that of eight chords.
    pub fn length(&self) -> f64 {
        let way = self.end - self.start;
        match self.shape {
            Shape::Line { .. } => way.abs(),
            Shape::Circle { radius, .. } => way.abs() * radius,
            Shape::Arc(_) => {
                let points: [Vec2; 9] = std::array::from_fn(|i| self.point(self.start + way * i as f64 / 8.0));
                points.windows(2).map(|p| (p[1] - p[0]).length()).sum()
            }
        }
    }

    /// The parameter of the point of a whole line or circle that is nearest to p. On a circle it lies in the turn that
    /// begins at `start`.
    pub fn foot(&self, p: Vec2) -> f64 {
        match self.shape {
            Shape::Line { origin, direction } => (p - origin).dot(direction),
            Shape::Circle { centre, x, y, .. } => {
                let angle = (p - centre).dot(y).atan2((p - centre).dot(x));
                self.start + (angle - self.start).rem_euclid(TAU)
            }
            Shape::Arc(arc) => arc.nearest(p, self.start, self.end),
        }
    }

    /// The parameter of the nearest point of the piece. Of an ellipse or a spline this is only sure for points that lie
    /// nearly on it; others get a point that may be farther away than the nearest one.
    pub fn nearest(&self, p: Vec2) -> f64 {
        let t = self.foot(p);
        if t >= self.start && t <= self.end {
            return t;
        }
        let [start, end] = self.ends();
        if (start - p).length() <= (end - p).length() { self.start } else { self.end }
    }

    pub fn distance(&self, p: Vec2) -> f64 {
        (self.point(self.nearest(p)) - p).length()
    }

    /// Corners of a shape without dents in which the piece lies, in their order around it.
    pub fn hull(&self) -> [Vec2; 4] {
        let [start, end] = self.ends();
        match self.shape {
            Shape::Line { .. } => [start, end, end, start],
            Shape::Circle { .. } => {
                let Box2 { low, high } = self.bounds();
                [low, Vec2::new(high.x, low.y), high, Vec2::new(low.x, high.y)]
            }
            Shape::Arc(arc) => {
                let [one, other] = arc.corners(start, end);
                [start, one, end, other]
            }
        }
    }

    /// A box around the piece, for an ellipse or a spline a little too large.
    pub fn bounds(&self) -> Box2 {
        let [start, end] = self.ends();
        let bounds = Box2::around(&[start, end]);
        match self.shape {
            Shape::Line { .. } => bounds,
            Shape::Circle { centre, radius, .. } => {
                [(radius, 0.0), (0.0, radius), (-radius, 0.0), (0.0, -radius)].iter().fold(bounds, |bounds, &(x, y)| {
                    let p = centre + Vec2::new(x, y);
                    if self.foot(p) <= self.end { bounds.and(Box2::around(&[p])) } else { bounds }
                })
            }
            Shape::Arc(arc) => bounds.and(Box2::around(&arc.corners(start, end))),
        }
    }

    /// Into how many equal parts it has to be cut so that none turns by more than a right angle.
    pub fn turns(&self) -> usize {
        match self.shape {
            Shape::Circle { .. } => ((self.end - self.start).abs() / FRAC_PI_2 * (1.0 - 1e-9)).ceil().max(1.0) as usize,
            _ => 1,
        }
    }

    /// The direction from the start to the point of the curve at this distance from it, as an angle.
    pub fn heading(&self, distance: f64) -> f64 {
        let ahead = (self.end - self.start).signum();
        match self.shape {
            Shape::Line { direction, .. } => (direction.y * ahead).atan2(direction.x * ahead),
            Shape::Circle { radius, x, y, .. } => {
                let (sin, cos) = self.start.sin_cos();
                let tangent = (y * cos - x * sin) * ahead;
                let side = ahead * x.cross(y).signum();
                tangent.y.atan2(tangent.x) + side * (distance / (2.0 * radius)).min(1.0).asin()
            }
            Shape::Arc(arc) => {
                let way = arc.away(self.start, self.end, distance);
                way.y.atan2(way.x)
            }
        }
    }

    /// The point of the curve at this distance from the start.
    pub fn away(&self, distance: f64) -> Vec2 {
        let (sin, cos) = self.heading(distance).sin_cos();
        self.point(self.start) + Vec2::new(cos, sin) * distance
    }

    /// How far to the left of the piece, as it runs from its start to its end, a point near it lies. Negative to the
    /// right.
    pub fn side(&self, p: Vec2) -> f64 {
        let ahead = (self.end - self.start).signum();
        match self.shape {
            Shape::Line { origin, direction } => direction.cross(p - origin) * ahead,
            Shape::Circle { centre, radius, x, y } => (radius - (p - centre).length()) * ahead * x.cross(y).signum(),
            Shape::Arc(arc) => arc.side(p, self.start.min(self.end), self.start.max(self.end)) * ahead,
        }
    }

    /// Adds what lies between the piece and `about`, with places counted from there.
    pub fn moments(&self, about: Vec2, sum: &mut Moments) {
        let [a, b] = self.ends().map(|p| p - about);
        sum.add_triangle(a, b);
        match self.shape {
            Shape::Line { .. } => {}
            Shape::Circle { centre, radius, x, y } => {
                sector([x * radius, y * radius], centre - about, [self.start, self.end], sum);
            }
            Shape::Arc(arc) => arc.moments(self.start, self.end, about, sum),
        }
    }

    /// The angle by which one turns while looking from p at a point that runs along the piece. For pieces of less than
    /// half a turn that do not go through p.
    pub fn turning(&self, p: Vec2) -> f64 {
        let [a, b] = self.ends().map(|end| end - p);
        let cross = a.cross(b);
        let angle = cross.abs().atan2(a.dot(b));
        let angle = if cross < 0.0 { -angle } else { angle };
        // From between the piece and its chord, the piece is seen on the other side.
        let beyond = match self.shape {
            Shape::Line { .. } => false,
            Shape::Circle { centre, radius, x, y } => {
                let left = (self.end - self.start) * x.cross(y) > 0.0;
                left == (cross < 0.0) && (p - centre).length() < radius
            }
            Shape::Arc(arc) => arc.is_beyond(self.start, self.end, p, cross >= 0.0),
        };
        if beyond { angle - TAU * if cross < 0.0 { -1.0 } else { 1.0 } } else { angle }
    }
}

/// Adds what lies between an arc centre + x cos t + y sin t and its chord.
pub fn sector([x, y]: [Vec2; 2], centre: Vec2, [start, end]: [f64; 2], sum: &mut Moments) {
    // A circle of radius 1, stretched.
    let (angle, stretch) = (end - start, x.cross(y));
    sum.add(stretch * (angle - angle.sin()) / 2.0, centre);
    let (sin, cos) = ((start + end) / 2.0).sin_cos();
    sum.first = sum.first + (x * cos + y * sin) * (stretch * (angle / 2.0).sin().powi(3) * 2.0 / 3.0);
}
