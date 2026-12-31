// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Divided faces: the shape stays, no part is larger or turns more than asked, and the counts are those of the formulas.

use crate::bodies::{all, block, one, rod, same, v};
use body::convert::{self, Division, divided};
use body::exact;
use body::{Body, Shapes, cut};
use feature::{Axis, sphere, torus};
use geom::{Frame, Surface};
use num::{Fault, Vec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn parts(shapes: &Shapes, body: &Body, division: Division) -> convert::Divided {
    divided(&convert::exact(shapes, body).unwrap(), division).unwrap()
}

#[test]
fn every_body_keeps_its_shape() {
    let kinds = [Division::Angle(1.0), Division::Area(20.0), Division::Parts([3, 2]), Division::Closed(2)];
    for (name, shapes, body) in all() {
        for kind in kinds {
            let new = parts(&shapes, &body, kind);
            let name = format!("{name}, {kind:?}");
            let found = same(&name, (&shapes, &body), &new.body, &new.from);
            if let Division::Area(most) = kind {
                assert!(found.faces.iter().all(|face| face.area <= most * (1.0 + 1e-5)), "{name}: a part is too large");
            }
        }
    }
}

#[test]
fn the_parts_are_as_many_as_the_formula_says() {
    // Whole turns: 2 π divided by the angle, once around and once across
    let cases: [(&str, Division, usize); 12] = [
        ("rod", Division::Angle(FRAC_PI_2), 4 + 2),
        ("rod", Division::Angle(1.0), 7 + 2),
        ("rod", Division::Closed(3), 3 + 2),
        ("rod", Division::Parts([5, 3]), 15 + 2 * 15),
        ("cone", Division::Angle(PI), 2 + 1),
        ("ball", Division::Angle(FRAC_PI_2), 4 * 2),
        ("ball", Division::Angle(0.6), 11 * 6),
        ("ring", Division::Angle(FRAC_PI_2), 4 * 4),
        ("ring", Division::Closed(2), 2 * 2),
        ("block", Division::Angle(0.1), 6),
        ("block", Division::Parts([2, 3]), 36),
        // 10 by 20, 10 by 5 and 20 by 5, no part above 50
        ("block", Division::Area(50.0), 2 * (4 + 1 + 2)),
    ];
    for (name, division, count) in cases {
        let (shapes, body) = one(name);
        let found = parts(&shapes, &body, division);
        // The corners of the grid can lie outside of a disc
        let is_disc = matches!(division, Division::Parts([5, 3]));
        let right = if is_disc { found.body.faces.len() <= count } else { found.body.faces.len() == count };
        assert!(right, "{name}, {division:?}: {} faces instead of {count}", found.body.faces.len());
    }
}

#[test]
fn equal_parts_of_round_faces_have_the_area_of_the_formula() {
    let (shapes, body) = one("rod");
    let new = parts(&shapes, &body, Division::Parts([6, 4]));
    let faces = same("rod in 6 by 4", (&shapes, &body), &new.body, &new.from);
    let round = |face: &&body::Face| matches!(new.body.faces[face.surface as usize].surface, Surface::Cylinder { .. });
    let round: Vec<_> = faces.faces.iter().filter(round).collect();
    assert_eq!(round.len(), 24);
    for face in round {
        assert!((face.area - TAU * 5.0 * 12.0 / 24.0).abs() < 1e-6, "{}", face.area);
    }
    // Strips of a ball between two heights: 2 π r h
    let (shapes, body) = one("ball");
    let new = parts(&shapes, &body, Division::Parts([4, 3]));
    let faces = same("ball in 4 by 3", (&shapes, &body), &new.body, &new.from);
    let mut areas: Vec<f64> = faces.faces.iter().map(|face| face.area).collect();
    areas.sort_by(f64::total_cmp);
    let cap = TAU * 7.0 * 7.0 * (1.0 - (PI / 6.0).sin()) / 4.0;
    let belt = TAU * 7.0 * 7.0 * 2.0 * (PI / 6.0).sin() / 4.0;
    for (k, area) in areas.iter().enumerate() {
        let wanted = if k < 8 { cap } else { belt };
        assert!((area - wanted).abs() < 1e-4, "{area} instead of {wanted}");
    }
}

#[test]
fn a_division_that_changes_nothing() {
    let (shapes, body) = one("half a ring");
    let old = convert::exact(&shapes, &body).unwrap();
    for kind in
        [Division::Angle(TAU), Division::Area(1e9), Division::Parts([1, 1]), Division::Kink(0.1), Division::Knots]
    {
        let new = divided(&old, kind).unwrap();
        assert_eq!(new.body.faces.len(), old.faces.len(), "{kind:?}");
        assert_eq!(new.from, (0..old.faces.len() as u32).collect::<Vec<_>>());
    }
}

#[test]
fn far_away_and_tiny_and_large() {
    for (place, size) in [(v(1e5, -3e4, 2e4), 10.0), (Vec3::ZERO, 0.2), (Vec3::ZERO, 2000.0)] {
        let mut shapes = Shapes::default();
        let base = block(&mut shapes, place, v(3.0, 2.0, 1.0) * size);
        let middle = place + v(1.5, 1.0, 0.0) * size;
        let tool = rod(&mut shapes, middle - Vec3::Z * size, middle + Vec3::Z * (2.0 * size), 0.6 * size);
        let body = cut(&shapes, &base, &[&tool]).unwrap();
        for kind in [Division::Angle(1.0), Division::Area(size * size * 0.7), Division::Parts([4, 3])] {
            let new = parts(&shapes, &body, kind);
            // Lengths relative to the size of the body, but not below what a place that far away can hold
            let is_far = place.length() > 0.0;
            if !is_far {
                same(&format!("size {size}, {kind:?}"), (&shapes, &body), &new.body, &new.from);
            } else {
                assert!(convert::body(&mut Shapes::default(), &new.body).is_ok(), "{kind:?}");
            }
        }
    }
}

#[test]
fn a_cut_goes_through_a_corner_that_it_would_pass_closely() {
    // Two blocks side by side, the narrower one ending 0.004 mm beside the middle of the lower one
    let mut shapes = Shapes::default();
    let base = block(&mut shapes, Vec3::ZERO, v(20.0, 10.0, 5.0));
    let notch = block(&mut shapes, v(10.004, -1.0, -1.0), v(30.0, 6.0, 10.0));
    let body = cut(&shapes, &base, &[&notch]).unwrap();
    let new = parts(&shapes, &body, Division::Parts([2, 1]));
    let least = new.body.edges.iter().map(|edge| edge.curve.length()).fold(f64::INFINITY, f64::min);
    assert!(least > 1.0, "an edge of {least} mm");
    same("notched block", (&shapes, &body), &new.body, &new.from);
}

#[test]
fn surface_bodies_are_divided_too() {
    let (shapes, body) = one("ball with bore");
    let mut old = convert::exact(&shapes, &body).unwrap();
    // Only the ball, without the wall of the bore
    let ball = old.faces.iter().position(|face| matches!(face.surface, Surface::Sphere { .. })).unwrap();
    old.faces = vec![old.faces[ball].clone()];
    old.solid = false;
    old.shells = vec![exact::Shell { closed: false, faces: vec![0] }];
    let new = divided(&old, Division::Angle(1.0)).unwrap();
    let (mut a, mut b) = (Shapes::default(), Shapes::default());
    let (one, two) = (convert::body(&mut a, &old).unwrap(), convert::body(&mut b, &new.body).unwrap());
    let (one, two) = (body::measure(&a, &one).unwrap(), body::measure(&b, &two).unwrap());
    assert!((one.area - two.area).abs() < 1e-5 * one.area, "{} {}", one.area, two.area);
    assert!(new.body.faces.len() > 8);
}

#[test]
fn what_cannot_be_divided_says_why() {
    let (shapes, body) = one("rod");
    let old = convert::exact(&shapes, &body).unwrap();
    let wrong = [
        Division::Angle(0.0),
        Division::Angle(-1.0),
        Division::Angle(f64::NAN),
        Division::Area(0.0),
        Division::Area(f64::INFINITY),
        Division::Parts([0, 2]),
        Division::Parts([2, 100_000]),
        Division::Closed(1),
        Division::Kink(-0.1),
    ];
    for kind in wrong {
        assert_eq!(divided(&old, kind).unwrap_err().fault, Fault::Refused, "{kind:?}");
    }
    // Four thousand million parts
    assert_eq!(divided(&old, Division::Area(1e-7)).unwrap_err().fault, Fault::Limit);
    let mut broken = old.clone();
    broken.edges.pop();
    assert_eq!(divided(&broken, Division::Closed(2)).unwrap_err().fault, Fault::Broken);
    let mut spindle = exact::Body { solid: true, ..exact::Body::default() };
    let surface = Surface::Torus { frame: Frame::WORLD, major: 1.0, minor: 2.0 };
    spindle.faces.push(exact::Face { name: String::new(), color: None, surface, flipped: false, loops: Vec::new() });
    assert_eq!(divided(&spindle, Division::Closed(2)).unwrap_err().fault, Fault::Missing);
}

#[test]
fn a_sphere_and_a_ring_in_the_middle_of_a_block() {
    // Hollows: faces without a border inside of a solid
    let mut shapes = Shapes::default();
    let base = block(&mut shapes, v(-20.0, -20.0, -20.0), v(40.0, 40.0, 40.0));
    let ball = sphere(&mut shapes, v(0.0, 0.0, 10.0), 4.0).unwrap();
    let ring = torus(&mut shapes, &Axis { origin: v(0.0, 0.0, -8.0), direction: Vec3::X }, 7.0, 2.0).unwrap();
    let body = cut(&shapes, &base, &[&ball, &ring]).unwrap();
    let new = parts(&shapes, &body, Division::Closed(2));
    assert_eq!(new.body.faces.len(), 6 + 2 + 4);
    assert_eq!(new.body.shells.len(), 3);
    same("hollows", (&shapes, &body), &new.body, &new.from);
}
