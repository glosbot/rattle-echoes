// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::*;
use body::{cut, join};
use feature::deform::{Between, bend, stretch, taper, twist};
use feature::sphere;
use std::f64::consts::{FRAC_PI_2, PI};

const UP: Between = Between { frame: Frame::WORLD, from: 10.0, to: 40.0 };

#[test]
fn a_bar_bends_into_an_exact_arc() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-2.0, -3.0, 0.0), v(2.0, 3.0, 50.0));
    let new = bend(&mut shapes, &bar, &UP, FRAC_PI_2, WITHIN).unwrap();
    assert_eq!(new.gap, 0.0);
    // The middle line runs through the middle of the section, so the volume stays (Pappus)
    sound(&shapes, &new.body, 24.0 * 50.0, 1e-9);
    assert_eq!(kinds(&shapes, &new.body), [8, 2, 0, 0, 0, 0]);
    let radius = 30.0 / FRAC_PI_2;
    let high = measure(&shapes, &new.body).unwrap().high;
    assert!((high - v(radius + 10.0, 3.0, 10.0 + radius + 2.0)).length() < 0.003, "{high:?}");
}

#[test]
fn a_rod_bends_into_a_ring_and_a_wedge_into_cones() {
    let mut shapes = Shapes::default();
    let bar = rod(&mut shapes, v(1.0, 2.0, 0.0), v(1.0, 2.0, 50.0), 3.0);
    let new = bend(&mut shapes, &bar, &UP, 2.0, WITHIN).unwrap();
    assert_eq!((new.gap, kinds(&shapes, &new.body)), (0.0, [2, 2, 0, 0, 1, 0]));
    // Its centre lies 1 mm nearer to the axis of the bend than the middle line, whose radius is 15 mm
    sound(&shapes, &new.body, 9.0 * PI * (20.0 + 2.0 * 14.0), 1e-9);
    let outline = polygon(&[[-4.0, -3.0], [5.0, 0.0], [-4.0, 3.0]]);
    let step = feature::Extrude {
        place: Frame::WORLD,
        borders: &outline.borders,
        start: 0.0,
        end: 50.0,
        taper: [0.0; 2],
        solid: true,
    };
    let wedge = feature::extrude(&mut shapes, &step).unwrap();
    let new = bend(&mut shapes, &wedge, &UP, 2.0, WITHIN).unwrap();
    assert_eq!((new.gap, kinds(&shapes, &new.body)), (0.0, [8, 1, 2, 0, 0, 0]));
    // The centre of the triangle lies at x = -1
    sound(&shapes, &new.body, 27.0 * (20.0 + 2.0 * 16.0), 1e-9);
}

#[test]
fn a_bar_with_holes_and_a_ball_keeps_its_parts_in_a_bend() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-3.0, -5.0, 0.0), v(3.0, 5.0, 50.0));
    let across = rod(&mut shapes, v(-9.0, 1.0, 25.0), v(9.0, 1.0, 25.0), 2.0);
    let level = rod(&mut shapes, v(0.0, -9.0, 10.0), v(0.0, 9.0, 10.0), 1.5);
    let knob = sphere(&mut shapes, v(-3.0, 0.0, 34.0), 2.5).unwrap();
    let part = join(&shapes, &[&cut(&shapes, &bar, &[&across, &level]).unwrap(), &knob]).unwrap();
    let new = bend(&mut shapes, &part, &UP, 1.5, WITHIN).unwrap();
    assert!(new.gap > 0.0 && new.gap <= WITHIN, "{}", new.gap);
    // A piece of volume at x grows by 1 - x / 20. The bar, the hole across it and the level hole lie evenly around x = 0;
    // of the ball the half beyond x = -3 counts, whose centre lies 3/8 of its radius beyond that
    let half = 2.0 / 3.0 * PI * 2.5f64.powi(3);
    let volume = 60.0 * 50.0 - 4.0 * PI * 6.0 - 2.25 * PI * 10.0 + half * (1.0 + (3.0 + 0.375 * 2.5) / 20.0);
    sound(&shapes, &new.body, volume, FACETS);
}

#[test]
fn a_bend_that_reaches_its_axis_or_the_body_itself_is_refused() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-2.0, -3.0, 0.0), v(2.0, 3.0, 50.0));
    // Radius 30 / 16 = 1.9 mm, less than the 2 mm to the inner wall
    refused(bend(&mut shapes, &bar, &UP, 16.0, WITHIN), "folds or crushes");
    refused(bend(&mut shapes, &bar, &UP, 7.5, WITHIN), "itself");
    refused(bend(&mut shapes, &bar, &UP, 0.0, WITHIN), "other side");
    refused(bend(&mut shapes, &bar, &Between { to: 10.0, ..UP }, 1.0, WITHIN), "heights that rise");
    refused(bend(&mut shapes, &bar, &UP, 1.0, 0.0), "largest distance");
    refused(bend(&mut shapes, &bar, &UP, 1.0, f64::NAN), "largest distance");
}

#[test]
fn a_twist_keeps_the_volume() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-6.0, -4.0, 0.0), v(6.0, 4.0, 50.0));
    let bore = rod(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 51.0), 2.0);
    let part = cut(&shapes, &bar, &[&bore]).unwrap();
    let new = twist(&mut shapes, &part, &UP, 3.0, WITHIN).unwrap();
    assert!(new.gap <= WITHIN);
    sound(&shapes, &new.body, (96.0 - 4.0 * PI) * 50.0, FACETS);
    // Four walls below, between and above, both ends, and the bore that stays one cylinder
    assert_eq!(kinds(&shapes, &new.body), [10, 1, 0, 0, 0, 4]);
    // A corner of the upper end after 3 radians
    let (sin, cos) = 3f64.sin_cos();
    let corner = v(6.0 * cos - 4.0 * sin, 6.0 * sin + 4.0 * cos, 50.0);
    let parts = topology(&shapes, &new.body).unwrap();
    assert!(parts.corners.iter().any(|p| (*p - corner).length() < FACETS));
    // Back again
    let twisted = Between { from: 10.0, ..UP };
    let back = twist(&mut shapes, &new.body, &twisted, -3.0, WITHIN).unwrap();
    sound(&shapes, &back.body, (96.0 - 4.0 * PI) * 50.0, FACETS);
    assert_eq!(twist(&mut shapes, &part, &UP, 0.0, WITHIN).unwrap().body, part);
    refused(twist(&mut shapes, &part, &UP, f64::INFINITY, WITHIN), "not a number");
}

#[test]
fn a_taper_makes_planes_and_cones() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-6.0, -4.0, 0.0), v(6.0, 4.0, 50.0));
    let bore = rod(&mut shapes, v(0.0, 0.0, -1.0), v(0.0, 0.0, 51.0), 2.0);
    let part = cut(&shapes, &bar, &[&bore]).unwrap();
    let new = taper(&mut shapes, &part, &UP, [0.5, 0.5], WITHIN).unwrap();
    // Four walls in three parts and both ends; the bore is a cylinder, a cone and a cylinder
    assert_eq!((new.gap, kinds(&shapes, &new.body)), (0.0, [14, 2, 1, 0, 0, 0]));
    // Over the taper the areas are 1, (1 - t / 2)² and 1/4: the middle one adds up to 7/12
    sound(&shapes, &new.body, (96.0 - 4.0 * PI) * (10.0 + 30.0 * 7.0 / 12.0 + 10.0 / 4.0), 1e-9);
    // Uneven, with a hole beside the axis: still exact
    let beside = rod(&mut shapes, v(4.0, 1.0, -1.0), v(4.0, 1.0, 51.0), 1.0);
    let part = cut(&shapes, &part, &[&beside]).unwrap();
    let new = taper(&mut shapes, &part, &UP, [2.0, 0.5], WITHIN).unwrap();
    assert_eq!(new.gap, 0.0);
    // (1 + t)(1 - t / 2) from 0 to 1 adds up to 1 + 1/4 - 1/6 = 13/12
    sound(&shapes, &new.body, (96.0 - 5.0 * PI) * (10.0 + 30.0 * 13.0 / 12.0 + 10.0), FACETS);
    refused(taper(&mut shapes, &part, &UP, [1.0, 0.0], WITHIN), "above 0");
}

#[test]
fn a_ball_in_a_taper_is_fitted() {
    let mut shapes = Shapes::default();
    let ball = sphere(&mut shapes, v(3.0, 0.0, 25.0), 8.0).unwrap();
    let new = taper(&mut shapes, &ball, &UP, [0.4, 0.7], WITHIN).unwrap();
    assert!(new.gap > 0.0 && new.gap <= WITHIN);
    let area = |z: f64| {
        let t = (z - 10.0) / 30.0;
        PI * (64.0 - (z - 25.0f64).powi(2)) * (1.0 - 0.6 * t) * (1.0 - 0.3 * t)
    };
    sound(&shapes, &new.body, integral(17.0, 33.0, area), FACETS);
}

#[test]
fn a_stretch_leaves_both_ends_alone() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-6.0, -4.0, 0.0), v(6.0, 4.0, 50.0));
    let round = |shapes: &mut Shapes, z: f64| rod(shapes, v(-9.0, 0.0, z), v(9.0, 0.0, z), 2.0);
    let holes = [5.0, 25.0, 45.0].map(|z| round(&mut shapes, z));
    let part = cut(&shapes, &bar, &holes.iter().collect::<Vec<_>>()).unwrap();
    let new = stretch(&mut shapes, &part, &UP, 1.5).unwrap();
    // Only the hole in the middle becomes elliptical; the long walls stay one face each
    assert_eq!(kinds(&shapes, &new), [6, 2, 0, 0, 0, 1]);
    sound(&shapes, &new, 96.0 * 65.0 - 4.0 * PI * 12.0 * 3.5, 1e-9);
    let shorter = stretch(&mut shapes, &new, &Between { to: 55.0, ..UP }, 1.0 / 1.5).unwrap();
    sound(&shapes, &shorter, 96.0 * 50.0 - 4.0 * PI * 12.0 * 3.0, 1e-9);
    refused(stretch(&mut shapes, &part, &UP, 0.0), "as long");
    refused(stretch(&mut shapes, &part, &UP, f64::NAN), "as long");
}

#[test]
fn a_border_of_the_change_may_lie_on_a_face_or_beside_the_body() {
    let mut shapes = Shapes::default();
    let foot = block(&mut shapes, v(-6.0, -4.0, 0.0), v(6.0, 4.0, 10.0));
    let neck = block(&mut shapes, v(-2.0, -2.0, 10.0), v(2.0, 2.0, 40.0));
    let part = join(&shapes, &[&foot, &neck]).unwrap();
    let new = twist(&mut shapes, &part, &UP, 1.0, WITHIN).unwrap();
    sound(&shapes, &new.body, 960.0 + 480.0, FACETS);
    let beyond = Between { from: 60.0, to: 70.0, ..UP };
    let same = bend(&mut shapes, &part, &beyond, 1.0, WITHIN).unwrap();
    assert_eq!(measure(&shapes, &same.body).unwrap().volume, measure(&shapes, &part).unwrap().volume);
    let below = Between { from: -20.0, to: -10.0, ..UP };
    let moved = bend(&mut shapes, &part, &below, 1.0, WITHIN).unwrap();
    assert_eq!(moved.gap, 0.0);
    sound(&shapes, &moved.body, 1440.0, 1e-9);
}

#[test]
fn a_coarse_limit_leaves_no_edge_beside_its_faces() {
    let mut shapes = Shapes::default();
    let bar = block(&mut shapes, v(-6.0, -6.0, 0.0), v(6.0, 6.0, 60.0));
    let new = twist(&mut shapes, &bar, &UP, FRAC_PI_2, 2e-3).unwrap();
    // `sound` asks whether every edge lies where the mesh has it: fitted to 0.002 mm some did not
    sound(&shapes, &new.body, 144.0 * 60.0, FACETS);
    assert!(new.gap <= 1e-5);
}
