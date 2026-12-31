// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces, edges and measures of a body, on its exact surfaces.

use crate::measure::{Amount, Borders, Bounds, Net, SAME, base, borders, bounds, enclosed, sheets};
use crate::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Result, Vec3};

/// The faces, edges and corners of a body, in an order that depends on the body alone.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Topology {
    /// The faces, in the order of their first triangles.
    pub faces: Vec<Face>,
    /// The edges between them, and the free borders of a surface body.
    pub edges: Vec<Edge>,
    /// The points where edges end.
    pub corners: Vec<Vec3>,
}

/// Triangles of one surface that hang together.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// Its number in `Shapes`.
    pub surface: u32,
    /// The outside of the body lies against the normal of the surface.
    pub reversed: bool,
    /// The numbers of its triangles in the mesh, in rising order.
    pub triangles: Vec<u32>,
    /// Its borders, the outer ones first. A whole sphere or torus has none.
    pub loops: Vec<Loop>,
    /// The area of the exact surface inside of the exact edges, in mm².
    pub area: f64,
    /// The centre of that area. On a curved face it does not lie on the surface.
    pub centre: Vec3,
}

/// One closed border of a face. Seen from outside the body, the face lies on the left of the way around it.
#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    /// Not the border of a hole. A face that runs once around a cylinder, a cone or a torus has two outer loops.
    pub outer: bool,
    /// Its edges in walking order, as numbers in `Topology::edges`, each with "walked from its end to its start".
    pub edges: Vec<(u32, bool)>,
}

/// Where two faces meet, or the free border of a surface body.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// The exact curve: a line, circle or ellipse where it is one, otherwise a spline through places on both surfaces.
    pub curve: Segment,
    /// The numbers of its faces: one at a free border, otherwise two.
    pub faces: Vec<u32>,
    /// Its start and its end, as numbers in `corners`. None for a closed edge without a corner.
    pub corners: Option<[u32; 2]>,
    /// The length of the curve, in millimetres.
    pub length: f64,
}

/// Size and place of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    /// In mm³; 0 for a surface body.
    pub volume: f64,
    /// Of all faces, in mm².
    pub area: f64,
    /// Centre of the volume, or of the area for a surface body.
    pub centre: Vec3,
    /// The corner of its box with the smallest x, y and z.
    pub low: Vec3,
    /// The corner of its box with the largest x, y and z.
    pub high: Vec3,
}

/// The faces, edges and corners. Lengths and areas are those of the exact surfaces and curves, not of the facets: right
/// to about a millionth where the facets are as fine as they should be. An empty body has none of them.
///
/// An edge has two faces, never more. Where a solid touches itself along a line, or two solids of one body touch each other
/// there, four faces meet: that line is two edges, one for each pair of faces, or none where each of the walls runs smoothly
/// through it. A face that something else touches along a line stays whole.
///
/// A body whose facets lie more than 0.01 mm beside their surface is `broken`, and so is a solid with a free border.
pub fn topology(shapes: &Shapes, body: &Body) -> Result<Topology> {
    if body.mesh.triangles.is_empty() {
        return Ok(Topology::default());
    }
    Ok(work_out(shapes, body)?.topology)
}

/// As `topology`, and the numbers of its edges whose curves are `astray`: for whoever writes these curves down. It takes
/// no longer than `topology` alone.
pub fn topology_and_astray(shapes: &Shapes, body: &Body) -> Result<(Topology, Vec<u32>)> {
    if body.mesh.triangles.is_empty() {
        return Ok((Topology::default(), Vec::new()));
    }
    let Work { topology, lengths, .. } = work_out(shapes, body)?;
    let edges = (0..).zip(topology.edges.iter().zip(lengths));
    let astray = edges.filter(|(_, (edge, range))| !agrees(&edge.curve, *range)).map(|(number, _)| number).collect();
    Ok((topology, astray))
}

/// Volume, area and centre are those of the exact surfaces, not of the facets. The box is the facets' own: it can be
/// 0.002 mm too small. An empty body has no centre and no box, so it is refused. `broken` as for `topology`.
pub fn measure(shapes: &Shapes, body: &Body) -> Result<Measure> {
    let Work { area, missing, .. } = work_out(shapes, body)?;
    sum_up(body, area, missing)
}

/// Both `topology` and `measure`, for whoever needs both: nearly all the work is the same. A body can have faces and
/// still no measure, as an empty one does.
pub fn examine(shapes: &Shapes, body: &Body) -> Result<(Topology, Result<Measure>)> {
    if body.mesh.triangles.is_empty() {
        return Ok((Topology::default(), measure(shapes, body)));
    }
    let Work { topology, area, missing, .. } = work_out(shapes, body)?;
    Ok((topology, sum_up(body, area, missing)))
}

/// The measure of a body, given the area of its faces and the volume between its facets and the surfaces.
fn sum_up(body: &Body, area: Amount, missing: Amount) -> Result<Measure> {
    let base = base(&body.mesh);
    let Bounds { min: low, max: high } = bounds(&body.mesh, &Frame::WORLD)?;
    let mut whole = area;
    if body.solid {
        let inner = enclosed(&body.mesh)?;
        whole = missing;
        whole.put(inner.volume, inner.centre);
    }
    if whole.size <= 0.0 {
        return Err(Error::broken("the body has no size"));
    }
    let volume = if body.solid { whole.size } else { 0.0 };
    Ok(Measure { volume, area: area.size, centre: base + whole.moment / whole.size, low, high })
}

/// The exact curves that are shorter or longer than the line of their edge in the mesh allows. They take another way than
/// the mesh, and what is made from them, as a STEP file, is wrong there. Lengths, areas and volumes are not: they come from
/// the places of the mesh points on the curves. A sound body has none. `broken` as for `topology`.
pub fn astray(shapes: &Shapes, body: &Body) -> Result<Vec<Segment>> {
    let net = Net::new(shapes, body)?;
    // Which way the faces look changes only the areas beside the edges
    let found = borders(&net, &vec![false; net.first.len()], base(&body.mesh))?;
    let edges = found.edges.into_iter().zip(found.lengths);
    Ok(edges.filter(|(edge, range)| !agrees(&edge.curve, *range)).map(|(edge, _)| edge.curve).collect())
}

/// Whether a curve is as long as the line of its edge in the mesh allows.
fn agrees(curve: &Segment, [least, most]: [f64; 2]) -> bool {
    (least..=most).contains(&curve.length())
}

/// For every edge of the topology of a body the points of its mesh along that edge, from its start to its end; a closed one
/// ends with the first again. `None` when `shapes` has got borders since then with which the edges are other ones.
/// On spline surfaces a second search can end at other last digits, and then the answer is `None` too. `broken` as for
/// `topology`.
pub fn lines(shapes: &Shapes, body: &Body, topology: &Topology) -> Result<Option<Vec<Vec<u32>>>> {
    let net = Net::new(shapes, body)?;
    let found = again(&net, topology)?;
    Ok((found.edges == topology.edges).then_some(found.lines))
}

fn again(net: &Net, topology: &Topology) -> Result<Borders> {
    let reversed: Vec<bool> = topology.faces.iter().map(|face| face.reversed).collect();
    if reversed.len() != net.first.len() {
        return Err(Error::argument("these are the faces of another body"));
    }
    borders(net, &reversed, base(net.mesh))
}

/// As `lines`, but the last digits of the edges may be other ones, as on spline surfaces.
pub(crate) fn lines_near(net: &Net, topology: &Topology) -> Result<Option<Vec<Vec<u32>>>> {
    let found = again(net, topology)?;
    if found.edges.len() != topology.edges.len() {
        return Ok(None);
    }
    let mut left: Vec<Option<Vec<u32>>> = found.lines.into_iter().map(Some).collect();
    let mut lines = Vec::with_capacity(left.len());
    for (at, edge) in topology.edges.iter().enumerate() {
        let is_it = |&i: &usize| left[i].is_some() && is_same(&found.edges[i], edge);
        let Some(i) = [at].into_iter().chain(0..left.len()).find(is_it) else {
            return Ok(None);
        };
        lines.extend(left[i].take());
    }
    Ok(Some(lines))
}

/// Whether two searches have found the same edge. On a spline surface a search begins where the last one ended, so the
/// last digits depend on what was asked before, and with them which border of a tube counts as its outer one and comes
/// first.
fn is_same(one: &Edge, other: &Edge) -> bool {
    let is_near = |a: Vec3, b: Vec3| (a - b).length() < SAME;
    one.faces == other.faces
        && one.corners.is_some() == other.corners.is_some()
        && (one.length - other.length).abs() < SAME
        && is_near(one.curve.start_point(), other.curve.start_point())
        && is_near(one.curve.end_point(), other.curve.end_point())
}

/// What is found out about a body at once.
struct Work {
    topology: Topology,
    /// Of all faces together.
    area: Amount,
    /// The volume between the facets and the surfaces outside of them.
    missing: Amount,
    /// The least and the greatest length that the curve of each edge can have.
    lengths: Vec<[f64; 2]>,
}

fn work_out(shapes: &Shapes, body: &Body) -> Result<Work> {
    let net = Net::new(shapes, body)?;
    let base = base(&body.mesh);
    let mut sheets = sheets(&net, base)?;
    let mut reversed: Vec<bool> = sheets.iter().map(|sheet| sheet.facing < 0.0).collect();
    let mut found = borders(&net, &reversed, base)?;
    // The facets of a strip that is narrower than they lie beside its edges can look back. Then the exact edges enclose
    // less than nothing, and the face looks the other way.
    let is_turned = |face: usize| sheets[face].area.size + found.strips[face].size < 0.0;
    let turned: Vec<usize> = (0..sheets.len()).filter(|&face| is_turned(face)).collect();
    if !turned.is_empty() {
        for face in turned {
            reversed[face] = !reversed[face];
            sheets[face].turn();
        }
        found = borders(&net, &reversed, base)?;
    }
    let (mut area, mut missing) = (Amount::default(), found.wedges);
    let mut faces = Vec::with_capacity(net.first.len());
    for (face, (sheet, loops)) in sheets.into_iter().zip(found.loops).enumerate() {
        let mut own = sheet.area;
        own.add(&found.strips[face]);
        area.add(&own);
        // Where the facets lie outside of the surface, they enclose too much.
        missing.add(&Amount { size: -sheet.above.size, moment: -sheet.above.moment });
        faces.push(Face {
            surface: net.number(face as u32),
            reversed: reversed[face],
            triangles: sheet.triangles,
            loops,
            area: own.size,
            centre: base + if own.size > 0.0 { own.moment / own.size } else { Vec3::ZERO },
        });
    }
    let topology = Topology { faces, edges: found.edges, corners: found.corners };
    Ok(Work { topology, area, missing, lengths: found.lengths })
}
