// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Triangles that go through each other.

use super::grid::Map;
use super::many::pieces;
use num::Vec3;

/// Whether two triangles of a mesh go through each other, each with the numbers of its corners and their places. That they
/// share corners or a side is no crossing, and touching is none either.
pub fn cross(a: ([u32; 3], [Vec3; 3]), b: ([u32; 3], [Vec3; 3])) -> bool {
    pierces(a, b) || pierces(b, a)
}

/// Whether a side of the first triangle goes through the inside of the second one.
fn pierces((own, at): ([u32; 3], [Vec3; 3]), (other, [a, b, c]): ([u32; 3], [Vec3; 3])) -> bool {
    let side = |p: Vec3, a: Vec3, b: Vec3, c: Vec3| (a - p).dot((b - p).cross(c - p));
    (0..3).any(|k| {
        let next = (k + 1) % 3;
        if other.contains(&own[k]) || other.contains(&own[next]) {
            return false;
        }
        let (from, to) = (at[k], at[next]);
        let normal = (b - a).cross(c - a);
        let (up, down) = ((from - a).dot(normal), (to - a).dot(normal));
        // What lies nearer to the plane than its last digits lies in it.
        let last = 1e-13 * normal.length();
        if up.abs() <= last || down.abs() <= last || (up < 0.0) == (down < 0.0) {
            return false;
        }
        let sides = [side(from, to, a, b), side(from, to, b, c), side(from, to, c, a)];
        sides.iter().all(|&side| side > 0.0) || sides.iter().all(|&side| side < 0.0)
    })
}

/// The numbers of the triangles that go through another one. Those with a corner twice are none.
pub fn crossings(points: &[Vec3], triangles: &[[u32; 3]], size: f64) -> Vec<usize> {
    let at = |i: usize| (triangles[i], triangles[i].map(|corner| points[corner as usize]));
    let is_one = |i: usize| triangles[i][0] != triangles[i][1];
    let mut rooms = Rooms::new(size);
    (0..triangles.len()).filter(|&i| is_one(i)).for_each(|i| rooms.add(i, at(i).1));
    let through = |i: usize| rooms.near(at(i).1).into_iter().any(|other| other != i && cross(at(i), at(other)));
    let found = pieces(triangles.len(), 1024, |range| range.filter(|&i| is_one(i) && through(i)).collect::<Vec<_>>());
    found.concat()
}

/// Triangles by the room of space in which they are, to find those near others.
pub struct Rooms {
    size: f64,
    rooms: Map<[i64; 3], Vec<usize>>,
}

impl Rooms {
    pub fn new(size: f64) -> Rooms {
        Rooms { size, rooms: Map::default() }
    }

    /// Adds the triangle of this number. One that has become smaller can stay as it is.
    pub fn add(&mut self, i: usize, at: [Vec3; 3]) {
        for room in self.around(at) {
            self.rooms.entry(room).or_default().push(i);
        }
    }

    /// The numbers of all triangles that may touch this one.
    pub fn near(&self, at: [Vec3; 3]) -> Vec<usize> {
        let mut near: Vec<usize> =
            self.around(at).filter_map(|room| self.rooms.get(&room)).flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        near
    }

    fn around(&self, at: [Vec3; 3]) -> impl Iterator<Item = [i64; 3]> + use<> {
        let rooms = at.map(|p| [p.x, p.y, p.z].map(|k| (k / self.size).floor() as i64));
        let [x, y, z] = [0, 1, 2].map(|axis| {
            let all = rooms.map(|room| room[axis]);
            all[0].min(all[1]).min(all[2])..=all[0].max(all[1]).max(all[2])
        });
        x.flat_map(move |x| {
            let z = z.clone();
            y.clone().flat_map(move |y| z.clone().map(move |z| [x, y, z]))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_triangles() {
        let v = Vec3::new;
        let flat = ([0, 1, 2], [v(0.0, 0.0, 0.0), v(4.0, 0.0, 0.0), v(0.0, 4.0, 0.0)]);
        let with = |numbers: [u32; 3], at: [Vec3; 3]| cross(flat, (numbers, at)) || cross((numbers, at), flat);
        // Through its middle, beside it, above it, and with a corner on it
        assert!(with([3, 4, 5], [v(1.0, 1.0, -1.0), v(1.0, 1.0, 1.0), v(9.0, 9.0, 1.0)]));
        assert!(!with([3, 4, 5], [v(3.0, 3.0, -1.0), v(3.0, 3.0, 1.0), v(9.0, 9.0, 1.0)]));
        assert!(!with([3, 4, 5], [v(1.0, 1.0, 0.5), v(1.0, 1.0, 1.0), v(9.0, 9.0, 1.0)]));
        assert!(!with([3, 4, 5], [v(1.0, 1.0, 0.0), v(1.0, 1.0, 1.0), v(9.0, 9.0, 1.0)]));
        // One corner in common: away from it, and through it
        assert!(!with([0, 4, 5], [v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0), v(1.0, 2.0, 1.0)]));
        assert!(with([0, 4, 5], [v(0.0, 0.0, 0.0), v(1.0, 1.0, 1.0), v(1.0, 1.0, -1.0)]));
    }

    #[test]
    fn crossings_name_both_triangles() {
        let points =
            [(0.0, 0.0, 0.0), (4.0, 0.0, 0.0), (0.0, 4.0, 0.0), (1.0, 1.0, -1.0), (1.0, 1.0, 1.0), (9.0, 9.0, 1.0)];
        let points = points.map(|(x, y, z)| Vec3::new(x, y, z));
        assert_eq!(crossings(&points, &[[0, 1, 2], [3, 4, 5]], 1.0), [0, 1]);
        assert_eq!(crossings(&points, &[[0, 1, 2], [0, 2, 1], [2, 4, 5]], 1.0), [] as [usize; 0]);
    }

    #[test]
    fn rooms_find_what_is_near() {
        let at = |x: f64| [Vec3::new(x, 0.0, 0.0), Vec3::new(x + 1.0, 0.0, 0.0), Vec3::new(x, 1.0, 0.0)];
        let mut rooms = Rooms::new(0.5);
        (0..10).for_each(|i| rooms.add(i, at(3.0 * i as f64)));
        assert_eq!(rooms.near(at(6.2)), [2]);
        // The first one ends at 4, in the room up to 4.5.
        assert_eq!(rooms.near(at(4.6)), [] as [usize; 0]);
    }
}
