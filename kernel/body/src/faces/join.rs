// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Puts the triangles of all faces together.

use super::edges::Edges;
use super::net::{Facets, OWN};
use crate::exact::{self, Loop, Side};
use crate::measure::Ground;
use crate::{Body, Border, Mesh, Shapes};
use geom::{Curve, DISTANCE};
use num::{Error, Result, Vec3};

/// Two surfaces that meet at an angle with a smaller sine than this are taken to touch, and the edge is stored.
const FLAT: f64 = 0.02;
/// A free edge goes on smoothly into the next one when it turns by less than this, in radians.
const SMOOTH: f64 = 0.01;
/// A larger turn is a corner that the points of a mesh show surely.
const SHARP: f64 = 1.0;

/// For each face the pairs of points that it joins straight across, although the straight way between them is there
/// already: in another face, or as an edge.
pub(super) fn twice(facets: &[Option<Facets>]) -> Vec<Vec<[u32; 2]>> {
    let mut sides: Vec<([u32; 2], usize)> = Vec::new();
    for (face, facets) in facets.iter().enumerate() {
        for t in facets.iter().flat_map(|facets| &facets.triangles) {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if a < OWN && b < OWN {
                    sides.push(([a.min(b), a.max(b)], face));
                }
            }
        }
    }
    sides.sort_unstable();
    let mut result = vec![Vec::new(); facets.len()];
    for same in sides.chunk_by(|a, b| a.0 == b.0).filter(|same| same.len() > 2) {
        // A face that has the pair twice joins it across
        for own in same.chunk_by(|a, b| a.1 == b.1).filter(|own| own.len() > 1) {
            result[own[0].1].push(own[0].0);
        }
    }
    result
}

/// The body, and whether its faces look outwards; those of a surface body always count as such. With `groups` all
/// edges between them are stored: the surfaces of two parts of a face do not tell where they meet.
pub(super) fn body(
    shapes: &mut Shapes,
    exact: &exact::Body,
    edges: &Edges,
    facets: &[Option<Facets>],
    groups: Option<&[u32]>,
) -> Result<(Body, bool)> {
    let surfaces: Vec<u32> = match groups {
        None => shapes.numbers(exact.faces.iter().map(|face| face.surface.clone())),
        Some(groups) => {
            let first = shapes.surfaces.len() as u32;
            for (face, &group) in exact.faces.iter().zip(groups) {
                if first + group == shapes.surfaces.len() as u32 {
                    shapes.surfaces.push(face.surface.clone());
                }
            }
            groups.iter().map(|group| first + group).collect()
        }
    };
    let mut mesh = Mesh::default();
    let mut number = vec![u32::MAX; edges.points.len()];
    for (face, facets) in facets.iter().enumerate() {
        let Some(facets) = facets else { return Err(Error::broken("a face without triangles")) };
        let first = mesh.points.len() as u32;
        mesh.points.extend(&facets.own);
        for t in &facets.triangles {
            let corners = t.map(|i| {
                if i >= OWN {
                    return first + (i - OWN);
                }
                let number = &mut number[i as usize];
                if *number == u32::MAX {
                    mesh.points.push(edges.points[i as usize]);
                    *number = mesh.points.len() as u32 - 1;
                }
                *number
            });
            mesh.triangles.push(corners);
            mesh.surfaces.push(surfaces[face]);
        }
    }
    part(&mut mesh)?;
    let mut outwards = true;
    if exact.solid {
        mesh.check().map_err(|text| Error::refused(format!("the faces of the solid do not close it: {text}")))?;
        outwards = volume(&mesh) > 0.0;
    }
    touching(shapes, exact, edges, &surfaces, groups.is_some());
    if !exact.solid {
        hidden_ends(shapes, exact, &surfaces);
    }
    Ok((Body { mesh, solid: exact.solid }, outwards))
}

/// Where parts of a body touch in one point only, each gets its own copy of it.
fn part(mesh: &mut Mesh) -> Result<()> {
    let mut sides: Vec<([u32; 2], u32)> = Vec::with_capacity(3 * mesh.triangles.len());
    for (t, corners) in mesh.triangles.iter().enumerate() {
        for k in 0..3 {
            sides.push(([corners[k], corners[(k + 1) % 3]], (3 * t + k) as u32));
        }
    }
    sides.sort_unstable();
    if sides.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return Err(Error::refused("more than two faces meet at an edge, or two that look in opposite directions"));
    }
    let mut group: Vec<u32> = (0..sides.len() as u32).collect();
    fn root(group: &mut [u32], mut i: u32) -> u32 {
        while group[i as usize] != i {
            group[i as usize] = group[group[i as usize] as usize];
            i = group[i as usize];
        }
        i
    }
    let next = |corner: u32| if corner % 3 == 2 { corner - 2 } else { corner + 1 };
    for &([a, b], corner) in sides.iter().filter(|side| side.0[0] < side.0[1]) {
        let Ok(other) = sides.binary_search_by_key(&[b, a], |side| side.0) else { continue };
        let other = sides[other].1;
        for (one, two) in [(corner, next(other)), (next(corner), other)] {
            let (one, two) = (root(&mut group, one), root(&mut group, two));
            group[one.max(two) as usize] = one.min(two);
        }
    }
    let mut owner = vec![u32::MAX; mesh.points.len()];
    let mut copy = vec![u32::MAX; group.len()];
    for corner in 0..group.len() as u32 {
        let own = root(&mut group, corner);
        let point = &mut mesh.triangles[corner as usize / 3][corner as usize % 3];
        if owner[*point as usize] == u32::MAX {
            owner[*point as usize] = own;
        }
        if owner[*point as usize] != own {
            if copy[own as usize] == u32::MAX {
                mesh.points.push(mesh.points[*point as usize]);
                copy[own as usize] = mesh.points.len() as u32 - 1;
            }
            *point = copy[own as usize];
        }
    }
    Ok(())
}

/// Stores the edges along which two surfaces touch without crossing, and those where they do not meet: such surfaces
/// from a file cross somewhere else or nowhere. Or stores `all` of them.
fn touching(shapes: &mut Shapes, exact: &exact::Body, edges: &Edges, surfaces: &[u32], all: bool) {
    let mut beside: Vec<Vec<u32>> = vec![Vec::new(); exact.edges.len()];
    let mut walks = vec![0u32; exact.edges.len()];
    for (face, number) in exact.faces.iter().zip(surfaces) {
        for border in &face.loops {
            let Loop::Edges(sides) = border else { continue };
            for side in sides {
                walks[side.edge as usize] += 1;
                let beside = &mut beside[side.edge as usize];
                if !beside.contains(number) {
                    beside.push(*number);
                }
            }
        }
    }
    for (edge, beside) in beside.iter().enumerate() {
        let (a, b) = match beside[..] {
            [a, b] => (a, b),
            [a] if all && walks[edge] == 1 => (a, a),
            _ => continue,
        };
        let pair = [a.min(b), a.max(b)];
        if all {
            shapes.borders.push(Border { surfaces: pair, curve: exact.edges[edge].curve.clone() });
            continue;
        }
        let of = &edges.of[edge];
        let grounds = pair.map(|number| Ground::new(&shapes.surfaces[number as usize]));
        let near = |ground: &Ground, p: Vec3| {
            let foot = ground.nearest(p);
            (ground.surface.point(foot.u, foot.v) - p).length() <= DISTANCE
        };
        let meet = of.iter().all(|i| grounds.iter().all(|ground| near(ground, edges.points[*i as usize])));
        let step = of.len().div_ceil(16);
        let crosses = of.iter().step_by(step).all(|i| {
            let p = edges.points[*i as usize];
            let normal = |ground: &Ground| ground.normal(&ground.nearest(p));
            matches!((normal(&grounds[0]), normal(&grounds[1])), (Some(a), Some(b)) if a.cross(b).length() > FLAT)
        });
        if !crosses || !meet {
            let border = Border { surfaces: pair, curve: exact.edges[edge].curve.clone() };
            if !shapes.borders.contains(&border) {
                shapes.borders.push(border);
            }
        }
    }
}

/// Stores the free edges that meet at a gentle corner, and a straight or round one that goes on smoothly into another. The
/// points of a mesh do not tell where such an edge ends, and no second surface does.
fn hidden_ends(shapes: &mut Shapes, exact: &exact::Body, surfaces: &[u32]) {
    let mut uses = vec![0u32; exact.edges.len()];
    let loops =
        || exact.faces.iter().zip(surfaces).flat_map(|(face, own)| face.loops.iter().map(move |one| (one, *own)));
    let sides =
        || loops().filter_map(|(one, own)| if let Loop::Edges(sides) = one { Some((sides, own)) } else { None });
    sides().flat_map(|(sides, _)| sides).for_each(|side| uses[side.edge as usize] += 1);
    // The way along the loop at the beginning or the end of a side
    let way = |side: &Side, at_end: bool| {
        let curve = &exact.edges[side.edge as usize].curve;
        let way = curve.curve.tangent(if at_end == side.forward { curve.end } else { curve.start })?;
        // An edge of a file can run against its curve
        Some(if side.forward == (curve.start <= curve.end) { way } else { -way })
    };
    for (sides, own) in sides() {
        for (i, side) in sides.iter().enumerate() {
            let next = &sides[(i + 1) % sides.len()];
            let pair = [side, next];
            let (Some(a), Some(b)) = (way(side, true), way(next, false)) else { continue };
            let turn = a.cross(b).length().atan2(a.dot(b));
            // Splines that go on smoothly are pieces of one curve
            let is_simple = |side: &Side| !matches!(exact.edges[side.edge as usize].curve.curve, Curve::Spline(_));
            let is_hidden = turn < SHARP && (turn > SMOOTH || pair.into_iter().any(is_simple));
            if !is_hidden || side.edge == next.edge || pair.iter().any(|side| uses[side.edge as usize] != 1) {
                continue;
            }
            for side in pair {
                let border = Border { surfaces: [own; 2], curve: exact.edges[side.edge as usize].curve.clone() };
                if !shapes.borders.contains(&border) {
                    shapes.borders.push(border);
                }
            }
        }
    }
}

fn volume(mesh: &Mesh) -> f64 {
    let Some(&first) = mesh.points.first() else { return 0.0 };
    let corner = |i: u32| mesh.points[i as usize] - first;
    let part = |t: &[u32; 3]| -> f64 {
        let (a, b, c): (Vec3, Vec3, Vec3) = (corner(t[0]), corner(t[1]), corner(t[2]));
        a.dot(b.cross(c)) / 6.0
    };
    mesh.triangles.iter().map(part).sum()
}
