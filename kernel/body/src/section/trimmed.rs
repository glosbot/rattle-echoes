// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The faces of a body as surfaces with borders, and what crosses them.

use super::wire::{JOINT, Piece, Wire, wires};
use crate::measure::Patch;
use crate::solid::sound;
use crate::{Body, Shapes, Topology};
use geom::crossing::{Area, Borders, Touch, curve_and_curve, surfaces};
use geom::{Segment, Surface};
use num::{Error, Result, Vec3};

/// A whole surface that reaches farther from the origin than this, in millimetres, is not looked at: the search for its
/// curves would not end in a useful time.
const FARTHEST: f64 = 1e9;

/// A crossing that has no name is followed this closely, in millimetres.
const TRACED: f64 = 1e-6;
/// The facets of a face lie up to 0.01 mm beside it.
const ROOM: f64 = 0.02;
/// So many places of a curve are looked at to find where it leaves a face, beside those where it meets an edge.
const LOOKS: usize = 48;

/// What two bodies, or a body and a surface, have in common beside whole areas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crossings {
    /// The curves. Where faces lie on each other, the border of the area they share.
    pub wires: Vec<Wire>,
    /// Where they only touch in one point.
    pub points: Vec<Vec3>,
}

/// Faces of a body with their exact borders.
pub struct Trimmed<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
    faces: Vec<Trim>,
}

struct Trim {
    number: u32,
    area: Area,
    low: Vec3,
    high: Vec3,
}

impl<'a> Trimmed<'a> {
    /// The faces with these numbers, or all of them.
    pub fn new(
        shapes: &'a Shapes,
        body: &'a Body,
        topology: &'a Topology,
        faces: Option<&[u32]>,
    ) -> Result<Trimmed<'a>> {
        let foreign = || Error::argument("the topology does not belong to this body");
        sound(&body.mesh).map_err(|what| Error::argument(format!("the body {what}")))?;
        let numbers: Vec<u32> = faces.map_or_else(|| (0..topology.faces.len() as u32).collect(), <[u32]>::to_vec);
        let mut result = Vec::with_capacity(numbers.len());
        for number in numbers {
            let face =
                topology.faces.get(number as usize).ok_or_else(|| Error::argument("the body has no such face"))?;
            let surface = shapes.surfaces.get(face.surface as usize).ok_or_else(foreign)?.clone();
            let mut loops = Vec::with_capacity(face.loops.len());
            for own in &face.loops {
                let mut steps = Vec::with_capacity(own.edges.len());
                for &(edge, against) in &own.edges {
                    let curve = &topology.edges.get(edge as usize).ok_or_else(foreign)?.curve;
                    // A reversed face lies on the right of its loops, seen against the normal of the surface
                    steps.push(if against == face.reversed { curve.clone() } else { curve.reversed() });
                }
                if face.reversed {
                    steps.reverse();
                }
                loops.push(steps);
            }
            let borders = if loops.is_empty() { Borders::None } else { Borders::Loops(loops) };
            let (mut low, mut high) =
                (Vec3::new(1.0, 1.0, 1.0) * f64::INFINITY, Vec3::new(1.0, 1.0, 1.0) * -f64::INFINITY);
            for &t in &face.triangles {
                for &point in body.mesh.triangles.get(t as usize).ok_or_else(foreign)? {
                    let p = body.mesh.points[point as usize];
                    low = Vec3::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
                    high = Vec3::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
                }
            }
            let room = Vec3::new(ROOM, ROOM, ROOM);
            result.push(Trim { number, area: Area { surface, borders }, low: low - room, high: high + room });
        }
        Ok(Trimmed { shapes, body, topology, faces: result })
    }

    /// The numbers of the faces.
    pub fn numbers(&self) -> impl Iterator<Item = u32> + '_ {
        self.faces.iter().map(|face| face.number)
    }

    /// The surface under a face, and whether the outside of the body lies against its normal.
    pub fn surface(&self, face: u32) -> &'a Surface {
        &self.shapes.surfaces[self.topology.faces[face as usize].surface as usize]
    }

    /// The box around all faces.
    pub fn reach(&self) -> [Vec3; 2] {
        let least = |a: Vec3, b: Vec3| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z));
        let far = Vec3::new(1.0, 1.0, 1.0) * f64::INFINITY;
        self.faces.iter().fold([far, -far], |[low, high], face| [least(low, face.low), -least(-high, -face.high)])
    }

    /// A face as a surface with borders. Panics for a number that is not among [`Trimmed::numbers`].
    pub fn area(&self, face: u32) -> &Area {
        let own = self.faces.iter().find(|own| own.number == face);
        &own.expect("the number of a face comes from the list of these faces").area
    }

    /// Whether a point of the surface under a face lies on the face. Its border counts.
    pub fn has(&self, face: u32, p: Vec3) -> Result<bool> {
        let patch = Patch::new(self.shapes, &self.body.mesh, self.topology, face as usize)?;
        let foot = patch.surface().nearest(p);
        Ok(patch.has(foot.u, foot.v))
    }

    /// [`Trimmed::crossed`] for one face.
    pub fn crossed_on(&self, face: u32, area: &Area) -> Result<(Vec<Piece>, Vec<Vec3>)> {
        let (curves, points) = common(self.area(face), area)?;
        let piece = |curve| Piece { curve, faces: vec![face], others: Vec::new() };
        Ok((curves.into_iter().map(piece).collect(), points))
    }

    /// The lines in which a surface with borders crosses these faces, or touches them, each on one face; and the points
    /// where it only touches one. `refused` where it cannot be settled whether they meet.
    pub fn crossed(&self, area: &Area) -> Result<(Vec<Piece>, Vec<Vec3>)> {
        let (mut pieces, mut points) = (Vec::new(), Vec::new());
        for face in &self.faces {
            let (own, more) = self.crossed_on(face.number, area)?;
            pieces.extend(own);
            points.extend(more);
        }
        Ok((pieces, points))
    }

    /// The parts of a curve on the surface of a face that lie on the face itself. Its border counts.
    pub fn on_face(&self, face: u32, curve: &Segment) -> Result<Vec<Segment>> {
        let patch = Patch::new(self.shapes, &self.body.mesh, self.topology, face as usize)?;
        let surface = patch.surface();
        let is_on = |t: f64| {
            let foot = surface.nearest(curve.curve.point(t));
            patch.has(foot.u, foot.v)
        };
        let part = |i: usize| curve.start + (curve.end - curve.start) * i as f64 / LOOKS as f64;
        let mut stops: Vec<(f64, bool)> = (0..=LOOKS).map(|i| (part(i), false)).collect();
        let (low, high) = (curve.start.min(curve.end), curve.start.max(curve.end));
        for (edge, _) in self.topology.faces[face as usize].loops.iter().flat_map(|own| &own.edges) {
            let edge = &self.topology.edges[*edge as usize].curve;
            // Where the search gives up, the places between the looks still tell
            let Ok(met) = curve_and_curve(curve, edge) else { continue };
            let found = met.places.iter().map(|place| place.t).chain(met.along.iter().flat_map(|&(a, b)| [a, b]));
            stops.extend(found.filter(|t| (low..=high).contains(t)).map(|t| (t, true)));
        }
        let forwards = curve.start <= curve.end;
        stops.sort_by(|a, b| if forwards { a.0.total_cmp(&b.0) } else { b.0.total_cmp(&a.0) });
        let speed = curve.curve.derivatives(curve.start)[1].length().max(1e-12);
        stops.dedup_by(|next, kept| {
            let is_one = (next.0 - kept.0).abs() * speed <= 1e-7;
            if is_one && next.1 {
                *kept = *next;
            }
            is_one
        });
        let mut parts: Vec<[f64; 2]> = Vec::new();
        let mut before: Option<bool> = None;
        for i in 0..stops.len().saturating_sub(1) {
            let (from, to) = (stops[i], stops[i + 1]);
            let middle = (from.0 + to.0) / 2.0;
            let now = is_on(middle);
            let mut change = from.0;
            if before.is_some_and(|before| before != now) && !from.1 {
                // Between the last middle and this one the curve crosses a border that the search did not find
                let (mut a, mut b) = ((stops[i - 1].0 + from.0) / 2.0, middle);
                for _ in 0..60 {
                    let half = (a + b) / 2.0;
                    if is_on(half) == now { b = half } else { a = half }
                }
                change = b;
                if !now && let Some(last) = parts.last_mut() {
                    last[1] = change;
                }
            }
            if now {
                match parts.last_mut() {
                    Some(last) if before == Some(true) => last[1] = to.0,
                    _ => parts.push([change, to.0]),
                }
            }
            before = Some(now);
        }
        let piece = |[start, end]: [f64; 2]| Segment { curve: curve.curve.clone(), start, end };
        // All around it is one piece, wherever the search began
        let is_round = (curve.start_point() - curve.end_point()).length() <= JOINT && curve.curve.period().is_some();
        if is_round && parts.len() > 1 && parts[0][0] == curve.start && parts[parts.len() - 1][1] == curve.end {
            let turn = curve.end - curve.start;
            let last = parts.remove(parts.len() - 1);
            parts[0] = [last[0] - turn, parts[0][1]];
        }
        Ok(parts.into_iter().map(piece).filter(|piece| piece.length() > JOINT).collect())
    }
}

/// The curves that two surfaces with borders share, and the single points.
fn common(a: &Area, b: &Area) -> Result<(Vec<Segment>, Vec<Vec3>)> {
    let found = surfaces(a, b, TRACED).map_err(Error::refused)?;
    if let Some(Vec3 { x, y, z }) = found.unclear.first() {
        return Err(Error::refused(format!("it cannot be settled whether two faces meet at ({x:.4}, {y:.4}, {z:.4})")));
    }
    let mut curves: Vec<Segment> = found.lines.into_iter().map(|line| line.segment).collect();
    let mut points = Vec::new();
    for touch in found.touches {
        match touch {
            Touch::Point(point) => points.push(point),
            Touch::Curve { segment, .. } => curves.push(segment),
            Touch::Area { .. } => {}
        }
    }
    Ok((curves, points))
}

/// The pieces as wires, with the points that do not lie on them. The same point counts once.
pub fn together(pieces: Vec<Piece>, points: Vec<Vec3>) -> Crossings {
    let wires = wires(pieces);
    let mut own: Vec<Vec3> = Vec::new();
    for p in points {
        let near = |q: Vec3| (p - q).length() <= JOINT;
        let pieces = wires.iter().flat_map(|wire| &wire.pieces);
        let is_on = |piece: &Piece| near(piece.curve.curve.point(piece.curve.nearest(p)));
        if !own.iter().any(|&q| near(q)) && !pieces.into_iter().any(is_on) {
            own.push(p);
        }
    }
    Crossings { wires, points: own }
}

/// The curves in which the faces of two bodies cross or touch, as chains of exact curves. Each body comes with its
/// topology, and `Piece::faces` names faces of the first one, `Piece::others` of the second.
///
/// Lines, circles and ellipses are exact, and so are the edges of a body that lie in a face of the other one. All others
/// are splines of degree 3 at most 1e-6 mm beside the true curve. Where two faces lie on each other in an area, its border
/// is given; two whole balls that are the same have none. Solids and surface bodies are the same here: a body that lies
/// wholly inside a solid does not cross it.
///
/// Refused where it cannot be settled whether two faces meet, as when they run beside each other just about 1e-6 mm apart;
/// the text names the place.
pub fn crossings(shapes: &Shapes, one: (&Body, &Topology), two: (&Body, &Topology)) -> Result<Crossings> {
    let [a, b] = [Trimmed::new(shapes, one.0, one.1, None)?, Trimmed::new(shapes, two.0, two.1, None)?];
    let (mut pieces, mut points) = (Vec::new(), Vec::new());
    for face in &a.faces {
        for other in &b.faces {
            let apart = |low: Vec3, high: Vec3| low.x > high.x || low.y > high.y || low.z > high.z;
            if apart(face.low, other.high) || apart(other.low, face.high) {
                continue;
            }
            let (curves, more) = common(&face.area, &other.area)?;
            let piece = |curve| Piece { curve, faces: vec![face.number], others: vec![other.number] };
            pieces.extend(curves.into_iter().map(piece));
            points.extend(more);
        }
    }
    Ok(together(pieces, points))
}

/// The curves in which a whole surface crosses or touches the faces of a body, as [`crossings`] gives them. A plane gives
/// the curves of a section where they lie in space, also for a surface body.
pub fn crossings_with(shapes: &Shapes, body: &Body, topology: &Topology, surface: &Surface) -> Result<Crossings> {
    surface.check().map_err(Error::argument)?;
    let reach = match surface {
        Surface::Plane { frame } => frame.origin.length(),
        Surface::Cylinder { frame, radius }
        | Surface::Sphere { frame, radius }
        | Surface::Cone { frame, radius, .. } => frame.origin.length().max(radius.abs()),
        Surface::Torus { frame, major, minor } => frame.origin.length().max(major.abs()).max(minor.abs()),
        Surface::Spline(spline) => spline.points.iter().fold(0.0, |far, p| p.length().max(far)),
    };
    if reach > FARTHEST {
        return Err(Error::argument(format!("crossings: a surface reaches farther than {FARTHEST:e} mm")));
    }
    let (pieces, points) = Trimmed::new(shapes, body, topology, None)?.crossed(&Area::whole(surface.clone()))?;
    Ok(together(pieces, points))
}
