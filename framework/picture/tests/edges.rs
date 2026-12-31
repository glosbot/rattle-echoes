// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The lines where faces meet.

mod common;

use body::{Body, Mesh, Shapes};
use common::{PLAIN, dot, from_the_front, item, look};
use geom::{Frame, Surface};
use num::Vec3;
use picture::{Lens, Net, Picture, Scene, Style, draw};
use std::f64::consts::TAU;

fn block(shapes: &mut Shapes, low: [f64; 3], high: [f64; 3]) -> Body {
    let [low, high] = [low, high].map(|[x, y, z]| Vec3::new(x, y, z));
    feature::cuboid(shapes, &Frame { origin: (low + high) / 2.0, ..Frame::WORLD }, high - low).unwrap()
}

/// White bodies from the front, 10 dots for a millimetre.
fn pictured(shapes: &Shapes, bodies: &[&Body], edges: bool) -> Picture {
    let items = bodies.iter().map(|body| item(body, 0)).collect();
    let scene = Scene { shapes, looks: vec![look("#ffffff")], items };
    let camera = from_the_front(Lens::Flat { height: 10.0 });
    draw(&scene, &camera, 100, 100, &Style { edges, ..PLAIN }).unwrap()
}

/// The front of a box: 60 dots wide and high, with a line of 1.4 dots along each side. In the middle there is none.
#[test]
fn a_box_has_lines_along_its_sides() {
    let mut shapes = Shapes::default();
    let body = block(&mut shapes, [-3.0, 0.0, -3.0], [3.0, 5.0, 3.0]);
    let picture = pictured(&shapes, &[&body], true);
    // It covers two thirds of the dots on both sides of the border
    for border in [20, 80] {
        for beside in [border - 1, border] {
            let seen = [dot(&picture, beside, 50), dot(&picture, 50, beside)];
            assert!(seen.iter().all(|colour| colour[0] < 150), "{beside}: {seen:?}");
        }
    }
    assert_eq!(dot(&picture, 50, 50), dot(&picture, 40, 45));
    assert_eq!(dot(&picture, 10, 50), [255; 3]);
}

/// A bar before a wall: the line of the wall's upper side ends where the bar begins, and goes on behind it.
#[test]
fn a_nearer_body_hides_lines() {
    let mut shapes = Shapes::default();
    let wall = block(&mut shapes, [-4.0, 10.0, -4.0], [4.0, 12.0, 0.0]);
    let bar = block(&mut shapes, [-1.0, 0.0, -4.5], [1.0, 1.0, 4.5]);
    let [with, without] = [true, false].map(|edges| pictured(&shapes, &[&wall, &bar], edges));
    let changed =
        |column| (45..55).filter(|&row| dot(&with, column, row) != dot(&without, column, row)).collect::<Vec<_>>();
    assert_eq!([20, 50, 80].map(changed), [vec![49, 50], vec![], vec![49, 50]]);
}

/// The triangles of a round wall are no faces: a tube has the lines of its two rims only.
#[test]
fn a_tube_has_no_lines_along_it() {
    let mut shapes = Shapes::default();
    let [bottom, top] = [-3.0, 3.0].map(|z| feature::End { centre: Vec3::new(0.0, 0.0, z), radius: 3.0 });
    let tube = feature::cone(&mut shapes, bottom, top).unwrap();
    let [with, without] = [true, false].map(|edges| pictured(&shapes, &[&tube], edges));
    let is_other = |&row: &usize| (0..100).any(|column| dot(&with, column, row) != dot(&without, column, row));
    assert_eq!((0..100).filter(is_other).collect::<Vec<_>>(), [19, 20, 79, 80]);
}

/// A tube with the radius 3 and the height 6 whose triangles are planes, each a face of its own: 40 around, and `rows`
/// from the bottom to the top.
fn tube_of_planes(shapes: &mut Shapes, rows: u32) -> Body {
    let around = 40;
    let mut points = vec![Vec3::new(0.0, 0.0, -3.0), Vec3::new(0.0, 0.0, 3.0)];
    for row in 0..=rows {
        for step in 0..around {
            let (y, x) = (f64::from(step) * TAU / f64::from(around)).sin_cos();
            points.push(Vec3::new(3.0 * x, 3.0 * y, 6.0 * f64::from(row) / f64::from(rows) - 3.0));
        }
    }
    let at = |row: u32, step: u32| 2 + row * around + step % around;
    let mut triangles = Vec::new();
    for step in 0..around {
        triangles.push([0, at(0, step + 1), at(0, step)]);
        triangles.push([1, at(rows, step), at(rows, step + 1)]);
        for row in 0..rows {
            triangles.push([at(row, step), at(row, step + 1), at(row + 1, step + 1)]);
            triangles.push([at(row, step), at(row + 1, step + 1), at(row + 1, step)]);
        }
    }
    let first = shapes.surfaces.len() as u32;
    for t in &triangles {
        let [a, b, c] = t.map(|corner| points[corner as usize]);
        let x = (b - a).unit().unwrap();
        let z = x.cross(c - a).unit().unwrap();
        shapes.surfaces.push(Surface::Plane { frame: Frame { origin: a, x, y: z.cross(x), z } });
    }
    let surfaces = (first..).take(triangles.len()).collect();
    let mesh = Mesh { points, triangles, surfaces };
    mesh.check().unwrap();
    Body { mesh, solid: true }
}

/// Thousands of small planes are a skin and not faces: only the two rims have a line, as on the round tube.
#[test]
fn a_net_of_small_planes_has_lines_at_its_corners_only() {
    let rows_with_a_line = |shapes: &Shapes, tube: &Body| {
        let [with, without] = [true, false].map(|edges| pictured(shapes, &[tube], edges));
        let is_other = |row: &usize| (0..100).any(|column| dot(&with, column, *row) != dot(&without, column, *row));
        (0..100).filter(is_other).collect::<Vec<_>>()
    };
    let mut shapes = Shapes::default();
    // 40 · 2 · 37 + 80 = 3,040 triangles
    let fine = tube_of_planes(&mut shapes, 37);
    assert_eq!(rows_with_a_line(&shapes, &fine), [19, 20, 79, 80]);
    // With few of them each one is a face, and its line is drawn.
    let coarse = tube_of_planes(&mut shapes, 6);
    assert!(Net::new(&shapes, &coarse.mesh).is_none());
    assert!(rows_with_a_line(&shapes, &coarse).len() >= 62);
}

/// The light goes around the tube as if it were round, and stops at its rims.
#[test]
fn a_net_faces_as_its_skin_does() {
    let mut shapes = Shapes::default();
    let mesh = tube_of_planes(&mut shapes, 37).mesh;
    let corners = Net::new(&shapes, &mesh).unwrap().corners();
    assert_eq!(corners.len(), mesh.triangles.len());
    for (triangle, corners) in mesh.triangles.iter().zip(corners) {
        let (is_end, corners) = (triangle.iter().any(|&point| point < 2), corners.unwrap());
        for (point, own) in triangle.iter().zip(corners) {
            let p = mesh.points[*point as usize];
            let [out, end] = [Vec3::new(p.x, p.y, 0.0) / 3.0, Vec3::new(0.0, 0.0, p.z / 3.0)];
            let right = if is_end { end } else { out };
            assert!((own - right).length() < 1e-9, "{own:?} at {p:?}");
        }
    }
}

/// The lines that a net bends at by more than 40 degrees after one point of the tube moved out by `far`: how many there
/// are beside the 80 of the rims, and how many of those are drawn.
fn bends_around_a_point(far: f64) -> [usize; 2] {
    let mut shapes = Shapes::default();
    let mut mesh = tube_of_planes(&mut shapes, 37).mesh;
    let moved = 2 + 18 * 40;
    mesh.points[moved as usize].x += far;
    let around: Vec<usize> = (0..mesh.triangles.len()).filter(|&at| mesh.triangles[at].contains(&moved)).collect();
    for at in around {
        let [a, b, c] = mesh.triangles[at].map(|corner| mesh.points[corner as usize]);
        let x = (b - a).unit().unwrap();
        let z = x.cross(c - a).unit().unwrap();
        shapes.surfaces[mesh.surfaces[at] as usize] =
            Surface::Plane { frame: Frame { origin: a, x, y: z.cross(x), z } };
    }
    let net = Net::new(&shapes, &mesh).unwrap();
    let normal = |at: usize| match &shapes.surfaces[mesh.surfaces[at] as usize] {
        Surface::Plane { frame } => frame.z,
        _ => unreachable!(),
    };
    let (mut rims, mut bends, mut drawn) = (0, 0, 0);
    for one in 0..mesh.triangles.len() {
        for other in 0..one {
            let common = mesh.triangles[one].iter().filter(|corner| mesh.triangles[other].contains(corner)).count();
            if common < 2 || normal(one).dot(normal(other)) > 0.766 {
                continue;
            }
            let is_drawn = !net.hides([one as u32, other as u32]);
            if [one, other].iter().any(|&at| mesh.triangles[at].iter().any(|&corner| corner < 2)) {
                assert!(is_drawn, "{one} and {other}");
                rims += 1;
            } else {
                bends += 1;
                drawn += usize::from(is_drawn);
            }
        }
    }
    assert_eq!(rims, 2 * 40);
    [bends, drawn]
}

/// A net that bends at two lines only has no corner there. A point that stands out further has eight lines around it.
#[test]
fn a_bend_that_ends_at_once_has_no_line() {
    assert_eq!(bends_around_a_point(0.13), [2, 0]);
    assert_eq!(bends_around_a_point(0.2), [8, 8]);
}
