// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces divided along the line that somebody sees as their outline.

use super::silhouette::silhouettes;
use crate::checks::{finite, known, missing};
use crate::draft::divide::divide;
use crate::draft::net::Net;
use body::measure::Patch;
use body::{Body, Border, Shapes, Topology};
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// A corner of the triangles that is this close to a line lies on it, in millimetres.
const ON: f64 = 2e-6;

/// Chords of a spline line this close to it say which places cannot lie on it, in millimetres.
const CHORDS: f64 = 0.01;

/// Divides faces of a solid along their silhouette: the line where their normal stands across `pull`. In front of it a face
/// looks along the pull, behind it against it. The shape stays the same, but the part behind becomes a face of its own.
///
/// It lies on the same surface as the part in front, which gets a second entry in `Shapes::surfaces` for it, and the line
/// between them goes into `Shapes::borders`. Steps that number the surfaces of a body anew, like `moved`, make them one
/// face again: divide last.
///
/// Faces without such a line stay as they are, among them all flat ones; if none has one, that is refused. Missing: rings
/// that cross themselves, spline surfaces with a tip or with a part that stands along the pull, and faces that fall into
/// several rings. On a spline surface a line that is smaller than 1/128 of it can be missed.
pub fn split_silhouette(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    pull: Vec3,
) -> Result<Body> {
    known(shapes, Some(body), Some(topology))?;
    let pull = pull.unit().filter(|pull| finite(*pull));
    let pull = pull.ok_or_else(|| Error::refused("a silhouette needs a direction to look along"))?;
    if !body.solid || body.mesh.triangles.is_empty() {
        return Err(missing("the silhouette of a body that is no solid"));
    }
    if faces.is_empty() || faces.iter().any(|face| *face as usize >= topology.faces.len()) {
        return Err(Error::argument("a silhouette needs faces of the body"));
    }
    let mut faces = faces.to_vec();
    faces.sort_unstable();
    faces.dedup();
    let cuts = outlines(shapes, topology, &faces, pull)?;
    split_along(shapes, body, topology, cuts)?
        .ok_or_else(|| Error::refused("none of these faces has a silhouette in this direction"))
}

/// The silhouettes of faces, each with what lies in front of it.
pub(super) fn outlines(shapes: &Shapes, topology: &Topology, faces: &[u32], pull: Vec3) -> Result<Vec<Cut>> {
    let mut cuts = Vec::new();
    for face in faces {
        let surface = shapes.surfaces[topology.faces[*face as usize].surface as usize].clone();
        let lines = silhouettes(&surface, pull)?;
        if !lines.is_empty() {
            let side: Side = Box::new(move |p| towards(&surface, p, pull));
            cuts.push(Cut { face: *face as usize, lines, side });
        }
    }
    Ok(cuts)
}

/// Above 0 on one side of the lines that divide a surface, below 0 on the other.
type Side = Box<dyn Fn(Vec3) -> f64>;

/// Lines that divide a face.
pub(super) struct Cut {
    pub face: usize,
    pub lines: Vec<Segment>,
    pub side: Side,
}

/// Divides faces along lines. What lies below 0 gets a second entry of its surface. `None` if no line divides anything.
pub(super) fn split_along(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    cuts: Vec<Cut>,
) -> Result<Option<Body>> {
    let mut net = Net::new(topology)?;
    let mut surfaces: Vec<Surface> =
        topology.faces.iter().map(|face| shapes.surfaces[face.surface as usize].clone()).collect();
    let mut found: BTreeMap<u32, (Vec<Segment>, Side)> = BTreeMap::new();
    for Cut { face, lines, side } in cuts {
        let patch = Patch::new(shapes, &body.mesh, topology, face)?;
        let flip = if net.faces[face].flipped { -1.0 } else { 1.0 };
        let (parts, new) = divide(&mut net, face, &patch, &lines, |p| flip * side(p))?;
        surfaces.resize(net.faces.len(), surfaces[face].clone());
        if parts.iter().any(|part| part.front) && parts.iter().any(|part| !part.front) {
            let (lines, _) = found.entry(topology.faces[face].surface).or_insert((Vec::new(), side));
            lines.extend(new.iter().map(|edge| net.edges[*edge].curve.clone()));
        }
    }
    if found.is_empty() {
        return Ok(None);
    }
    let mut body = net.body(shapes, &surfaces)?;
    for (surface, (lines, side)) in found {
        apart(shapes, &mut body, surface, &lines, &side)?;
    }
    Ok(Some(body))
}

/// Above 0 where the normal of a surface points along the pull.
fn towards(surface: &Surface, p: Vec3, pull: Vec3) -> f64 {
    let foot = surface.nearest(p);
    surface.normal(foot.u, foot.v).map_or(0.0, |normal| normal.dot(pull))
}

/// Gives the triangles of a surface that lie behind these lines a surface of their own.
fn apart(shapes: &mut Shapes, body: &mut Body, surface: u32, lines: &[Segment], side: &Side) -> Result<()> {
    let mesh = &mut body.mesh;
    let own: Vec<usize> = (0..mesh.triangles.len()).filter(|t| mesh.surfaces[*t] == surface).collect();
    let mut points: Vec<u32> = own.iter().flat_map(|t| mesh.triangles[*t]).collect();
    points.sort_unstable();
    points.dedup();
    // The steps between neighbours on a line: there the triangles beside each other do not belong together
    let mut steps: Vec<[u32; 2]> = Vec::new();
    for line in lines {
        let place = |t: f64| line.curve.point(t);
        let chords = Chords::new(line)?;
        let mut on: Vec<(f64, u32)> = Vec::new();
        for point in &points {
            let p = mesh.points[*point as usize];
            if chords.as_ref().is_some_and(|chords| !chords.near(p)) {
                continue;
            }
            let t = line.nearest(p);
            if (place(t) - p).length() < ON {
                on.push((t, *point));
            }
        }
        on.sort_by(|a, b| a.0.total_cmp(&b.0));
        steps.extend(on.windows(2).map(|pair| [pair[0].1, pair[1].1]));
        if (line.start_point() - line.end_point()).length() < ON && on.len() > 2 {
            steps.push([on[0].1, on[on.len() - 1].1]);
        }
    }
    for step in &mut steps {
        step.sort_unstable();
    }
    steps.sort_unstable();
    // Triangles that hang together without such a step
    let mut beside: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
    let sides = |t: [u32; 3]| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]].map(|[a, b]| [a.min(b), a.max(b)]);
    for t in &own {
        for side in sides(mesh.triangles[*t]) {
            beside.entry(side).or_default().push(*t);
        }
    }
    let exact = shapes.surfaces[surface as usize].clone();
    let mut group: BTreeMap<usize, bool> = BTreeMap::new();
    let number = shapes.surfaces.len() as u32;
    for first in &own {
        if group.contains_key(first) {
            continue;
        }
        let (mut hang, mut next, mut meets) = (vec![*first], 0, false);
        group.insert(*first, true);
        while next < hang.len() {
            for side in sides(mesh.triangles[hang[next]]) {
                if steps.binary_search(&side).is_ok() {
                    meets = true;
                    continue;
                }
                for other in beside.get(&side).into_iter().flatten() {
                    if group.insert(*other, true).is_none() {
                        hang.push(*other);
                    }
                }
            }
            next += 1;
        }
        // The place that is farthest from the line says on which side the part lies
        let most = hang.iter().map(|t| {
            let [a, b, c] = mesh.triangles[*t].map(|i| mesh.points[i as usize]);
            let up = (b - a).cross(c - a);
            let towards = side((a + b + c) / 3.0);
            let normal = |p: Vec3| exact.normal(exact.nearest(p).u, exact.nearest(p).v);
            let outwards = normal((a + b + c) / 3.0).map_or(0.0, |normal| normal.dot(up));
            if outwards < 0.0 { -towards } else { towards }
        });
        let most = most.fold(0.0f64, |most, x| if x.abs() > most.abs() { x } else { most });
        if meets && most < 0.0 {
            for t in hang {
                mesh.surfaces[t] = number;
            }
        }
    }
    if !mesh.surfaces.contains(&number) || !mesh.surfaces.contains(&surface) {
        return Err(Error::broken("a divided face has not fallen into two parts"));
    }
    shapes.surfaces.push(exact);
    // What touches the surface touches both parts of it
    let touching: Vec<Border> =
        shapes.borders.iter().filter(|border| border.surfaces.contains(&surface)).cloned().collect();
    for border in touching {
        let other = if border.surfaces[0] == surface { border.surfaces[1] } else { border.surfaces[0] };
        shapes.borders.push(Border { surfaces: [other.min(number), other.max(number)], ..border });
    }
    let lines = lines.iter().map(|line| Border { surfaces: [surface, number], curve: line.clone() });
    shapes.borders.extend(lines);
    Ok(())
}

/// How many chords share one box.
const RUN: usize = 16;

/// A spline line as chords in boxes. The nearest place on a long spline takes a tenth of a millisecond to find, and most
/// corners of a surface are far from every line.
struct Chords {
    /// Each run of chords: the corners of its box, widened by the reach, and the ends of the chords.
    runs: Vec<(Vec3, Vec3, Vec<Vec3>)>,
}

impl Chords {
    /// None for lines whose nearest place is quick to find.
    fn new(line: &Segment) -> Result<Option<Chords>> {
        if !matches!(line.curve, Curve::Spline(_)) {
            return Ok(None);
        }
        let ends: Vec<Vec3> = line.facets(CHORDS, &[])?.into_iter().map(|t| line.curve.point(t)).collect();
        let reach = Vec3::new(2.0 * CHORDS, 2.0 * CHORDS, 2.0 * CHORDS);
        let run = |first: usize| {
            let own = ends[first..ends.len().min(first + RUN + 1)].to_vec();
            let low = own.iter().fold(own[0], |a, b| Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
            let high = own.iter().fold(own[0], |a, b| Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)));
            (low - reach, high + reach, own)
        };
        Ok(Some(Chords { runs: (0..ends.len().saturating_sub(1)).step_by(RUN).map(run).collect() }))
    }

    /// Whether a place can lie on the line: it is within twice the sag of one of the chords.
    fn near(&self, p: Vec3) -> bool {
        let close = |pair: &[Vec3]| {
            let way = pair[1] - pair[0];
            let along = if way.dot(way) > 0.0 { ((p - pair[0]).dot(way) / way.dot(way)).clamp(0.0, 1.0) } else { 0.0 };
            (p - pair[0] - way * along).length() <= 2.0 * CHORDS
        };
        let inside = |low: Vec3, high: Vec3| {
            p.x >= low.x && p.y >= low.y && p.z >= low.z && p.x <= high.x && p.y <= high.y && p.z <= high.z
        };
        self.runs.iter().any(|(low, high, ends)| inside(*low, *high) && ends.windows(2).any(close))
    }
}
