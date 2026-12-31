// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies cut so that their copies fit.

use crate::tools::{at, ball, block, near, overlaps_nothing, put, rod, sides_fit, volume};
use body::{Body, Shapes, cut, join, measure, pieces, topology};
use feature::{Overhang, periodic, periodic_together, repeated_cell};
use num::{Fault, Vec3};
use std::f64::consts::PI;

const X: Vec3 = Vec3::new(10.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 10.0, 0.0);
const Z: Vec3 = Vec3::new(0.0, 0.0, 10.0);

fn faces(shapes: &Shapes, body: &Body) -> usize {
    topology(shapes, body).unwrap().faces.len()
}

/// Makes the body periodic and checks everything that holds for all of them; also that a block of copies has as many
/// times the volume and, joined the slow way, the same faces.
fn whole(shapes: &mut Shapes, body: &Body, low: Vec3, steps: &[Vec3]) -> (Body, Vec<f64>) {
    let made = periodic(shapes, body, low, steps).unwrap();
    let areas = sides_fit(&made, low, steps);
    overlaps_nothing(shapes, &made, steps);
    let counts = &[2, 3, 2][..steps.len()];
    let many = repeated_cell(shapes, &made, low, steps, counts).unwrap();
    let count: u32 = counts.iter().product();
    near(volume(shapes, &many), f64::from(count) * volume(shapes, &made));
    let mut copies = vec![made.clone()];
    for (&step, &count) in steps.iter().zip(counts) {
        copies = (0..count)
            .flat_map(|i| copies.clone().into_iter().map(move |c| (i, c)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(i, c)| put(shapes, &c, step * f64::from(i)))
            .collect();
    }
    let slow = join(shapes, &copies.iter().collect::<Vec<_>>()).unwrap();
    let [one, other] = [&many, &slow].map(|body| measure(shapes, body).unwrap());
    near(one.volume, other.volume);
    near(one.area, other.area);
    assert_eq!(faces(shapes, &many), faces(shapes, &slow));
    assert_eq!(pieces(&many).unwrap().len(), pieces(&slow).unwrap().len());
    (made, areas)
}

#[test]
fn a_block_larger_than_the_cell_fills_it() {
    let shapes = &mut Shapes::default();
    let large = block(shapes, at(-3.0, -4.0, -5.0), at(21.0, 14.0, 9.0));
    let (made, areas) = whole(shapes, &large, Vec3::ZERO, &[X, Y, Z]);
    near(volume(shapes, &made), 1000.0);
    assert_eq!(faces(shapes, &made), 6);
    areas.iter().for_each(|area| near(*area, 100.0));
    // Only along x: a piece of the bar, 10 mm long
    let (made, areas) = whole(shapes, &large, Vec3::ZERO, &[X]);
    near(volume(shapes, &made), 10.0 * 18.0 * 14.0);
    near(areas[0], 18.0 * 14.0);
    let (made, areas) = whole(shapes, &large, Vec3::ZERO, &[X, Z]);
    near(volume(shapes, &made), 100.0 * 18.0);
    areas.iter().for_each(|area| near(*area, 180.0));
}

#[test]
fn a_ball_in_the_corner_of_the_cell_comes_in_at_all_eight() {
    let shapes = &mut Shapes::default();
    let round = ball(shapes, Vec3::ZERO, 3.0);
    let (made, areas) = whole(shapes, &round, Vec3::ZERO, &[X, Y, Z]);
    near(volume(shapes, &made), 36.0 * PI);
    assert_eq!(pieces(&made).unwrap().len(), 8);
    areas.iter().for_each(|area| assert!((area - 9.0 * PI).abs() < 0.02, "{area}"));
    // Cut off, an eighth is left, and nothing of it touches a copy
    let cut_off = periodic_together(shapes, &[&round], Vec3::ZERO, &[X, Y, Z], Overhang::CutOff).unwrap();
    near(volume(shapes, &cut_off.bodies[0]), 4.5 * PI);
    assert!(cut_off.twins.is_empty());
    // Somewhere in the corner, not in its middle
    let round = ball(shapes, at(0.7, -1.1, 9.4), 3.0);
    let (made, _) = whole(shapes, &round, Vec3::ZERO, &[X, Y, Z]);
    near(volume(shapes, &made), 36.0 * PI);
}

#[test]
fn a_slanted_rod() {
    let shapes = &mut Shapes::default();
    // Its ends lie in the middle of the cell or outside of it; it leaves at one side and comes in at the other
    let rod = rod(shapes, at(2.0, 3.0, 4.0), at(27.0, 19.0, 9.0), 1.0);
    let before = volume(shapes, &rod);
    let (made, _) = whole(shapes, &rod, Vec3::ZERO, &[X, Y, Z]);
    near(volume(shapes, &made), before);
    let (made, areas) = whole(shapes, &rod, Vec3::ZERO, &[X]);
    near(volume(shapes, &made), before);
    assert!(areas[0] > 2.0 * PI, "the rod goes through the side twice: {}", areas[0]);
}

#[test]
fn steps_that_are_not_square_to_each_other() {
    let shapes = &mut Shapes::default();
    let steps = [at(10.0, 0.0, 0.0), at(5.0, 8.660_254_037_844_386, 0.0), at(2.0, 1.0, 9.0)];
    let cell = steps[0].dot(steps[1].cross(steps[2]));
    let large = block(shapes, at(-20.0, -20.0, -20.0), at(20.0, 20.0, 20.0));
    let (made, _) = whole(shapes, &large, at(1.0, 2.0, 3.0), &steps);
    near(volume(shapes, &made), cell);
    let round = ball(shapes, at(1.0, 2.0, 3.0), 3.5);
    let (made, _) = whole(shapes, &round, at(1.0, 2.0, 3.0), &steps);
    near(volume(shapes, &made), 4.0 / 3.0 * PI * 3.5_f64.powi(3));
    // A left-handed order of the steps
    let (made, _) = whole(shapes, &round, at(1.0, 2.0, 3.0), &[steps[1], steps[0], steps[2]]);
    near(volume(shapes, &made), 4.0 / 3.0 * PI * 3.5_f64.powi(3));
    let (made, _) = whole(shapes, &round, at(1.0, 2.0, 3.0), &steps[..2]);
    near(volume(shapes, &made), 4.0 / 3.0 * PI * 3.5_f64.powi(3));
}

#[test]
fn a_body_that_fits_stays_as_it_is() {
    let shapes = &mut Shapes::default();
    let inside = block(shapes, at(1.0, 1.0, 1.0), at(4.0, 5.0, 6.0));
    assert_eq!(periodic(shapes, &inside, Vec3::ZERO, &[X, Y, Z]).unwrap(), inside);
    // One that fills the cell from side to side with different outlines: only what both sides have is common
    let legs = [block(shapes, Vec3::ZERO, at(5.0, 6.0, 4.0)), block(shapes, at(5.0, 2.0, 0.0), at(10.0, 9.0, 4.0))];
    let step = join(shapes, &[&legs[0], &legs[1]]).unwrap();
    let (made, areas) = whole(shapes, &step, Vec3::ZERO, &[X]);
    near(volume(shapes, &made), volume(shapes, &step));
    near(areas[0], 16.0);
    assert_eq!(faces(shapes, &made), faces(shapes, &step) + 2);
}

#[test]
fn copies_that_overlap_are_there_once() {
    // Two balls of 3 mm with centres 4 mm apart after the step: the lens between them counts once
    let shapes = &mut Shapes::default();
    let round = ball(shapes, at(1.0, 0.0, 0.0), 3.0);
    let step = [at(4.0, 0.0, 0.0)];
    let (made, _) = whole(shapes, &round, Vec3::ZERO, &step);
    let lens = PI * (4.0 * 3.0 + 4.0) * (2.0 * 3.0 - 4.0_f64).powi(2) / 12.0;
    near(volume(shapes, &made), 36.0 * PI - lens);
}

#[test]
fn fibre_and_resin_share_their_faces_across_the_cell() {
    let shapes = &mut Shapes::default();
    let resin = block(shapes, Vec3::ZERO, at(10.0, 10.0, 10.0));
    let fibre = rod(shapes, at(0.0, 0.0, -20.0), at(0.0, 0.0, 30.0), 3.0);
    let all = periodic(shapes, &fibre, Vec3::ZERO, &[X, Y, Z]).unwrap();
    let resin = cut(shapes, &resin, &[&all]).unwrap();
    let steps = [X, Y, Z];
    let made = periodic_together(shapes, &[&resin, &fibre], Vec3::ZERO, &steps, Overhang::ComesBack).unwrap();
    let [resin, fibre] = &made.bodies[..] else { panic!("two bodies") };
    near(volume(shapes, fibre), 90.0 * PI);
    near(volume(shapes, resin), 1000.0 - 90.0 * PI);
    // Four quarters of the round wall
    assert_eq!(made.shared.len(), 4);
    let [of_resin, of_fibre] = [resin, fibre].map(|body| sides_fit(body, Vec3::ZERO, &steps));
    for step in 0..3 {
        near(of_resin[step] + of_fibre[step], 100.0);
    }
    // Every twin joins equals, and every point of a common face is a point of both
    assert!(made.twins.iter().all(|twin| twin.bodies[0] == twin.bodies[1] && twin.low.len() == twin.high.len()));
    for shared in &made.shared {
        assert_eq!(corners(resin, shared.surface, false), corners(fibre, shared.surface, true));
    }
}

/// The triangles of a surface by the places of their corners, turned round or not, in an order that says nothing.
fn corners(body: &Body, surface: u32, turned: bool) -> Vec<[[u64; 3]; 3]> {
    let own = body.mesh.triangles.iter().zip(&body.mesh.surfaces).filter(|(_, other)| **other == surface);
    let place = |i: u32| {
        let p = body.mesh.points[i as usize];
        [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits())
    };
    let mut all: Vec<_> = own
        .map(|(&[a, b, c], _)| {
            let mut corners = if turned { [a, c, b] } else { [a, b, c] }.map(place);
            let first = (0..3).min_by_key(|&k| corners[k]).unwrap();
            corners.rotate_left(first);
            corners
        })
        .collect();
    all.sort_unstable();
    assert!(!all.is_empty());
    all
}

#[test]
fn bodies_that_touch_only_the_copy_of_each_other() {
    // One reaches the low side and the other the high one, higher up: they meet between two cells, on a part of each
    let shapes = &mut Shapes::default();
    let one = block(shapes, Vec3::ZERO, at(3.0, 10.0, 6.0));
    let other = block(shapes, at(6.0, 0.0, 2.0), at(10.0, 10.0, 9.0));
    let made = periodic_together(shapes, &[&one, &other], Vec3::ZERO, &[X, Y], Overhang::ComesBack).unwrap();
    near(volume(shapes, &made.bodies[0]), 180.0);
    near(volume(shapes, &made.bodies[1]), 280.0);
    assert!(made.shared.is_empty());
    let across: Vec<_> = made.twins.iter().filter(|twin| twin.step == 0).collect();
    let [twin] = across[..] else { panic!("one pair of faces along x") };
    assert_eq!(twin.bodies, [0, 1]);
    let mesh = &made.bodies[0].mesh;
    let area = |t: &u32| {
        let [a, b, c] = mesh.triangles[*t as usize].map(|i| mesh.points[i as usize]);
        (b - a).cross(c - a).length() / 2.0
    };
    near(twin.low.iter().map(area).sum(), 40.0);
}

#[test]
fn what_cannot_be_done() {
    let shapes = &mut Shapes::default();
    let body = block(shapes, Vec3::ZERO, at(4.0, 4.0, 4.0));
    let mut fault = |body: &Body, low: Vec3, steps: &[Vec3]| periodic(shapes, body, low, steps).unwrap_err().fault;
    assert_eq!(fault(&body, Vec3::ZERO, &[]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[X, Y, Z, X + Y]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[X, Y, X + Y]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[X, X * -2.0]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[X, Vec3::ZERO]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[X * 0.0005]), Fault::Refused);
    assert_eq!(fault(&body, Vec3::ZERO, &[at(f64::NAN, 0.0, 0.0)]), Fault::Argument);
    assert_eq!(fault(&body, at(0.0, f64::INFINITY, 0.0), &[X]), Fault::Argument);
    assert_eq!(fault(&body, Vec3::ZERO, &[X * 0.01, Y * 0.01, Z * 0.01]), Fault::Limit);
    assert_eq!(fault(&Body { solid: false, ..body.clone() }, Vec3::ZERO, &[X]), Fault::Missing);
    assert_eq!(fault(&Body { mesh: Default::default(), solid: true }, Vec3::ZERO, &[X]), Fault::Refused);
    let mut open = body.clone();
    open.mesh.triangles.pop();
    open.mesh.surfaces.pop();
    assert_eq!(fault(&open, Vec3::ZERO, &[X]), Fault::Argument);
    // Two bodies in one place, and one that lies beside its cell and is to be cut off
    let both = periodic_together(shapes, &[&body, &body], Vec3::ZERO, &[X], Overhang::ComesBack);
    assert_eq!(both.unwrap_err().fault, Fault::Refused);
    let none = periodic_together(shapes, &[], Vec3::ZERO, &[X], Overhang::ComesBack);
    assert_eq!(none.unwrap_err().fault, Fault::Refused);
    let beside = periodic_together(shapes, &[&body], at(5.0, 0.0, 0.0), &[X * 0.5], Overhang::CutOff);
    assert_eq!(beside.unwrap_err().fault, Fault::Refused);
    let mut fault = |low: Vec3, counts: &[u32]| repeated_cell(shapes, &body, low, &[X, Y], counts).unwrap_err().fault;
    assert_eq!(fault(Vec3::ZERO, &[2]), Fault::Argument);
    assert_eq!(fault(Vec3::ZERO, &[2, 0]), Fault::Refused);
    assert_eq!(fault(Vec3::ZERO, &[1000, 1000]), Fault::Limit);
    assert_eq!(fault(at(1.0, 0.0, 0.0), &[2, 2]), Fault::Refused);
}
