// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The flat map of a surface on which a face is cut into triangles.

use crate::measure::Ground;
use geom::{Curve, DISTANCE, Frame, Segment, SplineSurface, Surface, angle_near};
use num::{Error, Result, Vec2, Vec3};
use std::cell::Cell;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// Lengths up to this count as none, in millimetres.
pub(crate) const SAME: f64 = 1e-6;

/// A flat map that covers all of a face. Its places are about in millimetres, and the side of the surface to which the
/// normal points is seen from above: what runs counter-clockwise there does so on the map.
pub(crate) enum Sheet<'a> {
    /// The plane itself.
    Flat(Frame),
    /// A ball seen from the point opposite to the middle of the map (stereographic). Only that point is missing.
    Ball { frame: Frame, radius: f64 },
    /// A ring whose tube crosses its axis, or a spline surface like an egg, between the two points in which it shrinks to
    /// nothing: laid on a ball with these points as its poles, which is seen as above.
    Spindle(Spindle<'a>),
    /// u and v, each times its scale. Where the surface comes back to itself the map goes on, copy after copy.
    Rolled(Rolled<'a>),
    /// Around a tip or a pole, which lies in the middle: the other parameter is the distance from there.
    Fan(Fan<'a>),
    /// A slice of a tube that crosses its axis, from one tip to the other.
    Slice(Slice<'a>),
}

pub(crate) struct Rolled<'a> {
    ground: Ground<'a>,
    /// Millimetres per unit of u and of v.
    scale: [f64; 2],
    /// After how much, on the map, the surface comes back to itself; 0 where it does not.
    pub period: [f64; 2],
    /// Of the last circle around each axis its radius, where its lines begin and how many there are: `cut` asks for the
    /// same ones again and again.
    lines: Cell<[Option<(f64, f64, usize)>; 2]>,
}

/// Each row around the axis keeps its true length, counted from the middle of the slice, as in the sinusoidal map of a
/// globe (Snyder, Map Projections: A Working Manual, 1987).
pub(crate) struct Slice<'a> {
    ground: Ground<'a>,
    major: f64,
    minor: f64,
    /// The angle around the axis in the middle of the slice.
    middle: f64,
}

pub(crate) struct Spindle<'a> {
    ground: Ground<'a>,
    kind: Kind,
    /// Of the ball: x, y and z of the ring itself, turned until the middle of the map lies on its z axis.
    view: Frame,
    size: f64,
}

/// What lies on the ball of a `Spindle`.
#[derive(Clone, Copy)]
enum Kind {
    /// The part of a ring inside, like a lemon, or the one outside, like an apple, and the angle around the tube from the
    /// equator to a tip.
    Ring {
        inner: bool,
        reach: f64,
    },
    Egg(Egg),
}

/// A spline surface that shrinks to a point at both ends of u or of v.
#[derive(Clone, Copy, Debug)]
pub(super) struct Egg {
    /// 0 when u goes around the tips, 1 when v does.
    around: usize,
    /// The middle of the parameter that goes around, and the angle on the ball for each unit of it. It is negative when v
    /// goes around, so that the side to which the normal points is outside.
    middle: f64,
    turn: f64,
    /// The other parameter in the lower tip and in the upper one, and the two points.
    ends: (f64, f64),
    points: [Vec3; 2],
    /// The radius of a ball about as large.
    size: f64,
}

impl Egg {
    /// `None` for a surface without two tips opposite to each other.
    pub fn new(surface: &Surface, tips: &[Tip]) -> Option<Egg> {
        let Surface::Spline(spline) = surface else { return None };
        let [low, high] = [0, 1].into_iter().find_map(|around| {
            let mut own = tips.iter().filter(|tip| tip.around == around);
            Some([*own.next()?, *own.next()?])
        })?;
        let around = low.around;
        let (u, v) = (spline.domain_u(), spline.domain_v());
        let (own, is_closed) = if around == 0 { (u, spline.is_closed_u()) } else { (v, spline.is_closed_v()) };
        let (middle, ends) = ((own.0 + own.1) / 2.0, (low.at.0, high.at.0));
        // How long it is around the middle, and from tip to tip
        let mut long = [0.0; 2];
        for i in 0..16 {
            let part = |(from, to): (f64, f64)| from + (to - from) * (f64::from(i) + 0.5) / 16.0;
            let (a, b) = ([part(own), (ends.0 + ends.1) / 2.0], [middle, part(ends)]);
            let speed = |[turn, away]: [f64; 2]| {
                if around == 0 { spline.derivatives(turn, away) } else { spline.derivatives(away, turn) }
            };
            let (a, b) = (speed(a), speed(b));
            let (across, along) = if around == 0 { (a.u, b.v) } else { (a.v, b.u) };
            long[0] += across.length() * (own.1 - own.0) / 16.0;
            long[1] += along.length() * (ends.1 - ends.0) / 16.0;
        }
        let size = (long[1] / PI).max(1e-12);
        // An open surface leaves a gap on the ball
        let angle = if is_closed { TAU } else { (long[0] / size).clamp(0.2, 5.5) };
        let turn = angle / (own.1 - own.0) * if around == 0 { 1.0 } else { -1.0 };
        Some(Egg { around, middle, turn, ends, points: [low.point, high.point], size })
    }

    /// The place on the ball, with the radius 1. Where both tips are one point, the one on the side of `before` counts.
    fn on_ball(&self, ground: &Ground, p: Vec3, before: Option<Vec3>) -> Vec3 {
        let [below, above] = self.points.map(|tip| (tip - p).length() < SAME);
        if below || above {
            let up =
                if below && above { before.map_or(1.0, |before| before.z) } else { f64::from(u8::from(above)) - 0.5 };
            return Vec3::Z * if up < 0.0 { -1.0 } else { 1.0 };
        }
        let foot = ground.place(p);
        let (turn, away) = if self.around == 0 { (foot.u, foot.v) } else { (foot.v, foot.u) };
        let height = ((away - self.ends.0) / (self.ends.1 - self.ends.0)).clamp(0.0, 1.0) * PI - FRAC_PI_2;
        let (angle, (sin, cos)) = ((turn - self.middle) * self.turn, height.sin_cos());
        Vec3::new(angle.cos() * cos, angle.sin() * cos, sin)
    }

    fn parameters(&self, surface: &Surface, on_ball: Vec3) -> [f64; 2] {
        let height = on_ball.z.atan2(on_ball.x.hypot(on_ball.y)) / PI + 0.5;
        let mut turn = self.middle + on_ball.y.atan2(on_ball.x) / self.turn;
        if let Surface::Spline(spline) = surface {
            let (first, last) = if self.around == 0 { spline.domain_u() } else { spline.domain_v() };
            turn = turn.clamp(first, last);
        }
        let away = self.ends.0 + (self.ends.1 - self.ends.0) * height.clamp(0.0, 1.0);
        if self.around == 0 { [turn, away] } else { [away, turn] }
    }
}

pub(crate) struct Fan<'a> {
    ground: Ground<'a>,
    /// 0 when u goes around the tip, 1 when v does.
    around: usize,
    /// The other parameter at the tip, and 1 or -1 for the way in which it leads away from it.
    tip: (f64, f64),
    /// Millimetres per unit of that parameter, and turns on the map per unit of the one that goes around.
    scale: (f64, f64),
    /// The middle of the parameter that goes around.
    middle: f64,
    /// How far from the tip the surface has another one, on the map; 0 where it has none.
    end: f64,
}

/// Where a surface shrinks to a point: `around` as in `Fan`, then `tip`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tip {
    around: usize,
    at: (f64, f64),
    pub point: Vec3,
}

/// A point that lies farther beside a place than this part of its triangle does not tell how high the surface is there. The
/// height is then wrong by four times the square of it at most, as a part of itself.
const SIDEWAYS: f64 = 0.05;

/// A spline surface that turns by more than this on a way between two corners, in radians, has to get corners between.
/// Up to half a turn the triangles find their shape alone.
const WINDS: f64 = 4.0;
/// On a way shorter than this on the map, in millimetres, nothing winds.
const SHORT: f64 = 0.1;

impl Tip {
    /// Whether the surface runs from one of the two to the other, and around both of them.
    pub fn is_opposite(&self, other: &Tip) -> bool {
        self.around == other.around && self.at.1 == -other.at.1 && self.at.0 != other.at.0
    }
}

/// The poles of a ball, for a face that needs them as tips.
pub(super) fn poles(frame: &Frame, radius: f64) -> [Tip; 2] {
    [1.0, -1.0].map(|way| Tip {
        around: 0,
        at: (-way * FRAC_PI_2, way),
        point: frame.origin - frame.z * (way * radius),
    })
}

/// The two points in which the skin of a tube that crosses its axis ends: its outer one, or its inner one if `major` is
/// negative. The body's own mesh is made without them.
pub(crate) fn tips_of_tube(surface: &Surface) -> Vec<Tip> {
    let Surface::Torus { major, minor, .. } = surface else { return Vec::new() };
    if major >= minor {
        return Vec::new();
    }
    let end = (-major / minor).acos();
    [(-end, 1.0), (end, -1.0)].map(|at| Tip { around: 0, at, point: surface.point(0.0, at.0) }).into()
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

/// A ring whose tube crosses its axis is two surfaces between the same two tips: an apple outside and a lemon inside of it.
/// This is the one that `places` lie on, as a turned arc with the same points and normals. `None` for all other surfaces.
pub(super) fn half_ring(surface: &Surface, places: &[Vec3]) -> Option<Surface> {
    let Surface::Torus { frame, major, minor } = surface else { return None };
    let out = |p: Vec3| (p - frame.origin).cross(frame.z).length();
    let far = places.iter().copied().max_by(|a, b| out(*a).total_cmp(&out(*b)))?;
    if minor <= major {
        return None;
    }
    let tip = (-major / minor).acos();
    let is_lemon = major + minor * surface.nearest(far).v.cos() < 0.0;
    let (start, end) = if is_lemon { (tip, TAU - tip) } else { (-tip, tip) };
    let tube = Frame { origin: frame.origin + frame.x * *major, x: frame.x, y: frame.z, z: -frame.y };
    let mut arc = Segment { curve: Curve::Circle { frame: tube, radius: *minor }, start, end }.to_spline();
    for at in [0, arc.points.len() - 1] {
        arc.points[at] = frame.origin + frame.z * (arc.points[at] - frame.origin).dot(frame.z);
    }
    // Behind the axis the arc has to run the other way, so that the normal looks away from the tube as on the ring
    let arc = if is_lemon { arc.reversed() } else { arc };
    Some(Surface::Spline(Arc::new(SplineSurface::revolved(&arc, frame, 0.0, TAU))))
}

impl Spindle<'_> {
    /// The place on the ball, with the radius 1. Where both tips are one point, the one on the side of `before` counts.
    pub fn on_ball(&self, p: Vec3, before: Option<Vec3>) -> Vec3 {
        let (inner, reach) = match &self.kind {
            Kind::Ring { inner, reach } => (*inner, *reach),
            Kind::Egg(egg) => return egg.on_ball(&self.ground, p, before),
        };
        let Surface::Torus { frame, major, minor } = self.ground.surface else { return Vec3::Z };
        let local = frame.local(p);
        if local.x.hypot(local.y) < SAME {
            let up = if major < minor && local.z != 0.0 { local.z } else { before.map_or(1.0, |before| before.z) };
            return Vec3::Z * if up < 0.0 { -1.0 } else { 1.0 };
        }
        let foot = self.ground.place(p);
        let beside = if inner { -angle_near(foot.v - PI, 0.0) } else { angle_near(foot.v, 0.0) };
        let (sin, cos) = (beside / reach * FRAC_PI_2).clamp(-FRAC_PI_2, FRAC_PI_2).sin_cos();
        Vec3::new(foot.u.cos() * cos, foot.u.sin() * cos, sin)
    }

    fn parameters(&self, on_ball: Vec3) -> [f64; 2] {
        let (inner, reach) = match &self.kind {
            Kind::Ring { inner, reach } => (*inner, *reach),
            Kind::Egg(egg) => return egg.parameters(self.ground.surface, on_ball),
        };
        let beside = on_ball.z.atan2(on_ball.x.hypot(on_ball.y)) / FRAC_PI_2 * reach;
        [on_ball.y.atan2(on_ball.x), if inner { PI - beside } else { beside }]
    }

    /// The tips on the map, each with its point. One that lies opposite to the middle of the map is left out.
    pub fn tips(&self) -> Vec<(Vec2, Vec3)> {
        let point = |way: f64| {
            let local = self.view.local(Vec3::Z * way);
            let [u, v] = self.parameters(Vec3::Z * way);
            (local.z > 1e-12 - 1.0).then(|| (flat(local, self.size), self.ground.surface.point(u, v)))
        };
        [1.0, -1.0].into_iter().filter_map(point).collect()
    }
}

/// A place on a ball with the radius 1 on its flat map, seen from the point below.
fn flat(local: Vec3, size: f64) -> Vec2 {
    Vec2::new(local.x, local.y) * (2.0 * size / (1.0 + local.z).max(1e-15))
}

/// The place on the ball that belongs to one on the map.
fn on_ball(at: Vec2, size: f64) -> Vec3 {
    let q = at * (0.5 / size);
    let square = q.dot(q);
    Vec3::new(2.0 * q.x, 2.0 * q.y, 1.0 - square) * (1.0 / (1.0 + square))
}

/// Whether the tube of a ring reaches its axis, so that the surface shrinks to a point in two places.
pub(super) fn is_spindle(surface: &Surface) -> bool {
    matches!(surface, Surface::Torus { major, minor, .. } if major.abs() <= *minor)
}

impl<'a> Sheet<'a> {
    /// The part of a ring that crosses its axis on which these points lie, seen from above `middle`, a direction in the
    /// frame of the ring.
    pub fn spindle(surface: &'a Surface, places: &[Vec3], middle: Vec3) -> Result<Sheet<'a>> {
        let Surface::Torus { frame, major, minor } = surface else {
            return Err(Error::broken("a ring that is none"));
        };
        let out = |p: &Vec3| {
            let local = frame.local(*p);
            local.x.hypot(local.y)
        };
        let far = places.iter().max_by(|a, b| out(a).total_cmp(&out(b)));
        let ground = Ground::new(surface);
        let inner = far.is_some_and(|p| major + minor * ground.nearest(*p).v.cos() < 0.0);
        let outside = (-major / minor).clamp(-1.0, 1.0).acos();
        let view = Frame::around(Vec3::ZERO, middle).ok_or_else(|| Error::broken("a map without a middle"))?;
        let reach = if inner { PI - outside } else { outside };
        Ok(Sheet::Spindle(Spindle { ground, kind: Kind::Ring { inner, reach }, view, size: *minor }))
    }

    /// A spline surface with two tips, seen from above `middle`, a direction on its ball.
    pub(super) fn egg(surface: &'a Surface, egg: Egg, middle: Vec3) -> Result<Sheet<'a>> {
        let view = Frame::around(Vec3::ZERO, middle).ok_or_else(|| Error::broken("a map without a middle"))?;
        Ok(Sheet::Spindle(Spindle { ground: Ground::new(surface), kind: Kind::Egg(egg), view, size: egg.size }))
    }

    pub fn ball(frame: &Frame, radius: f64, middle: Vec3) -> Result<Sheet<'a>> {
        let frame = Frame::around(frame.origin, middle).ok_or_else(|| Error::broken("a ball without a middle"))?;
        Ok(Sheet::Ball { frame, radius })
    }

    /// Whether the surface is that of a cylinder or a cone.
    pub fn is_ruled(&self) -> bool {
        let (Sheet::Rolled(Rolled { ground, .. }) | Sheet::Fan(Fan { ground, .. })) = self else { return false };
        matches!(ground.surface, Surface::Cylinder { .. } | Surface::Cone { .. })
    }

    /// The spline surface of a map with u and v side by side, and how many millimetres a unit of them is there.
    pub fn grid(&self) -> Option<(&SplineSurface, [f64; 2])> {
        match self {
            Sheet::Rolled(Rolled { ground, scale, .. }) => match ground.surface {
                Surface::Spline(spline) => Some((spline, *scale)),
                _ => None,
            },
            _ => None,
        }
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
            Surface::Torus { major, minor, .. } => ([major.abs(), *minor], [TAU, TAU]),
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
        Sheet::Rolled(Rolled { ground: Ground::new(surface), scale, period, lines: Cell::default() })
    }

    /// Around a tip. `both` tells that the surface has another one at its other end.
    pub fn fan(surface: &'a Surface, tip: Tip, both: bool) -> Sheet<'a> {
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
            Surface::Sphere { radius, .. } => (0.0, 1.0, *radius),
            // On the map a point close to the tip is as far from it as from the axis
            Surface::Torus { minor, .. } => (0.0, 1.0, minor * tip.at.0.sin().abs()),
            _ => (0.0, 1.0, 1.0),
        };
        let long = match surface {
            Surface::Sphere { .. } => PI,
            Surface::Spline(spline) => {
                let (first, last) = if tip.around == 0 { spline.domain_v() } else { spline.domain_u() };
                last - first
            }
            _ => 0.0,
        };
        Sheet::Fan(Fan {
            ground: Ground::new(surface),
            around: tip.around,
            tip: tip.at,
            scale: (length, turns),
            middle,
            end: if both { long * length } else { 0.0 },
        })
    }

    /// How far from its middle the map around a tip ends, because the surface has another tip there.
    pub fn end(&self) -> Option<f64> {
        if let Sheet::Fan(Fan { end, .. }) = self { (*end > 0.0).then_some(*end) } else { None }
    }

    /// How far a place between corners of a triangle lies beside the surface, with the point of the surface at the same
    /// place of the map and the normal there. `long` is the length of the side or triangle that it lies in.
    pub fn off(&self, p: Vec3, at: Vec2, point: Vec3, normal: Option<Vec3>, long: f64) -> f64 {
        let away = point - p;
        let Some(normal) = normal else { return away.length() };
        let height = normal.dot(away).abs();
        // Around the far tip the map is so wide that the two places can lie side by side, and the height says little
        let Sheet::Fan(Fan { ground, end, .. }) = self else { return height };
        if *end == 0.0 || (away - normal * normal.dot(away)).length() <= SIDEWAYS * long {
            return height;
        }
        match ground.surface {
            Surface::Spline(spline) => {
                let [u, v] = self.parameters(at);
                spline.nearest_from(p, u, v).distance.abs()
            }
            surface => surface.nearest(p).distance.abs(),
        }
    }

    /// A map of a slice around this angle; `None` when the surface is no tube.
    pub fn slice(surface: &'a Surface, middle: f64) -> Option<Sheet<'a>> {
        let Surface::Torus { major, minor, .. } = surface else { return None };
        Some(Sheet::Slice(Slice { ground: Ground::new(surface), major: *major, minor: *minor, middle }))
    }

    /// The same map with the angle that an open free surface really has around its tip, in place of a quarter turn, so that
    /// lengths across and along keep about the same scale. The body's own mesh is made without it.
    pub fn with_true_angle(mut self) -> Sheet<'a> {
        let Sheet::Fan(fan) = &mut self else { return self };
        let Surface::Spline(spline) = fan.ground.surface else { return self };
        let closed = if fan.around == 0 { spline.is_closed_u() } else { spline.is_closed_v() };
        if closed {
            return self;
        }
        let (own, away) = if fan.around == 0 {
            (spline.domain_u(), spline.domain_v())
        } else {
            (spline.domain_v(), spline.domain_u())
        };
        let beside = fan.tip.0 + fan.tip.1 * (away.1 - away.0) * 1e-3;
        let place =
            |turn: f64, away: f64| if fan.around == 0 { spline.point(turn, away) } else { spline.point(away, turn) };
        let ways = (0..=64).map(|i| {
            let turn = own.0 + (own.1 - own.0) * f64::from(i) / 64.0;
            place(turn, beside) - place(turn, fan.tip.0)
        });
        let ways: Vec<Vec3> = ways.collect();
        let angle: f64 = ways.windows(2).map(|two| two[0].cross(two[1]).length().atan2(two[0].dot(two[1]))).sum();
        if angle > 0.1 {
            fan.scale.1 = angle.min(0.95 * TAU) / (own.1 - own.0);
        }
        self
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
                flat(local * (1.0 / local.length().max(f64::MIN_POSITIVE)), *radius)
            }
            Sheet::Spindle(spindle) => {
                let before = before.map(|before| spindle.view.vector(on_ball(before, spindle.size)));
                flat(spindle.view.local(spindle.on_ball(p, before)), spindle.size)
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
            Sheet::Slice(slice) => {
                let foot = slice.ground.place(p);
                let turn = foot.u - slice.middle;
                let out = (slice.major + slice.minor * foot.v.cos()).max(0.0);
                Vec2::new((turn - (turn / TAU).round() * TAU) * out, foot.v * slice.minor)
            }
        }
    }

    /// The points of a ball or a ring that lie farthest along x, y and z, both ways, wherever they are on the map. With them as
    /// corners a mesh has the same box as its surface. They need not lie in the face.
    pub fn outermost(&self) -> Vec<(Vec2, Vec3)> {
        let ways = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|way| [way, -way]);
        let points: Vec<Vec3> = match self {
            Sheet::Ball { frame, radius }
            | Sheet::Fan(Fan { ground: Ground { surface: Surface::Sphere { frame, radius }, .. }, .. }) => {
                ways.map(|way| frame.origin + way * *radius).collect()
            }
            Sheet::Rolled(Rolled {
                ground: Ground { surface: Surface::Torus { frame, major, minor }, .. }, ..
            }) => {
                // Along the axis of the ring a whole circle is farthest
                let out = |way: Vec3| (way - frame.z * way.dot(frame.z)).unit();
                ways.filter_map(|way| Some(frame.origin + out(way)? * *major + way * *minor)).collect()
            }
            _ => Vec::new(),
        };
        // A map that goes on copy after copy has a face in one of the nearest ones
        let copies = |period: f64| if period > 0.0 { -2..=2 } else { 0..=0 };
        let [wide, high] = self.period();
        let places = |point: Vec3| {
            let at = self.place(point, None);
            let one = move |(i, j): (i32, i32)| (at + Vec2::new(f64::from(i) * wide, f64::from(j) * high), point);
            copies(wide).flat_map(move |i| copies(high).map(move |j| (i, j))).map(one)
        };
        // The point opposite to the middle of the map of a ball has no place there
        let is_there = |&(at, point): &(Vec2, Vec3)| (self.foot(at) - point).length() < SAME;
        points.into_iter().flat_map(places).filter(is_there).collect()
    }

    /// The parameters of a place.
    pub fn parameters(&self, at: Vec2) -> [f64; 2] {
        match self {
            Sheet::Flat(_) | Sheet::Ball { .. } => [at.x, at.y],
            Sheet::Spindle(spindle) => spindle.parameters(spindle.view.vector(on_ball(at, spindle.size))),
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
                } else if let Surface::Sphere { .. } = fan.ground.surface {
                    away = away.clamp(-FRAC_PI_2, FRAC_PI_2);
                }
                if fan.around == 0 { [turn, away] } else { [away, turn] }
            }
            Sheet::Slice(slice) => {
                let v = at.y / slice.minor;
                let out = slice.major + slice.minor * v.cos();
                [slice.middle + if out > SAME { at.x / out } else { 0.0 }, v]
            }
        }
    }

    /// The point of the surface at a place, without the normal.
    pub fn foot(&self, at: Vec2) -> Vec3 {
        match self {
            Sheet::Flat(_) | Sheet::Ball { .. } => self.point(at).0,
            Sheet::Rolled(Rolled { ground, .. })
            | Sheet::Fan(Fan { ground, .. })
            | Sheet::Slice(Slice { ground, .. })
            | Sheet::Spindle(Spindle { ground, .. }) => {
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
                let normal = frame.vector(on_ball(at, *radius));
                (frame.origin + normal * *radius, Some(normal))
            }
            Sheet::Rolled(Rolled { ground, .. })
            | Sheet::Fan(Fan { ground, .. })
            | Sheet::Slice(Slice { ground, .. })
            | Sheet::Spindle(Spindle { ground, .. }) => {
                let [u, v] = self.parameters(at);
                ground.surface.point_and_normal(u, v)
            }
        }
    }

    /// Whether a spline surface turns by so much on the way from one place to another that the places between say nothing
    /// about it: on a tube along a helix a long way can end beside where it began, a whole turn further. A crease, over
    /// which the normal jumps at once, is no such turn: it stays one however often the way is divided.
    pub fn winds(&self, a: Vec2, b: Vec2) -> bool {
        let Sheet::Rolled(Rolled { ground, .. }) = self else { return false };
        if !matches!(ground.surface, Surface::Spline(_)) || (b - a).length() < SHORT {
            return false;
        }
        let mut before = None;
        let (mut turn, mut most) = (0.0, 0.0f64);
        for i in 0..=8 {
            let Some(normal) = self.point(a + (b - a) * (f64::from(i) / 8.0)).1 else { continue };
            if let Some(before) = before {
                let step = normal.cross(before).length().atan2(normal.dot(before));
                (turn, most) = (turn + step, most.max(step));
            }
            before = Some(normal);
        }
        turn - most > WINDS * 7.0 / 8.0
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
            let mut known = rolled.lines.get();
            let (start, count) = match known[axis].filter(|known| known.0 == radius) {
                Some((_, start, count)) => (start, count),
                None => {
                    let lines = whole.facets(DISTANCE, &[])?;
                    known[axis] = Some((radius, lines[0], lines.len()));
                    rolled.lines.set(known);
                    (lines[0], lines.len())
                }
            };
            // Around the tube the lines begin at 0
            let first = if axis == 0 { start } else { 0.0 };
            let step = TAU / (count - 1) as f64;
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
