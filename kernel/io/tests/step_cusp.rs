// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faces whose border leaves a corner along the line that a seam would take there: the line only touches the border, so
//! the seam has to go between the corners. A ball and a ring, each joined to a rod and cut in half through both.

use body::{Body, Shapes, cut, join, measure};
use feature::{Axis, End, cone, sphere, torus};
use io::step;
use io::{Item, Part, Scene};
use num::Vec3;

fn rod(shapes: &mut Shapes, from: Vec3, to: Vec3, radius: f64) -> Body {
    cone(shapes, End { centre: from, radius }, End { centre: to, radius }).unwrap()
}

fn check(name: &str, shapes: &Shapes, body: &Body) {
    let items = vec![Item { name, part: 0, place: None }];
    let parts = vec![Part { name, body, look: None, faces: Vec::new() }];
    let scene = Scene { name, program: "test", shapes, looks: Vec::new(), parts, items };
    let made = step::model(&scene).unwrap();
    assert!(made.notes.is_empty(), "{name}: {:?}", made.notes);
    // For another program to look at: OpenCascade 7.8.1 reads these with the volume and area of our bodies
    if let Ok(folder) = std::env::var("STEP_WRITTEN") {
        let bytes = step::write(&made.model, &step::Header::default()).unwrap();
        std::fs::write(format!("{folder}/{name}.step"), bytes).unwrap();
        let m = measure(shapes, body).unwrap();
        std::fs::write(format!("{folder}/{name}.txt"), format!("{} {}", m.volume, m.area)).unwrap();
    }
}

#[test]
fn a_ball_on_a_collar_halved() {
    let mut shapes = Shapes::default();
    let collar = rod(&mut shapes, Vec3::X * 12.0, Vec3::X * 17.0, 12.0);
    let ball = sphere(&mut shapes, Vec3::X * 27.0, 12.0).unwrap();
    let pawn = join(&shapes, &[&collar, &ball]).unwrap();
    let above = rod(&mut shapes, Vec3::X * 27.0, Vec3::new(27.0, 0.0, 40.0), 40.0);
    let half = cut(&shapes, &pawn, &[&above]).unwrap();
    check("ball_on_a_collar", &shapes, &half);
}

#[test]
fn a_ring_on_a_rod_halved() {
    let mut shapes = Shapes::default();
    let tube = rod(&mut shapes, Vec3::X * -18.0, Vec3::X * 60.0, 31.0);
    let axis = Axis { origin: Vec3::X * -35.0, direction: Vec3::Y };
    let eye = torus(&mut shapes, &axis, 16.0, 7.0).unwrap();
    let whole = join(&shapes, &[&tube, &eye]).unwrap();
    let front = rod(&mut shapes, Vec3::Y * -200.0, Vec3::ZERO, 150.0);
    let half = cut(&shapes, &whole, &[&front]).unwrap();
    check("ring_on_a_rod", &shapes, &half);
}
