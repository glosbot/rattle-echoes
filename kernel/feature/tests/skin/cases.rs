// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Volumes that can be calculated by hand.

use crate::shapes::*;
use body::{Shapes, measure, topology};
use geom::{Frame, Surface};
use num::Vec3;
use std::f64::consts::{PI, TAU};

/// The frustum of a pyramid or a cone, from the areas of its ends.
fn frustum(height: f64, one: f64, two: f64) -> f64 {
    height / 3.0 * (one + two + (one * two).sqrt())
}

#[test]
fn a_pyramid_without_its_tip_has_six_flat_faces() {
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), vec![square(5.0)]), (at(8.0), vec![square(3.0)])]);
    near(volume(&body), frustum(8.0, 100.0, 36.0), 1e-9);
    let known = measure(&shapes, &body).expect("simple surfaces");
    near(known.volume, frustum(8.0, 100.0, 36.0), 1e-9);
    let topology = topology(&shapes, &body).expect("simple surfaces");
    assert_eq!((topology.faces.len(), topology.edges.len(), topology.corners.len()), (6, 12, 8));
    assert_eq!(body.mesh.triangles.len(), 12);
}

#[test]
fn two_circles_give_a_cone_however_their_sketches_lie() {
    let turned = Frame::new(Vec3::Z * 7.0, Vec3::Z, v(0.3, 1.0)).expect("a frame");
    let under = Frame::new(Vec3::Z * 7.0, -Vec3::Z, v(-0.3, 1.0)).expect("a frame");
    for place in [at(7.0), turned, under] {
        for (low, high) in [(5.0, 3.0), (3.0, 5.0), (4.0, 4.0)] {
            let mut shapes = Shapes::default();
            let sections = [(at(0.0), vec![circle(Vec3::ZERO, low)]), (place, vec![circle(Vec3::ZERO, high)])];
            let body = solid(&mut shapes, &sections);
            let exact = frustum(7.0, PI * low * low, PI * high * high);
            near(measure(&shapes, &body).expect("simple surfaces").volume, exact, 1e-6 * exact);
            near(volume(&body), exact, 0.0005 * exact);
            assert_eq!(topology(&shapes, &body).expect("simple surfaces").faces.len(), 3);
        }
    }
}

#[test]
fn a_section_without_borders_is_a_tip() {
    let mut shapes = Shapes::default();
    let cone = solid(&mut shapes, &[(at(0.0), vec![circle(Vec3::ZERO, 4.0)]), (at(9.0), vec![])]);
    near(measure(&shapes, &cone).expect("simple surfaces").volume, PI * 16.0 * 3.0, 1e-4);
    let mut shapes = Shapes::default();
    let pyramid = solid(&mut shapes, &[(at(-6.0), vec![]), (at(0.0), vec![square(2.0)])]);
    near(volume(&pyramid), 32.0, 1e-9);
    assert_eq!((pyramid.mesh.points.len(), pyramid.mesh.triangles.len()), (5, 6));
    // Beside the axis it is no round cone, but its volume is the same
    let mut shapes = Shapes::default();
    let tip = Frame { origin: Vec3::new(3.0, 1.0, 9.0), ..Frame::WORLD };
    let skew = solid(&mut shapes, &[(at(0.0), vec![circle(Vec3::ZERO, 4.0)]), (tip, vec![])]);
    near(volume(&skew), PI * 16.0 * 3.0, 0.0005 * PI * 48.0);
    assert!(matches!(shapes.surfaces[0], Surface::Spline(_)));
}

#[test]
fn a_twisted_prism_has_the_volume_of_a_prismatoid() {
    // Between two sections all corners move on lines, so Simpson's rule holds: ends and four times the middle
    let area = |corners: &[Vec3]| -> f64 {
        (0..corners.len()).map(|i| corners[i].cross(corners[(i + 1) % corners.len()]).z / 2.0).sum()
    };
    let low: Vec<Vec3> = (0..4).map(|i| ellipse_points(6.0, 6.0, 0.0, 4)[i]).collect();
    for turn in [0.1, 0.5, PI / 4.0 - 0.01] {
        let high = ellipse_points(4.0, 4.0, turn, 4);
        let middle: Vec<Vec3> = low.iter().zip(&high).map(|(a, b)| (*a + *b) / 2.0).collect();
        let exact = 10.0 / 6.0 * (area(&low) + 4.0 * area(&middle) + area(&high));
        let mut shapes = Shapes::default();
        let body = solid(&mut shapes, &[(at(0.0), vec![polygon(&low)]), (at(10.0), vec![polygon(&high)])]);
        near(volume(&body), exact, 0.0005 * exact);
        assert_eq!(shapes.surfaces.len(), 6);
    }
}

/// Six corners below and six above, in outlines that are not alike. This is the rule that a mesh of Fusion 360 shows: every
/// side is the surface that straight lines from corner to corner span.
#[test]
fn a_loft_between_equal_numbers_of_corners_is_straight_from_corner_to_corner() {
    let low = [(0.0, 0.0), (6.0, 0.0), (6.0, 2.0), (2.0, 2.0), (2.0, 5.0), (0.0, 5.0)].map(|(x, y)| v(x, y));
    let high = [(-1.0, 0.5), (5.0, -1.0), (7.0, 3.0), (3.0, 2.5), (2.0, 7.0), (0.5, 5.0)].map(|(x, y)| v(x, y));
    let up = Vec3::Z * 9.0;
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), vec![polygon(&low)]), (at(9.0), vec![polygon(&high)])]);
    let area = |share: f64| -> f64 {
        let corner = |i: usize| low[i % 6] + (high[i % 6] - low[i % 6]) * share;
        (0..6).map(|i| corner(i).cross(corner(i + 1)).z / 2.0).sum()
    };
    let exact = 9.0 / 6.0 * (area(0.0) + 4.0 * area(0.5) + area(1.0));
    near(measure(&shapes, &body).expect("simple surfaces").volume, exact, 1e-9 * exact);
    let topology = topology(&shapes, &body).expect("simple surfaces");
    assert_eq!((topology.faces.len(), topology.edges.len(), topology.corners.len()), (8, 18, 12));

    let mut seen = 0;
    for surface in &shapes.surfaces {
        let Surface::Spline(side) = surface else { continue };
        let ((u0, u1), (v0, v1)) = (side.domain_u(), side.domain_v());
        let place = |i: usize, share: f64| (low[i % 6] * (1.0 - share)) + (high[i % 6] + up) * share;
        let first = (0..6).find(|&i| (place(i, 0.0) - side.point(u0, v0)).length() < 1e-9).expect("a corner");
        for step in 0..=100 {
            let (along, share) = (0.1 * (step % 10) as f64, 0.01 * step as f64);
            let line = place(first, share) * (1.0 - along) + place(first + 1, share) * along;
            near((side.point(u0 + (u1 - u0) * along, v0 + (v1 - v0) * share) - line).length(), 0.0, 1e-12);
        }
        seen += 1;
    }
    assert_eq!(seen, 6);
}

#[test]
fn a_square_that_turns_past_the_half_goes_on_to_the_next_corner() {
    let mut shapes = Shapes::default();
    let high = ellipse_points(6.0, 6.0, PI / 2.0 + 0.05, 4);
    let low = polygon(&ellipse_points(6.0, 6.0, 0.0, 4));
    let body = solid(&mut shapes, &[(at(0.0), vec![low]), (at(10.0), vec![polygon(&high)])]);
    // Turned by 0.05 only; turned by 1.62 it would be much thinner in the middle
    assert!(volume(&body) > 0.998 * 720.0, "{}", volume(&body));
}

#[test]
fn a_rounded_plate_that_grows_evenly_is_a_frustum() {
    let one = rounded(v(-5.0, -3.0), v(5.0, 3.0), 1.0);
    let two = rounded(v(-10.0, -6.0), v(10.0, 6.0), 2.0);
    let area = 60.0 - (4.0 - PI);
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &[(at(0.0), vec![one]), (at(4.0), vec![two])]);
    let exact = frustum(4.0, area, 4.0 * area);
    near(volume(&body), exact, 0.0005 * exact);
    // Its round corners are no round cones, so with the lines between them they are one smooth face
    assert_eq!(shapes.surfaces.len(), 3);
}

#[test]
fn three_equal_circles_give_a_cylinder() {
    let mut shapes = Shapes::default();
    let sections: Vec<_> = [0.0, 3.0, 11.0].iter().map(|z| (at(*z), vec![circle(v(1.0, 2.0), 4.0)])).collect();
    let body = solid(&mut shapes, &sections);
    let exact = PI * 16.0 * 11.0;
    near(volume(&body), exact, 0.0005 * exact);
    let Surface::Spline(side) = &shapes.surfaces[0] else { panic!("no spline") };
    for i in 0..=50 {
        for j in 0..=10 {
            let p = side.point(i as f64 / 50.0, j as f64 / 10.0);
            near((p - Vec3::new(1.0, 2.0, p.z)).length(), 4.0, 1e-12);
        }
    }
}

#[test]
fn three_circles_give_the_body_of_a_turned_parabola() {
    // The outer sections are equal, so the middle one lies at v = 1/2, and radius and height are parabolas of v
    let (end, middle, height) = (3.0, 5.0, 12.0);
    let sections: Vec<_> = [(0.0, end), (height / 2.0, middle), (height, end)]
        .iter()
        .map(|(z, r)| (at(*z), vec![circle(Vec3::ZERO, *r)]))
        .collect();
    let mut shapes = Shapes::default();
    let body = solid(&mut shapes, &sections);
    // r = end + 4 (middle - end) (v - v²); its square from 0 to 1
    let rise = 4.0 * (middle - end);
    let exact = PI * height * (end * end + 2.0 * end * rise / 6.0 + rise * rise / 30.0);
    near(volume(&body), exact, 0.0005 * exact);
}

#[test]
fn a_ring_of_circles_goes_around_without_ends() {
    let (ring, tube) = (10.0, 2.0);
    let mut last = f64::INFINITY;
    for count in [6, 12, 24, 48] {
        let place = |i: usize| {
            let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
            Frame::new(v(ring * cos, ring * sin), v(-sin, cos), v(cos, sin)).expect("a frame")
        };
        let sections: Vec<_> = (0..count).map(|i| (place(i), vec![circle(Vec3::ZERO, tube)])).collect();
        let mut shapes = Shapes::default();
        let body = through(&mut shapes, &sections, true, true).expect("a closed loft");
        sound(&shapes, &body);
        assert_eq!(shapes.surfaces.len(), 1);
        let Surface::Spline(side) = &shapes.surfaces[0] else { panic!("no spline") };
        // Half way between two sections: the mean of both, and an eighth of the difference of their directions
        let h = TAU / count as f64;
        let share = (h / 2.0).cos() + h.sin() * (h / 2.0).sin() / 4.0;
        for i in 0..count {
            for u in [0.0, 0.3, 0.8] {
                let (at, half) =
                    (side.point(u, i as f64 / count as f64), side.point(u, (i as f64 + 0.5) / count as f64));
                near(half.x.hypot(half.y), share * at.x.hypot(at.y), 1e-9);
            }
        }
        let off = (volume(&body) / (2.0 * PI * PI * ring * tube * tube) - 1.0).abs();
        assert!(off < last, "{count} sections: {off}");
        last = off;
    }
    assert!(last < 0.0015, "{last}");
}

#[test]
fn holes_go_through() {
    let borders = |outer: f64, inner: f64| {
        let small = reversed(&circle(v(outer - 1.5, 0.0), 0.5));
        let large = reversed(&circle(v(0.0, 0.0), inner));
        vec![small, circle(Vec3::ZERO, outer), large]
    };
    let mut shapes = Shapes::default();
    let sections = [(at(0.0), borders(6.0, 3.0)), (at(5.0), borders(5.0, 2.0))];
    let body = solid(&mut shapes, &sections);
    let exact = frustum(5.0, 36.0 * PI, 25.0 * PI) - frustum(5.0, 9.0 * PI, 4.0 * PI) - 5.0 * PI / 4.0;
    near(volume(&body), exact, 0.0005 * exact);
    // The small hole leans, so it is no cylinder
    assert_eq!(shapes.surfaces.len(), 5);
}

#[test]
fn open_outlines_give_a_sheet() {
    let mut shapes = Shapes::default();
    let bent = |size: f64| vec![border(vec![line(v(0.0, 0.0), v(size, 0.0)), line(v(size, 0.0), v(size, size))])];
    // The second one is walked the other way
    let back = vec![reversed(&bent(4.0)[0])];
    let body = through(&mut shapes, &[(at(0.0), bent(4.0)), (at(3.0), back)], false, false).expect("a sheet");
    sound(&shapes, &body);
    assert!(!body.solid);
    near(size(&body.mesh).area, 24.0, 1e-9);
    assert_eq!((body.mesh.points.len(), body.mesh.triangles.len(), shapes.surfaces.len()), (6, 4, 2));

    // Closed outlines without ends
    let mut shapes = Shapes::default();
    let sections = [(at(0.0), vec![circle(Vec3::ZERO, 5.0)]), (at(4.0), vec![circle(Vec3::ZERO, 2.0)])];
    let body = through(&mut shapes, &sections, false, false).expect("a sheet");
    near(size(&body.mesh).area, PI * 7.0 * 5.0, 0.001 * PI * 35.0);
    assert_eq!(shapes.surfaces.len(), 1);
}

#[test]
fn the_same_sections_give_the_same_bits() {
    let sections: Vec<_> = (0..5)
        .map(|i| (at(3.0 * i as f64), vec![closed_spline(&ellipse_points(4.0, 2.0, 0.2 * i as f64, 16))]))
        .collect();
    let (mut one, mut two) = (Shapes::default(), Shapes::default());
    let bodies = [solid(&mut one, &sections), solid(&mut two, &sections)];
    assert_eq!(bodies[0], bodies[1]);
    assert_eq!(one.surfaces, two.surfaces);
}
