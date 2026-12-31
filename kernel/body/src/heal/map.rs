// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! An outline on the flat map of its surface: which side its area lies on, what lies inside it, where it crosses itself.

use super::soup::Way;
use geom::{Curve, Finder, Segment, Surface};
use num::{Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Pieces of a round curve for a whole turn.
const ROUND: f64 = 96.0;
/// The parameters of a spline curve are looked at in at most so many places.
const MOST: usize = 4000;

/// u and v of a surface, each times about the millimetres that one unit of it is long. The normal looks at the viewer.
pub(super) struct Map<'a> {
    surface: &'a Surface,
    finder: Option<Finder<'a>>,
    pub scale: [f64; 2],
    /// After how much, on the map, the surface comes back to itself; 0 where it does not.
    pub period: [f64; 2],
}

/// The points of an outline on the map.
#[derive(Clone, Debug)]
pub(super) struct Drawn {
    pub at: Vec<Vec2>,
    pub points: Vec<Vec3>,
    /// The number of the side, and the parameter of its curve, for each point.
    pub of: Vec<(usize, f64)>,
    /// How many times it runs around the surface along u and along v.
    pub turns: [i32; 2],
    /// From the last point back to the first one, without the turns.
    pub end: Vec2,
    /// It goes along an edge there and back: a seam, which lies in the face.
    pub seam: bool,
}

impl<'a> Map<'a> {
    pub fn new(surface: &'a Surface, near: &[Vec3]) -> Map<'a> {
        let (scale, period) = match surface {
            Surface::Plane { .. } => ([1.0; 2], [0.0; 2]),
            Surface::Cylinder { radius, .. } => ([*radius, 1.0], [TAU, 0.0]),
            Surface::Cone { frame, half_angle, .. } => {
                let wide = |p: &Vec3| {
                    let local = frame.local(*p);
                    local.x.hypot(local.y)
                };
                let mean = near.iter().map(wide).sum::<f64>() / near.len().max(1) as f64;
                ([mean.max(1e-6), 1.0 / half_angle.cos()], [TAU, 0.0])
            }
            Surface::Sphere { radius, .. } => ([*radius; 2], [TAU, 0.0]),
            Surface::Torus { major, minor, .. } => ([major.abs().max(*minor), *minor], [TAU, TAU]),
            Surface::Spline(spline) => {
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                let mut size = [0.0f64; 2];
                for i in 0..16 {
                    let part = |k: i32| (f64::from(k) + 0.5) / 4.0;
                    let there = spline.derivatives(a + part(i / 4) * (b - a), c + part(i % 4) * (d - c));
                    size = [size[0] + there.u.length() / 16.0, size[1] + there.v.length() / 16.0];
                }
                let turn = |closed: bool, width: f64| if closed { width } else { 0.0 };
                let period = [turn(spline.is_closed_u(), b - a), turn(spline.is_closed_v(), d - c)];
                (size.map(|size| size.max(1e-12)), period)
            }
        };
        let finder = if let Surface::Spline(spline) = surface { Some(spline.finder()) } else { None };
        Map { surface, finder, scale, period: [period[0] * scale[0], period[1] * scale[1]] }
    }

    /// The parameters of the nearest place, and how far the surface is from the point.
    pub fn foot(&self, p: Vec3) -> (f64, f64, f64) {
        let foot = self.finder.as_ref().map_or_else(|| self.surface.nearest(p), |finder| finder.nearest(p));
        (foot.u, foot.v, foot.distance.abs())
    }

    /// The place on the map, in the copy that is nearest to the last one.
    pub fn place(&self, p: Vec3, last: Option<Vec2>) -> Vec2 {
        let foot = match (&self.surface, last) {
            // Beside the place before, a walk is quicker than a search. It does not cross a seam.
            (Surface::Spline(spline), Some(last)) if self.period == [0.0; 2] => {
                let ((a, b), (c, d)) = (spline.domain_u(), spline.domain_v());
                let from = (last.x / self.scale[0], last.y / self.scale[1]);
                let foot = spline.nearest_from(p, from.0.clamp(a, b), from.1.clamp(c, d));
                if foot.distance.abs() < 1e-4 { (foot.u, foot.v) } else { (self.foot(p).0, self.foot(p).1) }
            }
            _ => (self.foot(p).0, self.foot(p).1),
        };
        let mut at = Vec2::new(foot.0 * self.scale[0], foot.1 * self.scale[1]);
        let Some(last) = last else { return at };
        // At a pole and at the tip of a cone every u is right
        let pole = match self.surface {
            Surface::Sphere { .. } => FRAC_PI_2 - foot.1.abs() < 1e-7,
            Surface::Cone { radius, half_angle, .. } => (radius + foot.1 * half_angle.tan()).abs() < 1e-7,
            _ => false,
        };
        if pole {
            at.x = last.x;
        }
        let near =
            |t: f64, last: f64, period: f64| if period > 0.0 { t - ((t - last) / period).round() * period } else { t };
        at.x = near(at.x, last.x, self.period[0]);
        at.y = near(at.y, last.y, self.period[1]);
        at
    }

    /// The point of the surface at a place of the map.
    pub fn point(&self, at: Vec2) -> Vec3 {
        self.surface.point(at.x / self.scale[0], at.y / self.scale[1])
    }

    /// The outline with points close enough to show its shape.
    pub fn draw(&self, ring: &[Way]) -> Drawn {
        let mut drawn = Drawn {
            at: Vec::new(),
            points: Vec::new(),
            of: Vec::new(),
            turns: [0; 2],
            end: Vec2::ZERO,
            seam: seam(ring),
        };
        let flat = matches!(self.surface, Surface::Plane { .. });
        let mut last = None;
        for (number, way) in ring.iter().enumerate() {
            let stops = stops(&way.curve, flat);
            for t in &stops[..stops.len() - 1] {
                let p = way.curve.curve.point(*t);
                let at = self.place(p, last);
                drawn.at.push(at);
                drawn.points.push(p);
                drawn.of.push((number, *t));
                last = Some(at);
            }
        }
        if let (Some(&first), Some(&p)) = (drawn.at.first(), drawn.points.first()) {
            let end = self.place(p, last);
            for (k, width) in [end.x - first.x, end.y - first.y].into_iter().enumerate() {
                if self.period[k] > 0.0 {
                    drawn.turns[k] = (width / self.period[k]).round() as i32;
                }
            }
            drawn.end = end;
        }
        drawn
    }
}

/// Does an outline go along one of its edges twice?
fn seam(ring: &[Way]) -> bool {
    ring.iter().enumerate().any(|(i, way)| ring[..i].iter().any(|other| other.edge == way.edge))
}

/// Parameters along a curve, from its start to its end, that show its shape.
pub(super) fn stops(curve: &Segment, flat: bool) -> Vec<f64> {
    let count = match &curve.curve {
        Curve::Line { .. } if flat => 1,
        Curve::Line { .. } => 12,
        Curve::Circle { .. } | Curve::Ellipse { .. } => {
            ((curve.end - curve.start).abs() / TAU * ROUND).ceil().max(4.0) as usize
        }
        Curve::Spline(spline) => (4 * spline.points.len()).clamp(16, MOST),
    };
    (0..=count).map(|i| curve.start + (curve.end - curve.start) * i as f64 / count as f64).collect()
}

impl Drawn {
    /// It does not come back to its start on the map, but one turn farther.
    pub fn runs_around(&self) -> bool {
        self.turns != [0, 0]
    }

    /// The area on its left, in about square millimetres; negative when it runs clockwise.
    pub fn area(&self) -> f64 {
        let Some(&first) = self.at.first() else { return 0.0 };
        self.at.windows(2).map(|pair| (pair[0] - first).cross(pair[1] - first)).sum::<f64>() * 0.5
    }

    /// Its length on the map.
    pub fn length(&self) -> f64 {
        let inner: f64 = self.at.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
        inner + self.at.last().map_or(0.0, |last| (self.end - *last).length())
    }

    /// Whether it goes around a place; which way does not count. Only for an outline that comes back.
    pub fn holds(&self, p: Vec2) -> bool {
        let mut inside = false;
        for i in 0..self.at.len() {
            let (a, b) = (self.at[i], self.at[(i + 1) % self.at.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                inside = !inside;
            }
        }
        inside
    }

    /// The distance of a place from the outline, on the map.
    pub fn away(&self, p: Vec2) -> f64 {
        let ends = self.at.iter().skip(1).chain([&self.end]);
        self.at.iter().zip(ends).map(|(&a, &b)| beside(p, a, b)).fold(f64::INFINITY, f64::min)
    }

    /// The mean width of what it goes around.
    pub fn width(&self) -> f64 {
        2.0 * self.area().abs() / self.length().max(1e-300)
    }
}

/// The distance of a place from a straight piece.
fn beside(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let way = b - a;
    let long = way.dot(way);
    let t = if long > 0.0 { ((p - a).dot(way) / long).clamp(0.0, 1.0) } else { 0.0 };
    (p - a - way * t).length()
}
