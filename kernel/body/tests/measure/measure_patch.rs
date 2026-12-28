// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A face by the parameters of its surface: how far it reaches, which places belong to it, and which way it looks.

use crate::measure_spline::{round_side, spline, swept};
use crate::models::*;
use crate::shapes::*;
use body::measure::{Patch, Tree};
use body::{Body, Mesh, Topology};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI, TAU};

/// The only face on a surface.
fn on<'a>(model: &'a Model, topology: &'a Topology, surface: u32) -> Patch<'a> {
    Patch::new(&model.shapes, &model.body.mesh, topology, face_on(topology, surface) as usize).unwrap()
}

/// The way out of the body at a place on a surface, asked by the place and by its parameters.
fn leads(model: &Model, surface: u32, by: &Matrix, place: Vec3, out: Vec3) {
    let topology = model.topology();
    let patch = on(model, &topology, surface);
    let (place, out) = (by.point(place), by.vector(out).unit().unwrap());
    let foot = patch.surface().nearest(place);
    assert!(foot.distance.abs() < 1e-9, "{place:?} lies beside surface {surface}: {foot:?}");
    for normal in [patch.normal_at(place).unwrap(), patch.normal(foot.u, foot.v).unwrap()] {
        assert!(close(normal, out, 1e-9), "{normal:?} instead of {out:?} on surface {surface}");
    }
    // Beside the surface, the nearest place counts.
    let [above, below] = [0.3, -0.3].map(|far| patch.normal_at(place + out * far).unwrap());
    assert!(close(above, out, 1e-9) && close(below, out, 1e-9), "{above:?} and {below:?} instead of {out:?}");
}

/// The facets stand counter-clockwise when they are seen from outside. All normals must say the same.
fn agree_with_the_facets(model: &Model) {
    let (t, mesh) = (model.topology(), &model.body.mesh);
    for (number, face) in t.faces.iter().enumerate() {
        let patch = Patch::new(&model.shapes, mesh, &t, number).unwrap();
        for &triangle in &face.triangles {
            let [a, b, c] = mesh.triangles[triangle as usize].map(|p| mesh.points[p as usize]);
            let facet = (b - a).cross(c - a).unit().unwrap();
            let normal = patch.normal_at((a + b + c) / 3.0).unwrap();
            assert!(normal.dot(facet) > 0.9, "{normal:?} on a facet that looks to {facet:?}, face {number}");
        }
    }
}

#[test]
fn flat_faces_look_out_of_the_body() {
    for by in places() {
        let model = drilled_block(5.0, 2.0, 0.0, 4.0).at(&by);
        // Both planes have the normal z, and below that leads into the block.
        leads(&model, 6, &by, v(3.0, 3.0, 4.0), Vec3::Z);
        leads(&model, 5, &by, v(3.0, 3.0, 0.0), -Vec3::Z);
        leads(&model, 1, &by, v(5.0, 1.0, 1.0), Vec3::X);
        leads(&model, 3, &by, v(-5.0, 1.0, 1.0), -Vec3::X);
        agree_with_the_facets(&model);
    }
}

#[test]
fn cylinders_look_out_of_the_body() {
    let half = v(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
    for by in places() {
        let model = round_bar(3.0, 1.0, 9.0).at(&by);
        leads(&model, 0, &by, half * 3.0 + Vec3::Z * 2.0, half);
        agree_with_the_facets(&model);
        // Out of the block is into the hole.
        let model = drilled_block(5.0, 2.0, 0.0, 4.0).at(&by);
        leads(&model, 4, &by, half * 2.0 + Vec3::Z, -half);
        agree_with_the_facets(&model);
    }
}

#[test]
fn cones_look_out_of_the_body() {
    // A bar of 4 mm with a hole that opens from 1 to 3 mm over 4 mm of height, all around the axis.
    let profile = [(1.0, 0.0), (4.0, 0.0), (4.0, 4.0), (3.0, 4.0), (1.0, 0.0)];
    let mesh = turned(&profile, &circle(1.0, sides(4.0), 0.0), |k, _| [1, 2, 3, 0][k]);
    let sunk = Surface::Cone { frame: Frame::WORLD, radius: 1.0, half_angle: 0.5f64.atan() };
    let others = [plane(Vec3::ZERO, -Vec3::Z), cylinder(Vec3::ZERO, Vec3::Z, 4.0), plane(Vec3::Z * 4.0, Vec3::Z)];
    let sunk = Model::new([vec![sunk], others.to_vec()].concat(), mesh);
    for by in places() {
        // It narrows from 3 to 1 mm over 4 mm: for 2 mm up, the normal leads 1 mm up and 2 mm away from the axis.
        let model = cone(3.0, 1.0, 4.0).at(&by);
        leads(&model, 0, &by, v(2.0, 0.0, 2.0), v(2.0, 0.0, 1.0));
        agree_with_the_facets(&model);
        let model = sunk.at_place(&by);
        leads(&model, 0, &by, v(0.0, 2.0, 2.0), v(0.0, -2.0, 1.0));
        agree_with_the_facets(&model);
    }
}

#[test]
fn balls_look_out_of_the_body() {
    // A bar of 4 mm whose top has a hollow of 2 mm radius.
    let mut profile = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 5.0)];
    profile.extend(arc(0.0, 5.0, 2.0, 0.0, -FRAC_PI_2));
    let count = profile.len();
    profile[count - 1].0 = 0.0;
    let mesh = turned(&profile, &circle(1.0, sides(4.0), 0.0), |k, _| [1, 2, 3].get(k).copied().unwrap_or(0));
    let hollow = Surface::Sphere { frame: Frame { origin: Vec3::Z * 5.0, ..Frame::WORLD }, radius: 2.0 };
    let others = [plane(Vec3::ZERO, -Vec3::Z), cylinder(Vec3::ZERO, Vec3::Z, 4.0), plane(Vec3::Z * 5.0, Vec3::Z)];
    let hollow = Model::new([vec![hollow], others.to_vec()].concat(), mesh);
    for by in places() {
        let model = zones(3.0, &[]).at(&by);
        leads(&model, 0, &by, v(1.0, 2.0, 2.0), v(1.0, 2.0, 2.0));
        // A pole is a place like any other.
        leads(&model, 0, &by, v(0.0, 0.0, -3.0), -Vec3::Z);
        agree_with_the_facets(&model);
        let model = hollow.at_place(&by);
        leads(&model, 0, &by, v(0.0, 0.0, 3.0), Vec3::Z);
        let slanted = v(FRAC_1_SQRT_2, 0.0, -FRAC_1_SQRT_2);
        leads(&model, 0, &by, Vec3::Z * 5.0 + slanted * 2.0, -slanted);
        agree_with_the_facets(&model);
    }
}

/// A bar of 4 mm radius with a round groove, 1 mm deep at height 3. Surface 0 is the groove, a part of a ring.
fn grooved() -> Model {
    let mut profile = vec![(0.0, 0.0), (4.0, 0.0)];
    let groove = arc(4.0, 3.0, 1.0, -FRAC_PI_2, -FRAC_PI_2 - PI);
    let last = groove.len();
    profile.extend(groove);
    profile.extend([(4.0, 6.0), (0.0, 6.0)]);
    let number = |k: usize, _| match k {
        0 => 1,
        1 => 2,
        k if k <= last => 0,
        k if k == last + 1 => 3,
        _ => 4,
    };
    let ring = Surface::Torus { frame: Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD }, major: 4.0, minor: 1.0 };
    let side = cylinder(Vec3::ZERO, Vec3::Z, 4.0);
    let surfaces = vec![ring, plane(Vec3::ZERO, -Vec3::Z), side.clone(), side, plane(Vec3::Z * 6.0, Vec3::Z)];
    Model::new(surfaces, turned(&profile, &circle(1.0, sides(5.0), 0.0), number))
}

#[test]
fn rings_look_out_of_the_body() {
    for by in places() {
        let model = ring(3.0, 1.0).at(&by);
        leads(&model, 0, &by, v(4.0, 0.0, 0.0), Vec3::X);
        leads(&model, 0, &by, v(0.0, 2.0, 0.0), -Vec3::Y);
        agree_with_the_facets(&model);
        let model = grooved().at(&by);
        leads(&model, 0, &by, v(0.0, 3.0, 3.0), Vec3::Y);
        leads(&model, 0, &by, v(-4.0 + FRAC_1_SQRT_2, 0.0, 3.0 + FRAC_1_SQRT_2), v(-1.0, 0.0, -1.0));
        agree_with_the_facets(&model);
    }
}

#[test]
fn splines_look_out_of_the_body() {
    let half = v(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0);
    for by in places() {
        // The same side twice: its own normal leads outwards, then inwards.
        for back in [false, true] {
            let turned = |side: geom::SplineSurface| spline(if back { side.reversed_u() } else { side });
            let mut bar = round_bar(5.0, 0.0, 8.0);
            bar.shapes.surfaces[0] = turned(round_side(5.0, 0.0, 8.0, 0.123));
            let bar = bar.at(&by);
            leads(&bar, 0, &by, half * 5.0 + Vec3::Z, half);
            agree_with_the_facets(&bar);
            let mut drilled = drilled_block(5.0, 2.0, 0.0, 4.0);
            drilled.shapes.surfaces[4] = turned(round_side(2.0, 0.0, 4.0, 1.0));
            let drilled = drilled.at(&by);
            leads(&drilled, 4, &by, half * 2.0 + Vec3::Z, -half);
            agree_with_the_facets(&drilled);
        }
    }
}

#[test]
fn a_sheet_looks_to_the_side_of_its_facets() {
    let mut sheet = sheet(Surface::Plane { frame: Frame::WORLD }, [(0.0, 2.0), (0.0, 1.0)]);
    leads(&sheet, 0, &Matrix::IDENTITY, v(1.0, 0.5, 0.0), Vec3::Z);
    sheet.body.mesh = inside_out(sheet.body.mesh);
    leads(&sheet, 0, &Matrix::IDENTITY, v(1.0, 0.5, 0.0), -Vec3::Z);
}

/// The part of a surface between two values of u and two of v, as a surface body. Points of its border that fall
/// together, as in a pole, are one.
fn sheet(surface: Surface, [(u0, u1), (v0, v1)]: [(f64, f64); 2]) -> Model {
    let steps = |long: f64, radius: f64| (long / TAU * sides(radius) as f64).ceil().max(4.0) as u32;
    let (n, m) = match &surface {
        Surface::Plane { .. } => (4, 4),
        Surface::Cylinder { radius, .. } | Surface::Cone { radius, .. } => (steps(u1 - u0, *radius), 4),
        // Large enough for all splines here, which are round and at most 4 mm wide.
        Surface::Spline(_) => (steps(TAU, 4.0), steps(TAU, 4.0)),
        Surface::Sphere { radius, .. } => (steps(u1 - u0, *radius), steps(v1 - v0, *radius)),
        Surface::Torus { major, minor, .. } => (steps(u1 - u0, major + minor), steps(v1 - v0, *minor)),
    };
    let mut mesh = Mesh::default();
    let mut numbers = Vec::new();
    let mut border: Vec<u32> = Vec::new();
    for i in 0..=n {
        for j in 0..=m {
            let part = |(from, to): (f64, f64), i: u32, n: u32| from + (to - from) * f64::from(i) / f64::from(n);
            let (mut u, mut v) = (part((u0, u1), i, n), part((v0, v1), j, m));
            if let Surface::Spline(spline) = &surface {
                // Only up to its last knot does it know its places.
                let within = |value: f64, (first, last): (f64, f64)| {
                    if value > last + 1e-9 { value - last + first } else { value.min(last) }
                };
                (u, v) = (within(u, spline.domain_u()), within(v, spline.domain_v()));
            }
            let place = surface.point(u, v);
            let is_border = i == 0 || i == n || j == 0 || j == m;
            let is_here = |&&number: &&u32| is_border && (mesh.points[number as usize] - place).length() < 1e-9;
            let known = border.iter().find(is_here).copied();
            let number = known.unwrap_or(mesh.points.len() as u32);
            numbers.push(number);
            if known.is_none() {
                mesh.points.push(place);
                border.extend(is_border.then_some(number));
            }
        }
    }
    let at = |i: u32, j: u32| numbers[(i * (m + 1) + j) as usize];
    for (i, j) in (0..n).flat_map(|i| (0..m).map(move |j| (i, j))) {
        let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        let whole = |t: &[u32; 3]| t[0] != t[1] && t[1] != t[2] && t[2] != t[0];
        mesh.triangles.extend([[a, b, c], [a, c, d]].into_iter().filter(whole));
    }
    mesh.surfaces = vec![0; mesh.triangles.len()];
    Model::new(vec![surface], mesh).open()
}

/// Whether a face reaches so far, up to whole turns, and whether its border belongs to it and what is beyond does not.
/// `size` says how many millimetres a step in u and in v is at least.
fn reaches(model: &Model, wanted: [(f64, f64); 2], period: [Option<f64>; 2], size: [f64; 2]) {
    let t = model.topology();
    let patch = on(model, &t, 0);
    let found = patch.range().unwrap();
    for way in 0..2 {
        let ((low, high), (from, to)) = (found[way], wanted[way]);
        let off = low - from;
        let off = period[way].map_or(off, |period| off - (off / period).round() * period);
        let long = (high - low) - (to - from);
        assert!((off * size[way]).abs() < 1e-6 && (long * size[way]).abs() < 1e-6, "{found:?} instead of {wanted:?}");
        // An angle begins between these two, also where the whole range lies a turn further.
        let is_angle = period[way].is_some() && !matches!(patch.surface(), Surface::Spline(_));
        assert!(!is_angle || (-PI..=PI).contains(&low), "{found:?}");
    }
    let between = |way: usize, part: f64| found[way].0 + (found[way].1 - found[way].0) * part;
    for (a, b) in [0.0, 0.1, 0.5, 1.0].into_iter().flat_map(|a| [0.0, 0.3, 1.0].map(|b| (a, b))) {
        let (u, v) = (between(0, a), between(1, b));
        assert!(patch.has(u, v), "({u}, {v}) in {found:?}");
        let turns = period.map(|period| period.unwrap_or(0.0));
        assert!(patch.has(u + turns[0], v) && patch.has(u - turns[0], v + turns[1]), "({u}, {v}) and whole turns");
        let place = patch.point(u, v).unwrap();
        assert!(close(patch.point(u + turns[0], v - turns[1]).unwrap(), place, 1e-9));
    }
    for (way, other) in [(0, 1), (1, 0)] {
        let whole = period[way].is_some_and(|period| (wanted[way].1 - wanted[way].0 - period).abs() < 1e-9);
        for (end, sign) in [(0.0, -1.0), (1.0, 1.0)] {
            let mut at = [between(0, 0.4), between(1, 0.4)];
            at[way] = between(way, end) + sign * 1e-5 / size[way];
            // In a pole and where it closes, a surface goes on.
            let is_end = !whole && patch.point(at[0], at[1]).is_some();
            assert!(!is_end || !patch.has(at[0], at[1]), "{at:?} is beyond {found:?}, {other}");
        }
    }
}

const NONE: [Option<f64>; 2] = [None, None];
const ONE: [Option<f64>; 2] = [Some(TAU), None];
const BOTH: [Option<f64>; 2] = [Some(TAU), Some(TAU)];

#[test]
fn how_far_a_sheet_reaches() {
    let half_angle = -0.5f64.atan();
    for by in places() {
        let frame = |origin: Vec3| Frame { origin, ..Frame::WORLD };
        let flat = sheet(Surface::Plane { frame: frame(v(1.0, 2.0, 0.0)) }, [(-3.0, 2.0), (4.0, 7.0)]);
        reaches(&flat.at(&by), [(-3.0, 2.0), (4.0, 7.0)], NONE, [1.0; 2]);
        // Across the place where angles jump from π to -π, across 0, and nearly all the way around.
        for turn in [(2.0, 4.5), (-1.0, 0.5), (1.0, 1.0 + TAU - 0.05)] {
            let round = Surface::Cylinder { frame: Frame::WORLD, radius: 4.0 };
            reaches(&sheet(round, [turn, (3.0, 9.0)]).at(&by), [turn, (3.0, 9.0)], ONE, [4.0, 1.0]);
            // Where a cone or a ball narrows, the two sides must not come too close for the checks of `topology`, and in
            // a tip or a pole they must not run straight on, or they are taken for one edge.
            let turn = (turn.0, turn.1.min(turn.0 + TAU - 1.0));
            let cone = Surface::Cone { frame: Frame::WORLD, radius: 4.0, half_angle };
            reaches(&sheet(cone.clone(), [turn, (0.0, 6.0)]).at(&by), [turn, (0.0, 6.0)], ONE, [1.0, 1.0]);
            reaches(&sheet(cone, [turn, (0.0, 8.0)]).at(&by), [turn, (0.0, 8.0)], ONE, [2.0, 1.0]);
            let ball = Surface::Sphere { frame: Frame::WORLD, radius: 2.0 };
            for heights in [(-0.5, 1.0), (0.2, FRAC_PI_2), (-FRAC_PI_2, 0.1), (-FRAC_PI_2, FRAC_PI_2)] {
                reaches(&sheet(ball.clone(), [turn, heights]).at(&by), [turn, heights], ONE, [1.0, 2.0]);
            }
            let ring = Surface::Torus { frame: Frame::WORLD, major: 3.0, minor: 1.0 };
            for around in [(2.0, 4.0), (-1.0, 1.0), (0.3, 0.3 + TAU - 1.5)] {
                reaches(&sheet(ring.clone(), [turn, around]).at(&by), [turn, around], BOTH, [2.0, 1.0]);
            }
        }
    }
}

#[test]
fn how_far_a_face_reaches_that_goes_around() {
    let (turn, heights) = ((0.0, TAU), (-FRAC_PI_2, FRAC_PI_2));
    let range = |model: &Model, surface: u32| on(model, &model.topology(), surface).range().unwrap();
    let is = |found: [(f64, f64); 2], wanted: [(f64, f64); 2]| {
        let pairs = found.into_iter().zip(wanted);
        let off = pairs.map(|(a, b)| (a.0 - b.0).abs().max((a.1 - b.1).abs())).fold(0.0, f64::max);
        assert!(off < 1e-7, "{found:?} instead of {wanted:?}");
    };
    for by in places() {
        is(range(&round_bar(3.0, 1.0, 9.0).at(&by), 0), [turn, (1.0, 9.0)]);
        is(range(&cone(3.0, 0.0, 6.0).at(&by), 0), [turn, (0.0, 6.0)]);
        is(range(&zones(3.0, &[]).at(&by), 0), [turn, heights]);
        let zones = zones(3.0, &[-1.5, 1.5]).at(&by);
        for (zone, wanted) in [(-FRAC_PI_2, -PI / 6.0), (-PI / 6.0, PI / 6.0), (PI / 6.0, FRAC_PI_2)].iter().enumerate()
        {
            is(range(&zones, zone as u32), [turn, *wanted]);
        }
        is(range(&ring(3.0, 1.0).at(&by), 0), [turn, turn]);
        is(range(&rounded_bar(5.0, 4.0, 1.0, 0.0).at(&by), 3), [turn, (0.0, FRAC_PI_2)]);
        // Between its two borders lies the inner half of the tube, not the outer one.
        let [u, (low, high)] = range(&grooved().at(&by), 0);
        is([u, ((low + TAU) % TAU, high - low)], [turn, (FRAC_PI_2, PI)]);
    }
    // A post that ends in a large cylinder along y: as far as its shadow, from the side with the smallest angle on.
    let [(from, to), along] = range(&post(1.0, 4.0), 2);
    is([(to - from, 0.0), along], [(2.0 * 0.25f64.asin(), 0.0), (-1.0, 1.0)]);
}

#[test]
fn an_eighth_of_a_ball_in_other_frames() {
    let corner = sheet(Surface::Sphere { frame: Frame::WORLD, radius: 3.0 }, [(0.0, FRAC_PI_2), (0.0, FRAC_PI_2)]);
    let with_axes = |x: Vec3, z: Vec3| {
        let mut model = corner.at_place(&Matrix::IDENTITY);
        model.shapes.surfaces[0] = Surface::Sphere { frame: Frame::new(Vec3::ZERO, z, x).unwrap(), radius: 3.0 };
        model
    };
    // A pole in each of its three corners.
    reaches(&with_axes(Vec3::X, Vec3::Z), [(0.0, FRAC_PI_2), (0.0, FRAC_PI_2)], ONE, [2.0, 3.0]);
    reaches(&with_axes(Vec3::Y, Vec3::X), [(0.0, FRAC_PI_2), (0.0, FRAC_PI_2)], ONE, [2.0, 3.0]);
    // A pole in its middle: around it lie three corners at the angle whose sine is 1/√3.
    let lowest = (1.0 / 3f64.sqrt()).asin();
    let middle = with_axes(v(1.0, -1.0, 0.0), v(1.0, 1.0, 1.0));
    let t = middle.topology();
    let [u, (low, high)] = on(&middle, &t, 0).range().unwrap();
    assert_eq!((u, high), ((0.0, TAU), FRAC_PI_2));
    assert!((low - lowest).abs() < 1e-9, "{low} instead of {lowest}");
    // The poles lie beside it: from its corner on z over a quarter of a turn to its edge in the plane z = 0.
    let beside = with_axes(Vec3::Z, v(1.0, -1.0, 0.0));
    let t = beside.topology();
    let [(from, to), heights] = on(&beside, &t, 0).range().unwrap();
    assert!((to - from - FRAC_PI_2).abs() < 1e-9 && from.abs().min(to.abs()) < 1e-9, "{from} to {to}");
    assert!((heights.0 + FRAC_PI_4).abs() < 1e-9 && (heights.1 - FRAC_PI_4).abs() < 1e-9, "{heights:?}");
}

#[test]
fn an_edge_that_runs_through_both_poles() {
    // Half a ball, once for each side. Its border is one circle, which lies at two opposite angles.
    let mut halves = zones(3.0, &[0.0]);
    let on_side = Surface::Sphere { frame: Frame::new(Vec3::ZERO, Vec3::Y, Vec3::Z).unwrap(), radius: 3.0 };
    halves.shapes.surfaces = vec![on_side.clone(), on_side];
    for by in places() {
        let halves = halves.at_place(&by);
        let t = halves.topology();
        for (surface, middle) in [(0, PI), (1, 0.0)] {
            let [(from, to), heights] = on(&halves, &t, surface).range().unwrap();
            assert!((to - from - PI).abs() < 1e-7, "{from} to {to}");
            assert!((0.5 * (from + to) - middle).cos() > 1.0 - 1e-12, "{from} to {to} around {middle}");
            assert!((heights.0 + FRAC_PI_2).abs() < 1e-9 && (heights.1 - FRAC_PI_2).abs() < 1e-9, "{heights:?}");
        }
    }
}

#[test]
fn a_tube_that_crosses_its_axis() {
    // Its outer part ends in two points of the axis, where the sine of the angle around the tube is 0.8.
    let apple = Surface::Torus { frame: Frame::WORLD, major: 0.6, minor: 1.0 };
    let end = (-0.6f64).acos();
    let whole = sheet(apple.clone(), [(0.0, TAU), (-end, end)]);
    let t = body::topology(&whole.shapes, &whole.body).unwrap();
    // The integral of 0.6 + cos v over both angles.
    assert_eq!(counts(&t), [1, 0, 0]);
    about(t.faces[0].area, TAU * (1.2 * end + 1.6));
    let patch = on(&whole, &t, 0);
    let [u, (low, high)] = patch.range().unwrap();
    assert_eq!(u, (0.0, TAU));
    assert!((low + end).abs() < 1e-9 && (high - end).abs() < 1e-9, "{low} to {high}");
    // Normals of all directions meet there.
    assert_eq!((patch.normal(1.0, end), patch.normal_at(v(0.0, 0.0, 0.8))), (None, None));
    assert!(patch.normal(1.0, end - 0.01).is_some());
    // Behind the axis lies its inner part.
    assert!(patch.has(1.0, end) && !patch.has(1.0, end + 0.001) && !patch.has(1.0, PI));
    let slice = sheet(apple, [(2.5, 4.0), (0.5, end)]);
    let t = body::topology(&slice.shapes, &slice.body).unwrap();
    let patch = on(&slice, &t, 0);
    let [(from, to), (low, high)] = patch.range().unwrap();
    assert!((from - 2.5).abs().max((to - 4.0).abs()) < 1e-7, "{from} to {to}");
    assert!((low - 0.5).abs().max((high - end).abs()) < 1e-7, "{low} to {high}");
    assert!(patch.has(3.0, end) && patch.has(3.0, 1.0) && !patch.has(3.0, 0.49) && !patch.has(4.1, 1.0));
}

#[test]
fn how_far_a_face_on_a_spline_reaches() {
    // The knots of a circle run from 0 to 1 or some other end: a quarter is a quarter.
    let tube = round_side(4.0, 0.0, 6.0, 0.7);
    let ((first, last), (low, high)) = (tube.domain_u(), tube.domain_v());
    let (long, tall) = (last - first, high - low);
    for by in places() {
        // Within the surface, across its seam, and all of it.
        for (from, to) in [(0.25, 0.5), (0.875, 1.125), (0.0, 1.0)] {
            let part = [(first + long * from, first + long * to), (low, low + 0.5 * tall)];
            let model = sheet(spline(tube.clone()), part).at(&by);
            reaches(&model, part, [Some(long), None], [16.0 / long, 6.0 / tall]);
        }
        // A cap of a ball around the pole where all u meet, and a piece of it with the pole as a corner.
        let ball = swept(0.0, 3.0, -FRAC_PI_2, FRAC_PI_2);
        let (around, up) = (ball.domain_u(), ball.domain_v());
        let is_u_round = ball.is_closed_u();
        let (round, rise) = if is_u_round { (around, up) } else { (up, around) };
        for turn in [round, (round.0, round.0 + 0.25 * (round.1 - round.0))] {
            let part = (0.5 * (rise.0 + rise.1), rise.1);
            let (part, period) = if is_u_round {
                ([turn, part], [Some(round.1 - round.0), None])
            } else {
                ([part, turn], [None, Some(round.1 - round.0)])
            };
            let model = sheet(spline(ball.clone()), part).at_place(&by);
            let t = body::topology(&model.shapes, &model.body).unwrap();
            let found = on(&model, &t, 0).range().unwrap();
            for (way, (found, wanted)) in found.into_iter().zip(part).enumerate() {
                let off = (found.0 - wanted.0).abs().max((found.1 - wanted.1).abs());
                assert!(
                    off < 1e-6 * (1.0 + period[way].unwrap_or(0.0)),
                    "{found:?} instead of {wanted:?} on way {way}"
                );
            }
        }
    }
}

#[test]
fn a_border_belongs_to_the_face_and_a_hole_does_not() {
    let model = drilled_block(5.0, 2.0, 0.0, 4.0);
    let t = model.topology();
    let patch = on(&model, &t, 6);
    let at = |x: f64, y: f64| {
        let foot = patch.surface().nearest(v(x, y, 4.0));
        patch.has(foot.u, foot.v)
    };
    assert!(at(3.0, 0.0) && at(2.0, 0.0) && at(5.0, 1.0) && at(5.0, 5.0) && at(-5.0, 5.0));
    assert!(at(2.0 + 1e-5, 0.0) && at(5.0 - 1e-5, 1.0));
    assert!(!at(0.0, 0.0) && !at(2.0 - 1e-5, 0.0) && !at(5.0 + 1e-5, 1.0) && !at(5.0 + 1e-5, 5.0 + 1e-5));
    let [(low_u, high_u), (low_v, high_v)] = patch.range().unwrap();
    assert!([high_u - low_u, high_v - low_v].iter().all(|long| (long - 10.0).abs() < 1e-9));
    assert!(patch.has(low_u, low_v) && patch.has(high_u, 0.5 * (low_v + high_v)));
}

#[test]
fn an_edge_a_little_above_the_surface_is_still_the_border() {
    // A file may hold edges that lie beside their surfaces.
    let model = sheet(Surface::Plane { frame: Frame::WORLD }, [(0.0, 2.0), (0.0, 1.0)]);
    let mut t = model.topology();
    for edge in &mut t.edges {
        edge.curve = edge.curve.moved(&shift(0.0, 0.0, 1e-4)).unwrap();
    }
    let patch = on(&model, &t, 0);
    assert!(patch.has(2.0, 0.5) && patch.has(2.0 - 1e-5, 0.5) && patch.has(0.0, 0.0));
    assert!(!patch.has(2.0 + 1e-5, 0.5) && !patch.has(1.0, -1e-5));
}

#[test]
fn where_there_is_no_place_or_no_normal() {
    let tip = cone(3.0, 0.0, 6.0);
    let t = tip.topology();
    let patch = on(&tip, &t, 0);
    assert_eq!((patch.normal(1.0, 6.0), patch.normal_at(v(0.0, 0.0, 6.0))), (None, None));
    assert!(patch.point(1.0, 6.0).is_some_and(|p| close(p, v(0.0, 0.0, 6.0), 1e-12)) && patch.has(1.0, 6.0));
    assert!(patch.normal(1.0, 5.99).is_some());
    let ball = zones(3.0, &[]);
    let t = ball.topology();
    let patch = on(&ball, &t, 0);
    assert_eq!((patch.point(0.0, 1.6), patch.normal(0.0, -1.6), patch.has(0.0, 1.6)), (None, None, false));
    // A mean of the two ends may lie beyond one of them by its last digit.
    assert!(patch.has(0.0, FRAC_PI_2 + 1e-15) && patch.point(0.0, -FRAC_PI_2 - 1e-15).is_some());
    let mut bar = round_bar(5.0, 0.0, 8.0);
    bar.shapes.surfaces[0] = spline(round_side(5.0, 0.0, 8.0, 0.0));
    let t = bar.topology();
    let patch = on(&bar, &t, 0);
    let [(from, _), (low, high)] = patch.range().unwrap();
    let beyond = high + 0.1 * (high - low);
    assert_eq!((patch.point(from, beyond), patch.normal(from, beyond), patch.has(from, beyond)), (None, None, false));
}

/// Every place that the facets put on a face or beside it, more than a facet's depth from its border, is told the same
/// by its parameters; and the range holds all of a face.
#[test]
fn all_faces_of_all_bodies() {
    let mut models = vec![
        box_model(v(1.0, 2.0, 3.0), v(5.0, 9.0, 11.0)),
        drilled_block(5.0, 2.0, 0.0, 4.0),
        cone(3.0, 1.0, 4.0),
        cone(3.0, 0.0, 6.0),
        zones(3.0, &[-1.0, 2.0]),
        ring(3.0, 1.0),
        rounded_bar(5.0, 4.0, 1.0, 0.0),
        slanted_bar(2.0, 5.0, 0.6),
        crossing(2.0),
        post(1.0, 4.0),
        grooved(),
    ];
    models = models.into_iter().map(|model| model.at(&places()[1])).collect();
    let (mut on_face, mut beside) = (0, 0);
    for model in &models {
        let (t, mesh) = (model.topology(), &model.body.mesh);
        for (number, face) in t.faces.iter().enumerate() {
            let part = |own: bool| {
                let is_own = |t: &u32| face.triangles.contains(t) == own;
                let triangles: Vec<[u32; 3]> =
                    (0..mesh.triangles.len() as u32).filter(is_own).map(|t| mesh.triangles[t as usize]).collect();
                let surfaces = vec![0; triangles.len()];
                (!triangles.is_empty()).then(|| Mesh { points: mesh.points.clone(), triangles, surfaces })
            };
            let tree = |own: bool| part(own).map(|mesh| Tree::new(&mesh).unwrap());
            let (own, others) = (tree(true).unwrap(), tree(false));
            let patch = Patch::new(&model.shapes, mesh, &t, number).unwrap();
            let range = patch.range().unwrap();
            for (i, j) in (0..=20).flat_map(|i| (0..=20).map(move |j| (i, j))) {
                // Also a little beyond the range.
                let at = |way: usize, i: i32| {
                    range[way].0 + (range[way].1 - range[way].0) * (f64::from(i) / 18.0 - 1.0 / 18.0)
                };
                let (u, v) = (at(0, i), at(1, j));
                let Some(place) = patch.point(u, v) else { continue };
                let far = own.nearest(place).distance;
                if far > 0.02 {
                    assert!(!patch.has(u, v), "({u}, {v}) lies {far} beside face {number}");
                    beside += 1;
                } else if others.as_ref().is_none_or(|others| others.nearest(place).distance > 0.02) {
                    assert!(patch.has(u, v), "({u}, {v}) lies on face {number}");
                    on_face += 1;
                }
            }
            for corner in face.triangles.iter().flat_map(|&t| mesh.triangles[t as usize]) {
                let place = mesh.points[corner as usize];
                let foot = patch.surface().nearest(place);
                // At the tip of a cone and at a pole, the angle says nothing.
                let is_pole = close(patch.point(foot.u + 1.0, foot.v).unwrap(), place, 1e-6)
                    && !matches!(patch.surface(), Surface::Plane { .. });
                for (way, value) in [(0, foot.u), (1, foot.v)] {
                    let (low, high) = (range[way].0 - 1e-6, range[way].1 + 1e-6);
                    let turns = [-TAU, 0.0, TAU].map(|turn| (low..=high).contains(&(value + turn)));
                    assert!(is_pole && way == 0 || turns.contains(&true), "{value} not in {range:?}, face {number}");
                }
            }
        }
    }
    assert!(on_face > 5000 && beside > 2000, "{on_face} on a face, {beside} beside it");
}

#[test]
fn what_does_not_belong_together_is_refused() {
    let Model { shapes, body: Body { mesh, .. } } = box_model(Vec3::ZERO, v(1.0, 1.0, 1.0));
    let t = box_model(Vec3::ZERO, v(1.0, 1.0, 1.0)).topology();
    let short = Mesh { triangles: vec![[0, 1, 2]], ..mesh.clone() };
    for (mesh, face) in [(&mesh, 6), (&short, 3)] {
        assert_eq!(Patch::new(&shapes, mesh, &t, face).err().map(|error| error.fault), Some(Fault::Broken));
    }
}
