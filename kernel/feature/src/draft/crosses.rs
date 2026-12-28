// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether faces that moved have run through others.

use body::Mesh;
use num::Vec3;

/// So deep one triangle has to reach through another, in millimetres: more than twice the distance between facets and
/// their surface.
const DEEP: f64 = 0.005;

/// A place where two triangles of a mesh cross that share no point.
pub(super) fn crossing(mesh: &Mesh) -> Option<Vec3> {
    let corners = |t: usize| mesh.triangles[t].map(|i| mesh.points[i as usize]);
    let boxes: Vec<[Vec3; 2]> = (0..mesh.triangles.len())
        .map(|t| {
            let [a, b, c] = corners(t);
            let least = |f: fn(&Vec3) -> f64| f(&a).min(f(&b)).min(f(&c));
            let most = |f: fn(&Vec3) -> f64| f(&a).max(f(&b)).max(f(&c));
            [
                Vec3::new(least(|p| p.x), least(|p| p.y), least(|p| p.z)),
                Vec3::new(most(|p| p.x), most(|p| p.y), most(|p| p.z)),
            ]
        })
        .collect();
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_unstable_by(|a, b| boxes[*a][0].x.total_cmp(&boxes[*b][0].x).then(a.cmp(b)));
    let mut open: Vec<usize> = Vec::new();
    for t in order {
        let [low, high] = boxes[t];
        open.retain(|other| boxes[*other][1].x >= low.x);
        for &other in &open {
            let [from, to] = boxes[other];
            let apart = from.y > high.y || to.y < low.y || from.z > high.z || to.z < low.z;
            let near = mesh.triangles[t].iter().any(|i| mesh.triangles[other].contains(i));
            if apart || near || mesh.surfaces[t] == mesh.surfaces[other] {
                continue;
            }
            let (one, two) = (corners(t), corners(other));
            if let Some(place) = through(&one, &two).or_else(|| through(&two, &one)) {
                return Some(place);
            }
        }
        open.push(t);
    }
    None
}

/// Where a side of the first triangle goes through the second one.
fn through(one: &[Vec3; 3], two: &[Vec3; 3]) -> Option<Vec3> {
    let normal = (two[1] - two[0]).cross(two[2] - two[0]).unit()?;
    let above = one.map(|p| (p - two[0]).dot(normal));
    for i in 0..3 {
        let (a, b) = (above[i], above[(i + 1) % 3]);
        if !(a > DEEP && b < -DEEP || a < -DEEP && b > DEEP) {
            continue;
        }
        let p = one[i] + (one[(i + 1) % 3] - one[i]) * (a / (a - b));
        let inside = (0..3).all(|k| {
            let side = two[(k + 1) % 3] - two[k];
            side.unit().is_some_and(|side| side.cross(p - two[k]).dot(normal) > DEEP)
        });
        if inside {
            return Some(p);
        }
    }
    None
}
