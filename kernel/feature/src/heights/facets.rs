// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The top in flat facets: every cell is four triangles around its middle, whose height is the mean of its corners.

use super::Heights;
use body::{Body, Mesh, Shapes};
use geom::{Frame, Surface};
use num::{Error, Result, Vec3};
use std::collections::BTreeMap;

/// Corners of the triangles of one face may lie this far from its plane, in millimetres.
const FLAT: f64 = 1e-7;
/// Up to so many different flat faces on top each plane is compared with all surfaces known before. With more, each face
/// gets a surface of its own, because that comparison grows with the square of their number.
const COMPARED: usize = 4_000;

/// A solid from a table of heights with flat facets, like OpenSCAD's `surface()`. Every cell is four triangles around
/// its middle, which has the mean height of the four corners. Neighbouring triangles in one plane are one face. Below
/// lies a flat floor, around it upright walls.
///
/// The volume is the sum over the cells of the mean height above the floor times the area of the cell.
pub fn heights_facets(shapes: &mut Shapes, table: &Heights) -> Result<Body> {
    let laid = table.laid()?;
    let (nx, ny, floor) = (laid.nx, laid.ny, laid.floor);
    let [x0, y0] = laid.corner;
    let [dx, dy] = table.cell;
    let at = |i: f64, j: f64, z: f64| Vec3::new(x0 + dx * i, y0 + dy * j, z);

    // Corners of the table, middles of the cells, the rim of the floor and its middle
    let mut points = Vec::new();
    for (j, row) in table.rows.iter().enumerate() {
        points.extend(row.iter().enumerate().map(|(i, &h)| at(i as f64, j as f64, h)));
    }
    let middles = points.len() as u32;
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let [a, b] = [&table.rows[j], &table.rows[j + 1]];
            let mean = (a[i] + a[i + 1] + b[i] + b[i + 1]) / 4.0;
            points.push(at(i as f64 + 0.5, j as f64 + 0.5, mean));
        }
    }
    let grid = |i: usize, j: usize| (j * nx + i) as u32;
    let mut top = Vec::with_capacity(4 * (nx - 1) * (ny - 1));
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let m = middles + (j * (nx - 1) + i) as u32;
            let round = [grid(i, j), grid(i + 1, j), grid(i + 1, j + 1), grid(i, j + 1)];
            top.extend((0..4).map(|k| [round[k], round[(k + 1) % 4], m]));
        }
    }
    // The rim, counter-clockwise seen from above
    let mut rim: Vec<(u32, f64, f64)> = Vec::new();
    rim.extend((0..nx - 1).map(|i| (grid(i, 0), i as f64, 0.0)));
    rim.extend((0..ny - 1).map(|j| (grid(nx - 1, j), (nx - 1) as f64, j as f64)));
    rim.extend((1..nx).rev().map(|i| (grid(i, ny - 1), i as f64, (ny - 1) as f64)));
    rim.extend((1..ny).rev().map(|j| (grid(0, j), 0.0, j as f64)));
    let below = points.len() as u32;
    points.extend(rim.iter().map(|&(_, i, j)| at(i, j, floor)));
    let middle = points.len() as u32;
    points.push(at((nx - 1) as f64 / 2.0, (ny - 1) as f64 / 2.0, floor));

    let mut sides = Vec::with_capacity(3 * rim.len());
    let n = rim.len();
    for k in 0..n {
        let next = (k + 1) % n;
        let (a, b) = (rim[k].0, rim[next].0);
        let (c, d) = (below + k as u32, below + next as u32);
        sides.push([c, d, b]);
        sides.push([c, b, a]);
        sides.push([middle, d, c]);
    }

    let mut surfaces = planes(shapes, &points, &top)?;
    // Five planes, each asked for once: the search in the table grows with its length
    let mut known: Vec<(Frame, u32)> = Vec::with_capacity(5);
    for triangle in &sides {
        let [a, b, c] = triangle.map(|p| points[p as usize]);
        let frame = Frame::around(a, (b - a).cross(c - a)).ok_or_else(|| Error::broken("heights: a flat wall"))?;
        let same = |k: &&(Frame, u32)| k.0.z.dot(frame.z) > 1.0 - 1e-12 && (a - k.0.origin).dot(k.0.z).abs() < FLAT;
        let number = match known.iter().find(same) {
            Some(&(_, number)) => number,
            None => {
                let number = shapes.number(Surface::Plane { frame });
                known.push((frame, number));
                number
            }
        };
        surfaces.push(number);
    }
    top.extend(sides);
    let mesh = Mesh { points, triangles: top, surfaces };
    mesh.check().map_err(|why| Error::broken(format!("heights: {why}")))?;
    Ok(Body { mesh, solid: true })
}

/// The number of the surface of every triangle of the top: neighbours in one plane get one.
fn planes(shapes: &mut Shapes, points: &[Vec3], triangles: &[[u32; 3]]) -> Result<Vec<u32>> {
    let mut beside: BTreeMap<[u32; 2], [usize; 2]> = BTreeMap::new();
    for (number, t) in triangles.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let both = beside.entry([a.min(b), a.max(b)]).or_insert([usize::MAX; 2]);
            both[usize::from(both[0] != usize::MAX)] = number;
        }
    }
    let mut group = vec![usize::MAX; triangles.len()];
    let mut frames = Vec::new();
    for seed in 0..triangles.len() {
        if group[seed] != usize::MAX {
            continue;
        }
        let [a, b, c] = triangles[seed].map(|p| points[p as usize]);
        let frame = Frame::around(a, (b - a).cross(c - a)).ok_or_else(|| Error::broken("heights: a facet"))?;
        let mine = frames.len();
        frames.push(frame);
        group[seed] = mine;
        let mut waiting = vec![seed];
        while let Some(one) = waiting.pop() {
            let t = triangles[one];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let Some(both) = beside.get(&[a.min(b), a.max(b)]) else { continue };
                for &other in both {
                    let flat = |&p: &u32| (points[p as usize] - frame.origin).dot(frame.z).abs() < FLAT;
                    if other != usize::MAX && group[other] == usize::MAX && triangles[other].iter().all(flat) {
                        group[other] = mine;
                        waiting.push(other);
                    }
                }
            }
        }
    }
    let compared = frames.len() <= COMPARED;
    let numbers: Vec<u32> = frames
        .into_iter()
        .map(|frame| {
            if compared {
                shapes.number(Surface::Plane { frame })
            } else {
                shapes.surfaces.push(Surface::Plane { frame });
                (shapes.surfaces.len() - 1) as u32
            }
        })
        .collect();
    Ok(group.iter().map(|&g| numbers[g]).collect())
}
