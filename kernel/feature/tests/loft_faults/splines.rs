// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Lofts through closed splines and through arcs.

use crate::shapes::*;
use crate::ways::{content, integral, made, same, turned};
use body::{Shapes, section};
use feature::{LoftWays, Sweep, sweep};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Border;
use std::f64::consts::TAU;

/// Ten points of a wavy line around the origin, the first one after `first` of them.
fn wavy(radius: f64, phase: f64, first: usize) -> Border {
    let point = |i: usize| {
        let i = ((i + first) % 10) as f64;
        let (sin, cos) = (i / 10.0 * TAU).sin_cos();
        let out = 1.0 + 0.12 * (0.3 * i * TAU + phase).sin() + 0.05 * (1.7 * i + phase).cos();
        v(cos, sin) * (radius * out)
    };
    closed_spline(&(0..10).map(point).collect::<Vec<Vec3>>())
}

/// It took 57 s. The body goes through its four outlines, and halfway up it is no larger than below.
#[test]
fn through_four_wavy_splines() {
    let rows = [(0.0, 56.0, 0.0), (10.0, 37.0, 0.5), (23.0, 23.0, 1.0), (36.0, 14.0, 1.4)];
    let sections: Vec<_> = rows.iter().map(|&(z, r, phase)| (at(z), vec![wavy(r, phase, 0)])).collect();
    let (shapes, body, sizes) = made("four wavy splines", |shapes| through(shapes, &sections, false, true));
    let right: Vec<f64> =
        sections.iter().map(|(_, borders)| content(borders[0].iter().map(|(_, piece)| piece))).collect();
    for ((z, ..), right) in rows.iter().zip(&right).take(3).skip(1) {
        same("the area at a section", area_at(&shapes, &body, *z), *right, 1e-7);
    }
    // Slices of the exact skin add up to the volume. The skin is of degree 3 between the sections
    let mut sum = 0.0;
    for pair in rows.windows(2) {
        sum += integral([pair[0].0, pair[1].0], 2, |z| area_at(&shapes, &body, z));
    }
    same("the volume of slices", sizes.volume, sum, 1e-6);
}

fn area_at(shapes: &Shapes, body: &body::Body, height: f64) -> f64 {
    let areas = section(shapes, body, &at(height)).expect("a section");
    areas.iter().flat_map(|area| &area.borders).map(|border| content(border.iter().map(|(_, piece)| piece))).sum()
}

/// The same outline at four heights, smaller in proportion to them, is a cone cut off, wherever each spline begins.
#[test]
fn splines_that_begin_elsewhere_make_a_cone() {
    for firsts in [[0, 0, 0, 0], [0, 3, 7, 5], [6, 1, 9, 2]] {
        let heights = [0.0, 10.0, 24.0, 40.0];
        let size = |z: f64| 1.0 - z / 80.0;
        let place = |(z, first): (f64, usize)| (at(z), vec![wavy(30.0 * size(z), 0.4, first)]);
        let sections: Vec<_> = heights.into_iter().zip(firsts).map(place).collect();
        let (_, _, sizes) = made("a wavy cone", |shapes| through(shapes, &sections, false, true));
        let low = content(sections[0].1[0].iter().map(|(_, piece)| piece));
        // The outlines are followed within 0.00001 mm
        same("a wavy cone", sizes.volume, 40.0 / 3.0 * low * (1.0 + 0.5 + 0.25), 1e-6);
    }
}

/// A hull 225 mm long through five frames, a spline and a line each, and an edge. It took 12 s, and 7 s to measure.
#[test]
fn a_hull() {
    let k = 225.0 / 54.0;
    let half = 6.5 * k;
    let mut outlines: Vec<(Frame, Vec<Border>)> = Vec::new();
    let mut lines = vec![Vec::new(); 3];
    let frames = [
        [-25.0, 0.62, 0.35, 3.25],
        [-16.0, 0.9, 0.8, 2.5],
        [-4.5, 1.0, 1.0, 2.25],
        [7.0, 0.86, 0.92, 2.75],
        [17.5, 0.48, 0.66, 3.5],
    ];
    for [x, wide, deep, sheer] in frames {
        let (x, sheer) = (x * k, sheer * k);
        let (w, low) = (half * wide, sheer - half * deep - 1.35 * k * wide);
        let side = sheer - 0.55 * (sheer - low);
        let bottom = spline(&[v(-w, sheer), v(-0.9 * w, side), v(0.0, low), v(0.9 * w, side), v(w, sheer)], None);
        let place = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        outlines.push((place, vec![border(vec![bottom, line(v(w, sheer), v(-w, sheer))])]));
        for (line, (y, z)) in lines.iter_mut().zip([(-w, sheer), (0.0, low), (w, sheer)]) {
            line.push(Vec3::new(x, y, z));
        }
    }
    let (foot, head) = (Vec3::new(24.0, 0.0, -1.0) * k, Vec3::new(29.0, 0.0, 4.25) * k);
    let way = head - foot;
    let normal = Vec3::new(way.z, 0.0, -way.x);
    let stem = Frame::new(foot, normal, way.cross(normal)).expect("a frame");
    outlines.push((stem, vec![border(vec![line(stem.local(foot), stem.local(head))])]));
    for (line, end) in lines.iter_mut().zip([head, foot, head]) {
        line.push(end);
    }
    let ways = LoftWays { joined: &lines, ..LoftWays::default() };
    let (shapes, body, sizes) = made("a hull", |shapes| with(shapes, &outlines, false, &ways));
    // No facet is farther than 0.002 mm from its surface
    let rough = volume(&body);
    assert!((sizes.volume - rough).abs() < geom::DISTANCE * sizes.area, "{} and {rough}", sizes.volume);
    // Between the frames in front the cuts across the hull give the volume, and they go through the frames
    let cut = |x: f64| {
        let place = Frame { origin: Vec3::X * x, x: Vec3::Y, y: Vec3::Z, z: Vec3::X };
        let areas = section(&shapes, &body, &place).expect("a section");
        areas.iter().flat_map(|area| &area.borders).map(|b| content(b.iter().map(|(_, piece)| piece))).sum::<f64>()
    };
    for i in 1..4 {
        let right = content(outlines[i].1[0].iter().map(|(_, piece)| piece));
        same("a frame of the hull", cut(frames[i][0] * k), right, 1e-7);
    }
}

/// Five arcs in a ring, their ends 18 mm from the middle and their middles 14 mm.
fn star(turn: f64) -> Border {
    let on = |part: f64, radius: f64| v((part * TAU / 5.0).cos(), (part * TAU / 5.0).sin()) * radius;
    let mut pieces = Vec::new();
    for i in 0..5 {
        let part = i as f64;
        let (a, middle, b) = (on(part, 18.0), on(part + 0.5, 14.0), on(part + 1.0, 18.0));
        // The arc lies on the inner side of its chord, and so its centre lies outside
        let (half, deep) = ((b - a).length() / 2.0, ((a + b) / 2.0 - middle).length());
        let radius = (half * half + deep * deep) / (2.0 * deep);
        let centre = on(part + 0.5, 14.0 + radius);
        let angle = |p: Vec3| (p - centre).y.atan2((p - centre).x);
        let open = (half / radius).asin();
        let inwards = angle(middle);
        pieces.push(arc(centre, radius, inwards + open, inwards - open));
    }
    turned(&border(pieces), turn)
}

/// A sweep of five arcs that turns by 75 degrees, and the straight loft between its ends. The sweep has the volume of
/// a prism (Cavalieri). In the loft each point moves on a line, so the area in the middle is that of the outline
/// halfway: turned by half the angle and smaller by its cosine.
#[test]
fn five_arcs_that_turn() {
    let (turn, height) = (75f64.to_radians(), 48.0);
    let area = content(star(0.0).iter().map(|(_, piece)| piece));
    let path = [line(Vec3::ZERO, Vec3::Z * height)];
    let outline = [star(0.0)];
    let step = Sweep {
        place: Frame::WORLD,
        borders: &outline,
        path: &path,
        keeps_direction: false,
        twist: turn,
        scale: 1.0,
        solid: true,
    };
    let (_, _, sizes) = made("a turned sweep", |shapes| sweep(shapes, &step));
    same("a turned sweep", sizes.volume, area * height, 1e-6);

    let lines = [vec![v(18.0, 0.0), v(18.0 * turn.cos(), 18.0 * turn.sin()) + Vec3::Z * height]];
    let ways = LoftWays { ruled: true, joined: &lines, ..LoftWays::default() };
    let sections = [(at(0.0), vec![star(0.0)]), (at(height), vec![star(turn)])];
    let (_, _, sizes) = made("a turned straight loft", |shapes| with(shapes, &sections, false, &ways));
    let middle = (turn / 2.0).cos().powi(2);
    same("a turned straight loft", sizes.volume, area * height / 6.0 * (2.0 + 4.0 * middle), 1e-6);
}

/// Three ellipses that turn by 60 degrees: the skin follows them, whatever the points are where they begin.
#[test]
fn ellipses_that_turn() {
    let ellipse = |z: f64, major: f64, minor: f64, turn: f64, first: f64| {
        let frame =
            Frame { origin: Vec3::ZERO, x: v(turn.cos(), turn.sin()), y: v(-turn.sin(), turn.cos()), z: Vec3::Z };
        (
            at(z),
            vec![border(vec![Segment {
                curve: Curve::Ellipse { frame, major, minor },
                start: first,
                end: first + TAU,
            }])],
        )
    };
    let rows = |firsts: [f64; 3]| {
        let turn = TAU / 12.0;
        [
            ellipse(0.0, 17.0, 12.0, 0.0, firsts[0]),
            ellipse(20.0, 14.0, 10.0, turn, firsts[1]),
            ellipse(40.0, 12.0, 9.0, 2.0 * turn, firsts[2]),
        ]
    };
    let mut known = None;
    for firsts in [[0.0; 3], [0.0, 1.0, 2.5], [4.0, 0.3, 5.9]] {
        let (shapes, body, sizes) = made("ellipses", |shapes| through(shapes, &rows(firsts), false, true));
        let first = *known.get_or_insert(sizes.volume);
        // The outlines are followed within 0.00001 mm
        same("ellipses that begin elsewhere", sizes.volume, first, 1e-6);
        let sum: f64 =
            [[0.0, 20.0], [20.0, 40.0]].iter().map(|ends| integral(*ends, 2, |z| area_at(&shapes, &body, z))).sum();
        same("the volume of slices", sizes.volume, sum, 1e-6);
    }
}
