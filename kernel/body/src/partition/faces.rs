// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces that are divided along the lines in which other bodies meet them.
//!
//! A face is the triangles of one surface that hang together. So the parts of a divided face get numbers of their own in
//! `Shapes`, for the same surface, and the line between them is stored as a border, because two equal surfaces do not
//! tell where it is.

use super::follow::joined;
use super::rims::{ALONG, Course};
use super::skin::{self, NOBODY, Tile};
use super::{Partition, broken};
use crate::measure::Tree;
use crate::solid::meet::Groups;
use crate::{Body, Border, Mesh, Shapes, Topology, solid, topology};
use geom::{Curve, Segment, Surface};
use num::{Error, Result, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// The number of a surface once more, for a part of a face. The borders of the old one count for the new one, too.
fn again(shapes: &mut Shapes, old: u32) -> u32 {
    let new = shapes.surfaces.len() as u32;
    shapes.surfaces.push(shapes.surfaces[old as usize].clone());
    let borders: Vec<Border> = shapes
        .borders
        .iter()
        .filter(|border| border.surfaces.contains(&old))
        .map(|border| {
            let [a, b] = border.surfaces;
            let other = if a == old { b } else { a };
            Border { surfaces: [other.min(new), other.max(new)], curve: border.curve.clone() }
        })
        .collect();
    shapes.borders.extend(borders);
    new
}

/// The body with each face of `faces` (numbers in `topology`; none for all faces) divided where `knives` meet it. Solids
/// divide with their skin, surface bodies with their faces. `along` are curves that lie on the faces: where one of them
/// runs along a new edge it is that edge, otherwise the edge is where the surfaces cross.
///
/// The parts of a face have the same surface under different numbers of `Shapes`; the largest part keeps the old one.
/// Refused when no face is divided. A knife that ends inside a face without coming back to itself divides nothing.
pub fn split_faces(
    shapes: &mut Shapes,
    body: &Body,
    topology: &Topology,
    faces: &[u32],
    knives: &[&Body],
    along: &[Segment],
) -> Result<Body> {
    if let Some(face) = faces.iter().find(|face| topology.faces.len() <= **face as usize) {
        return Err(Error::argument(format!("split_faces: there is no face {face}")));
    }
    solid::sound(&body.mesh).map_err(|what| Error::argument(format!("split_faces: the body {what}")))?;
    let count = body.mesh.triangles.len();
    if topology.faces.iter().any(|face| face.triangles.iter().any(|&t| count <= t as usize)) {
        return Err(Error::argument("split_faces: the topology does not belong to this body"));
    }
    let all: Vec<&Body> = [body].into_iter().chain(knives.iter().copied()).collect();
    let parts = Partition::new(shapes, &all)?;
    let mut pieces = parts.pieces();
    pieces.retain(|piece| piece.body == 0);
    // The face that a piece was cut from
    let mut face_of = vec![0; body.mesh.triangles.len()];
    for (number, face) in topology.faces.iter().enumerate() {
        face.triangles.iter().for_each(|&t| face_of[t as usize] = number as u32);
    }
    let tree = Tree::new(&body.mesh)?;
    let mut of_face: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (number, piece) in pieces.iter().enumerate() {
        let largest = piece.triangles.iter().copied().max_by(|&s, &t| {
            let size = |t: u32| skin::area(&parts.net.place(t as usize));
            size(s).total_cmp(&size(t)).then(t.cmp(&s))
        });
        let [a, b, c] = parts.net.place(largest.unwrap_or(0) as usize);
        let face = face_of[tree.nearest((a + b + c) / 3.0).triangle as usize];
        of_face.entry(face).or_default().push(number);
    }
    let mut number: BTreeMap<u32, u32> = BTreeMap::new();
    let mut divided = Vec::new();
    for (face, mut own) in of_face {
        own.sort_by(|&i, &j| parts.area(&pieces[j]).total_cmp(&parts.area(&pieces[i])).then(i.cmp(&j)));
        let wanted = faces.is_empty() || faces.contains(&face);
        for (place, &i) in own.iter().enumerate() {
            let old = pieces[i].surface;
            let new = if place > 0 && wanted { again(shapes, old) } else { old };
            number.extend(pieces[i].triangles.iter().map(|&t| (t, new)));
        }
        if own.len() > 1 && wanted {
            divided.push(own);
        }
    }
    if divided.is_empty() {
        return Err(Error::refused("split_faces: nothing goes all the way through one of the faces"));
    }
    parts.store_borders(shapes, &number, along)?;
    if !body.solid {
        parts.store_rims(shapes, &number)?;
    }
    let result = parts.renumbered(shapes, &number, body.solid)?;
    // The faces have to be the old ones, only more of them
    let (old, new) = (topology.faces.iter().map(|f| f.area).sum::<f64>(), self::topology(shapes, &result)?);
    let area: f64 = new.faces.iter().map(|face| face.area).sum();
    if (area - old).abs() > 1e-6 * old
        || new.faces.len() < topology.faces.len() + divided.iter().map(|d| d.len() - 1).sum::<usize>()
    {
        return Err(broken(format!("the divided faces have the area {area}, not {old}")));
    }
    Ok(result)
}

impl Partition {
    /// The first body again, with other surfaces for its triangles.
    fn renumbered(&self, shapes: &Shapes, number: &BTreeMap<u32, u32>, solid: bool) -> Result<Body> {
        let forward = |t: u32| {
            let list = &self.net.lists[self.net.tags[t as usize] as usize];
            list.iter().any(|tag| tag.thing == 0 && tag.forward)
        };
        let tiles = number.iter().map(|(&t, &surface)| {
            let [a, b, c] = self.net.triangles[t as usize];
            let corners = if forward(t) { [a, b, c] } else { [a, c, b] };
            Tile { corners, owners: if solid { [NOBODY, 0] } else { [0, 0] }, surface }
        });
        let mut pool = self.net.pool.clone();
        let tiles = skin::simpler(&mut pool, &shapes.surfaces, tiles.collect());
        let mesh = if solid {
            skin::solid(&pool, &tiles, 0).map_err(broken)?
        } else {
            let parts: Vec<Body> =
                skin::sheets(&pool, &tiles).into_iter().map(|mesh| Body { mesh, solid: false }).collect();
            super::together(&parts).mesh
        };
        Ok(Body { mesh, solid })
    }

    /// Stores the edges between parts of the first body that have the same surface under different numbers.
    fn store_borders(&self, shapes: &mut Shapes, number: &BTreeMap<u32, u32>, along: &[Segment]) -> Result<()> {
        let sides = super::cells::sides(&self.net);
        let mut lines: BTreeMap<[u32; 2], Vec<usize>> = BTreeMap::new();
        for (i, side) in sides.iter().enumerate() {
            let own: Vec<u32> = side.iter().filter_map(|(_, t, _)| number.get(t).copied()).collect();
            if let [a, b] = own[..]
                && a != b
                && shapes.surfaces[a as usize] == shapes.surfaces[b as usize]
            {
                lines.entry([a.min(b), a.max(b)]).or_default().push(i);
            }
        }
        let courses: Vec<Course> = along.iter().map(Course::new).collect();
        let mut stored = Vec::new();
        for (surfaces, line) in lines {
            let mut left: Vec<[u32; 2]> = Vec::new();
            let mut used: BTreeSet<usize> = BTreeSet::new();
            // Edges between parts of a face that was divided before
            let old: Vec<Course> = shapes
                .borders
                .iter()
                .filter(|border| border.surfaces == surfaces)
                .map(|border| Course::new(&border.curve))
                .collect();
            for ends in line.iter().map(|&i| self.ends(&sides[i])) {
                let places = ends.map(|i| self.net.pool.at(i));
                if old.iter().any(|curve| curve.beside(places) <= ALONG) {
                    continue;
                }
                let far = courses.iter().enumerate().map(|(i, curve)| (i, curve.beside(places)));
                match far.min_by(|a, b| a.1.total_cmp(&b.1)).filter(|best| best.1 <= ALONG) {
                    Some((i, _)) => {
                        used.insert(i);
                    }
                    None => left.push(ends),
                }
            }
            stored.extend(used.into_iter().map(|i| Border { surfaces, curve: along[i].clone() }));
            if left.is_empty() {
                continue;
            }
            let points: BTreeSet<u32> = left.into_iter().flatten().collect();
            let curves = self.crossing(shapes, &points, (0, surfaces[0]), &|t| number.get(&t) == Some(&surfaces[0]))?;
            stored.extend(curves.into_iter().map(|curve| Border { surfaces, curve }));
        }
        shapes.borders.extend(stored);
        Ok(())
    }

    fn ends(&self, side: &[(f64, u32, bool)]) -> [u32; 2] {
        // The first two triangles of a side have its ends in common and nothing else
        let [a, b] = [side[0].1, side[1].1].map(|t| self.net.triangles[t as usize]);
        let mut common = a.into_iter().filter(|i| b.contains(i));
        [common.next().unwrap_or(a[0]), common.next().unwrap_or(a[1])]
    }

    /// The exact curves in which other bodies meet a surface of a body along the given points. `own` are the triangles of
    /// that surface that count.
    ///
    /// The lines divide the triangles beside them into strips. One strip of the surface and one of another body meet
    /// like two faces of a body, and the curve is the edge between them.
    pub(super) fn crossing(
        &self,
        shapes: &Shapes,
        points: &BTreeSet<u32>,
        (body, surface): (u32, u32),
        own: &dyn Fn(u32) -> bool,
    ) -> Result<Vec<Segment>> {
        // The triangles at the points: the surface of each, and if it belongs to `own`
        let mut near: Vec<(u32, u32, bool)> = Vec::new();
        for (t, corners) in self.net.triangles.iter().enumerate() {
            if !corners.iter().any(|i| points.contains(i)) {
                continue;
            }
            let list = &self.net.lists[self.net.tags[t] as usize];
            if own(t as u32) {
                near.push((t as u32, surface, true));
            } else if list.iter().all(|tag| tag.thing != body) {
                near.push((t as u32, list[0].surface, false));
            }
        }
        let mut sides: BTreeMap<[u32; 2], [Vec<u32>; 2]> = BTreeMap::new();
        for (i, &(t, _, is_own)) in near.iter().enumerate() {
            let [a, b, c] = self.net.triangles[t as usize];
            for [a, b] in [[a, b], [b, c], [c, a]] {
                sides.entry([a.min(b), a.max(b)]).or_default()[usize::from(!is_own)].push(i as u32);
            }
        }
        let is_line = |ends: &[u32; 2], at: &[Vec<u32>; 2]| {
            ends.iter().all(|i| points.contains(i)) && at.iter().all(|at| !at.is_empty())
        };
        let mut open: BTreeSet<[u32; 2]> = sides.iter().filter(|(e, at)| is_line(e, at)).map(|(e, _)| *e).collect();
        // Around the end of a line the triangles go from one side of it to the other: there they do not count
        let mut count: BTreeMap<u32, u32> = BTreeMap::new();
        open.iter().flatten().for_each(|&i| *count.entry(i).or_default() += 1);
        let counts = |i: usize| {
            let corners = self.net.triangles[near[i].0 as usize];
            corners.iter().any(|c| count.get(c).is_some_and(|&n| n > 1))
                || [[0, 1], [1, 2], [2, 0]]
                    .iter()
                    .any(|&[a, b]| open.contains(&[corners[a].min(corners[b]), corners[a].max(corners[b])]))
        };
        let counted: Vec<bool> = (0..near.len()).map(counts).collect();
        let mut strips = Groups::new(near.len());
        for at in sides.iter().filter(|(ends, _)| !open.contains(*ends)).flat_map(|(_, at)| at) {
            if let [a, b] = at[..]
                && counted[a as usize]
                && counted[b as usize]
            {
                strips.join(a, b);
            }
        }
        let strips: Vec<u32> = (0..near.len() as u32).map(|i| strips.of(i)).collect();
        // Pairs of strips and the lines at which only these two meet
        let mut pairs: BTreeMap<[u32; 2], Vec<[u32; 2]>> = BTreeMap::new();
        for ends in &open {
            let [ours, others] = [0, 1].map(|k| -> Vec<u32> {
                let all: Vec<u32> = sides[ends][k].iter().map(|&i| strips[i as usize]).collect();
                all.iter().copied().filter(|a| all.iter().filter(|b| *b == a).count() == 1).collect()
            });
            for a in ours {
                others.iter().for_each(|&b| pairs.entry([a, b]).or_default().push(*ends));
            }
        }
        let mut pairs: Vec<([u32; 2], Vec<[u32; 2]>)> = pairs.into_iter().collect();
        pairs.sort_by_key(|pair| std::cmp::Reverse(pair.1.len()));
        let place = |ends: [u32; 2]| ends.map(|i| self.net.pool.at(i));
        let mut found = Vec::new();
        for (pair, lines) in pairs {
            if !lines.iter().any(|ends| open.contains(ends)) {
                continue;
            }
            let tiles: Vec<Tile> = (0..near.len())
                .filter(|&i| counted[i] && pair.contains(&strips[i]))
                .map(|i| near[i])
                .map(|(t, surface, _)| Tile { corners: self.net.triangles[t as usize], owners: [0, 0], surface })
                .collect();
            for mesh in skin::sheets(&self.net.pool, &tiles) {
                let body = Body { mesh, solid: false };
                let parts = topology(shapes, &body)?;
                for edge in &parts.edges {
                    let [a, b] = edge.faces[..] else { continue };
                    let numbers = [a, b].map(|face| parts.faces[face as usize].surface);
                    if !numbers.contains(&surface) || numbers[0] == numbers[1] {
                        continue;
                    }
                    let before = open.len();
                    let course = Course::new(&edge.curve);
                    for ends in &lines {
                        if open.contains(ends) && course.beside(place(*ends)) <= ALONG {
                            open.remove(ends);
                        }
                    }
                    if open.len() < before {
                        found.push(edge.curve.clone());
                    }
                }
            }
        }
        if found.is_empty() || !open.is_empty() {
            let text = "the curve in which two faces divide each other here";
            return Err(Error::missing(text, "sheet-booleans"));
        }
        Ok(joined(found))
    }
}

/// The exact curves in which the faces of two bodies cross. What they have in common as an area has none.
pub fn crossings(shapes: &Shapes, a: &Body, b: &Body) -> Result<Vec<Segment>> {
    let parts = Partition::new(shapes, &[a, b])?;
    let tags = |t: u32| &parts.net.lists[parts.net.tags[t as usize] as usize];
    let has = |t: u32, thing: u32| tags(t).iter().any(|tag| tag.thing == thing);
    // The lines by the surface of the first body that they lie on
    let mut lines: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for side in super::cells::sides(&parts.net) {
        let on = |thing: u32| side.iter().filter(|(_, t, _)| has(*t, thing)).count();
        if on(0) == 0 || on(1) == 0 || side.iter().any(|(_, t, _)| has(*t, 0) && has(*t, 1)) {
            continue;
        }
        let first = side.iter().find_map(|(_, t, _)| tags(*t).iter().find(|tag| tag.thing == 0));
        lines.entry(first.map_or(0, |tag| tag.surface)).or_default().extend(parts.ends(&side));
    }
    let mut found = Vec::new();
    for (surface, points) in lines {
        let own = |t: u32| tags(t).iter().any(|tag| tag.thing == 0 && tag.surface == surface);
        found.extend(parts.crossing(shapes, &points, (0, surface), &own)?);
    }
    Ok(found)
}

/// Bodies that touch, with one common face wherever two of them do: both have it with the same triangles, the same corners
/// and a number of its own in `Shapes`, as a net for a simulation needs it. The bodies must not share any room.
pub fn with_common_faces(shapes: &mut Shapes, bodies: &[&Body]) -> Result<(Vec<Body>, Vec<Shared>)> {
    if let Some(i) = bodies.iter().position(|body| !body.solid) {
        return Err(Error::refused(format!("with_common_faces: body {} is a surface body", i + 1)));
    }
    let parts = Partition::new(shapes, bodies)?;
    let rooms = parts.rooms();
    if let Some(room) = rooms.iter().find(|room| room.inside.len() > 1) {
        let [a, b] = [room.inside[0] + 1, room.inside[1] + 1];
        return Err(Error::refused(format!(
            "with_common_faces: bodies {a} and {b} have {} mm³ in common",
            room.volume
        )));
    }
    let owner: Vec<u32> =
        [NOBODY].into_iter().chain(rooms.iter().map(|r| r.inside.first().copied().unwrap_or(NOBODY))).collect();
    let mut number: BTreeMap<u32, u32> = BTreeMap::new();
    let mut shared: Vec<Shared> = Vec::new();
    // Parts of a face: what one pair of bodies shares, and what one body has alone
    let mut kept: BTreeSet<u32> = BTreeSet::new();
    for piece in parts.pieces() {
        if piece.triangles.iter().all(|t| number.contains_key(t)) {
            continue;
        }
        let new = if let [a, b] = piece.shared[..] {
            let new = if kept.insert(piece.surface) { piece.surface } else { again(shapes, piece.surface) };
            let old = shared.iter_mut().find(|other| other.surface == new);
            debug_assert!(old.is_none());
            shared.push(Shared { bodies: [a, b], surface: new });
            new
        } else {
            NOBODY
        };
        number.extend(piece.triangles.iter().map(|&t| (t, new)));
    }
    // What is not shared keeps its number where no shared part has taken it
    let mut left: BTreeMap<u32, u32> = BTreeMap::new();
    for piece in parts.pieces().iter().filter(|piece| piece.shared.len() == 1) {
        let new = *left.entry(piece.surface).or_insert_with(|| {
            if kept.contains(&piece.surface) { again(shapes, piece.surface) } else { piece.surface }
        });
        number.extend(piece.triangles.iter().map(|&t| (t, new)));
    }
    parts.store_common_borders(shapes, &number)?;
    let tiles = number.iter().map(|(&t, &surface)| {
        let owners = parts.cells.beside[t as usize].map(|room| owner[room as usize]);
        Tile { corners: parts.net.triangles[t as usize], owners, surface }
    });
    let mut pool = parts.net.pool.clone();
    let tiles = skin::simpler(&mut pool, &shapes.surfaces, tiles.collect());
    let mut made = Vec::with_capacity(bodies.len());
    for i in 0..bodies.len() as u32 {
        let mesh = skin::solid(&pool, &tiles, i).map_err(broken)?;
        mesh.check().map_err(broken)?;
        made.push(Body { mesh, solid: true });
    }
    Ok((made, shared))
}

/// A face that two bodies have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shared {
    /// The places of the bodies in their list, the smaller one first.
    pub bodies: [u32; 2],
    /// The number of its surface in `Shapes`. No other face of the two has it.
    pub surface: u32,
}

impl Partition {
    /// The borders between parts of one surface, as `store_borders`, where any of the bodies can be the knife: the edge
    /// is then where the surface crosses another face of the body that ends there.
    fn store_common_borders(&self, shapes: &mut Shapes, number: &BTreeMap<u32, u32>) -> Result<()> {
        let mut lines: BTreeMap<[u32; 2], BTreeSet<u32>> = BTreeMap::new();
        let sides = super::cells::sides(&self.net);
        for side in &sides {
            let mut own: Vec<(u32, u32)> = side.iter().map(|&(_, t, _)| (number[&t], t)).collect();
            own.sort_unstable();
            own.dedup_by_key(|entry| entry.0);
            for (i, &(a, _)) in own.iter().enumerate() {
                for &(b, _) in &own[i + 1..] {
                    if shapes.surfaces[a as usize] == shapes.surfaces[b as usize] {
                        lines.entry([a, b]).or_default().extend(self.ends(side));
                    }
                }
            }
        }
        for (surfaces, points) in lines {
            let mut found: Vec<Segment> = Vec::new();
            for side in [0, 1] {
                let mut tiles: Vec<Tile> = Vec::new();
                for (t, corners) in self.net.triangles.iter().enumerate() {
                    let own = number[&(t as u32)];
                    if !corners.iter().any(|i| points.contains(i)) {
                        continue;
                    }
                    let tile = Tile { corners: *corners, owners: [0, 0], surface: own };
                    let ground = &shapes.surfaces[surfaces[0] as usize];
                    if own == surfaces[0]
                        || shapes.surfaces[own as usize] != *ground && self.is_in_front(ground, t) == (side == 0)
                    {
                        tiles.push(tile);
                    }
                }
                for mesh in skin::sheets(&self.net.pool, &tiles) {
                    let body = Body { mesh, solid: false };
                    let parts = topology(shapes, &body)?;
                    for edge in &parts.edges {
                        let numbers: Vec<u32> = edge.faces.iter().map(|&f| parts.faces[f as usize].surface).collect();
                        if numbers.len() == 2 && numbers.contains(&surfaces[0]) && numbers[0] != numbers[1] {
                            found.push(edge.curve.clone());
                        }
                    }
                }
            }
            shapes.borders.extend(found.into_iter().map(|curve| Border { surfaces, curve }));
        }
        Ok(())
    }

    fn is_in_front(&self, ground: &Surface, t: usize) -> bool {
        let height = |p: Vec3| {
            let foot = ground.nearest(p);
            ground.normal(foot.u, foot.v).unwrap_or(Vec3::Z).dot(p - ground.point(foot.u, foot.v))
        };
        self.net.place(t).map(height).into_iter().fold(0.0, |most: f64, h| if h.abs() > most.abs() { h } else { most })
            > 0.0
    }
}

/// The face that two bodies share, as a surface body that looks out of the given one.
pub fn common_face(shapes: &mut Shapes, body: &Body, shared: &Shared) -> Result<Body> {
    let topology = topology(shapes, body)?;
    let own = (0..topology.faces.len() as u32).filter(|&face| topology.faces[face as usize].surface == shared.surface);
    faces_alone(shapes, body, &topology, &own.collect::<Vec<_>>())
}

/// Some faces of a body as a surface body, with the same triangles. The numbers are those of `topology`. Their edges
/// are stored in `shapes`, where they become free.
pub fn faces_alone(shapes: &mut Shapes, body: &Body, topology: &Topology, faces: &[u32]) -> Result<Body> {
    solid::sound(&body.mesh).map_err(|what| Error::argument(format!("faces_alone: the body {what}")))?;
    let mut triangles = Vec::new();
    for &face in faces {
        let face = topology.faces.get(face as usize);
        let face = face.ok_or_else(|| Error::argument("faces_alone: there is no such face"))?;
        triangles.extend_from_slice(&face.triangles);
    }
    triangles.sort_unstable();
    triangles.dedup();
    if triangles.last().is_some_and(|&t| body.mesh.triangles.len() <= t as usize) {
        return Err(Error::argument("faces_alone: the topology does not belong to this body"));
    }
    for edge in &topology.edges {
        let own: Vec<u32> = edge.faces.iter().copied().filter(|face| faces.contains(face)).collect();
        if let [face] = own[..]
            && !matches!(edge.curve.curve, Curve::Line { .. })
        {
            let surface = topology.faces[face as usize].surface;
            let border = Border { surfaces: [surface; 2], curve: edge.curve.clone() };
            if !shapes.borders.contains(&border) {
                shapes.borders.push(border);
            }
        }
    }
    let mesh: Mesh = crate::solid::part::picked(&body.mesh, &triangles);
    Ok(Body { mesh, solid: false })
}
