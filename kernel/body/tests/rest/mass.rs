// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Moments and main axes of inertia: the cases of `cases/judged/validate-rest-mass.txt`, and formulas.

use crate::{judged, ours};
use body::measure::{exact_inertia, inertia};
use body::{Body, Mesh, Shapes};
use feature::{Axis, End, cone, cuboid, moved, sphere, torus, turn};
use geom::{Frame, Surface};
use num::{Matrix, Result, Vec3};
use std::f64::consts::PI;

fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0], p[1], p[2])
}

/// The body of a case where it is made, before it is turned by `angle` degrees about `axis` and moved by `at`.
fn solid(shapes: &mut Shapes, case: &judged::Case) -> Result<Body> {
    let z = |r: f64, at: f64| End { centre: Vec3::Z * at, radius: r };
    let boxed = |shapes: &mut Shapes, at: Vec3, size: Vec3| {
        cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
    };
    Ok(match case.name.split('_').next().unwrap_or_default() {
        "box" | "plate" | "cube" | "square" => boxed(shapes, Vec3::ZERO, v(case.three("size")))?,
        "cylinder" => {
            let (r, h) = (case.number("r"), case.number("h"));
            cone(shapes, z(r, 0.0), z(r, h))?
        }
        "cone" => {
            let (r, s, h) = (case.number("r"), case.number("s"), case.number("h"));
            cone(shapes, z(r, 0.0), z(s, h))?
        }
        "ball" => sphere(shapes, Vec3::ZERO, case.number("r"))?,
        "ring" => {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            torus(shapes, &axis, case.number("major"), case.number("minor"))?
        }
        "tube" => {
            let (r, s, h) = (case.number("r"), case.number("s"), case.number("h"));
            let outer = cone(shapes, z(r, 0.0), z(r, h))?;
            let inner = cone(shapes, z(s, -1.0), z(s, h + 1.0))?;
            body::cut(shapes, &outer, &[&inner])?
        }
        "drilled" => {
            let (size, hole, r) = (case.three("size"), case.two("hole"), case.number("r"));
            let plate = boxed(shapes, Vec3::ZERO, v(size))?;
            let at = Vec3::new(hole[0], hole[1], 0.0);
            let bar = |h: f64| End { centre: at + Vec3::Z * h, radius: r };
            let pin = cone(shapes, bar(-1.0), bar(size[2] + 1.0))?;
            body::cut(shapes, &plate, &[&pin])?
        }
        "cavity" => {
            let (size, room, shift) = (v(case.three("size")), v(case.three("room")), v(case.three("shift")));
            let outer = boxed(shapes, Vec3::ZERO, size)?;
            let inner = boxed(shapes, size / 2.0 + shift - room / 2.0, room)?;
            body::cut(shapes, &outer, &[&inner])?
        }
        "tetrahedron" => tetrahedron(shapes, case.rows("corners").iter().map(|row| v([row[0], row[1], row[2]]))),
        other => panic!("no body for {other}"),
    })
}

/// The body on four corners, the first three counter-clockwise seen from the fourth.
fn tetrahedron(shapes: &mut Shapes, corners: impl Iterator<Item = Vec3>) -> Body {
    let points: Vec<Vec3> = corners.collect();
    let triangles = vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
    let surfaces = triangles
        .iter()
        .map(|t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let normal = (b - a).cross(c - a);
            shapes.number(Surface::Plane { frame: Frame::around(a, normal).expect("a flat triangle") })
        })
        .collect();
    Body { mesh: Mesh { points, triangles, surfaces }, solid: true }
}

/// The turn and move of a case, as a matrix.
fn place(case: &judged::Case) -> Result<Matrix> {
    let axis = Axis { origin: Vec3::ZERO, direction: v(case.three("axis")).unit().expect("an axis") };
    let turned = turn(&axis, case.number("angle").to_radians())?;
    Ok(turned.then(&Matrix { origin: v(case.three("at")), ..Matrix::IDENTITY }))
}

fn made(case: &judged::Case) -> Result<(Shapes, Body)> {
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, case)?;
    let body = moved(&mut shapes, &body, &place(case)?)?;
    Ok((shapes, body))
}

#[test]
fn moments_of_the_judged_bodies() {
    judged::compare("validate-rest-mass", |case| -> Result<judged::Ours> {
        let (shapes, body) = made(case)?;
        let mut found = ours::body(&shapes, &body)?;
        // In place of the judges' own division of the facets: what the kernel says.
        let i = exact_inertia(&shapes, &body)?;
        found.values.retain(|(name, _)| name != "inertia");
        found.values.push(("inertia".into(), vec![i.xx, i.yy, i.zz, i.xy, i.yz, i.zx]));
        Ok(found)
    });
}

/// The main moments by the formulas of the round bodies, smallest first, and the main axis of the largest or of the
/// smallest one where it is a single one.
fn main_moments(case: &judged::Case) -> Option<(Vec<f64>, Option<(usize, Vec3)>)> {
    let cylinder = |r: f64, h: f64| {
        let mass = PI * r * r * h;
        [mass * (3.0 * r * r + h * h) / 12.0, mass * r * r / 2.0]
    };
    let (mut moments, axis): (Vec<f64>, Option<Vec3>) = match case.name.split('_').next().unwrap_or_default() {
        "box" | "plate" | "cube" | "square" => {
            let [a, b, c] = case.three("size");
            let m = a * b * c / 12.0;
            let all = vec![m * (b * b + c * c), m * (c * c + a * a), m * (a * a + b * b)];
            let axis = (a != b && b != c && a != c).then_some([Vec3::X, Vec3::Y, Vec3::Z][0]);
            (all, axis.filter(|_| case.name == "box_tilted" || case.name == "box"))
        }
        "cylinder" => {
            let [side, axial] = cylinder(case.number("r"), case.number("h"));
            (vec![side, side, axial], Some(Vec3::Z))
        }
        "ball" => {
            let r = case.number("r");
            (vec![8.0 * PI * r.powi(5) / 15.0; 3], None)
        }
        "ring" => {
            let (big, small) = (case.number("major"), case.number("minor"));
            let mass = 2.0 * PI * PI * big * small * small;
            let side = mass * (big * big / 2.0 + 5.0 * small * small / 8.0);
            (vec![side, side, mass * (big * big + 3.0 * small * small / 4.0)], Some(Vec3::Z))
        }
        "tube" => {
            let (r, s, h) = (case.number("r"), case.number("s"), case.number("h"));
            let (one, two) = (cylinder(r, h), cylinder(s, h));
            (vec![one[0] - two[0], one[0] - two[0], one[1] - two[1]], Some(Vec3::Z))
        }
        _ => return None,
    };
    let single = axis.map(|axis| (moments.clone(), axis));
    moments.sort_by(f64::total_cmp);
    let single = single.and_then(|(unsorted, axis)| {
        let value = if axis == Vec3::X { unsorted[0] } else { unsorted[2] };
        let at = moments.iter().position(|&m| m == value)?;
        Some((at, axis))
    });
    Some((moments, single))
}

#[test]
fn main_axes_and_moments() {
    let mut checked = 0;
    for case in judged::cases("validate-rest-mass") {
        let Some((wanted, single)) = main_moments(&case) else { continue };
        let (shapes, body) = made(&case).unwrap();
        let tensor = exact_inertia(&shapes, &body).unwrap();
        let axes = tensor.main_axes();
        let size = wanted[2];
        for (i, &(moment, axis)) in axes.iter().enumerate() {
            assert!((moment - wanted[i]).abs() <= 1e-5 * size, "{}: moment {i} {moment}, not {}", case.name, wanted[i]);
            // Each axis is one of the tensor: it only stretches along it.
            let along = Vec3::new(
                tensor.xx * axis.x + tensor.xy * axis.y + tensor.zx * axis.z,
                tensor.xy * axis.x + tensor.yy * axis.y + tensor.yz * axis.z,
                tensor.zx * axis.x + tensor.yz * axis.y + tensor.zz * axis.z,
            );
            assert!((along - axis * moment).length() <= 1e-9 * size, "{}: axis {i}", case.name);
            assert!((axis.length() - 1.0).abs() < 1e-12, "{}", case.name);
        }
        assert!((axes[0].1.cross(axes[1].1).dot(axes[2].1) - 1.0).abs() < 1e-12, "{}: not right-handed", case.name);
        if let Some((at, own)) = single {
            let turned = place(&case).unwrap().vector(own);
            assert!(axes[at].1.cross(turned).length() < 1e-5, "{}: {:?} instead of {turned:?}", case.name, axes[at].1);
        }
        checked += 1;
    }
    assert!(checked >= 12, "{checked}");
}

#[test]
fn facets_and_exact_surfaces_agree_on_flat_bodies_only() {
    for case in judged::cases("validate-rest-mass") {
        let (shapes, body) = made(&case).unwrap();
        let (facets, exact) = (inertia(&body).unwrap(), exact_inertia(&shapes, &body).unwrap());
        let size = exact.xx.max(exact.yy).max(exact.zz);
        let apart = [facets.xx - exact.xx, facets.yy - exact.yy, facets.zz - exact.zz];
        let apart = apart.iter().fold(0.0f64, |a, x| a.max(x.abs())) / size;
        let flat = shapes.surfaces.iter().all(|s| matches!(s, Surface::Plane { .. }));
        if flat {
            assert!(apart < 1e-12, "{}: {apart:e}", case.name);
        } else {
            // The facets cut off the round walls, by the more the smaller the body is.
            assert!(apart > 1e-6 && apart < 2e-2, "{}: {apart:e}", case.name);
        }
    }
}

#[test]
fn no_mass_without_a_volume() {
    let mut shapes = Shapes::default();
    let body = cuboid(&mut shapes, &Frame::WORLD, Vec3::new(1.0, 2.0, 3.0)).unwrap();
    let mut open = body.clone();
    open.solid = false;
    assert!(exact_inertia(&shapes, &open).unwrap_err().text.contains("surface body"));
    open.solid = true;
    open.mesh.triangles.pop();
    open.mesh.surfaces.pop();
    assert!(exact_inertia(&shapes, &open).is_err());
    assert!(exact_inertia(&Shapes::default(), &body).is_err());
}
