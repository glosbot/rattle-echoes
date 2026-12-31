// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Where the skin begins on outlines without corners: where it twists least, wherever the outlines begin.

use crate::shapes::*;
use crate::ways::{made, same, turned};
use body::section;
use feature::LoftWays;
use geom::Frame;
use num::Vec3;
use sketch::Border;
use std::f64::consts::{PI, TAU};

/// A circle that begins at an angle.
fn round(radius: f64, start: f64) -> Border {
    border(vec![arc(Vec3::ZERO, radius, start, start + TAU)])
}

/// A block with round corners whose first curve is the one with this number.
fn block(first: usize) -> Border {
    let mut pieces: Vec<_> = rounded(v(-15.0, -8.0), v(15.0, 8.0), 3.0).into_iter().map(|(_, piece)| piece).collect();
    pieces.rotate_left(first);
    border(pieces)
}

/// The points in which the skin halfway up meets rays from the axis.
fn halfway(sections: &[(Frame, Vec<Border>)], height: f64) -> Vec<f64> {
    let (shapes, body, _) = made("a loft", |shapes| through(shapes, sections, false, true));
    let areas = section(&shapes, &body, &at(height / 2.0)).expect("a section");
    let pieces: Vec<_> = areas.iter().flat_map(|area| area.borders.iter().flatten()).map(|(_, piece)| piece).collect();
    let ray = |i: usize| {
        let (sin, cos) = (i as f64 / 24.0 * TAU).sin_cos();
        let far = v(cos, sin);
        // Halving between two places on both sides of the ray
        let side = |p: Vec3| far.cross(p).z;
        pieces.iter().find_map(|piece| {
            let place = |k: usize| piece.start + (piece.end - piece.start) * k as f64 / 200.0;
            let point = |t: f64| piece.curve.point(t);
            let k = (0..200).find(|&k| {
                let (a, b) = (point(place(k)), point(place(k + 1)));
                side(a) <= 0.0 && side(b) > 0.0 && a.dot(far) > 0.0
            })?;
            let (mut low, mut high) = (place(k), place(k + 1));
            for _ in 0..60 {
                let half = (low + high) / 2.0;
                if side(point(half)) <= 0.0 { low = half } else { high = half }
            }
            Some(point(low).dot(far))
        })
    };
    (0..24).map(|i| ray(i).expect("a point on each ray")).collect()
}

#[test]
fn where_the_outlines_begin_decides_nothing() {
    let mut known: Option<Vec<f64>> = None;
    for (first, start) in [(0, 0.0), (3, 0.0), (0, 2.0), (6, 5.1), (1, 0.001)] {
        let found = halfway(&[(at(0.0), vec![block(first)]), (at(20.0), vec![round(6.0, start)])], 20.0);
        // Both outlines are the same seen in a mirror, and so is the skin. It follows each of them within 0.00001 mm
        for i in 0..24 {
            let other = found[(12 - i + 24) % 24];
            assert!((found[i] - other).abs() < 3e-5, "{first} {start}: {} and {other}", found[i]);
        }
        let known = known.get_or_insert_with(|| found.clone());
        for (a, b) in found.iter().zip(known.iter()) {
            assert!((a - b).abs() < 3e-5, "{first} {start}: {a} instead of {b}");
        }
    }
}

/// The same for outlines with corners: whichever corner is the first of each, a square goes straight over into a smaller one
/// that is turned a little, and into a triangle.
#[test]
fn whichever_corner_comes_first() {
    let shape = |count: usize, radius: f64, turn: f64, first: usize| {
        let corner = |i: usize| {
            let (sin, cos) = (((i + first) % count) as f64 / count as f64 * TAU + turn).sin_cos();
            v(radius * cos, radius * sin)
        };
        let corners: Vec<Vec3> = (0..count).map(corner).collect();
        border((0..count).map(|i| line(corners[i], corners[(i + 1) % count])).collect())
    };
    let volume = |one: Border, two: Border, ruled: bool| {
        let sections = [(at(0.0), vec![one]), (at(12.0), vec![two])];
        let ways = LoftWays { ruled, ..LoftWays::default() };
        made("a loft from corner to corner", |shapes| with(shapes, &sections, false, &ways)).2.volume
    };
    // Corners that move on straight lines: halfway up the square has the mean of two turned ones as its corner
    let turn = 0.4f64;
    let middle = (100.0 + 36.0 + 2.0 * 60.0 * turn.cos()) / 4.0;
    let right = 12.0 / 6.0 * 2.0 * (100.0 + 4.0 * middle + 36.0);
    for first in 0..4 {
        for other in 0..4 {
            for ruled in [false, true] {
                let found = volume(shape(4, 10.0, 0.3, first), shape(4, 6.0, 0.3 + turn, other), ruled);
                same("from square to square", found, right, 1e-9);
            }
        }
    }
    let known = volume(shape(4, 10.0, 0.3, 0), shape(3, 6.0, 0.5, 0), true);
    for (first, other) in [(1, 0), (2, 1), (0, 2), (3, 1)] {
        let found = volume(shape(4, 10.0, 0.3, first), shape(3, 6.0, 0.5, other), true);
        same("from square to triangle", found, known, 1e-9);
    }
}

/// A square with round corners goes from side to side and from corner to corner, although less twist would lead from its
/// sides into its corners. All points move on straight lines between two like outlines of which one is turned, so halfway
/// up stands the same outline, turned by half the angle and smaller by its cosine.
#[test]
fn sides_go_to_sides() {
    let height = 20.0;
    for turn in [30f64, -30.0, 40.0, 10.0] {
        for round in [0.5, 1.6, 3.5] {
            for first in [0, 1, 4, 7] {
                let mut pieces: Vec<_> =
                    rounded(v(-4.0, -4.0), v(4.0, 4.0), round).into_iter().map(|(_, piece)| piece).collect();
                let below = border(pieces.clone());
                pieces.rotate_left(first);
                let above = turned(&border(pieces), turn.to_radians());
                let sections = [(at(0.0), vec![below]), (at(height), vec![above])];
                let (_, _, sizes) = made("a turned column", |shapes| through(shapes, &sections, false, true));
                let area = 64.0 - (4.0 - PI) * round * round;
                let middle = (turn.to_radians() / 2.0).cos().powi(2);
                let name = format!("turned by {turn}, corners {round}, from piece {first}");
                same(&name, sizes.volume, area * height / 6.0 * (2.0 + 4.0 * middle), 1e-6);
            }
        }
    }
}

/// An outline that turns a little turns the skin a little: halfway up by about half as much. Only a ray that meets a
/// round corner slants to the outline, so a point runs along it by less than the outline moves.
#[test]
fn a_small_change_stays_small() {
    let sections = |turn: f64, wide: f64| {
        let top: Vec<Vec3> = ellipse_points(wide, 7.0, turn, 16);
        [(at(0.0), vec![block(0)]), (at(20.0), vec![closed_spline(&top)])]
    };
    let before = halfway(&sections(0.2, 9.0), 20.0);
    for (turn, wide, most) in [(0.2 + 1e-3, 9.0, 0.03), (0.2, 9.0 + 1e-2, 0.03), (0.2 - 1e-5, 9.0, 4e-4)] {
        let after = halfway(&sections(turn, wide), 20.0);
        for (a, b) in before.iter().zip(&after) {
            assert!((a - b).abs() < most, "{turn} {wide}: {a} and {b}");
        }
    }
}

/// One line names the start. Between two equal circles of which one is turned the area halfway is smaller by the square
/// of the cosine of half the angle.
#[test]
fn the_caller_names_the_start() {
    let (radius, height) = (10.0, 30.0);
    let sections = [(at(0.0), vec![round(radius, 0.0)]), (at(height), vec![round(radius, 1.0)])];
    let (_, _, sizes) = made("a cylinder", |shapes| through(shapes, &sections, false, true));
    same("a cylinder", sizes.volume, PI * radius * radius * height, 1e-9);
    for angle in [0.3f64, -0.7, 1.5] {
        let line = [vec![v(radius, 0.0), v(radius * angle.cos(), radius * angle.sin()) + Vec3::Z * height]];
        let ways = LoftWays { joined: &line, ..LoftWays::default() };
        let (_, _, sizes) = made("a named start", |shapes| with(shapes, &sections, false, &ways));
        let middle = (angle / 2.0).cos().powi(2);
        same("a named start", sizes.volume, PI * radius * radius * height / 6.0 * (2.0 + 4.0 * middle), 1e-7);
    }
}

/// A ring of ovals that lead back to their beginning turned by half: they come back to the first one, and the skin is
/// the same wherever each of them begins.
#[test]
fn a_ring_that_comes_back() {
    let volume = |first: usize| {
        let place = |i: usize| {
            let (sin, cos) = (i as f64 / 9.0 * TAU).sin_cos();
            Frame::new(v(30.0 * cos, 30.0 * sin), v(-sin, cos), v(cos, sin)).expect("a frame")
        };
        let oval = |i: usize| {
            let mut points = ellipse_points(6.0, 4.0, 0.0, 12);
            points.rotate_left(first * i % 12);
            turned(&closed_spline(&points), i as f64 / 9.0 * PI)
        };
        let sections: Vec<_> = (0..9).map(|i| (place(i), vec![oval(i)])).collect();
        made("a ring of ovals", |shapes| through(shapes, &sections, true, true)).2.volume
    };
    let known = volume(0);
    // Pappus, as if there were no sections: between them the skin leaves that ring a little
    same("a ring of ovals", known, TAU * 30.0 * PI * 24.0, 0.01);
    for first in [1, 5, 7] {
        same("a ring of ovals that begin elsewhere", volume(first), known, 1e-6);
    }
}
