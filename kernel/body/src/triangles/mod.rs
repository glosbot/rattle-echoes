// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles as fine as one wants, for a printer, a picture, a machine or a calculation, made anew from the exact faces and
//! edges. The mesh of the body itself, which cutting and joining work on, stays as it is.
//!
//! 1. Every edge is divided once (`lines`), by its bend, the turn of the faces beside it, and what lies near it.
//! 2. A face with two borders around its surface, or with four sides, gets regular rows (`grid`). Every other one is laid
//!    out on its flat map (`chart`), filled between the points of its borders, and divided until it holds the limits
//!    (`net`, `refine`). When that needs closer points on an edge, both faces beside it are made again.
//! 3. Corners get their normals and parameters (`part`), pairs of triangles become four-sided pieces (`quads`).
//! 4. The result is measured (`found`): the limits are what was wanted, `Found` is what came out.

mod ball;
mod chart;
mod clear;
mod found;
mod grid;
mod inner;
mod kept;
mod knit;
mod lines;
mod net;
mod part;
mod quads;
mod refine;
mod use_of;
mod wanted;
mod whole;
mod work;

use crate::{Body, Mesh, Shapes, Topology};
use chart::{Border, chart};
use geom::Surface;
use lines::Lines;
use net::{NONE, Net};
use num::{Error, Fault, Result, Vec3};
use part::{OWN, Part, Spot};
use refine::{Refined, Wanted};
use std::collections::{BTreeMap, BTreeSet};
use work::pieces;

pub use found::Found;
pub use use_of::{Middles, Texture};
pub use wanted::{Fineness, Finer, Pattern, Steps, Where};

/// The most pieces that one call makes. They take about 3 GB.
const MOST: usize = 40_000_000;
/// How often faces ask for closer points on their edges.
const ROUNDS: usize = 24;

/// A corner of the pieces of one face. Neighbouring faces have corners of their own at the same point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// Its number in `Triangles::points`.
    pub point: u32,
    /// The number of its face in the topology.
    pub face: u32,
    /// The normal of the exact surface there, out of the body. At the tip of a cone every triangle has a corner with the
    /// direction of its own middle.
    pub normal: Vec3,
    /// The parameters u and v on the surface of the face. Where the surface closes they go on, so that no triangle
    /// reaches back over a whole turn, and a point on the seam has a corner on each side.
    pub at: [f64; 2],
}

/// The pieces of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Triangles {
    /// Every point once, in millimetres. All lie on the exact surfaces and edges.
    pub points: Vec<Vec3>,
    /// The corners, face by face.
    pub corners: Vec<Corner>,
    /// Three numbers of `corners` each, counter-clockwise when seen from outside, face by face.
    pub triangles: Vec<[u32; 3]>,
    /// Four numbers of `corners` each; empty without `Pattern::Quads`.
    pub quads: Vec<[u32; 4]>,
    /// For every face of the topology how many triangles and four-sided pieces come before it, and at the end their
    /// number: face i has the triangles from `faces[i][0]` to `faces[i + 1][0]`.
    pub faces: Vec<[u32; 2]>,
    /// For every edge of the topology the points along it, from its start to its end. A closed one ends with the first
    /// again. The pieces on both sides run along the same points.
    pub lines: Vec<Vec<u32>>,
    /// Pairs of faces that touch away from their edges, as a ball that lies on a plane does: near such a place their
    /// triangles can reach through each other by up to 0.001 mm.
    pub touching: Vec<[u32; 2]>,
    /// What came out.
    pub found: Found,
}

/// The triangles of a body with this topology, as fine as `fineness` says. A solid gives a closed net without cracks. An
/// empty body has none.
///
/// Where round walls lie closer together than the distance, their triangles would go through each other. There they
/// are made finer until they do not. Faces that touch still do so at half the distance of the body's own mesh, 0.001 mm;
/// `Triangles::touching` names them. With `Fineness::steps` such a body is refused.
///
/// Refused when a limit means nothing. An `Argument` when the topology is that of another body. A `Limit` when more than
/// 40 million triangles were needed. `Missing` for a face that has no flat map and has to be finer than the mesh of the
/// body, 0.002 mm.
pub fn triangles(shapes: &Shapes, body: &Body, topology: &Topology, fineness: &Fineness) -> Result<Triangles> {
    fineness.check(topology.faces.len(), topology.edges.len())?;
    let is_other = |face: &crate::Face| {
        let fits = |t: &u32| body.mesh.surfaces.get(*t as usize) == Some(&face.surface);
        shapes.surfaces.len() <= face.surface as usize || !face.triangles.first().is_some_and(fits)
    };
    let all: usize = topology.faces.iter().map(|face| face.triangles.len()).sum();
    if all != body.mesh.triangles.len() || topology.faces.iter().any(is_other) {
        return Err(Error::argument("this is the topology of another body"));
    }
    not_too_many(body, topology, fineness)?;
    let mut work = Work::new(shapes, body, topology, fineness)?;
    work.make()?;
    let mut distance = fineness.distance;
    let found = loop {
        // Each round halves the distance where walls go through each other
        let faces = clear::crossing(&work);
        if !faces.is_empty() && fineness.steps.is_some() {
            return Err(Error::refused(format!(
                "with so few steps the triangles of the faces {} and {} go through each other",
                faces[0][0], faces[0][1]
            )));
        }
        if !faces.is_empty() && distance > geom::DISTANCE * 0.5 {
            distance = (distance * 0.5).max(geom::DISTANCE * 0.5);
            work.closer(&faces, distance)?;
            work.make()?;
            continue;
        }
        work.touching = faces;
        // The faces were made by looks at a few places of each triangle. Now the farthest places are sought
        let found = work.measure();
        if !work.tighten(&found)? {
            break found;
        }
        work.make()?;
    };
    work.finish(found)
}

/// The same body in several degrees of fineness, for a picture that needs fewer triangles the farther away it is. Each is
/// a whole result of its own; `Triangles::found` says how far it lies from the shape.
pub fn levels(shapes: &Shapes, body: &Body, topology: &Topology, all: &[Fineness]) -> Result<Vec<Triangles>> {
    all.iter().map(|fineness| triangles(shapes, body, topology, fineness)).collect()
}

/// The coarsest of these levels whose triangles lie no farther from the shape than `distance`, in millimetres: for a
/// picture the size of half a dot there. When none does, the finest.
pub fn level_within(levels: &[Triangles], distance: f64) -> Option<usize> {
    let count = |i: &usize| levels[*i].triangles.len() + 2 * levels[*i].quads.len();
    let fits = (0..levels.len()).filter(|i| levels[*i].found.distance <= distance).min_by_key(count);
    let nearest = |a: &usize, b: &usize| levels[*a].found.distance.total_cmp(&levels[*b].found.distance);
    fits.or_else(|| (0..levels.len()).min_by(nearest))
}

/// Refuses sides so short that the area alone needs too many triangles, before they are made. The largest triangle with
/// such sides has three equal ones.
fn not_too_many(body: &Body, topology: &Topology, fineness: &Fineness) -> Result<()> {
    let mut count = 0.0;
    for (number, face) in topology.faces.iter().enumerate() {
        let finer =
            fineness.finer.iter().filter(|finer| finer.at == Where::Face(number as u32)).map(|finer| finer.longest);
        let longest = finer.fold(fineness.longest, f64::min);
        if longest.is_finite() {
            let area = |t: &u32| {
                let [a, b, c] = body.mesh.triangles[*t as usize].map(|i| body.mesh.points[i as usize]);
                wanted::size((b - a).cross(c - a)) * 0.5
            };
            count += face.triangles.iter().map(area).sum::<f64>() / (longest * longest * 3f64.sqrt() * 0.25);
        }
    }
    if count > MOST as f64 * 1.001 {
        return Err(Error::limit(format!("{count:.0} triangles or more; {MOST} are the most")));
    }
    Ok(())
}

/// What one face has come to.
enum Made {
    Part(Box<Part>),
    /// These edges need closer points first.
    Closer(Vec<u32>),
    /// The face has no flat map, or none on which its borders do not cross.
    Without(Error),
}

/// The work on one body.
struct Work<'a> {
    shapes: &'a Shapes,
    body: &'a Body,
    topology: &'a Topology,
    fineness: &'a Fineness,
    lines: Lines<'a>,
    parts: Vec<Option<Part>>,
    /// The distance that holds on each face: smaller than wanted where walls would cross.
    distance: Vec<f64>,
    /// Faces and edges that keep the points of the body's own mesh.
    kept: BTreeSet<u32>,
    pinned: BTreeSet<u32>,
    touching: Vec<[u32; 2]>,
    /// The surfaces of faces on the inner skin of a tube, turned around so that they look the way of their map.
    inner: Vec<Option<Surface>>,
}

impl<'a> Work<'a> {
    fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology, fineness: &'a Fineness) -> Result<Work<'a>> {
        let lines = Lines::new(shapes, topology, fineness, 1)?;
        let count = topology.faces.len();
        let mut work = Work {
            shapes,
            body,
            topology,
            fineness,
            lines,
            parts: vec![None; count],
            distance: vec![f64::INFINITY; count],
            kept: BTreeSet::new(),
            pinned: BTreeSet::new(),
            touching: Vec::new(),
            inner: (0..count).map(|face| inner::inner(shapes, body, topology, face)).collect(),
        };
        if let Some(slope) = fineness.slope() {
            work.crowd(slope)?;
        }
        if matches!(fineness.pattern, Pattern::Quads { .. }) {
            work.pair_sides()?;
        }
        Ok(work)
    }

    fn surface(&self, face: usize) -> &Surface {
        if let Some(surface) = &self.inner[face] {
            return surface;
        }
        &self.shapes.surfaces[self.topology.faces[face].surface as usize]
    }

    /// The borders of a face, seen from the side to which the normal of its surface points.
    fn borders(&self, face: usize) -> Vec<Border> {
        let face = &self.topology.faces[face];
        let border = |sides: &Vec<(u32, bool)>| {
            if face.reversed {
                Border::new(&self.lines, sides.iter().rev().map(|(edge, back)| (*edge, !back)))
            } else {
                Border::new(&self.lines, sides.iter().copied())
            }
        };
        face.loops.iter().map(|l| border(&l.edges)).collect()
    }

    fn wanted(&self, face: usize) -> Wanted<'_> {
        let mut limits = self.fineness.inner();
        limits.distance = limits.distance.min(self.distance[face]);
        Wanted { fineness: self.fineness, limits, surface: self.surface(face), face: face as u32 }
    }

    /// In even nets the steps along two borders that come close to each other are as short as the gap between them.
    fn crowd(&mut self, slope: f64) -> Result<()> {
        for _ in 0..2 {
            let faces = self.topology.faces.len();
            let found = pieces(faces, 1, self.fineness.threads, |range| self.gaps(range.start));
            let mut by_edge: Vec<Vec<(usize, f64)>> = vec![Vec::new(); self.topology.edges.len()];
            for (edge, point, gap) in found.into_iter().flatten() {
                by_edge[edge as usize].push((point as usize, gap));
            }
            let mut changed = false;
            for (edge, places) in by_edge.iter().enumerate().filter(|(_, places)| !places.is_empty()) {
                changed |= self.lines.crowd(edge, places, slope);
            }
            if !changed {
                break;
            }
            self.lines.grade_again(slope)?;
        }
        Ok(())
    }

    /// Where a border of a face comes closer to another place of its borders than its steps are long: the edge, the number
    /// of its point and the gap.
    fn gaps(&self, face: usize) -> Vec<(u32, u32, f64)> {
        let borders = self.borders(face);
        if borders.is_empty() {
            return Vec::new();
        }
        let Ok(chart) = chart(self.surface(face), &borders) else { return Vec::new() };
        let Ok(Some(mut net)) = Net::new(&chart, &self.lines.points, self.surface(face)) else { return Vec::new() };
        let mut waiting: Vec<u32> = (0..3 * net.tiles.len() as u32).filter(|s| net.beyond(*s) != NONE).collect();
        net.even_out(&mut waiting, f64::INFINITY);
        // The edges before and after each point
        let mut edges: BTreeMap<u32, [u32; 2]> = BTreeMap::new();
        for border in &borders {
            for (i, number) in border.numbers.iter().enumerate() {
                let before = border.steps[(i + border.steps.len() - 1) % border.steps.len()].0;
                edges.insert(*number, [before, border.steps[i].0]);
            }
        }
        // Two edges that run into a corner come as close to each other as one likes. There half of the way to the corner
        // is enough
        let to_corner = |a: u32, tip: u32| -> f64 {
            let (Some([_, along]), Some(own)) = (edges.get(&a), edges.get(&tip)) else { return f64::INFINITY };
            let ends = |edge: &u32| self.topology.edges[*edge as usize].corners.into_iter().flatten();
            let place = |number: u32| self.lines.points[number as usize];
            let shared =
                ends(along).filter(|corner| own.iter().any(|edge| edge != along && ends(edge).any(|c| c == *corner)));
            shared.map(|corner| wanted::size(place(corner) - place(tip))).fold(f64::INFINITY, f64::min)
        };
        // The nearest place across the face for each point, which Delaunay's triangles have as a neighbour
        let mut gap = vec![f64::INFINITY; net.dots.len()];
        let mut own = vec![0.0f64; net.dots.len()];
        for side in 0..3 * net.tiles.len() as u32 {
            let length = net.length(side);
            let [a, b] = net.ends(side).map(|dot| dot as usize);
            if net.beyond(side) == NONE {
                (own[a], own[b]) = (own[a].max(length), own[b].max(length));
                // The corner that looks at this side is as near as its height
                let tip = net.from(net::before(side)) as usize;
                let [p, q, r] = [a, b, tip].map(|dot| net.dots[dot].place);
                let height = wanted::size((q - p).cross(r - p)) / length.max(f64::MIN_POSITIVE);
                let along = (r - p).dot(q - p) / length.max(f64::MIN_POSITIVE);
                let near = to_corner(net.dots[a].number, net.dots[tip].number);
                let height = if near.is_finite() { height.max(0.5 * near) } else { height };
                if along > 0.0 && along < length && wanted::size(r - p).min(wanted::size(r - q)) > 0.0 {
                    for dot in [a, b, tip] {
                        gap[dot] = gap[dot].min(height);
                    }
                }
            }
        }
        // A triangle with two sides on one border only shows a corner of it
        let mut result = Vec::new();
        for border in &borders {
            let count = border.numbers.len();
            for i in 0..count {
                let (edge, step) = border.steps[i];
                let Some(dot) = net.dots.iter().position(|dot| dot.number == border.numbers[i]) else { continue };
                if count > 3 && gap[dot] < 0.7 * own[dot] {
                    result.push((edge, step, gap[dot]));
                }
            }
        }
        result
    }

    /// Opposite sides of four-sided faces get the same number of points, over all faces that hang together by them.
    fn pair_sides(&mut self) -> Result<()> {
        let count = self.topology.edges.len();
        let mut group: Vec<usize> = (0..count).collect();
        fn root(group: &mut [usize], mut i: usize) -> usize {
            while group[i] != i {
                group[i] = group[group[i]];
                i = group[i];
            }
            i
        }
        for face in 0..self.topology.faces.len() {
            let borders = self.borders(face);
            let pairs = match borders.as_slice() {
                [border] => grid::opposite(self.surface(face), border),
                [a, b]
                    if a.steps.iter().all(|s| s.0 == a.steps[0].0) && b.steps.iter().all(|s| s.0 == b.steps[0].0) =>
                {
                    vec![[a.steps[0].0, b.steps[0].0]]
                }
                _ => Vec::new(),
            };
            for [a, b] in pairs {
                let [long, short] = [a, b].map(|edge| self.topology.edges[edge as usize].length);
                if long.max(short) < 3.0 * long.min(short) {
                    let (a, b) = (root(&mut group, a as usize), root(&mut group, b as usize));
                    group[a.max(b)] = a.min(b);
                }
            }
        }
        let mut most = vec![0; count];
        for edge in 0..count {
            let own = root(&mut group, edge);
            most[own] = most[own].max(self.lines.of[edge].len() - 1);
        }
        for edge in 0..count {
            let own = root(&mut group, edge);
            if self.lines.of[edge].len() - 1 < most[own] && !self.lines.is_counted(edge) {
                self.lines.least[edge] = most[own];
                self.lines.divide(edge)?;
            }
        }
        Ok(())
    }

    /// Makes the faces that have no triangles yet, until all fit to their edges.
    fn make(&mut self) -> Result<()> {
        for _ in 0..ROUNDS {
            let open: Vec<usize> = (0..self.parts.len()).filter(|face| self.parts[*face].is_none()).collect();
            if open.is_empty() {
                return Ok(());
            }
            let made = pieces(open.len(), 1, self.fineness.threads, |range| self.face(open[range.start]));
            let mut closer: BTreeSet<u32> = BTreeSet::new();
            let mut pinned: Vec<usize> = Vec::new();
            for (face, made) in open.iter().zip(made) {
                match made? {
                    Made::Part(part) => self.parts[*face] = Some(*part),
                    Made::Closer(edges) => {
                        let free: Vec<u32> = edges.iter().copied().filter(|edge| !self.pinned.contains(edge)).collect();
                        if free.is_empty() {
                            pinned.push(*face);
                        }
                        closer.extend(free);
                    }
                    Made::Without(error) => {
                        if matches!(error.fault, Fault::Refused) && self.kept.contains(&(*face as u32)) {
                            return Err(error);
                        }
                        pinned.push(*face);
                    }
                }
            }
            let mut changed: BTreeSet<u32> = BTreeSet::new();
            for edge in closer {
                if self.lines.shorten(edge as usize)? {
                    changed.insert(edge);
                } else {
                    pinned.extend(self.topology.edges[edge as usize].faces.iter().map(|face| *face as usize));
                }
            }
            if let Some(slope) = self.fineness.slope().filter(|_| !changed.is_empty()) {
                changed.extend(self.lines.follow(slope, &self.pinned)?);
            }
            pinned.sort_unstable();
            pinned.dedup();
            if !pinned.is_empty() {
                changed.extend(self.keep(&pinned)?);
            }
            self.forget(&changed);
        }
        Err(Error::limit("the faces of a body ask for closer and closer points on their edges"))
    }

    /// The faces beside these edges have to be made again.
    fn forget(&mut self, edges: &BTreeSet<u32>) {
        for edge in edges {
            for face in &self.topology.edges[*edge as usize].faces {
                self.parts[*face as usize] = None;
            }
        }
    }

    /// Sets a smaller distance for faces whose triangles go through each other.
    fn closer(&mut self, faces: &[[u32; 2]], distance: f64) -> Result<()> {
        let mut changed = BTreeSet::new();
        let all: BTreeSet<u32> = faces.iter().flatten().copied().collect();
        for face in all {
            self.distance[face as usize] = self.distance[face as usize].min(distance);
            self.parts[face as usize] = None;
            for (edge, _) in self.topology.faces[face as usize].loops.iter().flat_map(|l| &l.edges) {
                if self.lines.within(*edge as usize, distance)? {
                    changed.insert(*edge);
                }
            }
        }
        if let Some(slope) = self.fineness.slope().filter(|_| !changed.is_empty()) {
            changed.extend(self.lines.follow(slope, &self.pinned)?);
        }
        self.forget(&changed);
        Ok(())
    }

    /// The triangles of one face between the points that its edges have now.
    fn face(&self, face: usize) -> Result<Made> {
        let (surface, wanted) = (self.surface(face), self.wanted(face));
        if self.kept.contains(&(face as u32)) {
            return kept::part(self, face, &wanted).map(|part| Made::Part(Box::new(part)));
        }
        let borders = self.borders(face);
        let points = &self.lines.points;
        let threads = self.fineness.threads;
        if let (Surface::Sphere { frame, radius }, true, None) = (surface, borders.is_empty(), self.fineness.steps)
            && self.fineness.finer.is_empty()
        {
            return whole_ball(*radius, &wanted, |steps, quads| {
                let mut part =
                    if quads { ball::cube(frame, *radius, steps) } else { ball::ball(frame, *radius, steps, threads) };
                let feet = feet(surface, &part.own, threads);
                part.seat(surface, &feet, threads);
                part
            });
        }
        if let Some(part) = grid::grid(surface, &borders, points, &wanted) {
            return Ok(Made::Part(Box::new(part)));
        }
        if borders.is_empty()
            && let Some(part) = whole::whole(surface, &wanted)?
        {
            return Ok(Made::Part(Box::new(part)));
        }
        let chart = match chart(surface, &borders) {
            Ok(chart) => chart,
            Err(error) => return Ok(Made::Without(error)),
        };
        let edges = |border: &Border| border.steps.iter().map(|(edge, _)| *edge).collect::<Vec<u32>>();
        let Some(mut net) = Net::new(&chart, points, surface)? else {
            return Ok(Made::Closer(borders.iter().flat_map(edges).collect()));
        };
        match refine::refine(&mut net, &wanted)? {
            Refined::Yes => {}
            Refined::Folded => {
                return Ok(Made::Without(Error::missing(&format!("a net for face {face}, which is folded,"), "body")));
            }
            Refined::Closer(sides) => {
                let mut result = Vec::new();
                for border in &borders {
                    let count = border.numbers.len();
                    for (i, step) in border.steps.iter().enumerate() {
                        let ends = [border.numbers[i], border.numbers[(i + 1) % count]];
                        if sides.contains(&ends) {
                            result.push(step.0);
                        }
                    }
                }
                return Ok(Made::Closer(result));
            }
        }
        Ok(Made::Part(Box::new(part_of(
            &net,
            surface,
            matches!(self.fineness.pattern, Pattern::Quads { .. }),
            threads,
        ))))
    }

    /// Puts the faces together and measures them.
    /// What came out on every face.
    fn measure(&self) -> Vec<Found> {
        pieces(self.parts.len(), 1, self.fineness.threads, |range| match &self.parts[range.start] {
            Some(part) => found::found(self.surface(range.start), part, &self.lines.points, self.fineness.threads),
            None => Found::NOTHING,
        })
    }

    /// Forgets the faces that lie farther from their surfaces than was wished, so that they are made anew with a smaller
    /// distance. False when all are within it, or could not be.
    fn tighten(&mut self, found: &[Found]) -> Result<bool> {
        let wished = self.fineness.distance.max(self.fineness.inner().distance);
        if self.fineness.steps.is_some() || self.fineness.smallest > 0.0 {
            return Ok(false);
        }
        let mut changed = false;
        for (face, found) in found.iter().enumerate() {
            if found.distance <= wished * (1.0 + 1e-6) || self.kept.contains(&(face as u32)) {
                continue;
            }
            let so_far = self.fineness.inner().distance.min(self.distance[face]);
            if so_far < 0.2 * self.fineness.inner().distance {
                return Err(Error::limit(format!("face {face} does not come within {wished} mm of its surface")));
            }
            let next = so_far * (0.99 * wished / found.distance).max(0.5);
            if so_far < self.fineness.inner().distance {
                // It was made anew already, so its borders have to come closer too
                self.closer(&[[face as u32; 2]], next)?;
            } else {
                self.distance[face] = next;
                self.parts[face] = None;
            }
            changed = true;
        }
        Ok(changed)
    }

    fn finish(mut self, measured: Vec<Found>) -> Result<Triangles> {
        let mut parts: Vec<Part> = std::mem::take(&mut self.parts).into_iter().flatten().collect();
        let count: usize = parts.iter().map(|part| part.triangles.len() + 2 * part.quads.len()).sum();
        if count > MOST {
            return Err(Error::limit(format!("{count} triangles; {MOST} are the most")));
        }
        let own = &self.lines.points;
        let mut found = measured.into_iter().fold(Found::NOTHING, Found::with);
        found.distance = self.lines.off.iter().copied().fold(found.distance, f64::max);
        for (part, face) in parts.iter_mut().zip(&self.topology.faces) {
            if face.reversed {
                part.turn_over();
            }
        }
        // The corners of the body and the points on its edges come first, without those that nobody uses any more
        let mut number = vec![NONE; own.len()];
        let mut points: Vec<Vec3> = Vec::new();
        let mut put = |i: u32| {
            let known = &mut number[i as usize];
            if *known == NONE {
                *known = points.len() as u32;
                points.push(own[i as usize]);
            }
            *known
        };
        (0..self.topology.corners.len() as u32).for_each(|i| {
            put(i);
        });
        let lines: Vec<Vec<u32>> = self.lines.of.iter().map(|line| line.iter().map(|i| put(*i)).collect()).collect();
        let (mut corners, mut triangles, mut quads) = (Vec::new(), Vec::new(), Vec::new());
        let mut faces = vec![[0, 0]];
        for (face, part) in parts.into_iter().enumerate() {
            let (first_point, first_corner) = (points.len() as u32, corners.len() as u32);
            points.extend(part.own);
            let turned = self.inner[face].is_some();
            corners.extend(part.spots.iter().map(|Spot { point, normal, at }| Corner {
                point: if point & OWN != 0 { first_point + (point ^ OWN) } else { number[*point as usize] },
                face: face as u32,
                normal: *normal,
                at: if turned { inner::back(*at) } else { *at },
            }));
            triangles.extend(part.triangles.iter().map(|t| t.map(|i| first_corner + i)));
            quads.extend(part.quads.iter().map(|q| q.map(|i| first_corner + i)));
            faces.push([triangles.len() as u32, quads.len() as u32]);
        }
        Ok(Triangles { points, corners, triangles, quads, faces, lines, touching: self.touching, found })
    }
}

/// The parameters of places on a surface.
fn feet(surface: &Surface, places: &[Vec3], threads: usize) -> Vec<[f64; 2]> {
    let one = |p: &Vec3| {
        let foot = surface.nearest(*p);
        [foot.u, foot.v]
    };
    pieces(places.len(), 20_000, threads, |range| places[range].iter().map(one).collect::<Vec<_>>()).concat()
}

/// A ball without borders in as few steps as hold the limits.
fn whole_ball(radius: f64, wanted: &Wanted, make: impl Fn(usize, bool) -> Part) -> Result<Made> {
    let quads = matches!(wanted.fineness.pattern, Pattern::Quads { .. });
    // Five sides of an icosahedron and four of a cube go around the whole ball; the middle of its triangles is nearest to
    // the centre, so the sides may take 0.7 of the distance
    let mut steps = (ball::steps_on_ball(radius, wanted, 0.7) / if quads { 4.0 } else { 5.7 }).ceil().max(1.0);
    for _ in 0..12 {
        if !(steps * steps * 20.0 <= MOST as f64) {
            return Err(Error::limit(format!("a ball of radius {radius} mm needs more than {MOST} triangles")));
        }
        let part = make(steps as usize, quads);
        let found = found::found(wanted.surface, &part, &[], wanted.fineness.threads);
        let limits = &wanted.limits;
        let slack = 1.0 + 1e-9;
        let short = found.longest < 2.0 * limits.smallest;
        // The corners of a four-sided piece are farther apart than its sides are long
        let turn = 2.0 * (found.longest / (2.0 * radius)).min(1.0).asin();
        let holds = found.distance <= limits.distance * slack
            && turn <= limits.angle * slack
            && found.longest <= limits.longest * slack;
        if holds || short {
            return Ok(Made::Part(Box::new(part)));
        }
        steps = (steps * 1.1).ceil().max(steps + 1.0);
    }
    Err(Error::limit("a ball does not come within the limits"))
}

/// The triangles of a finished net, joined to four-sided pieces if that is wanted.
fn part_of(net: &Net, surface: &Surface, quads: bool, threads: usize) -> Part {
    let mut part = Part::default();
    let mut feet: Vec<[f64; 2]> = Vec::with_capacity(net.dots.len());
    let mut spot = vec![NONE; net.dots.len()];
    for (dot, own) in net.dots.iter().enumerate() {
        // Points that were drawn into others have no side
        if own.side == NONE {
            continue;
        }
        spot[dot] = part.spots.len() as u32;
        let point = if own.number == NONE {
            part.own.push(own.place);
            OWN | (part.own.len() as u32 - 1)
        } else {
            own.number
        };
        let at = net.tiles[own.side as usize / 3].at[own.side as usize % 3];
        let foot = match surface {
            Surface::Spline(_) => net.sheet.parameters(at),
            _ => {
                let foot = surface.nearest(own.place);
                [foot.u, foot.v]
            }
        };
        part.spots.push(Spot { point, normal: own.normal, at: foot });
        feet.push(foot);
    }
    let joined = if quads { quads::paired(net) } else { vec![NONE; net.tiles.len()] };
    for (i, tile) in net.tiles.iter().enumerate() {
        if tile.dots[0] == NONE {
            continue;
        }
        let side = joined[i];
        if side == NONE {
            part.triangles.push(tile.dots.map(|dot| spot[dot as usize]));
        } else if side < net.beyond(side) {
            let other = net.beyond(side);
            let dots =
                [net.from(side), net.from(net::before(other)), net.from(net::next(side)), net.from(net::before(side))];
            part.quads.push(dots.map(|dot| spot[dot as usize]));
        }
    }
    part.seat(surface, &feet, threads);
    part
}

impl Triangles {
    /// The pieces as a mesh like that of a body, four-sided ones cut in two along their shorter way across: for a file,
    /// a check or a comparison. `topology` gives each triangle the number of its surface.
    pub fn mesh(&self, topology: &Topology) -> Result<Mesh> {
        if topology.faces.len() + 1 != self.faces.len() {
            return Err(Error::argument("this is the topology of another body"));
        }
        let point = |corner: u32| self.corners[corner as usize].point;
        let place = |corner: u32| self.points[point(corner) as usize];
        let count = self.triangles.len() + 2 * self.quads.len();
        let mut mesh = Mesh {
            points: self.points.clone(),
            triangles: Vec::with_capacity(count),
            surfaces: Vec::with_capacity(count),
        };
        for (face, own) in topology.faces.iter().enumerate() {
            let (from, to) = (self.faces[face], self.faces[face + 1]);
            mesh.triangles.extend(self.triangles[from[0] as usize..to[0] as usize].iter().map(|t| t.map(point)));
            for q in &self.quads[from[1] as usize..to[1] as usize] {
                let [a, b, c, d] = *q;
                let (one, other) = (place(c) - place(a), place(d) - place(b));
                let halves =
                    if one.dot(one) <= other.dot(other) { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
                mesh.triangles.extend(halves.map(|t| t.map(point)));
            }
            mesh.surfaces.resize(mesh.triangles.len(), own.surface);
        }
        Ok(mesh)
    }
}
