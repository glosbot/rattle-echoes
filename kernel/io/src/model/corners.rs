// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces with more than three corners, cut into triangles.

use num::{Vec2, Vec3, side_of_line};
use std::cmp::Ordering;

/// The most corners of one face that are cut into triangles, unless every corner is seen from every other one: the time
/// grows with the square of the number.
const MOST: usize = 4096;

/// Cuts faces into triangles. One for many faces, so that its lists are made once.
#[derive(Debug, Default)]
pub(crate) struct Corners {
    flat: Vec<Vec2>,
    left: Vec<u32>,
    /// The triangles of the last face, as numbers of its corners, in its direction.
    pub triangles: Vec<[u32; 3]>,
}

impl Corners {
    /// Fills `triangles` for a face with these corners, given one after the other around it. The face is looked at along
    /// its mean normal; corners that lie in a hollow of it are allowed. An error for a face whose border crosses itself
    /// there, and for one with too many corners.
    pub fn cut(&mut self, points: &[Vec3]) -> Result<(), &'static str> {
        self.triangles.clear();
        let count = points.len() as u32;
        match points {
            [] | [_] | [_, _] => return Err("a face with fewer than three corners"),
            [_, _, _] => {
                self.triangles.push([0, 1, 2]);
                return Ok(());
            }
            _ => {}
        }
        // The mean normal after Newell: the sum of the crossed sides, counted from the first corner
        let first = points[0];
        let sides = points.iter().zip(points.iter().cycle().skip(1));
        let normal = sides.fold(Vec3::ZERO, |sum, (a, b)| sum + (*a - first).cross(*b - first));
        let size = [normal.x, normal.y, normal.z].map(f64::abs);
        if size.iter().all(|&x| x == 0.0) {
            // Everything in one line: triangles without an area, but the neighbours keep their sides
            self.triangles.extend((1..count - 1).map(|i| [0, i, i + 1]));
            return Ok(());
        }
        // Seen along the axis that is nearest to the normal, without rounding
        self.flat.clear();
        self.flat.extend(points.iter().map(|p| {
            if size[2] >= size[0] && size[2] >= size[1] {
                if normal.z > 0.0 { Vec2::new(p.x, p.y) } else { Vec2::new(p.y, p.x) }
            } else if size[1] >= size[0] {
                if normal.y > 0.0 { Vec2::new(p.z, p.x) } else { Vec2::new(p.x, p.z) }
            } else if normal.x > 0.0 {
                Vec2::new(p.y, p.z)
            } else {
                Vec2::new(p.z, p.y)
            }
        }));
        let flat = &self.flat;
        let side = |a: u32, b: u32, c: u32| side_of_line(flat[a as usize], flat[b as usize], flat[c as usize]);
        if (1..count - 1).all(|i| side(0, i, i + 1) == Ordering::Greater)
            && (0..count).all(|i| side(i, (i + 1) % count, (i + 2) % count) != Ordering::Less)
        {
            self.triangles.extend((1..count - 1).map(|i| [0, i, i + 1]));
            return Ok(());
        }
        if points.len() > MOST {
            return Err("a face with a hollow and more than 4096 corners");
        }
        self.left.clear();
        self.left.extend(0..count);
        let left = &mut self.left;
        let (mut at, mut tried) = (0, 0);
        while left.len() > 3 {
            let n = left.len();
            let [before, here, after] = [left[(at + n - 1) % n], left[at % n], left[(at + 1) % n]];
            // An ear: a corner whose triangle lies inside and holds no other corner
            let is_ear = side(before, here, after) == Ordering::Greater
                && !left.iter().any(|&p| {
                    let place = flat[p as usize];
                    let is_own = [before, here, after].iter().any(|&own| flat[own as usize] == place);
                    !is_own
                        && side(before, here, p) != Ordering::Less
                        && side(here, after, p) != Ordering::Less
                        && side(after, before, p) != Ordering::Less
                });
            if is_ear {
                self.triangles.push([before, here, after]);
                left.remove(at % n);
                // The next ear is looked for beyond the neighbour, or thin fans come into being
                at = (at % n) + 1;
                tried = 0;
            } else {
                at += 1;
                tried += 1;
                if tried > n {
                    // Only corners in one line can be left: they make triangles without an area, and no side is lost
                    let flat_one =
                        (0..n).find(|&i| side(left[(i + n - 1) % n], left[i], left[(i + 1) % n]) == Ordering::Equal);
                    let Some(i) = flat_one else { return Err("a face whose border crosses itself") };
                    self.triangles.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
                    left.remove(i);
                    tried = 0;
                }
            }
            at %= left.len();
        }
        if side(left[0], left[1], left[2]) == Ordering::Less {
            return Err("a face whose border crosses itself");
        }
        self.triangles.push([left[0], left[1], left[2]]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(points: &[[f64; 3]]) -> Result<Vec<[u32; 3]>, &'static str> {
        let points: Vec<Vec3> = points.iter().map(|[x, y, z]| Vec3::new(*x, *y, *z)).collect();
        let mut corners = Corners::default();
        corners.cut(&points)?;
        // Every side of the face is there once, and every inner side once in each direction
        let mut sides: Vec<[u32; 2]> =
            corners.triangles.iter().flat_map(|[a, b, c]| [[*a, *b], [*b, *c], [*c, *a]]).collect();
        let count = points.len() as u32;
        for i in 0..count {
            let at = sides.iter().position(|side| *side == [i, (i + 1) % count]).expect("the side is there");
            sides.swap_remove(at);
        }
        assert!(sides.iter().all(|[a, b]| sides.contains(&[*b, *a])));
        assert_eq!(corners.triangles.len(), points.len() - 2);
        Ok(corners.triangles.clone())
    }

    fn area(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> f64 {
        let at = |i: u32| Vec3::new(points[i as usize][0], points[i as usize][1], points[i as usize][2]);
        triangles.iter().map(|[a, b, c]| (at(*b) - at(*a)).cross(at(*c) - at(*a)).length() / 2.0).sum()
    }

    /// The areas are worked out by hand: the triangles of a face without overlaps have its area.
    #[test]
    fn faces_become_triangles() {
        let l = [[0., 0.], [4., 0.], [4., 1.], [1., 1.], [1., 3.], [0., 3.]];
        let star = [[0., 0.], [5., 2.], [10., 0.], [8., 5.], [10., 10.], [5., 8.], [0., 10.], [2., 5.]];
        // A corner in the middle of a side, and a comb
        let inline = [[0., 0.], [1., 0.], [2., 0.], [2., 2.], [1., 2.], [0., 2.]];
        let comb = [
            [0., 0.],
            [7., 0.],
            [7., 3.],
            [6., 3.],
            [6., 1.],
            [4., 1.],
            [4., 3.],
            [3., 3.],
            [3., 1.],
            [1., 1.],
            [1., 3.],
            [0., 3.],
        ];
        for (outline, size) in [(&l[..], 6.0), (&star, 60.0), (&inline, 4.0), (&comb, 13.0)] {
            let places: [fn(f64, f64) -> [f64; 3]; 4] =
                [|x, y| [x, y, 5.0], |x, y| [y, x, 5.0], |x, y| [7.0, y, x], |x, y| [x, 1.0, y]];
            for (place, stretch) in places.into_iter().zip([1.0, 1.0, 1.0, 1.0]) {
                let points: Vec<[f64; 3]> = outline.iter().map(|[x, y]| place(*x, *y)).collect();
                let found = cut(&points).unwrap();
                assert!((area(&points, &found) - size * stretch).abs() < 1e-12, "{found:?}");
            }
        }
        // All in one line: nothing is lost
        assert_eq!(cut(&[[0., 0., 0.], [1., 0., 0.], [2., 0., 0.], [1.5, 0., 0.]]).unwrap().len(), 2);
    }

    #[test]
    fn what_is_no_face_is_an_error() {
        assert!(cut(&[[0., 0., 0.], [1., 0., 0.]]).is_err());
        // The two lobes of an eight have different sizes, or it would have no normal
        let eight = [[0., 0., 0.], [4., 4., 0.], [4., 0., 0.], [0., 2., 0.]];
        assert_eq!(cut(&eight), Err("a face whose border crosses itself"));
        let round = |i: usize, r: f64| [r * (i as f64 / 800.0).cos(), r * (i as f64 / 800.0).sin(), 0.0];
        let many: Vec<[f64; 3]> = (0..5000).map(|i| round(i, if i % 2 == 0 { 1.0 } else { 1.1 })).collect();
        assert!(cut(&many).unwrap_err().contains("4096"));
        let disc: Vec<[f64; 3]> = (0..5000).map(|i| round(i, 100.0)).collect();
        assert!(cut(&disc).is_ok());
    }
}
