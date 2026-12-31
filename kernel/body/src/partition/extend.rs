// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A solid divided by a surface body that ends inside of it and goes on in its own shape.
//!
//! Each face of the surface body gets the whole of its surface as far as the solid reaches: a plane, a whole cylinder,
//! cone, sphere or torus, and a spline surface goes on along its last pieces. All of them divide the solid. From the
//! places of the old faces on, the new ones count up to where the surface of a neighbour cuts them off. Rooms with
//! nothing between them but what does not count are one again.
//!
//! A spline surface goes on over the sides that are free edges inside the body; there it is refused when its polynomials
//! turn back. Over a side where a neighbour goes on smoothly it stays as it is: what came after it would divide the
//! body beside the neighbour. Over other sides it goes on if it can.

use super::{Partition, Piece, broken};
use crate::measure::{Place, Tree};
use crate::solid::bounds::Bounds;
use crate::solid::meet::Groups;
use crate::{Body, Mesh, Shapes, topology};
use geom::{DISTANCE, SplineSurface, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

/// By how much, in millimetres, a surface reaches beyond the solid.
const BEYOND: f64 = 1.0;

/// The whole of a surface as far as a box reaches.
fn reaching(surface: &Surface, number: u32, bounds: &Bounds) -> Result<Mesh> {
    let corners: Vec<Vec3> = (0..8)
        .map(|i| {
            let pick = |bit: u32, low: f64, high: f64| if i >> bit & 1 == 0 { low - BEYOND } else { high + BEYOND };
            let (low, high) = (bounds.low, bounds.high);
            Vec3::new(pick(0, low.x, high.x), pick(1, low.y, high.y), pick(2, low.z, high.z))
        })
        .collect();
    let range = |along: &dyn Fn(&Vec3) -> f64| {
        let all = corners.iter().map(along);
        all.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| (low.min(x), high.max(x)))
    };
    let (u, v) = match surface {
        Surface::Plane { frame } => (range(&|p| frame.local(*p).x), range(&|p| frame.local(*p).y)),
        Surface::Cylinder { frame, .. } => ((-PI, PI), range(&|p| frame.local(*p).z)),
        Surface::Cone { frame, radius, half_angle } => {
            // Only the side of the tip on which the radius is above 0
            let (low, high) = range(&|p| frame.local(*p).z);
            let tip = -radius / half_angle.tan();
            let v = if *half_angle > 0.0 { (low.max(tip), high) } else { (low, high.min(tip)) };
            if half_angle.tan() == 0.0 {
                ((-PI, PI), (low, high))
            } else if v.1 - v.0 <= 1e-6 {
                return Err(Error::refused("split: the cone of the knife does not reach the body"));
            } else {
                ((-PI, PI), v)
            }
        }
        Surface::Sphere { .. } => ((-PI, PI), (-FRAC_PI_2, FRAC_PI_2)),
        Surface::Torus { .. } => ((-PI, PI), (0.0, TAU)),
        Surface::Spline(spline) => (spline.domain_u(), spline.domain_v()),
    };
    let patch = surface.facets(u, v, DISTANCE, (&[], &[]))?;
    let surfaces = vec![number; patch.triangles.len()];
    Ok(Mesh { points: patch.points, triangles: patch.triangles, surfaces })
}

/// The parts of a solid behind a surface body and in front of it, when all free edges of the surface body go on in their
/// own shape, those of holes too. On each side the largest part comes first; neighbours have the same triangles in the
/// face between them. `None` when even so nothing is divided.
///
/// A spline surface goes on with the same polynomials, and gets a new entry in `Shapes` for it. Refused where these turn
/// back before they leave the solid.
pub fn split_extended(shapes: &mut Shapes, body: &Body, knife: &Body) -> Result<Option<[Vec<Body>; 2]>> {
    if !body.solid || knife.solid {
        return Err(Error::refused("split: this needs a solid, and a surface body as its knife"));
    }
    let (parts, knives) = extended(shapes, body, knife)?;
    let has = |t: u32, thing: u32| parts.shared(t).contains(&thing);
    let mut same = Groups::new(parts.cells.volume.len());
    for (t, &[front, back]) in parts.cells.beside.iter().enumerate() {
        if !knives.contains_key(&(t as u32)) && !has(t as u32, 0) {
            same.join(front, back);
        }
    }
    let mut lists: BTreeMap<u32, (Vec<u32>, f64, [f64; 2])> = BTreeMap::new();
    for room in parts.rooms_in(&[0], &[]) {
        let list = lists.entry(same.of(room + 1)).or_default();
        list.0.push(room);
        list.1 += parts.cells.volume[room as usize + 1];
    }
    for (&t, &forward) in &knives {
        for (i, &room) in parts.cells.beside[t as usize].iter().enumerate() {
            if let Some(list) = lists.get_mut(&same.of(room)) {
                // 0 is behind the knife
                list.2[usize::from((i == 0) == forward)] += super::skin::area(&parts.net.place(t as usize));
            }
        }
    }
    if lists.len() < 2 {
        return Ok(None);
    }
    let mut lists: Vec<_> = lists.into_values().collect();
    lists.sort_by(|a, b| (a.2[1] > a.2[0]).cmp(&(b.2[1] > b.2[0])).then(b.1.total_cmp(&a.1)));
    let rooms: Vec<Vec<u32>> = lists.iter().map(|list| list.0.clone()).collect();
    let mut result = [Vec::new(), Vec::new()];
    for (body, list) in parts.solids(shapes, &rooms)?.into_iter().zip(&lists) {
        result[usize::from(list.2[1] > list.2[0])].push(body);
    }
    Ok(Some(result))
}

/// A body divided by a surface body whose faces go on in their own shape: the partition, in which the body has the
/// number 0, and the triangles that divide it, each with whether its corners in rising order show the front.
fn extended(shapes: &mut Shapes, body: &Body, knife: &Body) -> Result<(Partition, BTreeMap<u32, bool>)> {
    let faces = topology(shapes, knife)?;
    let mut bounds = Bounds::of(&body.mesh.points);
    knife.mesh.points.iter().for_each(|&p| bounds.add(p));
    // Which faces have each side of the facets, and where their facets look there
    let mut shared: BTreeMap<[u32; 2], Vec<(usize, Vec3)>> = BTreeMap::new();
    for (i, face) in faces.faces.iter().enumerate() {
        for &t in &face.triangles {
            let corners = knife.mesh.triangles[t as usize];
            let [a, b, c] = corners.map(|i| knife.mesh.points[i as usize]);
            let normal = (b - a).cross(c - a).unit().unwrap_or(Vec3::ZERO);
            for side in sides_of(corners) {
                shared.entry(side).or_default().push((i, normal));
            }
        }
    }
    let inside = Inside::new(body)?;
    let mut whole: Vec<Body> = faces.faces.iter().map(|_| Body { mesh: Mesh::default(), solid: false }).collect();
    let is_spline: Vec<bool> =
        faces.faces.iter().map(|face| matches!(shapes.surfaces[face.surface as usize], Surface::Spline(_))).collect();
    // As far as the others reach, which in a turned plane is beyond the box: a spline surface that ends before them
    // lets a plane pass around it outside of the solid and come back
    let mut far = bounds;
    for (i, face) in faces.faces.iter().enumerate().filter(|(i, _)| !is_spline[*i]) {
        let number = face.surface;
        let mesh = reaching(&shapes.surfaces[number as usize], number, &bounds)?;
        mesh.points.iter().for_each(|&p| far.add(p));
        whole[i] = Body { mesh, solid: false };
    }
    for (i, face) in faces.faces.iter().enumerate().filter(|(i, _)| is_spline[*i]) {
        let Surface::Spline(spline) = &shapes.surfaces[face.surface as usize] else { continue };
        let joined = joined(&knife.mesh, &face.triangles, i, &shared);
        let way = |along_u, at_end| inside.way(spline, along_u, at_end, &joined);
        let longer = longer(spline, [&bounds, &far], &way)?;
        let number = shapes.surfaces.len() as u32;
        shapes.surfaces.push(Surface::Spline(Arc::new(longer)));
        let mesh = reaching(&shapes.surfaces[number as usize], number, &bounds)?;
        whole[i] = Body { mesh, solid: false };
    }
    // The faces of the knife as bodies of their own, so that a new face knows its old one. The facets of a spline surface
    // change with its ends, so those of old and new would cross everywhere: there the place tells.
    let old: Vec<Body> = faces
        .faces
        .iter()
        .map(|face| Body { mesh: crate::solid::part::picked(&knife.mesh, &face.triangles), solid: false })
        .collect();
    let mut beside: Vec<BTreeSet<u32>> = vec![BTreeSet::new(); old.len()];
    for edge in &faces.edges {
        if let [a, b] = edge.faces[..] {
            beside[a as usize].insert(b);
            beside[b as usize].insert(a);
        }
    }
    let count = old.len() as u32;
    let empty = Body { mesh: Mesh::default(), solid: false };
    let given = old.iter().zip(&is_spline).map(|(old, spline)| if *spline { &empty } else { old });
    let all: Vec<&Body> = [body].into_iter().chain(&whole).chain(given).collect();
    let parts = Partition::new(shapes, &all)?;
    let tags = |t: u32| &parts.net.lists[parts.net.tags[t as usize] as usize];
    let has = |t: u32, thing: u32| tags(t).iter().any(|tag| tag.thing == thing);
    let sides = super::cells::sides(&parts.net);
    let mut knives: BTreeMap<u32, bool> = BTreeMap::new();
    for face in 0..count {
        let own = 1 + face;
        let mut group = Groups::new(parts.net.triangles.len());
        for side in &sides {
            let mine: Vec<u32> = side.iter().map(|(_, t, _)| *t).filter(|&t| has(t, own)).collect();
            let cut = side.iter().any(|&(_, t, _)| beside[face as usize].iter().any(|&other| has(t, 1 + other)));
            for pair in mine.windows(2).filter(|_| !cut) {
                group.join(pair[0], pair[1]);
            }
        }
        let triangles = 0..parts.net.triangles.len() as u32;
        // Which way a face looks, seen from the corners in rising order
        let way = |t: u32, thing: u32| tags(t).iter().find(|tag| tag.thing == thing).is_some_and(|tag| tag.forward);
        let mut seeds = BTreeSet::new();
        let mut turned = false;
        if is_spline[face as usize] {
            let tree = Tree::new(&old[face as usize].mesh)?;
            let mut largest = 0.0;
            for t in triangles.clone().filter(|&t| has(t, own)) {
                let corners = parts.net.place(t as usize);
                let near = tree.nearest((corners[0] + corners[1] + corners[2]) / 3.0);
                let size = super::skin::area(&corners);
                if near.distance <= 2.0 * DISTANCE && size > largest {
                    largest = size;
                    seeds = BTreeSet::from([group.of(t)]);
                    let mesh = &old[face as usize].mesh;
                    let before = mesh.triangles[near.triangle as usize].map(|i| mesh.points[i as usize]);
                    let up = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]);
                    turned = (up(&corners).dot(up(&before)) > 0.0) != way(t, own);
                }
            }
        } else {
            for t in triangles.clone().filter(|&t| has(t, own) && has(t, 1 + count + face)) {
                seeds.insert(group.of(t));
                turned = way(t, own) != way(t, 1 + count + face);
            }
        }
        if seeds.is_empty() {
            return Err(broken("a face of the knife does not lie on its own surface".to_string()));
        }
        for t in triangles.filter(|&t| has(t, own) && seeds.contains(&group.of(t))) {
            knives.insert(t, way(t, own) != turned);
        }
    }
    Ok((parts, knives))
}

/// The parts of a surface body between the faces of a knife, the largest first: a surface body, or a solid that divides
/// with its skin. With `extend` a surface body as the knife goes on in its own shape. A knife that misses, or ends in the
/// edge, gives back the body alone. Refused when the knife meets the body and ends inside it without dividing it.
pub fn split_sheet(shapes: &mut Shapes, body: &Body, knife: &Body, extend: bool) -> Result<Vec<Body>> {
    if body.solid {
        return Err(Error::refused("split: the body is a solid, not a surface body"));
    }
    let (parts, knives) = if extend && !knife.solid {
        extended(shapes, body, knife)?
    } else {
        let parts = Partition::new(shapes, &[body, knife])?;
        let own = |t: u32| parts.shared(t).contains(&1).then_some((t, true));
        let knives = (0..parts.net.triangles.len() as u32).filter_map(own).collect();
        (parts, knives)
    };
    let own = |t: u32| parts.shared(t).contains(&0);
    let count = parts.net.triangles.len();
    let (mut before, mut after, mut meets) = (Groups::new(count), Groups::new(count), false);
    for side in super::cells::sides(&parts.net) {
        let mine: Vec<u32> = side.iter().map(|(_, t, _)| *t).filter(|&t| own(t)).collect();
        let crossed = side.iter().any(|(_, t, _)| !own(*t) && knives.contains_key(t));
        for pair in mine.windows(2) {
            before.join(pair[0], pair[1]);
            if crossed || knives.contains_key(&pair[0]) != knives.contains_key(&pair[1]) {
                meets = true;
            } else {
                after.join(pair[0], pair[1]);
            }
        }
    }
    let mut groups: BTreeMap<u32, Vec<Piece>> = BTreeMap::new();
    let mut old = BTreeSet::new();
    for piece in parts.pieces().into_iter().filter(|piece| piece.body == 0) {
        old.insert(before.of(piece.triangles[0]));
        groups.entry(after.of(piece.triangles[0])).or_default().push(piece);
    }
    if groups.len() == old.len() {
        if meets {
            return Err(Error::refused("split: the knife ends inside the surface body without dividing it"));
        }
        return Ok(vec![body.clone()]);
    }
    let mut made: Vec<(f64, Body)> = Vec::with_capacity(groups.len());
    for own in groups.values() {
        let area = own.iter().map(|piece| parts.area(piece)).sum();
        let bodies = parts.sheets(shapes, &own.iter().collect::<Vec<_>>())?;
        made.push((area, super::together(&bodies)));
    }
    made.sort_by(|a, b| b.0.total_cmp(&a.0));
    Ok(made.into_iter().map(|(_, body)| body).collect())
}

/// The sides of a triangle, each with its corners in rising order.
fn sides_of([a, b, c]: [u32; 3]) -> [[u32; 2]; 3] {
    [[a, b], [b, c], [c, a]].map(|[a, b]| [a.min(b), a.max(b)])
}

/// Where a place counts as on a side of the facets, in mm: the chords of an edge stay within `DISTANCE` of it.
const ON: f64 = 5.0 * DISTANCE;

/// Above this angle between the facets on both sides of an edge the faces meet at a crease. The facets of one smooth
/// surface turn by less than this unless its radius is below 0.5 mm.
const CREASE: f64 = 10.0;

/// The sides of the facets that a face has in common with others, each with whether the faces go on smoothly there.
fn joined(
    mesh: &Mesh,
    own: &[u32],
    face: usize,
    shared: &BTreeMap<[u32; 2], Vec<(usize, Vec3)>>,
) -> Vec<([Vec3; 2], bool)> {
    let mut found = Vec::new();
    for side in own.iter().flat_map(|&t| sides_of(mesh.triangles[t as usize])) {
        let Some(faces) = shared.get(&side) else { continue };
        let Some(&(_, normal)) = faces.iter().find(|(i, _)| *i == face) else { continue };
        let others = faces.iter().filter(|(i, _)| *i != face);
        if let Some(cos) = others.map(|(_, other)| normal.dot(*other).abs()).reduce(f64::max) {
            found.push((side.map(|i| mesh.points[i as usize]), cos >= CREASE.to_radians().cos()));
        }
    }
    found
}

/// How a spline surface goes on over one of its sides.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// A free edge inside the body: it has to.
    Has,
    /// Neither: it does if it can.
    May,
    /// A neighbour goes on smoothly: it does not.
    Not,
}

/// The body that is divided, to ask which places are inside of it.
struct Inside {
    bounds: Bounds,
    tree: Tree,
}

impl Inside {
    fn new(body: &Body) -> Result<Inside> {
        Ok(Inside { bounds: Bounds::of(&body.mesh.points).grown(ON), tree: Tree::new(&body.mesh)? })
    }

    /// Inside or on a solid; for a surface body, which has no inside, within its box.
    fn holds(&self, p: Vec3) -> bool {
        self.bounds.holds(p) && self.tree.place_apart(p) != Some(Place::Outside)
    }

    /// How the surface goes on over one side. `joined` are the sides of the facets that the face has with others.
    fn way(&self, surface: &SplineSurface, along_u: bool, at_end: bool, joined: &[([Vec3; 2], bool)]) -> Way {
        let (domain, across) =
            if along_u { (surface.domain_u(), surface.domain_v()) } else { (surface.domain_v(), surface.domain_u()) };
        let end = if at_end { domain.1 } else { domain.0 };
        let on = |p: Vec3, [a, b]: [Vec3; 2]| {
            let way = b - a;
            let t = ((p - a).dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            (a + way * t - p).length() <= ON
        };
        let mut found = Way::May;
        // Not the corners, where the sides of other neighbours begin
        for i in 1..64 {
            let x = across.0 + (across.1 - across.0) * f64::from(i) / 64.0;
            let p = if along_u { surface.point(end, x) } else { surface.point(x, end) };
            let mut there = joined.iter().filter(|(side, _)| on(p, *side)).peekable();
            if there.peek().is_none() {
                if self.holds(p) {
                    return Way::Has;
                }
            } else if there.any(|(_, smooth)| *smooth) {
                found = Way::Not;
            }
        }
        found
    }
}

/// A spline surface that goes on over its ends until it has left the first box, and the second one where it can, each
/// end as `way` says. The sides that have to are made longer first.
fn longer(surface: &SplineSurface, boxes: [&Bounds; 2], way: &dyn Fn(bool, bool) -> Way) -> Result<SplineSurface> {
    let mut sides = Vec::with_capacity(4);
    for along_u in [true, false] {
        if if along_u { surface.is_closed_u() } else { surface.is_closed_v() } {
            continue;
        }
        sides.extend([true, false].map(|at_end| (along_u, at_end, way(along_u, at_end))));
    }
    sides.retain(|side| side.2 != Way::Not);
    sides.sort_by_key(|side| side.2 != Way::Has);
    let mut whole = surface.clone();
    for (along_u, at_end, way) in sides {
        match one_side(&whole, boxes, along_u, at_end) {
            Ok(made) => whole = made,
            Err(error) if way == Way::Has => return Err(error),
            Err(_) => {}
        }
    }
    Ok(whole)
}

fn one_side(surface: &SplineSurface, boxes: [&Bounds; 2], along_u: bool, at_end: bool) -> Result<SplineSurface> {
    let [near, far] = boxes.map(|bounds| bounds.grown(BEYOND / 2.0));
    // The first length with which it has left the near box, in case that it turns back before it leaves the far one
    let mut enough = None;
    let turns = || Error::refused("split: the knife turns back when its spline surface is made longer");
    let domain = if along_u { surface.domain_u() } else { surface.domain_v() };
    let across = if along_u { surface.domain_v() } else { surface.domain_u() };
    let point = |s: &SplineSurface, along: f64, x: f64| if along_u { s.point(along, x) } else { s.point(x, along) };
    let size = domain.1 - domain.0;
    let mut by = size / 64.0;
    while by <= 64.0 * size {
        let made = extrapolated(surface, along_u, at_end, by);
        let Some(made) = made else { break };
        let (old, new) = if at_end { (domain.1, domain.1 + by) } else { (domain.0, domain.0 - by) };
        let places = (0..=32).map(|i| across.0 + (across.1 - across.0) * f64::from(i) / 32.0);
        // Its end is outside, and on the way there it does not turn back
        let (mut gone, mut left, mut back) = (true, true, false);
        for x in places {
            gone &= !far.holds(point(&made, new, x));
            left &= !near.holds(point(&made, new, x));
            let steps: Vec<Vec3> = (0..=16).map(|k| point(&made, old + (new - old) * f64::from(k) / 16.0, x)).collect();
            let ways: Vec<Vec3> = steps.windows(2).map(|pair| pair[1] - pair[0]).collect();
            back |= ways.iter().any(|way| way.dot(ways[0]) < 0.0);
        }
        if back {
            return enough.ok_or_else(turns);
        }
        if gone {
            return Ok(made);
        }
        if left && enough.is_none() {
            enough = Some(made);
        }
        by *= 2.0;
    }
    enough.ok_or_else(|| {
        Error::refused("split: the spline surface of the knife does not leave the body when it is made longer")
    })
}

/// The same surface with a piece more at one end, on the polynomials of its last one. `None` when a weight falls to 0.
///
/// The new points are the values of the polar form (blossom) of the last piece, L. Ramshaw, "Blossoms are polar forms",
/// 1989.
fn extrapolated(surface: &SplineSurface, along_u: bool, at_end: bool, by: f64) -> Option<SplineSurface> {
    let (degree, knots) =
        if along_u { (surface.degree_u, &surface.knots_u) } else { (surface.degree_v, &surface.knots_v) };
    let count_v = surface.knots_v.len() - surface.degree_v - 1;
    let count_u = surface.knots_u.len() - surface.degree_u - 1;
    let (rows, long) = if along_u { (count_v, count_u) } else { (count_u, count_v) };
    // From the other end it is the same with the knots counted backwards
    let own: Vec<f64> = if at_end { knots.clone() } else { knots.iter().rev().map(|k| -k).collect() };
    let end = own[long];
    let last = (0..long).rev().find(|&i| own[i] < end)?;
    let mut lines = Vec::with_capacity(rows);
    for row in 0..rows {
        let mut line: Vec<[f64; 4]> = (0..long)
            .map(|i| {
                let i = if at_end { i } else { long - 1 - i };
                let at = if along_u { i * count_v + row } else { row * count_v + i };
                let (p, w) = (surface.points[at], surface.weights.get(at).copied().unwrap_or(1.0));
                [p.x * w, p.y * w, p.z * w, w]
            })
            .collect();
        let polar = |steps: usize| {
            let mut d: Vec<[f64; 4]> = line[last - degree..=last].to_vec();
            for r in 1..=degree {
                let x = if r > degree - steps { end + by } else { end };
                for j in (r..=degree).rev() {
                    let i = last - degree + j;
                    let (low, high) = (own[i], own[i + degree + 1 - r]);
                    let t = (x - low) / (high - low);
                    d[j] = [0, 1, 2, 3].map(|k| d[j - 1][k] * (1.0 - t) + d[j][k] * t);
                }
            }
            d[degree]
        };
        let more: Vec<[f64; 4]> = (1..=degree).map(polar).collect();
        line.extend(more);
        if line.iter().any(|p| p[3] <= 0.0) {
            return None;
        }
        lines.push(line);
    }
    let mut longer = own[..long + degree].to_vec();
    longer.extend(vec![end + by; degree + 1]);
    let new_long = long + degree;
    if !at_end {
        longer = longer.iter().rev().map(|k| -k).collect();
        lines.iter_mut().for_each(|line| line.reverse());
    }
    let mut made = surface.clone();
    if along_u {
        made.knots_u = longer
    } else {
        made.knots_v = longer
    }
    let (new_u, new_v) = if along_u { (new_long, rows) } else { (rows, new_long) };
    let at = |u: usize, v: usize| if along_u { lines[v][u] } else { lines[u][v] };
    let all: Vec<[f64; 4]> = (0..new_u).flat_map(|u| (0..new_v).map(move |v| (u, v))).map(|(u, v)| at(u, v)).collect();
    made.points = all.iter().map(|p| Vec3::new(p[0], p[1], p[2]) / p[3]).collect();
    if !surface.weights.is_empty() {
        made.weights = all.iter().map(|p| p[3]).collect();
    }
    Some(made)
}
