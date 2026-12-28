// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids hollowed out, with volumes found by hand.

mod openings;
#[path = "../edges/parts.rs"]
#[allow(dead_code)]
mod parts;
mod refused;
mod roundings;
mod simple;
mod splines;
mod walls;

use body::measure::Tree;
use feature::{Shell, shell};
use geom::{Finder, Foot, Surface};
use num::{Result, Vec3};
use parts::Part;
use std::collections::BTreeMap;

/// The face at a place on the surface.
#[track_caller]
fn face(part: &Part, x: f64, y: f64, z: f64) -> u32 {
    let nearest = Tree::new(&part.body.mesh).expect("triangles").nearest(Vec3::new(x, y, z));
    assert!(nearest.distance < 0.003, "nothing is at {x} {y} {z}, but {} mm beside it", nearest.distance);
    let at = |face: &body::Face| face.triangles.contains(&nearest.triangle);
    part.topology.faces.iter().position(at).expect("each triangle has a face") as u32
}

fn try_shell(part: &Part, step: &Shell) -> Result<Part> {
    let mut shapes = part.shapes.clone();
    let body = shell(&mut shapes, &part.body, &part.topology, step)?;
    let part = Part::new(shapes, body);
    assert_eq!(part.body.mesh.check(), Ok(()));
    lies_on_its_surfaces(&part);
    Ok(part)
}

/// Every facet lies within the allowed distance of its exact surface.
///
/// `body::faces` allows 0.0021 mm in its own tests. On a ring it measures along the normal at the same u and v. A
/// straight line on the map is a piece of a circle around the axis there, so the middle of a side of the length l lies up
/// to s = l² / 8r beside that place, sideways, and the tube with the radius m has fallen by s² / 2m until there.
#[track_caller]
fn lies_on_its_surfaces(part: &Part) {
    let mesh = &part.body.mesh;
    let corners = |triangle: &[u32; 3]| triangle.map(|i| mesh.points[i as usize]);
    let mut near = Near::default();
    // Neighbours share corners and sides: the largest distance that was allowed there
    let mut seen: BTreeMap<(u32, u32, u32), f64> = BTreeMap::new();
    let mut longest = vec![0.0f64; part.shapes.surfaces.len()];
    for (triangle, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = corners(triangle);
        let long = &mut longest[*surface as usize];
        *long = long.max((b - a).length()).max((c - b).length()).max((a - c).length());
    }
    for (triangle, surface) in mesh.triangles.iter().zip(&mesh.surfaces) {
        let [a, b, c] = corners(triangle);
        let exact = &part.shapes.surfaces[*surface as usize];
        let limit = match exact {
            Surface::Torus { major, minor, .. } => {
                let sideways = longest[*surface as usize].powi(2) / (8.0 * (major - minor));
                0.0021 + sideways * sideways / (2.0 * minor)
            }
            _ => 0.0021,
        };
        let mut places = vec![(a + b + c) * (1.0 / 3.0)];
        for (i, j) in [(0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0)] {
            let [m, n] = [triangle[i], triangle[j]];
            if seen.insert((*surface, m.min(n), m.max(n)), limit) != Some(limit) {
                places.push((mesh.points[m as usize] + mesh.points[n as usize]) * 0.5);
            }
        }
        for p in places {
            let off = near.foot(*surface, exact, p, limit).distance;
            assert!(off.abs() <= limit, "{off} mm beside surface {surface} at {p:?}, allowed {limit}");
        }
    }
}

/// Asks spline surfaces for many places beside each other: it walks there from the last one, and only when that ends
/// farther away than `limit` it searches the whole surface.
#[derive(Default)]
struct Near<'a>(BTreeMap<u32, (Finder<'a>, Foot)>);

impl<'a> Near<'a> {
    fn foot(&mut self, number: u32, surface: &'a Surface, place: Vec3, limit: f64) -> Foot {
        let Surface::Spline(net) = surface else { return surface.nearest(place) };
        let (finder, last) = self.0.entry(number).or_insert_with(|| {
            let finder = net.finder();
            let foot = finder.nearest(place);
            (finder, foot)
        });
        *last = net.nearest_from(place, last.u, last.v);
        if last.distance.abs() > limit {
            *last = finder.nearest(place);
        }
        *last
    }
}

/// The shell of a solid without some faces, `inside` and `outside` of its other ones.
#[track_caller]
fn hollow(part: &Part, open: &[u32], inside: f64, outside: f64) -> Part {
    let step = Shell { open, inside, outside, ..Shell::default() };
    try_shell(part, &step).unwrap_or_else(|error| panic!("{error}"))
}

/// The text of the error for a shell that is not made.
#[track_caller]
fn refused(part: &Part, open: &[u32], inside: f64, outside: f64) -> String {
    let step = Shell { open, inside, outside, ..Shell::default() };
    try_shell(part, &step).err().expect("no shell").text
}
