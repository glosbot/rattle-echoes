// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Faults that those who build large designs found, without a kept input: the smallest ones that show each.

use crate::make::*;
use body::{Body, Shapes, common, cut, join, topology};
use feature::Axis;
use geom::Frame;
use num::Vec3;
use std::f64::consts::PI;

/// Nothing narrow is left: no edge shorter and no face with less area than anybody asked for.
fn clean(name: &str, shapes: &Shapes, body: &Body) {
    let all = topology(shapes, body).unwrap_or_else(|why| panic!("{name}: {why:?}"));
    for edge in &all.edges {
        let points: Vec<Vec3> = (0..=16)
            .map(|i| {
                edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * f64::from(i) / 16.0)
            })
            .collect();
        let long: f64 = points.windows(2).map(|pair| (pair[1] - pair[0]).length()).sum();
        assert!(long > 0.01, "{name}: an edge of {long:.3e} mm at {:?}", points[0]);
    }
    for (i, face) in all.faces.iter().enumerate() {
        let area: f64 = face
            .triangles
            .iter()
            .map(|&t| {
                let [a, b, c] = body.mesh.triangles[t as usize].map(|p| body.mesh.points[p as usize]);
                (b - a).cross(c - a).length() / 2.0
            })
            .sum();
        assert!(area > 1e-3, "{name}: face {i} has {area:.3e} mm2");
    }
}

/// Two pockets that meet in one upright edge: the upper face is left in two parts that touch in a corner.
#[test]
fn parts_of_a_plane_that_touch_in_a_corner() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::ZERO, v(40.0, 40.0, 10.0)).unwrap();
    let one = block(&mut shapes, v(-1.0, -1.0, 5.0), v(20.0, 20.0, 11.0)).unwrap();
    let two = block(&mut shapes, v(20.0, 20.0, 5.0), v(41.0, 41.0, 11.0)).unwrap();
    let left = cut(&shapes, &plate, &[&one, &two]).unwrap();
    let [volume, area] = size(&shapes, &left);
    near("volume", volume, 12000.0, 1e-9 * 12000.0);
    near("area", area, 2.0 * 1600.0 + 4.0 * 300.0 + 4.0 * 100.0, 1e-6);
    // Below 1, around 4, upper face 2, floors 2, walls 4.
    let all = topology(&shapes, &left).unwrap();
    assert_eq!(all.faces.len(), 13);
    let upper = |face: &&body::Face| {
        face.triangles
            .iter()
            .all(|&t| left.mesh.triangles[t as usize].iter().all(|&p| left.mesh.points[p as usize].z == 10.0))
    };
    assert_eq!(all.faces.iter().filter(upper).count(), 2, "parts of the upper face");
    assert!(all.faces.iter().filter(upper).all(|face| face.loops.len() == 1), "one border each");
    clean("corner", &shapes, &left);
}

/// Halves of a rod, each made alone, and the lengths of a rod.
#[test]
fn parts_of_a_cylinder_that_meet_along_a_line() {
    let half = |shapes: &mut Shapes, from: f64, low: f64, high: f64| {
        let ends = [from, from + PI].map(|w| at(10.0 * w.cos(), 10.0 * w.sin()));
        let way = border([arc(at(0.0, 0.0), 10.0, from, from + PI), line(ends[1], ends[0])]);
        raise(shapes, level(0.0), &[way], low, high).unwrap()
    };
    for from in [0.0, 0.3, 1.0] {
        let mut shapes = Shapes::default();
        let (one, two) = (half(&mut shapes, from, 0.0, 20.0), half(&mut shapes, from + PI, 0.0, 20.0));
        let whole = join(&shapes, &[&one, &two]).unwrap();
        near("volume", size(&shapes, &whole)[0], 2000.0 * PI, 1e-6);
        assert_eq!(counts(&shapes, &whole)[0], 3, "halves from {from}");
        // One half goes on farther: the walls meet along a line and are one face.
        let long = half(&mut shapes, from + PI, -5.0, 30.0);
        let whole = join(&shapes, &[&one, &long]).unwrap();
        near("volume", size(&shapes, &whole)[0], 50.0 * PI * (20.0 + 35.0), 1e-6);
        // The wall, four flat ends, and the two flat pieces of the longer half.
        assert_eq!(counts(&shapes, &whole)[0], 7, "a longer half from {from}");
        clean("halves", &shapes, &whole);
    }
    let mut shapes = Shapes::default();
    let all: Vec<Body> = (0..4)
        .map(|i| rod(&mut shapes, Vec3::Z * (5.0 * f64::from(i)), Vec3::Z * (5.0 * f64::from(i + 1)), 7.0).unwrap())
        .collect();
    let whole = join(&shapes, &all.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(counts(&shapes, &whole), [3, 2, 0]);
}

/// Two blocks side by side whose upper faces differ by a small angle. The far end of the second one lies 20 mm times that
/// angle beside the plane of the first: up to 0.0001 mm it moves into it.
#[test]
fn planes_that_differ_by_little() {
    for (lean, one) in
        [(0.0, true), (1e-9, true), (1e-7, true), (1e-6, true), (4e-6, true), (6e-6, false), (1e-4, false)]
    {
        let mut shapes = Shapes::default();
        let first = block(&mut shapes, Vec3::ZERO, v(20.0, 20.0, 10.0)).unwrap();
        // The side of the outline carries the lean: it is pushed along y.
        let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let side = polygon(&[at(20.0, 0.0), at(40.0, 0.0), at(40.0, 10.0 + 20.0 * lean), at(20.0, 10.0)]);
        let second = raise(&mut shapes, place, &[side], -20.0, 0.0).unwrap();
        let both = join(&shapes, &[&first, &second]).unwrap();
        // A face that becomes a part of the other one moves by up to 0.0001 mm
        let moved = if one { 1e-4 * 400.0 } else { 1e-6 };
        near("volume", size(&shapes, &both)[0], 8000.0 + 4000.0 * lean, moved);
        let faces = counts(&shapes, &both)[0];
        println!("lean {lean:e}: {faces} faces");
        assert_eq!(faces == 6, one, "lean {lean:e}: {faces} faces");
    }
}

/// Bodies that graze each other share a thin lens or nothing, never less than nothing.
#[test]
fn a_grazing_common_part_is_never_negative() {
    let mut worst = 0.0_f64;
    for deep in [1e-2, 1e-3, 1e-4, 1e-5, 3e-6, 1e-6, 1e-7, 0.0, -1e-7, -1e-5] {
        for turn in [0.0_f64, 0.7, 2.1] {
            let mut shapes = Shapes::default();
            let way = v(turn.cos(), turn.sin(), 0.3 * turn).unit().unwrap();
            let ball = feature::sphere(&mut shapes, Vec3::ZERO, 10.0).unwrap();
            let next = feature::sphere(&mut shapes, way * (25.0 - deep), 15.0).unwrap();
            let across = way.cross(Vec3::Z).unit().unwrap();
            let pipe = rod(&mut shapes, way * (16.0 - deep) - across * 20.0, way * (16.0 - deep) + across * 20.0, 6.0)
                .unwrap();
            let ring = feature::torus(&mut shapes, &Axis { origin: way * (30.0 - deep), direction: across }, 16.0, 4.0)
                .unwrap();
            for (name, other, wanted) in
                [("ball", &next, lens(10.0, 15.0, deep)), ("rod", &pipe, f64::NAN), ("ring", &ring, f64::NAN)]
            {
                let shared =
                    common(&shapes, &[&ball, other]).unwrap_or_else(|why| panic!("{name} {deep:e} {turn}: {why:?}"));
                let volume = if shared.mesh.triangles.is_empty() { 0.0 } else { size(&shapes, &shared)[0] };
                assert!(volume >= 0.0, "{name}, {deep:e} deep: {volume}");
                if wanted.is_finite() {
                    worst = worst.max((volume - wanted).abs());
                    near(&format!("{name}, {deep:e} deep"), volume, wanted, 1e-5 + 1e-3 * wanted);
                }
            }
        }
    }
    println!("farthest from the lens: {worst:e}");
}

/// What two balls share that go into each other by `deep`.
fn lens(r: f64, s: f64, deep: f64) -> f64 {
    if deep <= 0.0 {
        return 0.0;
    }
    let d = r + s - deep;
    PI * deep * deep * (d * d + 2.0 * d * (r + s) - 3.0 * (r - s).powi(2)) / (12.0 * d)
}

/// Strips over one spline, side by side, across each other and of other heights.
#[test]
fn strips_along_one_spline() {
    let knots = [at(0.0, 0.0), at(12.0, 6.0), at(25.0, 2.0), at(40.0, 9.0), at(55.0, 0.0)];
    let way = geom::Spline::through(&knots, None, None).unwrap();
    let place = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let strip = |shapes: &mut Shapes, low: f64, start: f64, end: f64| {
        let upper = geom::Segment {
            curve: geom::Curve::Spline(std::sync::Arc::new(way.clone())),
            start: way.domain().0,
            end: way.domain().1,
        }
        .reversed();
        let side = border([
            line(at(0.0, -low), at(55.0, -low)),
            line(at(55.0, -low), at(55.0, 0.0)),
            upper,
            line(at(0.0, 0.0), at(0.0, -low)),
        ]);
        raise(shapes, place, &[side], start, end).unwrap()
    };
    for (low, start) in [(5.0, 10.0), (5.0, 7.0), (8.0, 10.0), (8.0, 7.0), (3.0, 6.5)] {
        let mut shapes = Shapes::default();
        let one = strip(&mut shapes, 5.0, 0.0, 10.0);
        let two = strip(&mut shapes, low, start, 20.0);
        let both = join(&shapes, &[&one, &two]).unwrap();
        let area = size(&shapes, &one)[0] / 10.0;
        let volume = 10.0 * area + 10.0 * (area + 55.0 * (low - 5.0)) + (10.0 - start) * 55.0 * (low - 5.0).max(0.0);
        near("volume", size(&shapes, &both)[0], volume, 1e-5);
        clean(&format!("strips {low} {start}"), &shapes, &both);
        // The upper face is on two spline surfaces, each as long as its strip. A step below adds a wall and a floor.
        assert_eq!(counts(&shapes, &both)[0], if low == 5.0 { 7 } else { 9 }, "strips {low} {start}");
    }
}

/// Plugs and rods of the radius that is there already, turned about their axis, so that no facet lies on another.
#[test]
fn nothing_without_width_is_left() {
    let axes = [Frame::WORLD, turned(0.4, 0.0), turned(0.4, 1.1), turned(1.3, -0.6)];
    for (i, place) in axes.into_iter().enumerate() {
        let up = |z: f64| place.origin + place.z * z;
        let mut shapes = Shapes::default();
        let side = rectangle(at(-20.0, -20.0), at(20.0, 20.0));
        let plate = raise(&mut shapes, place, &[side.clone(), hole(at(0.0, 0.0), 10.0)], 0.0, 12.0).unwrap();
        let spin = place.x * 0.3_f64.cos() + place.y * 0.3_f64.sin();
        let other = Frame { x: spin, y: place.z.cross(spin), ..place };
        let plug = raise(&mut shapes, other, &[circle(at(0.0, 0.0), 10.0)], 0.0, 12.0).unwrap();
        let full = join(&shapes, &[&plate, &plug]).unwrap();
        near("full", size(&shapes, &full)[0], 40.0 * 40.0 * 12.0, 1e-5);
        assert_eq!(counts(&shapes, &full), [6, 12, 8], "plug {i}");
        let whole = raise(&mut shapes, place, &[side], 0.0, 12.0).unwrap();
        let again = cut(&shapes, &whole, &[&plug]).unwrap();
        near("hole", size(&shapes, &again)[0], 12.0 * (1600.0 - 100.0 * PI), 1e-5);
        assert_eq!(counts(&shapes, &again)[0], 7, "hole {i}");
        // What is cut out of the plate again leaves nothing
        let none = cut(&shapes, &again, &[&plate]).unwrap();
        assert!(none.mesh.triangles.is_empty(), "plate {i}: {} triangles", none.mesh.triangles.len());
        let longer = rod(&mut shapes, up(-1.0), up(13.0), 10.0).unwrap();
        let none = cut(&shapes, &plug, &[&longer]).unwrap();
        assert!(none.mesh.triangles.is_empty(), "rod {i}: {} triangles", none.mesh.triangles.len());
        let long = rod(&mut shapes, up(4.0), up(30.0), 10.0).unwrap();
        let short = cut(&shapes, &plug, &[&long]).unwrap();
        near("short", size(&shapes, &short)[0], 400.0 * PI, 1e-5);
        assert_eq!(counts(&shapes, &short), [3, 2, 0], "short {i}");
        let ring = cut(&shapes, &long, &[&plug]).unwrap();
        near("rest", size(&shapes, &ring)[0], 1800.0 * PI, 1e-5);
        assert_eq!(counts(&shapes, &ring), [3, 2, 0], "rest {i}");
    }
}

/// A frame turned about z and then leaning.
fn turned(about: f64, lean: f64) -> Frame {
    let x = v(about.cos(), about.sin(), 0.0);
    let z = v(-about.sin() * lean.sin(), about.cos() * lean.sin(), lean.cos());
    Frame { origin: v(3.1, -2.7, 1.9), x, y: z.cross(x), z }
}
