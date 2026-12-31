// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What becomes of a corner whose faces share no place any more.
//!
//! Three moved planes always meet in one place, four in general do not. The corner then falls apart into corners of
//! three faces with new edges between them. Seen as a polygon with a side for each edge that ends in the old corner and
//! a vertex for each face, every way to do so cuts the polygon into triangles: a triangle is a new corner, a cut a new
//! edge. Right is the way in which every face keeps a border that does not cross itself.

use num::{Vec3, solve};

/// A corner of more faces than this has too many ways to fall apart: 429 for nine.
pub(super) const MOST: usize = 9;

/// Places of new corners that differ by less than this are one, in millimetres after the whole way.
const ONE: f64 = 1e-7;

/// A face at the corner, in the order around it. All lengths are those after the whole way of the faces.
#[derive(Clone, Copy)]
pub(super) struct Around {
    /// Out of the solid.
    pub normal: Vec3,
    /// How far it moves.
    pub out: f64,
    /// Away from the corner along the edge between this face and the next one.
    pub way: Vec3,
}

/// The corners into which one falls apart.
pub(super) struct Fork {
    /// For the edge after each face the number of the new corner at which it ends.
    pub ends: Vec<usize>,
    /// How many corners there are.
    pub corners: usize,
    pub edges: Vec<New>,
}

/// A new edge between two faces that were no neighbours.
pub(super) struct New {
    /// The numbers of the faces around the old corner, the smaller one first.
    pub faces: [usize; 2],
    pub corners: [usize; 2],
    /// From the first corner to the second.
    pub way: Vec3,
}

type Triangle = [usize; 3];

/// The way in which a corner falls apart; `None` when there is none, or the faces around it are too many. Between two
/// ways that are both possible, as at a saddle, the one counts that moves more of the skin away from the old one: so a
/// wall never becomes thinner than asked. `same` says of two faces that they are one, which has no edge with itself.
pub(super) fn fork(around: &[Around], same: &dyn Fn(usize, usize) -> bool) -> Option<Fork> {
    let count = around.len();
    if !(4..=MOST).contains(&count) {
        return None;
    }
    let mut best: Option<(f64, Vec<Triangle>, Vec<Vec3>)> = None;
    // A cavity moves away from the old skin when it becomes smaller, a solid when it becomes larger
    let sign = if around.iter().map(|face| face.out).sum::<f64>() < 0.0 { -1.0 } else { 1.0 };
    for triangles in divisions(0, count - 1) {
        let places: Option<Vec<Vec3>> = triangles.iter().map(|triangle| place(around, *triangle)).collect();
        let Some(places) = places else { continue };
        let Some(volume) = volume(around, &triangles, &places) else { continue };
        let own = |[a, b]: [usize; 2], length: f64| length > ONE && same(a, b);
        if cuts(&triangles, count).iter().any(|(cut, [one, two])| own(*cut, (places[*one] - places[*two]).length())) {
            continue;
        }
        if best.as_ref().is_none_or(|(known, ..)| sign * volume > sign * known) {
            best = Some((volume, triangles, places));
        }
    }
    let (_, triangles, places) = best?;
    // Triangles whose places are one belong to one corner
    let mut group: Vec<usize> = (0..triangles.len()).collect();
    let all = cuts(&triangles, count);
    for (_, [one, two]) in &all {
        if (places[*one] - places[*two]).length() <= ONE {
            let (from, to) = (group[*one].max(group[*two]), group[*one].min(group[*two]));
            group.iter_mut().filter(|number| **number == from).for_each(|number| *number = to);
        }
    }
    let mut numbers = group.clone();
    numbers.sort_unstable();
    numbers.dedup();
    let corner = |triangle: usize| numbers.partition_point(|number| *number < group[triangle]);
    let edges = all.iter().filter(|(_, [one, two])| group[*one] != group[*two]);
    let edges = edges.map(|(faces, [one, two])| {
        let way = (places[*two] - places[*one]).unit()?;
        Some(New { faces: *faces, corners: [corner(*one), corner(*two)], way })
    });
    let edges = edges.collect::<Option<Vec<New>>>()?;
    let ends = (0..count).map(|side| holds(&triangles, [side, (side + 1) % count]).first().map(|t| corner(*t)));
    Some(Fork { ends: ends.collect::<Option<Vec<usize>>>()?, corners: numbers.len(), edges })
}

/// All ways to divide the polygon from the vertex `first` to `last` into triangles.
fn divisions(first: usize, last: usize) -> Vec<Vec<Triangle>> {
    if last - first < 2 {
        return vec![Vec::new()];
    }
    let mut result = Vec::new();
    for tip in first + 1..last {
        for low in divisions(first, tip) {
            for high in divisions(tip, last) {
                result.push(low.iter().chain(&high).copied().chain([[first, tip, last]]).collect());
            }
        }
    }
    result
}

/// The triangles with both of these vertices.
fn holds(triangles: &[Triangle], [a, b]: [usize; 2]) -> Vec<usize> {
    (0..triangles.len()).filter(|t| triangles[*t].contains(&a) && triangles[*t].contains(&b)).collect()
}

/// The cuts between the triangles, each with the two beside it.
fn cuts(triangles: &[Triangle], count: usize) -> Vec<([usize; 2], [usize; 2])> {
    let mut result = Vec::new();
    for a in 0..count {
        for b in a + 2..count {
            if let [one, two] = holds(triangles, [a, b])[..] {
                result.push(([a, b], [one, two]));
            }
        }
    }
    result
}

/// Where three faces meet after the whole way, seen from the old corner.
fn place(around: &[Around], triangle: Triangle) -> Option<Vec3> {
    let faces = triangle.map(|i| around[i]);
    let size = faces[0].normal.cross(faces[1].normal).dot(faces[2].normal).abs();
    if size < super::super::SMOOTH * super::super::SMOOTH {
        return None;
    }
    let place = solve(faces.map(|face| [face.normal.x, face.normal.y, face.normal.z]), faces.map(|face| face.out))?;
    Some(Vec3::new(place[0], place[1], place[2]))
}

/// Three times the volume below the faces, but for a constant; `None` when the border of a face crosses itself.
fn volume(around: &[Around], triangles: &[Triangle], places: &[Vec3]) -> Option<f64> {
    let count = around.len();
    let far = 1e3 * places.iter().map(|place| place.length()).fold(1e-3, f64::max);
    let mut volume = 0.0;
    for (i, face) in around.iter().enumerate() {
        let before = around[(i + count - 1) % count].way;
        // From the edge before the face to the one behind it, corner by corner
        let mut line = vec![Vec3::ZERO];
        let mut last = (i + count - 1) % count;
        let mut used = vec![false; triangles.len()];
        while last != (i + 1) % count {
            let next = holds(triangles, [i, last]).into_iter().find(|t| !used[*t])?;
            used[next] = true;
            last = triangles[next].into_iter().find(|vertex| *vertex != i && *vertex != last)?;
            if line.len() == 1 || line.last().is_some_and(|end| (*end - places[next]).length() > ONE) {
                line.push(places[next]);
            }
        }
        line[0] = *line.get(1)? + before * far;
        line.push(*line.last()? + face.way * far);
        if crosses_itself(&line, face.normal) {
            return None;
        }
        let area: Vec3 = (0..line.len()).fold(Vec3::ZERO, |sum, k| sum + line[k].cross(line[(k + 1) % line.len()]));
        volume += face.out * area.dot(face.normal) / 2.0;
    }
    Some(volume)
}

/// Does a line of straight pieces in a plane cross or touch itself?
fn crosses_itself(line: &[Vec3], normal: Vec3) -> bool {
    let side = |a: Vec3, b: Vec3, p: Vec3| (b - a).cross(p - a).dot(normal);
    let pieces: Vec<[Vec3; 2]> = line.windows(2).map(|pair| [pair[0], pair[1]]).collect();
    for (i, [a, b]) in pieces.iter().enumerate() {
        if let Some([_, c]) = pieces.get(i + 1) {
            // Back the way that it came
            let [one, two] = [*b - *a, *c - *b];
            if one.dot(two) < 0.0 && one.cross(two).length() < 1e-9 * one.length() * two.length() {
                return true;
            }
        }
        for [c, d] in pieces.iter().skip(i + 2) {
            if side(*a, *b, *c) * side(*a, *b, *d) <= 0.0 && side(*c, *d, *a) * side(*c, *d, *b) <= 0.0 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The faces of a tip over a rectangle, counter-clockwise seen from above, with the slopes of both pairs.
    fn tip(x: f64, y: f64, out: f64) -> Vec<Around> {
        let normals = [(x, 0.0), (0.0, y), (-x, 0.0), (0.0, -y)].map(|(x, y)| Vec3::new(x, y, 1.0).unit().unwrap());
        let way = |i: usize| {
            let way = normals[i].cross(normals[(i + 1) % 4]).unit().unwrap();
            if way.z > 0.0 { -way } else { way }
        };
        (0..4).map(|i| Around { normal: normals[i], out, way: way(i) }).collect()
    }

    #[test]
    fn a_tip_stays_one_or_becomes_a_ridge() {
        let one = fork(&tip(1.0, 1.0, -1.0), &|_, _| false).unwrap();
        assert_eq!((one.corners, one.edges.len()), (1, 0));
        // The flat pair goes down √(1 + 1/4) mm along the axis, the steep one √(1 + 4) mm: the ridge lies between those
        // that arrive lower, for a solid that shrinks
        for (x, y, faces) in [(2.0, 0.5, [0, 2]), (0.5, 2.0, [1, 3])] {
            let two = fork(&tip(x, y, -1.0), &|_, _| false).unwrap();
            assert_eq!((two.corners, two.edges.len()), (2, 1));
            assert_eq!(two.edges[0].faces, faces);
        }
    }

    #[test]
    fn every_division_is_there_once() {
        // The numbers of Catalan
        for (count, ways) in [(3, 1), (4, 2), (5, 5), (6, 14), (9, 429)] {
            assert_eq!(divisions(0, count - 1).len(), ways);
        }
    }
}
