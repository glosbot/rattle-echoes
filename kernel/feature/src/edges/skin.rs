// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Reads the triangles of the body beside an edge.

use super::path::Path;
use super::site::Site;
use super::{SAME, missing};
use body::{Body, Mesh, Shapes, Topology};
use geom::{DISTANCE, Surface, angle_near};
use num::{Result, Vec2, Vec3};
use std::collections::BTreeMap;

/// A straight piece of a line on the body: the parameters of its ends, rising, and their places in the cross-section.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Piece {
    pub at: [f64; 2],
    pub q: [Vec2; 2],
    /// It lies on the face itself and not on another face of the same surface.
    pub own: bool,
}

impl Piece {
    fn new(path: &Path, ends: [Vec3; 2], own: bool) -> Piece {
        let [(from, p), (to, q)] = ends.map(|end| path.place(end));
        let to = if matches!(path, Path::Circle(_)) { angle_near(to, from) } else { to };
        if from <= to { Piece { at: [from, to], q: [p, q], own } } else { Piece { at: [to, from], q: [q, p], own } }
    }
}

/// The part of a face that a tool covers, in the cross-section: from the edge to a place straight across.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Strip {
    from: Vec2,
    way: Vec2,
    reach: f64,
}

impl Strip {
    pub fn new(from: Vec2, to: Vec2) -> Strip {
        let reach = (to - from).length();
        Strip { from, way: (to - from) * (1.0 / reach), reach }
    }

    /// How far a place is from the edge, in the direction across the face.
    pub fn depth(&self, q: Vec2) -> f64 {
        (q - self.from).dot(self.way)
    }

    /// Can this place belong to the strip? A face bends by less than half a turn there, but it can go on and come back
    /// on the far side of a pin.
    fn beside(&self, q: Vec2) -> bool {
        self.way.cross(q - self.from).abs() <= self.reach / 2.0 + 2.0 * DISTANCE
    }
}

pub(crate) struct Skin<'a> {
    mesh: &'a Mesh,
    shapes: &'a Shapes,
    topology: &'a Topology,
    /// The face of every triangle.
    face_of: Vec<u32>,
    /// The triangle that has this side in this direction.
    sides: BTreeMap<(u32, u32), u32>,
}

impl<'a> Skin<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body, topology: &'a Topology) -> Skin<'a> {
        let mut face_of = vec![0; body.mesh.triangles.len()];
        for (number, face) in topology.faces.iter().enumerate() {
            for triangle in &face.triangles {
                face_of[*triangle as usize] = number as u32;
            }
        }
        let mut sides = BTreeMap::new();
        for (number, t) in body.mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                sides.insert((t[k], t[(k + 1) % 3]), number as u32);
            }
        }
        Skin { mesh: &body.mesh, shapes, topology, face_of, sides }
    }

    fn corners(&self, triangle: u32) -> [Vec3; 3] {
        self.mesh.triangles[triangle as usize].map(|point| self.mesh.points[point as usize])
    }

    pub fn surface(&self, face: u32) -> u32 {
        self.topology.faces[face as usize].surface
    }

    /// Where a round face has this height above the plane of a circle around its axis. The result lies on the facets
    /// and not on the exact surface, so that a tool that begins there leaves nothing of them behind.
    pub fn level(&self, face: u32, path: &Path, height: f64) -> Vec<Piece> {
        let frame = path.frame();
        let surface = self.surface(face);
        let above = |point: u32| {
            let above = frame.local(self.mesh.points[point as usize]).z - height;
            if above.abs() < SAME / 10.0 { 0.0 } else { above }
        };
        let mut pieces = Vec::new();
        for (number, t) in self.mesh.triangles.iter().enumerate() {
            if self.mesh.surfaces[number] != surface {
                continue;
            }
            let heights = t.map(above);
            let mut found = Vec::new();
            for k in 0..3 {
                let next = (k + 1) % 3;
                if heights[k] == 0.0 {
                    found.push(self.mesh.points[t[k] as usize]);
                } else if heights[k] * heights[next] < 0.0 {
                    // Counted from the smaller number, so that both triangles of a side get the same bits.
                    let (from, to) = if t[k] < t[next] { (k, next) } else { (next, k) };
                    let (a, b) = (self.mesh.points[t[from] as usize], self.mesh.points[t[to] as usize]);
                    found.push(a + (b - a) * (heights[from] / (heights[from] - heights[to])));
                }
            }
            if let [a, b] = found[..] {
                pieces.push(Piece::new(path, [a, b], self.face_of[number] == face));
            }
        }
        pieces
    }

    /// Where the facets beside a straight edge meet, in the cross-section. Between bent faces that is a little beside
    /// the exact edge.
    pub fn edge(&self, site: &Site) -> Result<Vec2> {
        let mut nearest = None;
        for (&(from, to), triangle) in &self.sides {
            let Some(other) = self.sides.get(&(to, from)) else { continue };
            if [*triangle, *other].map(|number| self.face_of[number as usize]) != site.faces {
                continue;
            }
            let [p, q] = [from, to].map(|point| site.path.place(self.mesh.points[point as usize]).1);
            let off = (p - site.at).length();
            if (p - q).length() < SAME && nearest.is_none_or(|(least, _)| off < least) {
                nearest = Some((off, p));
            }
        }
        nearest
            .map(|(_, q)| q)
            .ok_or_else(|| missing("a rounding at an edge whose facets are not as straight as it is"))
    }

    /// The facets of a bent wall beside a straight edge, seen in the cross-section: the points behind `edge` and at
    /// last the one beside `to`, which lies on the exact face. `None` if the face ends before that. So a tool that
    /// follows these points lies on the facets.
    pub fn profile(&self, face: u32, site: &Site, edge: Vec2, to: Vec2) -> Result<Option<Vec<Vec2>>> {
        let strip = Strip::new(edge, to);
        let mut sides: Vec<[(f64, Vec2); 2]> = Vec::new();
        for triangle in &self.topology.faces[face as usize].triangles {
            let t = self.corners(*triangle).map(|p| {
                let q = site.path.place(p).1;
                (strip.depth(q), q)
            });
            let beside = |k: usize| strip.beside(t[k].1);
            for (k, next) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = if t[k].0 <= t[next].0 { (t[k], t[next]) } else { (t[next], t[k]) };
                if beside(k) && beside(next) && b.0 > SAME && a.0 < strip.reach && b.0 - a.0 > SAME {
                    sides.push([a, b]);
                }
            }
        }
        let on = |[a, b]: &[(f64, Vec2); 2], depth: f64| a.1 + (b.1 - a.1) * ((depth - a.0) / (b.0 - a.0));
        let inner = sides.iter().flatten().filter(|p| p.0 > SAME && p.0 < strip.reach - SAME);
        let mut points: Vec<(f64, Vec2)> = inner.copied().collect();
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.dedup_by(|a, b| a.0 - b.0 < SAME);
        let Some(last) = sides.iter().find(|side| side[1].0 >= strip.reach - SAME) else {
            return Ok(None);
        };
        points.push((strip.reach, on(last, strip.reach.min(last[1].0))));
        // Only where all heights have the same facets can the tool lie on all of them.
        let apart = |side: &[(f64, Vec2); 2]| {
            let between = |p: &&(f64, Vec2)| p.0 >= side[0].0 && p.0 <= side[1].0;
            points.iter().filter(between).any(|p| (on(side, p.0) - p.1).length() > SAME)
        };
        if sides.iter().any(apart) {
            return Err(missing("a rounding beside a bent face whose facets change along the edge"));
        }
        Ok(Some(points.into_iter().map(|p| p.1).collect()))
    }

    /// The part of the border of a flat face that lies on a circle.
    pub fn rim(&self, face: u32, path: &Path, radius: f64) -> Vec<Piece> {
        let mut pieces = Vec::new();
        for (a, b, _) in self.border(face) {
            let piece = Piece::new(path, [a, b], true);
            let [p, q] = piece.q.map(|q| q.x - radius);
            let on = |off: f64| off < SAME && off > -1.05 * DISTANCE;
            if on(p) && on(q) && (p - q).abs() < 0.1 * (b - a).length() {
                pieces.push(piece);
            }
        }
        pieces
    }

    /// The sides of a face to its neighbours in walking order. How the neighbour stands: positive where the body has an
    /// outer edge, negative where a wall rises, near 0 where the faces go on into each other.
    fn border(&self, face: u32) -> Vec<(Vec3, Vec3, f64)> {
        let mut found = Vec::new();
        for number in &self.topology.faces[face as usize].triangles {
            let t = self.mesh.triangles[*number as usize];
            for k in 0..3 {
                let (from, to) = (t[k], t[(k + 1) % 3]);
                let Some(other) = self.sides.get(&(to, from)) else { continue };
                if self.face_of[*other as usize] == face {
                    continue;
                }
                let normal = |triangle: u32| {
                    let [a, b, c] = self.corners(triangle);
                    (b - a).cross(c - a).unit()
                };
                let (a, b) = (self.mesh.points[from as usize], self.mesh.points[to as usize]);
                let turn = match (normal(*number), normal(*other), (b - a).unit()) {
                    (Some(own), Some(other), Some(along)) => own.cross(other).dot(along),
                    _ => 0.0,
                };
                found.push((a, b, turn));
            }
        }
        found
    }

    /// Does a line in the plane of a flat face run over the face or its border?
    pub fn touches(&self, face: u32, line: &[Vec3]) -> bool {
        let Surface::Plane { frame } = &self.shapes.surfaces[self.surface(face) as usize] else {
            return false;
        };
        let flat = |p: Vec3| {
            let local = frame.local(p);
            Vec2::new(local.x, local.y)
        };
        let line: Vec<Vec2> = line.iter().map(|p| flat(*p)).collect();
        self.topology.faces[face as usize].triangles.iter().any(|triangle| {
            let corners = self.corners(*triangle).map(flat);
            line.windows(2).any(|ends| runs_over(corners, ends[0], ends[1]))
        })
    }

    /// Is there something in the way on a strip beside an edge on one of its faces? For a cut that is a wall that rises
    /// there, for something added also the end of the face. `ends` gives the strip's own ends at a place in the
    /// cross-section.
    pub fn blocked(&self, site: &Site, side: usize, strip: Strip, ends: impl Fn(Vec2) -> [f64; 2]) -> bool {
        let middle = (site.ends[0] + site.ends[1]) / 2.0;
        // Where the corners of the edge itself may lie: beside an almost flat cone some are 0.00002 mm too high
        let own = (2.0 * DISTANCE).min(strip.reach / 4.0);
        // The points of a round border lie on it exactly, but between them its facets lie beside it.
        let inside = |p: Vec3, near: f64| {
            let (at, q) = site.path.place(p);
            let depth = strip.depth(q);
            if (q - strip.from).length() < own {
                return false;
            }
            if depth < near || depth > strip.reach - near || !strip.beside(q) {
                return false;
            }
            let [low, high] = ends(q);
            match site.path {
                Path::Line(_) => at > low + near && at < high - near,
                Path::Circle(_) if site.corners.is_none() => true,
                Path::Circle(_) => {
                    let (at, near) = (angle_near(at, middle), near / q.x);
                    at > low + near && at < high - near
                }
            }
        };
        site.all(side).any(|face| self.crossed(face, site.outer, inside))
    }

    /// The same for a flat area on a face, given by its corners.
    pub fn in_the_way(&self, face: u32, area: &[Vec3; 4], outer: bool) -> bool {
        let [a, b, _, d] = *area;
        let up = (b - a).cross(d - a);
        let next = |k: usize| area[(k + 1) % 4];
        let within = |k: usize, p: Vec3| up.cross(next(k) - area[k]).unit().map_or(0.0, |way| way.dot(p - area[k]));
        self.crossed(face, outer, |p, near| (0..4).all(|k| within(k, p) > near))
    }

    /// The same for a corner in which a ball rests: `inside` says whether a place on the face, so far from its sides,
    /// belongs to it.
    pub fn in_a_corner(&self, face: u32, outer: bool, inside: impl Fn(Vec3, f64) -> bool) -> bool {
        self.crossed(face, outer, inside)
    }

    /// Does a place on the surface of a face belong to the face?
    pub fn holds(&self, face: u32, p: Vec3) -> bool {
        /// Farther than the facets lie beside their surface
        const FAR: f64 = 0.01;
        self.topology.faces[face as usize].triangles.iter().any(|triangle| {
            let [a, b, c] = self.corners(*triangle);
            let Some(normal) = (b - a).cross(c - a).unit() else { return false };
            let within = |from: Vec3, to: Vec3| normal.cross(to - from).dot(p - from) >= -1e-5 * (to - from).length();
            (p - a).dot(normal).abs() < FAR && within(a, b) && within(b, c) && within(c, a)
        })
    }

    /// Does a place on a ball around `centre` stand clear of the facets of a face? Where a round face bends around the
    /// ball, they lie between it and the ball.
    pub fn clear_of(&self, face: u32, centre: Vec3, p: Vec3) -> bool {
        const CLEAR: f64 = DISTANCE / 20.0;
        if matches!(self.shapes.surfaces[self.surface(face) as usize], Surface::Plane { .. }) {
            return true;
        }
        let (way, radius) = (p - centre, (p - centre).length());
        !self.topology.faces[face as usize].triangles.iter().any(|triangle| {
            let [a, b, c] = self.corners(*triangle).map(|corner| corner - centre);
            let normal = (b - a).cross(c - a);
            let share = normal.dot(a) / normal.dot(way);
            let hit = way * share;
            let within = |from: Vec3, to: Vec3| normal.cross(to - from).dot(hit - from) >= -1e-9 * normal.length();
            share > 0.0 && share * radius < radius + CLEAR && within(a, b) && within(b, c) && within(c, a)
        })
    }

    pub fn topology(&self) -> &'a Topology {
        self.topology
    }

    /// Does a border of the face that is in the way of a tool run `inside`? That is asked with the distance from the
    /// sides that does not count.
    fn crossed(&self, face: u32, outer: bool, inside: impl Fn(Vec3, f64) -> bool) -> bool {
        const NEAR: f64 = 1e-5;
        const PARTS: u32 = 16;
        let between = |part: u32| f64::from(part) / f64::from(PARTS);
        self.border(face).into_iter().any(|(a, b, turn)| {
            let wall = turn < -0.02;
            let near = NEAR + 1.05 * DISTANCE;
            (wall || !outer && turn > 0.02)
                && (inside(a, NEAR)
                    || inside(b, NEAR)
                    || (1..PARTS).any(|part| inside(a + (b - a) * between(part), near)))
        })
    }
}

/// Has the piece from `a` to `b` some length in a triangle?
fn runs_over(corners: [Vec2; 3], a: Vec2, b: Vec2) -> bool {
    let area = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
    let (mut from, mut to): (f64, f64) = (0.0, 1.0);
    for k in 0..3 {
        let (p, q) = (corners[k], corners[(k + 1) % 3]);
        let Some(along) = (q - p).unit() else { return false };
        let inwards = |point: Vec2| along.cross(point - p) * area.signum() + SAME;
        let (start, end) = (inwards(a), inwards(b));
        if start < 0.0 && end < 0.0 {
            return false;
        }
        if start < 0.0 {
            from = from.max(start / (start - end));
        } else if end < 0.0 {
            to = to.min(start / (start - end));
        }
    }
    (to - from) * (b - a).length() > 10.0 * SAME
}
