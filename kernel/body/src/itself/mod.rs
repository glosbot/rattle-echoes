// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where a body crosses itself.
//!
//! 1. A tree of boxes finds the pairs of triangles that come near each other (`near`).
//! 2. Two flat ones, and round ones that reach through each other by more than they lie beside their surfaces, answer
//!    by themselves (`triangle`).
//! 3. Where triangles only meet, at an edge, in a corner or in one plane, the rooms around the place are counted with
//!    exact signs (`rooms`). That tells apart what crosses and what only touches.
//! 4. Round ones that are nearer to each other than they lie beside their surfaces are compared on the exact surfaces
//!    (`exact`).
//! 5. The pairs that cross are put together to lines, each with its two faces (`lines`).
//!
//! Neighbours share an edge or a corner, and that is no crossing. They count when the one turns back onto the other or
//! goes through it away from the common corner.

mod exact;
mod lines;
mod near;
mod rooms;
mod triangle;

use crate::measure::Net;
use crate::{Body, Shapes};
use exact::{Beyond, Pair, Rims, Sheet};
use geom::{DISTANCE, Surface};
use lines::{Piece, lines};
use near::Tree;
use num::{Error, Result, Vec3};
use rooms::Around;
use std::collections::{HashMap, HashSet};
use triangle::{Triangle, common, folded_along, folded_at, on_side, through};

/// Walls on planes, cylinders, cones, balls and rings that are nearer than this touch, in millimetres: the distance up
/// to which faces of two solids count as touching.
const TOUCH: f64 = 2e-6;
/// The same where one wall is a spline surface, which often follows the shape that was meant within 0.00001 mm.
const TOUCH_SPLINE: f64 = 2e-5;
/// How far a facet of a curved surface lies from it at most, in millimetres: for the first, coarse search.
const BESIDE: f64 = 1.25 * DISTANCE;
/// Parts that the skin joins inside a ball of this radius around a meeting place are neighbours, in millimetres.
const LOCAL: f64 = 0.01;
/// The balls in which rooms are counted, by their radius in millimetres. The first one only says something about flat
/// walls: round ones lie up to `DISTANCE` beside their facets.
const BALLS: [f64; 3] = [1e-3, 0.02, 0.08];

/// A line on which a body crosses itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelfCrossing {
    /// The two faces, as numbers in `Topology::faces`, the smaller one first. Twice the same where a face crosses itself.
    pub faces: [u32; 2],
    /// A place on the line, on both exact surfaces, about in its middle.
    pub at: Vec3,
    /// The length of the line in millimetres, from facet to facet. 0 where faces only have a single place or a whole
    /// area in common, as two parts that overlap and end in one plane.
    pub length: f64,
}

/// Where faces of a body cross each other, or a face crosses itself. A sound body has no such place.
///
/// Parts of the skin that only touch, along a face, an edge or in a corner, do not cross, and neither do walls with a gap
/// between them, however thin it is. In a solid two parts that lie on each other from the same side do cross: they
/// overlap behind it. A part that lies wholly inside another one, with no contact, is not found, because no faces cross.
///
/// Flat walls are found from a depth of 2e-6 mm on. Round walls that cross at a small angle, or by less than their
/// facets lie beside them (0.002 mm), are compared on the exact surfaces; within 0.01 mm of an edge or a corner where
/// the two are joined they are not.
///
/// `broken` when the triangles do not fit together, or when a solid is open. An empty body crosses nothing.
pub fn crosses_itself(shapes: &Shapes, body: &Body) -> Result<Vec<SelfCrossing>> {
    search(shapes, body, false)
}

/// Refuses a body that crosses itself, with the place and the two faces. Quicker than `crosses_itself` where there is a
/// crossing, because it ends at the first one: for operations that look at their own result.
pub fn uncrossed(shapes: &Shapes, body: &Body) -> Result<()> {
    let found = search(shapes, body, true)?;
    let Some(SelfCrossing { faces: [a, b], at, .. }) = found.first() else { return Ok(()) };
    // Adding zero turns -0 into 0
    let [x, y, z] = [at.x, at.y, at.z].map(|v| (v * 1000.0).round() / 1000.0 + 0.0);
    let what = if a == b { format!("face {a} crosses itself") } else { format!("face {a} crosses face {b}") };
    Err(Error::refused(format!("the body goes through itself: {what} near ({x}, {y}, {z})")))
}

fn search(shapes: &Shapes, body: &Body, only_first: bool) -> Result<Vec<SelfCrossing>> {
    if body.mesh.triangles.is_empty() {
        return Ok(Vec::new());
    }
    let net = Net::new(shapes, body)?;
    let mut skin = Skin::new(&net, body.solid);
    let mut pieces = Vec::new();
    let tree = Tree::new(&skin.triangles, |t| if skin.is_curved(t) { BESIDE } else { 0.0 } + TOUCH_SPLINE);
    tree.pairs(&mut |i, j| {
        pieces.extend(skin.crossing(&tree, i, j));
        only_first && !pieces.is_empty()
    });
    let found = lines(&net, &pieces);
    let on = |line: &lines::Line| {
        let sheets = line.triangles.map(|t| skin.sheet(t));
        let at = lines::exact([&sheets[0], &sheets[1]], line.at);
        SelfCrossing { faces: line.faces, at, length: line.length }
    };
    Ok(found.iter().map(on).collect())
}

struct Skin<'a> {
    net: &'a Net<'a>,
    triangles: Vec<Triangle>,
    solid: bool,
    /// Whether a point lies on the border of a face.
    on_border: Vec<bool>,
    /// How far each facet lies beside its surface, measured when it is first needed; below 0 before.
    beside: Vec<f64>,
    /// Whether two surfaces are the same one, asked once.
    same: HashMap<[u32; 2], bool>,
    /// The last ball that was walked: from which triangle, around which place, and what was reached.
    last: (usize, Vec3, HashSet<usize>),
    /// What the rooms around a place said, by its corner of a fine grid and the two faces.
    known: HashMap<([i64; 3], [u32; 2]), bool>,
}

impl<'a> Skin<'a> {
    fn new(net: &'a Net<'a>, solid: bool) -> Skin<'a> {
        let mesh = net.mesh;
        let triangle = |t: &[u32; 3]| Triangle::new(t.map(|i| mesh.points[i as usize]));
        let triangles: Vec<Triangle> = mesh.triangles.iter().map(triangle).collect();
        let beside = vec![-1.0; triangles.len()];
        let last = (usize::MAX, Vec3::ZERO, HashSet::new());
        let mut on_border = vec![false; mesh.points.len()];
        for side in (0..net.across.len()).filter(|side| net.is_border(*side as u32)) {
            let triangle = mesh.triangles[side / 3];
            for corner in [side % 3, (side + 1) % 3] {
                on_border[triangle[corner] as usize] = true;
            }
        }
        Skin { net, triangles, solid, on_border, beside, same: HashMap::new(), last, known: HashMap::new() }
    }

    fn surface(&self, t: usize) -> &'a Surface {
        &self.net.shapes.surfaces[self.net.mesh.surfaces[t] as usize]
    }

    fn is_curved(&self, t: usize) -> bool {
        !matches!(self.surface(t), Surface::Plane { .. })
    }

    fn sheet(&self, t: usize) -> Sheet<'a> {
        Sheet::new(self.net.ground(self.net.face_of[t]), &self.triangles[t])
    }

    fn rims(&self, t: usize) -> Rims<'a> {
        let beyond = [0, 1, 2].map(|side| {
            let other = (self.net.across[3 * t + side] / 3) as usize;
            if other >= self.triangles.len() {
                Beyond::Nothing
            } else if self.net.face_of[other] == self.net.face_of[t] {
                Beyond::Own
            } else {
                Beyond::Other(self.sheet(other))
            }
        });
        let mesh = self.net.mesh;
        let ends = mesh.triangles[t].iter().filter(|point| self.on_border[**point as usize]);
        Rims::new(&self.triangles[t], beyond, ends.map(|point| mesh.points[*point as usize]).collect())
    }

    fn slack(&mut self, t: usize) -> f64 {
        if self.beside[t] < 0.0 {
            self.beside[t] = if self.is_curved(t) { self.sheet(t).beside() } else { 0.0 };
        }
        self.beside[t]
    }

    /// Whether two triangles cross, and where.
    fn crossing(&mut self, tree: &Tree, i: usize, j: usize) -> Option<Piece> {
        let (one, two) = (self.triangles[i], self.triangles[j]);
        if one.is_sliver() || two.is_sliver() {
            return None;
        }
        let triangles = [i, j];
        let corners = [self.net.mesh.triangles[i], self.net.mesh.triangles[j]];
        let shared: Vec<[usize; 2]> = (0..3)
            .filter_map(|a| corners[1].iter().position(|other| *other == corners[0][a]).map(|b| [a, b]))
            .collect();
        match shared[..] {
            [] => {}
            [only] => {
                // Two that lie to different sides of each other are the rule: nothing has to be measured for them
                folded_at(&one, &two, only, TOUCH)?;
                let margin = self.slack(i) + self.slack(j) + TOUCH;
                return folded_at(&one, &two, only, margin).map(|ends| Piece { triangles, ends, lies: false });
            }
            [a, b] => {
                if self.net.face_of[i] != self.net.face_of[j] {
                    return None;
                }
                let thirds = [3 - a[0] - b[0], 3 - a[1] - b[1]];
                return folded_along(&one, &two, thirds, 2.0 * DISTANCE).map(|ends| Piece {
                    triangles,
                    ends,
                    lies: false,
                });
            }
            _ => return None,
        }
        let is_spline = |t: usize| matches!(self.surface(t), Surface::Spline(_));
        let tolerance = if is_spline(i) || is_spline(j) { TOUCH_SPLINE } else { TOUCH };
        let curved = [i, j].map(|t| self.is_curved(t));
        let coarse = curved.map(|curved| if curved { BESIDE } else { 0.0 });
        let widest = coarse[0] + coarse[1] + tolerance;
        if one.separated(&two, widest) || two.separated(&one, widest) {
            return None;
        }
        let gap = one.gap(&two);
        if gap.distance > widest {
            return None;
        }
        let slack = [self.slack(i), self.slack(j)];
        let margin = slack[0] + slack[1] + tolerance;
        if gap.distance > margin {
            return None;
        }
        let at = (gap.on_one + gap.on_two) * 0.5;
        // Whether the skin leads from one to the other close by is asked as late as possible: it takes longest
        if one.level(&two, tolerance) {
            // Two walls in one plane that look to one side: behind them the solid is there twice. Two that look against
            // each other only touch
            let (middle, depth) = one.covered(&two)?;
            let lies = self.solid && one.normal.dot(two.normal) > 0.0 && depth > margin;
            return (lies && !self.joins(i, j, at)).then_some(Piece { triangles, ends: [middle, middle], lies });
        }
        let is_through = gap.distance <= 0.0 && through(&one, &two, margin);
        let is_search = (curved[0] || curved[1]) && !self.is_same(i, j);
        if !(is_through || gap.distance <= tolerance || is_search) || self.joins(i, j, at) {
            return None;
        }
        let line = common(&one, &two, tolerance);
        let piece = Piece { triangles, ends: line.unwrap_or([at, at]), lies: false };
        if is_through {
            return Some(piece);
        }
        // In the middle of the common line it shows best whether it is a crossing
        if gap.distance <= tolerance && self.rooms(tree, triangles, (piece.ends[0] + piece.ends[1]) * 0.5) {
            return Some(piece);
        }
        if !is_search {
            return None;
        }
        // The search goes over the curved one, so that its rim against a plane is found
        let (a, b) = if curved[0] { (i, j) } else { (j, i) };
        let pair = |a: usize, b: usize| Pair {
            one: &self.triangles[a],
            two: &self.triangles[b],
            sheets: [self.sheet(a), self.sheet(b)],
            rims: [self.rims(a), self.rims(b)],
            tolerance,
            slack: [self.beside[a] + tolerance, self.beside[b] + tolerance],
            solid: self.solid,
        };
        let mut found = pair(a, b).crossing();
        if found.is_none() && curved[0] && curved[1] {
            found = pair(b, a).crossing();
        }
        let at = found?;
        if self.joins(i, j, at) {
            return None;
        }
        Some(if line.is_some() { piece } else { Piece { triangles, ends: [at, at], lies: false } })
    }

    /// Whether the skin crosses itself in a place where two facets meet.
    fn rooms(&mut self, tree: &Tree, pair: [usize; 2], at: Vec3) -> bool {
        let faces = pair.map(|t| self.net.face_of[t]);
        let corner = |v: f64| (v * 1e4).round() as i64;
        let key = ([corner(at.x), corner(at.y), corner(at.z)], faces);
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        let solid = self.solid;
        let crosses = BALLS.into_iter().any(|radius| {
            let own = tree.around(at, radius);
            own.iter().for_each(|&t| {
                self.slack(t);
            });
            let around = Around {
                triangles: &self.triangles,
                corners: &self.net.mesh.triangles,
                across: &self.net.across,
                solid,
                own,
                at,
                radius,
            };
            around.cross(pair, &mut |t| self.beside[t])
        });
        self.known.insert(key, crosses);
        crosses
    }

    fn is_same(&mut self, i: usize, j: usize) -> bool {
        let [a, b] = [i, j].map(|t| self.net.mesh.surfaces[t]);
        let surfaces = &self.net.shapes.surfaces;
        *self.same.entry([a.min(b), a.max(b)]).or_insert_with(|| {
            let [one, two] = [a, b].map(|number| &surfaces[number as usize]);
            // A spline surface can come back to itself; all others that are in a body do not
            if a == b { !matches!(one, Surface::Spline(_)) } else { one.same(two).is_some() }
        })
    }

    /// Whether the skin leads from one triangle to the other without leaving a small ball around `at`. One ball is good
    /// for all places close to its middle: the pairs of one triangle are often asked one after the other.
    fn joins(&mut self, from: usize, to: usize, at: Vec3) -> bool {
        let (last, middle, reached) = &mut self.last;
        if *last != from || (at - *middle).length() > LOCAL / 4.0 {
            (*last, *middle) = (from, at);
            reached.clear();
            reached.insert(from);
            let mut open = vec![from];
            while let Some(t) = open.pop() {
                for side in 0..3 {
                    let next = (self.net.across[3 * t + side] / 3) as usize;
                    let (a, b) = self.triangles[t].side(side);
                    let is_near = (on_side(at, a, b) - at).length() <= LOCAL;
                    if is_near && next < self.triangles.len() && !reached.contains(&next) {
                        reached.insert(next);
                        open.push(next);
                    }
                }
            }
        }
        reached.contains(&to)
    }
}
