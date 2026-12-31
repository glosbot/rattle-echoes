// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::chamfer::edges::{ENDS_FLAT, Found, Tip};
use crate::checks::known;
use crate::round::{resolved, rounded};
use body::{Body, Shapes, Topology};
use num::{Fault, Result};

/// Edges that are rounded together.
#[derive(Clone, Debug, PartialEq)]
pub struct Rounding {
    /// Their numbers in the topology of the body. With a changing radius they follow each other.
    pub edges: Vec<u32>,
    /// How round they become.
    pub radius: Radius,
    /// The rounding bends as much as its neighbours where it meets them, not only in the same direction (G2). It ends
    /// where a ball of this radius touches the faces. Its cross-section is a Bézier curve of degree 5: with the contacts
    /// A and B, the crossing X of the tangents there, L = |X - A| and the bend k of the face at A, a vector with the length
    /// 1/radius, it begins with the points A, A + a (X - A) and A + 2a (X - A) + 5/4 a² L² k, and it ends in the same way
    /// at B. Between faces at the angle w, a = 42 / (81 + √(1024 + 1512 cot²(w/2))): so the bend is largest in the middle
    /// and has no dip there. It reaches a little nearer to the edge than the ball, at a right angle by 0.06 radii in the
    /// middle. Chosen; not compared with Fusion.
    pub smooth: bool,
}

/// The radius of a rounding in millimetres, larger than 0.
#[derive(Clone, Debug, PartialEq)]
pub enum Radius {
    /// The same everywhere.
    Constant(f64),
    /// Places along all edges together, from 0 to 1, each with the radius there. The first is at 0, the last at 1. They
    /// are shares of the length of the edges.
    ///
    /// The edges are given in the order in which they follow each other, and 0 is at the free end of the first one. For
    /// a single edge it is the start of its curve in the topology. For a closed chain it is the corner before the first
    /// edge, and for a full circle the start of its curve. A closed chain needs the same radius at 0 and at 1.
    ///
    /// Between two places the radius goes straight. Between more it follows cubics with the slopes of Fritsch and
    /// Carlson: smooth, and never above or below the places beside them. Beyond the ends of an open chain, where the
    /// rounding goes on to a slanted face, it keeps the slope that it has there.
    ///
    /// At each place the rounding is the arc of a ball with that radius at rest, which touches both faces, in the plane
    /// square to the edge. The surface of a ball that grows while it rolls would lie a little farther out: at a square
    /// edge with the slope m by 0.086 m² r in the middle of the arc. Where the radius grows or shrinks at a joint
    /// between a line and an arc, the rounding has a very slight crease there: with a corner of 3 mm, a radius of 1.5
    /// mm and a slope of 0.05 about 0.4 degrees.
    ///
    /// The whole ball has to fit into the body or beside it, as along ellipses and splines. So on a plate the radius stays
    /// below half of its thickness.
    ///
    /// All of this is chosen and not compared with Fusion ([`chosen`]).
    Along(Vec<(f64, f64)>),
    /// The straight distance between both places that the ball touches, in millimetres. So the round faces look equally
    /// wide at edges with different angles: between flat faces the radius is chord / (2 cos(θ/2)) at an angle θ of the
    /// material.
    ///
    /// Where a face beside the edge bends, or the angle changes along the edge, the radius changes from place to place,
    /// as with `Along`, and all that is said there holds as well. The chord is right to a millionth of itself.
    Chord(f64),
}

/// Rounds edges of a body, all roundings of a step at once. Outer edges lose material and inner ones get some. The new
/// faces are those of a ball that rolls along the edge and touches both faces beside it: cylinders, tori and, where the
/// radius is that of the corner around which it rolls, spheres. Where they touch their neighbours, the borders go into
/// `Shapes::borders`. Two roundings that meet at an angle are cut to each other in a mitre, also when the angle is so
/// slight that `tangent_chain` follows it. Roundings that overlap take away together what each of them takes away
/// alone. Fusion does the same where an edge runs into the round end of a groove. Where only a very short arc is left
/// of that round end, Fusion puts a small free-form face into the corner instead: at two such corners with a radius of
/// 0.3 mm it lies up to 0.07 mm further out and leaves less than 0.0005 mm³ more. Other places are not compared.
///
/// An outer edge may go on as an inner one, where a wall ends beside it and a raised face begins. If both are rounded,
/// each of them ends flat in the side of the raised face, as in Fusion. Where the way turns between an inner and an
/// outer edge, each rounding ends at the third face as if the other one were not there: what the inner one adds is
/// joined, then what the outer one takes away is cut ([`chosen`]).
///
/// Lines and circles lie between faces that are straight across them. The faces beside a line may also bend, if they
/// look the same everywhere along it. An edge that cannot take its radius refuses the whole step. Edges whose two faces
/// go on into each other are left out, unless there are no others; that is chosen and not compared with Fusion. In a
/// corner of three flat faces where three roundings of one radius meet, with `ball` true, the ball leaves a part of a
/// sphere. Where one of the three radii is larger than the two others, that rounding is made first, and the other two
/// run around it along an arc. If these two are different, the radius grows evenly on the arc from one to the other,
/// with a slight crease where the arc begins and ends ([`chosen`]).
///
/// Around an arc whose radius is smaller than its own, on the side where the ball has less room, a rounding follows the
/// arc as far as its axis. Beyond that the roundings beside it meet in a mitre, so the arc cannot be rounded without
/// them ([`chosen`]).
///
/// The faces across the end of an edge cut off its rounding: one flat or round face, or several where one edge ends alone
/// in a corner of more faces, as in the tip of a pyramid. They count as going on beyond their borders.
///
/// Only the named edges are rounded. Where one of them goes on without a rounding or with another radius, the rounding
/// ends flat, square to the edge: an outer one leaves a small wall and an inner one a small front ([`chosen`]).
/// [`tangent_chain`] gives the edges with all that go on from them. Whoever wants a passage between two radii asks for it
/// with [`Radius::Along`]. Along ellipses and splines the whole chain has to have room for the ball, because it is rolled
/// along all of it.
///
/// Where three or more roundings of one radius meet and one ball touches all faces of the corner, the ball rests there
/// and leaves a part of a sphere: also beside cylinders, cones and rings, at the tip of a pyramid, and in corners that
/// are very sharp or wide. With `ball` false corners of three roundings become soft instead ([`fillet_soft`]).
///
/// With [`Rounding::smooth`] the new faces are spline surfaces that have the bend of the faces beside them. Where three
/// of them meet there is a soft corner, tangent to all around it.
///
/// Ellipses and splines, and circles beside a spline surface, are rounded together with what goes on from them. The new
/// faces are spline surfaces that follow the ball to 0.000001 mm. Where a face beside a closed chain ends before the
/// ball has passed, the ball goes on around its edge ([`chosen`]). Where such a face bends more sharply than the ball,
/// the rounding gets a sharp crease; with too little room between two creases it is refused ([`chosen`]). At the ends
/// of an open chain the faces that stand across cut off the rounding, and grow or shrink to it. A face beside the chain
/// may end there before the chain does; then the rounding goes on along its surface, as in Fusion.
///
/// A rounding may be given by its width instead of its radius ([`Radius::Chord`]).
///
/// A radius may change along its edges ([`Radius::Along`]). Such a rounding meets no other one, but its chain may be an
/// outer edge in one part and an inner one in another.
///
/// A rounding may be wider than the faces beside its edge. A bevel or a small step that the ball covers is gone, as if it
/// had never been there. A hole, a pin or a wall beside the edge goes on through the rounding, as if it had been made
/// after it ([`chosen`]).
///
/// Still missing: a ball that runs into another part of the body along ellipses and splines, or over a rounded foot of a
/// pin; three roundings in a corner with ellipses or splines that are not all outer or all inner ones of one radius; one
/// rounding alone up to a corner in which outer and inner edges meet across it, or up to a spline
/// surface; two roundings in a corner of more than three faces, or all of them if no ball touches all faces; a corner
/// of three roundings with two equal radii and a smaller one, or with different radii beside a round face; a radius
/// that changes and meets another rounding, runs around a corner with less room than its ball, or along edges that meet
/// at an angle; `Rounding::smooth` with a changing radius, along ellipses and splines, or as far as the axis of an arc;
/// different radii along ellipses and splines that go on into each other; an inner and an outer edge that go on into
/// each other beside a face that only touches the raised part, or where the edge itself loses its angle.
pub fn fillet(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    ball: bool,
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    let roundings = resolved(shapes, topology, roundings)?;
    if let Some(made) = rounded(shapes, body, topology, &roundings, tip(ball))? {
        return Ok(made);
    }
    crate::chamfer::edges::round(shapes, body, topology, &roundings, tip(ball), &mut Found::default())
}

fn tip(ball: bool) -> Tip<'static> {
    if ball { Tip::Ball } else { Tip::Soft(&[]) }
}

/// How far from its corner a soft corner begins on one of the edges that meet there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setback {
    /// The number of the edge in the topology of the body.
    pub edge: u32,
    /// The number of the corner there. Each end of an edge may have a distance of its own.
    pub corner: u32,
    /// From the corner along the edge, in millimetres. It is larger than the distance at which the lines of contact of
    /// the roundings beside this one cross it, by at least a twentieth of the radius.
    pub distance: f64,
}

/// [`fillet`] with soft corners: where three roundings meet at three straight edges between flat faces, a patch takes
/// the place of the ball. It has the tangent planes of the three roundings and of the three faces all along its border,
/// and the three radii may differ. On each edge it begins at a distance from the corner, the setback. Without one in
/// `setbacks` that is where the last line of contact of the other two roundings crosses this one, and one radius of this
/// rounding more.
///
/// On each face the patch ends in a curve of degree 5 between the two lines of contact, whose inner points lie at 2/5 and
/// 4/5 of the way to their crossing. Of all patches of its kind it is the one that bends least (the least integral of
/// the squares of its second derivatives over its parameters). It takes a little more off than the ball in the
/// middle of the corner. All of this is chosen and not compared with Fusion.
///
/// Refused: a setback that is too short for the roundings beside it, or that leaves nothing of the edge; a patch larger
/// than a face. Missing: soft corners beside round faces, of more than three faces, or between outer and inner edges.
pub fn fillet_soft(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    setbacks: &[Setback],
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    let roundings = resolved(shapes, topology, roundings)?;
    crate::chamfer::edges::round(shapes, body, topology, &roundings, Tip::Soft(setbacks), &mut Found::default())
}

/// [`fillet`] and the rules that [`chosen`] tells, also of roundings that are refused. Along splines both roll the ball,
/// and that is a large part of the work; here it is done once.
pub fn fillet_and_rules(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    roundings: &[Rounding],
    ball: bool,
) -> (Result<Body>, Vec<&'static str>) {
    if let Err(error) = known(shapes, Some(body), Some(topology)) {
        return (Err(error), Vec::new());
    }
    let mut found = Found::default();
    let roundings = &match resolved(shapes, topology, roundings) {
        Ok(roundings) => roundings,
        Err(error) => return (Err(error), Vec::new()),
    };
    match rounded(shapes, body, topology, roundings, tip(ball)) {
        Ok(None) => {}
        Ok(Some(made)) => {
            return (Ok(made), chosen(shapes, topology, roundings).unwrap_or_default());
        }
        Err(error) => return (Err(error), Vec::new()),
    }
    let made = crate::chamfer::edges::round(shapes, body, topology, roundings, tip(ball), &mut found);
    let rules = || rules(shapes, topology, roundings, found);
    match made {
        Ok(body) => match rules() {
            Ok(rules) => (Ok(body), rules),
            Err(error) => (Err(error), Vec::new()),
        },
        // The refusal itself counts, also where the rules cannot be told because of it
        Err(error) if error.fault == Fault::Refused => (Err(error), rules().unwrap_or_default()),
        Err(error) => (Err(error), Vec::new()),
    }
}

/// The rules that these roundings need and that are chosen, not compared with Fusion: one sentence for each. It also says
/// so for roundings that are refused because of such a rule.
pub fn chosen(shapes: &Shapes, topology: &Topology, roundings: &[Rounding]) -> Result<Vec<&'static str>> {
    known(shapes, None, Some(topology))?;
    let roundings = resolved(shapes, topology, roundings)?;
    rules(shapes, topology, &roundings, Found::default())
}

fn rules(shapes: &Shapes, topology: &Topology, roundings: &[Rounding], found: Found) -> Result<Vec<&'static str>> {
    let mut rules = crate::chamfer::edges::chosen(shapes, topology, roundings, found)?;
    let edges: Vec<u32> = roundings.iter().flat_map(|rounding| &rounding.edges).copied().collect();
    if !rules.contains(&ENDS_FLAT) && tangent_chain(shapes, topology, &edges)?.len() > edges.len() {
        rules.push(ENDS_FLAT);
    }
    Ok(rules)
}

/// The edges with everything that goes on from them without a corner, each once: first the given ones, then what
/// follows them.
pub fn tangent_chain(shapes: &Shapes, topology: &Topology, edges: &[u32]) -> Result<Vec<u32>> {
    known(shapes, None, Some(topology))?;
    crate::chamfer::edges::chain(shapes, topology, edges)
}

/// The chain of one edge in the order in which its edges hang together. An open one begins at one of its ends, a closed
/// one with a neighbour of the edge, which is then the second.
pub fn tangent_run(shapes: &Shapes, topology: &Topology, edge: u32) -> Result<Vec<u32>> {
    known(shapes, None, Some(topology))?;
    crate::chamfer::edges::run(shapes, topology, edge)
}
