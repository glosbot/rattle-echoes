// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A ball that touches three surfaces at once, and the surface that it leaves behind when it goes on.

use super::missing;
use crate::ground::Ground;
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::{Error, Result, Vec3, solve};
use std::f64::consts::TAU;
use std::sync::Arc;

/// Places closer than this are one, in millimetres.
const SAME: f64 = 1e-9;

/// A surface that the ball touches.
pub(super) struct Wall<'a> {
    ground: Ground<'a>,
    /// Outside of the body is against the normal of the surface.
    flipped: bool,
}

impl<'a> Wall<'a> {
    pub fn new(surface: &'a Surface, flipped: bool) -> Wall<'a> {
        Wall { ground: Ground::new(surface), flipped }
    }

    /// How far outside of the body a place lies.
    pub fn out(&self, p: Vec3) -> f64 {
        let distance = self.ground.nearest(p, None).distance;
        if self.flipped { -distance } else { distance }
    }

    /// How far outside of the body a place lies, the normal out of the body at its foot, and the parameters there.
    fn look(&self, p: Vec3, from: Option<(f64, f64)>) -> Option<(f64, Vec3, (f64, f64))> {
        let foot = self.ground.nearest(p, from);
        let normal = self.ground.surface.normal(foot.u, foot.v)?;
        let at = (foot.u, foot.v);
        Some(if self.flipped { (-foot.distance, -normal, at) } else { (foot.distance, normal, at) })
    }
}

/// The ball at one place of its way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rest {
    pub centre: Vec3,
    pub radius: f64,
    /// Where it touches the first group, the middle and the other group.
    pub touch: [Vec3; 3],
    /// The way out of the body at these places.
    pub out: [Vec3; 3],
}

/// The ball that touches three walls and has its centre in the plane through `on` with the normal `along`. `sign` is -1
/// where it lies in the material and 1 where it lies in the air. None where there is none near `guess`.
pub(super) fn rest(walls: &[&Wall; 3], sign: f64, guess: (Vec3, f64), (on, along): (Vec3, Vec3)) -> Option<Rest> {
    let (mut centre, mut radius) = guess;
    let mut feet = [None; 3];
    for _ in 0..60 {
        let mut looks = [(0.0, Vec3::ZERO, (0.0, 0.0)); 3];
        for k in 0..3 {
            looks[k] = walls[k].look(centre, feet[k])?;
            feet[k] = Some(looks[k].2);
        }
        let row = |n: Vec3, last: f64| [n.x, n.y, n.z, last];
        let slopes = [row(looks[0].1, -sign), row(looks[1].1, -sign), row(looks[2].1, -sign), row(along, 0.0)];
        let off = |k: usize| looks[k].0 - sign * radius;
        let values = [off(0), off(1), off(2), (centre - on).dot(along)];
        let step = solve(slopes, values)?;
        let mut way = Vec3::new(step[0], step[1], step[2]);
        let mut wider = step[3];
        let size = way.length().max(wider.abs());
        if size < 1e-13 * (1.0 + centre.length()) || (size < 1e-11 && values.iter().all(|value| value.abs() < 1e-12)) {
            let touch = looks.map(|(distance, out, _)| centre - out * distance);
            return (radius > SAME).then_some(Rest { centre, radius, touch, out: looks.map(|look| look.1) });
        }
        // Far from the place a step must not leave the body
        let most = 2.0 * radius.abs().max(1e-3);
        if size > most {
            (way, wider) = (way * (most / size), wider * (most / size));
        }
        centre = centre - way;
        radius = (radius - wider).max(radius * 0.1);
    }
    None
}

/// The way of the ball and what it leaves, as far as it is known exactly.
#[derive(Clone, Debug)]
pub(super) enum Kind {
    /// Between three planes: the centre goes along a line.
    Straight,
    /// Around the axis that all three surfaces share.
    Around(Frame),
    /// Anything else is followed step by step.
    Free,
}

/// The axis of a surface that looks the same all around it.
fn axis(surface: &Surface) -> Option<(Vec3, Option<Vec3>)> {
    match surface {
        Surface::Cylinder { frame, .. } | Surface::Cone { frame, .. } | Surface::Torus { frame, .. } => {
            Some((frame.origin, Some(frame.z)))
        }
        Surface::Sphere { frame, .. } => Some((frame.origin, None)),
        _ => None,
    }
}

impl Kind {
    pub fn new(surfaces: [&Surface; 3]) -> Kind {
        if surfaces.iter().all(|surface| matches!(surface, Surface::Plane { .. })) {
            return Kind::Straight;
        }
        if surfaces.iter().any(|surface| matches!(surface, Surface::Spline(_))) {
            return Kind::Free;
        }
        let along = surfaces.iter().find_map(|surface| match surface {
            Surface::Plane { frame } => Some(frame.z),
            other => axis(other)?.1,
        });
        let on = surfaces.iter().find_map(|surface| axis(surface));
        let (Some(along), Some((on, _))) = (along, on) else { return Kind::Free };
        let fits = |surface: &&Surface| match surface {
            Surface::Plane { frame } => frame.z.cross(along).length() < 1e-10,
            other => axis(other).is_some_and(|(place, way)| {
                let off = place - on;
                (off - along * off.dot(along)).length() < 1e-8
                    && way.is_none_or(|way| way.cross(along).length() < 1e-10)
            }),
        };
        match Frame::around(on, along) {
            Some(frame) if surfaces.iter().all(fits) => Kind::Around(frame),
            _ => Kind::Free,
        }
    }

    /// The surface between two places of the ball, and the lines on which it touches the first group and the other group,
    /// from the first place to the last. `between` gives the ball at a part of the way.
    pub fn surface(
        &self,
        ends: [&Rest; 2],
        between: &mut dyn FnMut(f64) -> Option<Rest>,
    ) -> Result<(Surface, [Segment; 2])> {
        let broken = || Error::broken("a ball between three faces has no way");
        match self {
            Kind::Straight => {
                let way = ends[1].centre - ends[0].centre;
                let along = way.unit().ok_or_else(broken)?;
                let line = |k: usize| -> Result<Segment> {
                    let direction = (ends[1].touch[k] - ends[0].touch[k]).unit().ok_or_else(broken)?;
                    let end = (ends[1].touch[k] - ends[0].touch[k]).length();
                    Ok(Segment { curve: Curve::Line { origin: ends[0].touch[k], direction }, start: 0.0, end })
                };
                let frame = Frame::new(ends[0].centre, along, ends[0].out[1]).ok_or_else(broken)?;
                // The sine of the angle at which the ball grows
                let grows = (ends[1].radius - ends[0].radius) / way.length();
                let surface = if grows.abs() < 1e-11 {
                    Surface::Cylinder { frame, radius: ends[0].radius }
                } else {
                    let half_angle = grows.asin();
                    Surface::Cone { frame, radius: ends[0].radius / half_angle.cos(), half_angle }
                };
                Ok((surface, [line(0)?, line(2)?]))
            }
            Kind::Around(axis) => {
                let place = |p: Vec3| {
                    let local = axis.local(p);
                    (local.x.hypot(local.y), local.z, local.y.atan2(local.x))
                };
                let (major, height, start) = place(ends[0].centre);
                // Places in between tell which way it goes around, and how far
                let (mut whole, mut last) = (0.0, start);
                for quarter in 1..=4 {
                    let centre = if quarter == 4 {
                        ends[1].centre
                    } else {
                        between(f64::from(quarter) / 4.0).ok_or_else(broken)?.centre
                    };
                    let next = geom::angle_near(place(centre).2, last);
                    (whole, last) = (whole + next - last, next);
                }
                if major < SAME {
                    return Err(missing("a full round at the middle of a round body"));
                }
                let circle = |k: usize| {
                    let (radius, high, _) = place(ends[0].touch[k]);
                    let frame = Frame { origin: axis.origin + axis.z * high, ..*axis };
                    Segment { curve: Curve::Circle { frame, radius }, start, end: start + whole }
                };
                let frame = Frame { origin: axis.origin + axis.z * height, ..*axis };
                Ok((Surface::Torus { frame, major, minor: ends[0].radius }, [circle(0), circle(2)]))
            }
            Kind::Free => free(ends, between),
        }
    }
}

/// The surface lies no farther than this beside the ball, in millimetres.
const NEAR: f64 = 1e-6;

/// The spline surface through arcs of the ball, ever more until it is close enough between them.
fn free(ends: [&Rest; 2], between: &mut dyn FnMut(f64) -> Option<Rest>) -> Result<(Surface, [Segment; 2])> {
    const MOST: usize = 4000;
    let lost = || missing("a full round along faces between which the ball does not roll on evenly");
    let mut known = vec![(0.0, *ends[0])];
    for k in 1..32 {
        let part = f64::from(k) / 32.0;
        known.push((part, between(part).ok_or_else(lost)?));
    }
    known.push((1.0, *ends[1]));
    while known.len() < 2 * MOST {
        let arcs = known.iter().step_by(2).map(|(_, rest)| section(rest)).collect::<Result<Vec<Spline>>>()?;
        let made = SplineSurface::through(&arcs, false, None, None);
        let made = made.map_err(|why| Error::broken(format!("full round: {why}")))?;
        let finder = made.finder();
        let off = |rest: &Rest| {
            let beside = |from: Vec3, to: Vec3| {
                [0.0, 0.25, 0.5, 0.75].map(|part| {
                    let way = ((from - rest.centre) * (1.0 - part) + (to - rest.centre) * part).unit();
                    way.map_or(0.0, |way| finder.nearest(rest.centre + way * rest.radius).distance.abs())
                })
            };
            let all = [beside(rest.touch[0], rest.touch[1]), beside(rest.touch[2], rest.touch[1])];
            all.into_iter().flatten().fold(0.0, f64::max)
        };
        let wide: Vec<bool> = known.iter().skip(1).step_by(2).map(|(_, rest)| off(rest) > NEAR).collect();
        if !wide.contains(&true) {
            let lines = [0.0, 1.0].map(|u| {
                let line = made.line_at_u(u);
                let (start, end) = line.domain();
                Segment { curve: Curve::Spline(line.into()), start, end }
            });
            return Ok((Surface::Spline(Arc::new(made)), lines));
        }
        let mut finer = Vec::new();
        for (three, wide) in known.windows(3).step_by(2).zip(wide) {
            finer.push(three[0]);
            for pair in three.windows(2) {
                if wide {
                    let part = (pair[0].0 + pair[1].0) * 0.5;
                    finer.push((part, between(part).ok_or_else(lost)?));
                }
                if pair[1].0 != three[2].0 {
                    finer.push(pair[1]);
                }
            }
        }
        finer.push(known[known.len() - 1]);
        known = finer;
    }
    Err(missing("a full round whose surface does not come close enough to the ball"))
}

/// The arc from the first group over the middle to the other group, as a spline from 0 to 1 of two pieces.
fn section(rest: &Rest) -> Result<Spline> {
    let ends = [0, 1, 2].map(|k| rest.touch[k] - rest.centre);
    let (mut points, mut weights) = (vec![rest.touch[0]], vec![1.0]);
    for pair in ends.windows(2) {
        let cos = pair[0].dot(pair[1]) / (rest.radius * rest.radius);
        if cos < -0.99 {
            return Err(missing("a full round that covers almost all of the ball"));
        }
        points.extend([rest.centre + (pair[0] + pair[1]) / (1.0 + cos), rest.centre + pair[1]]);
        weights.extend([((1.0 + cos) / 2.0).sqrt(), 1.0]);
    }
    Ok(Spline { degree: 2, knots: vec![0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0], points, weights })
}

/// The arc on which a resting ball leaves the surface, from the first group over the middle to the other one.
pub(super) fn arc(rest: &Rest) -> Result<Segment> {
    let broken = || Error::broken("a full round has no width");
    let [a, m, c] = [0, 1, 2].map(|k| rest.touch[k]);
    // The three places lie on a circle of the ball. Where the ball grows, it is no great circle
    let normal = (m - a).cross(c - m).unit().ok_or_else(broken)?;
    let centre = rest.centre + normal * (a - rest.centre).dot(normal);
    let frame = Frame::new(centre, normal, a - centre).ok_or_else(broken)?;
    let radius = (a - centre).length();
    let local = frame.local(c);
    let end = local.y.atan2(local.x).rem_euclid(TAU);
    Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
}
