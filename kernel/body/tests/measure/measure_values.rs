// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! What a person reads off one thing or two. Every number here can be worked out by hand.

use crate::measure_apart::Whole;
use crate::models::*;
use crate::shapes::{scale, shift, turn, v};
use body::measure::{Quantity, Thing, Value, values, values_between};
use geom::{Curve, Frame, Segment};
use num::{Fault, Matrix, Vec2, Vec3};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, FRAC_PI_6, PI};

/// The wanted values, in the order in which they come. Each must be right to what it says of itself, and what it draws
/// must be as long as its amount.
fn check(have: &[Value], want: &[(Quantity, f64)]) {
    assert_eq!(
        have.iter().map(|value| value.quantity).collect::<Vec<_>>(),
        want.iter().map(|w| w.0).collect::<Vec<_>>()
    );
    for (value, &(_, amount)) in have.iter().zip(want) {
        assert!((value.amount - amount).abs() <= value.within, "{value:?} instead of {amount}");
        assert!(value.within <= 1e-5 * amount.max(1.0), "{value:?}");
        if let Some([from, to]) = value.points {
            assert!(((from - to).length() - amount).abs() <= value.within, "{value:?}");
        }
    }
}

/// Where a value is drawn, back in the coordinates that `place` came from.
fn drawn(value: &Value, place: &Matrix) -> [Vec3; 2] {
    let one =
        |p: Vec3| v((p - place.origin).dot(place.x), (p - place.origin).dot(place.y), (p - place.origin).dot(place.z));
    value.points.unwrap().map(one)
}

fn is_at(have: [Vec3; 2], want: [Vec3; 2]) {
    assert!(close(have[0], want[0], 1e-6) && close(have[1], want[1], 1e-6), "{have:?} instead of {want:?}");
}

/// The plate goes from height 0 to 6 and has a hole with the radius 5.
fn plate() -> Whole {
    Whole::new(drilled_block(12.0, 5.0, 0.0, 6.0))
}

fn edge(whole: &Whole, a: u32, b: u32) -> Segment {
    let edges = between(&whole.topology, a, b);
    assert_eq!(edges.len(), 1);
    edges[0].curve.clone()
}

#[test]
fn one_thing() {
    use Quantity::{Area, Length, Radius, Volume};
    let plate = plate();
    let hole = PI * 5.0 * 5.0;
    let bar = Whole::new(round_bar(3.0, -2.0, 5.0));
    let ball = Whole::new(zones(4.0, &[]));
    let ring = Whole::new(ring(8.0, 2.0));
    let cone = Whole::new(cone(4.0, 1.0, 4.0));
    let slanted = Whole::new(slanted_bar(3.0, 10.0, 0.5));
    // A box without one of its sides, that of 1 by 3 mm.
    let mut sheet = box_model(Vec3::ZERO, v(1.0, 2.0, 3.0)).open();
    let sides = sheet.body.mesh.surfaces.iter().take_while(|surface| **surface < 5).count();
    sheet.body.mesh.surfaces.truncate(sides);
    sheet.body.mesh.triangles.truncate(sides);
    let sheet = Whole::new(sheet);
    let rim = edge(&plate, 4, 6);
    for place in places() {
        let read = |thing: Thing| values(&thing, &place).unwrap();
        let walls = 4.0 * 24.0 * 6.0 + 2.0 * PI * 5.0 * 6.0;
        check(&read(plate.body()), &[(Volume, (576.0 - hole) * 6.0), (Area, 2.0 * (576.0 - hole) + walls)]);
        check(&read(sheet.body()), &[(Area, 19.0)]);
        check(&read(plate.face(6)), &[(Area, 576.0 - hole)]);

        let wall = read(plate.face(4));
        check(&wall, &[(Radius, 5.0), (Length, 6.0), (Area, 2.0 * PI * 5.0 * 6.0)]);
        let [centre, on_wall] = drawn(&wall[0], &place);
        assert!(close(centre, v(0.0, 0.0, 3.0), 1e-6) && (on_wall.z - 3.0).abs() < 1e-6, "{centre:?} {on_wall:?}");
        // The axis of the hole leads down.
        is_at(drawn(&wall[1], &place), [v(0.0, 0.0, 6.0), Vec3::ZERO]);
        let side = read(bar.face(0));
        check(&side, &[(Radius, 3.0), (Length, 7.0), (Area, 2.0 * PI * 3.0 * 7.0)]);
        is_at(drawn(&side[1], &place), [v(0.0, 0.0, -2.0), v(0.0, 0.0, 5.0)]);
        // Its top runs from 8.5 to 11.5.
        check(&read(slanted.face(0)), &[(Radius, 3.0), (Length, 11.5), (Area, 2.0 * PI * 3.0 * 10.0)]);

        check(&read(cone.face(0)), &[(Length, 4.0), (Area, PI * (4.0 + 1.0) * 5.0)]);
        check(&read(ball.face(0)), &[(Radius, 4.0), (Area, 4.0 * PI * 16.0)]);
        let tube = read(ring.face(0));
        check(&tube, &[(Radius, 8.0), (Radius, 2.0), (Area, 4.0 * PI * PI * 16.0)]);
        assert!(close(drawn(&tube[0], &place)[0], Vec3::ZERO, 1e-6));
        is_at([tube[0].points.unwrap()[1]; 2], [tube[1].points.unwrap()[0]; 2]);

        let round = read(Thing::Edge(rim.clone()));
        check(&round, &[(Radius, 5.0), (Length, 10.0 * PI)]);
        assert!(close(drawn(&round[0], &place)[0], v(0.0, 0.0, 6.0), 1e-6));
        let corner = edge(&plate, 1, 2);
        let straight = read(Thing::Edge(corner.clone()));
        check(&straight, &[(Length, 6.0)]);
        is_at(drawn(&straight[0], &place), [corner.start_point(), corner.end_point()]);
        // The radius of an arc ends in the middle of the arc.
        let frame = Frame { origin: v(1.0, 2.0, 3.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };
        let arc = Segment { curve: Curve::Circle { frame, radius: 2.0 }, start: 0.0, end: FRAC_PI_2 };
        let arc = read(Thing::Edge(arc));
        check(&arc, &[(Radius, 2.0), (Length, PI)]);
        is_at(drawn(&arc[0], &place), [frame.origin, frame.origin + v(2f64.sqrt(), 2f64.sqrt(), 0.0)]);
        // An ellipse has two radii, and none of them is told.
        assert_eq!(read(Thing::Edge(edge(&slanted, 0, 2))).len(), 1);
    }
}

/// The hole and an upright knob beside the plate, as somebody picks them on the page.
#[test]
fn a_hole_and_a_knob() {
    use Quantity::{Angle, CentreDistance, Distance};
    let (plate, knob) = (plate(), Whole::new(round_bar(6.0, 1.0, 11.0)));
    for place in places() {
        // The knob has been turned over and stands somewhere else than its own coordinates say.
        let stands = turn(Vec3::X, PI).then(&shift(32.0, 0.0, 12.0)).then(&place);
        let (hole, side) = (plate.face(4), knob.face(0));
        let found = values_between([(&hole, &place), (&side, &stands)]).unwrap();
        check(&found, &[(Distance, 21.0), (CentreDistance, 32.0), (Angle, 0.0)]);
        let [wall, other] = drawn(&found[0], &place);
        is_at([v(wall.x, wall.y, 0.0), v(other.x, other.y, 0.0)], [v(5.0, 0.0, 0.0), v(26.0, 0.0, 0.0)]);
        assert!((1.0..=6.0).contains(&wall.z) && (wall.z - other.z).abs() < 1e-6);
        // The centres are drawn at the same height.
        is_at(drawn(&found[1], &place), [v(0.0, 0.0, wall.z), v(32.0, 0.0, wall.z)]);

        // The rim of the hole has one centre, and the whole knob none.
        let rim = Thing::Edge(edge(&plate, 4, 5));
        let found = values_between([(&side, &stands), (&rim, &place)]).unwrap();
        check(&found, &[(Distance, 442f64.sqrt()), (CentreDistance, 32.0), (Angle, 0.0)]);
        is_at(drawn(&found[1], &place), [v(32.0, 0.0, 0.0), Vec3::ZERO]);
        check(&values_between([(&knob.body(), &stands), (&hole, &place)]).unwrap(), &[(Distance, 21.0)]);
    }
}

#[test]
fn flat_things() {
    use Quantity::{Angle, CentreDistance, Distance};
    let plate = plate();
    let slanted = Whole::new(slanted_bar(3.0, 10.0, 1.0));
    for place in places() {
        let read = |one: Thing, two: Thing| values_between([(&one, &place), (&two, &place)]).unwrap();
        let thickness = read(plate.face(5), plate.face(6));
        check(&thickness, &[(Distance, 6.0), (Angle, 0.0)]);
        check(&read(plate.face(5), plate.face(1)), &[(Distance, 0.0), (Angle, FRAC_PI_2)]);
        // The hole stands upright on the top and runs along the side; its rim does the same.
        check(&read(plate.face(4), plate.face(6)), &[(Distance, 0.0), (Angle, FRAC_PI_2)]);
        check(&read(plate.face(1), plate.face(4)), &[(Distance, 7.0), (Angle, 0.0)]);
        check(&read(Thing::Edge(edge(&plate, 4, 6)), plate.face(5)), &[(Distance, 6.0), (Angle, FRAC_PI_2)]);
        // A slope of 1. The lowest place of the top is at 7.
        check(&read(slanted.face(1), slanted.face(2)), &[(Distance, 7.0), (Angle, FRAC_PI_4)]);
        check(&read(slanted.face(0), slanted.face(2)), &[(Distance, 0.0), (Angle, FRAC_PI_4)]);
        // Two edges of the plate, and one with a face.
        let (upright, level) = (edge(&plate, 0, 1), edge(&plate, 2, 5));
        let found = read(Thing::Edge(upright.clone()), Thing::Edge(level));
        check(&found, &[(Distance, 24.0), (Angle, FRAC_PI_2)]);
        check(&read(Thing::Edge(upright), plate.face(3)), &[(Distance, 24.0), (Angle, 0.0)]);
        // A corner has no direction, and a centre only for something round.
        let corner = || Thing::Point(v(12.0, 5.0, 6.0));
        check(&read(corner(), plate.face(3)), &[(Distance, 24.0)]);
        check(&read(corner(), Thing::Point(v(12.0, 5.0, 0.0))), &[(Distance, 6.0)]);
        check(&read(corner(), plate.face(4)), &[(Distance, 8.0), (CentreDistance, 13.0)]);
    }
}

/// Two bars that cross in the air, one of them turned by 60°.
#[test]
fn axes_that_are_not_parallel() {
    use Quantity::{Angle, CentreDistance, Distance};
    let (one, two) = (Whole::new(round_bar(3.0, -20.0, 20.0)), Whole::new(round_bar(2.0, -20.0, 20.0)));
    let ball = Whole::new(zones(4.0, &[]));
    let ring = Whole::new(ring(8.0, 2.0));
    for place in places() {
        let beside = turn(Vec3::X, PI / 3.0).then(&shift(11.0, 0.0, 4.0)).then(&place);
        let found = values_between([(&one.face(0), &place), (&two.face(0), &beside)]).unwrap();
        check(&found, &[(Distance, 6.0), (CentreDistance, 11.0), (Angle, PI / 3.0)]);
        is_at(drawn(&found[1], &place), [v(0.0, 0.0, 4.0), v(11.0, 0.0, 4.0)]);
        // Axes without a body around them have no smallest distance, but the other two.
        let axis = |turned: f64| Thing::Axis { origin: Vec3::ZERO, direction: v(0.0, turned.sin(), turned.cos()) };
        let found = values_between([(&axis(0.0), &place), (&axis(0.3), &beside)]).unwrap();
        check(&found, &[(CentreDistance, 11.0), (Angle, PI / 3.0 - 0.3)]);
        let found = values_between([(&axis(0.0), &place), (&axis(0.0), &shift(3.0, 4.0, 9.0).then(&place))]).unwrap();
        check(&found, &[(CentreDistance, 5.0), (Angle, 0.0)]);

        // A ball has a centre and no direction. That of a ring is a single point.
        let (above, far) = (shift(3.0, 4.0, 12.0).then(&place), shift(0.0, 9.0, 12.0).then(&place));
        let found = values_between([(&ball.face(0), &place), (&ball.face(0), &above)]).unwrap();
        check(&found, &[(Distance, 5.0), (CentreDistance, 13.0)]);
        let found = values_between([(&ball.face(0), &far), (&one.face(0), &place)]).unwrap();
        check(&found, &[(Distance, 2.0), (CentreDistance, 9.0)]);
        let found = values_between([(&ring.face(0), &place), (&ball.face(0), &far)]).unwrap();
        check(&found, &[(Distance, 145f64.sqrt() - 6.0), (CentreDistance, 15.0)]);
        let tilted = turn(Vec3::Y, FRAC_PI_6).then(&place);
        let found =
            values_between([(&ring.face(0), &tilted), (&one.face(0), &shift(30.0, 0.0, 0.0).then(&place))]).unwrap();
        check(&found[1..], &[(CentreDistance, 30.0), (Angle, FRAC_PI_6)]);
    }
}

/// Where a round bar ends at a large cylinder, its edge is a spline, which is less exact than all others.
#[test]
fn an_edge_that_is_a_spline_says_so() {
    let post = Whole::new(post(3.0, 50.0));
    let rim = edge(&post, 0, 2);
    assert!(values(&Thing::Edge(rim.clone()), &Matrix::IDENTITY).unwrap()[0].within >= 1e-5);
    assert_eq!(values(&post.face(0), &Matrix::IDENTITY).unwrap()[1].within, 1e-5);
    // A short one is not more exact than its ends
    let thin = Whole::new(crate::models::post(1.5, 50.0));
    let short = &values(&Thing::Edge(edge(&thin, 0, 2)), &Matrix::IDENTITY).unwrap()[0];
    assert_eq!(short.within, 1e-5);
    // It goes up and down by 0.02 mm, which makes the circle longer by this part
    assert!((short.amount - 3.0 * PI * (1.0 + 1.5 * 1.5 / (16.0 * 50.0 * 50.0))).abs() < 1e-5, "{short:?}");
    // Its lowest places lie at x = 3 and x = -3.
    let below = Thing::Point(v(3.0, 0.0, 40.0));
    let wanted = 2491f64.sqrt() - 40.0;
    for thing in [post.face(2), Thing::Edge(rim)] {
        let found = values_between([(&thing, &Matrix::IDENTITY), (&below, &Matrix::IDENTITY)]).unwrap();
        check(&found[..1], &[(Quantity::Distance, wanted)]);
        assert_eq!(found[0].within, 1e-5);
    }
    let found = values_between([(&post.face(1), &Matrix::IDENTITY), (&below, &Matrix::IDENTITY)]).unwrap();
    check(&found[..1], &[(Quantity::Distance, 40.0)]);
    assert_eq!(found[0].within, 1e-6);
    // Halfway up, the side is as exact as any other cylinder.
    let beside = Thing::Point(v(7.0, 0.0, 20.0));
    for thing in [post.face(0), post.body()] {
        let found = values_between([(&thing, &Matrix::IDENTITY), (&beside, &Matrix::IDENTITY)]).unwrap();
        check(&found[..1], &[(Quantity::Distance, 4.0)]);
        assert_eq!(found[0].within, 1e-6);
    }
}

/// A post with a flat side, on which no edge is a spline. The spline of the round side only ends there, in a corner
/// that is as exact as the straight edges.
#[test]
fn a_flat_side_beside_a_spline_is_exact() {
    let (radius, large) = (3.0, 50.0);
    let mut post = post(radius, large);
    // The flat side is the plane x = -1.
    let half = (-1.0 / radius).acos();
    let count = sides(radius);
    let outline =
        (0..=count).map(|i| half * (2.0 * i as f64 / count as f64 - 1.0)).map(|a| Vec2::new(a.cos(), a.sin()));
    let rings = sides(large) / 8;
    let mut profile = vec![(0.0, 0.0), (radius, 0.0), (radius, large)];
    profile.extend((0..rings).rev().map(|i| (radius * i as f64 / rings as f64, large)));
    post.body.mesh = turned(&profile, &outline.collect::<Vec<_>>(), |k, side| match k {
        0 => 1,
        1 if side == count => 3,
        1 => 0,
        _ => 2,
    });
    for p in &mut post.body.mesh.points {
        if p.z == large {
            p.z = (large * large - p.x * p.x).sqrt();
        }
    }
    post.shapes.surfaces.push(plane(v(-1.0, 0.0, 0.0), -Vec3::X));
    let post = Whole::new(post);
    let corner = v(-1.0, 8f64.sqrt(), 2499f64.sqrt());
    // The corner is the nearest place for the body and for each of its three faces there.
    let beside = Thing::Point(corner + v(-1.0, 2.0, 1.0));
    for (thing, within) in [(post.face(3), 1e-6), (post.face(0), 1e-5), (post.body(), 1e-5)] {
        let found = values_between([(&thing, &Matrix::IDENTITY), (&beside, &Matrix::IDENTITY)]).unwrap();
        check(&found[..1], &[(Quantity::Distance, 6f64.sqrt())]);
        assert_eq!(found[0].within, within);
    }
}

/// The top of the post is a small part of a large cylinder around the y axis. A radius is drawn to a place on the face,
/// not to one where the cylinder has no face.
#[test]
fn a_radius_ends_on_the_face() {
    let post = Whole::new(post(3.0, 50.0));
    for place in places() {
        let found = values(&post.face(2), &place).unwrap();
        assert_eq!(found[0].quantity, Quantity::Radius);
        let [centre, wall] = drawn(&found[0], &place);
        assert!(close(centre, Vec3::ZERO, 1e-6), "{centre:?}");
        assert!(wall.x.abs() <= 3.0 && wall.y.abs() <= 1e-6 && wall.z >= 2491f64.sqrt() - 1e-6, "{wall:?}");
    }
}

#[test]
fn what_has_no_values() {
    let plate = plate();
    let (point, axis) = (Thing::Point(Vec3::ZERO), Thing::Axis { origin: Vec3::ZERO, direction: Vec3::Z });
    for thing in [&point, &axis] {
        assert_eq!(values(thing, &Matrix::IDENTITY).unwrap_err().fault, Fault::Refused);
    }
    assert_eq!(values(&plate.face(4), &scale(2.0)).unwrap_err().fault, Fault::Refused);
    for places in [[scale(2.0), Matrix::IDENTITY], [Matrix::IDENTITY, scale(2.0)], [scale(2.0); 2]] {
        // Between two axes no distance is asked, which would refuse it as well
        for one in [&plate.face(4), &axis] {
            let found = values_between([(one, &places[0]), (&axis, &places[1])]);
            assert_eq!(found.unwrap_err().fault, Fault::Refused);
        }
    }
}
