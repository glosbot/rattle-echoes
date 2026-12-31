// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A thread that is only data beside a body with a smooth wall.

use crate::{close, v};
use body::{Body, Shapes, cut, measure, topology};
use feature::thread::{Finish, Picture, Side, Thread, find, mark, shown};
use feature::{End, cone, cuboid, mirror, moved, turn};
use geom::{Curve, Frame};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::TAU;

fn post(shapes: &mut Shapes, from: f64, to: f64, radius: f64) -> Body {
    let end = |z: f64| End { centre: Vec3::Z * z, radius };
    cone(shapes, end(from), end(to)).unwrap()
}

fn bolt() -> Thread {
    let mut thread = Thread::new(Frame::WORLD, find("M10").unwrap(), Side::Outside, 18.0).unwrap();
    thread.ends[0] = 3.0;
    thread.finish = [Finish::RunOut(3.0), Finish::Through];
    thread
}

#[test]
fn a_pin_keeps_its_wall_and_carries_the_thread() {
    let mut shapes = Shapes::default();
    let pin = post(&mut shapes, 0.0, 18.0, 5.0);
    let thread = bolt();
    let data = mark(&shapes, &pin, &thread, "6g").unwrap();
    assert_eq!(data.shown, shown(&shapes, &pin, &thread, "6g").unwrap());
    assert_eq!(data.wall, [5.0, 5.0]);
    let words = data.words();
    let word = |name: &str| words.iter().find(|(known, _)| *known == name).map(|(_, value)| value.as_str());
    for (name, value) in [
        ("thread", "M10x1.5-6g"),
        ("size", "M10x1.5"),
        ("side", "outside"),
        ("hand", "right"),
        ("class", "6g"),
        ("diameter", "10"),
        ("pitch", "1.5"),
        ("starts", "1"),
        ("lead", "1.5"),
        ("length", "15"),
        ("whole depth", "12"),
        ("begins", "run-out 3"),
        ("ends", "through"),
    ] {
        assert_eq!(word(name), Some(value), "{name}");
    }
    let parts = topology(&shapes, &pin).unwrap();
    let faces = data.faces(&shapes, &pin, &parts).unwrap();
    assert_eq!(faces.len(), 1);
    // A groove for a ring around the pin outside of the thread changes nothing; one in its middle makes two faces of it
    for (height, count) in [(1.0, 1), (10.0, 2)] {
        let (big, small) =
            (post(&mut shapes, height, height + 1.0, 8.0), post(&mut shapes, height - 1.0, height + 2.0, 4.0));
        let ring = cut(&shapes, &big, &[&small]).unwrap();
        let grooved = cut(&shapes, &pin, &[&ring]).unwrap();
        let parts = topology(&shapes, &grooved).unwrap();
        assert_eq!(data.faces(&shapes, &grooved, &parts).unwrap().len(), count, "{height}");
    }
    // Turned down, and a hole of the same width in place of the pin
    let thin = post(&mut shapes, 0.0, 18.0, 4.9);
    let block = cuboid(&mut shapes, &Frame { origin: Vec3::Z * 9.0, ..Frame::WORLD }, v(20.0, 20.0, 18.0)).unwrap();
    let bored = cut(&shapes, &block, &[&pin]).unwrap();
    for body in [&thin, &bored] {
        let parts = topology(&shapes, body).unwrap();
        let gone = data.faces(&shapes, body, &parts).unwrap_err();
        assert!(gone.fault == Fault::Refused && gone.to_string().contains("M10x1.5-6g"), "{gone}");
    }
    assert_eq!(
        mark(&shapes, &thin, &Thread { axis: Frame { origin: Vec3::X, ..Frame::WORLD }, ..thread }, "")
            .unwrap_err()
            .fault,
        Fault::Refused
    );
}

/// The data goes with the body, and a mirror changes the hand.
#[test]
fn it_moves_with_its_body() {
    let mut shapes = Shapes::default();
    let pin = post(&mut shapes, 0.0, 18.0, 5.0);
    let data = mark(&shapes, &pin, &bolt(), "6g").unwrap();
    let axis = feature::Axis { origin: v(3.0, 0.0, 0.0), direction: v(0.6, 0.0, 0.8) };
    let turned = turn(&axis, 1.0).unwrap();
    let mirrored = mirror(&Frame { origin: Vec3::X * 20.0, ..Frame::around(Vec3::ZERO, Vec3::X).unwrap() }).unwrap();
    for (matrix, text) in [(turned, "M10x1.5-6g"), (mirrored, "M10x1.5-6g-LH")] {
        let (there, with) = (moved(&mut shapes, &pin, &matrix).unwrap(), data.moved(&matrix).unwrap());
        let parts = topology(&shapes, &there).unwrap();
        assert_eq!(with.faces(&shapes, &there, &parts).unwrap().len(), 1);
        assert_eq!(with.shown.text, text);
        assert_eq!(with.thread.left, text.ends_with("LH"));
        close(with.shown.ground[1].start_point(), matrix.point(data.shown.ground[1].start_point()), 1e-9);
        // The thread cut now is the moved one
        let other = mark(&shapes, &there, &with.thread, "6g").unwrap();
        assert_eq!(other.shown.text, with.shown.text);
        // Back again
        if text.ends_with("LH") {
            assert_eq!(with.moved(&matrix).unwrap().shown.text, "M10x1.5-6g");
        }
    }
    let double = Matrix { x: Vec3::X * 2.0, y: Vec3::Y * 2.0, z: Vec3::Z * 2.0, origin: Vec3::ZERO };
    assert_eq!(data.moved(&double).unwrap_err().fault, Fault::Refused);
}

#[test]
fn pictures() {
    let mut shapes = Shapes::default();
    let pin = post(&mut shapes, 0.0, 18.0, 5.0);
    let data = mark(&shapes, &pin, &bolt(), "").unwrap();
    let before = measure(&shapes, &pin).unwrap().volume;
    // From 3 to 18 mm in steps of 1.5 mm
    let rings = data.picture(Picture::Rings).unwrap();
    assert_eq!(rings.len(), 11);
    for (k, ring) in (0u32..).zip(&rings) {
        let Curve::Circle { frame, radius } = &ring.curve else { panic!("{ring:?}") };
        close(frame.origin, Vec3::Z * (3.0 + 1.5 * f64::from(k)), 1e-12);
        assert_eq!((*radius, ring.end - ring.start), (5.0, TAU));
    }
    let thin = data.picture(Picture::Thin).unwrap();
    assert_eq!(thin.len(), 4);
    assert!(thin[2..].iter().all(|line| (line.length() - 12.0).abs() < 1e-12));
    close(thin[2].start_point(), thin[0].start_point(), 1e-12);
    // On the cone of a pipe thread the rings grow with the wall
    let size = find("R 1/2").unwrap();
    let thread = Thread::new(Frame::WORLD, size, Side::Outside, 12.0).unwrap();
    let wall = |z: f64| End { centre: Vec3::Z * z, radius: 10.4 + z / 32.0 };
    let pipe = cone(&mut shapes, wall(0.0), wall(12.0)).unwrap();
    let data = mark(&shapes, &pipe, &thread, "").unwrap();
    for ring in data.picture(Picture::Rings).unwrap() {
        let p = ring.start_point();
        assert!((p.x.hypot(p.y) - 10.4 - p.z / 32.0).abs() < 1e-9, "{p:?}");
    }
    assert_eq!(measure(&shapes, &pin).unwrap().volume, before);
}
