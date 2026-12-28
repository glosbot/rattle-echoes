// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the points and edges of a body on the lines of the grids of its round surfaces.
//!
//! Every edge that crosses a line gets a point there. Edges can be given further points, those of another body along the
//! same curve. From such a point the face gets a whole line, to its other end and on through the next surface around the
//! same axis: a face whose facets are finer at one end than at the other has a different outline at every height, and
//! what follows its facets at one height would leave them as soon as they are divided again.

use super::bounds::Bounds;
use super::change::Change;
use super::grid::{Grid, Own, have_one_axis, mark, on_rim, settle, takes_part};
use super::shape::{Edges, NONE};
use crate::Mesh;
use geom::{Frame, Surface};
use num::Vec3;
use std::collections::BTreeMap;

/// New points on the side `k` of a triangle, in its direction. They lie on both surfaces beside it.
pub struct Given {
    pub triangle: u32,
    pub k: usize,
    pub points: Vec<Vec3>,
}

/// A body whose edges have got these points and whose round faces have lines from there on. `None` if that is not
/// possible.
pub fn with_points(mesh: &Mesh, surfaces: &[Surface], given: Vec<Given>, tolerance: f64) -> Option<Mesh> {
    let edges = Edges::new(mesh).ok()?;
    let mut found: BTreeMap<u32, Option<Grid>> = BTreeMap::new();
    let mut grid = |surface: u32| {
        let new = || Grid::new(surface, surfaces, tolerance);
        found.entry(surface).or_insert_with(|| if (surface as usize) < surfaces.len() { new() } else { None }).is_some()
    };
    // Round surfaces that meet in a circle around the axis of both, with a point of it.
    let mut meeting: BTreeMap<[u32; 2], Vec3> = BTreeMap::new();
    for edge in edges.edges.iter().filter(|edge| edge.triangles[1] != NONE) {
        let [a, b] = edge.triangles.map(|t| mesh.surfaces[t as usize]);
        if a != b && grid(a) && grid(b) {
            meeting.entry([a.min(b), a.max(b)]).or_insert(mesh.points[edge.ends[0] as usize]);
        }
    }
    let mut open: Vec<(u32, Vec3)> = Vec::new();
    for Given { triangle, k, points } in &given {
        let t = mesh.triangles[*triangle as usize];
        let ends = [t[*k], t[(k + 1) % 3]].map(|corner| mesh.points[corner as usize]);
        for t in edges.edges[edges.of[*triangle as usize][*k] as usize].triangles.into_iter().filter(|&t| t != NONE) {
            let surface = mesh.surfaces[t as usize];
            if grid(surface) {
                open.extend(points.iter().chain(&ends).map(|&p| (surface, p)));
            }
        }
    }
    let mut grids: BTreeMap<u32, Grid> =
        found.into_iter().filter_map(|(surface, grid)| Some((surface, grid?))).collect();
    meeting.retain(|pair, _| have_one_axis(&grids[&pair[0]], &grids[&pair[1]]));
    while let Some((surface, p)) = open.pop() {
        let Some(grid) = grids.get_mut(&surface) else { continue };
        let local = grid.frame.local(p);
        if grid.is_tip(local) || !grid.insert(grid.angle(local)) {
            continue;
        }
        for (pair, &common) in meeting.iter().filter(|(pair, _)| pair.contains(&surface)) {
            let height = grid.frame.local(common).z;
            let share = grid.radius_at(height) / local.x.hypot(local.y);
            let next = grid.frame.point(Vec3::new(local.x * share, local.y * share, height));
            open.push((if pair[0] == surface { pair[1] } else { pair[0] }, next));
        }
    }
    let everywhere = Bounds::of(&mesh.points).grown(tolerance);
    let on_rim = on_rim(mesh, surfaces);
    let mut lines = Vec::new();
    let mut own = Own::new();
    for (surface, mut grid) in grids.into_iter().filter(|(_, grid)| !grid.angles.is_empty()) {
        let mut marks = std::mem::take(&mut grid.angles).into_iter().map(|angle| (angle, true, 0.0)).collect();
        mark(&mut grid, mesh, &[everywhere], &on_rim, &mut marks);
        settle(&mut grid, marks);
        if grid.angles.len() > 1 {
            own.insert(surface, (lines.len(), vec![everywhere]));
            lines.push(grid);
        }
    }
    refine(mesh, surfaces, &lines, &own, given, tolerance)
}

/// A body whose points and edges follow the grids and whose edges have got the given points. `None` if that changes
/// nothing or is not possible.
pub fn refine(
    mesh: &Mesh,
    surfaces: &[Surface],
    grids: &[Grid],
    own: &Own,
    given: Vec<Given>,
    tolerance: f64,
) -> Option<Mesh> {
    let mut grid_of = vec![None; mesh.triangles.len()];
    let mut moving: Vec<(u32, usize)> = Vec::new();
    let mut crossed = false;
    for (i, t) in mesh.triangles.iter().enumerate() {
        let Some((number, regions)) = own.get(&mesh.surfaces[i]) else {
            continue;
        };
        if takes_part(mesh, i, regions) {
            let grid = &grids[*number];
            grid_of[i] = Some(grid);
            let local = t.map(|corner| grid.frame.local(mesh.points[corner as usize]));
            for k in 0..3 {
                let steps = grid.steps(local[k], local[(k + 1) % 3]).abs();
                crossed |= steps > 2 || steps == 2 && grid.place(local[k]) % 2 != 0;
                if grid.gap(local[k]) > 0.5 * grid.tolerance
                    && grid.off(local[k]).abs() <= grid.reach + 2.0 * grid.tolerance
                {
                    moving.push((t[k], *number));
                }
            }
        }
    }
    if moving.is_empty() && !crossed && given.is_empty() {
        return None;
    }
    moving.sort_unstable();
    moving.dedup();
    let edges = Edges::new(mesh).ok()?;
    let mut given: BTreeMap<u32, Vec<Vec3>> = given
        .into_iter()
        .map(|Given { triangle, k, mut points }| {
            let edge = edges.of[triangle as usize][k];
            if edges.edges[edge as usize].triangles[0] != triangle {
                points.reverse();
            }
            (edge, points)
        })
        .collect();
    let planes = planes(mesh, surfaces, grids, &moving);
    // Where a point would turn a triangle over, it stays, and so do the new ones on the edges of the triangle.
    let mut still = vec![false; mesh.points.len()];
    let mut flat = vec![false; edges.edges.len()];
    for _ in 0..8 {
        let mut points = mesh.points.clone();
        for (&(corner, number), others) in moving.iter().zip(&planes) {
            let (grid, i) = (&grids[number], corner as usize);
            let local = grid.frame.local(points[i]);
            if let Some(others) = others
                && !still[i]
                && let Some(target) = grid.target(local, grid.place(local), others)
            {
                points[i] = grid.frame.point(target);
            }
        }
        let new = crossings(mesh, surfaces, &edges, &grid_of, &given, &flat, &mut points);
        match (Change { mesh, surfaces, edges: &edges, grid_of: &grid_of, new, points, tolerance }).make() {
            Ok(result) => return Some(result),
            Err(folded) => {
                for i in folded {
                    mesh.triangles[i].iter().for_each(|&corner| still[corner as usize] = true);
                    for edge in edges.of[i] {
                        flat[edge as usize] = true;
                        given.remove(&edge);
                    }
                }
            }
        }
    }
    None
}

/// Adds the given points and those where the edges cross the lines of the grids: for each such edge their numbers, in its
/// direction.
fn crossings(
    mesh: &Mesh,
    surfaces: &[Surface],
    edges: &Edges,
    grid_of: &[Option<&Grid>],
    given: &BTreeMap<u32, Vec<Vec3>>,
    flat: &[bool],
    points: &mut Vec<Vec3>,
) -> BTreeMap<u32, Vec<u32>> {
    let mut new = BTreeMap::new();
    for (i, edge) in edges.edges.iter().enumerate() {
        let grid = |t: u32| if t == NONE { None } else { grid_of[t as usize] };
        let ends = edge.ends.map(|end| points[end as usize]);
        let mut found: Vec<(f64, Vec3)> = Vec::new();
        let given = given.get(&(i as u32)).map_or(&[][..], |given| &given[..]);
        for &p in given {
            let along = match edge.triangles.iter().find_map(|&t| grid(t)) {
                Some(grid) => across(grid, ends, grid.angle(grid.frame.local(p))),
                None => (p - ends[0]).dot(ends[1] - ends[0]) / (ends[1] - ends[0]).dot(ends[1] - ends[0]),
            };
            found.push((along, p));
        }
        for (side, &t) in edge.triangles.iter().enumerate() {
            let other = edge.triangles[1 - side];
            let Some(own) = grid(t) else {
                continue;
            };
            let same = other != NONE && mesh.surfaces[other as usize] == own.surface;
            if side == 1 && same && grid(other).is_some() {
                continue;
            }
            let twin = if same { None } else { grid(other).filter(|other| have_one_axis(own, other)) };
            let behind = if other == NONE || same { None } else { plane_of(mesh, surfaces, other) };
            let behind: Vec<Vec3> = behind.iter().map(|&normal| turned(&own.frame, normal)).collect();
            let [from, to] = ends.map(|end| own.frame.local(end));
            let (start, steps) = (own.place(from), own.steps(from, to));
            for place in (1..steps.abs()).map(|step| start + step * steps.signum()).filter(|place| place % 2 == 0) {
                if given.iter().any(|&p| own.place(own.frame.local(p)) == place.rem_euclid(own.turn())) {
                    continue;
                }
                let along = across(own, ends, own.line(place));
                let on = from + (to - from) * along;
                // Where a second surface around the same axis has this line, too, both have one point in common.
                let common = twin.and_then(|twin| {
                    let p = own.frame.point(own.target(on, place, &[Vec3::Z])?);
                    let local = twin.frame.local(p);
                    let is_on = twin.off(local).abs() <= 2.0 * twin.tolerance && twin.place(local) % 2 == 0;
                    is_on.then_some(p)
                });
                if side == 1 && common.is_some() {
                    continue;
                }
                let exact = || own.target(on, place, &behind).map(|p| own.frame.point(p));
                let exact = if flat[i] { None } else { common.or_else(exact) };
                found.push((along, exact.unwrap_or_else(|| own.frame.point(on))));
            }
        }
        if !found.is_empty() {
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            let first = points.len() as u32;
            points.extend(found.iter().map(|&(_, point)| point));
            new.insert(i as u32, (first..points.len() as u32).collect());
        }
    }
    new
}

/// Where a line at this angle crosses an edge, from 0 to 1.
fn across(grid: &Grid, ends: [Vec3; 2], angle: f64) -> f64 {
    let (sin, cos) = angle.sin_cos();
    let [a, b] = ends.map(|end| grid.frame.local(end)).map(|p| p.x * sin - p.y * cos);
    (a / (a - b)).clamp(0.0, 1.0)
}

/// A direction in the axes of a frame.
fn turned(frame: &Frame, n: Vec3) -> Vec3 {
    Vec3::new(n.dot(frame.x), n.dot(frame.y), n.dot(frame.z))
}

/// The normal of the plane or facet that a triangle lies in. `None` for a facet too thin to have a sure one. A caller may
/// give a plane that is not its own to a side that will not be part of any result, as to the end where two tools meet:
/// there the facet counts, or the two would come apart by some millionths of a millimetre.
fn plane_of(mesh: &Mesh, surfaces: &[Surface], triangle: u32) -> Option<Vec3> {
    let i = triangle as usize;
    if let Some(Surface::Plane { frame }) = surfaces.get(mesh.surfaces[i] as usize) {
        let height = |corner: u32| frame.z.dot(mesh.points[corner as usize] - frame.origin);
        if mesh.triangles[i].iter().all(|&corner| height(corner).abs() <= 4.0 * super::TOLERANCE) {
            return Some(frame.z);
        }
    }
    let [a, b, c] = mesh.triangles[i].map(|corner| mesh.points[corner as usize]);
    let longest = [b - a, c - b, a - c].iter().map(|side| side.dot(*side)).fold(0.0, f64::max);
    let area = (b - a).cross(c - a);
    if area.length() > 1e-3 * longest { area.unit() } else { None }
}

/// The planes that each moving point has to stay in, in the axes of its grid: those of flat faces first, then those of
/// facets of other round faces; two at most. `None` for a point in the corner of three flat faces. A point on a line of
/// two grids goes to where both lines are, whatever the facets were.
fn planes(mesh: &Mesh, surfaces: &[Surface], grids: &[Grid], moving: &[(u32, usize)]) -> Vec<Option<Vec<Vec3>>> {
    let mut wanted = vec![false; mesh.points.len()];
    for &(corner, _) in moving {
        wanted[corner as usize] = true;
    }
    let is_flat = |t: u32| matches!(surfaces.get(mesh.surfaces[t as usize] as usize), Some(Surface::Plane { .. }));
    let mut around: Vec<(u32, bool, u32)> = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        for &corner in t.iter().filter(|&&corner| wanted[corner as usize]) {
            around.push((corner, !is_flat(i as u32), i as u32));
        }
    }
    around.sort_unstable();
    let is_on_line = |corner: u32, grid: &Grid| grid.place(grid.frame.local(mesh.points[corner as usize])) % 2 == 0;
    let of = |&(corner, number): &(u32, usize)| {
        let grid = &grids[number];
        let mut found: Vec<Vec3> = Vec::new();
        let both = moving[moving.partition_point(|other| other.0 < corner)..].iter();
        let both = both.take_while(|other| other.0 == corner).map(|other| &grids[other.1]);
        let lines: Vec<u32> = both.filter(|grid| is_on_line(corner, grid)).map(|grid| grid.surface).collect();
        let lines = if lines.contains(&grid.surface) { lines } else { vec![grid.surface] };
        let start = around.partition_point(|other| other.0 < corner);
        for &(_, round, t) in around[start..].iter().take_while(|other| other.0 == corner) {
            if lines.contains(&mesh.surfaces[t as usize]) {
                continue;
            }
            let Some(normal) = plane_of(mesh, surfaces, t) else {
                continue;
            };
            match found[..] {
                [] => found.push(normal),
                [a] if a.cross(normal).length() > 1e-6 => found.push(normal),
                [a, b] if !round && a.cross(b).dot(normal).abs() > 1e-6 => return None,
                _ => {}
            }
        }
        Some(found.iter().map(|&normal| turned(&grid.frame, normal)).collect())
    };
    moving.iter().map(of).collect()
}
