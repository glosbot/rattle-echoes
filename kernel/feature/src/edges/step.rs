// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What bevels and roundings do alike once their cross-sections are known.

use super::ball::Rest;
use super::corner::{Corners, Stop};
use super::cut::Cut;
use super::ends::meets;
use super::path::Path;
use super::skin::Skin;
use super::strips::straightened;
use super::tool::closed;
use super::work::Work;
use super::{SAME, missing};
use body::{Body, Border, Mesh, Shapes, Topology};
use geom::{Curve, Frame, Segment, Surface, angle_near};
use num::{Error, Result, Vec3};
use std::f64::consts::TAU;

/// Cuts all tools of a step away at outer edges and joins them at inner ones, first the inner ones. `tips` are further
/// tools, each with whether it stands at an outer corner, and `rests` are the balls in corners of three. Chosen: where
/// tools overlap, their work simply adds up; not compared with Fusion.
pub(crate) fn run(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    cuts: &[Cut],
    corners: &Corners,
    tips: Vec<(bool, Mesh)>,
    rests: &[Rest],
) -> Result<Body> {
    joints(shapes, cuts, corners)?;
    for rest in rests {
        borders(shapes, cuts, rest)?;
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
    let work = Work { shapes: &own, body, topology, cuts, skin: Skin::new(&own, body, topology), air };
    let mut tools = Vec::new();
    // What can never be made counts more than what only this program cannot do: then the caller knows that another size
    // helps.
    let mut unwritten = None;
    for (cut, stops) in cuts.iter().zip(&corners.stops) {
        // Nothing is left between two balls that rest at the same place.
        if matches!(stops, [Stop::At(one), Stop::At(other)] if (one - other).abs() < SAME) {
            continue;
        }
        match work.tool(cut, *stops) {
            Ok(tool) => tools.push((cut.site.outer, tool)),
            Err(error) if error.fault.lacks_answer() => unwritten = unwritten.or(Some(error)),
            Err(error) => return Err(error),
        }
    }
    if let Some(error) = unwritten {
        return Err(error);
    }
    for ends in &corners.pairs {
        let [one, other] = [0, 1].map(|k| work.beyond(cuts, ends[k], ends[1 - k]));
        tools.push((cuts[ends[0].0].site.outer, body::intersect(&own, &one?, &other?)?));
    }
    for (outer, mesh) in tips {
        tools.push((outer, closed(mesh)?));
    }
    for rest in rests {
        tools.push((rest.outer, closed(rest.tool(&work.skin, air)?)?));
    }

    let of = |outer: bool| tools.iter().filter(move |tool| tool.0 == outer).map(|tool| &tool.1);
    let mut result = body.clone();
    if of(false).next().is_some() {
        let all: Vec<&Body> = std::iter::once(body).chain(of(false)).collect();
        result = body::join(&own, &all)?;
    }
    result = body::cut(&own, &result, &of(true).collect::<Vec<&Body>>())?;
    if result.mesh.surfaces.contains(&air) {
        return Err(Error::broken("bevel or rounding: a side of a tool that stands in the air is part of the result"));
    }
    result.mesh.check().map_err(|why| Error::broken(format!("bevel or rounding: {why}")))?;
    Ok(result)
}

/// Surfaces that touch without a crossing have the curve between them stored.
fn store(shapes: &mut Shapes, surfaces: [u32; 2], curve: Segment) {
    let [a, b] = surfaces;
    let border = Border { surfaces: [a.min(b), a.max(b)], curve };
    if a != b && !shapes.borders.contains(&border) {
        shapes.borders.push(border);
    }
}

/// Edges that go on into each other: so do their bevels or roundings.
fn joints(shapes: &mut Shapes, cuts: &[Cut], corners: &Corners) -> Result<()> {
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
        let curve = if let Some(ball) = one.ball {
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
    }
    Ok(())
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
