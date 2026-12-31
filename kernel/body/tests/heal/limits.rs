// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! How far a repair may go, very large and very small bodies, and places far away.

use crate::good::*;
use crate::harm::{apart, shift};
use body::exact::Body;
use body::heal::{Kind, Limits, heal, look};
use body::{Shapes, measure};
use num::{Matrix, Vec3};

pub fn moved(body: &Body, place: &Matrix) -> Body {
    let mut body = body.clone();
    body.corners.iter_mut().for_each(|p| *p = place.point(*p));
    body.edges.iter_mut().for_each(|edge| edge.curve = edge.curve.moved(place).unwrap());
    body.faces.iter_mut().for_each(|face| face.surface = face.surface.moved(place).unwrap());
    body
}

/// The numbers of MIL-STD-31000A, appendix C.
#[test]
fn the_limits_of_the_car_industry() {
    let limits = Limits::car_industry(0.05);
    assert_eq!([limits.gap, limits.edge, limits.width, limits.near], [0.01; 4]);
    assert!((limits.kink.to_degrees() - 2.0).abs() < 1e-12);
    assert_eq!(limits.reach, 0.05);
}

/// A face stands off by 0.03 mm. With a reach of 0.02 mm it stays there, and the answer says how far it is.
#[test]
fn a_gap_wider_than_the_reach() {
    let good = block();
    let mut broken = apart(&good);
    let top = facing(&good, Vec3::Z);
    shift(&mut broken, top, v(0.0, 0.0, 0.03));
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken, &limits(0.02)).unwrap();
    assert!(healed.moved() <= 0.02, "{}", healed.moved());
    assert!(!healed.left.is_empty());
    let free = healed.left.iter().filter(|f| f.kind == Kind::Free).count();
    let apart = healed.left.iter().find(|f| f.kind == Kind::Apart).unwrap();
    assert!((apart.size - 0.03).abs() < 1e-9, "{apart}");
    assert_eq!(free, 8, "{:?}", healed.left);
    assert!(healed.solids().is_err());
    let healed = back("block", &broken, &good, 0.04);
    assert!((healed.moved() - 0.03).abs() < 1e-9, "{}", healed.moved());
}

/// The surface itself of one face lies 0.03 mm too high: its neighbours go on to it, and the body is higher by that.
#[test]
fn a_surface_beside_its_place() {
    let good = block();
    let mut broken = apart(&good);
    let top = facing(&good, Vec3::Z);
    let up = Matrix { origin: v(0.0, 0.0, 0.03), ..Matrix::IDENTITY };
    broken.faces[top].surface = broken.faces[top].surface.moved(&up).unwrap();
    let mut shapes = Shapes::default();
    let healed = heal(&mut shapes, &broken, &limits(0.05)).unwrap();
    assert!(healed.left.is_empty(), "{:?}", healed.left);
    let volume = measure(&shapes, &healed.parts[0].body).unwrap().volume;
    assert!((volume - 600.0 * 40.03).abs() < 1e-6, "{volume}");
}

/// Ten metres from the origin and turned, with outlines beside their places.
#[test]
fn far_away() {
    for (name, good) in [("block", block()), ("bracket", bracket()), ("pin", pin())] {
        let (s, c) = 0.7f64.sin_cos();
        let place = Matrix { x: v(c, s, 0.0), y: v(-s, c, 0.0), z: Vec3::Z, origin: v(7000.0, -6000.0, 4000.0) };
        let good = moved(&good, &place);
        let mut broken = apart(&good);
        for face in 0..broken.faces.len() {
            shift(&mut broken, face, v(0.01, -0.02, 0.015) * if face % 2 == 0 { 1.0 } else { -1.0 });
        }
        back_near(name, &broken, &good, 0.1, 1e-7);
    }
}

/// A hole of 0.2 mm in a plate of two metres.
#[test]
fn tiny_on_huge() {
    let mut shapes = Shapes::default();
    let plate = feature::cuboid(&mut shapes, &geom::Frame::WORLD, v(2000.0, 1000.0, 10.0)).unwrap();
    let end = |z: f64| feature::End { centre: v(300.0, 200.0, z), radius: 0.1 };
    let rod = feature::cone(&mut shapes, end(-20.0), end(20.0)).unwrap();
    let good = faces_of(&shapes, &body::cut(&shapes, &plate, &[&rod]).unwrap());
    let mut broken = apart(&good);
    for face in 0..broken.faces.len() {
        shift(&mut broken, face, v(0.003, -0.002, 0.004) * if face % 2 == 0 { 1.0 } else { -1.0 });
    }
    let healed = back_near("plate", &broken, &good, 0.03, 1e-9);
    let volume = healed.parts[0].faces.edges.len();
    assert_eq!(volume, good.edges.len());
}

/// What was repaired is good, and a second repair changes nothing.
#[test]
fn once_is_enough() {
    for (name, good) in all() {
        let mut broken = apart(&good);
        (0..broken.faces.len()).for_each(|face| shift(&mut broken, face, v(0.01, 0.0, -0.01)));
        let mut shapes = Shapes::default();
        let first = heal(&mut shapes, &broken, &limits(0.1)).unwrap();
        assert!(look(&first.parts[0].faces, &limits(0.1)).unwrap().is_empty());
        let second = heal(&mut shapes, &first.parts[0].faces, &limits(0.1)).unwrap();
        assert!(second.changes.is_empty(), "{name}: {:?}", second.changes);
    }
}
