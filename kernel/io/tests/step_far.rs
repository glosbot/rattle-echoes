// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies of every kind of surface far from the origin, turned, written and read again. What is said of the file and what
//! comes back must be the same as beside the origin.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
#[allow(dead_code)]
mod placed;

use body::{Shapes, faces, measure, topology};
use io::step;
use io::{Item, Part, Scene};
use num::{Matrix, Vec3};

const FILES: [&str; 15] = [
    "parts_of_round",
    "cross_drilled",
    "cut_cylinder",
    "plate_with_holes",
    "extrusion_spline",
    "extrusion_rational",
    "revolution_part",
    "revolution_spline",
    "revolution_torus_and_sphere",
    "bezier_surfaces",
    "nurbs_bodies",
    "trace_swept",
    "trace_holes",
    "tips_lemon_window",
    "tips_ball_window",
];

/// Turned by an uneven angle about a slanted axis, and moved.
fn far(to: Vec3) -> Matrix {
    let axis = Vec3::new(1.0, 2.0, 0.7).unit().unwrap();
    let mut turned = feature::turn(&feature::Axis { origin: Vec3::ZERO, direction: axis }, 0.7).unwrap();
    turned.origin = to;
    turned
}

#[test]
fn far_bodies_are_read_as_they_were_written() {
    let mut wrong = Vec::new();
    for file in FILES {
        for (number, exact) in placed::bodies(&placed::read(file, false).unwrap()).unwrap().iter().enumerate() {
            let mut shapes = Shapes::default();
            let near = faces::body(&mut shapes, exact).unwrap_or_else(|error| panic!("{file} {number}: {error}"));
            let mut notes_near = Vec::new();
            for (at, to) in
                [Vec3::ZERO, Vec3::new(530.0, -530.0, 40.0), Vec3::new(-9000.0, 200.0, 4000.0)].iter().enumerate()
            {
                let name = format!("{file} {number}, at {} {} {}", to.x, to.y, to.z);
                let body = feature::moved(&mut shapes, &near, &far(*to)).unwrap();
                let items = vec![Item { name: "far", part: 0, place: None }];
                let parts = vec![Part { name: "far", body: &body, look: None, faces: Vec::new() }];
                let scene = Scene { name: "far", program: "test", shapes: &shapes, looks: Vec::new(), parts, items };
                let made = step::model(&scene).unwrap();
                // The places in the text move along with the body
                let words = |note: &String| {
                    note.split_whitespace().filter(|w| !w.contains(char::is_numeric)).collect::<Vec<_>>().join(" ")
                };
                let notes: Vec<String> = made.notes.iter().map(words).collect();
                if at == 0 {
                    notes_near = notes;
                } else if notes != notes_near {
                    wrong.push(format!("{name}: {:?}, beside the origin {notes_near:?}", made.notes));
                }
                let bytes = step::write(&made.model, &step::Header::default()).unwrap();
                let back = step::read(&bytes).unwrap();
                let mut again = Shapes::default();
                let read = match faces::body(&mut again, &back.model.products[0].bodies[0]) {
                    Ok(read) => read,
                    Err(error) => {
                        wrong.push(format!("{name}: {error}"));
                        continue;
                    }
                };
                let (one, two) = (measure(&shapes, &body).unwrap(), measure(&again, &read).unwrap());
                let off = |a: f64, b: f64| (a - b).abs() / a.abs().max(1e-9);
                if off(one.volume, two.volume) > 1e-6 || off(one.area, two.area) > 1e-6 {
                    wrong.push(format!("{name}: {} {} is read as {} {}", one.volume, one.area, two.volume, two.area));
                }
                let count = |shapes: &Shapes, body| {
                    topology(shapes, body).map(|t| [t.faces.len(), t.edges.len(), t.corners.len()])
                };
                if count(&shapes, &body).unwrap() != count(&again, &read).unwrap() {
                    wrong.push(format!(
                        "{name}: {:?} faces, edges, corners become {:?}",
                        count(&shapes, &body),
                        count(&again, &read)
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} are wrong:\n{}", wrong.len(), wrong.join("\n"));
}

/// A face whose short edges run back and forth on their sphere and cross themselves: OpenCascade's fillet has made them.
/// It ends in an error that names the face, not in a body.
#[test]
fn a_face_whose_border_crosses_itself_is_refused() {
    let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/step/trial_sphere_face.step")).unwrap();
    let step = step::read(&data).unwrap();
    let error = faces::body(&mut Shapes::default(), &step.model.products[0].bodies[0]).unwrap_err();
    assert!(error.text.contains("face 0, on a sphere: its borders cross each other"), "{error}");
}
