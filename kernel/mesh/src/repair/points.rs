// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Points that lie close together become one, and triangles that are none any more go.

use super::seams::point_box;
use super::sides::{Sides, sides};
use crate::unclean::{Groups, Tree};
use body::Mesh;
use num::Vec3;
use std::collections::{BTreeMap, HashMap};

/// For each point the number of the nearest one before it that lies no farther than `near` and stands for itself: often
/// its own.
pub fn firsts(points: &[Vec3], near: f64) -> Vec<u32> {
    let cell = |p: Vec3| {
        // Without a distance only equal numbers count, and -0 is 0
        let key = |x: f64| if near > 0.0 { (x / near).floor() } else { x + 0.0 };
        [key(p.x), key(p.y), key(p.z)]
    };
    let mut cells: HashMap<[u64; 3], Vec<u32>> = HashMap::new();
    let mut firsts = Vec::with_capacity(points.len());
    for (i, &p) in points.iter().enumerate() {
        let home = cell(p);
        let around: &[f64] = if near > 0.0 { &[-1.0, 0.0, 1.0] } else { &[0.0] };
        let mut best = (f64::INFINITY, i as u32);
        for x in around {
            for y in around {
                for z in around {
                    let key = [home[0] + x, home[1] + y, home[2] + z].map(|x| (x + 0.0).to_bits());
                    for &j in cells.get(&key).into_iter().flatten() {
                        let far = (points[j as usize] - p).length();
                        if far <= near && (far, j) < best {
                            best = (far, j);
                        }
                    }
                }
            }
        }
        let best = best.1;
        if best == i as u32 {
            cells.entry(home.map(|x| (x + 0.0).to_bits())).or_default().push(best);
        }
        firsts.push(best);
    }
    firsts
}

/// Joins the points and takes the empty triangles away. Gives back how many points went and how many triangles.
pub fn join(mesh: &mut Mesh, near: f64) -> [usize; 2] {
    let firsts = firsts(&mesh.points, near);
    let joined = (0..).zip(&firsts).filter(|(i, first)| i != *first).count();
    mesh.triangles.iter_mut().for_each(|t| *t = t.map(|corner| firsts[corner as usize]));
    let before = mesh.triangles.len();
    keep(mesh, |_, [a, b, c]| a != b && b != c && c != a);
    [joined, before - mesh.triangles.len()]
}

/// Keeps the triangles that a rule on their number and corners wants, in their order.
pub fn keep(mesh: &mut Mesh, wanted: impl Fn(usize, [u32; 3]) -> bool) {
    let kept: Vec<usize> = (0..mesh.triangles.len()).filter(|&i| wanted(i, mesh.triangles[i])).collect();
    mesh.surfaces = kept.iter().map(|&i| mesh.surfaces[i]).collect();
    mesh.triangles = kept.iter().map(|&i| mesh.triangles[i]).collect();
}

/// Points that no triangle uses go.
pub fn drop_unused(mesh: &mut Mesh) {
    let mut numbers = vec![u32::MAX; mesh.points.len()];
    let mut points = Vec::new();
    for t in &mut mesh.triangles {
        for corner in t {
            let number = &mut numbers[*corner as usize];
            if *number == u32::MAX {
                *number = points.len() as u32;
                points.push(mesh.points[*corner as usize]);
            }
            *corner = *number;
        }
    }
    mesh.points = points;
}

/// Triangles with the same three corners: one of them stays when the skin needs it, whichever way they look. Such heaps
/// that lie beside each other, with nothing else at their common side, are decided together. The skin needs them when one
/// layer of them leaves an even number of triangles at more of their outer sides than none would, and at the border of an
/// open skin, where the other sides belong to nothing else. Layers that look at each other and touch nothing go both,
/// unless all of their corners lie no farther than `gap` beside other borders, to which they will be sewn. Gives back how
/// many went.
pub fn drop_doubles(mesh: &mut Mesh, gap: f64) -> usize {
    let mut same: HashMap<[u32; 3], Vec<u32>> = HashMap::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        let mut key = *t;
        key.sort_unstable();
        same.entry(key).or_default().push(i as u32);
    }
    let mut heaps: Vec<Vec<u32>> = same.into_values().filter(|heap| heap.len() > 1).collect();
    heaps.sort_unstable();
    if heaps.is_empty() {
        return 0;
    }
    let sides = sides(mesh);
    let mut heap_of = vec![u32::MAX; mesh.triangles.len()];
    for (heap, number) in heaps.iter().zip(0..) {
        heap.iter().for_each(|&t| heap_of[t as usize] = number);
    }
    let around = |heap: &[u32]| {
        let corners = mesh.triangles[heap[0] as usize];
        [0, 1, 2].map(|k| {
            let (a, b) = (corners[k], corners[(k + 1) % 3]);
            &sides[&[a.min(b), a.max(b)]]
        })
    };
    // Two heaps and nothing else at a side: one skin goes on there
    let mut patches = Groups::new(heaps.len());
    for (number, heap) in (0..).zip(&heaps) {
        for side in around(heap) {
            let mut others: Vec<u32> =
                side.iter().map(|(t, _)| heap_of[*t as usize]).filter(|&h| h != number).collect();
            others.sort_unstable();
            others.dedup();
            if let [other] = others[..]
                && other != u32::MAX
            {
                patches.join(number, other);
            }
        }
    }
    let mut members: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    (0..heaps.len() as u32).for_each(|heap| members.entry(patches.of(heap)).or_default().push(heap));

    let mut lines: Option<Lines> = None;
    let mut gone = vec![false; mesh.triangles.len()];
    for patch in members.values() {
        let mut corners_outside: Vec<u32> = Vec::new();
        // At every outer side, how many other triangles there are
        let mut outer: Vec<usize> = Vec::new();
        let mut looks_one_way = false;
        for &number in patch {
            let heap = &heaps[number as usize];
            let corners = mesh.triangles[heap[0] as usize];
            for (k, side) in around(heap).into_iter().enumerate() {
                let others = || side.iter().map(|(t, _)| *t).filter(|t| heap_of[*t as usize] != number);
                let of_patch = |t: u32| patch.binary_search(&heap_of[t as usize]).is_ok();
                if !others().any(of_patch) {
                    outer.push(others().filter(|t| !gone[*t as usize]).count());
                    corners_outside.extend([corners[k], corners[(k + 1) % 3]]);
                }
            }
            let look = |t: &u32| if looks_same(corners, mesh.triangles[*t as usize]) { 1 } else { -1 };
            looks_one_way |= heap.iter().map(look).sum::<i32>() != 0;
        }
        let odd = outer.iter().filter(|count| *count % 2 == 1).count();
        let at_border = outer.iter().all(|count| *count % 2 == 1 || *count == 0);
        let mut needed = 2 * odd > outer.len() || at_border && (odd > 0 || looks_one_way);
        if !needed && at_border && gap > 0.0 && !outer.is_empty() {
            let lines = lines.get_or_insert_with(|| Lines::new(mesh, &sides, &heap_of));
            needed =
                corners_outside.iter().all(|&p| lines.is_near(mesh, p, gap, |heap| patch.binary_search(&heap).is_ok()));
        }
        for &number in patch {
            heaps[number as usize][usize::from(needed)..].iter().for_each(|&t| gone[t as usize] = true);
        }
    }
    let before = mesh.triangles.len();
    keep(mesh, |i, _| !gone[i]);
    before - mesh.triangles.len()
}

/// The sides at borders: those with one triangle, or with copies of one.
struct Lines {
    /// The two ends, and the number of the heap of copies.
    all: Vec<([u32; 2], u32)>,
    tree: Tree,
}

impl Lines {
    fn new(mesh: &Mesh, sides: &Sides, heap_of: &[u32]) -> Lines {
        let mut all: Vec<([u32; 2], u32)> = Vec::new();
        for (t, corners) in mesh.triangles.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                let around = &sides[&[a.min(b), a.max(b)]];
                let is_copy =
                    |other: u32| other as usize == t || heap_of[t] != u32::MAX && heap_of[other as usize] == heap_of[t];
                if around.iter().all(|(other, _)| is_copy(*other)) {
                    all.push(([a, b], heap_of[t]));
                }
            }
        }
        let span = |(ends, _): &([u32; 2], u32)| {
            let mut span = point_box(mesh.points[ends[0] as usize], 0.0);
            span.add(&point_box(mesh.points[ends[1] as usize], 0.0));
            span
        };
        let tree = Tree::new(all.iter().map(span).collect());
        Lines { all, tree }
    }

    /// Whether a point lies no farther than `gap` from a side at a border whose heap is not one of its `own`.
    fn is_near(&self, mesh: &Mesh, point: u32, gap: f64, own: impl Fn(u32) -> bool) -> bool {
        let p = mesh.points[point as usize];
        let mut near = false;
        self.tree.each(&point_box(p, gap), |i| {
            let (ends, heap) = self.all[i as usize];
            let [a, b] = ends.map(|end| mesh.points[end as usize]);
            let way = b - a;
            let share = ((p - a).dot(way) / way.dot(way).max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
            near |= !own(heap) && (p - a - way * share).length() <= gap;
            true
        });
        near
    }
}

/// Whether two triangles with the same corners look the same way.
fn looks_same(a: [u32; 3], b: [u32; 3]) -> bool {
    (0..3).any(|k| [b[k], b[(k + 1) % 3], b[(k + 2) % 3]] == a)
}
