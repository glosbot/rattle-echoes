// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat map of a surface on which a face is cut into triangles.

use crate::measure::Ground;
use geom::{Curve, DISTANCE, Frame, Segment, Surface};
use num::{Error, Result, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Lengths up to this count as none, in millimetres.
pub(super) const SAME: f64 = 1e-6;

/// A flat map that covers all of a face. Its places are about in millimetres, and the side of the surface to which the
/// normal points is seen from above: what runs counter-clockwise there does so on the map.
pub(super) enum Sheet<'a> {
    /// The plane itself.
    Flat(Frame),
    /// A ball seen from the point opposite to the middle of the map (stereographic). Only that point is missing.
    Ball { frame: Frame, radius: f64 },
    /// u and v, each times its scale. Where the surface comes back to itself the map goes on, copy after copy.
    Rolled(Rolled<'a>),
    /// Around a tip or a pole, which lies in the middle: the other parameter is the distance from there.
    Fan(Fan<'a>),
}

pub(super) struct Rolled<'a> {
    ground: Ground<'a>,
    /// Millimetres per unit of u and of v.
    scale: [f64; 2],
    /// After how much, on the map, the surface comes back to itself; 0 where it does not.
    pub period: [f64; 2],
}

pub(super) struct Fan<'a> {
    ground: Ground<'a>,
    /// 0 when u goes around the tip, 1 when v does.
    around: usize,
    /// The other parameter at the tip, and 1 or -1 for the way in which it leads away from it.
    tip: (f64, f64),
    /// Millimetres per unit of that parameter, and turns on the map per unit of the one that goes around.
    scale: (f64, f64),
    /// The middle of the parameter that goes around.
    middle: f64,
}

/// Where a surface shrinks to a point: `around` as in `Fan`, then `tip`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tip {
    around: usize,
    at: (f64, f64),
    pub point: Vec3,
}

/// The points in which a surface shrinks to nothing. A ball has two, but its map needs no care for them.
pub(crate) fn tips(surface: &Surface) -> Vec<Tip> {
    match surface {
        Surface::Cone { frame, radius, half_angle } => {
            let v = -radius / half_angle.tan();
            let point = frame.origin + frame.z * v;
            [1.0, -1.0].into_iter().map(|way| Tip { around: 0, at: (v, way), point }).collect()
        }
        Surface::Spline(spline) => {
            let mut result = Vec::new();
            for around in [0, 1] {
                let (first, last) = if around == 0 { spline.domain_v() } else { spline.domain_u() };
                for (at, way) in [(first, 1.0), (last, -1.0)] {
                    let line = if around == 0 { spline.line_at_v(at) } else { spline.line_at_u(at) };
                    let point = line.points[0];
                    if line.points.iter().all(|p| (*p - point).length() < SAME) {
                        result.push(Tip { around, at: (at, way), point });
                    }
                }
            }
            result
        }
        _ => Vec::new(),
    }
}

impl<'a> Sheet<'a> {
    pub fn ball(frame: &Frame, radius: f64, middle: Vec3) -> Result<Sheet<'a>> {
        let frame = Frame::around(frame.origin, middle).ok_or_else(|| Error::broken("a ball without a middle"))?;
        Ok(Sheet::Ball { frame, radius })
    }

    /// u and v side by side, for a face that lies near `places`.
    pub fn rolled(surface: &'a Surface, places: &[Vec3]) -> Sheet<'a> {
        let (scale, period) = match surface {
            Surface::Cylinder { radius, .. } => ([*radius, 1.0], [TAU, 0.0]),
            Surface::Cone { frame, half_angle, .. } => {
                let widths = places.iter().map(|p| {
                    let local = frame.local(*p);
                    local.x.hypot(local.y)
                });
                let mean = widths.sum::<f64>() / places.len().max(1) as f64;
                ([mean.max(SAME), 1.0 / half_angle.cos()], [TAU, 0.0])
            }
            Surface::Sphere { radius, .. } => ([*radius; 2], [TAU, 0.0]),
            Surface::Torus { major, minor, .. } => ([*major, *minor], [TAU, TAU]),
            Surface::Spline(spline) => {
                let ((first_u, last_u), (first_v, last_v)) = (spline.domain_u(), spline.domain_v());
                let turn = |closed: bool, width: f64| if closed { width } else { 0.0 };
                let mut size = [0.0; 2];
                for i in 0..36 {
                    let part = |k: i32| (k as f64 + 0.5) / 6.0;
                    let (a, b) = (part(i / 6), part(i % 6));
                    let there = spline.derivatives(first_u + a * (last_u - first_u), first_v + b * (last_v - first_v));
                    size = [size[0] + there.u.length() / 36.0, size[1] + there.v.length() / 36.0];
                }
                let period =
                    [turn(spline.is_closed_u(), last_u - first_u), turn(spline.is_closed_v(), last_v - first_v)];
                (size.map(|size| size.max(1e-12)), period)
            }
            Surface::Plane { .. } => ([1.0; 2], [0.0; 2]),
        };
        let period = [period[0] * scale[0], period[1] * scale[1]];
        Sheet::Rolled(Rolled { ground: Ground::new(surface), scale, period })
    }

    pub fn fan(surface: &'a Surface, tip: Tip) -> Sheet<'a> {
        let (middle, turns, length) = match surface {
            Surface::Spline(spline) => {
                let (u, v) = (spline.domain_u(), spline.domain_v());
                let (own, away) = if tip.around == 0 { (u, v) } else { (v, u) };
                let closed = if tip.around == 0 { spline.is_closed_u() } else { spline.is_closed_v() };
                let turn = if closed { TAU } else { FRAC_PI_2 };
                let middle = (own.0 + own.1) * 0.5;
                let mut length = 0.0;
                for i in 0..8 {
                    let t = away.0 + (away.1 - away.0) * (i as f64 + 0.5) / 8.0;
                    let there =
                        if tip.around == 0 { spline.derivatives(middle, t) } else { spline.derivatives(t, middle) };
                    length += if tip.around == 0 { there.v } else { there.u }.length() / 8.0;
                }
                (middle, turn / (own.1 - own.0), length.max(1e-12))
            }
            Surface::Cone { half_angle, .. } => (0.0, 1.0, half_angle.sin().abs() / half_angle.cos()),
            _ => (0.0, 1.0, 1.0),
        };
        Sheet::Fan(Fan {
            ground: Ground::new(surface),
            around: tip.around,
            tip: tip.at,
            scale: (length, turns),
            middle,
        })
    }

    /// Whether the map repeats itself.
    pub fn period(&self) -> [f64; 2] {
        if let Sheet::Rolled(rolled) = self { rolled.period } else { [0.0; 2] }
    }

    /// The place of a point of the surface; of its copies the one nearest to `before`.
    pub fn place(&self, p: Vec3, before: Option<Vec2>) -> Vec2 {
        match self {
            Sheet::Flat(frame) => {
                let local = frame.local(p);
                Vec2::new(local.x, local.y)
            }
            Sheet::Ball { frame, radius } => {
                let local = frame.local(p);
                let size = local.length().max(f64::MIN_POSITIVE);
                let below = (1.0 + local.z / size).max(1e-15);
                Vec2::new(local.x / size, local.y / size) * (2.0 * radius / below)
            }
            Sheet::Rolled(rolled) => {
                let foot = rolled.ground.place(p);
                let mut at = [foot.u * rolled.scale[0], foot.v * rolled.scale[1]];
                if let Some(before) = before {
                    for (at, (before, period)) in at.iter_mut().zip([before.x, before.y].into_iter().zip(rolled.period))
                    {
                        if period > 0.0 {
                            *at -= ((*at - before) / period).round() * period;
                        }
                    }
                }
                Vec2::new(at[0], at[1])
            }
            Sheet::Fan(fan) => {
                let foot = fan.ground.place(p);
                let (turn, away) = if fan.around == 0 { (foot.u, foot.v) } else { (foot.v, foot.u) };
                let far = ((away - fan.tip.0) * fan.tip.1).max(0.0) * fan.scale.0;
                if far < SAME {
                    return Vec2::ZERO;
                }
                let (sin, cos) = ((turn - fan.middle) * fan.scale.1).sin_cos();
                Vec2::new(far * cos, far * sin * fan.side())
            }
        }
    }

    /// The parameters of a place.
    fn parameters(&self, at: Vec2) -> [f64; 2] {
        match self {
            Sheet::Flat(_) | Sheet::Ball { .. } => [at.x, at.y],
            Sheet::Rolled(rolled) => {
                let mut result = [at.x / rolled.scale[0], at.y / rolled.scale[1]];
                if let Surface::Spline(spline) = rolled.ground.surface {
                    for (axis, (first, last)) in [spline.domain_u(), spline.domain_v()].into_iter().enumerate() {
                        let t = &mut result[axis];
                        if rolled.period[axis] > 0.0 && !(first..=last).contains(t) {
                            *t = first + (*t - first).rem_euclid(last - first);
                        }
                        *t = t.clamp(first, last);
                    }
                }
                result
            }
            Sheet::Fan(fan) => {
                let far = at.length();
                let angle = if far > 0.0 { (at.y * fan.side()).atan2(at.x) } else { 0.0 };
                let (mut turn, mut away) =
                    (fan.middle + angle / fan.scale.1, fan.tip.0 + fan.tip.1 * far / fan.scale.0);
                if let Surface::Spline(spline) = fan.ground.surface {
                    let (u, v) = (spline.domain_u(), spline.domain_v());
                    let (own, other) = if fan.around == 0 { (u, v) } else { (v, u) };
                    (turn, away) = (turn.clamp(own.0, own.1), away.clamp(other.0, other.1));
                }
                if fan.around == 0 { [turn, away] } else { [away, turn] }
            }
        }
    }

    /// The point of the surface at a place, without the normal.
    pub fn foot(&self, at: Vec2) -> Vec3 {
        match self {
            Sheet::Flat(_) | Sheet::Ball { .. } => self.point(at).0,
            Sheet::Rolled(Rolled { ground, .. }) | Sheet::Fan(Fan { ground, .. }) => {
                let [u, v] = self.parameters(at);
                ground.surface.point(u, v)
            }
        }
    }

    /// The point of the surface at a place, and the normal there. At a tip there may be none.
    pub fn point(&self, at: Vec2) -> (Vec3, Option<Vec3>) {
        match self {
            Sheet::Flat(frame) => (frame.point(Vec3::new(at.x, at.y, 0.0)), Some(frame.z)),
            Sheet::Ball { frame, radius } => {
                let q = at * (0.5 / radius);
                let square = q.dot(q);
                let local = Vec3::new(2.0 * q.x, 2.0 * q.y, 1.0 - square) * (1.0 / (1.0 + square));
                let normal = frame.vector(local);
                (frame.origin + normal * *radius, Some(normal))
            }
            Sheet::Rolled(Rolled { ground, .. }) | Sheet::Fan(Fan { ground, .. }) => {
                let [u, v] = self.parameters(at);
                ground.surface.point_and_normal(u, v)
            }
        }
    }

    /// Where to divide the way from one place to another, as a part of it. On round surfaces that is a regular line, so
    /// all bodies have the same facets there.
    pub fn cut(&self, a: Vec2, b: Vec2) -> Result<f64> {
        let Sheet::Rolled(rolled) = self else { return Ok(0.5) };
        let circles = match rolled.ground.surface {
            Surface::Cylinder { frame, radius } => [Some((*frame, *radius)), None],
            Surface::Cone { frame, radius, half_angle } => {
                let height = (a.y + b.y) * 0.5 / rolled.scale[1];
                [Some((*frame, (radius + height * half_angle.tan()).abs())), None]
            }
            Surface::Torus { frame, major, minor } => {
                let tube = Frame { x: frame.x, y: frame.z, z: -frame.y, ..*frame };
                [Some((*frame, major + minor)), Some((tube, *minor))]
            }
            _ => [None, None],
        };
        let mut best = 0.5;
        let mut off = 0.3;
        for (axis, circle) in circles.into_iter().enumerate() {
            let Some((frame, radius)) = circle.filter(|(_, radius)| *radius > SAME) else { continue };
            let [from, to] = [a, b].map(|p| if axis == 0 { p.x } else { p.y } / rolled.scale[axis]);
            let whole = Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end: TAU };
            // Around the tube the lines begin at 0
            let lines = whole.facets(DISTANCE, &[])?;
            let first = if axis == 0 { lines[0] } else { 0.0 };
            let step = TAU / (lines.len() - 1) as f64;
            let line = first + (((from + to) * 0.5 - first) / step).round() * step;
            let part = (line - from) / (to - from);
            if part.is_finite() && (part - 0.5).abs() < off {
                (best, off) = (part, (part - 0.5).abs());
            }
        }
        Ok(best)
    }
}

impl Fan<'_> {
    /// The map keeps its upper side: which way around the tip that is.
    fn side(&self) -> f64 {
        if self.around == 0 { -self.tip.1 } else { self.tip.1 }
    }
}
