// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! One skin of a wall: its triangles, and the places on the exact faces behind them.
//!
//! The straight side of a facet at a hollow border, as at the rim of a hole, runs up to 0.002 mm outside of the face. So
//! what is found on such a side is moved to the exact edge first, onto both surfaces that meet there.

use super::Moved;
use crate::ground::Ground;
use body::Shapes;
use body::measure::Tree;
use body::{Body, Mesh};
use geom::{DISTANCE, Surface};
use num::{Error, Result, Vec3, solve};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Two surfaces with a smaller sine between them say the same about a place.
const LEVEL: f64 = 1e-3;
/// The way along an edge ends when a step is shorter than this, in millimetres.
const SHORT: f64 = 1e-9;

/// The part of a moved solid that belongs to the walls of at least one thickness.
pub(super) struct Skin<'a> {
    whole: &'a Moved,
    /// The numbers of its triangles in the whole body.
    pub triangles: Vec<u32>,
    /// Two, so that none is closed: a closed one would count as full.
    pub trees: Vec<Tree>,
}

/// The exact surfaces of a moved solid.
pub(super) struct Exact<'a> {
    body: &'a Body,
    grounds: BTreeMap<u32, Ground<'a>>,
    /// For the triangles that were looked at the parameters from which a walk on their surface begins.
    feet: RefCell<BTreeMap<u32, (f64, f64)>>,
    /// For each side the triangle behind it. Side `3 * t + k` leaves corner k of triangle t.
    behind: Vec<Option<u32>>,
    /// For each corner the sides that begin or end there and have another surface behind them.
    at: BTreeMap<u32, Vec<u32>>,
}

/// A place on a surface and the normal there.
#[derive(Clone, Copy)]
struct On {
    place: Vec3,
    normal: Vec3,
    foot: (f64, f64),
}

impl<'a> Exact<'a> {
    pub fn new(shapes: &'a Shapes, body: &'a Body) -> Exact<'a> {
        let mesh = &body.mesh;
        let mut grounds = BTreeMap::new();
        for surface in &mesh.surfaces {
            grounds.entry(*surface).or_insert_with(|| Ground::new(&shapes.surfaces[*surface as usize]));
        }
        let side = |i: usize| {
            let corners = mesh.triangles[i / 3];
            (corners[i % 3], corners[(i + 1) % 3])
        };
        let count = 3 * mesh.triangles.len();
        let sides: BTreeMap<(u32, u32), usize> = (0..count).map(|i| (side(i), i)).collect();
        let other = |i: usize| {
            let (a, b) = side(i);
            sides.get(&(b, a)).map(|other| (other / 3) as u32)
        };
        let behind: Vec<Option<u32>> = (0..count).map(other).collect();
        let mut at: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (i, other) in behind.iter().enumerate() {
            if other.is_some_and(|other| mesh.surfaces[other as usize] != mesh.surfaces[i / 3]) {
                let (a, b) = side(i);
                at.entry(a).or_default().push(i as u32);
                at.entry(b).or_default().push(i as u32);
            }
        }
        Exact { body, grounds, feet: RefCell::default(), behind, at }
    }

    fn corners(&self, triangle: u32) -> [Vec3; 3] {
        self.body.mesh.triangles[triangle as usize].map(|corner| self.body.mesh.points[corner as usize])
    }

    /// The parameters of a place on the surface of a triangle: of its first corner, on a cone of its middle, because a
    /// corner can be the tip and tells not on which side of that the triangle lies.
    fn foot(&self, triangle: u32, ground: &Ground) -> (f64, f64) {
        let known = self.feet.borrow().get(&triangle).copied();
        known.unwrap_or_else(|| {
            let corners = self.corners(triangle);
            let is_cone = matches!(ground.surface, Surface::Cone { .. });
            let place = if is_cone { (corners[0] + corners[1] + corners[2]) / 3.0 } else { corners[0] };
            let foot = ground.nearest(place, None);
            self.feet.borrow_mut().insert(triangle, (foot.u, foot.v));
            (foot.u, foot.v)
        })
    }

    /// The surface of a triangle at the place nearest to a point; `from` is where the walk begins.
    fn on(&self, triangle: u32, point: Vec3, from: Option<(f64, f64)>) -> On {
        let ground = &self.grounds[&self.body.mesh.surfaces[triangle as usize]];
        let foot = ground.nearest(point, Some(from.unwrap_or_else(|| self.foot(triangle, ground))));
        let normal = ground.surface.normal(foot.u, foot.v).unwrap_or(Vec3::ZERO);
        On { place: ground.surface.point(foot.u, foot.v), normal, foot: (foot.u, foot.v) }
    }

    fn surface(&self, triangle: u32) -> u32 {
        self.body.mesh.surfaces[triangle as usize]
    }

    /// The triangle behind a side when it lies on another surface.
    fn across(&self, triangle: u32, side: usize) -> Option<u32> {
        let other = self.behind[3 * triangle as usize + side]?;
        (self.surface(other) != self.surface(triangle)).then_some(other)
    }

    /// Moves a place near the edge between two triangles onto both of their surfaces.
    fn on_edge(&self, [one, two]: [u32; 2], mut place: Vec3) -> (Vec3, [On; 2]) {
        let mut both = [self.on(one, place, None), self.on(two, place, None)];
        for _ in 0..20 {
            let [a, b] = both;
            let along = a.normal.cross(b.normal);
            let row = |v: Vec3| [v.x, v.y, v.z];
            let off = [(a.place - place).dot(a.normal), (b.place - place).dot(b.normal)];
            let step = if along.length() > LEVEL {
                solve([row(a.normal), row(b.normal), row(along)], [off[0], off[1], 0.0])
                    .map(|step| Vec3::new(step[0], step[1], step[2]))
            } else {
                Some((a.place + b.place) / 2.0 - place)
            };
            let Some(step) = step else { break };
            place = place + step;
            both = [self.on(one, place, Some(a.foot)), self.on(two, place, Some(b.foot))];
            if step.length() < 1e-12 * (1.0 + place.length()) {
                break;
            }
        }
        (place, both)
    }

    /// The place on the edge between two triangles that is nearest to a point, near `place`.
    fn nearest_on_edge(&self, sides: [u32; 2], place: Vec3, point: Vec3) -> Vec3 {
        let (mut place, mut both) = self.on_edge(sides, place);
        let mut best = place;
        for _ in 0..20 {
            let Some(along) = both[0].normal.cross(both[1].normal).unit() else { break };
            if both[0].normal.cross(both[1].normal).length() < LEVEL {
                break;
            }
            let step = along * (point - place).dot(along);
            // A long step would leave the edge of these two triangles
            if step.length() < SHORT || step.length() > (point - place).length() {
                break;
            }
            (place, both) = self.on_edge(sides, place + step);
            if (place - point).length() >= (best - point).length() {
                break;
            }
            best = place;
        }
        best
    }

    /// Places of the exact face on and behind a triangle: a corner, the middles of two sides, and one inside.
    pub fn places(&self, triangle: u32) -> [Vec3; 4] {
        let corners = self.corners(triangle);
        let middle = |k: usize| {
            let middle = (corners[k] + corners[(k + 1) % 3]) / 2.0;
            match self.across(triangle, k) {
                Some(other) => (self.on_edge([triangle, other], middle).0, true),
                None => (self.on(triangle, middle, None).place, false),
            }
        };
        let middles = [middle(0), middle(1), middle(2)];
        // Between the border and the corner opposite: never in the strip between the border and its side
        let inside = match middles.iter().position(|(_, border)| *border) {
            Some(k) => (middles[k].0 + corners[(k + 2) % 3]) / 2.0,
            None => (corners[0] + corners[1] + corners[2]) / 3.0,
        };
        let on = |place: Vec3| self.on(triangle, place, None).place;
        [on(corners[0]), middles[0].0, middles[1].0, on(inside)]
    }

    /// The sides on the border of the face of a triangle that a place on it lies on, or whose ends it lies on.
    fn borders(&self, triangle: u32, near: Vec3) -> Vec<Border> {
        let numbers = self.body.mesh.triangles[triangle as usize];
        let corners = self.corners(triangle);
        let surface = self.body.mesh.surfaces[triangle as usize];
        let mut sides = Vec::new();
        for k in 0..3 {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            let along = (b - a).unit().unwrap_or(Vec3::ZERO);
            let beside = (near - a) - along * (near - a).dot(along);
            if beside.length() <= CLOSE {
                sides.push(3 * triangle + k as u32);
            }
            if (near - a).length() <= CLOSE {
                let all = self.at.get(&numbers[k]).into_iter().flatten();
                sides.extend(all.filter(|side| self.body.mesh.surfaces[**side as usize / 3] == surface));
            }
        }
        sides.sort_unstable();
        sides.dedup();
        let border = |side: u32| {
            let (triangle, k) = (side / 3, side as usize % 3);
            let [a, b, c] = [0, 1, 2].map(|i| self.corners(triangle)[(k + i) % 3]);
            let way = (b - a).unit()?;
            // Out of the face, along it and across its border
            let out = way.cross((b - a).cross(c - a).unit()?);
            Some(Border { sides: [triangle, self.across(triangle, k)?], ends: [a, b], out })
        };
        sides.into_iter().filter_map(border).collect()
    }

    /// The place on the exact face behind a triangle that is nearest to a point. `near` is the nearest one on the
    /// triangle itself.
    pub fn nearest(&self, triangle: u32, near: Vec3, point: Vec3) -> Vec3 {
        let own = self.on(triangle, near, None);
        let foot = self.on(triangle, point, Some(own.foot)).place;
        let far = (point - near).length();
        let found = if (foot - own.place).length() < BESIDE * far + DISTANCE { foot } else { own.place };
        let borders = self.borders(triangle, near);
        let edges: Vec<Vec3> = borders.iter().map(|b| self.nearest_on_edge(b.sides, near, point)).collect();
        let beyond = |i: usize| (found - edges[i]).dot(borders[i].out) > 0.0;
        let crossed: Vec<usize> = (0..borders.len()).filter(|i| beyond(*i)).collect();
        // In a hollow corner the face goes on beside one of the two sides
        let hollow = matches!(&borders[..], [a, b] if a.turns_out(b));
        if crossed.is_empty() || (hollow && crossed.len() < 2) {
            return found;
        }
        // An edge ends where the next one begins. How far a place lies beside that one says too little where the wall is
        // hardly thicker than `CLOSE`, and at a corner as sharp as a needle
        let there = |i: &usize| {
            let ends_before = |other: &Border| {
                (edges[*i] - other.ends[0]).dot(other.out) > CLOSE || borders[*i].is_beyond(other, edges[*i])
            };
            hollow || !borders.iter().any(ends_before)
        };
        let ends = || borders.iter().flat_map(|border| border.ends);
        let nearest = |all: &mut dyn Iterator<Item = Vec3>, to: Vec3| {
            all.min_by(|a, b| (*a - to).length().total_cmp(&(*b - to).length()))
        };
        nearest(&mut crossed.iter().filter(|i| there(i)).map(|i| edges[*i]), point)
            .or_else(|| nearest(&mut ends(), near))
            .unwrap_or(found)
    }

    /// The same when that place can lie beyond the border of its face: the facets of a round face lie a little below it,
    /// and so the nearest one of the skin can belong to the face beside the right one. Then the face there is asked.
    pub fn nearest_beside(&self, skin: &Skin, (mut place, mut triangle): (Vec3, u32), point: Vec3) -> (Vec3, u32) {
        for _ in 0..FACES_ON {
            let (there, beside) = skin.nearest(place);
            if self.surface(beside) == self.surface(triangle) {
                break;
            }
            // So near to the border that the facets do not tell on which side of it the place lies, both are asked
            let back = self.borders(beside, there).into_iter().map(|border| border.sides[1]);
            let back = back.filter(|other| self.surface(*other) == self.surface(triangle));
            let all = back.chain([beside]).map(|triangle| (self.nearest(triangle, there, point), triangle));
            let nearest = all.min_by(|a, b| (a.0 - point).length().total_cmp(&(b.0 - point).length()));
            let Some(found) = nearest else { break };
            if self.surface(found.1) == self.surface(triangle) {
                return found;
            }
            (place, triangle) = found;
        }
        (place, triangle)
    }
}

/// So many faces one after the other can be narrower than the way from the nearest facet to the right place.
const FACES_ON: usize = 4;

/// A side of a triangle on the border of its face.
struct Border {
    /// The triangle and the one behind the side.
    sides: [u32; 2],
    ends: [Vec3; 2],
    /// Out of the face, square to the side.
    out: Vec3,
}

impl Border {
    /// Does a place on this side lie beyond the end where the other one begins, and turns away?
    fn is_beyond(&self, other: &Border, place: Vec3) -> bool {
        let shared = [0, 1].into_iter().find(|end| (self.ends[*end] - other.ends[1 - end]).length() < CLOSE);
        shared.is_some_and(|end| {
            let (corner, way) = (self.ends[end], self.ends[end] - self.ends[1 - end]);
            let next = other.ends[end] - other.ends[1 - end];
            let turns = way.dot(next) < ONWARDS * way.length() * next.length();
            turns && (place - corner).dot(way) > 0.0
        })
    }

    /// Two sides one after the other, between which the face has more than half a turn of room.
    fn turns_out(&self, other: &Border) -> bool {
        let leads = |a: &Border, b: &Border| (a.ends[1] - b.ends[0]).length() < CLOSE;
        let turn = |a: &Border, b: &Border| (b.ends[1] - b.ends[0]).dot(a.out) > 0.0;
        leads(self, other) && turn(self, other) || leads(other, self) && turn(other, self)
    }
}

/// So near to a side or a corner of a facet, in millimetres, a place can belong to the edge there.
const CLOSE: f64 = 2.0 * DISTANCE;

/// The cosine of the angle up to which two sides are facets of one curve.
const ONWARDS: f64 = 0.9;

/// Facets lean by a few hundredths against their surface, and so the nearest place on them is that much of the distance
/// beside the nearest one on the surface.
const BESIDE: f64 = 0.05;

impl<'a> Skin<'a> {
    /// The triangles of a moved solid whose old faces pass a test.
    pub fn new(whole: &'a Moved, counts: impl Fn(usize) -> bool) -> Result<Option<Skin<'a>>> {
        let all = 0..whole.faces.len() as u32;
        let triangles: Vec<u32> = all.filter(|t| counts(whole.faces[*t as usize] as usize)).collect();
        let Some((last, others)) = triangles.split_last() else { return Ok(None) };
        let mut trees = vec![part(&whole.body.mesh, std::slice::from_ref(last))?];
        if !others.is_empty() {
            trees.push(part(&whole.body.mesh, others)?);
        }
        Ok(Some(Skin { whole, trees, triangles }))
    }

    /// The nearest place on the facets and the number of its triangle.
    pub fn nearest(&self, place: Vec3) -> (Vec3, u32) {
        let last = self.trees[0].nearest(place);
        let mut best = (last, self.triangles.len() - 1);
        if let Some(others) = self.trees.get(1) {
            let nearest = others.nearest(place);
            if nearest.distance < last.distance {
                best = (nearest, nearest.triangle as usize);
            }
        }
        (best.0.point, self.triangles[best.1])
    }

    /// The old face of a triangle.
    pub fn face(&self, triangle: u32) -> usize {
        self.whole.faces[triangle as usize] as usize
    }

    /// The old face and the corners of all its triangles.
    pub fn facets(&self) -> impl Iterator<Item = (u32, [Vec3; 3])> {
        let mesh = &self.whole.body.mesh;
        let corners = |t: u32| mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
        self.triangles.iter().map(move |t| (self.whole.faces[*t as usize], corners(*t)))
    }
}

fn part(mesh: &Mesh, triangles: &[u32]) -> Result<Tree> {
    // Only the points that are used: the tree takes a copy of the triangles
    let mut points = Vec::with_capacity(3 * triangles.len());
    let mut numbers = BTreeMap::new();
    let mut corners = Vec::with_capacity(triangles.len());
    for triangle in triangles {
        corners.push(mesh.triangles[*triangle as usize].map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                points.push(mesh.points[corner as usize]);
                points.len() as u32 - 1
            })
        }));
    }
    let surfaces = triangles.iter().map(|t| mesh.surfaces[*t as usize]).collect();
    Tree::new(&Mesh { points, triangles: corners, surfaces })
}

/// Triangles to measure from, none of them joined to another.
pub(super) fn apart(facets: &[[Vec3; 3]]) -> Result<Tree> {
    let triangles = (0..facets.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    Tree::new(&Mesh { points: facets.concat(), triangles, surfaces: vec![0; facets.len()] })
        .map_err(|error| Error { text: format!("facets of a wall: {}", error.text), ..error })
}
