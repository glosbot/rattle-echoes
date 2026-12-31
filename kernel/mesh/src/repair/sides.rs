// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which triangles are at a side, and the borders where one is missing.

use body::Mesh;
use std::collections::HashMap;

/// For each side, with the smaller point first, its triangles and whether they run from the smaller to the larger one.
pub type Sides = HashMap<[u32; 2], Vec<(u32, bool)>>;

/// The sides of all triangles. It is only asked, never walked through: the order in it is not always the same.
pub fn sides(mesh: &Mesh) -> Sides {
    let mut sides: Sides = HashMap::with_capacity(3 * mesh.triangles.len() / 2);
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push((i as u32, a < b));
        }
    }
    sides
}

/// The key of a side in `Sides`.
pub fn key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// The sides of triangles without a partner that runs the other way: the triangle and the number of its corner where the
/// side begins, in the order of the triangles. Of several triangles that run one way, the last ones have none.
pub fn open(mesh: &Mesh, sides: &Sides) -> Vec<(u32, usize)> {
    let mut open = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let all = &sides[&key(a, b)];
            let own = a < b;
            let against = all.iter().filter(|(_, forward)| *forward != own).count();
            let before = all.iter().filter(|(other, forward)| *forward == own && *other < i as u32).count();
            if before >= against {
                open.push((i as u32, k));
            }
        }
    }
    open
}

/// The triangles in groups that hang together along sides of exactly two triangles.
pub fn parts(mesh: &Mesh, sides: &Sides) -> Vec<Vec<u32>> {
    let mut groups = crate::unclean::Groups::new(mesh.triangles.len());
    for (i, t) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            if let [(a, _), (b, _)] = sides[&key(t[k], t[(k + 1) % 3])][..] {
                groups.join(i as u32, if a == i as u32 { b } else { a });
            }
        }
    }
    let mut parts = std::collections::BTreeMap::new();
    for t in 0..mesh.triangles.len() as u32 {
        parts.entry(groups.of(t)).or_insert_with(Vec::new).push(t);
    }
    parts.into_values().collect()
}
