// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Areas turned until they meet something.
//!
//! The outline first turns almost all the way round. What it meets cuts this body, and the piece that hangs on the
//! outline is the result, when it is complete: it holds the whole outline, it does not hold the far end, and it ends
//! wherever the outline enters what it meets.

use super::profile::{Profile, area, profile};
use super::thin::{joined, walls};
use crate::checks::{finite, missing};
use crate::outline::SAME;
use crate::primitive::{End, cone, sphere, torus};
use crate::turned::{half, turned};
use crate::{Axis, Revolve, revolve, revolve_thin};
use body::{Body, Mesh, Shapes, Topology, cut, intersect, join, measure, pieces, split};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Fault, Result, Vec3};
use sketch::Border;
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

/// The gap, in radians, that stays open behind the outline when it looks for its end.
const GAP: f64 = 1e-3;
/// Angles closer together than this are one, in radians.
const ANGLE: f64 = 1e-9;
/// How far the body reaches beyond both limits before they cut it, in radians.
const MORE: f64 = 1e-2;
/// How much of an end may get lost to rounding, as a part of its area.
const LOST: f64 = 1e-6;
/// How far a face may look back against the turn before that counts, as a sine.
const BACK: f64 = 1e-2;

/// Where a turn ends.
#[derive(Clone, Copy, Debug)]
pub enum TurnUntil<'a> {
    /// At an angle in radians from the plane of the outlines, right-handed around the axis.
    Angle(f64),
    /// At the half plane from the axis through a point.
    Point(Vec3),
    /// At the endless x-y plane of a frame.
    Plane(&'a Frame),
    /// At a face of a body that uses the same table of surfaces. It goes on in its own shape on all sides, and the
    /// first place that the outline reaches counts. A cone ends at its tip. A spline surface cannot go on: it has to be
    /// wide enough.
    Face {
        /// The body that the face belongs to.
        body: &'a Body,
        /// The faces of this body.
        topology: &'a Topology,
        /// The number of the face there.
        face: u32,
    },
    /// At the skin of a body, whichever of its faces comes first. The result fits this body triangle by triangle.
    Body(&'a Body),
}

/// Outlines turned around an axis in their plane, from one limit to another.
#[derive(Clone, Copy, Debug)]
pub struct RevolveTo<'a> {
    /// As in `Revolve`.
    pub place: Frame,
    /// As in `Revolve`.
    pub borders: &'a [Border],
    /// As in `Revolve`.
    pub axis: Axis,
    /// Where it begins: the first place that the outline reaches when it turns backwards.
    pub start: TurnUntil<'a>,
    /// Where it ends: the first place that the outline reaches when it turns forwards, right-handed around the axis.
    pub end: TurnUntil<'a>,
    /// Looks forwards for the start too: the body lies between two limits, and the outline itself outside of it.
    pub ahead: bool,
    /// False gives a surface body without ends. The ends of an open outline have to be joinable by a line, or by a way
    /// around it.
    pub solid: bool,
}

/// The body between the two limits. Refused when a part of the outline never reaches a limit, when the outline already
/// crosses it, and when a part of the outline passes by a limit that another part meets.
///
/// Points, angles and planes through the axis give the same body as `revolve` by that angle. Of anything else the
/// surface is the end of the body. It is found up to 0.001 radians before a full turn.
pub fn revolve_to(shapes: &mut Shapes, step: &RevolveTo) -> Result<Body> {
    let Profile { around, borders, own } = profile(&step.place, step.borders, &step.axis, step.solid)?;
    let turn = Turn { around, own, ahead: step.ahead };
    let (start, end) = turn.stops(shapes, step)?;
    if let Some([start, end]) = turn.angles(&start, &end)? {
        let RevolveTo { place, borders, axis, solid, .. } = *step;
        return revolve(shapes, &Revolve { place, borders, axis, start, end, solid });
    }
    if step.solid {
        return Ok(turn.between(shapes, &borders, &start, &end)?.0);
    }
    let mut all = Body { mesh: Mesh::default(), solid: false };
    for border in &borders {
        let mesh = turn.skin(shapes, border, &start, &end)?;
        let points = all.mesh.points.len() as u32;
        all.mesh.triangles.extend(mesh.triangles.iter().map(|t| t.map(|i| i + points)));
        all.mesh.points.extend(mesh.points);
        all.mesh.surfaces.extend(mesh.surfaces);
    }
    Ok(all)
}

/// A thin wall between two limits: the walls of `revolve_thin`, turned as far as `revolve_to` does it. Every part of the
/// wall has to reach the limit, not only the outline. `step.solid` has no meaning here.
pub fn revolve_thin_to(shapes: &mut Shapes, step: &RevolveTo, sides: [f64; 2]) -> Result<Body> {
    let Profile { around, borders, own } = profile(&step.place, step.borders, &step.axis, false)?;
    let turn = Turn { around, own, ahead: step.ahead };
    let (start, end) = turn.stops(shapes, step)?;
    if let Some([start, end]) = turn.angles(&start, &end)? {
        let RevolveTo { place, borders, axis, .. } = *step;
        return revolve_thin(shapes, &Revolve { place, borders, axis, start, end, solid: true }, sides);
    }
    let mut bodies = Vec::new();
    for area in walls(&borders, sides)? {
        bodies.push(turn.between(shapes, &area, &start, &end)?.0);
    }
    joined(shapes, bodies)
}

/// What stops the turn.
enum Stop {
    /// Counted from the x axis of `around`.
    Angle(f64),
    /// A body, or the triangles of a face.
    Body(Body),
    /// The endless surface of a face or a plane, and a point on the side of it that counts.
    Endless(Surface, Vec3),
    /// An endless plane.
    Plane(Frame),
}

/// The angles from which on and up to which an outline was turned.
type Spans = Vec<(f64, f64)>;

/// What all outlines of a step have in common.
struct Turn {
    around: Frame,
    /// The angle of the outline itself.
    own: f64,
    ahead: bool,
}

impl Turn {
    /// Where the turn of a step begins and ends.
    fn stops(&self, shapes: &mut Shapes, step: &RevolveTo) -> Result<(Stop, Stop)> {
        // From an angle at one end the other end is looked for.
        let from = |other: &TurnUntil| self.own + if let TurnUntil::Angle(angle) = other { *angle } else { 0.0 };
        let end = self.stop(shapes, if step.ahead { self.own } else { from(&step.start) }, 1.0, &step.end)?;
        let start = match step.ahead {
            true => self.stop(shapes, self.own, 1.0, &step.start)?,
            false => self.stop(shapes, from(&step.end), -1.0, &step.start)?,
        };
        Ok((start, end))
    }

    /// Both ends as angles from the outline, if they are angles.
    fn angles(&self, start: &Stop, end: &Stop) -> Result<Option<[f64; 2]>> {
        let (Stop::Angle(low), Stop::Angle(high)) = (start, end) else { return Ok(None) };
        if low >= high {
            return Err(Error::refused("the turn ends before it begins"));
        }
        Ok(Some([low - self.own, high - self.own]))
    }

    /// The angle of a point around the axis.
    fn angle(&self, p: Vec3) -> Option<f64> {
        let p = self.around.local(p);
        (finite(p) && p.x.hypot(p.y) > SAME).then(|| p.y.atan2(p.x))
    }

    /// One of the two angles of a plane that holds the axis.
    fn through(&self, plane: &Frame) -> Option<f64> {
        let holds = plane.z.dot(self.around.z).abs() < ANGLE && plane.local(self.around.origin).z.abs() < SAME;
        self.around.z.cross(plane.z).unit().filter(|_| holds).and_then(|out| self.angle(self.around.origin + out))
    }

    /// The limit as it is seen from an angle on. `way` is 1 for a turn forwards and -1 for one backwards.
    fn stop(&self, shapes: &Shapes, from: f64, way: f64, until: &TurnUntil) -> Result<Stop> {
        let first = |angles: &[f64]| {
            let far = angles.iter().map(|a| ((a - from) * way).rem_euclid(TAU));
            let far = far.filter(|a| (ANGLE..TAU - ANGLE).contains(a)).min_by(f64::total_cmp);
            let far = far.ok_or_else(|| Error::refused("the outline already lies where it should end"))?;
            Ok(Stop::Angle(from + way * far))
        };
        match *until {
            TurnUntil::Angle(angle) if angle.is_finite() => Ok(Stop::Angle(self.own + angle)),
            TurnUntil::Angle(angle) => Err(Error::refused(format!("nothing can be revolved by {angle} radians"))),
            TurnUntil::Point(p) => {
                let angle = self.angle(p);
                first(&[angle.ok_or_else(|| Error::refused("the point to reach lies on the axis"))?])
            }
            TurnUntil::Plane(plane) => match self.through(plane) {
                Some(angle) => first(&[angle, angle + PI]),
                None => Ok(Stop::Plane(*plane)),
            },
            TurnUntil::Body(body) if body.mesh.triangles.is_empty() => {
                Err(Error::refused("the body to reach is empty"))
            }
            TurnUntil::Body(body) => Ok(Stop::Body(body.clone())),
            TurnUntil::Face { body, topology, face } => {
                let own = topology.faces.get(face as usize);
                let own = own.ok_or_else(|| Error::argument(format!("the body has no face {face}")))?;
                let surface = shapes.surfaces.get(own.surface as usize);
                match surface.ok_or_else(|| Error::broken("the face has no surface"))? {
                    Surface::Plane { frame } => match self.through(frame) {
                        Some(angle) => first(&self.sides(frame, angle, &body.mesh, &own.triangles)),
                        None => Ok(Stop::Plane(*frame)),
                    },
                    Surface::Spline(_) => Ok(Stop::Body(patch(&body.mesh, &own.triangles))),
                    round => Ok(Stop::Endless(round.clone(), own.centre)),
                }
            }
        }
    }

    /// On which sides of the axis a face in a plane through it lies: the half plane at `angle`, the other one, or both.
    fn sides(&self, plane: &Frame, angle: f64, mesh: &Mesh, triangles: &[u32]) -> Vec<f64> {
        let out = self.around.z.cross(plane.z);
        let corners = triangles.iter().flat_map(|&t| mesh.triangles[t as usize]);
        let (mut low, mut high) = (0f64, 0f64);
        for corner in corners {
            let beside = (mesh.points[corner as usize] - self.around.origin).dot(out);
            (low, high) = (low.min(beside), high.max(beside));
        }
        let mut angles = Vec::new();
        if high > SAME {
            angles.push(angle);
        }
        if low < -SAME {
            angles.push(angle + PI);
        }
        angles
    }

    /// The solid between two limits, at least one of which is no angle.
    fn between(&self, shapes: &mut Shapes, borders: &[Border], start: &Stop, end: &Stop) -> Result<(Body, Spans)> {
        match (start, end) {
            (Stop::Angle(low), _) => {
                let (body, span) = self.reach(shapes, borders, *low, 1.0, end)?;
                Ok((body, vec![span]))
            }
            (_, Stop::Angle(high)) if !self.ahead => {
                let (body, span) = self.reach(shapes, borders, *high, -1.0, start)?;
                Ok((body, vec![span]))
            }
            _ if self.ahead => {
                let (before, first) = self.reach(shapes, borders, self.own, 1.0, start)?;
                let (whole, second) = match end {
                    Stop::Angle(high) if *high <= self.own => {
                        return Err(Error::refused("the turn ends before it begins"));
                    }
                    Stop::Angle(high) => {
                        let span = (self.own, *high);
                        (turned(shapes, &self.around, borders, Some(span), true)?, span)
                    }
                    _ => self.reach(shapes, borders, self.own, 1.0, end)?,
                };
                let body = cut(shapes, &whole, &[&before])?;
                if body.mesh.triangles.is_empty() {
                    return Err(Error::refused("the turn ends before it begins"));
                }
                let volume = |body: &Body| measure(shapes, body).map(|size| size.volume);
                let all = volume(&whole)?;
                if (all - volume(&before)? - volume(&body)?).abs() > LOST * all {
                    return Err(Error::refused("a part of the outline reaches the end before the start"));
                }
                Ok((body, vec![first, second]))
            }
            _ => self.both(shapes, borders, start, end),
        }
    }

    /// Backwards to one limit and forwards to the other one, as one body.
    fn both(&self, shapes: &mut Shapes, borders: &[Border], start: &Stop, end: &Stop) -> Result<(Body, Spans)> {
        let (back, back_span) = self.reach(shapes, borders, self.own, -1.0, start)?;
        let (front, front_span) = self.reach(shapes, borders, self.own, 1.0, end)?;
        let far = |body: &Body, way: f64| {
            let angles = body.mesh.points.iter().filter_map(|p| self.angle(*p));
            let angles = angles.map(|a| ((a - self.own) * way).rem_euclid(TAU));
            angles.filter(|a| *a < TAU - GAP / 2.0).fold(0.0, f64::max)
        };
        let (low, high) = (far(&back, -1.0), far(&front, 1.0));
        let more = ((TAU - GAP - low - high) / 2.0).min(MORE);
        if more < GAP {
            return Err(Error::refused("the two ends of the turn meet"));
        }
        let span = (self.own - low - more, self.own + high + more);
        let whole = turned(shapes, &self.around, borders, Some(span), true)?;
        let mut parts = Vec::new();
        for part in self.divided(shapes, &whole, start)? {
            parts.extend(self.divided(shapes, &part, end)?);
        }
        let volume = measure(shapes, &back)?.volume + measure(shapes, &front)?.volume;
        for part in parts {
            if (measure(shapes, &part)?.volume - volume).abs() < LOST * volume {
                return Ok((part, vec![span]));
            }
        }
        // One limit also stands in the way to the other one. The two halves are right; only of a spline surface, which
        // begins elsewhere in each of them, two faces are left where they meet.
        let spans = vec![back_span, front_span];
        Ok((join(shapes, &[&back, &front])?, spans))
    }

    /// The outline turned from an angle on until it meets the limit.
    fn reach(
        &self,
        shapes: &mut Shapes,
        borders: &[Border],
        from: f64,
        way: f64,
        stop: &Stop,
    ) -> Result<(Body, (f64, f64))> {
        let to = from + way * (TAU - GAP);
        let span = (from.min(to), from.max(to));
        let whole = turned(shapes, &self.around, borders, Some(span), true)?;
        let known: BTreeSet<u32> = whole.mesh.surfaces.iter().copied().collect();
        let end = self.end(&whole.mesh, from);
        let mut parts = self.divided(shapes, &whole, stop)?;
        parts.retain(|part| (self.end(&part.mesh, from) - end).abs() < LOST * end);
        let Some(part) = parts.pop() else {
            return Err(Error::refused("the outline crosses the limit before it turns"));
        };
        if self.end(&part.mesh, to) > LOST * end {
            return Err(Error::refused("a part of the outline does not reach the limit"));
        }
        // Where the outline comes out of the limit, a part of it has passed by.
        let mut back = 0.0;
        for (t, surface) in part.mesh.triangles.iter().zip(&part.mesh.surfaces) {
            let [a, b, c] = t.map(|i| part.mesh.points[i as usize]);
            let (normal, middle) = ((b - a).cross(c - a), (a + b + c) / 3.0);
            let along = self.around.z.cross(middle - self.around.origin);
            if !known.contains(surface) && normal.dot(along) * way < -BACK * normal.length() * along.length() {
                back += normal.length() / 2.0;
            }
        }
        if back > LOST * end {
            return Err(Error::refused("a part of the outline passes by the limit, which another part meets"));
        }
        Ok((part, span))
    }

    /// How much of a body's skin lies in the half plane at an angle, in mm².
    fn end(&self, mesh: &Mesh, angle: f64) -> f64 {
        let half = half(&self.around, angle);
        let inside: Vec<bool> =
            mesh.points.iter().map(|p| half.local(*p)).map(|p| p.x > -SAME && p.z.abs() < SAME).collect();
        let flat = mesh.triangles.iter().filter(|t| t.iter().all(|&i| inside[i as usize]));
        flat.map(|t| {
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum()
    }

    /// The pieces into which a limit divides a body.
    fn divided(&self, shapes: &mut Shapes, body: &Body, stop: &Stop) -> Result<Vec<Body>> {
        let (mut low, mut high) = (body.mesh.points[0], body.mesh.points[0]);
        for p in &body.mesh.points {
            low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
            high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
        }
        // Everything lies in this ball.
        let (middle, wide) = ((low + high) / 2.0, (high - low).length() / 2.0 + 1.0);
        let knife = match stop {
            Stop::Angle(_) => return Err(Error::broken("revolve: an angle is no knife")),
            Stop::Body(knife) => knife.clone(),
            Stop::Plane(frame) => sheet(shapes, frame, middle, wide),
            Stop::Endless(surface, side) => match endless(shapes, surface, *side, middle, wide)? {
                Some(knife) => knife,
                None => return Ok(vec![body.clone()]),
            },
        };
        let halves = if knife.solid {
            [cut(shapes, body, &[&knife])?, intersect(shapes, body, &knife)?]
        } else {
            split(shapes, body, &knife).map_err(|why| match why.fault {
                Fault::Refused => missing("going on with a surface that ends inside the turned body"),
                _ => why,
            })?
        };
        let mut parts = Vec::new();
        for half in halves.iter().filter(|half| !half.mesh.triangles.is_empty()) {
            parts.extend(pieces(half)?);
        }
        Ok(parts)
    }

    /// The faces that one outline of a surface body leaves behind: those of the solid that lines between its two ends
    /// close, without its ends and without what these lines leave.
    fn skin(&self, shapes: &mut Shapes, border: &Border, start: &Stop, end: &Stop) -> Result<Mesh> {
        let mut answer = Err(missing("a surface body up to a limit, from an outline whose ends no line can join"));
        for (i, closing) in closings(border).into_iter().enumerate() {
            let whole = [&border[..], &closing].concat();
            if area2d::check_area(std::slice::from_ref(&whole)).is_err() {
                continue;
            }
            match self.closed(shapes, border, &closing, whole, start, end) {
                // On a detour it can be the lines that miss the limit, and not the outline.
                Err(error) if i > 0 || error.fault == Fault::Missing => {
                    if error.fault != Fault::Refused {
                        answer = Err(error);
                    }
                }
                found => return found,
            }
        }
        answer
    }

    fn closed(
        &self,
        shapes: &mut Shapes,
        border: &Border,
        closing: &Border,
        mut whole: Border,
        start: &Stop,
        end: &Stop,
    ) -> Result<Mesh> {
        let clockwise = area(&whole) < 0.0;
        if clockwise {
            whole = whole.iter().rev().map(|(number, piece)| (*number, piece.reversed())).collect();
        }
        let (body, spans) = self.between(shapes, &[whole], start, end)?;
        let mut leaves = |border: &Border| -> Result<BTreeSet<u32>> {
            let mut all = BTreeSet::new();
            for span in &spans {
                let mesh = turned(shapes, &self.around, std::slice::from_ref(border), Some(*span), false)?.mesh;
                all.extend(mesh.surfaces);
            }
            Ok(all)
        };
        let own = leaves(border)?;
        // On the axis a line leaves nothing.
        let on_axis = |line: &Segment| line.start_point().x < SAME && line.end_point().x < SAME;
        for line in closing.iter().filter(|(_, line)| !on_axis(line)) {
            if !own.is_disjoint(&leaves(&vec![line.clone()])?) {
                return Err(missing(
                    "a surface body up to a limit, from an outline whose ends lie in line with a piece",
                ));
            }
        }
        let mut mesh = body.mesh;
        settle(shapes, &mut mesh, &own);
        let faces = mesh.surfaces.iter().enumerate().filter(|(_, surface)| own.contains(surface));
        let kept: Vec<u32> = faces.map(|(i, _)| i as u32).collect();
        let mut mesh = patch(&mesh, &kept).mesh;
        if clockwise {
            mesh.triangles.iter_mut().for_each(|t| t.swap(1, 2));
        }
        Ok(mesh)
    }
}

/// The ways to close an outline: none, a line, and detours around it on each side.
fn closings(border: &Border) -> Vec<Border> {
    let (Some((_, first)), Some((_, last))) = (border.first(), border.last()) else {
        return Vec::new();
    };
    let (from, to) = (last.end_point(), first.start_point());
    if (to - from).length() <= area2d::OPEN {
        return vec![Border::new()];
    }
    let (mut low, mut high) = (from, from);
    for (_, piece) in border {
        let (least, most) = piece.bounds();
        low = Vec3::new(low.x.min(least.x), low.y.min(least.y), 0.0);
        high = Vec3::new(high.x.max(most.x), high.y.max(most.y), 0.0);
    }
    let more = (high - low).length() / 8.0;
    let beside = |x: f64| vec![from, Vec3::new(x, from.y, 0.0), Vec3::new(x, to.y, 0.0), to];
    let above = |y: f64| vec![from, Vec3::new(from.x, y, 0.0), Vec3::new(to.x, y, 0.0), to];
    let left = low.x - more.min(low.x / 2.0);
    let ways = [vec![from, to], beside(high.x + more), beside(left), above(high.y + more), above(low.y - more)];
    let line = |ends: &[Vec3]| {
        let way = ends[1] - ends[0];
        let curve = Curve::Line { origin: ends[0], direction: way.unit()? };
        Some((0, Segment { curve, start: 0.0, end: way.length() }))
    };
    ways.iter().map(|way| way.windows(2).filter_map(line).collect()).collect()
}

/// Moves the points at which faces on the surfaces `own` meet others onto all their surfaces. In a solid the two
/// surfaces say where an edge runs; at the free border of a surface body only the points do.
fn settle(shapes: &Shapes, mesh: &mut Mesh, own: &BTreeSet<u32>) {
    let mut around: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); mesh.points.len()];
    for (t, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        for &corner in t {
            around[corner as usize].insert(*surface);
        }
    }
    for (point, surfaces) in mesh.points.iter_mut().zip(&around) {
        if surfaces.is_disjoint(own) || surfaces.is_subset(own) {
            continue;
        }
        let mut p = *point;
        for _ in 0..200 {
            let mut farthest = 0f64;
            for &surface in surfaces {
                let surface = &shapes.surfaces[surface as usize];
                let foot = surface.nearest(p);
                if let Some(normal) = surface.normal(foot.u, foot.v) {
                    p = p - normal * foot.distance;
                    farthest = farthest.max(foot.distance.abs());
                }
            }
            if farthest < 1e-11 {
                break;
            }
        }
        // Where surfaces only touch, a point could run away along them.
        if (p - *point).length() < 10.0 * geom::DISTANCE {
            *point = p;
        }
    }
}

/// Some triangles of a mesh as a surface body.
fn patch(mesh: &Mesh, triangles: &[u32]) -> Body {
    let mut found = Mesh::default();
    let mut numbers = BTreeMap::new();
    for &t in triangles {
        found.triangles.push(mesh.triangles[t as usize].map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                found.points.push(mesh.points[corner as usize]);
                found.points.len() as u32 - 1
            })
        }));
        found.surfaces.push(mesh.surfaces[t as usize]);
    }
    Body { mesh: found, solid: false }
}

/// A plane as far as a ball reaches.
fn sheet(shapes: &mut Shapes, plane: &Frame, middle: Vec3, wide: f64) -> Body {
    let Vec3 { x, y, .. } = plane.local(middle);
    let corners = [(-wide, -wide), (wide, -wide), (wide, wide), (-wide, wide)];
    let points = corners.map(|(a, b)| plane.point(Vec3::new(x + a, y + b, 0.0))).to_vec();
    let surface = shapes.number(Surface::Plane { frame: *plane });
    Body { mesh: Mesh { points, triangles: vec![[0, 1, 2], [0, 2, 3]], surfaces: vec![surface; 2] }, solid: false }
}

/// What a round surface encloses, as far as a ball reaches. Of a double cone only the half around `side`. None if this
/// half is away from the ball.
fn endless(shapes: &mut Shapes, surface: &Surface, side: Vec3, middle: Vec3, wide: f64) -> Result<Option<Body>> {
    let end = |centre: Vec3, radius: f64| End { centre, radius };
    match *surface {
        Surface::Cylinder { frame, radius } => {
            let foot = frame.origin + frame.z * (middle - frame.origin).dot(frame.z);
            cone(shapes, end(foot - frame.z * wide, radius), end(foot + frame.z * wide, radius)).map(Some)
        }
        Surface::Cone { frame, radius, half_angle } => {
            let slope = half_angle.tan();
            let tip = frame.origin - frame.z * (radius / slope);
            let along = if (side - tip).dot(frame.z) < 0.0 { -frame.z } else { frame.z };
            let far = (middle - tip).dot(along) + wide;
            if far <= SAME {
                return Ok(None);
            }
            cone(shapes, end(tip, 0.0), end(tip + along * far, far * slope.abs())).map(Some)
        }
        Surface::Sphere { frame, radius } => sphere(shapes, frame.origin, radius).map(Some),
        Surface::Torus { frame, major, minor } if major - minor > SAME => {
            torus(shapes, &Axis { origin: frame.origin, direction: frame.z }, major, minor).map(Some)
        }
        Surface::Torus { .. } => Err(missing("a turn up to a ring that crosses itself")),
        Surface::Plane { .. } | Surface::Spline(_) => Err(Error::broken("revolve: this surface encloses nothing")),
    }
}
