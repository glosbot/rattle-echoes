// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What bevels and roundings do alike once their cross-sections are known.

use super::ball::Rest;
use super::corner::{Corners, Stop};
use super::crumbs::swept;
use super::cut::Cut;
use super::ends::meets;
use super::path::Path;
use super::settle::{Known, claim, settle};
use super::skin::Skin;
use super::strips::straightened;
use super::tips::AIR;
use super::tool::closed;
use super::weld::welded;
use super::wide::Spare;
use super::work::Work;
use super::{SAME, missing, smooth};
use body::{Body, Border, Mesh, Shapes, Topology, by_tools, by_tools_near, counts_on};
use geom::{Curve, Frame, Segment, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::TAU;

/// The nearness of `cut` and `join`, and a hair more: with a nearness of its own they do not look for exact borders where
/// surfaces cross at a flat angle. For steps with an arc that ends at a face: looking for the borders again beside the
/// contact there has drawn the end of a rounding 0.0026 mm off, and the tool has them already. All other steps need the
/// search: without it triangles of a ring stay that lie on no surface.
const NEAR: f64 = 1.000001 * body::solid::TOLERANCE;

/// Cuts all tools of a step away at outer edges and joins them at inner ones, first the inner ones. `tips` are further
/// tools, each with whether it stands at an outer corner, and `rests` are the balls in corners of three. Chosen: where
/// tools overlap, their work simply adds up; not compared with Fusion. The result also says whether
/// something was spared that stood in the way of a rounding.
pub(crate) fn run(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    cuts: &[Cut],
    corners: &Corners,
    tips: Vec<(bool, Mesh)>,
    rests: &[Rest],
) -> Result<(Body, bool)> {
    counts_on(shapes, body)?;
    let mut known = joints(shapes, cuts, corners)?;
    let at = |place, ball, face: u32| Known { place, surfaces: [ball, topology.faces[face as usize].surface] };
    for rest in rests {
        known.extend((0..3).map(|k| at(rest.touches[k], rest.surface, rest.faces[k])));
    }
    for dome in &corners.domes {
        known.extend(dome.touches().map(|touch| at(touch.place, dome.surface, touch.face)));
    }
    for rest in rests {
        borders(shapes, cuts, rest)?;
    }
    for dome in &corners.domes {
        for (k, (number, _)) in dome.ends.iter().enumerate() {
            store(shapes, [dome.surface, cuts[*number].surface], arc(dome.centre, dome.radius, dome.ends_of_arc(k))?);
        }
    }
    for soft in &corners.softs {
        for (beside, curve) in soft.borders(topology, cuts) {
            store(shapes, [soft.surface, beside], curve);
        }
    }
    for cut in cuts {
        contacts(shapes, topology, cut);
    }
    // The sides of a tool that stand in the air have a surface that no other body knows, so that nothing of them can
    // stay in the result unnoticed.
    let mut own = shapes.clone();
    let air = own.surfaces.len() as u32;
    own.surfaces.push(Surface::Plane { frame: Frame::WORLD });
    let straight = straightened(&own, body, topology, cuts);
    let (body, topology) = straight.as_ref().map_or((body, topology), |(body, topology)| (body, topology));
    let clear =
        corners.domes.iter().flat_map(|dome| dome.ends.iter().map(|(number, _)| cuts[*number].site.edge)).collect();
    let skin = Skin::new(&own, body, topology);
    let work = Work { shapes: &own, body, topology, cuts, skin, air, walls: &corners.walls, clear };
    let mut tools = Vec::new();
    // What can never be made counts more than what only this program cannot do: then the caller knows that another size
    // helps.
    let mut unwritten = None;
    let mut waiting = Vec::new();
    // The edge of each tool that is still as it was made
    let mut whole = Vec::new();
    for (number, (cut, stops)) in cuts.iter().zip(&corners.stops).enumerate() {
        // Nothing is left between two balls that rest at the same place.
        if matches!(stops, [Stop::At(one), Stop::At(other)] if (one - other).abs() < SAME) {
            continue;
        }
        match work.tool(cut, *stops) {
            Ok((tool, spared)) => {
                waiting.extend((0..2).filter(|side| spared[*side]).map(|side| (cut, side, tools.len())));
                if !spared[0] && !spared[1] {
                    whole.resize(tools.len(), None);
                    whole.push(Some(number));
                }
                tools.push((cut.site.outer, tool));
            }
            Err(error) if error.fault.lacks_answer() => unwritten = unwritten.or(Some(error)),
            Err(error) => return Err(error),
        }
    }
    if let Some(error) = unwritten {
        return Err(error);
    }
    let edges = tools.len();
    for ends in &corners.pairs {
        let [one, other] = [0, 1].map(|k| work.beyond(cuts, ends[k], ends[1 - k]));
        tools.push((cuts[ends[0].0].site.outer, by_tools(&own, body::Work::Intersect, &[&one?, &other?])?));
    }
    for (outer, mut mesh) in tips {
        mesh.surfaces.iter_mut().filter(|surface| **surface == AIR).for_each(|surface| *surface = air);
        tools.push((outer, closed(mesh)?));
    }
    for rest in rests {
        tools.push((rest.outer, closed(rest.tool(&work.skin, air)?)?));
    }
    for dome in &corners.domes {
        let between = dome.ends.iter().map(|(number, _)| work.between(&cuts[*number])).collect::<Result<Vec<_>>>()?;
        tools.push((dome.outer, closed(dome.tool(&own, &work.skin, cuts, &between, air)?)?));
    }
    for soft in &corners.softs {
        let steps = cuts[soft.ends[0].0].between.len() + 1;
        tools.push((soft.outer, closed(soft.tool(&work.skin, steps, air)?)?));
    }

    let mut table = own.clone();
    spare(&mut table, &Spare::new(&own, body, topology), &waiting, &mut tools, edges)?;

    whole.resize(tools.len(), None);
    let tools = welded(tools, &whole, corners, air);
    let new: BTreeSet<u32> = (cuts.iter().map(|cut| cut.surface))
        .chain(rests.iter().map(|rest| rest.surface))
        .chain(corners.domes.iter().map(|dome| dome.surface))
        .collect();
    let made = |near: f64| {
        let of = |outer: bool| tools.iter().filter(move |tool| tool.0 == outer).map(|tool| &tool.1);
        let mut result = body.clone();
        if of(false).next().is_some() {
            let all: Vec<&Body> = std::iter::once(body).chain(of(false)).collect();
            result = by_tools_near(&table, body::Work::Join, &all, near)?;
        }
        let all: Vec<&Body> = std::iter::once(&result).chain(of(true)).collect();
        result = by_tools_near(&table, body::Work::Cut, &all, near)?;
        if result.mesh.surfaces.iter().any(|surface| *surface >= air) {
            return Err(Error::broken(
                "bevel or rounding: a side of a tool that stands in the air is part of the result",
            ));
        }
        settle(&mut result.mesh, &known);
        claim(&mut result.mesh, &own.surfaces, &new);
        result.mesh.check().map_err(|why| Error::broken(format!("bevel or rounding: {why}")))?;
        let result = swept(&own, result);
        lies(&own, cuts, &result)?;
        Ok(result)
    };
    let exact = body::solid::TOLERANCE;
    let result = if cuts.iter().zip(&corners.stops).any(ends_an_arc) {
        // The borders of the tools do not do where two roundings beside a tiny arc hardly cross
        made(NEAR).or_else(|why| made(exact).map_err(|_| why))?
    } else {
        made(exact)?
    };
    Ok((result, !waiting.is_empty()))
}

/// Do the new faces lie on their surfaces? Where two of them hardly cross and both nearly touch the face above, as over an
/// edge that is too short for the ball, `body` does not find the border between them.
fn lies(shapes: &Shapes, cuts: &[Cut], result: &Body) -> Result<()> {
    /// The corners of a face lie as near to its surface, in millimetres.
    const NEAR: f64 = 1e-3;
    let new: BTreeSet<u32> = cuts.iter().map(|cut| cut.surface).collect();
    for (triangle, number) in result.mesh.triangles.iter().zip(&result.mesh.surfaces) {
        if !new.contains(number) {
            continue;
        }
        let surface = &shapes.surfaces[*number as usize];
        if triangle.iter().any(|p| surface.nearest(result.mesh.points[*p as usize]).distance.abs() > NEAR) {
            return Err(missing(
                "bevels or roundings that hardly cross each other, as over an edge between them that is too short for both",
            ));
        }
    }
    Ok(())
}

/// Takes from all tools what stands in the way of some of them. `waiting` are these: the cut, the side, and the place of
/// its tool. The first `edges` tools are those of the edges.
fn spare(
    table: &mut Shapes,
    spare: &Spare,
    waiting: &[(&Cut, usize, usize)],
    tools: &mut [(bool, Body)],
    edges: usize,
) -> Result<()> {
    let mut pieces = Vec::new();
    for (cut, side, number) in waiting {
        let found = spare.pieces(table, cut, *side, &tools[*number].1)?;
        pieces.extend(found.into_iter().map(|piece| (cut.site.outer, *number, piece)));
    }
    for (number, (outer, tool)) in tools.iter_mut().enumerate() {
        // The tools behind those of the edges stand in their corners and belong to several
        let of = |piece: &&(bool, usize, Body)| piece.0 == *outer && (piece.1 == number || number >= edges);
        let own: Vec<&Body> = pieces.iter().filter(of).map(|piece| &piece.2).collect();
        if !own.is_empty() {
            let all: Vec<&Body> = std::iter::once(&*tool).chain(own).collect();
            *tool = by_tools(table, body::Work::Cut, &all)?;
        }
    }
    for (cut, _, number) in waiting.iter().filter(|(cut, _, _)| !cut.site.outer) {
        tools[*number].1 = spare.at_edge(table, cut, &tools[*number].1)?;
    }
    Ok(())
}

/// Is this the cross-section along an arc that ends at a face, and not where another edge goes on?
fn ends_an_arc((cut, stops): (&Cut, &[Stop; 2])) -> bool {
    let at_a_face = |stop: &Stop| matches!(stop, Stop::Face(_) | Stop::Through(_) | Stop::Wall(_) | Stop::Walls(_));
    matches!(cut.site.path, Path::Circle(_)) && stops.iter().any(at_a_face)
}

/// Surfaces that touch without a crossing have the curve between them stored.
pub(super) fn store(shapes: &mut Shapes, surfaces: [u32; 2], curve: Segment) {
    let [a, b] = surfaces;
    let border = Border { surfaces: [a.min(b), a.max(b)], curve };
    if a != b && !shapes.borders.contains(&border) {
        shapes.borders.push(border);
    }
}

/// Edges that go on into each other: so do their bevels or roundings. Returns the corners between roundings.
fn joints(shapes: &mut Shapes, cuts: &[Cut], corners: &Corners) -> Result<Vec<Known>> {
    let mut known = Vec::new();
    for joint in &corners.joints {
        let [one, other] = joint.ends.map(|(number, _)| &cuts[number]);
        let place = |k: usize, q| {
            let (number, end) = joint.ends[k];
            let site = &cuts[number].site;
            let at = match &joint.stop {
                Stop::Mitre(plane) => meets(&site.path, q, plane, site.ends[end]),
                _ => None,
            };
            site.path.point(at.unwrap_or(site.ends[end]), q)
        };
        let turned = |[a, b]: [Vec3; 2]| if joint.crossed { [b, a] } else { [a, b] };
        let (contacts, others) = (one.contact.map(|q| place(0, q)), turned(other.contact.map(|q| place(1, q))));
        if (0..2).any(|side| (contacts[side] - others[side]).length() > SAME) {
            return Err(missing(
                "bevels or roundings on edges that go on into each other, of different sizes or with a bend at an arc",
            ));
        }
        // An arc whose radius is smaller than the bevel or rounding ends early, and so does its border.
        let (ends, others) = (one.line().map(|q| place(0, q)), turned(other.line().map(|q| place(1, q))));
        let shorter = if (ends[1] - ends[0]).length() < (others[1] - others[0]).length() { ends } else { others };
        if !smooth::alike(one, other) {
            return Err(missing("roundings that meet at an angle, one of them with the bend of its neighbours"));
        }
        let curve = if let Some(profile) = one.smooth {
            Segment { curve: Curve::Spline(profile.spline(|q| place(0, q)).into()), start: 0.0, end: 1.0 }
        } else if let Some(ball) = one.ball {
            let centre = place(0, ball.centre);
            match &joint.stop {
                Stop::Mitre(plane) => slice(centre, one.site.path.frame().z, ball.radius, plane, contacts)?,
                _ => arc(centre, ball.radius, shorter)?,
            }
        } else {
            let [from, to] = shorter;
            let Some(direction) = (to - from).unit() else { continue };
            Segment { curve: Curve::Line { origin: from, direction }, start: 0.0, end: (to - from).length() }
        };
        store(shapes, [one.surface, other.surface], curve);
        if one.ball.is_some() && matches!(joint.stop, Stop::Square) {
            known.extend(contacts.map(|place| Known { place, surfaces: [one.surface, other.surface] }));
        }
    }
    Ok(known)
}

/// The part of a circle between two places on it.
fn arc(centre: Vec3, radius: f64, ends: [Vec3; 2]) -> Result<Segment> {
    let [from, to] = ends.map(|end| end - centre);
    let frame = Frame::new(centre, from.cross(to), from).ok_or_else(|| Error::broken("a rounding has no width"))?;
    let end = to.dot(frame.y).atan2(to.dot(frame.x));
    Ok(Segment { curve: Curve::Circle { frame, radius }, start: 0.0, end })
}

/// The part of the ellipse between two places on it in which a plane cuts a cylinder.
fn slice(centre: Vec3, axis: Vec3, radius: f64, plane: &Frame, ends: [Vec3; 2]) -> Result<Segment> {
    let slope = plane.z.dot(axis);
    let frame = Frame::new(centre, plane.z, axis - plane.z * slope);
    let frame = frame.ok_or_else(|| Error::broken("a mitre stands square to its edge"))?;
    let major = radius / slope.abs();
    let [start, end] = ends.map(|end| {
        let local = frame.local(end);
        (local.y / radius).atan2(local.x / major)
    });
    Ok(Segment { curve: Curve::Ellipse { frame, major, minor: radius }, start, end: angle_near(end, start) })
}

/// Three roundings go on into the ball that rests between them.
fn borders(shapes: &mut Shapes, cuts: &[Cut], rest: &Rest) -> Result<()> {
    for k in 0..3 {
        let curve = arc(rest.centre, rest.radius, [rest.touches[(k + 2) % 3], rest.touches[k]])?;
        store(shapes, [rest.surface, cuts[rest.ends[k].0].surface], curve);
    }
    Ok(())
}

/// A rounding touches both faces beside it.
fn contacts(shapes: &mut Shapes, topology: &Topology, cut: &Cut) {
    if cut.ball.is_none() {
        return;
    }
    let site = &cut.site;
    for side in 0..2 {
        let q = cut.contact[side];
        let frame = site.path.frame();
        let curve = match site.path {
            Path::Line(_) => Segment {
                curve: Curve::Line { origin: site.path.point(0.0, q), direction: frame.z },
                start: site.ends[0],
                end: site.ends[1],
            },
            Path::Circle(_) if q.x < SAME => continue,
            Path::Circle(_) => {
                let frame = Frame { origin: frame.origin + frame.z * q.y, ..*frame };
                let ends = if site.corners.is_none() { [0.0, TAU] } else { site.ends };
                Segment { curve: Curve::Circle { frame, radius: q.x }, start: ends[0], end: ends[1] }
            }
        };
        store(shapes, [cut.surface, topology.faces[site.faces[side] as usize].surface], curve);
    }
}
