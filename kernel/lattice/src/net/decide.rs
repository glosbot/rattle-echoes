// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Whether a cell is too wide for what the function does in it.

use super::cells::Cell;
use super::grid::{Grid, node};
use num::{Result, Vec3};

/// Nothing is looked for that is thinner than this part of the limit.
const NOTHING: f64 = 1.0;
/// A cell in which the function bends evenly is halved when it bends by this part of the limit. Below 1, because the sides
/// of the triangles do not run along the lines on which that is measured.
const BENDS: f64 = 0.7;
/// When the function bends by more than this part of the change over a cell, something is there: an edge, a thin wall, a
/// small radius.
const FOLDS: f64 = 0.06;
/// Two faces of the surface that look away from each other need this many cells between them, at least.
const APART: f64 = 0.67;
/// Down to this cosine between the directions of its two faces, an edge is one that the net finds by itself: 32 degrees.
const BLADE: f64 = -0.85;
/// The 13 directions of the 49 straight lines through three of the 27 places.
const WAYS: [[i32; 3]; 13] = [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 1, 0],
    [1, -1, 0],
    [1, 0, 1],
    [1, 0, -1],
    [0, 1, 1],
    [0, 1, -1],
    [1, 1, 1],
    [1, 1, -1],
    [1, -1, 1],
    [1, -1, -1],
];

/// The 27 places at which a cell is looked at: its corners, and the middles of its sides, faces and itself.
pub fn places(grid: &Grid, cell: Cell) -> [u64; 27] {
    let half = cell.size(grid) / 2;
    std::array::from_fn(|i| {
        let [x, y, z] = [i as u32 % 3, i as u32 / 3 % 3, i as u32 / 9];
        node([cell.corner[0] + x * half, cell.corner[1] + y * half, cell.corner[2] + z * half])
    })
}

/// Whether a cell has to be halved: the surface runs through it and bends too much, or there is a wall, a gap or a bar that
/// the net would not hold.
pub fn is_too_wide(grid: &Grid, cell: Cell, limit: f64) -> Result<bool> {
    let nodes = places(grid, cell);
    let values = nodes.map(|node| grid.value(node));
    let width = grid.width(cell.level);
    let widest = width.x.max(width.y).max(width.z);
    let steps = [(1, width.x / 2.0), (3, width.y / 2.0), (9, width.z / 2.0)];
    let mut slope = 0.0f64;
    for (axis, &(next, length)) in steps.iter().enumerate() {
        for i in 0..27 {
            if i / [1, 3, 9][axis] % 3 < 2 {
                slope = slope.max((values[i + next] - values[i]).abs() / length);
            }
        }
    }
    // One more place that lies on no line of the net: a function that repeats with the net shows itself there.
    let (part, probe) = probe(grid, cell, &nodes);
    let own = grid.at(probe)?;
    let corner = |i: usize| values[part + [0, 1, 3, 4, 9, 10, 12, 13][i]];
    let share = |i: usize, bit: usize, at: f64| if i >> bit & 1 == 1 { at } else { 1.0 - at };
    let smooth: f64 = (0..8).map(|i| corner(i) * share(i, 0, OFF[0]) * share(i, 1, OFF[1]) * share(i, 2, OFF[2])).sum();

    // Only what happens nearer to the surface than the cell is wide can matter to it.
    let reach = slope * widest * 0.87;
    let mut bend = if own.abs() <= reach { (own - smooth).abs() } else { 0.0 };
    // The same as it counts for the distance of the mesh. The tetrahedra have no side longer than the cell, and what a
    // smooth function bends grows with the square of the length.
    let mut off = bend;
    for way in WAYS {
        let next = way[0] + 3 * way[1] + 9 * way[2];
        let square = way.iter().map(|step| f64::from(step * step)).sum::<f64>();
        for i in 0..27i32 {
            let at = [i % 3, i / 3 % 3, i / 9];
            let is_middle = (0..3).all(|axis| way[axis] == 0 || at[axis] == 1);
            if is_middle && values[i as usize].abs() <= reach {
                let ends = (values[(i - next) as usize] + values[(i + next) as usize]) / 2.0;
                let own = (values[i as usize] - ends).abs();
                (bend, off) = (bend.max(own), off.max(own / square));
            }
        }
    }
    let inside = values.iter().filter(|value| **value < 0.0).count() + usize::from(own < 0.0);
    let is_mixed = inside > 0 && inside < 28;
    if bend > FOLDS * slope * widest {
        // Edges are found later, on the faces of the tetrahedra. Here only what the net would lose counts.
        let samples = nodes.iter().map(|&node| grid.point(node)).zip(values).chain([(probe, own)]);
        let near: Vec<(Vec3, f64)> = samples.filter(|(_, value)| value.abs() <= reach).collect();
        return hides(grid, [nodes[0], nodes[26]].map(|node| grid.point(node)), &near, widest, is_mixed, limit);
    }
    Ok(is_mixed && off > BENDS * limit * slope)
}

/// Whether the surface near these samples has faces that look away from each other with less than a cell and a half between
/// them, or lies in a cell whose samples are all on one side of it.
fn hides(
    grid: &Grid,
    [low, high]: [Vec3; 2],
    near: &[(Vec3, f64)],
    widest: f64,
    is_mixed: bool,
    limit: f64,
) -> Result<bool> {
    let step = NOTHING * limit;
    // A surface along the border of a cell is not hidden in it; and two faces may lie a little beside a cell.
    let more = if is_mixed { 0.25 * widest } else { -step / 2.0 };
    let more = Vec3::new(more, more, more);
    let (low, high) = (low - more, high + more);
    let mut feet: Vec<(Vec3, Vec3)> = Vec::new();
    for &(from, value) in near {
        let Some((foot, normal)) = foot(grid, from, value, widest)? else { continue };
        let is_here = low.x <= foot.x && foot.x <= high.x && low.y <= foot.y && foot.y <= high.y;
        if !is_here || foot.z < low.z || foot.z > high.z {
            continue;
        }
        // Behind the foot the other side has to come, and not only for a hair.
        let behind = if value < 0.0 { step } else { -step };
        if (grid.at(foot + normal * behind)? < 0.0) == (value < 0.0) {
            continue;
        }
        if !is_mixed {
            return Ok(true);
        }
        let is_close = |other: &(Vec3, Vec3)| {
            let gap = (foot - other.0).dot(normal).abs();
            let turn = other.1.dot(normal);
            // Two faces that meet in an edge right here: the net finds the edge, unless it is as sharp as a blade.
            let to_edge = (foot - other.0).dot(other.1).abs() / (1.0 - turn * turn).max(0.0).sqrt();
            let is_edge = turn > BLADE && to_edge < 3.0 * widest;
            turn < -0.4 && !is_edge && gap > step && gap * APART < widest && (foot - other.0).length() < 1.5 * widest
        };
        if feet.iter().any(is_close) {
            return Ok(true);
        }
        feet.push((foot, normal));
    }
    Ok(false)
}

/// The place of the surface to which the function leads from a sample, and the direction in which it grows there.
fn foot(grid: &Grid, from: Vec3, value: f64, widest: f64) -> Result<Option<(Vec3, Vec3)>> {
    let (mut at, mut value) = (from, value);
    for _ in 0..4 {
        let slope = slope(grid, at, value, widest * 1e-4)?;
        let square = slope.dot(slope);
        let step = slope * (-value / square);
        // Also where the slope is 0 and the step no number
        if !(step.length() <= widest) {
            return Ok(None);
        }
        at = at + step;
        value = grid.at(at)?;
        if value.abs() <= 1e-3 * widest * square.sqrt() {
            return Ok(slope.unit().map(|normal| (at, normal)));
        }
    }
    Ok(None)
}

/// How fast the function grows along x, y and z, measured over a short step.
pub fn slope(grid: &Grid, at: Vec3, value: f64, step: f64) -> Result<Vec3> {
    let along = |axis: Vec3| grid.at(at + axis * step).map(|next| (next - value) / step);
    Ok(Vec3::new(along(Vec3::X)?, along(Vec3::Y)?, along(Vec3::Z)?))
}

/// Where in an eighth of a cell the one more place lies.
const OFF: [f64; 3] = [0.381_966, 0.586_227, 0.445_042];

/// The number of the first corner of an eighth of the cell among the 27 places, and a place in it.
fn probe(grid: &Grid, cell: Cell, nodes: &[u64; 27]) -> (usize, Vec3) {
    let size = cell.size(grid);
    let mixed =
        cell.corner.iter().fold(cell.level, |all, k| (all ^ (k / size)).wrapping_mul(0x9e37_79b1).rotate_left(9));
    let part = [0, 1, 3, 4, 9, 10, 12, 13][(mixed >> 7 & 7) as usize];
    let (low, high) = (grid.point(nodes[part]), grid.point(nodes[part + 13]));
    let size = high - low;
    (part, low + Vec3::new(size.x * OFF[0], size.y * OFF[1], size.z * OFF[2]))
}
