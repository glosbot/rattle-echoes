// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Many copies of a cell as one body.

use super::cell::Cell;
use super::twin::twins;
use crate::moved;
use body::{Body, Mesh, Shapes, join};
use geom::Surface;
use num::{Error, Matrix, Result, Vec3};
use std::collections::BTreeSet;

/// So many copies at most.
const COPIES: u32 = 100_000;

/// Copies of a body that was made with [`periodic`](super::periodic()) as one body, without any face between them.
///
/// `low` and `steps` are those of its cell, and `counts` says for each step how many copies stand one behind the other, the
/// first one in the place of the body itself. A body that sticks out of the cell is refused, because its copies would
/// overlap.
///
/// Where the triangles on both sides fit, the copies are put together there without any computing. Where they do not, as
/// for a body that was not made that way, they are joined, which takes longer and gives the same body.
pub fn repeated_cell(shapes: &mut Shapes, body: &Body, low: Vec3, steps: &[Vec3], counts: &[u32]) -> Result<Body> {
    let cell = Cell::new(low, steps)?;
    if counts.len() != steps.len() {
        return Err(Error::argument(format!("repeated: {} steps and {} counts", steps.len(), counts.len())));
    }
    let count = counts.iter().try_fold(1_u32, |all, &count| all.checked_mul(count));
    let count = count.filter(|count| *count <= COPIES);
    let count = count.ok_or_else(|| Error::limit(format!("repeated: more than {COPIES} copies")))?;
    if count == 0 {
        return Err(Error::refused("repeated: no copy at all"));
    }
    if !body.solid {
        return Err(crate::checks::missing("repeated with a surface body"));
    }
    body.mesh.check().map_err(|why| Error::argument(format!("repeated: the body is no solid: {why}")))?;
    if !cell.holds(&cell.ranges(&body.mesh)) {
        return Err(Error::refused(
            "repeated: the body sticks out of its cell, so that copies overlap; `periodic` cuts it",
        ));
    }
    if count == 1 {
        return Ok(body.clone());
    }
    let mut counts = counts.to_vec();
    counts.resize(3, 1);
    let mut copies = Vec::with_capacity(count as usize);
    for i in 0..counts[0] {
        for j in 0..counts[1] {
            for k in 0..counts[2] {
                let shift = [i, j, k].map(|n| n as i32);
                let place = Matrix { origin: cell.way(shift), ..Matrix::IDENTITY };
                copies.push(moved(shapes, body, &place)?);
            }
        }
    }
    if let Some(whole) = together(shapes, body, &cell, [counts[0], counts[1], counts[2]], &copies) {
        return Ok(whole);
    }
    join(shapes, &copies.iter().collect::<Vec<_>>())
}

/// The copies with their twins taken away and the points there made one. `None` where that is not all it takes.
fn together(shapes: &mut Shapes, body: &Body, cell: &Cell, counts: [u32; 3], copies: &[Body]) -> Option<Body> {
    let twins = twins(&[body], cell);
    let mesh = &body.mesh;
    // The step and the side of each triangle that has a twin
    let mut inner: Vec<Option<(usize, bool)>> = vec![None; mesh.triangles.len()];
    let mut pairs: Vec<Vec<(u32, u32)>> = vec![Vec::new(); 3];
    for twin in &twins {
        for (&low, &high) in twin.low.iter().zip(&twin.high) {
            inner[low as usize] = Some((twin.step as usize, false));
            inner[high as usize] = Some((twin.step as usize, true));
            let corners = |t: u32| mesh.triangles[t as usize];
            for &a in &corners(low) {
                let there = mesh.points[a as usize] + cell.steps[twin.step as usize];
                let far = |i: &u32| (mesh.points[*i as usize] - there).length();
                let near = corners(high).into_iter().min_by(|i, j| far(i).total_cmp(&far(j)));
                pairs[twin.step as usize].extend(near.map(|b| (a, b)));
            }
        }
    }
    // What is on both sides without a twin could overlap there
    let mut alone = [[false; 2]; 3];
    for (t, corners) in mesh.triangles.iter().enumerate().filter(|(t, _)| inner[*t].is_none()) {
        if let Some((step, high)) = cell.side(corners.map(|i| mesh.points[i as usize])) {
            alone[step][usize::from(high)] = true;
            debug_assert!(t < inner.len());
        }
    }
    if alone.iter().any(|sides| sides[0] && sides[1]) {
        return None;
    }
    for pairs in &mut pairs {
        pairs.sort_unstable();
        pairs.dedup();
    }
    let (size, strides) = (mesh.points.len(), [counts[1] * counts[2], counts[2], 1]);
    let at = |copy: usize| {
        let copy = copy as u32;
        [copy / strides[0], copy / strides[1] % counts[1], copy % counts[2]]
    };
    let mut parent: Vec<u32> = (0..u32::try_from(size * copies.len()).ok()?).collect();
    fn top(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    for copy in 0..copies.len() {
        let place = at(copy);
        for step in (0..3).filter(|&step| place[step] + 1 < counts[step]) {
            let next = copy + strides[step] as usize;
            // The end of this copy is the beginning of the next one
            for &(low, high) in &pairs[step] {
                let a = top(&mut parent, (next * size) as u32 + low);
                let b = top(&mut parent, (copy * size) as u32 + high);
                parent[a.max(b) as usize] = a.min(b);
            }
        }
    }
    let mut whole = Mesh::default();
    let mut number = vec![u32::MAX; parent.len()];
    let mut ends = BTreeSet::new();
    for (copy, own) in copies.iter().enumerate() {
        let place = at(copy);
        for (t, corners) in mesh.triangles.iter().enumerate() {
            if let Some((step, high)) = inner[t] {
                let is_end = if high { place[step] + 1 == counts[step] } else { place[step] == 0 };
                if !is_end {
                    continue;
                }
                ends.insert(own.mesh.surfaces[t]);
            }
            whole.triangles.push(corners.map(|corner| {
                let first = top(&mut parent, (copy * size) as u32 + corner) as usize;
                if number[first] == u32::MAX {
                    number[first] = whole.points.len() as u32;
                    whole.points.push(copies[first / size].mesh.points[first % size]);
                }
                number[first]
            }));
            whole.surfaces.push(own.mesh.surfaces[t]);
        }
    }
    // A side that was divided for its twin is one face again where nothing stands beside it
    let ends: Vec<u32> = ends.into_iter().collect();
    let planes: Vec<Surface> = ends.iter().map(|&end| shapes.surfaces[end as usize].clone()).collect();
    let found = shapes.numbers(planes);
    for surface in &mut whole.surfaces {
        if let Ok(place) = ends.binary_search(surface) {
            *surface = found[place];
        }
    }
    whole.check().ok()?;
    Some(Body { mesh: whole, solid: true })
}
