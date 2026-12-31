// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines and flat reliefs raised from a face or sunk into it, flat or bent with it.

use super::image::{Deformed, place};
use super::wrap::{Laid, laid, wrapped};
use super::{graft, root};
use crate::checks::known;
use crate::extrude::{Extrude, extrude};
use crate::lettering::{Relief, Seat};
use body::measure::{Place, Tree};
use body::{Body, Face, Mesh, Shapes, Topology, cut, join, topology};
use geom::{DISTANCE, Frame, Surface};
use num::{Error, Result, Vec3};
use sketch::Area;
use std::f64::consts::FRAC_PI_2;

/// The lowest height, in millimetres: below it the two faces of a letter could not be told apart.
const LOWEST: f64 = 1e-5;
/// How far the tool reaches through the face, in millimetres: into the body under something raised, out of it over
/// something sunk. The facets of the face and of the tool, up to 0.002 mm off, need some room. A wall thinner than this
/// cannot carry something raised.
const ROOT: f64 = 0.02;
/// A relief that reaches no further than this through the plane it stands on ends in it, in millimetres.
const LEVEL: f64 = 1e-6;
/// So far, in millimetres, a place may lie beside the facets of the face and still be on it.
const SLACK: f64 = 4.0 * DISTANCE;
/// The longest way between two places that are looked for on the face, as a share of the size of the stamp.
const LOOK: f64 = 0.02;
/// The borders of the face are looked at in so many places for each edge.
const LOOKS: u32 = 200;

/// What is pressed onto a face.
#[derive(Clone, Copy, Debug)]
pub enum Stamp<'a> {
    /// Outlines with one height.
    Areas {
        /// They lie in the plane z = 0, as sketches and letters do.
        areas: &'a [Area],
        /// How far they stand out of the face or go into it, above 0, in millimetres.
        height: f64,
        /// How much the walls lean, in radians below a quarter turn; 0 is square to the face. Above 0 the raised part gets
        /// narrower outwards and the sunk one narrower inwards, as a mould needs it. The outline keeps its size in the
        /// face.
        slope: f64,
    },
    /// A relief: a solid beside the plane z = 0. What is raised stands on the plane, z shows out of the body; what is sunk
    /// is the material to take away and hangs below the plane, from z = 0 downwards.
    Solid(&'a Body),
}

/// A stamp on a face.
#[derive(Clone, Copy, Debug)]
pub struct Emboss<'a> {
    /// The number of the face in `body::topology`. It may be flat, round or free.
    pub face: u32,
    /// Where the origin of the stamp lands, and where its x leads from there.
    pub seat: Seat,
    /// What is pressed onto the face.
    pub stamp: Stamp<'a>,
    /// Raised from the face, or cut into it.
    pub relief: Relief,
}

/// The body with a stamp raised from one of its faces or sunk into it. [`wrap`](super::wrap()) says how the stamp follows
/// the face: on a flat face not at all, around a cylinder and a cone without stretching, on a free face with true lengths
/// and directions seen from the seat. Its top lies everywhere at its height beside the face. Faces that are not exact lie
/// at most `within` millimetres (from 1e-7 to 0.01) beside the exact shape.
///
/// Refused: a stamp that does not lie on the face with all of its area, one that would overlap itself, a height with which
/// the walls run into each other, and everything that `wrap` refuses.
pub fn emboss(shapes: &mut Shapes, body: &Body, step: &Emboss, within: f64) -> Result<Deformed> {
    known(shapes, Some(body), None)?;
    if !body.solid || body.mesh.triangles.is_empty() {
        return Err(Error::refused("an emboss needs a solid body"));
    }
    let parts = topology(shapes, body)?;
    let face = parts.faces.get(step.face as usize);
    let face = face.ok_or_else(|| Error::refused("the body has no face with this number"))?;
    let surface = shapes.surfaces.get(face.surface as usize);
    let surface = surface.ok_or_else(|| Error::argument("the body belongs to another table of surfaces"))?.clone();
    if let (Stamp::Solid(relief), false) = (step.stamp, matches!(surface, Surface::Plane { .. }))
        && let Some(new) = sewn(shapes, body, &parts, step, relief, within)?
    {
        return Ok(new);
    }
    let flat = match step.stamp {
        Stamp::Areas { areas, height, slope } => raised(shapes, areas, height, slope, step.relief)?,
        Stamp::Solid(relief) => vec![rooted(shapes, relief, step.relief)?],
    };
    let ground = Ground::new(shapes, body, &parts, face)?;
    let mut gap = 0.0f64;
    let mut tools = Vec::with_capacity(flat.len());
    for flat in &flat {
        let laid = laid(&surface, face.reversed, flat, &step.seat, within)?;
        let tool = wrapped(shapes, flat, &laid, within)?;
        ground.carries(&laid, flat, &tool.body)?;
        gap = gap.max(tool.gap);
        tools.push(tool.body);
    }
    let tools: Vec<&Body> = tools.iter().collect();
    let body = match step.relief {
        Relief::Raised => join(shapes, &[&[body], &tools[..]].concat())?,
        Relief::Cut => cut(shapes, body, &tools)?,
    };
    Ok(Deformed { body, gap })
}

/// The body with a relief that ends flat in the plane z = 0, sewn onto a curved face. `None` when the relief reaches
/// through the plane or meets more of the body than the face.
fn sewn(
    shapes: &mut Shapes,
    body: &Body,
    parts: &Topology,
    step: &Emboss,
    relief: &Body,
    within: f64,
) -> Result<Option<Deformed>> {
    let up = if step.relief == Relief::Raised { 1.0 } else { -1.0 };
    let heights = relief.mesh.points.iter().map(|p| p.z * up);
    let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
    if !relief.solid || low.abs() > LEVEL || high < ROOT {
        return Ok(None);
    }
    let face = &parts.faces[step.face as usize];
    let surface = shapes.surfaces[face.surface as usize].clone();
    let laid = laid(&surface, face.reversed, relief, &step.seat, within)?;
    let tool = wrapped(shapes, relief, &laid, within)?;
    Ground::new(shapes, body, parts, face)?.carries(&laid, relief, &tool.body)?;
    let new = graft::grafted(shapes, parts, step.face, &tool.body, step.relief == Relief::Cut)?;
    Ok(new.map(|body| Deformed { body, gap: tool.gap }))
}

/// The flat solids of outlines, with their roots.
fn raised(shapes: &mut Shapes, areas: &[Area], height: f64, slope: f64, relief: Relief) -> Result<Vec<Body>> {
    if !(height >= LOWEST && height.is_finite()) {
        return Err(Error::refused(format!("an emboss needs a height of at least {LOWEST} mm, not {height}")));
    }
    if !(slope.is_finite() && slope.abs() < FRAC_PI_2) {
        return Err(Error::refused(format!("walls cannot lean by {slope} radians")));
    }
    if areas.is_empty() || areas.iter().any(|area| area.borders.is_empty()) {
        return Err(Error::refused("there is nothing to raise: an area is missing or has no border"));
    }
    let step = |area: &Area| {
        let (start, end, taper) = match relief {
            Relief::Raised => (-ROOT, height, [slope, -slope]),
            Relief::Cut => (-height, ROOT, [-slope, slope]),
        };
        if area.place != Frame::WORLD {
            return Err(Error::refused("what is raised from a face has to lie in the plane z = 0"));
        }
        extrude(shapes, &Extrude { place: area.place, borders: &area.borders, start, end, taper, solid: true })
    };
    areas.iter().map(step).collect()
}

/// A relief with its flat side drawn out through the plane z = 0.
fn rooted(shapes: &mut Shapes, relief: &Body, way: Relief) -> Result<Body> {
    if !relief.solid || relief.mesh.triangles.is_empty() {
        return Err(Error::refused("a relief has to be a solid"));
    }
    let up = if way == Relief::Raised { 1.0 } else { -1.0 };
    let heights = relief.mesh.points.iter().map(|p| p.z * up);
    let (low, high) = heights.fold((f64::MAX, f64::MIN), |(low, high), z| (low.min(z), high.max(z)));
    if high < LOWEST {
        let side = if way == Relief::Raised { "above" } else { "below" };
        return Err(Error::refused(format!("nothing of the relief lies {side} the plane z = 0")));
    }
    if low <= -ROOT {
        return Ok(relief.clone());
    }
    if low < -LEVEL {
        return Err(Error::refused(format!(
            "the relief reaches {} mm through the plane z = 0: it has to end in the plane, or reach {ROOT} mm through it",
            -low
        )));
    }
    root::rooted(shapes, relief, Vec3::Z * up, ROOT)?.ok_or_else(|| {
        Error::refused(
            "the relief neither has a flat side in the plane z = 0 nor reaches 0.02 mm through it, so nothing would hold it",
        )
    })
}

/// The face that has to carry the stamp.
struct Ground {
    tree: Tree,
    /// Places along its borders.
    rims: Vec<Vec3>,
}

impl Ground {
    fn new(shapes: &Shapes, body: &Body, parts: &Topology, face: &Face) -> Result<Ground> {
        debug_assert!((face.surface as usize) < shapes.surfaces.len());
        let triangles: Vec<[u32; 3]> = face.triangles.iter().map(|t| body.mesh.triangles[*t as usize]).collect();
        let mesh = Mesh { points: body.mesh.points.clone(), surfaces: vec![face.surface; triangles.len()], triangles };
        let mut rims = Vec::new();
        for (edge, _) in face.loops.iter().flat_map(|border| &border.edges) {
            let curve = &parts.edges[*edge as usize].curve;
            let step = |i: u32| curve.start + (curve.end - curve.start) * f64::from(i) / f64::from(LOOKS);
            rims.extend((0..LOOKS).map(|i| curve.curve.point(step(i))));
        }
        Ok(Ground { tree: Tree::new(&mesh)?, rims })
    }

    /// Refuses a stamp that reaches over a border of the face, or lies on a hole in it.
    fn carries(&self, laid: &Laid, flat: &Body, tool: &Body) -> Result<()> {
        let over = |p: Vec3| {
            Error::refused(format!("the stamp does not lie on the face with all of its area: see {}", place(p)))
        };
        let inside = Tree::new(&tool.mesh)?;
        if let Some(rim) = self.rims.iter().find(|p| inside.place(**p, SLACK) == Some(Place::Inside)) {
            return Err(over(*rim));
        }
        // The widest cross-section can lie at any height, so all of the skin is thrown onto the plane
        let size = flat.mesh.points.iter().map(|p| p.x.hypot(p.y)).fold(0.0, f64::max);
        let step = (LOOK * size).max(SLACK);
        let mut waiting: Vec<[Vec3; 3]> =
            flat.mesh.triangles.iter().map(|t| t.map(|i| flat.mesh.points[i as usize])).collect();
        while let Some([a, b, c]) = waiting.pop() {
            let level = |p: Vec3, q: Vec3| (p.x - q.x).hypot(p.y - q.y);
            let sides = [level(a, b), level(b, c), level(c, a)];
            let longest = sides.into_iter().fold(0.0, f64::max);
            if longest > step {
                // Halved across its longest side
                let [a, b, c] = if sides[0] == longest {
                    [a, b, c]
                } else if sides[1] == longest {
                    [b, c, a]
                } else {
                    [c, a, b]
                };
                let middle = (a + b) * 0.5;
                waiting.extend([[a, middle, c], [middle, b, c]]);
                continue;
            }
            let there = (a + b + c) / 3.0;
            let (foot, _) = laid.foot(there.x, there.y)?;
            if self.tree.nearest_within(foot, SLACK).is_none() {
                return Err(over(foot));
            }
        }
        Ok(())
    }
}
