// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Exact bodies from the triangles of bodies whose surfaces are known.

mod common;
#[path = "../../feature/tests/edges/parts.rs"]
#[allow(dead_code)]
mod parts;

use body::{Mesh, Shapes, examine};
use mesh::to_body::{Made, Rest, ToBody, body};
use mesh::unclean::{Inside, cut};
use num::Vec3;
use parts::{Part, circle, rectangle};
use std::f64::consts::PI;

/// A round body from an outline of distances from the z axis and heights, with so many sides around.
fn turned_mesh(outline: &[[f64; 2]], sides: u32) -> Mesh {
    let count = outline.len() as u32;
    let mut mesh = Mesh::default();
    for i in 0..sides {
        let (sin, cos) = (f64::from(i) * 2.0 * PI / f64::from(sides)).sin_cos();
        mesh.points.extend(outline.iter().map(|[r, z]| Vec3::new(r * cos, r * sin, *z)));
    }
    let at = |i: u32, j: u32| {
        let j = j % count;
        // On the axis there is one point
        if outline[j as usize][0] == 0.0 { j } else { (i % sides) * count + j }
    };
    for i in 0..sides {
        for j in 0..count {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            for t in [[a, b, c], [a, c, d]] {
                if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                    mesh.triangles.push(t);
                }
            }
        }
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    mesh
}

fn arc(centre: [f64; 2], r: f64, from: f64, to: f64, steps: u32) -> Vec<[f64; 2]> {
    let at = |i: u32| (from + (to - from) * f64::from(i) / f64::from(steps)).to_radians();
    (0..=steps).map(|i| [centre[0] + r * at(i).cos(), centre[1] + r * at(i).sin()]).collect()
}

fn made(mesh: &Mesh) -> (Shapes, Made) {
    let mut shapes = Shapes::default();
    let made = body(&mut shapes, mesh, &ToBody::default()).unwrap();
    (shapes, made)
}

fn check(mesh: &Mesh, kinds: [usize; 6], volume: f64) {
    for (x, y, z) in [(0.0, 0.0, 0.0), (0.4, 0.7, 0.2)] {
        let (shapes, made) = made(&common::turned(mesh, x, y, z));
        assert_eq!(made.kinds, kinds);
        let (parts, size) = examine(&shapes, &made.body).unwrap();
        assert_eq!(parts.faces.len(), kinds.iter().sum::<usize>());
        let size = size.unwrap();
        // `measure` is right to about a millionth, at the tip of a cone to a little less
        assert!((size.volume / volume - 1.0).abs() < 2e-6, "{} is not {volume}", size.volume);
    }
}

#[test]
fn a_cylinder() {
    check(&turned_mesh(&[[0.0, 0.0], [5.0, 0.0], [5.0, 12.0], [0.0, 12.0]], 36), [2, 1, 0, 0, 0, 0], 300.0 * PI);
}

#[test]
fn a_cone_with_its_tip() {
    check(&turned_mesh(&[[0.0, 0.0], [6.0, 0.0], [0.0, 9.0]], 40), [1, 0, 1, 0, 0, 0], 108.0 * PI);
}

#[test]
fn a_ball() {
    let mut outline = arc([0.0, 0.0], 7.0, -90.0, 90.0, 24);
    outline[0][0] = 0.0;
    outline[24][0] = 0.0;
    check(&turned_mesh(&outline, 48), [0, 0, 0, 1, 0, 0], 4.0 / 3.0 * PI * 343.0);
}

#[test]
fn a_ring() {
    let mut outline = arc([10.0, 0.0], 3.0, 0.0, 360.0, 24);
    outline.pop();
    check(&turned_mesh(&outline, 48), [0, 0, 0, 0, 1, 0], 2.0 * PI * PI * 90.0);
}

#[test]
fn a_turned_part_with_roundings_and_a_hole() {
    // A bush with a flange: a rounded rim, a hollow rounding at its foot, a slanted edge at the top
    let mut outline = vec![[4.0, 0.0], [18.0, 0.0]];
    outline.extend(arc([18.0, 2.0], 2.0, -90.0, 0.0, 8).into_iter().skip(1));
    outline.extend(arc([18.0, 4.0], 2.0, 0.0, 90.0, 8));
    outline.extend(arc([13.0, 9.0], 3.0, 270.0, 180.0, 8));
    outline.extend([[10.0, 20.0], [8.0, 22.0], [4.0, 22.0]]);
    // The volume after Pappus from the exact outline
    let made_of = |r0: f64, r1: f64, h: f64| PI * (r1 * r1 - r0 * r0) * h;
    let quarter = |centre: f64, r: f64| {
        // A quarter disc whose straight sides meet at the distance `centre` from the axis, bulging outwards
        2.0 * PI * (centre * PI * r * r / 4.0 + r * r * r / 3.0)
    };
    let flange = made_of(4.0, 18.0, 6.0) + 2.0 * quarter(18.0, 2.0) + made_of(18.0, 20.0, 2.0);
    let foot = {
        // The corner that the hollow rounding fills: a square without a quarter disc around (13, 9)
        let square = made_of(10.0, 13.0, 3.0);
        square - 2.0 * PI * (13.0 * PI * 9.0 / 4.0 - 27.0 / 3.0)
    };
    let shaft = made_of(4.0, 10.0, 14.0);
    let tip = PI * 2.0 / 3.0 * (100.0 + 80.0 + 64.0) - PI * 16.0 * 2.0;
    check(&turned_mesh(&outline, 72), [3, 3, 1, 0, 3, 0], flange + foot + shaft + tip);
}

/// The triangles of a body of ours, as a file with numbers of 24 bits gives them back, turned: the same faces and edges
/// come out again.
#[track_caller]
fn comes_back(part: &Part) {
    for (x, y, z) in [(0.0, 0.0, 0.0), (0.4, 0.7, 0.2)] {
        for short in [false, true] {
            let mut mesh = common::turned(&part.body.mesh, x, y, z);
            mesh.surfaces.iter_mut().for_each(|s| *s = 0);
            if short {
                for p in &mut mesh.points {
                    (p.x, p.y, p.z) = (f64::from(p.x as f32), f64::from(p.y as f32), f64::from(p.z as f32));
                }
            }
            let (shapes, made) = made(&mesh);
            let (parts, size) = examine(&shapes, &made.body).unwrap();
            let old = [part.topology.faces.len(), part.topology.edges.len(), part.topology.corners.len()];
            assert_eq!([parts.faces.len(), parts.edges.len(), parts.corners.len()], old, "{x} {short}");
            let volume = size.unwrap().volume;
            assert!((volume / part.volume() - 1.0).abs() < 1e-6, "{volume} is not {}", part.volume());
        }
    }
}

#[test]
fn a_block_with_round_edges() {
    let mut block = Part::prism(&[rectangle(30.0, 20.0)], 0.0, 10.0);
    let all = block.edges(|_| true);
    comes_back(&block.round(all, 2.0));
    let upright = block.edges(|p| p.x.abs() == 15.0 && p.y.abs() == 10.0);
    comes_back(&block.round(upright, 4.0));
}

#[test]
fn a_plate_with_holes_from_polygons() {
    // Holes with 48 sides that cross each other: the corners at their crossing lie on flat sides, not on the round walls
    let plate = common::cuboid([-20.0, -15.0, 0.0], [20.0, 15.0, 12.0]);
    let round = |r: f64, h: f64| turned_mesh(&[[0.0, 0.0], [r, 0.0], [r, h], [0.0, h]], 48);
    let moved = |mesh: Mesh, by: Vec3| Mesh { points: mesh.points.iter().map(|p| *p + by).collect(), ..mesh };
    let up = moved(round(6.0, 20.0), Vec3::new(3.0, 0.0, -4.0));
    let side = moved(common::turned(&round(3.0, 60.0), 0.0, PI / 2.0, 0.0), Vec3::new(-30.0, 0.0, 6.0));
    let made_mesh = cut(&plate, &[&up, &side], Inside::Positive).unwrap();
    let (shapes, made) = made(&made_mesh);
    assert_eq!(made.kinds, [6, 3, 0, 0, 0, 0]);
    let size = examine(&shapes, &made.body).unwrap().1.unwrap();
    // What two round bodies share, as an integral over the thinner one
    let shared = parts::sum(-3.0, 3.0, |z| {
        2.0 * parts::sum(-(9.0 - z * z).sqrt(), (9.0 - z * z).sqrt(), |y| (36.0 - y * y).sqrt())
    });
    let volume = 40.0 * 30.0 * 12.0 - PI * 36.0 * 12.0 - PI * 9.0 * 40.0 + shared;
    assert!((size.volume / volume - 1.0).abs() < 1e-5, "{} is not {volume}", size.volume);
}

#[test]
fn round_rims() {
    // The skin of these rings has no rows: their triangles lie as they came
    let mut disc = Part::prism(&[circle(1.0, 2.0, 12.0), parts::hole(circle(1.0, 2.0, 5.0))], 0.0, 8.0);
    let all = disc.edges(|_| true);
    comes_back(&disc.round(all.clone(), 1.5));
    comes_back(&disc.bevel(all, 1.0));
}

#[test]
fn round_corners_of_a_plate() {
    let mut plate = Part::prism(&[parts::rounded(40.0, 24.0, 5.0), parts::hole(circle(4.0, 2.0, 6.0))], 0.0, 6.0);
    let top = plate.edges(|p| p.z == 6.0);
    comes_back(&plate.round(top, 2.0));
}

#[test]
fn a_slanted_cut_of_a_cylinder() {
    let post = turned_mesh(&[[0.0, 0.0], [5.0, 0.0], [5.0, 30.0], [0.0, 30.0]], 60);
    let mut tool = common::turned(&common::cuboid([-20.0, -20.0, 0.0], [20.0, 20.0, 40.0]), 0.5, 0.0, 0.0);
    tool.points.iter_mut().for_each(|p| p.z += 15.0);
    let (shapes, made) = made(&cut(&post, &[&tool], Inside::Positive).unwrap());
    assert_eq!(made.kinds, [2, 1, 0, 0, 0, 0]);
    let has_ellipse = |edge: &body::exact::Edge| matches!(edge.curve.curve, geom::Curve::Ellipse { .. });
    assert_eq!(made.exact.edges.iter().filter(|edge| has_ellipse(edge)).count(), 1);
    let size = examine(&shapes, &made.body).unwrap().1.unwrap();
    assert!((size.volume / (PI * 25.0 * 15.0) - 1.0).abs() < 1e-6);
}

#[test]
fn an_open_skin_is_a_surface_body() {
    let mut mesh = turned_mesh(&[[5.0, 0.0], [5.0, 12.0], [9.0, 12.0], [9.0, 0.0]], 36);
    // Without the two flat rings
    let height = |p: &u32| mesh.points[*p as usize].z;
    let side = |t: &&[u32; 3]| t.iter().any(|p| height(p) == 0.0) && t.iter().any(|p| height(p) > 0.0);
    let kept: Vec<[u32; 3]> = mesh.triangles.iter().filter(side).copied().collect();
    mesh.surfaces.truncate(kept.len());
    mesh.triangles = kept;
    let (shapes, made) = made(&mesh);
    assert!(!made.body.solid);
    assert_eq!(made.kinds, [0, 2, 0, 0, 0, 0]);
    let area: f64 = body::topology(&shapes, &made.body).unwrap().faces.iter().map(|face| face.area).sum();
    assert!((area / (2.0 * PI * 14.0 * 12.0) - 1.0).abs() < 1e-6);
}

#[test]
fn what_is_no_known_surface_is_refused_or_stays_flat() {
    // Half axes of 6, 9 and 12 mm
    let mut egg = common::ball(Vec3::ZERO, 1.0, 16);
    egg.points.iter_mut().for_each(|p| *p = Vec3::new(p.x * 6.0, p.y * 9.0, p.z * 12.0));
    let error = body(&mut Shapes::default(), &egg, &ToBody::default()).unwrap_err();
    assert_eq!(error.fault, num::Fault::Refused);
    let how = ToBody { rest: Rest::Flat, ..ToBody::default() };
    let made = body(&mut Shapes::default(), &egg, &how).unwrap();
    assert_eq!(made.kinds[1..], [0; 5]);
    for how in [ToBody { near: 0.0, ..ToBody::default() }, ToBody { bend: 2.0, ..ToBody::default() }] {
        assert!(body(&mut Shapes::default(), &egg, &how).is_err());
    }
}

#[test]
fn a_prism_with_eight_sides_is_no_cylinder() {
    let nut = turned_mesh(&[[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]], 8);
    assert_eq!(made(&nut).1.kinds, [10, 0, 0, 0, 0, 0]);
    let how = ToBody { bend: 46f64.to_radians(), ..ToBody::default() };
    assert_eq!(body(&mut Shapes::default(), &nut, &how).unwrap().kinds, [2, 1, 0, 0, 0, 0]);
}
