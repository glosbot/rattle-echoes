// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Slanted walls, so that a part comes out of its mould: faces of a finished solid turn around a line that stays, and
//! the faces beside them follow.

mod crosses;
pub(crate) mod divide;
mod events;
mod follow;
mod lean;
mod motion;
pub(crate) mod net;
mod place;
mod step;

use crate::checks::{finite, known, missing, sound_place};
use body::measure::Patch;
use body::{Body, Shapes, Topology};
use geom::crossing::{Area, surfaces as crossing};
use geom::{Curve, Frame, Segment, Surface};
use lean::{Lean, lean};
use motion::Motion;
use net::Net;
use num::{Error, Fault, Result, Vec3};
use std::f64::consts::FRAC_PI_2;
use step::Moment;

/// The largest sine of the angle between two faces that pass smoothly into each other.
const SMOOTH: f64 = 1e-6;

/// Walls that lean over.
#[derive(Clone, Copy, Debug)]
pub struct Draft<'a> {
    /// Their numbers in `Topology::faces`.
    pub faces: &'a [u32],
    /// Where the mould is pulled off. Its length does not matter.
    pub pull: Vec3,
    /// What stays of each face.
    pub around: Around<'a>,
    /// How far the walls lean.
    pub slant: Slant,
    /// Walls that go on smoothly from these ones lean too, as far as the chain goes. Without it, a rounding between a
    /// wall that leans and another one follows with its radius.
    pub tangent: bool,
}

/// The line around which a face turns.
#[derive(Clone, Copy, Debug)]
pub enum Around<'a> {
    /// Where it meets the endless x-y plane of a frame, also beside the face. It need not stand across the pull.
    Plane(&'a Frame),
    /// A straight edge of each face, as numbers in `Topology::edges`.
    Edges(&'a [u32]),
}

/// How far walls lean, in radians. Afterwards the normal of a wall out of the body has the angle π/2 - slant to the
/// pull, whatever slant it had before: above 0 a boss gets thinner along the pull, and a hole gets wider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Slant {
    /// The whole face, on both sides of the plane or edge. It stays one face.
    Whole(f64),
    /// Only what lies in front of the fixed plane, where its z points. The plane divides the face.
    Front(f64),
    /// In front of the plane and behind it. The second angle counts against the pull, so with two angles above 0 the body
    /// is widest at the plane, the parting line of the mould.
    Both([f64; 2]),
}

impl Slant {
    fn angles(self) -> [f64; 2] {
        match self {
            Slant::Whole(angle) => [angle, 0.0],
            Slant::Front(angle) => [angle, 0.0],
            Slant::Both(angles) => angles,
        }
    }
}

/// What a wall turns around.
#[derive(Clone, Copy)]
enum Hinge<'a> {
    Plane(&'a Frame),
    /// A place on an edge, and its direction.
    Line(Vec3, Vec3),
}

struct Wall<'a> {
    hinge: Hinge<'a>,
    /// With length 1.
    pull: Vec3,
}

/// The solid with slanted walls. The faces beside them become longer or shorter, and roundings beside them roll along the
/// new faces with the radius that they had.
///
/// Flat walls stay flat, cylinders and cones around the pull become cones, and other walls with straight lines
/// along them become spline surfaces that lie within 0.0001 mm of the true ones. Where an edge or a whole face vanishes
/// on the way, its neighbours go on until they meet, as at the ridge of a roof.
///
/// Refused: a face that looks along the pull, a ball or a ring, a wall whose hinge runs too steeply for its angle. Missing:
/// walls that run into another part of the body, that divide a face or close a hole, a wall around an edge that is no
/// line, and roundings whose radius cannot stay.
pub fn draft(shapes: &mut Shapes, body: &Body, topology: &Topology, draft: &Draft) -> Result<Body> {
    if let Around::Plane(plane) = draft.around {
        sound_place("a draft around a plane", plane)?;
    }
    known(shapes, Some(body), Some(topology))?;
    let pull = draft.pull.unit().filter(|pull| finite(*pull));
    let pull = pull.ok_or_else(|| Error::refused("a slant needs a pull with a direction"))?;
    if !body.solid || body.mesh.triangles.is_empty() {
        return Err(Error::refused("only a solid can get slanted faces"));
    }
    if draft.slant.angles().iter().any(|angle| !angle.is_finite() || angle.abs() >= FRAC_PI_2 - 1e-9) {
        return Err(Error::refused("the angle of a slant lies between -90 and 90 degrees"));
    }
    let mut faces: Vec<usize> = draft.faces.iter().map(|face| *face as usize).collect();
    faces.sort_unstable();
    faces.dedup();
    if faces.is_empty() || faces.iter().any(|face| *face >= topology.faces.len()) {
        return Err(Error::argument("a slant needs faces of the body"));
    }
    let net = Net::new(topology)?;
    if draft.tangent {
        chain(shapes, topology, &net, pull, &mut faces);
    }
    let base = surfaces(shapes, topology);
    let plane = match (draft.around, draft.slant) {
        (Around::Plane(plane), _) => Some(plane),
        (Around::Edges(_), Slant::Whole(_)) => None,
        (Around::Edges(_), _) => {
            return Err(Error::refused("an edge does not divide its face: a slant on one side needs a plane"));
        }
    };
    let step = Step { shapes, body, topology, net, base, walls: Vec::new(), hinges: Vec::new(), pull, plane };
    let result = step.walls(&faces, draft)?.lean(draft.around)?;
    let body = result.net.body(shapes, &result.surfaces).map_err(|error| match error.fault {
        Fault::Refused => {
            missing(&format!("a slant with which a wall runs into another part of the body ({})", error.text))
        }
        _ => error,
    })?;
    if let Some(p) = crosses::crossing(&body.mesh) {
        let place = format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z);
        return Err(missing(&format!("a slant with which a wall runs into another part of the body, at {place}")));
    }
    Ok(body)
}

/// The surfaces of the faces.
fn surfaces(shapes: &Shapes, topology: &Topology) -> Vec<Surface> {
    topology.faces.iter().map(|face| shapes.surfaces[face.surface as usize].clone()).collect()
}

/// Adds the walls that go on smoothly from these ones: over edges that run along the pull.
fn chain(shapes: &Shapes, topology: &Topology, net: &Net, pull: Vec3, faces: &mut Vec<usize>) {
    let base = surfaces(shapes, topology);
    let mut next = 0;
    while next < faces.len() {
        let face = faces[next];
        for side in net.faces[face].loops.iter().flatten() {
            let other = net.across(side.edge, face);
            let Curve::Line { direction, .. } = net.edges[side.edge].curve.curve else { continue };
            // A rounding along the top of a wall has its smooth edge across the pull
            if !faces.contains(&other) && direction.dot(pull).abs() > 1e-6 && follow::is_seam(net, &base, side.edge) {
                faces.push(other);
            }
        }
        next += 1;
    }
}

/// A face that leans, and how far. `was` is the face of the body that it is, or a part of.
struct Leaning {
    face: usize,
    was: usize,
    angle: f64,
}

/// One slant while it is prepared.
struct Step<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
    net: Net,
    base: Vec<Surface>,
    walls: Vec<Leaning>,
    /// The edges that divide a wall.
    hinges: Vec<usize>,
    pull: Vec3,
    plane: Option<&'a Frame>,
}

impl Step<'_> {
    /// Finds out which walls lean, and divides them at the plane if they are to lean on one side or in two ways.
    fn walls(mut self, faces: &[usize], draft: &Draft) -> Result<Self> {
        let [front, back] = match (draft.slant, self.plane) {
            (Slant::Front(front), Some(_)) => [Some(front), None],
            (Slant::Both([front, back]), Some(_)) => [Some(front), Some(-back)],
            _ => {
                let angle = draft.slant.angles()[0];
                self.walls = faces.iter().map(|&face| Leaning { face, was: face, angle }).collect();
                return Ok(self);
            }
        };
        let Some(plane) = self.plane else { return Err(Error::broken("a slant without a plane")) };
        let above = |p: Vec3| (p - plane.origin).dot(plane.z);
        for &face in faces {
            let level = Surface::Plane { frame: *plane };
            let whole = [&self.base[face], &level].map(|surface| Area::whole(surface.clone()));
            let found = crossing(&whole[0], &whole[1], 1e-8).map_err(Error::refused)?;
            if !found.unclear.is_empty() {
                return Err(missing("a wall that only touches the plane at which it should be divided"));
            }
            let lines: Vec<Segment> = found.lines.into_iter().map(|line| line.segment).collect();
            let patch = Patch::new(self.shapes, &self.body.mesh, self.topology, face)?;
            let (parts, new) = divide::divide(&mut self.net, face, &patch, &lines, above)?;
            self.hinges.extend(new);
            for part in parts {
                if part.face == self.base.len() {
                    self.base.push(self.base[face].clone());
                }
                if let Some(angle) = if part.front { front } else { back } {
                    self.walls.push(Leaning { face: part.face, was: face, angle });
                }
            }
        }
        if self.walls.is_empty() {
            return Err(Error::refused("no wall lies on the side of the plane where it should lean"));
        }
        Ok(self)
    }

    /// The faces, edges and corners when all walls lean.
    fn lean(self, around: Around) -> Result<Moment> {
        let Step { shapes, body, topology, net, base, walls, hinges, pull, plane } = self;
        let along = body.mesh.points.iter().map(|p| p.dot(pull));
        let (low, high) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), h| (low.min(h), high.max(h)));
        let more = 1.0 + 0.1 * (high - low);
        let mut leans: Vec<Option<Lean>> = vec![None; base.len()];
        let mut angles = vec![0.0; base.len()];
        for Leaning { face, was, angle } in walls {
            let hinge = match around {
                Around::Plane(plane) => Hinge::Plane(plane),
                Around::Edges(edges) => edge(topology, &net, face, edges)?,
            };
            let patch = Patch::new(shapes, &body.mesh, topology, was)?;
            let (from, to) = if let Surface::Plane { .. } = base[face] { (0.0, 0.0) } else { patch.range()?[0] };
            let wall = Wall { hinge, pull };
            let heights = [low - more, high + more];
            let flipped = net.faces[face].flipped;
            let lean = lean(&base[face], flipped, &wall, [from, to], heights)?;
            // What cannot be at the end is told before anything moves
            lean.at(angle, flipped)?;
            leans[face] = Some(lean);
            angles[face] = angle;
        }
        let is_seam = |edge: usize| !hinges.contains(&edge) && follow::is_seam(&net, &base, edge);
        let seams: Vec<bool> = (0..net.edges.len()).map(is_seam).collect();
        follow::followers(&net, &base, &seams, &mut leans)?;
        let motion = Motion::new(&net, base, leans, angles, &seams, &hinges, pull, plane)?;
        events::run(&motion, net)
    }
}

/// The edge around which a face turns.
fn edge<'a>(topology: &Topology, net: &Net, face: usize, edges: &[u32]) -> Result<Hinge<'a>> {
    let mut found: Option<(Vec3, Vec3)> = None;
    for side in net.faces[face].loops.iter().flatten().filter(|side| edges.contains(&(side.edge as u32))) {
        let Curve::Line { origin, direction } = topology.edges[side.edge].curve.curve else {
            return Err(missing("a wall that leans around an edge that is no line"));
        };
        if let Some((through, along)) = found
            && (along.cross(direction).length() > 1e-9 || along.cross(origin - through).length() > 1e-6)
        {
            return Err(missing("a wall that leans around several edges at once"));
        }
        found = Some((origin, direction));
    }
    let (through, along) = found.ok_or_else(|| Error::refused("a face has none of the edges that stay"))?;
    Ok(Hinge::Line(through, along))
}
