// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes points out of a mesh.
//!
//! Side `3 * t + k` leaves corner k of triangle t, as in `Net`. The sides that leave a point, one for each of its
//! triangles, are its ring, counter-clockwise seen from outside. A point goes away by being drawn into a neighbour
//! along the side between them: the triangles that have both vanish, the others get the neighbour in its place.

use super::line::needed;
use super::{Coarse, Light, NONE, Seen, Skin};
use crate::measure::{Net, nearest_on_line, nearest_on_triangle, square};
use crate::{Shapes, Topology};
use num::Vec3;

/// Points go away in so many rounds, first those that nobody misses. In every round the allowed angle grows by
/// `GROWTH`, and the distance by its square, as on a round surface. So triangles grow evenly, and fewer are left: on a
/// ball a third of what two rounds leave. Each round goes over the points once: a second time takes hardly any away.
const ROUNDS: i32 = 5;
const GROWTH: f64 = 1.25;
/// Distances are worked out from the normals at the corners, as if a surface bent evenly between them. Where it does
/// not, a triangle can be farther away: 1.35 times on tori, the most of many tried. So many times is said.
const UNEVEN: f64 = 1.5;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// In the middle of a face.
    Inside,
    /// Along an edge, but not needed to draw it.
    Line,
    /// Stays.
    Fixed,
    /// Stays, and nothing is drawn into it: here the mesh touches itself.
    Pinched,
    Gone,
}

pub(super) struct Thin<'a> {
    /// Of the mesh.
    places: &'a [Vec3],
    points: Vec<Seen>,
    corners: Vec<u32>,
    across: Vec<u32>,
    /// The face of each triangle, `NONE` for one that is gone.
    face_of: Vec<u32>,
    /// A side that leaves each point of the mesh; at a free border the one along it.
    start: Vec<u32>,
    kinds: Vec<Kind>,
    /// How far each triangle is from the surface under it, as the places that went away there tell, in millimetres.
    off: Vec<f32>,
    /// When a point of the mesh was last seen beside another, counted in `now`.
    marks: Vec<u32>,
    now: u32,
    /// Whether the body has free borders.
    open: bool,
    coarse: Coarse,
}

/// What a mesh may be like in one round.
struct Limit {
    distance: f64,
    cos: f64,
}

/// The triangles around a point.
#[derive(Default)]
struct Ring {
    /// Each with the side that leaves the point, and its other two corners as numbers in `Thin::points`.
    around: Vec<(u32, [u32; 2])>,
    /// Whether they go all the way round.
    closed: bool,
}

fn after(side: u32) -> u32 {
    if side % 3 == 2 { side - 2 } else { side + 1 }
}

fn before(side: u32) -> u32 {
    if side.is_multiple_of(3) { side + 2 } else { side - 1 }
}

impl<'a> Thin<'a> {
    pub fn new(net: Net<'a>, skin: Skin, lines: &[Vec<u32>], coarse: &Coarse) -> Thin<'a> {
        let count = net.mesh.points.len();
        let mut start = vec![NONE; count];
        // How many sides leave each point, and how many of its edges are borders of a face.
        let (mut sides, mut borders) = (vec![0u32; count], vec![0u32; count]);
        let mut open = false;
        for side in 0..net.across.len() as u32 {
            let from = net.from(side) as usize;
            sides[from] += 1;
            borders[from] += u32::from(net.is_border(side));
            if net.across[side as usize] == NONE {
                open = true;
                start[from] = side;
                borders[net.to(side) as usize] += 1;
            } else if start[from] == NONE {
                start[from] = side;
            }
        }
        let kind = |borders: &u32| match borders {
            0 => Kind::Inside,
            2 => Kind::Line,
            _ => Kind::Fixed,
        };
        let mut kinds: Vec<Kind> = borders.iter().map(kind).collect();
        for line in lines {
            let places: Vec<Vec3> = line.iter().map(|&point| net.point(point)).collect();
            for at in needed(&places, coarse) {
                kinds[line[at] as usize] = Kind::Fixed;
            }
        }
        let mut thin = Thin {
            places: &net.mesh.points,
            points: skin.points,
            corners: skin.corners,
            face_of: net.face_of,
            off: vec![0.0; net.across.len() / 3],
            across: net.across,
            start,
            kinds,
            marks: vec![0; count],
            now: 0,
            open,
            coarse: *coarse,
        };
        let mut ring = Ring::default();
        for (point, &sides) in sides.iter().enumerate() {
            if sides > 0 && !thin.look_around(point as u32, sides as usize, &mut ring) {
                thin.kinds[point] = Kind::Pinched;
            }
        }
        thin
    }

    pub fn is_there(&self, point: u32) -> bool {
        self.kinds[point as usize] != Kind::Gone
    }

    pub fn work(&mut self) {
        let is_loose = |kind: Kind| matches!(kind, Kind::Inside | Kind::Line);
        let mut left: Vec<u32> = (0..self.kinds.len() as u32).filter(|&p| is_loose(self.kinds[p as usize])).collect();
        left.retain(|&point| self.start[point as usize] != NONE);
        let mut ring = Ring::default();
        for round in (0..ROUNDS).rev() {
            let part = GROWTH.powi(round);
            let limit =
                Limit { distance: self.coarse.distance / (part * part), cos: (self.coarse.normals / part).cos() };
            left.retain(|&point| !self.take_away(point, &limit, &mut ring));
        }
    }

    /// Fills the ring of a point. False when it does not have as many triangles as it should.
    fn look_around(&self, point: u32, most: usize, ring: &mut Ring) -> bool {
        ring.around.clear();
        ring.closed = true;
        let start = self.start[point as usize];
        let mut side = start;
        loop {
            let last = before(side);
            ring.around.push((side, [self.corners[after(side) as usize], self.corners[last as usize]]));
            side = self.across[last as usize];
            if side == NONE {
                ring.closed = false;
                break;
            }
            if side == start || ring.around.len() == most {
                break;
            }
        }
        ring.around.len() == most && (side == start || side == NONE)
    }

    fn place(&self, corner: u32) -> Vec3 {
        self.places[self.points[corner as usize].point as usize]
    }

    fn point(&self, corner: u32) -> u32 {
        self.points[corner as usize].point
    }

    /// Draws a point into the neighbour where the least changes. False when it has to stay.
    fn take_away(&mut self, point: u32, limit: &Limit, ring: &mut Ring) -> bool {
        self.look_around(point, usize::MAX, ring);
        let is_line = self.kinds[point as usize] == Kind::Line;
        let (mut best, mut least) = (None, f64::INFINITY);
        let sides = ring.around.iter().map(|&(side, [next, _])| (self.is_border(side), next));
        let end = (!ring.closed).then(|| (true, ring.around[ring.around.len() - 1].1[1]));
        for (is_border, corner) in sides.chain(end) {
            let into = self.point(corner);
            if is_line != is_border || self.kinds[into as usize] == Kind::Pinched {
                continue;
            }
            if let Some(cost) = self.cost(ring, into, limit, least) {
                (best, least) = (Some(into), cost);
            }
        }
        let Some(into) = best else {
            return false;
        };
        if !self.stays_whole(ring, into) {
            return false;
        }
        let Some(off) = self.distance(point, into, ring, limit) else {
            return false;
        };
        self.draw(point, into, ring, off);
        true
    }

    fn is_border(&self, side: u32) -> bool {
        let other = self.across[side as usize];
        other == NONE || self.face_of[(other / 3) as usize] != self.face_of[(side / 3) as usize]
    }

    /// The corner of `into` for the triangles of the ring on this face.
    fn corner_on(&self, ring: &Ring, into: u32, face: u32) -> Option<u32> {
        let both = ring.around.iter().flat_map(|(_, ends)| ends);
        both.copied().find(|&corner| self.point(corner) == into && self.points[corner as usize].face == face)
    }

    /// How much of what the limit allows the new triangles take. `None` when it is too much, or not less than `least`.
    fn cost(&self, ring: &Ring, into: u32, limit: &Limit, least: f64) -> Option<f64> {
        let mut most = 0.0f64;
        let mut known = (NONE, 0);
        for (side, [next, last]) in &ring.around {
            if self.point(*next) == into || self.point(*last) == into {
                continue;
            }
            let face = self.face_of[(side / 3) as usize];
            if known.0 != face {
                known = (face, self.corner_on(ring, into, face)?);
            }
            most = most.max(self.strain([known.1, *next, *last], limit)?);
            if most >= least {
                return None;
            }
        }
        Some(most)
    }

    /// How much of what the limit allows this new triangle takes. Its first corner is the new one.
    fn strain(&self, corners: [u32; 3], limit: &Limit) -> Option<f64> {
        let [a, b, c] = corners.map(|corner| self.place(corner));
        let normals = corners.map(|corner| self.points[corner as usize].normal);
        let (to_b, to_c) = (b - a, c - a);
        let across = to_b.cross(to_c);
        let size = square(across);
        if size == 0.0 {
            return None;
        }
        // The triangle looks the way the surface does. A corner without a normal, as the tip of a cone, says nothing.
        let turned = |normal: Vec3| {
            let along = across.dot(normal);
            normal != Vec3::ZERO && (along <= 0.0 || along * along < limit.cos * limit.cos * size)
        };
        if normals.into_iter().any(turned) {
            return None;
        }
        let mut most = rise([a, b, c], normals) / limit.distance;
        for normal in [normals[1], normals[2]] {
            if normal != Vec3::ZERO && normals[0] != Vec3::ZERO {
                most = most.max((1.0 - normals[0].dot(normal)) / (1.0 - limit.cos));
            }
        }
        (most <= 1.0).then_some(most)
    }

    /// Whether the mesh stays one skin: no edge may get a third triangle, and no two triangles the same corners.
    fn stays_whole(&mut self, ring: &Ring, into: u32) -> bool {
        self.now += 1;
        let mut vanish = 0;
        for &(_, ends) in &ring.around {
            let ends = ends.map(|corner| self.point(corner));
            vanish += usize::from(ends.contains(&into));
            for end in ends {
                self.marks[end as usize] = self.now;
            }
        }
        if vanish == ring.around.len() {
            return false;
        }
        let (mut shared, mut count, mut closed) = (0, 0, ring.closed);
        let start = self.start[into as usize];
        let mut side = start;
        loop {
            count += 1;
            let to = self.point(self.corners[after(side) as usize]);
            shared += usize::from(self.marks[to as usize] == self.now);
            let last = before(side);
            side = self.across[last as usize];
            if side == NONE {
                let end = self.point(self.corners[last as usize]);
                shared += usize::from(self.marks[end as usize] == self.now);
                closed = false;
                break;
            }
            if side == start {
                break;
            }
        }
        // Two points with three triangles each are a tetrahedron, of which nothing would be left.
        shared == vanish && (!closed || count > 3 || ring.around.len() > 3)
    }

    /// How far the new triangles are from the surface, `None` when that is too far.
    ///
    /// It was `old` in the middle of an old triangle and nothing at its corners, and falls between them as on any
    /// smooth surface: with the part `x` of the way to the corner that goes away it is `old` · 3/4 · (1 - x) · (1 + 3
    /// x). The new triangles pass this corner at the distance `near`, and the old triangle at `x` · `near`. The sum is
    /// largest for `x` = 1/3 + 2/9 · `near` / `old`, and at the corner itself when that is more than 1.
    fn distance(&self, point: u32, into: u32, ring: &Ring, limit: &Limit) -> Option<f64> {
        let (place, target) = (self.places[point as usize], self.places[into as usize]);
        let (mut near, mut old) = (f64::INFINITY, 0.0f32);
        let mut beside = 0.0f64;
        for (side, ends) in &ring.around {
            old = old.max(self.off[(side / 3) as usize]);
            let [next, last] = ends.map(|corner| self.place(corner));
            if !ends.iter().any(|&corner| self.point(corner) == into) {
                near = near.min(square(place - nearest_on_triangle(place, &[target, next, last])));
            }
            // Of an edge the new piece has to be near as well.
            let is_end = self.across[before(*side) as usize] == NONE;
            for (is_border, corner, other) in [(self.is_border(*side), ends[0], next), (is_end, ends[1], last)] {
                if is_border && self.point(corner) != into {
                    beside = beside.max(square(place - nearest_on_line(place, target, other)));
                }
            }
        }
        let (old, near) = (f64::from(old), near.max(beside).sqrt());
        let off = if near >= 3.0 * old { near } else { old + near / 3.0 + near * near / (9.0 * old) };
        (off <= limit.distance).then_some(off)
    }

    fn draw(&mut self, point: u32, into: u32, ring: &Ring, off: f64) {
        let off = off as f32;
        let corner_of = |face: u32| self.corner_on(ring, into, face);
        let corners: Vec<Option<u32>> =
            ring.around.iter().map(|&(side, _)| corner_of(self.face_of[(side / 3) as usize])).collect();
        for (&(side, ends), corner) in ring.around.iter().zip(corners) {
            let triangle = (side / 3) as usize;
            let [next, last] = ends.map(|corner| self.point(corner));
            if next != into && last != into {
                // `cost` has asked for the same corner before.
                self.corners[side as usize] = corner.unwrap_or(self.corners[side as usize]);
                self.off[triangle] = off;
                self.start[into as usize] = side;
                self.start[next as usize] = after(side);
                self.start[last as usize] = before(side);
                continue;
            }
            // The two triangles beside this one become neighbours.
            let beside = if next == into { before(side) } else { side };
            let (one, two) = (self.across[after(side) as usize], self.across[beside as usize]);
            if one != NONE {
                self.across[one as usize] = two;
            }
            if two != NONE {
                self.across[two as usize] = one;
            }
            self.face_of[triangle] = NONE;
        }
        self.kinds[point as usize] = Kind::Gone;
        if self.open {
            for &(_, ends) in &ring.around {
                for corner in ends {
                    self.begin_at_border(self.point(corner));
                }
            }
        }
    }

    /// Goes back around a point to the free border, if it has one.
    fn begin_at_border(&mut self, point: u32) {
        let first = self.start[point as usize];
        let mut side = first;
        loop {
            let other = self.across[side as usize];
            if other == NONE {
                break;
            }
            side = after(other);
            if side == first {
                break;
            }
        }
        self.start[point as usize] = side;
    }

    /// The points and triangles that are left, face by face, without the lines.
    pub fn finish(self, shapes: &Shapes, topology: &Topology) -> Light {
        let mut known = vec![NONE; self.points.len()];
        let (mut points, mut triangles, mut distance) = (Vec::new(), Vec::new(), 0.0f64);
        for face in &topology.faces {
            let surface = &shapes.surfaces[face.surface as usize];
            for &triangle in &face.triangles {
                if self.face_of[triangle as usize] == NONE {
                    continue;
                }
                let corners = [0, 1, 2].map(|k| self.corners[3 * triangle as usize + k]);
                let normals = corners.map(|corner| self.points[corner as usize].normal);
                let rise = rise(corners.map(|corner| self.place(corner)), normals);
                distance = distance.max(f64::from(self.off[triangle as usize])).max(rise);
                let own = || {
                    let [a, b, c] = corners.map(|corner| self.place(corner));
                    let foot = surface.nearest((a + b + c) / 3.0);
                    let normal = surface.normal(foot.u, foot.v).map(|n| if face.reversed { -n } else { n });
                    normal.or_else(|| (b - a).cross(c - a).unit()).unwrap_or(Vec3::Z)
                };
                triangles.push(corners.map(|corner| {
                    let seen = self.points[corner as usize];
                    let is_known = known[corner as usize] != NONE;
                    if !is_known {
                        known[corner as usize] = points.len() as u32;
                        points.push(seen);
                    }
                    if seen.normal != Vec3::ZERO {
                        return known[corner as usize];
                    }
                    if is_known {
                        points.push(seen);
                    }
                    let last = points.len() - 1;
                    points[last].normal = own();
                    last as u32
                }));
            }
        }
        Light { points, triangles, lines: Vec::new(), distance: UNEVEN * distance }
    }
}

/// How far a smooth surface with these normals at the corners of a triangle rises over it. Over a side an arc rises to
/// a quarter of what its tangents do on the way. A surface of the second degree with the heights a, b and c over the
/// sides has 4 (x y a + y z b + z x c) at the place with the parts x, y and z of the corners. That is largest inside
/// when none of the three is more than the other two together, else over a side. A normal that is zero says nothing.
fn rise(corners: [Vec3; 3], normals: [Vec3; 3]) -> f64 {
    largest([(0, 1), (1, 2), (2, 0)].map(|(i, k)| {
        let way = corners[k] - corners[i];
        normals[i].dot(way).abs().max(normals[k].dot(way).abs()) / 4.0
    }))
}

/// The largest height over a triangle with these heights over its sides, at most 4/3 of the largest of them. With
/// a >= b >= c inside, it is 4 a b c / (4 b c - e²) for e = b + c - a. Written with the squares of all three, the lower
/// part is the difference of large numbers: on a cylinder, where c is only rounding, it could become zero.
fn largest(mut heights: [f64; 3]) -> f64 {
    heights.sort_by(|a, b| b.total_cmp(a));
    let [a, b, c] = heights;
    let inside = c - (a - b);
    if inside <= 0.0 { a } else { a / (1.0 - inside / c * (inside / (4.0 * b))) }
}

#[cfg(test)]
mod tests {
    use super::largest;

    /// The largest value of 4 (x y a + y z b + z x c) with x + y + z = 1, tried on a fine grid.
    fn tried([a, b, c]: [f64; 3]) -> f64 {
        const STEPS: u32 = 400;
        let mut most = 0.0f64;
        for i in 0..=STEPS {
            for k in 0..=STEPS - i {
                let [x, y] = [i, k].map(|part| f64::from(part) / f64::from(STEPS));
                let z = 1.0 - x - y;
                most = most.max(4.0 * (x * y * a + y * z * b + z * x * c));
            }
        }
        most
    }

    #[test]
    fn the_height_over_a_triangle_is_the_largest_one() {
        for heights in [[1.0, 1.0, 1.0], [3.0, 4.0, 5.0], [5.0, 1.0, 2.0], [0.2, 1.0, 0.9], [0.0, 2.0, 2.0], [0.0; 3]] {
            let (found, tried) = (largest(heights), tried(heights));
            assert!(found >= tried - 1e-12 && found <= tried + 1e-4, "{heights:?}: {found}, but {tried} by trying");
        }
        assert_eq!(largest([3.0; 3]), 4.0);
    }

    /// The heights of a triangle on a thin rod: over the side along the rod there is only rounding.
    #[test]
    fn a_side_that_is_flat_but_for_rounding_changes_nothing() {
        let round = 0.00042775693131069697;
        let found = largest([2.9109756798294235e-20, round, round]);
        assert!((found - round).abs() < 1e-12 * round, "{found}");
    }
}
