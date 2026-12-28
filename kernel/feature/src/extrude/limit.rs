// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Ends and beginnings at faces and bodies: a body that is long enough is cut there, and the part that hangs together
//! with its beginning is kept.

use super::extrusion::Until;
use super::settle::settle;
use super::shadow::{columns, facing};
use crate::checks::missing;
use crate::moved::{Axis, moved};
use crate::outline::SAME;
use crate::primitive::{End, cone, sphere, torus};
use crate::split::{Knife, split};
use body::{Body, Mesh, Shapes, Topology, contact, cut, intersect, join, pieces};
use geom::{Frame, Surface};
use num::{Error, Fault, Matrix, Result, Vec3};

/// What an extrusion ends at.
#[derive(Clone, Copy)]
pub(crate) enum Reach<'a> {
    Faces { body: &'a Body, topology: &'a Topology, faces: &'a [u32], beyond: f64 },
    Surface { surface: &'a Surface, beyond: f64 },
    Bodies { bodies: &'a [&'a Body], beyond: f64 },
}

const MISSES: &str = "the extrusion does not end there: what it should end at does not cover all of it";

impl<'a> Reach<'a> {
    pub fn of(end: &Until<'a>) -> Option<Reach<'a>> {
        match *end {
            Until::Faces { body, topology, faces, beyond } => Some(Reach::Faces { body, topology, faces, beyond }),
            Until::Surface { surface, beyond } => Some(Reach::Surface { surface, beyond }),
            Until::Bodies { bodies, beyond } => Some(Reach::Bodies { bodies, beyond }),
            Until::At(_) | Until::Through { .. } => None,
        }
    }

    pub fn beyond(&self) -> f64 {
        match self {
            Reach::Faces { beyond, .. } | Reach::Surface { beyond, .. } | Reach::Bodies { beyond, .. } => *beyond,
        }
    }

    pub fn moved(self, by: f64) -> Reach<'a> {
        match self {
            Reach::Faces { body, topology, faces, .. } => Reach::Faces { body, topology, faces, beyond: by },
            Reach::Surface { surface, .. } => Reach::Surface { surface, beyond: by },
            Reach::Bodies { bodies, .. } => Reach::Bodies { bodies, beyond: by },
        }
    }

    /// Points that show how far it lies away. `corners` are those of a box around the outline.
    pub fn points(&self, shapes: &Shapes, corners: &[Vec3], way: Vec3) -> Result<Vec<Vec3>> {
        if !self.beyond().is_finite() {
            return Err(Error::argument("the distance beyond an end is not a number"));
        }
        match self {
            Reach::Faces { body, topology, faces, .. } => {
                let mesh = picked(shapes, body, topology, faces)?.mesh;
                let mut points = mesh.points;
                if mesh.surfaces.iter().all(|number| *number == mesh.surfaces[0]) {
                    points.extend(above(&shapes.surfaces[mesh.surfaces[0] as usize], corners, way));
                }
                Ok(points)
            }
            Reach::Surface { surface: Surface::Spline(_), .. } => Err(endless()),
            Reach::Surface { surface, .. } => Ok([above(surface, corners, way), corners.to_vec()].concat()),
            Reach::Bodies { bodies, .. } => {
                if let Some(body) = bodies.iter().find(|body| !body.solid) {
                    let count = body.mesh.triangles.len();
                    return Err(Error::refused(format!(
                        "an extrusion ends at solids; one of the bodies is a surface body with {count} triangles"
                    )));
                }
                Ok(bodies.iter().flat_map(|body| body.mesh.points.iter().copied()).collect())
            }
        }
    }
}

fn endless() -> Error {
    Error::refused("a spline surface does not go on behind its end, and it is too small for the extrusion")
}

/// Where the ways from the corners meet a plane; for round surfaces points behind all that they can meet there.
fn above(surface: &Surface, corners: &[Vec3], way: Vec3) -> Vec<Vec3> {
    let far = |origin: Vec3, size: f64| -> Vec<Vec3> {
        corners.iter().map(|p| *p + way * (3.0 * ((*p - origin).length() + size))).collect()
    };
    match surface {
        Surface::Plane { frame } => {
            let slope = way.dot(frame.z);
            let hit = |p: &Vec3| *p + way * ((frame.origin - *p).dot(frame.z) / slope);
            if slope.abs() < 1e-6 { Vec::new() } else { corners.iter().map(hit).collect() }
        }
        Surface::Cylinder { frame, radius } | Surface::Cone { frame, radius, .. } => far(frame.origin, *radius),
        Surface::Sphere { frame, radius } => far(frame.origin, *radius),
        Surface::Torus { frame, major, minor } => far(frame.origin, major + minor),
        Surface::Spline(_) => Vec::new(),
    }
}

/// Some faces of a body as a surface body.
fn picked(shapes: &Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    let mut mesh = Mesh::default();
    let mut numbers = vec![u32::MAX; body.mesh.points.len()];
    for face in faces {
        let face = topology.faces.get(*face as usize);
        let face = face.ok_or_else(|| Error::argument("an extrusion ends at a face that the body does not have"))?;
        for t in &face.triangles {
            let corners = body.mesh.triangles.get(*t as usize);
            let corners = corners.ok_or_else(|| Error::argument("the topology belongs to another body"))?;
            mesh.triangles.push(corners.map(|i| {
                let number = &mut numbers[i as usize];
                if *number == u32::MAX {
                    mesh.points.push(body.mesh.points[i as usize]);
                    *number = mesh.points.len() as u32 - 1;
                }
                *number
            }));
            mesh.surfaces.push(face.surface);
        }
    }
    if mesh.triangles.is_empty() {
        return Err(Error::argument("an extrusion ends at faces, but none is given"));
    }
    if mesh.surfaces.iter().any(|number| *number as usize >= shapes.surfaces.len()) {
        return Err(Error::argument("the body belongs to another table of surfaces"));
    }
    Ok(Body { mesh, solid: false })
}

fn shifted(way: Vec3) -> Matrix {
    Matrix { origin: way, ..Matrix::IDENTITY }
}

/// Does a triangle of the body lie in this plane?
fn lies_in(body: &Body, plane: &Frame) -> bool {
    let flat = |t: &[u32; 3]| t.iter().all(|i| plane.local(body.mesh.points[*i as usize]).z.abs() < SAME);
    body.mesh.triangles.iter().any(flat)
}

/// The area of the triangles in this plane.
fn area_in(body: &Body, plane: &Frame) -> f64 {
    let mut sum = 0.0;
    for t in &body.mesh.triangles {
        let [a, b, c] = t.map(|i| body.mesh.points[i as usize]);
        if [a, b, c].iter().all(|p| plane.local(*p).z.abs() < SAME) {
            sum += (b - a).cross(c - a).length() / 2.0;
        }
    }
    sum
}

/// All parts of a body, cut where it meets what it should end at.
fn parts(shapes: &mut Shapes, long: &Body, reach: &Reach, way: Vec3) -> Result<Vec<Body>> {
    let by = shifted(way * reach.beyond());
    match reach {
        Reach::Faces { body, topology, faces, .. } => {
            let sheet = moved(shapes, &picked(shapes, body, topology, faces)?, &by)?;
            let first = sheet.mesh.surfaces[0];
            let is_one = sheet.mesh.surfaces.iter().all(|number| *number == first);
            let surface = shapes.surfaces[first as usize].clone();
            // A flat one needs no border at all
            if is_one && matches!(surface, Surface::Plane { .. }) {
                return with_surface(shapes, long, &surface);
            }
            let halves = body::split(shapes, long, &sheet);
            let small = halves.as_ref().is_err_and(|error| error.fault == Fault::Refused);
            if is_one && !matches!(surface, Surface::Spline(_)) && (small || misses(&halves)) {
                return with_surface(shapes, long, &surface);
            }
            // At the tip of a whole cone the cut along the face alone can fail
            if is_one && !matches!(surface, Surface::Spline(_)) && halves.is_err() {
                let parts = with_surface(shapes, long, &surface)?;
                if parts.iter().all(|part| lies_on(shapes, part, &surface, &sheet)) {
                    return Ok(parts);
                }
            }
            if small {
                return Err(Error::refused(MISSES));
            }
            let [back, front] = halves?;
            Ok([pieces(&back)?, pieces(&front)?].concat())
        }
        Reach::Surface { surface, .. } => {
            let surface = surface.moved(&by).ok_or_else(|| Error::broken("a surface does not follow its body"))?;
            with_surface(shapes, long, &surface)
        }
        Reach::Bodies { .. } => Err(Error::broken("bodies are cut elsewhere")),
    }
}

/// Do all triangles of a body on this surface lie on that part of it?
fn lies_on(shapes: &Shapes, body: &Body, surface: &Surface, sheet: &Body) -> bool {
    let middle = |body: &Body, t: usize| {
        body.mesh.triangles[t].iter().fold(Vec3::ZERO, |sum, i| sum + body.mesh.points[*i as usize] / 3.0)
    };
    let is_new = |t: &usize| {
        let own = &shapes.surfaces[body.mesh.surfaces[*t] as usize];
        std::mem::discriminant(own) == std::mem::discriminant(surface)
            && body.mesh.triangles[*t]
                .iter()
                .all(|i| surface.nearest(body.mesh.points[*i as usize]).distance.abs() < 0.01)
    };
    let is_on = |t: usize| {
        let p = middle(body, t);
        (0..sheet.mesh.triangles.len()).any(|other| {
            let [a, b, c] = sheet.mesh.triangles[other].map(|i| sheet.mesh.points[i as usize]);
            let Some(up) = (b - a).cross(c - a).unit() else { return false };
            let inside = [(a, b), (b, c), (c, a)].iter().all(|(a, b)| (*b - *a).cross(p - *a).dot(up) >= -1e-9);
            inside && (p - a).dot(up).abs() < 0.05
        })
    };
    (0..body.mesh.triangles.len()).filter(is_new).all(is_on)
}

fn misses(halves: &Result<[Body; 2]>) -> bool {
    halves.as_ref().is_ok_and(|halves| halves.iter().any(|half| half.mesh.triangles.is_empty()))
}

/// The parts of a body on both sides of a surface that goes on everywhere.
fn with_surface(shapes: &mut Shapes, long: &Body, surface: &Surface) -> Result<Vec<Body>> {
    let far = |origin: Vec3| long.mesh.points.iter().map(|p| (*p - origin).length()).fold(1.0, f64::max) * 1.5;
    let tool = match surface {
        Surface::Plane { frame } => return split(shapes, long, Knife::Plane(frame)),
        Surface::Cylinder { frame, radius } => {
            let end = |by: f64| End { centre: frame.origin + frame.z * by, radius: *radius };
            let by = far(frame.origin);
            cone(shapes, end(-by), end(by))?
        }
        Surface::Cone { frame, radius, half_angle } => {
            let slope = half_angle.tan();
            let tip = -radius / slope;
            let by = far(frame.origin).max(tip.abs() * 1.5) * slope.signum();
            let end = |at: f64, radius: f64| End { centre: frame.origin + frame.z * at, radius };
            cone(shapes, end(tip, 0.0), end(by, radius + by * slope))?
        }
        Surface::Sphere { frame, radius } => sphere(shapes, frame.origin, *radius)?,
        Surface::Torus { frame, major, minor } => {
            torus(shapes, &Axis { origin: frame.origin, direction: frame.z }, *major, *minor)?
        }
        Surface::Spline(_) => return Err(endless()),
    };
    split(shapes, long, Knife::Body { body: &tool, extend: false })
}

/// How the beginning of an extrusion is known again after a cut.
trait Beginning {
    /// How much of the beginning belongs to a part.
    fn area(&self, shapes: &Shapes, part: &Body) -> Result<f64>;

    /// Does this triangle of a part belong to the beginning?
    fn holds(&self, part: &Body, triangle: usize, way: Vec3) -> bool;

    /// Does the extrusion begin on this body? `free` is what the body leaves of it.
    fn stands_on(&self, shapes: &Shapes, free: &Body, body: &Body) -> Result<bool>;
}

/// It begins in a plane.
struct InPlane<'a>(&'a Frame);

impl Beginning for InPlane<'_> {
    fn area(&self, _: &Shapes, part: &Body) -> Result<f64> {
        Ok(area_in(part, self.0))
    }

    fn holds(&self, part: &Body, triangle: usize, _: Vec3) -> bool {
        part.mesh.triangles[triangle].iter().all(|i| self.0.local(part.mesh.points[*i as usize]).z.abs() < SAME)
    }

    fn stands_on(&self, shapes: &Shapes, free: &Body, body: &Body) -> Result<bool> {
        Ok(!free.mesh.triangles.is_empty() && area_in(&contact(shapes, free, body)?, self.0) > 0.0)
    }
}

/// It begins where this body ends.
struct Behind<'a>(&'a Body);

impl Beginning for Behind<'_> {
    fn area(&self, shapes: &Shapes, part: &Body) -> Result<f64> {
        let shared = contact(shapes, part, self.0)?;
        let mut sum = 0.0;
        for t in &shared.mesh.triangles {
            let [a, b, c] = t.map(|i| shared.mesh.points[i as usize]);
            sum += (b - a).cross(c - a).length() / 2.0;
        }
        Ok(sum)
    }

    fn holds(&self, part: &Body, triangle: usize, way: Vec3) -> bool {
        let mut own = self.0.mesh.surfaces.iter().enumerate();
        own.any(|(t, number)| *number == part.mesh.surfaces[triangle] && facing(self.0, t, way) > 1e-6)
    }

    fn stands_on(&self, shapes: &Shapes, _: &Body, body: &Body) -> Result<bool> {
        Ok(!intersect(shapes, self.0, body)?.mesh.triangles.is_empty())
    }
}

/// The part of a long body from its beginning to where it first meets something. `ends` are the planes in which the long
/// body begins and ends.
pub(crate) fn end_at(shapes: &mut Shapes, long: &Body, reach: &Reach, ends: [Frame; 2], way: Vec3) -> Result<Body> {
    let mut body = stopped(shapes, long, reach, &ends[1], way, &InPlane(&ends[0]))?;
    settle(shapes, &mut body);
    Ok(body)
}

fn stopped(
    shapes: &mut Shapes,
    long: &Body,
    reach: &Reach,
    end: &Frame,
    way: Vec3,
    begin: &dyn Beginning,
) -> Result<Body> {
    let tools = tools(shapes, long, reach, way, begin)?;
    let all = match &tools {
        Some(tools) => pieces(&cut(shapes, long, &tools.iter().collect::<Vec<_>>())?)?,
        None => parts(shapes, long, reach, way)?,
    };
    let asked = begin.area(shapes, long)?;
    let (mut kept, mut whole) = (Vec::new(), 0.0);
    for part in all {
        let own = begin.area(shapes, &part)?;
        if own > 1e-9 * asked {
            whole += own;
            kept.push(part);
        }
    }
    if (whole - asked).abs() > 1e-6 * asked {
        return Err(Error::refused("the extrusion begins inside of what it should end at, or behind it"));
    }
    if kept.iter().any(|part| lies_in(part, end)) {
        return Err(Error::refused(MISSES));
    }
    let kept = beside(kept);
    // Where it could get around a body, it still ends there
    let is_behind = |part: &Body, known: &dyn Fn(u32) -> bool| {
        let mut own = part.mesh.surfaces.iter().enumerate().filter(|(_, number)| known(**number));
        own.any(|(t, _)| facing(part, t, way) < -1e-6 && !begin.holds(part, t, way))
    };
    let foreign = |number: u32| match &tools {
        Some(tools) => tools.iter().any(|tool| tool.mesh.surfaces.contains(&number)),
        None => !long.mesh.surfaces.contains(&number),
    };
    if !is_behind(&kept, &foreign) {
        return Ok(kept);
    }
    let Some(tools) = &tools else {
        return Err(missing("an extrusion up to faces of which some lie behind others"));
    };
    let heights = |body: &Body| {
        let heights = body.mesh.points.iter().map(|p| p.dot(way));
        heights.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], h| [low.min(h), high.max(h)])
    };
    let [low, high] = heights(long);
    let mut rest = kept;
    for tool in tools {
        let own = |number: u32| tool.mesh.surfaces.contains(&number);
        if !is_behind(&rest, &own) {
            continue;
        }
        for column in columns(shapes, tool, way, [low - 1.0, high + 1.0])? {
            let inside = intersect(shapes, &rest, &column)?;
            if inside.mesh.triangles.is_empty() {
                continue;
            }
            let outside = cut(shapes, &rest, &[&column])?;
            let before = pieces(&inside)?.into_iter().filter(|part| !is_behind(part, &own)).collect();
            rest = join(shapes, &[&outside, &beside(before)])?;
        }
    }
    if is_behind(&rest, &foreign) {
        return Err(missing("an extrusion that gets around such a body"));
    }
    Ok(rest)
}

/// The bodies at which an extrusion ends, where these are solids.
fn tools(
    shapes: &mut Shapes,
    long: &Body,
    reach: &Reach,
    way: Vec3,
    begin: &dyn Beginning,
) -> Result<Option<Vec<Body>>> {
    match reach {
        Reach::Bodies { bodies, beyond } => {
            let mut tools = Vec::new();
            for body in *bodies {
                let mut tool = (*body).clone();
                if *beyond != 0.0 {
                    // A body on which it begins lies behind it, and stays there
                    let free = cut(shapes, long, &[body])?;
                    if !begin.stands_on(shapes, &free, body)? {
                        tool = moved(shapes, body, &shifted(way * *beyond))?;
                    }
                }
                tools.push(tool);
            }
            Ok(Some(tools))
        }
        Reach::Faces { body, topology, faces, beyond } => {
            let sheet = moved(shapes, &picked(shapes, body, topology, faces)?, &shifted(way * *beyond))?;
            // All faces of a solid
            Ok(sheet.mesh.check().is_ok().then(|| vec![Body { solid: true, ..sheet }]))
        }
        Reach::Surface { .. } => Ok(None),
    }
}

/// Bodies that do not touch, as one.
fn beside(parts: Vec<Body>) -> Body {
    let mut mesh = Mesh::default();
    for part in parts {
        let first = mesh.points.len() as u32;
        mesh.points.extend(part.mesh.points);
        mesh.triangles.extend(part.mesh.triangles.into_iter().map(|t| t.map(|i| i + first)));
        mesh.surfaces.extend(part.mesh.surfaces);
    }
    Body { mesh, solid: true }
}

/// What lies behind the faces at which an extrusion begins, and the part before them.
pub(crate) struct Rest {
    pub body: Body,
    before: Body,
}

/// Takes away the part of a long body before the faces at which it begins.
pub(crate) fn covered(shapes: &mut Shapes, long: &Body, from: &Reach, ends: [Frame; 2], way: Vec3) -> Result<Rest> {
    let before = end_at(shapes, long, from, ends, way).map_err(|error| match error.fault {
        Fault::Refused => {
            Error::refused("the extrusion does not begin there: the faces at its start do not cover all of it")
        }
        _ => error,
    })?;
    let mut body = cut(shapes, long, &[&before])?;
    settle(shapes, &mut body);
    Ok(Rest { body, before })
}

impl Rest {
    /// The part up to where it first meets something.
    pub fn end_at(self, shapes: &mut Shapes, reach: &Reach, end: Frame, way: Vec3) -> Result<Body> {
        let mut body = stopped(shapes, &self.body, reach, &end, way, &Behind(&self.before))?;
        settle(shapes, &mut body);
        Ok(body)
    }
}
