// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A point on a face: the cases of `cases/judged/validate-rest-inside.txt`, and points that the kernel picks itself.

use crate::judged;
use body::measure::{Patch, Place, Thing, Tree, exact_place, point_on_face};
use body::{Body, Shapes, Topology, topology};
use feature::{Axis, End, cone, cuboid, sphere, torus};
use geom::Frame;
use num::{Result, Vec3};

fn v(row: &[f64]) -> Vec3 {
    Vec3::new(row[0], row[1], row[2])
}

pub fn solid(shapes: &mut Shapes, case: &judged::Case) -> Result<Body> {
    let cube = |shapes: &mut Shapes, at: Vec3, size: Vec3| {
        cuboid(shapes, &Frame { origin: at + size / 2.0, ..Frame::WORLD }, size)
    };
    let bar = |shapes: &mut Shapes, from: Vec3, to: Vec3, r: f64| {
        cone(shapes, End { centre: from, radius: r }, End { centre: to, radius: r })
    };
    Ok(match case.name.as_str() {
        "plate" => {
            let size = v(&case.three("size"));
            let mut knives = Vec::new();
            for hole in case.rows("holes") {
                let at = Vec3::new(hole[0], hole[1], 0.0);
                knives.push(bar(shapes, at - Vec3::Z * size.z, at + Vec3::Z * (2.0 * size.z), hole[2])?);
            }
            let [x, y, w, h] = case.list("slot")[..] else { panic!("a slot is four numbers") };
            knives.push(cube(shapes, Vec3::new(x, y, -size.z), Vec3::new(w, h, 3.0 * size.z))?);
            let plate = cube(shapes, Vec3::ZERO, size)?;
            body::cut(shapes, &plate, &knives.iter().collect::<Vec<_>>())?
        }
        "pin" => {
            let (r, h) = (case.number("r"), case.number("h"));
            let (a, za, b, zb) = (case.number("a"), case.number("za"), case.number("b"), case.number("zb"));
            let (middle, upper) = (Vec3::Z * za, Vec3::Z * zb);
            let one = bar(shapes, middle - Vec3::X * (2.0 * r), middle + Vec3::X * (2.0 * r), a)?;
            let two = bar(shapes, upper - Vec3::Y * (2.0 * r), upper + Vec3::Y * (2.0 * r), b)?;
            let post = bar(shapes, Vec3::ZERO, Vec3::Z * h, r)?;
            body::cut(shapes, &post, &[&one, &two])?
        }
        "dome" => {
            let (r, cut) = (case.number("r"), case.number("cut"));
            let ball = sphere(shapes, Vec3::ZERO, r)?;
            let above = cube(shapes, Vec3::new(-1.5 * r, -1.5 * r, cut), Vec3::new(3.0 * r, 3.0 * r, 3.0 * r))?;
            body::common(shapes, &[&ball, &above])?
        }
        "horseshoe" => {
            let axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
            let ring = torus(shapes, &axis, case.number("major"), case.number("minor"))?;
            let half = cube(shapes, Vec3::new(-20.0, 0.0, -5.0), Vec3::new(40.0, 20.0, 10.0))?;
            body::common(shapes, &[&ring, &half])?
        }
        "cone" => {
            let (r, s, h) = (case.number("r"), case.number("s"), case.number("h"));
            let (a, z) = (case.number("a"), case.number("z"));
            let body = cone(shapes, End { centre: Vec3::ZERO, radius: r }, End { centre: Vec3::Z * h, radius: s })?;
            let pin = bar(shapes, Vec3::Z * z, Vec3::Z * z + Vec3::X * (2.0 * r), a)?;
            body::cut(shapes, &body, &[&pin])?
        }
        other => panic!("no body for {other}"),
    })
}

/// The face that holds the point, among all of them.
fn face_of<'a>(shapes: &'a Shapes, body: &'a Body, parts: &'a Topology, p: Vec3) -> Patch<'a> {
    let holds = |face: usize| {
        let patch = Patch::new(shapes, &body.mesh, parts, face).unwrap();
        let foot = patch.surface().nearest(p);
        (foot.distance.abs() < 1e-6 && patch.has(foot.u, foot.v)).then_some(patch)
    };
    (0..parts.faces.len()).find_map(holds).expect("a face at this place")
}

#[test]
fn points_of_faces_and_of_the_skin() {
    judged::compare("validate-rest-inside", |case| -> Result<judged::Ours> {
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, case)?;
        let parts = topology(&shapes, &body)?;
        let face = face_of(&shapes, &body, &parts, v(&case.three("on")));
        let has = case.rows("points").into_iter().map(|row| {
            let foot = face.surface().nearest(v(&row));
            f64::from(u8::from(face.has(foot.u, foot.v)))
        });
        let mut values = vec![("face".to_string(), has.collect())];
        let tree = Tree::new(&body.mesh)?;
        let thing = Thing::Body { shapes: &shapes, mesh: &body.mesh, topology: &parts, tree: &tree };
        let mut places = Vec::new();
        for row in case.rows("asked") {
            places.push(match exact_place(&thing, v(&row), 0.0)? {
                Some(Place::Outside) => 0.0,
                Some(Place::On) => 1.0,
                Some(Place::Inside) => 2.0,
                None => -1.0,
            });
        }
        values.push(("places".to_string(), places));
        Ok(judged::Ours { values, ..judged::Ours::default() })
    });
}

#[test]
fn a_picked_point_lies_on_its_face_and_not_in_a_hole() {
    for case in judged::cases("validate-rest-inside") {
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, &case).unwrap();
        let parts = topology(&shapes, &body).unwrap();
        let tree = Tree::new(&body.mesh).unwrap();
        let thing = Thing::Body { shapes: &shapes, mesh: &body.mesh, topology: &parts, tree: &tree };
        for face in 0..parts.faces.len() {
            let p = point_on_face(&shapes, &body.mesh, &parts, face).unwrap();
            let patch = Patch::new(&shapes, &body.mesh, &parts, face).unwrap();
            let foot = patch.surface().nearest(p);
            assert!(foot.distance.abs() <= 1e-6, "{} face {face}: {} mm off", case.name, foot.distance);
            assert!(patch.has(foot.u, foot.v), "{} face {face}", case.name);
            assert_eq!(exact_place(&thing, p, 0.0).unwrap(), Some(Place::On), "{} face {face}", case.name);
        }
        // Across a turn and more: the same place has the same answer.
        let face = face_of(&shapes, &body, &parts, v(&case.three("on")));
        if !matches!(face.surface(), geom::Surface::Plane { .. }) {
            for row in case.rows("points") {
                let foot = face.surface().nearest(v(&row));
                let turned = face.has(foot.u + std::f64::consts::TAU, foot.v);
                assert_eq!(turned, face.has(foot.u - std::f64::consts::TAU, foot.v), "{}", case.name);
                assert_eq!(turned, face.has(foot.u, foot.v), "{} at {row:?}", case.name);
            }
        }
    }
}
