// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A heap of triangles, however they lie, as pieces that meet only in common sides and corners.

use super::boxes::{Box3, Tree};
use super::flat::{Line, Origin, Piece, pieces};
use super::groups::Groups;
use super::meet::{Common, Triangle, common};
use super::place::{Grid, Places, Plane};
use num::Vec3;
use std::collections::BTreeMap;

/// A triangle of the heap and where it comes from.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub corners: [Vec3; 3],
    /// The number of its mesh.
    pub mesh: u32,
}

/// A piece of the faces of the heap.
pub struct Tile {
    /// Numbers of points, counter-clockwise around the normal of its plane.
    pub corners: [u32; 3],
    /// The item whose plane it lies in.
    pub plane: u32,
    /// The items that cover it, each with whether it looks the same way.
    pub of: Vec<(u32, bool)>,
}

/// The heap after its triangles have divided each other.
pub struct Heap {
    pub places: Places,
    pub triangles: Vec<Option<Triangle>>,
    pub tiles: Vec<Tile>,
    /// The corners as they came, before they were put on the grid: those of the points with the first numbers.
    pub first: Vec<Vec3>,
}

impl Heap {
    /// Where a point lies, in millimetres: a corner as it came, any other one rounded.
    pub fn place(&self, point: u32) -> Vec3 {
        self.first.get(point as usize).copied().unwrap_or_else(|| self.places.place(point))
    }

    /// Corners in one place of the grid become one point. A triangle whose corners lie on a line vanishes: it has no
    /// inside, and its neighbours close the mesh without it, because the points on its sides divide them.
    pub fn new(items: &[Item]) -> Result<Heap, String> {
        let Laid { mut places, triangles, numbers, first } = Laid::new(items);
        let mut lines: Vec<Vec<Line>> = Vec::new();
        lines.resize_with(triangles.len(), Vec::new);
        let mut points: Vec<Vec<u32>> = vec![Vec::new(); triangles.len()];
        let mut group = Groups::new(triangles.len());
        for (a, b) in near(&triangles) {
            let (i, j) = (a as usize, b as usize);
            match common(&mut places, &triangles[i], &triangles[j]) {
                Common::Nothing => {}
                Common::Plane => group.join(a, b),
                Common::Point(p) => {
                    points[i].push(p);
                    points[j].push(p);
                }
                Common::Line(p, q) => {
                    lines[i].push(Line { ends: [p, q], from: Origin::Crossing(b) });
                    lines[j].push(Line { ends: [p, q], from: Origin::Crossing(a) });
                }
            }
        }
        let mut regions: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for t in 0..triangles.len() as u32 {
            regions.entry(group.of(t)).or_default().push(t);
        }
        let mut tiles = Vec::with_capacity(triangles.len());
        for members in regions.into_values() {
            let one = members[0] as usize;
            let is_corner = |p: u32| triangles[one].corners.contains(&p);
            if members.len() == 1 && lines[one].is_empty() && points[one].iter().all(|&p| is_corner(p)) {
                let corners = triangles[one].corners;
                tiles.push(Tile { corners, plane: numbers[one], of: vec![(numbers[one], true)] });
                continue;
            }
            let own: Vec<Line> = members.iter().flat_map(|&t| std::mem::take(&mut lines[t as usize])).collect();
            let on: Vec<u32> = members.iter().flat_map(|&t| std::mem::take(&mut points[t as usize])).collect();
            for Piece { corners, of } in pieces(&mut places, &triangles, &members, own, &on)? {
                let same = |t: &u32| triangles[*t as usize].plane.facing(&triangles[one].plane).is_gt();
                let of = of.iter().map(|t| (numbers[*t as usize], same(t))).collect();
                tiles.push(Tile { corners, plane: numbers[one], of });
            }
        }
        let mut all: Vec<Option<Triangle>> = Vec::new();
        all.resize_with(items.len(), || None);
        for (triangle, number) in triangles.into_iter().zip(numbers) {
            all[number as usize] = Some(triangle);
        }
        Ok(Heap { places, triangles: all, tiles, first })
    }
}

/// The triangles on the grid.
struct Laid {
    places: Places,
    /// Those that have an inside, and their numbers in the heap.
    triangles: Vec<Triangle>,
    numbers: Vec<u32>,
    first: Vec<Vec3>,
}

impl Laid {
    fn new(items: &[Item]) -> Laid {
        let grid = Grid::around(items.iter().flat_map(|item| item.corners));
        let mut places = Places::new(grid);
        let (mut triangles, mut numbers, mut first) = (Vec::with_capacity(items.len()), Vec::new(), Vec::new());
        for (i, item) in items.iter().enumerate() {
            let whole = item.corners.map(|p| grid.whole(p));
            let corners = whole.map(|p| places.corner(p));
            for (p, number) in item.corners.iter().zip(corners) {
                if number as usize == first.len() {
                    first.push(*p);
                }
            }
            if let Some(plane) = Plane::through(whole) {
                triangles.push(Triangle { corners, whole, plane });
                numbers.push(i as u32);
            }
        }
        Laid { places, triangles, numbers, first }
    }
}

/// The pairs of triangles whose boxes touch.
fn near(triangles: &[Triangle]) -> Vec<(u32, u32)> {
    let boxes = triangles.iter().map(|t| Box3::of(&t.whole.map(|p| p.map(|x| x as f64)))).collect();
    Tree::new(boxes).pairs()
}

/// The pairs of items that cross or cover each other, or that touch elsewhere than in common corners and sides.
pub fn touching(items: &[Item]) -> Vec<(u32, u32)> {
    let Laid { mut places, triangles, numbers, .. } = Laid::new(items);
    let mut found = Vec::new();
    for (a, b) in near(&triangles) {
        if !matches!(common(&mut places, &triangles[a as usize], &triangles[b as usize]), Common::Nothing) {
            found.push((numbers[a as usize], numbers[b as usize]));
        }
    }
    found
}
