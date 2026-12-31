// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings whose radius is larger than that of the corner around which they run. The volumes and faces are worked
//! out by hand. Below the depth where the two cylinders cross in a mitre, the corner is a part of a torus whose tube
//! reaches beyond its axis.

mod branching;
mod chains;
mod lids;
mod second;
mod touching;

use crate::parts::*;
use crate::rounds::{lost, takes};
use geom::{Frame, Segment, Surface};
use num::Fault;
use std::f64::consts::PI;

const TOP: f64 = 10.0;

/// The area of the plate of 20 x 30 with corners of the radius `corner`, its outline moved inwards by s. From s =
/// `corner` on the corners are sharp.
fn size(corner: f64) -> impl Fn(f64) -> f64 {
    move |s| (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (4.0 - PI) * (corner - s).max(0.0).powi(2)
}

fn plate(corner: f64) -> Part {
    Part::prism(&[rounded(20.0, 30.0, corner)], 0.0, TOP)
}

/// The radii of the ring and of the tube of each torus.
fn tori(part: &Part) -> Vec<(f64, f64)> {
    let surfaces = part.topology.faces.iter().map(|face| &part.shapes.surfaces[face.surface as usize]);
    let mut found: Vec<(f64, f64)> = surfaces
        .filter_map(|surface| match surface {
            Surface::Torus { major, minor, .. } => Some((*major, *minor)),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// Rounds all of the upper rim and compares the volume with the sum over the outline.
#[track_caller]
fn round_rim(corner: f64, radius: f64) -> (Part, Part) {
    let mut part = plate(corner);
    let edges = part.edges(|p| p.z == TOP);
    assert_eq!(edges.len(), 8);
    let done = part.round(edges, radius);
    takes(&part, &done, lost(radius, size(corner)));
    (part, done)
}

#[test]
fn around_corners_of_a_smaller_radius() {
    // The first four numbers were given beforehand, apart from the formula in `size`.
    let table = [
        (3.0, 1.0, Some(20.053703)),
        (3.0, 3.0, Some(175.061990)),
        (3.0, 4.0, Some(306.384350)),
        (1.0, 4.0, Some(316.646092)),
        (3.0, 5.0, None),
        (3.0, 9.0, None),
    ];
    for (corner, radius, number) in table {
        if let Some(number) = number {
            let by_hand = lost(radius, size(corner));
            assert!((by_hand - number).abs() < 3e-6, "{by_hand}, on the page {number}");
        }
        let (_, done) = round_rim(corner, radius);
        let spheres = if radius == corner { 4 } else { 0 };
        assert_eq!(done.round_faces(), [6, 8, spheres, 4 - spheres], "corners {corner}, rounding {radius}");
        // The ring of each torus is as far from the corner as the two radii differ.
        for (major, minor) in tori(&done) {
            assert!((major - (corner - radius).abs()).abs() < 1e-9 && (minor - radius).abs() < 1e-9);
        }
    }
}

#[test]
fn no_step_where_the_radius_passes_that_of_the_corner() {
    let corner = 3.0;
    let volume = |radius: f64| round_rim(corner, radius).1.volume();
    let at = volume(corner);
    for radius in [corner + 1e-7, corner - 1e-7] {
        let got = volume(radius);
        assert!((got - at).abs() < 1e-4, "{got} at {radius}, {at} at {corner}");
    }
    for over in [1e-5, 1e-4, 1e-3, 1e-2] {
        volume(corner + over);
    }
}

#[test]
fn the_floor_of_a_pocket_gets_the_same_volume() {
    for (corner, radius) in [(3.0, 4.0), (1.0, 4.0), (3.0, 5.0)] {
        let mut shapes = body::Shapes::default();
        let block = prism(&mut shapes, &[rectangle(40.0, 50.0)], 0.0, 10.0);
        let room = prism(&mut shapes, &[rounded(20.0, 30.0, corner)], 3.0, 10.0);
        let body = body::cut(&shapes, &block, &[&room]).unwrap();
        let mut part = Part::new(shapes, body);
        let edges = part.edges(|p| p.z == 3.0);
        assert_eq!(edges.len(), 8);
        assert_eq!(part.chosen(&edges, radius), 1);
        let done = part.round(edges, radius);
        takes(&part, &done, -lost(radius, size(corner)));
        assert_eq!(done.round_faces(), [11, 8, 0, 4], "corners {corner}, floor {radius}");
        for (major, minor) in tori(&done) {
            assert!((major - (radius - corner)).abs() < 1e-9 && (minor - radius).abs() < 1e-9);
        }
    }
}

#[test]
fn corners_of_two_radii_one_larger_and_one_smaller() {
    let corners = [(-10.0, -15.0, 1.0), (10.0, -15.0, 6.0), (10.0, 15.0, 1.0), (-10.0, 15.0, 6.0)];
    let (border, area, _) = soft(&corners);
    let radius = 4.0;
    let size = |s: f64| {
        let left_out: f64 = corners.iter().map(|corner| (corner.2 - s).max(0.0).powi(2)).sum();
        (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (1.0 - PI / 4.0) * left_out
    };
    assert!((size(0.0) - area).abs() < 1e-9);
    let mut part = Part::prism(&[border], 0.0, TOP);
    let edges = part.edges(|p| p.z == TOP);
    assert_eq!(edges.len(), 8);
    assert_eq!(part.chosen(&edges, radius), 1);
    let done = part.round(edges, radius);
    takes(&part, &done, lost(radius, size));
    assert_eq!(done.round_faces(), [6, 8, 0, 4]);
    let found = tori(&done);
    for ((major, minor), wanted) in found.into_iter().zip([2.0, 2.0, 3.0, 3.0]) {
        assert!((major - wanted).abs() < 1e-9 && (minor - radius).abs() < 1e-9, "{major}, {minor}");
    }
}

/// A triangle with rounded corners. Its outline moved inwards by s has sharp corners from s = corner on. Then it is
/// the inset of the sharp triangle, which is a smaller one of the same shape: each side moves by s, so it scales
/// with 1 - s / (radius of the circle inside).
#[test]
fn corners_that_are_not_square() {
    let (corner, radius) = (1.0, 3.0);
    let points = [(0.0, 0.0), (30.0, 0.0), (12.0, 20.0)];
    let (border, area, _) = soft(&points.map(|(x, y)| (x, y, corner)));
    let sides: [f64; 3] = std::array::from_fn(|i| {
        let (a, b): ((f64, f64), (f64, f64)) = (points[i], points[(i + 1) % 3]);
        (b.0 - a.0).hypot(b.1 - a.1)
    });
    let sharp: f64 = 300.0;
    let inside = 2.0 * sharp / sides.iter().sum::<f64>();
    // tan(t / 2) - t / 2 over the turns t of the corners, which add up to a full turn.
    let bent: f64 = (0..3)
        .map(|i| {
            let [a, b, c] = [i + 2, i, i + 1].map(|k: usize| points[k % 3]);
            let (p, q) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
            let turn = (p.0 * q.1 - p.1 * q.0).atan2(p.0 * q.0 + p.1 * q.1);
            (turn / 2.0).tan() - turn / 2.0
        })
        .sum();
    let size = |s: f64| sharp * (1.0 - s / inside).powi(2) - (corner - s).max(0.0).powi(2) * bent;
    assert!((size(0.0) - area).abs() < 1e-9, "{area}");
    let mut part = Part::prism(&[border], 0.0, TOP);
    let edges = part.edges(|p| p.z == TOP);
    assert_eq!(edges.len(), 6);
    assert_eq!(part.chosen(&edges, radius), 1);
    let done = part.round(edges, radius);
    takes(&part, &done, lost(radius, size));
    assert_eq!(done.round_faces(), [5, 6, 0, 3]);
    for (major, minor) in tori(&done) {
        assert!((major - (radius - corner)).abs() < 1e-9 && (minor - radius).abs() < 1e-9);
    }
}

#[test]
fn a_radius_larger_than_the_wall_is_high_is_refused() {
    let mut part = plate(3.0);
    let edges = part.edges(|p| p.z == TOP);
    assert_eq!(part.try_round(edges, 10.5).err().expect("no room").fault, Fault::Refused);
    let mut disc = Part::prism(&[circle(0.0, 0.0, 5.0)], 0.0, TOP);
    let rim = disc.edges(|p| p.z == TOP);
    assert_eq!(disc.try_round(rim, 5.5).err().expect("no room").fault, Fault::Refused);
}

/// On a higher plate the roundings of the two long sides overlap and leave a ridge between them, as they do on a plate
/// with sharp corners. Where the outline has moved in by half of the plate, nothing is left.
#[test]
fn roundings_wider_than_half_of_the_plate_leave_a_ridge() {
    for (corner, faces) in [(0.0, [1, 4, 0, 0]), (3.0, [1, 8, 0, 4])] {
        let border = if corner == 0.0 { rectangle(20.0, 30.0) } else { rounded(20.0, 30.0, corner) };
        let mut part = Part::prism(&[border], 0.0, 12.0);
        let edges = part.edges(|p| p.z == 12.0);
        let done = part.round(edges, 10.5);
        let left = |s: f64| if s < 10.0 { size(corner)(s) } else { 0.0 };
        takes(&part, &done, lost(10.5, left));
        let sides = done.round_faces();
        assert_eq!([sides[0] - 4, sides[1], sides[2], sides[3]], faces, "corners {corner}");
    }
}

#[test]
fn the_rule_is_chosen_only_beyond_the_corner_radius() {
    let part = plate(3.0);
    let edges = part.edges(|p| p.z == TOP);
    for (radius, count) in [(1.0, 0), (3.0, 0), (4.0, 1), (9.0, 1)] {
        assert_eq!(part.chosen(&edges, radius), count, "rounding {radius}");
    }
}

#[test]
fn tilted_in_space_and_twice_the_same() {
    let (corner, radius) = (3.0, 4.0);
    let place = Frame::new(v(100.0, -50.0, 20.0), v(1.0, 2.0, 3.0), v(1.0, 1.0, -1.0)).unwrap();
    let run = || {
        let mut shapes = body::Shapes::default();
        let body = placed(&mut shapes, place, &[rounded(20.0, 30.0, corner)], 0.0, TOP);
        let mut part = Part::new(shapes, body);
        let edges = part.edges(|p| (place.local(p).z - TOP).abs() < 1e-6);
        assert_eq!(edges.len(), 8);
        let done = part.round(edges, radius);
        takes(&part, &done, lost(radius, size(corner)));
        assert_eq!(done.round_faces(), [6, 8, 0, 4]);
        done.body
    };
    assert_eq!(run(), run());
}

/// One upright edge of the plate is round with 3 mm, the others are sharp and rounded in the same step. So the rim has
/// balls in three corners, and the fourth is the one that is smaller than the rounding.
#[test]
fn beside_corners_with_a_ball() {
    let sharp = polygon(&[(-7.0, -15.0), (10.0, -15.0), (10.0, 15.0), (-10.0, 15.0), (-10.0, -12.0)]);
    let mut border: Vec<Segment> = sharp.into_iter().map(|(_, piece)| piece).collect();
    border[4] = arc(-7.0, -12.0, 3.0, PI, 1.5 * PI);
    let mut part = Part::prism(&[outline(border)], 0.0, TOP);
    let edges = part.edges(|p| p.z == TOP || p.z == TOP / 2.0 && p.x.abs() == 10.0 && p.y.abs() == 15.0);
    assert_eq!(edges.len(), 8);
    for (radius, faces) in [(2.0, [6, 8, 3, 1]), (3.0, [6, 8, 4, 0]), (4.0, [6, 8, 3, 1])] {
        let size = |s: f64| {
            let left_out = (3.0 - s).max(0.0).powi(2) + 3.0 * (radius - s).max(0.0).powi(2);
            (20.0 - 2.0 * s) * (30.0 - 2.0 * s) - (1.0 - PI / 4.0) * left_out
        };
        let upright = 3.0 * TOP * (1.0 - PI / 4.0) * radius * radius;
        let done = part.round(edges.clone(), radius);
        takes(&part, &done, upright + lost(radius, size));
        assert_eq!(done.round_faces(), faces, "{radius}");
    }
    assert_eq!(part.try_round(edges, 3.001).err().expect("not written yet").fault, Fault::Missing);
}

/// The torus whose tube reaches beyond its own axis, alone: a place on the far side, the nearest place from inside and
/// from outside, and the way out of the tube.
#[test]
fn the_surface_of_such_a_corner() {
    let (major, minor) = (1.0, 4.0);
    let surface = Surface::Torus { frame: Frame::WORLD, major, minor };
    for turn in [0.3, 2.0, 4.5] {
        for up in [0.1, 0.7, 1.2] {
            // Seen from the middle of the tube at the angle `turn`, the way leads over the axis to the other side
            let (out, high) = (v(-f64::cos(turn), -f64::sin(turn), 0.0), v(0.0, 0.0, 1.0));
            let way = out * f64::cos(up) + high * f64::sin(up);
            let middle = out * -major;
            let on = middle + way * minor;
            // Further away the other half of the tube may be nearer
            for off in [-0.1, 0.0, 0.1] {
                let foot = surface.nearest(on + way * off);
                assert!((surface.point(foot.u, foot.v) - on).length() < 1e-12);
                assert!((foot.distance.abs() - f64::abs(off)).abs() < 1e-12);
                let normal = surface.normal(foot.u, foot.v).expect("a direction");
                assert!((normal - way).length() < 1e-12);
            }
        }
    }
}
