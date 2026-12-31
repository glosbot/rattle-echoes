// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Something flat laid around a face.
//!
//! The flat plane touches the face in one point, the seat. A point of the plane goes as far from there, along the
//! straightest line of the surface in its direction, as it lies from the seat in the plane; what stands above the plane
//! stands as high along the normal. On a cylinder and a cone that is unrolling backwards, and nothing is stretched. On
//! a ball, a ring or a free surface lengths and directions seen from the seat are kept, and farther out lengths across
//! change a little; no way of laying a plane onto such a surface avoids that (Gauss).

use super::course::Course;
use super::image::{COARSEST, Deformed, Rule, deformed, place};
use crate::checks::{finite, known};
use crate::lettering::Seat;
use crate::moved::moved;
use body::measure::Patch;
use body::{Body, Shapes, topology};
use geom::{Curve, Frame, Segment, SplineSurface, Surface, patches};
use num::{Error, Matrix, Result, Vec3};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How far a seat may lie beside its face, in millimetres.
const BESIDE: f64 = 1e-3;
/// The fewest and the most steps along a straightest line.
const STEPS: [usize; 2] = [8, 512];
/// A free surface goes on beyond its end by this share of its range, for the rim of what is fitted there.
const LONGER: f64 = 0.1;
/// A line on a spline surface crosses no more knots than this.
const CROSSED: usize = 10_000;
/// The place where a line crosses a knot is halved at most so often.
const HALVINGS: usize = 60;
/// As a share of the range of a spline surface, places nearer to each other than this are one.
const EDGE: f64 = 1e-13;
/// A line changes over to the piece behind a knot when it lies this far beyond it, as a share of the range. Up to there
/// both pieces are the same but for their last digits, and a line along a knot that both sides pull back stays in one.
const OVER: f64 = 1e-9;
/// So many feet are remembered; then the memory begins anew.
const REMEMBERED: usize = 1_000_000;
/// Two flat directions this near to each other are the same.
const SAME_WAY: f64 = 1e-12;

/// How a flat plane lies on a surface.
pub(super) struct Laid {
    surface: Surface,
    /// 1 when the outside of the body is the side of the normal, -1 when it is the other one.
    side: f64,
    /// The seat, with x along the direction of reading and z out of the body.
    seat: Frame,
    way: Way,
    /// Both directions of a spline surface.
    ranges: Option<[Range; 2]>,
    /// The feet and normals that were found on a free surface, by the bits of x and y. All heights of an upright wall
    /// share them, and so do the top and the bottom of a relief.
    known: RefCell<HashMap<[u64; 2], (Vec3, Vec3)>>,
}

enum Way {
    Flat,
    /// The axis of a cylinder and its radius.
    Around {
        axis: Vec3,
        radius: f64,
    },
    /// The angle of the seat, its distance from the tip along the wall, the half of the opening and the height of the tip.
    /// The frame opens along z.
    Cone {
        frame: Frame,
        angle: f64,
        along: f64,
        half: f64,
        apex: f64,
    },
    Ball {
        centre: Vec3,
        radius: f64,
    },
    /// Straightest lines are followed in so many steps from these parameters, where x and y of the seat are these
    /// changes of u and v.
    Free {
        at: [f64; 2],
        x: [f64; 2],
        y: [f64; 2],
        steps: usize,
    },
}

impl Laid {
    /// `reach` is how far from the seat the flat thing goes, `reversed` says that the body lies on the side of the normal.
    pub fn new(surface: &Surface, reversed: bool, seat: &Seat, reach: f64, within: f64) -> Result<Laid> {
        if !(finite(seat.point) && finite(seat.direction)) {
            return Err(Error::refused("the seat has a place or a direction that is not a number"));
        }
        let foot = surface.nearest(seat.point);
        let (point, normal) = surface.point_and_normal(foot.u, foot.v);
        if (point - seat.point).length() > BESIDE {
            return Err(Error::refused("the seat does not lie on the face"));
        }
        let side = if reversed { -1.0 } else { 1.0 };
        let normal = normal.ok_or_else(|| Error::refused("the seat lies in a tip of its face"))? * side;
        let flat = seat.direction - normal * seat.direction.dot(normal);
        let frame = Frame::new(point, normal, flat).filter(|_| flat.length() > 1e-6 * seat.direction.length());
        let frame = frame.ok_or_else(|| Error::refused("the direction of the seat does not run along the face"))?;
        let mut surface = surface.clone();
        let way = match &surface {
            Surface::Plane { .. } => Way::Flat,
            Surface::Cylinder { frame, radius } => Way::Around { axis: frame.z, radius: *radius },
            Surface::Sphere { frame, radius } => Way::Ball { centre: frame.origin, radius: *radius },
            Surface::Cone { frame: axis, radius, half_angle } => {
                let axis = if *half_angle > 0.0 { *axis } else { Frame { y: -axis.y, z: -axis.z, ..*axis } };
                let half = half_angle.abs();
                let apex = -radius / half.tan();
                let local = axis.local(point);
                let along = (local.z - apex) / half.cos();
                if along <= BESIDE {
                    return Err(Error::refused("the seat lies in the tip of the cone, or behind it"));
                }
                Way::Cone { frame: axis, angle: local.y.atan2(local.x), along, half, apex }
            }
            Surface::Torus { .. } => Way::Free { at: [foot.u, foot.v], x: [0.0; 2], y: [0.0; 2], steps: 0 },
            Surface::Spline(spline) => {
                let longer = longer(spline);
                let foot = longer.nearest(point);
                surface = Surface::Spline(Arc::new(longer));
                Way::Free { at: [foot.u, foot.v], x: [0.0; 2], y: [0.0; 2], steps: 0 }
            }
        };
        let ranges = if let Surface::Spline(spline) = &surface {
            let u = Range::new(&spline.knots_u, spline.domain_u(), spline.is_closed_u());
            Some([u, Range::new(&spline.knots_v, spline.domain_v(), spline.is_closed_v())])
        } else {
            None
        };
        let mut laid = Laid { surface, side, seat: frame, way, ranges, known: RefCell::default() };
        laid.set_steps(reach, within)?;
        Ok(laid)
    }

    /// The directions of the seat in u and v, and as many steps as the straightest lines need.
    fn set_steps(&mut self, reach: f64, within: f64) -> Result<()> {
        let Way::Free { at, .. } = self.way else { return Ok(()) };
        let there = self.surface.derivatives(at[0], at[1]);
        let turn = |way: Vec3| {
            let (e, f, g) = (there.u.dot(there.u), there.u.dot(there.v), there.v.dot(there.v));
            let (a, b) = (way.dot(there.u), way.dot(there.v));
            let square = e * g - f * f;
            [(a * g - b * f) / square, (b * e - a * f) / square]
        };
        let (x, y) = (turn(self.seat.x), turn(self.seat.y));
        if !x.iter().chain(&y).all(|share| share.is_finite()) {
            return Err(Error::refused("the seat lies in a tip of its face"));
        }
        let mut steps = STEPS[0];
        let ends = |laid: &Laid| -> Result<Vec<Vec3>> {
            (0..16)
                .map(|i| {
                    let (sin, cos) = (TAU * f64::from(i) / 16.0).sin_cos();
                    Ok(laid.foot(reach * cos, reach * sin)?.0)
                })
                .collect()
        };
        // As exact as the fit wants it: what the steps leave would look to the fit like a rough surface
        let limit = 0.05 * within.min(COARSEST);
        self.way = Way::Free { at, x, y, steps };
        self.known.get_mut().clear();
        // Where a line leaves the surface nothing can be compared; what is laid there is refused later
        let mut old = ends(self).unwrap_or_default();
        while steps < STEPS[1] {
            steps *= 2;
            self.way = Way::Free { at, x, y, steps };
            self.known.get_mut().clear();
            let new = ends(self).unwrap_or_default();
            // Each halving leaves a sixteenth of the error
            let off = old.iter().zip(&new).map(|(a, b)| (*a - *b).length()).fold(0.0, f64::max) / 15.0;
            if old.len() == new.len() && off <= limit {
                return Ok(());
            }
            old = new;
        }
        if old.is_empty() {
            return Ok(());
        }
        Err(Error::limit("a surface that bends too sharply for straightest lines to be followed on it"))
    }

    /// The point of the face for a point of the plane, and the direction out of the body there.
    pub fn foot(&self, x: f64, y: f64) -> Result<(Vec3, Vec3)> {
        let Frame { origin, x: along_x, y: along_y, z } = self.seat;
        match &self.way {
            Way::Flat => Ok((origin + along_x * x + along_y * y, z)),
            Way::Around { axis, radius } => {
                let way = along_x * x + along_y * y;
                let around = axis.cross(z);
                let turn = way.dot(around) / radius;
                let (sin, cos) = turn.sin_cos();
                // The normal of a hole shows to its axis, so there the way around turns the other way
                let ray = z * cos + around * (sin * self.side);
                let half = (0.5 * turn).sin();
                let level = around * (radius * sin) - z * (2.0 * self.side * radius * half * half);
                Ok((origin + *axis * way.dot(*axis) + level, ray))
            }
            Way::Ball { centre, radius } => {
                // sin(t) / t goes on smoothly through the seat itself
                let t = x.hypot(y) / radius;
                let share = if t < 1e-4 { 1.0 - t * t / 6.0 } else { t.sin() / t };
                let out = (origin - *centre) / *radius;
                let ray = out * t.cos() + (along_x * x + along_y * y) * (share / radius);
                Ok((*centre + ray * *radius, ray * self.side))
            }
            Way::Cone { frame, angle, along, half, apex } => {
                let (sin, cos) = angle.sin_cos();
                let around = frame.vector(Vec3::new(-sin, cos, 0.0));
                let (s, c) = half.sin_cos();
                let up = frame.vector(Vec3::new(cos * s, sin * s, c));
                let way = along_x * x + along_y * y;
                // Unrolled, the tip is the middle of a sector and the seat lies on its first line
                let (first, second) = (along + way.dot(up), way.dot(around));
                let far = first.hypot(second);
                if first <= 0.0 && second.abs() <= BESIDE || far <= BESIDE {
                    return Err(Error::refused("something laid around a cone reaches over its tip"));
                }
                let (sin, cos) = (angle + second.atan2(first) / s).sin_cos();
                let foot = Vec3::new(far * s * cos, far * s * sin, apex + far * c);
                let normal = Vec3::new(c * cos, c * sin, -s) * self.side;
                Ok((frame.point(foot), frame.vector(normal)))
            }
            Way::Free { at, x: turn_x, y: turn_y, steps } => {
                let key = [x, y].map(f64::to_bits);
                if let Some(found) = self.known.borrow().get(&key) {
                    return Ok(*found);
                }
                let start = [at[0], at[1], turn_x[0] * x + turn_y[0] * y, turn_x[1] * x + turn_y[1] * y];
                let end = self.straightest(start, *steps)?;
                let (point, normal) = self.on(end[0], end[1])?;
                let normal = normal.ok_or_else(|| Error::refused("something laid on a face reaches over a tip"))?;
                let mut known = self.known.borrow_mut();
                if known.len() >= REMEMBERED {
                    known.clear();
                }
                known.insert(key, (point, normal * self.side));
                Ok((point, normal * self.side))
            }
        }
    }

    fn on(&self, u: f64, v: f64) -> Result<(Vec3, Option<Vec3>)> {
        let [u, v] = self.back([u, v])?;
        Ok(self.surface.point_and_normal(u, v))
    }

    /// The same parameters inside the domain of the surface.
    fn back(&self, at: [f64; 2]) -> Result<[f64; 2]> {
        let Some(ranges) = &self.ranges else { return Ok(at) };
        let mut result = at;
        for (t, Range { knots, closed, .. }) in result.iter_mut().zip(ranges) {
            let (first, last) = (knots[0], knots[knots.len() - 1]);
            if *closed {
                *t = first + (*t - first).rem_euclid(last - first);
            } else if !(*t >= first && *t <= last) {
                return Err(Error::refused("something laid on a face reaches beyond the end of its surface"));
            }
        }
        Ok(result)
    }

    /// Follows the straightest line that begins with these u, v and changes of both for the time 1, by the method of Runge
    /// and Kutta. On it the change of direction has no part along the surface.
    ///
    /// That method needs smooth ground, and a spline surface bends differently on both sides of a knot. So a step that
    /// crosses one ends there, and the next begins on the other side.
    fn straightest(&self, start: [f64; 4], steps: usize) -> Result<[f64; 4]> {
        let step = 1.0 / steps as f64;
        let mut s = start;
        let Some(ranges) = &self.ranges else {
            for _ in 0..steps {
                s = self.ahead(s, step, None)?;
            }
            return Ok(s);
        };
        [s[0], s[1]] = self.back([s[0], s[1]])?;
        let mut fields = [Field::at(&ranges[0], s[0]), Field::at(&ranges[1], s[1])];
        let mut crossed = 0;
        for _ in 0..steps {
            let mut left = step;
            while left > 0.0 {
                let there = self.ahead(s, left, Some(&fields))?;
                let mut first: Option<(f64, [f64; 4], usize)> = None;
                for way in (0..2).filter(|way| fields[*way].beyond(there[*way]) > fields[*way].over) {
                    let found = self.crossing(s, (left, there), &fields, way)?;
                    if first.is_none_or(|(time, ..)| found.0 < time) {
                        first = Some((found.0, found.1, way));
                    }
                }
                let Some((time, there, way)) = first else {
                    s = there;
                    break;
                };
                crossed += 1;
                if crossed > CROSSED {
                    return Err(Error::limit(
                        "a surface of so many pieces that straightest lines cannot be followed on it",
                    ));
                }
                s = there;
                s[way] = fields[way]
                    .next(s[way])
                    .ok_or_else(|| Error::refused("something laid on a face reaches beyond the end of its surface"))?;
                left -= time;
            }
        }
        Ok(s)
    }

    /// When and where a line that begins at `s` leaves its field in one direction. `end` is a later time, at which it has
    /// left. Newton's method finds it in three or four steps, because the speed of the line is known everywhere; where it
    /// leads out of the known times, the rule of false position with halved ends takes over.
    fn crossing(
        &self,
        s: [f64; 4],
        end: (f64, [f64; 4]),
        fields: &[Field<'_>; 2],
        way: usize,
    ) -> Result<(f64, [f64; 4])> {
        let field = &fields[way];
        // A line that begins on a knot counts as inside: whether it leaves there or at the other end is to be found
        let mut inside = (0.0, field.beyond(s[way]).min(-field.over));
        let mut outside = (end.0, field.beyond(end.1[way]));
        let mut last = end;
        let mut time = (inside.0 * outside.1 - outside.0 * inside.1) / (outside.1 - inside.1);
        for _ in 0..HALVINGS {
            last = (time, self.ahead(s, time, Some(fields))?);
            let off = field.beyond(last.1[way]);
            if off.abs() <= field.edge || outside.0 - inside.0 <= f64::EPSILON * end.0 {
                break;
            }
            if off > 0.0 {
                (outside, inside.1) = ((time, off), 0.5 * inside.1);
            } else {
                (inside, outside.1) = ((time, off), 0.5 * outside.1);
            }
            let newton = time - off / field.leaving(last.1[way], last.1[way + 2]);
            time = if newton > inside.0 && newton < outside.0 {
                newton
            } else {
                (inside.0 * outside.1 - outside.0 * inside.1) / (outside.1 - inside.1)
            };
        }
        Ok(last)
    }

    /// One step of that method.
    fn ahead(&self, s: [f64; 4], step: f64, fields: Option<&[Field<'_>; 2]>) -> Result<[f64; 4]> {
        let slope = |s: [f64; 4]| -> Result<[f64; 4]> {
            let at = fields.map_or([s[0], s[1]], |[u, v]| [u.within(s[0]), v.within(s[1])]);
            let d = self.surface.derivatives(at[0], at[1]);
            let bend = d.uu * (s[2] * s[2]) + d.uv * (2.0 * s[2] * s[3]) + d.vv * (s[3] * s[3]);
            let (e, f, g) = (d.u.dot(d.u), d.u.dot(d.v), d.v.dot(d.v));
            let (a, b) = (bend.dot(d.u), bend.dot(d.v));
            let square = e * g - f * f;
            let change = [s[2], s[3], (b * f - a * g) / square, (a * f - b * e) / square];
            if change.iter().all(|c| c.is_finite()) {
                Ok(change)
            } else {
                Err(Error::refused("something laid on a face reaches over a tip"))
            }
        };
        let from = |by: [f64; 4], time: f64| {
            let mut next = s;
            next.iter_mut().zip(by).for_each(|(t, change)| *t += change * time);
            next
        };
        let a = slope(s)?;
        let b = slope(from(a, 0.5 * step))?;
        let c = slope(from(b, 0.5 * step))?;
        let d = slope(from(c, step))?;
        let mut mean = [0.0; 4];
        for i in 0..4 {
            mean[i] = (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]) / 6.0;
        }
        Ok(from(mean, step))
    }
}

/// One direction of a spline surface.
struct Range {
    /// Every knot of the domain once.
    knots: Vec<f64>,
    closed: bool,
    /// Places nearer to each other than this are one.
    edge: f64,
    /// A line this far beyond a knot has crossed it.
    over: f64,
}

impl Range {
    fn new(knots: &[f64], (first, last): (f64, f64), closed: bool) -> Range {
        let edge = EDGE * (last - first);
        let mut own = vec![first];
        for knot in knots.iter().filter(|knot| **knot < last - 4.0 * edge) {
            if *knot > own[own.len() - 1] + 4.0 * edge {
                own.push(*knot);
            }
        }
        own.push(last);
        Range { knots: own, closed, edge, over: OVER * (last - first) }
    }
}

/// The part between two knots of one direction, in which a line is.
struct Field<'a> {
    range: &'a Range,
    number: usize,
    /// So near to its ends the field is not left, and the surface is looked at no nearer to them.
    edge: f64,
    /// See `Range`.
    over: f64,
}

impl Field<'_> {
    fn at(range: &Range, t: f64) -> Field<'_> {
        let inner = &range.knots[1..range.knots.len() - 1];
        Field { range, number: inner.iter().filter(|knot| **knot <= t).count(), edge: range.edge, over: range.over }
    }

    fn ends(&self) -> (f64, f64) {
        (self.range.knots[self.number], self.range.knots[self.number + 1])
    }

    /// The same place, or the last one that belongs to the field.
    fn within(&self, t: f64) -> f64 {
        let (low, high) = self.ends();
        t.clamp(low + self.edge, high - self.edge)
    }

    /// How far a place lies beyond the field; 0 or less inside.
    fn beyond(&self, t: f64) -> f64 {
        let (low, high) = self.ends();
        (low - t).max(t - high)
    }

    /// How fast a line that is at `t` and changes with this speed goes out over the end nearer to it.
    fn leaving(&self, t: f64, speed: f64) -> f64 {
        let (low, high) = self.ends();
        if t - high > low - t { speed } else { -speed }
    }

    /// Goes over to the field beside this one, over the end that is nearer to a place, and gives the place where a line
    /// comes into it. `None` at the end of a surface that does not go around.
    fn next(&mut self, from: f64) -> Option<f64> {
        // The direction of the line does not tell: along a knot it is 0 but for its last digits
        let (low, high) = self.ends();
        let up = high - from < from - low;
        let last = self.range.knots.len() - 2;
        self.number = match (up, self.number) {
            (true, n) if n < last => n + 1,
            (true, _) if self.range.closed => 0,
            (false, n) if n > 0 => n - 1,
            (false, _) if self.range.closed => last,
            _ => return None,
        };
        let (low, high) = self.ends();
        Some(if up { low } else { high })
    }
}

/// The surface with some more of it beyond each border where it can go on.
fn longer(spline: &SplineSurface) -> SplineSurface {
    let more = |(from, to): (f64, f64)| (from - LONGER * (to - from), to + LONGER * (to - from));
    let (u, v) = (spline.domain_u(), spline.domain_v());
    let one = spline.longer(more(u), v).unwrap_or_else(|_| spline.clone());
    one.longer(one.domain_u(), more(v)).unwrap_or(one)
}

impl Rule for Laid {
    fn point(&self, p: Vec3) -> Result<Vec3> {
        let (foot, out) = self.foot(p.x, p.y)?;
        Ok(foot + out * p.z)
    }

    fn growth(&self, p: Vec3) -> Result<f64> {
        // Differences over a short way are enough to see a fold
        let step = 1e-4 * (1.0 + p.x.hypot(p.y));
        let across = |way: Vec3| -> Result<Vec3> {
            Ok((self.point(p + way * step)? - self.point(p - way * step)?) / (2.0 * step))
        };
        Ok(across(Vec3::X)?.cross(across(Vec3::Y)?).dot(self.foot(p.x, p.y)?.1))
    }

    fn curve(&self, edge: &Segment) -> Option<Segment> {
        let Curve::Line { .. } = edge.curve else { return None };
        let (a, b) = (edge.start_point(), edge.end_point());
        if (a.x - b.x).hypot(a.y - b.y) > 1e-9 {
            return None;
        }
        let (from, to) = (self.point(a).ok()?, self.point(b).ok()?);
        let direction = (to - from).unit()?;
        Some(Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() })
    }

    /// A level plane becomes the surface at its height beside the face, of the same kind.
    fn surface(&self, patch: &Patch, _corners: &[Vec3]) -> Result<Option<(Surface, bool)>> {
        let Surface::Plane { frame } = patch.surface() else { return Ok(None) };
        if frame.z.cross(Vec3::Z).length() > SAME_WAY || matches!(self.surface, Surface::Spline(_)) {
            return Ok(None);
        }
        let beside = patches::offset(&self.surface, frame.origin.z * self.side, 1e-6)?.surface;
        Ok(Some((beside, frame.z.z * self.side < 0.0)))
    }
}

/// A flat thing laid around a face of a body: a new body beside it, which is neither joined to it nor cut from it.
///
/// `flat` lies on the plane z = 0, z shows away from it. The origin of that plane comes to `seat.point`, x along
/// `seat.direction` and y to the left of it, seen from outside. A point (x, y, z) comes to the place that is reached from the
/// seat along the straightest line of the face, in the direction (x, y) and as far as (x, y) lies from the origin, and z
/// millimetres out of it. A cylinder and a cone are only unrolled by that, so on them no length along the face changes.
///
/// On a flat face `flat` is only moved. Level planes keep their kind: they become cylinders, cones, balls and rings beside
/// the face. Other faces and all edges are exact where they are simple, otherwise splines at most `within` millimetres (from
/// 1e-7 to 0.01) beside the exact shape. The face may end below `flat`; its surface goes on.
///
/// Refused: something that reaches over the tip of a cone, beyond the end of a free surface, once around so that it meets
/// itself, or down to where the face bends most sharply and the rays out of it cross.
pub fn wrap(shapes: &mut Shapes, flat: &Body, onto: &Body, face: u32, seat: &Seat, within: f64) -> Result<Deformed> {
    known(shapes, Some(flat), None)?;
    known(shapes, Some(onto), None)?;
    let parts = topology(shapes, onto)?;
    let there =
        parts.faces.get(face as usize).ok_or_else(|| Error::refused("the body has no face with this number"))?;
    let surface = shapes.surfaces.get(there.surface as usize);
    let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?.clone();
    let laid = laid(&surface, there.reversed, flat, seat, within)?;
    wrapped(shapes, flat, &laid, within)
}

/// The rule that lays a flat body onto a surface.
pub(super) fn laid(surface: &Surface, reversed: bool, flat: &Body, seat: &Seat, within: f64) -> Result<Laid> {
    let reach = flat.mesh.points.iter().map(|p| p.x.hypot(p.y)).fold(0.0, f64::max);
    Laid::new(surface, reversed, seat, reach, within)
}

pub(super) fn wrapped(shapes: &mut Shapes, flat: &Body, laid: &Laid, within: f64) -> Result<Deformed> {
    if flat.mesh.triangles.is_empty() {
        return Err(Error::refused("there is nothing to lay onto the face"));
    }
    let Frame { x, y, z, origin } = laid.seat;
    let result = match &laid.way {
        Way::Flat => return Ok(Deformed { body: moved(shapes, flat, &Matrix { x, y, z, origin })?, gap: 0.0 }),
        Way::Around { axis, radius } => {
            let placed = moved(shapes, flat, &Matrix { x, y, z, origin })?;
            // Around the axis: z of the rule runs along the wall across the axis, and x to the axis
            let inwards = -z * laid.side;
            let across = Frame { origin, x: inwards, y: *axis, z: inwards.cross(*axis) };
            let half = PI * radius;
            if flat.mesh.points.iter().any(|p| (x * p.x + y * p.y).dot(across.z).abs() > half + BESIDE) {
                return Err(Error::refused("something longer than once around a cylinder would overlap itself"));
            }
            deformed(shapes, &placed, &Course::rolled(across, *radius), within)?
        }
        _ => deformed(shapes, flat, laid, within)?,
    };
    super::apart(shapes, &result.body, &format!("laying it around the face from {}", place(origin)))?;
    Ok(result)
}
