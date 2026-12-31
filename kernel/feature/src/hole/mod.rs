// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes as a drill makes them: straight or tapered, with a counterbore or a countersink, with a flat or a pointed
//! bottom, to a depth, up to a face, through the first wall or through everything.
//!
//! `profile` is the outline of the tool, `places` finds where holes go, `sizes` holds the tables of the standards and
//! `screws` makes holes from them.

mod places;
mod profile;
mod screws;
mod sizes;

pub use places::{at_centre, at_points, from_edges, on_edge, on_face};
pub use screws::{ForScrew, for_insert, for_pipe, for_screw, for_thread};
pub use sizes::{Fit, Head, Insert, Pipe, Seat, Thread, clearance, insert, pipe, seat, sizes, thread, threads};

use crate::checks::{known, near};
use crate::outline::SAME;
use crate::turned::turned;
use crate::{Axis, Knife, split};
use body::measure::{Tree, bounds};
use body::{Body, Mesh, Shapes, Topology, cut, intersect, pieces};
use geom::{Frame, Surface};
use num::{Error, Fault, Result, Vec3};
use profile::{mouth_depth, outline, upwards};

const NOT_ACROSS: &str = "the face at which the hole ends does not reach across the whole hole";

/// The full angle of the tip of a common twist drill, 118 degrees, in radians.
pub const DRILL_TIP: f64 = 118.0 / 180.0 * std::f64::consts::PI;

/// One kind of hole. Depths count from the place of the hole along the drill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    /// In millimetres, at the place of the hole.
    pub diameter: f64,
    /// How much the wall leans inwards on the way down, as an angle in radians from the axis; 0 is a cylinder. Below a
    /// quarter turn. A hole for a tapered pipe thread has atan(1/32).
    pub taper: f64,
    /// Where it ends.
    pub depth: Depth,
    /// The full angle of the point at its end in radians, above 0 and below half a turn. None is a flat bottom. A hole that
    /// leaves the body, or ends at a face, has no bottom, and this does not count.
    pub tip: Option<f64>,
    /// What its upper end looks like.
    pub mouth: Mouth,
}

/// Where a hole ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Depth {
    /// So many millimetres down to where the wall ends; a point comes below it.
    Shoulder(f64),
    /// So many millimetres down to the end of the point. The same as `Shoulder` with a flat bottom.
    Tip(f64),
    /// Through all that lies on the way.
    Through,
    /// Through the first wall only: from the place to where the drill comes out of the material with its whole width.
    Next,
    /// Up to a face with this number in the topology of the body. The hole ends in the surface of the face, bent or
    /// slanted as that is. A flat face counts as endless; a bent one has to reach across the whole hole.
    Face(u32),
}

/// The upper end of a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouth {
    /// Nothing but the hole.
    Plain,
    /// A counterbore for the head of a screw, with a flat floor.
    Bore {
        /// In millimetres, larger than the hole.
        diameter: f64,
        /// In millimetres.
        depth: f64,
    },
    /// A countersink for a flat head.
    Sink {
        /// In millimetres at its upper end, larger than the hole.
        diameter: f64,
        /// The full angle of the cone in radians, above 0 and below half a turn.
        angle: f64,
        /// How far a cylinder of the same diameter goes down before the cone begins, in millimetres; mostly 0.
        recess: f64,
    },
}

impl Hole {
    /// A straight hole with a flat bottom and nothing at its mouth.
    pub fn new(diameter: f64, depth: Depth) -> Hole {
        Hole { diameter, taper: 0.0, depth, tip: None, mouth: Mouth::Plain }
    }
}

/// The body with the same hole in one or more places. Each place is the point where the axis of the drill enters, and the
/// way that the drill goes; `at_points`, `from_edges`, `at_centre`, `on_edge` and `on_face` find such places.
///
/// Where the material goes on above the place, beside a slanted or bent face, the drill clears it with the width of the
/// mouth. It takes only what hangs together with the place, not another wall further up.
///
/// Refused: a size that makes no hole, a hole that takes nothing away, a face that lies above the place or does not reach
/// across the hole, a counterbore or countersink deeper than the hole. A hole that is wider than the body takes all of it
/// away: the result is then empty, as with `body::cut`.
pub fn hole(shapes: &mut Shapes, body: &Body, topology: &Topology, places: &[Axis], hole: &Hole) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    if !body.solid {
        return Err(Error::refused("a hole needs a solid, this is a surface body"));
    }
    if places.is_empty() {
        return Err(Error::argument("a hole needs a place"));
    }
    let mut tools = Vec::new();
    for (i, place) in places.iter().enumerate() {
        let named = |error: Error| Error { text: format!("hole {}: {}", i + 1, error.text), ..error };
        tools.extend(removed(shapes, body, topology, place, hole).map_err(named)?);
    }
    cut(shapes, body, &tools.iter().collect::<Vec<_>>())
}

/// The solids that a hole takes away, of which at least one meets the body.
fn removed(shapes: &mut Shapes, body: &Body, topology: &Topology, place: &Axis, hole: &Hole) -> Result<Vec<Body>> {
    let around = Frame::around(place.origin, place.direction).filter(|_| near(place.origin));
    let around = around.ok_or_else(|| Error::argument("a hole needs a place and a direction"))?;
    let room = bounds(&body.mesh, &around)?;
    let end = room.max.z + 1.0;
    let missed = || Error::refused("it does not meet the body");
    if room.max.z <= SAME {
        return Err(missed());
    }
    let mut tools = Vec::new();
    match hole.depth {
        Depth::Shoulder(_) | Depth::Tip(_) | Depth::Through => {
            let tool = turned(shapes, &around, &[outline(hole, end)?], None, true)?;
            if intersect(shapes, body, &tool)?.mesh.triangles.is_empty() {
                return Err(missed());
            }
            tools.push(tool);
        }
        Depth::Next => {
            let whole = turned(shapes, &around, &[outline(hole, end)?], None, true)?;
            let inside = intersect(shapes, body, &whole)?;
            let first = beside(&inside, &around)?;
            if first.is_empty() {
                return Err(Error::refused("there is no wall at the place of the hole"));
            }
            tools.extend(first);
        }
        Depth::Face(face) => {
            let whole = turned(shapes, &around, &[outline(hole, end)?], None, true)?;
            let upper = up_to(shapes, body, topology, face, &around, &whole, mouth_depth(hole)?)?;
            if intersect(shapes, body, &upper)?.mesh.triangles.is_empty() {
                return Err(missed());
            }
            tools.push(upper);
        }
    }
    if room.min.z < -SAME {
        let above = turned(shapes, &around, &[upwards(hole, room.min.z - 1.0)?], None, true)?;
        tools.extend(beside(&intersect(shapes, body, &above)?, &around)?);
    }
    Ok(tools)
}

/// The pieces that reach the plane through the place of the hole.
fn beside(found: &Body, around: &Frame) -> Result<Vec<Body>> {
    if found.mesh.triangles.is_empty() {
        return Ok(Vec::new());
    }
    let touches = |piece: &Body| piece.mesh.points.iter().any(|p| around.local(*p).z.abs() <= SAME);
    Ok(pieces(found)?.into_iter().filter(touches).collect())
}

/// The part of a tool above a face of the body.
fn up_to(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    face: u32,
    around: &Frame,
    tool: &Body,
    mouth: f64,
) -> Result<Body> {
    let Some(known) = topology.faces.get(face as usize) else {
        return Err(Error::argument(format!("the body has no face {face}")));
    };
    let surface = shapes.surfaces.get(known.surface as usize).cloned();
    let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?;
    let parts = if let Surface::Plane { frame } = &surface {
        split(shapes, tool, Knife::Plane(frame))?
    } else {
        let sheet = sheet_of(&body.mesh, &known.triangles);
        let knife = Knife::Body { body: &sheet, extend: false };
        split(shapes, tool, knife).map_err(|error| match error.fault {
            Fault::Refused => Error::refused(NOT_ACROSS),
            _ => error,
        })?
    };
    if parts.len() < 2 {
        return Err(Error::refused("the face at which the hole ends does not lie on the way of the drill"));
    }
    // The upper part has the whole mouth in the plane of the place.
    let mut upper = Vec::new();
    for part in parts {
        let tree = Tree::new(&part.mesh)?;
        if tree.nearest(around.origin).distance <= SAME {
            upper.push(part);
        }
    }
    let [upper] = <[Body; 1]>::try_from(upper)
        .map_err(|_| Error::refused("the face at which the hole ends runs through the place of the hole"))?;
    // Where the drill also passes beside the face, the upper part goes on to the end of the tool.
    if bounds(&upper.mesh, around)?.max.z >= bounds(&tool.mesh, around)?.max.z - SAME {
        return Err(Error::refused(NOT_ACROSS));
    }
    let ends = upper.mesh.triangles.iter().zip(&upper.mesh.surfaces).filter(|(_, own)| **own == known.surface);
    let highest = ends.flat_map(|(t, _)| t).map(|i| around.local(upper.mesh.points[*i as usize]).z);
    if highest.fold(f64::INFINITY, f64::min) <= mouth + SAME {
        return Err(Error::refused("the face at which the hole ends cuts into the mouth of the hole"));
    }
    Ok(upper)
}

/// Some triangles of a mesh as a surface body.
fn sheet_of(mesh: &Mesh, triangles: &[u32]) -> Body {
    let mut numbers = vec![u32::MAX; mesh.points.len()];
    let mut own = Mesh::default();
    for &t in triangles {
        let corners = mesh.triangles[t as usize].map(|old| {
            if numbers[old as usize] == u32::MAX {
                numbers[old as usize] = own.points.len() as u32;
                own.points.push(mesh.points[old as usize]);
            }
            numbers[old as usize]
        });
        own.triangles.push(corners);
        own.surfaces.push(mesh.surfaces[t as usize]);
    }
    Body { mesh: own, solid: false }
}

/// The solid that a drill leaves empty: for a hole with a depth of its own, with its place at the origin of `around` and
/// z along the drill. Joined to nothing and cut from nothing; it shows the shape, and serves for a screw in its hole.
/// Refused for the depths that depend on a body.
pub fn drill(shapes: &mut Shapes, place: &Axis, hole: &Hole) -> Result<Body> {
    let (Depth::Shoulder(end) | Depth::Tip(end)) = hole.depth else {
        return Err(Error::refused("without a body only a hole to a depth has a shape"));
    };
    let around = Frame::around(place.origin, place.direction).filter(|_| near(place.origin));
    let around = around.ok_or_else(|| Error::argument("a hole needs a place and a direction"))?;
    turned(shapes, &around, &[outline(hole, end)?], None, true)
}

/// The direction of length 1 against a normal; used by the functions that find places.
fn into(normal: Vec3) -> Result<Vec3> {
    normal.unit().map(|n| -n).ok_or_else(|| Error::broken("a face without a normal"))
}
