// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Solids and surface bodies divided by each other.

use crate::make::*;
use body::partition::{cut_sheet, divide, join_sheets};
use body::{Body, Shapes};
use geom::Frame;
use num::Vec3;
use std::f64::consts::PI;

const R: f64 = 45.0;

/// A half cylinder surface around an axis in the plane at the height 40.
fn barrel(shapes: &mut Shapes, way: Vec3, side: Vec3) -> Body {
    let place = Frame { origin: Vec3::Z * 40.0, x: side, y: Vec3::Z, z: way };
    sheet(shapes, place, &[border([arc(Vec3::ZERO, R, 0.0, PI)])], -R, R).unwrap()
}

/// Two upright wedges that open towards both ends of a way.
fn wedges(shapes: &mut Shapes, way: Vec3) -> Body {
    let (across, reach) = (Vec3::Z.cross(way), R + 3.0);
    let both = [1.0, -1.0].map(|side| {
        let ground = [Vec3::ZERO, way - across, way + across].map(|p| p * (side * reach));
        raise(shapes, level(-1.0), &[polygon(&ground)], 0.0, 90.0).unwrap()
    });
    together(&both)
}

#[test]
fn a_barrel_cut_with_one_of_its_radius() {
    let mut shapes = Shapes::default();
    let surface = barrel(&mut shapes, Vec3::X, Vec3::Y);
    let tool = rod(&mut shapes, v(0.0, -48.0, 40.0), v(0.0, 48.0, 40.0), R).unwrap();
    let (left, seconds) = timed("two barrels", || cut_sheet(&mut shapes, &surface, &[&tool]).unwrap());
    let sizes: Vec<f64> = left.iter().map(|body| size(&shapes, body)[1]).collect();
    assert_eq!(sizes.len(), 2, "{sizes:?}");
    sizes.iter().for_each(|&area| near("area", area, (PI - 2.0) * R * R, 1e-9 * R * R));
    // Half of each of the two ellipses, and the half circle
    for part in &left {
        let edges = body::topology(&shapes, part).unwrap().edges;
        assert_eq!(edges.len(), 3, "{:?}", edges.iter().map(|edge| edge.curve.length()).collect::<Vec<_>>());
    }
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

#[test]
fn a_vault_is_one_body() {
    let mut shapes = Shapes::default();
    let (x, y) = (barrel(&mut shapes, Vec3::X, Vec3::Y), barrel(&mut shapes, Vec3::Y, -Vec3::X));
    let (ends_x, ends_y) = (wedges(&mut shapes, Vec3::X), wedges(&mut shapes, Vec3::Y));
    let mut left = cut_sheet(&mut shapes, &x, &[&ends_y]).unwrap();
    left.extend(cut_sheet(&mut shapes, &y, &[&ends_x]).unwrap());
    let sizes: Vec<_> = left.iter().map(|body| body::measure(&shapes, body).map(|size| size.area)).collect();
    println!("{sizes:?}");
    let all = join_sheets(&mut shapes, &left.iter().collect::<Vec<_>>()).unwrap();
    let sizes: Vec<_> = all.iter().map(|body| body::measure(&shapes, body).map(|size| size.area)).collect();
    assert_eq!(all.len(), 1, "{sizes:?}");
    near("area", size(&shapes, &all[0])[1], (4.0 * PI - 8.0) * R * R, 1e-6 * R * R);
    no_short_edges(&shapes, &all[0]);
}

/// No scraps where the arches start.
fn no_short_edges(shapes: &Shapes, body: &Body) {
    let edges = body::topology(shapes, body).unwrap().edges;
    let short: Vec<f64> = edges.iter().map(|edge| edge.length).filter(|&length| length < 0.01).collect();
    assert!(short.is_empty(), "{short:?}");
}

/// The same with an upright square opening in each of the four webs.
#[test]
fn a_vault_with_skylights() {
    let mut shapes = Shapes::default();
    let (x, y) = (barrel(&mut shapes, Vec3::X, Vec3::Y), barrel(&mut shapes, Vec3::Y, -Vec3::X));
    let (ends_x, ends_y) = (wedges(&mut shapes, Vec3::X), wedges(&mut shapes, Vec3::Y));
    let (half, middle) = (R * 0.15, R * 0.65);
    let mut webs = Vec::new();
    for (surface, way, others) in [(&x, Vec3::X, &ends_y), (&y, Vec3::Y, &ends_x)] {
        let mut tools = vec![others.clone()];
        for side in [middle, -middle] {
            let (low, high) = (v(-half, -half, 40.0), v(half, half, 90.0));
            tools.push(block(&mut shapes, way * side + low, way * side + high).unwrap());
        }
        webs.extend(cut_sheet(&mut shapes, surface, &tools.iter().collect::<Vec<_>>()).unwrap());
    }
    let all = join_sheets(&mut shapes, &webs.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(all.len(), 1);
    // Along its own way each opening is as long as its bar, across it goes over an arc
    let opening = 2.0 * half * 2.0 * R * (half / R).asin();
    near("area", size(&shapes, &all[0])[1], (4.0 * PI - 8.0) * R * R - 4.0 * opening, 1e-6 * R * R);
    no_short_edges(&shapes, &all[0]);
}

#[test]
fn round_openings_in_a_barrel() {
    let mut shapes = Shapes::default();
    let surface = barrel(&mut shapes, Vec3::X, Vec3::Y);
    let mut tools = vec![wedges(&mut shapes, Vec3::Y)];
    for x in [27.0, -27.0] {
        tools.push(rod(&mut shapes, v(x, 0.0, 40.0), v(x, 0.0, 90.0), 9.0).unwrap());
    }
    let (left, seconds) =
        timed("round openings", || cut_sheet(&mut shapes, &surface, &tools.iter().collect::<Vec<_>>()).unwrap());
    // Over a strip dy of the ground lies R / sqrt(R² - y²) dy of the barrel. With y = 9 sin t.
    let count = 1000;
    let opening: f64 = (0..count)
        .map(|i| {
            let (sin, cos) = (PI * ((f64::from(i) + 0.5) / f64::from(count) - 0.5)).sin_cos();
            2.0 * 81.0 * cos * cos * R / (R * R - 81.0 * sin * sin).sqrt() * PI / f64::from(count)
        })
        .sum();
    let sum: f64 = left.iter().map(|body| size(&shapes, body)[1]).sum();
    near("area", sum, (2.0 * PI - 4.0) * R * R - 2.0 * opening, 1e-6 * R * R);
    assert_eq!(left.len(), 2);
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

/// What two circles of the radius r share, their middles d apart.
fn lens(r: f64, d: f64) -> f64 {
    2.0 * r * r * (d / (2.0 * r)).acos() - d / 2.0 * (4.0 * r * r - d * d).sqrt()
}

#[test]
fn three_discs_on_a_plane() {
    let mut shapes = Shapes::default();
    let discs: Vec<Body> =
        around(3, 38.0 / 3f64.sqrt(), 90.0).map(|p| rod(&mut shapes, p, p + Vec3::Z * 10.0, 36.0).unwrap()).collect();
    let (parts, seconds) = timed("three discs", || divide(&mut shapes, &discs.iter().collect::<Vec<_>>()).unwrap());
    assert_eq!(parts.solids.len(), 7);
    let volume = |of: &[u32]| -> f64 {
        let has = parts.solids.iter().filter(|part| of.iter().all(|body| part.from.contains(body)));
        has.map(|part| size(&shapes, &part.body)[0]).sum()
    };
    for i in 0..3 {
        near("a disc", volume(&[i]), PI * 36.0 * 36.0 * 10.0, 0.05);
        near("two discs", volume(&[i, (i + 1) % 3]), 10.0 * lens(36.0, 38.0), 0.05);
    }
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}

#[test]
fn bars_that_begin_in_one_plane() {
    for r in [5.0, 5.25, 5.5] {
        let mut shapes = Shapes::default();
        let mut bars = vec![rod(&mut shapes, Vec3::ZERO, Vec3::X * 70.0, 14.0).unwrap()];
        for radius in [r, 3.0] {
            for p in around(3, 6.6, 90.0) {
                let start = v(0.0, p.x, p.y);
                bars.push(rod(&mut shapes, start, start + Vec3::X * 70.0, radius).unwrap());
            }
        }
        let name = format!("seven bars, {r}");
        let (parts, seconds) = timed(&name, || divide(&mut shapes, &bars.iter().collect::<Vec<_>>()).unwrap());
        assert_eq!(parts.solids.len(), 7);
        let area = PI * 70.0;
        for part in &parts.solids {
            let wanted = match part.from.len() {
                1 => area * (196.0 - 3.0 * r * r),
                2 => area * (r * r - 9.0),
                _ => area * 9.0,
            };
            near("a part", size(&shapes, &part.body)[0], wanted, 1e-6 * area * 196.0);
        }
        assert!(seconds < 5.0 * BUSY, "{seconds} s");
    }
}

#[test]
fn three_balls() {
    let mut shapes = Shapes::default();
    let balls: Vec<Body> =
        around(3, 40.0 / 3f64.sqrt(), 90.0).map(|p| feature::sphere(&mut shapes, p, 36.0).unwrap()).collect();
    let (parts, seconds) = timed("three balls", || divide(&mut shapes, &balls.iter().collect::<Vec<_>>()).unwrap());
    assert_eq!(parts.solids.len(), 7);
    let volume = |of: &[u32]| -> f64 {
        let has = parts.solids.iter().filter(|part| of.iter().all(|body| part.from.contains(body)));
        has.map(|part| size(&shapes, &part.body)[0]).sum()
    };
    let ball = 4.0 / 3.0 * PI * 36f64.powi(3);
    let both = PI * (4.0 * 36.0 + 40.0) * (2.0 * 36.0 - 40.0f64).powi(2) / 12.0;
    for i in 0..3 {
        near("a ball", volume(&[i]), ball, 2e-6 * ball);
        near("two balls", volume(&[i, (i + 1) % 3]), both, 2e-6 * ball);
    }
    assert!(seconds < 5.0 * BUSY, "{seconds} s");
}
