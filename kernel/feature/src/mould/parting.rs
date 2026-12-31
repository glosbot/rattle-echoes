// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which half of a mould forms which face, and the line between them.

use super::slope::{Slope, slopes};
use super::split::{Cut, outlines, split_along};
use super::undercut::undercuts;
use crate::checks::{known, missing};
use body::measure::Patch;
use body::{Body, Edge, Shapes, Topology, lines, topology};
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};

/// Below this sine a face stands along the pull. The dividing line of a face lies better than that.
const UPRIGHT: f64 = 1e-6;

/// Places this far apart along the pull, or from an edge, are level with each other, or on it, in millimetres.
const LEVEL: f64 = 1e-6;

/// A part whose faces are given to the two halves of a mould.
#[derive(Clone, Debug)]
pub struct Parting {
    /// The part. Faces that both halves form are divided, see [`split_silhouette`](super::split_silhouette).
    pub body: Body,
    /// Its faces and edges, to which the numbers here refer.
    pub topology: Topology,
    /// The way in which the front half opens, with length 1. The back half goes the other way.
    pub pull: Vec3,
    /// For every face whether the front half forms it.
    pub front: Vec<bool>,
    /// The closed lines between both groups of faces.
    pub lines: Vec<PartingLine>,
}

/// One closed line where the two halves of a mould meet on the part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartingLine {
    /// Its edges in walking order, each with "walked from its end to its start". Seen against the pull, the front faces are
    /// on the left.
    pub edges: Vec<(u32, bool)>,
    /// It goes around a hole through the part and not around the part.
    pub inner: bool,
}

/// Finds the lines along which a mould for this part is divided, when it opens along `pull` and against it.
///
/// Faces that look along the pull belong to the front half, faces that look against it to the back half, and a face that does
/// both is divided along its silhouette. A wall that stands along the pull goes where it has to: to the back below a ledge,
/// to the front above a floor. A flat wall on whose border the faces change from one kind to the other is divided by
/// straight lines between these places: the end of a round bar that lies on its side into two half discs, the step between
/// two of its diameters into two half rings. With more than two such places they have to lie at one height along the pull.
/// Any other wall that either half could form goes to the front, or to the back with `behind`.
///
/// A part with an undercut is refused. Missing: an upright wall of which one end needs the front half and the other end the
/// back half and which is not divided as said, lines that touch in a corner, and what `split_silhouette` cannot divide.
pub fn parting(shapes: &mut Shapes, body: &Body, topology: &Topology, pull: Vec3, behind: bool) -> Result<Parting> {
    known(shapes, Some(body), Some(topology))?;
    let slope = slopes(shapes, body, topology, pull)?;
    let pull = pull.unit().ok_or_else(|| Error::refused("a mould needs a pull with a direction"))?;
    let both = |face: &u32| slope[*face as usize].least < -UPRIGHT && slope[*face as usize].most > UPRIGHT;
    let divided: Vec<u32> = (0..slope.len() as u32).filter(both).collect();
    let part = (body, topology);
    let cuts = outlines(shapes, topology, &divided, pull)?;
    let (mut body, mut faces) = redone(shapes, part, cuts)?;
    if let Some(worst) = undercuts(shapes, &body, &faces, pull)?.first() {
        let (p, gap) = (worst.place, worst.gap);
        let place = format!("{:.3} {:.3} {:.3}", p.x, p.y, p.z);
        return Err(Error::refused(format!("the part does not come out: at {place} is an undercut of {gap:.3} mm")));
    }
    let mut sides = looks(shapes, &body, &faces, pull)?;
    // The walls that both halves have to form, as far as they are not divided yet
    let mut torn = upright(shapes, &body, &faces, pull, &mut sides)?;
    let across = middles(shapes, &body, &faces, pull, &sides)?;
    if !across.is_empty() {
        // All lines at once: the faces that are divided already would grow together again
        let mut cuts = outlines(shapes, topology, &divided, pull)?;
        for lines in &across {
            let line = &lines[0];
            let (start, way) = (line.start_point(), line.end_point() - line.start_point());
            // Above the line as seen in the wall
            let up = (pull - way * (way.dot(pull) / way.dot(way))).unit().unwrap_or(pull);
            let face = wall_at(shapes, part, start + way / 2.0)?;
            cuts.push(Cut { face, lines: lines.clone(), side: Box::new(move |p| (p - start).dot(up)) });
        }
        (body, faces) = redone(shapes, part, cuts)?;
        sides = looks(shapes, &body, &faces, pull)?;
        halve(shapes, &body, &faces, pull, &across.concat(), &mut sides)?;
        torn = upright(shapes, &body, &faces, pull, &mut sides)?;
    }
    if !torn.is_empty() {
        return Err(missing("a wall along the pull that both halves of a mould have to form"));
    }
    let front: Vec<bool> = sides.into_iter().map(|side| side.unwrap_or(!behind)).collect();
    let lines = rings(shapes, &body, &faces, pull, &front)?;
    if lines.is_empty() {
        return Err(Error::broken("a solid without a line between front and back"));
    }
    Ok(Parting { body, topology: faces, pull, front, lines })
}

/// The part with its faces divided, and what it consists of then.
fn redone(shapes: &mut Shapes, (body, faces): (&Body, &Topology), cuts: Vec<Cut>) -> Result<(Body, Topology)> {
    match split_along(shapes, body, faces, cuts)? {
        None => Ok((body.clone(), faces.clone())),
        Some(body) => {
            let faces = topology(shapes, &body)?;
            Ok((body, faces))
        }
    }
}

/// The flat face in which a place lies.
fn wall_at(shapes: &Shapes, (body, faces): (&Body, &Topology), place: Vec3) -> Result<usize> {
    for (number, face) in faces.faces.iter().enumerate() {
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        let local = frame.local(place);
        if local.z.abs() < LEVEL && Patch::new(shapes, &body.mesh, faces, number)?.has(local.x, local.y) {
            return Ok(number);
        }
    }
    Err(Error::broken("a wall that belongs to no face"))
}

/// For every face whether it looks along the pull or against it. None for a wall along the pull.
fn looks(shapes: &Shapes, body: &Body, topology: &Topology, pull: Vec3) -> Result<Vec<Option<bool>>> {
    let side = |slope: &Slope| {
        let (up, down) = (slope.most, -slope.least);
        if up.min(down) > 1e-3 {
            return Err(Error::broken("a divided face still looks both ways"));
        }
        Ok((up.max(down) > UPRIGHT).then_some(up > down))
    };
    slopes(shapes, body, topology, pull)?.iter().map(side).collect()
}

/// The lines that divide flat walls between front and back, those of one wall together: straight from one place where the
/// faces beside it change to the next one.
fn middles(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    pull: Vec3,
    sides: &[Option<bool>],
) -> Result<Vec<Vec<Segment>>> {
    let mut found = Vec::new();
    for wall in (0..sides.len()).filter(|wall| sides[*wall].is_none()) {
        let face = &topology.faces[wall];
        let Surface::Plane { frame } = &shapes.surfaces[face.surface as usize] else { continue };
        let Some(level) = frame.z.cross(pull).unit() else { continue };
        let Some(mut ends) = changes(topology, wall, sides) else { continue };
        ends.sort_by(|a, b| a.dot(level).total_cmp(&b.dot(level)));
        // With more than two places nobody could say which belong together unless they lie level
        if ends.len() > 2 && ends.iter().any(|end| (*end - ends[0]).dot(pull).abs() > LEVEL) {
            continue;
        }
        let patch = Patch::new(shapes, &body.mesh, topology, wall)?;
        let mut lines = Vec::new();
        for pair in ends.windows(2) {
            let (origin, way) = (pair[0], pair[1] - pair[0]);
            let Some(direction) = way.unit().filter(|way| way.dot(pull).abs() < 0.999) else { continue };
            let has = |i: u32| {
                let p = origin + way * (f64::from(i) / 16.0);
                let foot = patch.surface().nearest(p);
                // Not along an edge, which is a line between front and back already
                let on = |edge: &(u32, bool)| {
                    let curve = &topology.edges[edge.0 as usize].curve;
                    (curve.curve.point(curve.nearest(p)) - p).length() < LEVEL
                };
                patch.has(foot.u, foot.v) && !face.loops.iter().flat_map(|border| &border.edges).any(on)
            };
            // Not across a hole or outside of the wall
            if (1..16).all(has) {
                lines.push(Segment { curve: Curve::Line { origin, direction }, start: 0.0, end: way.length() });
            }
        }
        if !lines.is_empty() {
            found.push(lines);
        }
    }
    Ok(found)
}

/// The corners of a wall where the face beside it changes between front and back. None if a face beside it is neither.
fn changes(topology: &Topology, wall: usize, sides: &[Option<bool>]) -> Option<Vec<Vec3>> {
    let mut found = Vec::new();
    for border in &topology.faces[wall].loops {
        let beside = |(edge, _): &(u32, bool)| {
            let other = topology.edges[*edge as usize].faces.iter().find(|face| **face as usize != wall)?;
            sides[*other as usize]
        };
        let kinds = border.edges.iter().map(beside).collect::<Option<Vec<bool>>>()?;
        for i in (0..kinds.len()).filter(|i| kinds[*i] != kinds[(i + 1) % kinds.len()]) {
            let (edge, backwards) = border.edges[i];
            let curve = &topology.edges[edge as usize].curve;
            found.push(if backwards { curve.start_point() } else { curve.end_point() });
        }
    }
    Some(found)
}

/// Gives the parts of divided walls to their halves: what lies above its line to the front.
fn halve(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    pull: Vec3,
    lines: &[Segment],
    sides: &mut [Option<bool>],
) -> Result<()> {
    for line in lines {
        let middle = line.curve.point((line.start + line.end) / 2.0);
        let on = |edge: &&Edge| {
            let straight = matches!(edge.curve.curve, Curve::Line { .. });
            straight && (edge.curve.curve.point(edge.curve.nearest(middle)) - middle).length() < 1e-6
        };
        for (number, edge) in (0u32..).zip(&topology.edges).filter(|(_, edge)| on(edge)) {
            for wall in edge.faces.iter().map(|face| *face as usize) {
                let patch = Patch::new(shapes, &body.mesh, topology, wall)?;
                if !matches!(patch.surface(), Surface::Plane { .. }) {
                    continue;
                }
                let walked = topology.faces[wall].loops.iter().flat_map(|border| &border.edges);
                for (_, backwards) in walked.filter(|(other, _)| *other == number) {
                    let Some(into) = into(&patch, edge, *backwards, 0.5, pull) else { continue };
                    let front = into > 0.0;
                    // A part that the lines have not cut off reaches to both sides
                    if sides[wall].is_some_and(|known| known != front) {
                        return Err(missing("a wall along the pull that both halves of a mould have to form"));
                    }
                    sides[wall] = Some(front);
                }
            }
        }
    }
    Ok(())
}

/// How far into a face the pull leads at a place of one of its edges, from -1 to 1.
fn into(patch: &Patch, edge: &Edge, backwards: bool, share: f64, pull: Vec3) -> Option<f64> {
    let at = |share: f64| edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
    let way = (at(share + 1e-4) - at(share - 1e-4)).unit()?;
    let normal = patch.normal_at(at(share))?;
    // The face lies on the left of the way
    Some(normal.cross(if backwards { -way } else { way }).dot(pull))
}

/// The walls that only one half can form: whatever touches their upper end from outside, looks down, or touches their lower
/// end and looks up. Gives those that would belong to both halves, and leaves them to neither.
fn upright(
    shapes: &Shapes,
    body: &Body,
    topology: &Topology,
    pull: Vec3,
    sides: &mut [Option<bool>],
) -> Result<Vec<usize>> {
    // Wall, the face beside it, and whether that one is at the upper end
    let mut beside: Vec<(usize, usize, bool)> = Vec::new();
    for wall in (0..sides.len()).filter(|face| sides[*face].is_none()) {
        let patch = Patch::new(shapes, &body.mesh, topology, wall)?;
        for (number, backwards) in topology.faces[wall].loops.iter().flat_map(|border| &border.edges) {
            let edge = &topology.edges[*number as usize];
            let Some(other) = edge.faces.iter().find(|face| **face as usize != wall) else { continue };
            for share in [0.25, 0.5, 0.75] {
                let into = into(&patch, edge, *backwards, share, pull);
                if let Some(into) = into.filter(|into| into.abs() > 1e-3) {
                    beside.push((wall, *other as usize, into < 0.0));
                }
            }
        }
    }
    let before = sides.to_vec();
    let mut torn = Vec::new();
    // Each new torn wall starts it over, so it ends after as many rounds as there are walls
    loop {
        let mut changed = false;
        for (wall, other, above) in &beside {
            let Some(front) = sides[*other] else { continue };
            if front == *above || torn.contains(wall) {
                continue;
            }
            match sides[*wall] {
                None => (sides[*wall], changed) = (Some(front), true),
                Some(known) if known != front => {
                    torn.push(*wall);
                    sides.copy_from_slice(&before);
                    changed = true;
                    break;
                }
                _ => {}
            }
        }
        if !changed {
            return Ok(torn);
        }
    }
}

/// The edges between front and back, as closed lines.
fn rings(shapes: &Shapes, body: &Body, topology: &Topology, pull: Vec3, front: &[bool]) -> Result<Vec<PartingLine>> {
    let mut open: Vec<(u32, bool)> = Vec::new();
    for (face, _) in front.iter().enumerate().filter(|(_, front)| **front) {
        for side in topology.faces[face].loops.iter().flat_map(|border| &border.edges) {
            if topology.edges[side.0 as usize].faces.iter().any(|other| !front[*other as usize]) {
                open.push(*side);
            }
        }
    }
    let ends = |(edge, backwards): (u32, bool)| {
        topology.edges[edge as usize].corners.map(|[a, b]| if backwards { [b, a] } else { [a, b] })
    };
    let points = lines(shapes, body, topology)?.ok_or_else(|| Error::broken("the edges of the part have changed"))?;
    let mut found = Vec::new();
    while let Some(first) = open.pop() {
        let mut edges = vec![first];
        if let Some([start, mut end]) = ends(first) {
            while end != start {
                let next: Vec<usize> =
                    (0..open.len()).filter(|i| ends(open[*i]).is_some_and(|ends| ends[0] == end)).collect();
                let [next] = next[..] else {
                    return Err(missing("parting lines that touch each other in a corner"));
                };
                let next = open.remove(next);
                end = ends(next).map_or(start, |ends| ends[1]);
                edges.push(next);
            }
        }
        let ring = walked(&edges, &points);
        let at = |i: usize| body.mesh.points[ring[i % ring.len()] as usize] - body.mesh.points[ring[0] as usize];
        let area: f64 = (0..ring.len()).map(|i| at(i).cross(at(i + 1)).dot(pull)).sum();
        found.push(PartingLine { edges, inner: area < 0.0 });
    }
    // The outer ones first, then as their edges are numbered
    found.sort_by_key(|line| (line.inner, line.edges.iter().map(|side| side.0).min()));
    Ok(found)
}

/// The points of the mesh along a closed line, each once.
pub(super) fn walked(edges: &[(u32, bool)], points: &[Vec<u32>]) -> Vec<u32> {
    let mut ring = Vec::new();
    for (edge, backwards) in edges {
        let own = &points[*edge as usize];
        let count = own.len() - 1;
        ring.extend((0..count).map(|i| if *backwards { own[count - i] } else { own[i] }));
    }
    ring
}

/// The faces and edges of the part, checked against its body again.
pub(super) fn edge_points(shapes: &Shapes, parting: &Parting) -> Result<Vec<Vec<u32>>> {
    let known = topology(shapes, &parting.body)?;
    let points = lines(shapes, &parting.body, &parting.topology)?;
    points
        .filter(|_| known.faces.len() == parting.front.len())
        .ok_or_else(|| Error::argument("this parting belongs to another part"))
}
