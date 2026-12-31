// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Walls of which parts vanish or go round, slanted borders, and surface bodies that grow up to a face.

mod faults;
#[path = "../edges/parts.rs"]
#[allow(dead_code)]
mod parts;
mod reach;
mod round;
mod slant;
mod vanish;

use body::measure::Tree;
use feature::{Shell, offset, shell};
use num::{Result, Vec3, solve};
use parts::Part;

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
    assert_eq!(body::astray(&part.shapes, &part.body), Ok(Vec::new()));
    Ok(part)
}

fn try_offset(part: &Part, faces: &[u32], by: f64) -> Result<Part> {
    let mut shapes = part.shapes.clone();
    let body = offset(&mut shapes, &part.body, &part.topology, faces, by)?;
    let part = Part::new(shapes, body);
    assert_eq!(body::astray(&part.shapes, &part.body), Ok(Vec::new()));
    Ok(part)
}

/// The exact area.
fn area(part: &Part) -> f64 {
    body::measure(&part.shapes, &part.body).expect("measures").area
}

/// The shell of a solid without some faces, `inside` and `outside` of its other ones.
#[track_caller]
fn hollow(part: &Part, open: &[u32], inside: f64, outside: f64) -> Part {
    let step = Shell { open, inside, outside, ..Shell::default() };
    try_shell(part, &step).unwrap_or_else(|error| panic!("{error}"))
}

/// A flat side: the direction out of the body, and how far it lies from the origin that way.
type Slab = (Vec3, f64);

/// The slabs of a solid with flat faces only, each moved outwards by the distance that a function names.
fn slabs(part: &Part, out: impl Fn(usize) -> f64) -> Vec<Slab> {
    let mesh = &part.body.mesh;
    let slab = |(number, face): (usize, &body::Face)| {
        let [a, b, c] = mesh.triangles[face.triangles[0] as usize].map(|corner| mesh.points[corner as usize]);
        let normal = (b - a).cross(c - a).unit().expect("a triangle");
        (normal, normal.dot(a) + out(number))
    };
    part.topology.faces.iter().enumerate().map(slab).collect()
}

/// The volume of the common part of slabs, from its corners: a second way that knows nothing of the kernel.
fn common(slabs: &[Slab]) -> f64 {
    let mut corners: Vec<Vec3> = Vec::new();
    for (i, a) in slabs.iter().enumerate() {
        for (j, b) in slabs.iter().enumerate().skip(i + 1) {
            for c in slabs.iter().skip(j + 1) {
                let row = |slab: &Slab| [slab.0.x, slab.0.y, slab.0.z];
                let Some([x, y, z]) = solve([row(a), row(b), row(c)], [a.1, b.1, c.1]) else { continue };
                let place = Vec3::new(x, y, z);
                let inside = place.length() < 1e6 && slabs.iter().all(|slab| slab.0.dot(place) < slab.1 + 1e-9);
                if inside && corners.iter().all(|known| (*known - place).length() > 1e-8) {
                    corners.push(place);
                }
            }
        }
    }
    let mut volume = 0.0;
    for (normal, far) in slabs {
        let mut own: Vec<Vec3> =
            corners.iter().copied().filter(|corner| (normal.dot(*corner) - far).abs() < 1e-8).collect();
        if own.len() < 3 {
            continue;
        }
        let middle = own.iter().fold(Vec3::ZERO, |sum, corner| sum + *corner) / own.len() as f64;
        let x = (own[0] - middle).unit().expect("two corners");
        let y = normal.cross(x);
        let angle = |p: &Vec3| (*p - middle).dot(y).atan2((*p - middle).dot(x));
        own.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        let area: f64 =
            (0..own.len()).map(|i| (own[i] - middle).cross(own[(i + 1) % own.len()] - middle).dot(*normal) / 2.0).sum();
        volume += area * far / 3.0;
    }
    volume
}

#[test]
fn the_second_way_itself() {
    let block = Part::prism(&[parts::rectangle(40.0, 30.0)], 0.0, 20.0);
    parts::close(common(&slabs(&block, |_| 0.0)), 24000.0);
    parts::close(common(&slabs(&block, |_| -2.0)), 36.0 * 26.0 * 16.0);
}
