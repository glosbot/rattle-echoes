// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether the body that came out is sound: its skins look the same way as before, and no face crosses another.

use super::parts::{Parts, Side, place};
use body::measure::{Place, Tree};
use body::{Body, Mesh, Shapes, Topology, topology};
use geom::{Curve, DISTANCE, Segment, Surface};
use num::{Error, Result, Vec3, side_of_plane};
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Boxes grow by this before they are compared, in millimetres.
const MARGIN: f64 = 1e-6;
/// So many triangles are compared each with each.
const FEW: usize = 8;

/// The skins of a solid: the faces of each, and whether it encloses material and not a hollow.
pub(super) fn skins(mesh: &Mesh, topology: &Topology) -> Result<Vec<(Vec<usize>, bool)>> {
    let mut group: Vec<usize> = (0..topology.faces.len()).collect();
    for edge in &topology.edges {
        if let [a, b] = edge.faces[..] {
            let (a, b) = (root(&group, a as usize), root(&group, b as usize));
            group[a.max(b)] = a.min(b);
        }
    }
    let mut skins: BTreeMap<usize, (Vec<usize>, f64)> = BTreeMap::new();
    for (number, face) in topology.faces.iter().enumerate() {
        let skin = skins.entry(root(&group, number)).or_default();
        skin.0.push(number);
        for t in &face.triangles {
            let t = mesh.triangles.get(*t as usize);
            let t = t.ok_or_else(|| Error::argument("the topology belongs to another body"))?;
            skin.1 += six(mesh, t);
        }
    }
    Ok(skins.into_values().map(|(faces, volume)| (faces, volume > 0.0)).collect())
}

fn root(group: &[usize], mut i: usize) -> usize {
    while group[i] != i {
        i = group[i];
    }
    i
}

/// Six times the volume between a triangle and the first point.
fn six(mesh: &Mesh, t: &[u32; 3]) -> f64 {
    let [a, b, c] = t.map(|i| mesh.points[i as usize] - mesh.points[0]);
    a.dot(b.cross(c))
}

/// Refuses a body that is turned inside out somewhere, crosses itself or touches itself. `names` has the number in `parts`
/// for each face from which the body was made.
pub(super) fn sound(shapes: &Shapes, body: &Body, parts: &Parts, names: &[usize]) -> Result<()> {
    let topology = topology(shapes, body)?;
    as_given(shapes, &topology, parts)?;
    // The same surfaces as in `parts`, by their numbers in the table
    let changed: Vec<bool> = {
        let mut table = shapes.clone();
        let mut fresh = vec![false; shapes.surfaces.len()];
        for name in names.iter().filter(|name| parts.changed.contains(name)) {
            if let Some(Some(face)) = parts.faces.get(*name) {
                if matches!(face.surface, Surface::Spline(_)) {
                    fresh.fill(true);
                }
                let number = table.number(face.surface.clone()) as usize;
                if number < fresh.len() {
                    fresh[number] = true;
                }
            }
        }
        topology.faces.iter().map(|face| fresh[face.surface as usize]).collect()
    };
    let mut face_of = vec![0usize; body.mesh.triangles.len()];
    for (number, face) in topology.faces.iter().enumerate() {
        for t in &face.triangles {
            face_of[*t as usize] = number;
        }
    }
    let own = skins(&body.mesh, &topology)?;
    let hollows = parts.skins.iter().filter(|(faces, solid)| !solid && faces.iter().any(|f| names.contains(f))).count();
    let found = own.iter().filter(|(_, solid)| !solid).count();
    if found != hollows {
        return Err(Error::refused("a part of the body would be turned inside out"));
    }
    let triangles = Triangles { mesh: &body.mesh, topology: &topology, shapes, face_of, changed };
    if let Some(at) = triangles.crossing() {
        return Err(Error::refused(format!("the body would cross or touch itself near {}", place(at))));
    }
    if own.len() > 1 { nested(body, &topology, &own) } else { Ok(()) }
}

/// The mesh turns every closed skin outwards by itself, and makes two faces of a border beside another one. So a hole that
/// has left its plate would come back as a pin: there are more faces on a surface, or on its other side, than were given.
fn as_given(shapes: &Shapes, topology: &Topology, parts: &Parts) -> Result<()> {
    let mut table = shapes.clone();
    let mut given: BTreeMap<(u32, bool), usize> = BTreeMap::new();
    for face in parts.faces.iter().flatten() {
        *given.entry((table.number(parts.reaching(face)), face.flipped)).or_default() += 1;
    }
    for face in &topology.faces {
        let left = given.get_mut(&(face.surface, face.reversed)).filter(|left| **left > 0);
        let left = left.ok_or_else(|| {
            Error::refused(format!(
                "a border would lie outside of its face, or inside out, near {}",
                place(face.centre)
            ))
        })?;
        *left -= 1;
    }
    Ok(())
}

/// A changed face with a place where two of its borders touch or cross. Triangles can miss that two only touch, since they
/// lie beside the curves, and it takes long to find out with them that two cross.
pub(super) fn touching(parts: &Parts) -> Option<(usize, Vec3)> {
    let point = |curve: &Segment, t: f64| curve.curve.point(t);
    let meets = |one: &Segment, two: &Segment| {
        let gap = |share: f64| {
            let p = point(one, one.start + (one.end - one.start) * share);
            (point(two, two.nearest(p)) - p).length()
        };
        let gaps: Vec<f64> = (0..=32).map(|i| gap(f64::from(i) / 32.0)).collect();
        let near = |i: usize| {
            if gaps[i] > gaps[i.saturating_sub(1)] || gaps[i] > gaps[(i + 1).min(32)] {
                return None;
            }
            // The least distance beside this place, by halving three parts at a time
            let (mut low, mut high) = ((i as f64 - 1.0).max(0.0) / 32.0, (i as f64 + 1.0).min(32.0) / 32.0);
            for _ in 0..60 {
                let (a, b) = (low + (high - low) / 3.0, high - (high - low) / 3.0);
                if gap(a) <= gap(b) { high = b } else { low = a }
            }
            let t = one.start + (one.end - one.start) * (low + high) * 0.5;
            let p = point(one, t);
            (gap((low + high) * 0.5) <= MARGIN).then_some(p)
        };
        (0..=32).find_map(near)
    };
    let faces = parts.changed.iter().filter_map(|number| Some((*number, parts.faces.get(*number)?.as_ref()?)));
    faces.into_iter().find_map(|(number, face)| {
        let curves = |border: &Vec<Side>| -> Vec<&Segment> {
            border.iter().filter_map(|side| parts.edges[side.edge].curve.as_ref()).collect()
        };
        let borders: Vec<Vec<&Segment>> = face.loops.iter().map(curves).collect();
        let found = borders.iter().enumerate().find_map(|(i, one)| {
            let others = || borders[i + 1..].iter().flatten();
            one.iter().find_map(|one| others().find_map(|two| meets(one, two)))
        });
        found.map(|at| (number, at))
    })
}

/// A changed flat face with a place of a border that lies outside of the largest one. The borders do not cross.
pub(super) fn outside(parts: &Parts) -> Option<(usize, Vec3)> {
    let faces = parts.changed.iter().filter_map(|number| Some((*number, parts.faces.get(*number)?.as_ref()?)));
    faces.into_iter().find_map(|(number, face)| {
        let Surface::Plane { frame } = &face.surface else { return None };
        if face.loops.len() < 2 {
            return None;
        }
        let corners = |border: &Vec<Side>| -> Vec<Vec3> {
            let along = |side: &Side| {
                let curve = parts.edges[side.edge].curve.as_ref()?;
                let count = if matches!(curve.curve, Curve::Line { .. }) { 1 } else { 64 };
                let place = |i: u32| {
                    let share = f64::from(if side.forward { i } else { count - i }) / f64::from(count);
                    frame.local(curve.curve.point(curve.start + (curve.end - curve.start) * share))
                };
                Some((0..count).map(place).collect::<Vec<_>>())
            };
            border.iter().filter_map(along).flatten().collect()
        };
        let all: Vec<Vec<Vec3>> = face.loops.iter().map(corners).collect();
        let pairs = |own: &[Vec3]| -> Vec<(Vec3, Vec3)> {
            (0..own.len()).map(|i| (own[i], own[(i + 1) % own.len()])).collect()
        };
        let area = |own: &[Vec3]| pairs(own).iter().map(|(a, b)| a.x * b.y - a.y * b.x).sum::<f64>().abs();
        let largest = (0..all.len()).max_by(|a, b| area(&all[*a]).total_cmp(&area(&all[*b])))?;
        let outer = pairs(&all[largest]);
        let within = |p: Vec3| {
            let over = |(a, b): &&(Vec3, Vec3)| {
                (a.y > p.y) != (b.y > p.y) && p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y)
            };
            outer.iter().filter(over).count() % 2 == 1
        };
        // The curve bends beside its chords, so more than one place has to say it
        let others = all.iter().enumerate().filter(|(i, own)| *i != largest && !own.is_empty());
        let lost = others.into_iter().find(|(_, own)| own.iter().filter(|p| within(**p)).count() * 2 < own.len());
        lost.map(|(_, own)| (number, frame.point(own[0])))
    })
}

/// Every hollow lies inside of one solid skin, and every solid skin outside of the others or in a hollow.
fn nested(body: &Body, topology: &Topology, skins: &[(Vec<usize>, bool)]) -> Result<()> {
    let mut trees = Vec::new();
    for (faces, solid) in skins {
        let mut mesh = Mesh { points: body.mesh.points.clone(), ..Mesh::default() };
        for t in faces.iter().flat_map(|face| &topology.faces[*face].triangles) {
            let mut corners = body.mesh.triangles[*t as usize];
            if !solid {
                corners.swap(1, 2);
            }
            mesh.triangles.push(corners);
            mesh.surfaces.push(body.mesh.surfaces[*t as usize]);
        }
        let first = mesh.points[mesh.triangles[0][0] as usize];
        trees.push((compact(&mesh), first, *solid));
    }
    let searchable = trees.iter().map(|(mesh, _, _)| Tree::new(mesh)).collect::<Result<Vec<Tree>>>()?;
    for (i, (_, at, solid)) in trees.iter().enumerate() {
        let mut depth = 0;
        for (j, (_, _, other)) in trees.iter().enumerate().filter(|(j, _)| *j != i) {
            if searchable[j].place(*at, MARGIN) == Some(Place::Inside) {
                depth += if *other { 1 } else { -1 };
            }
        }
        if depth != i32::from(!solid) {
            let which =
                if *solid { "one part of the body would lie inside of another" } else { "a hollow would lie outside" };
            return Err(Error::refused(format!("{which} near {}", place(*at))));
        }
    }
    Ok(())
}

/// The mesh without the points that no triangle names.
fn compact(mesh: &Mesh) -> Mesh {
    let mut numbers = BTreeMap::new();
    let mut points = Vec::new();
    let triangles = mesh.triangles.iter().map(|t| {
        t.map(|i| {
            *numbers.entry(i).or_insert_with(|| {
                points.push(mesh.points[i as usize]);
                points.len() as u32 - 1
            })
        })
    });
    let triangles = triangles.collect();
    Mesh { points, triangles, surfaces: mesh.surfaces.clone() }
}

struct Triangles<'a> {
    mesh: &'a Mesh,
    topology: &'a Topology,
    shapes: &'a Shapes,
    face_of: Vec<usize>,
    /// For each face whether anything about it is new. Two old faces are not compared.
    changed: Vec<bool>,
}

type Bounds = (Vec3, Vec3);

/// A part of the triangles, in halves down to a few.
struct Node {
    bounds: Bounds,
    changed: bool,
    own: Vec<u32>,
    halves: Option<Box<[Node; 2]>>,
}

impl Triangles<'_> {
    /// A place where two triangles cross or touch that are not neighbours.
    fn crossing(&self) -> Option<Vec3> {
        let boxes: Vec<Bounds> = self.mesh.triangles.iter().map(|t| self.bounds(t)).collect();
        let tree = self.node((0..boxes.len() as u32).collect(), &boxes);
        self.inside(&tree, &boxes)
    }

    fn corners(&self, t: usize) -> [Vec3; 3] {
        self.mesh.triangles[t].map(|i| self.mesh.points[i as usize])
    }

    fn bounds(&self, t: &[u32; 3]) -> Bounds {
        let [a, b, c] = t.map(|i| self.mesh.points[i as usize]);
        let margin = Vec3::new(MARGIN, MARGIN, MARGIN);
        (least(least(a, b), c) - margin, most(most(a, b), c) + margin)
    }

    fn node(&self, mut own: Vec<u32>, boxes: &[Bounds]) -> Node {
        let first = own.first().map_or((Vec3::ZERO, Vec3::ZERO), |t| boxes[*t as usize]);
        let bounds = own.iter().fold(first, |all, t| {
            let one = boxes[*t as usize];
            (least(all.0, one.0), most(all.1, one.1))
        });
        let changed = own.iter().any(|t| self.changed[self.face_of[*t as usize]]);
        if own.len() <= FEW {
            return Node { bounds, changed, own, halves: None };
        }
        let size = bounds.1 - bounds.0;
        let along = |p: Vec3| {
            if size.x >= size.y && size.x >= size.z {
                p.x
            } else if size.y >= size.z {
                p.y
            } else {
                p.z
            }
        };
        let key = |t: &u32| along(boxes[*t as usize].0) + along(boxes[*t as usize].1);
        own.sort_by(|a, b| key(a).total_cmp(&key(b)).then(a.cmp(b)));
        let rest = own.split_off(own.len() / 2);
        let halves = Some(Box::new([self.node(own, boxes), self.node(rest, boxes)]));
        Node { bounds, changed, own: Vec::new(), halves }
    }

    fn inside(&self, node: &Node, boxes: &[Bounds]) -> Option<Vec3> {
        if !node.changed {
            return None;
        }
        if let Some(halves) = &node.halves {
            let [a, b] = halves.as_ref();
            return self.inside(a, boxes).or_else(|| self.inside(b, boxes)).or_else(|| self.between(a, b, boxes));
        }
        let own = &node.own;
        let mut pairs = own.iter().enumerate().flat_map(|(i, a)| own[i + 1..].iter().map(move |b| (*a, *b)));
        pairs.find_map(|(a, b)| self.pair(a as usize, b as usize, boxes))
    }

    fn between(&self, a: &Node, b: &Node, boxes: &[Bounds]) -> Option<Vec3> {
        if !(a.changed || b.changed) || !meet(a.bounds, b.bounds) {
            return None;
        }
        match (&a.halves, &b.halves) {
            (Some(halves), _) => halves.iter().find_map(|half| self.between(half, b, boxes)),
            (None, Some(halves)) => halves.iter().find_map(|half| self.between(a, half, boxes)),
            (None, None) => a
                .own
                .iter()
                .flat_map(|i| b.own.iter().map(move |j| (*i, *j)))
                .find_map(|(i, j)| self.pair(i as usize, j as usize, boxes)),
        }
    }

    fn pair(&self, a: usize, b: usize, boxes: &[Bounds]) -> Option<Vec3> {
        let faces = [self.face_of[a], self.face_of[b]];
        if !meet(boxes[a], boxes[b]) || !faces.iter().any(|face| self.changed[*face]) {
            return None;
        }
        let parts = faces.map(|face| &self.topology.faces[face]);
        let flat = matches!(self.shapes.surfaces[parts[0].surface as usize], Surface::Plane { .. });
        if parts[0].surface == parts[1].surface && flat {
            // Two faces in one plane that look in opposite directions leave no material between them
            let back_to_back = parts[0].reversed != parts[1].reversed;
            return if back_to_back { overlap(self.corners(a), self.corners(b)) } else { None };
        }
        let [one, two] = [a, b].map(|t| self.mesh.triangles[t]);
        let shared = one.iter().filter(|i| two.contains(i)).count();
        if shared > 1 {
            return None;
        }
        let place = |i: u32| self.mesh.points[i as usize];
        for (own, other) in [(one, two), (two, one)] {
            for k in 0..3 {
                let ends = [own[k], own[(k + 1) % 3]];
                if ends.iter().any(|i| other.contains(i)) {
                    continue;
                }
                let (ends, other) = (ends.map(place), other.map(place));
                if let Some(at) = pierces(ends, other)
                    && !hits(ends, other).is_some_and(|hit| self.beside_an_edge(faces, hit))
                {
                    return Some(at);
                }
            }
        }
        None
    }

    /// Does a place lie beside an edge of both faces, not farther than facets may lie beside their surface? Along a bent
    /// edge the facets of its two faces can go through each other by less than that, between places of the edge that are
    /// not neighbours on it. The faces themselves do not.
    fn beside_an_edge(&self, faces: [usize; 2], p: Vec3) -> bool {
        let near = |edge: &body::Edge| (edge.curve.curve.point(edge.curve.nearest(p)) - p).length() <= DISTANCE;
        let shared = |edge: &&body::Edge| faces.iter().all(|face| edge.faces.contains(&(*face as u32)));
        faces[0] != faces[1] && self.topology.edges.iter().filter(shared).any(near)
    }
}

/// Where the line between two points goes through the plane of a triangle. `None` when it runs along it.
fn hits([p, q]: [Vec3; 2], [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let normal = (b - a).cross(c - a);
    let (one, two) = ((p - a).dot(normal), (q - a).dot(normal));
    let share = one / (one - two);
    share.is_finite().then(|| p + (q - p) * share.clamp(0.0, 1.0))
}

fn least(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

fn most(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

fn meet(a: Bounds, b: Bounds) -> bool {
    let apart = |a: Vec3, b: Vec3| a.x > b.x || a.y > b.y || a.z > b.z;
    !(apart(a.0, b.1) || apart(b.0, a.1))
}

/// Where a line from one point to another goes through a triangle or touches it, decided without rounding. A line in the
/// plane of the triangle does not count.
fn pierces([p, q]: [Vec3; 2], [a, b, c]: [Vec3; 3]) -> Option<Vec3> {
    let (one, two) = (side_of_plane(a, b, c, p), side_of_plane(a, b, c, q));
    if one == two {
        return None;
    }
    let sides = [side_of_plane(p, q, a, b), side_of_plane(p, q, b, c), side_of_plane(p, q, c, a)];
    if sides.contains(&Ordering::Less) && sides.contains(&Ordering::Greater) {
        return None;
    }
    Some((p + q) * 0.5)
}

/// Where two triangles in one plane share an area.
fn overlap(one: [Vec3; 3], two: [Vec3; 3]) -> Option<Vec3> {
    let normal = (one[1] - one[0]).cross(one[2] - one[0]).unit()?;
    let apart = |own: &[Vec3; 3], other: &[Vec3; 3]| {
        (0..3).any(|k| {
            let Some(out) = (own[(k + 1) % 3] - own[k]).cross(normal).unit() else { return false };
            let reach = |all: &[Vec3; 3]| all.map(|p| (p - own[k]).dot(out));
            let (own, other) = (reach(own), reach(other));
            let range = |v: [f64; 3]| (v[0].min(v[1]).min(v[2]), v[0].max(v[1]).max(v[2]));
            let ((a, b), (c, d)) = (range(own), range(other));
            c >= b - MARGIN || a >= d - MARGIN
        })
    };
    (!apart(&one, &two) && !apart(&two, &one)).then(|| (one[0] + one[1] + one[2]) / 3.0)
}
