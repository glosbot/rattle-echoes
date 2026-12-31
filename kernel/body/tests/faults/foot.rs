// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rounded foot of a screw boss where it reaches an opening or the edge of a plate.
//!
//! What the foot adds is the turned ring between the side of the post, the face and the arc that touches both. Over
//! material its volume is the integral of its height; over an opening there is none. The integral is taken here over
//! circles around the axis, of which the opening takes a known angle away.

use crate::make::*;
use body::{Body, Shapes, topology};
use feature::plastic::{Boss, BossRibs, boss};
use feature::{Radius, Rounding, fillet, moved, turn};
use geom::{Frame, Surface};
use num::{Fault, Matrix, Vec3};
use std::f64::consts::PI;

/// The plate is 40 wide and 2 thick, the upper end of the post at 9.
const HIGH: f64 = 7.0;
const PLATE: f64 = 3200.0;

/// What lies beyond the material, seen from the axis of the post.
#[derive(Clone, Copy)]
enum Gap {
    /// A round opening with its centre so far away, and its radius.
    Round(f64, f64),
    /// Everything beyond a straight edge so far away.
    Edge(f64),
}

impl Gap {
    /// The angle of the circle with the radius `rho` around the axis that lies in the gap.
    fn angle(self, rho: f64) -> f64 {
        match self {
            Gap::Round(away, radius) => {
                let cos = (rho * rho + away * away - radius * radius) / (2.0 * rho * away);
                2.0 * cos.clamp(-1.0, 1.0).acos()
            }
            Gap::Edge(away) => 2.0 * (away / rho).min(1.0).acos(),
        }
    }
}

/// The volume of the ring of the foot over the material.
fn ring(diameter: f64, draft: f64, foot: f64, gaps: &[Gap]) -> f64 {
    let base = diameter / 2.0 + HIGH * draft.tan();
    let outer = base + foot * (1.0 - draft.sin()) / draft.cos();
    let inner = outer - foot * draft.cos();
    let height = |rho: f64| {
        let arc = foot - (foot * foot - (outer - rho).powi(2)).max(0.0).sqrt();
        // Below the side of the post the post is there already.
        arc - if rho < base { (base - rho) / draft.tan() } else { 0.0 }
    };
    let steps = 1_000_000;
    let step = (outer - inner) / f64::from(steps);
    (0..steps)
        .map(|i| {
            let rho = inner + (f64::from(i) + 0.5) * step;
            let open: f64 = gaps.iter().map(|gap| gap.angle(rho)).sum();
            height(rho) * rho * (2.0 * PI - open) * step
        })
        .sum()
}

fn frustum(diameter: f64, draft: f64) -> f64 {
    let top = diameter / 2.0;
    let base = top + HIGH * draft.tan();
    PI * HIGH / 3.0 * (base * base + base * top + top * top)
}

fn plate(shapes: &mut Shapes, holes: &[(f64, f64, f64)]) -> Body {
    let mut borders = vec![rectangle(at(-20.0, -20.0), at(20.0, 20.0))];
    borders.extend(holes.iter().map(|&(x, y, r)| hole(at(x, y), r)));
    raise(shapes, level(0.0), &borders, 0.0, 2.0).unwrap()
}

fn upper(x: f64) -> Frame {
    Frame { origin: Vec3::new(x, 0.0, 9.0), ..Frame::WORLD }
}

/// Edges end in their corners, and no face is a splinter. Returns faces, edges and corners.
fn clean(shapes: &Shapes, body: &Body) -> [usize; 3] {
    let all = topology(shapes, body).unwrap();
    for edge in &all.edges {
        if let Some([a, b]) = edge.corners {
            near("start of an edge", (edge.curve.start_point() - all.corners[a as usize]).length(), 0.0, 1e-3);
            near("end of an edge", (edge.curve.end_point() - all.corners[b as usize]).length(), 0.0, 1e-3);
        }
        assert!(edge.length > 0.01, "an edge of {} mm", edge.length);
        assert_eq!(edge.faces.len(), 2);
    }
    for face in &all.faces {
        assert!(face.area > 0.5, "a face of {} mm²", face.area);
    }
    counts(shapes, body)
}

/// The boss on the plate with these holes, compared with the formula. Returns faces, edges and corners.
fn check(name: &str, holes: &[(f64, f64, f64)], x: f64, post: Boss, gaps: &[Gap]) -> [usize; 3] {
    let mut shapes = Shapes::default();
    let plate = plate(&mut shapes, holes);
    let (done, _) = timed(name, || boss(&mut shapes, &plate, &upper(x), &post).unwrap());
    let open: f64 = holes.iter().map(|&(_, _, r)| 2.0 * PI * r * r).sum();
    let Boss { diameter, draft, foot, .. } = post;
    let wanted = PLATE - open + frustum(diameter, draft) + ring(diameter, draft, foot, gaps);
    let found = size(&shapes, &done)[0];
    println!("{name}: volume {found} instead of {wanted}, {:.3e} off", found - wanted);
    near(name, found, wanted, 2e-6 * wanted);
    clean(&shapes, &done)
}

#[test]
fn clear_of_openings_it_is_what_fillet_makes() {
    for draft in [0.0, 0.1] {
        let post = Boss { foot: 1.5, draft, ..Boss::new(7.0) };
        let mut shapes = Shapes::default();
        let plate = plate(&mut shapes, &[]);
        let done = boss(&mut shapes, &plate, &upper(0.0), &post).unwrap();

        let plain = boss(&mut shapes, &plate, &upper(0.0), &Boss { foot: 0.0, ..post }).unwrap();
        let all = topology(&shapes, &plain).unwrap();
        // The edge between the side of the post and the plate: the circle at the height of the plate
        let at_foot = |edge: &body::Edge| {
            let p = edge.curve.start_point();
            (p.z - 2.0).abs() < 1e-6 && p.x.hypot(p.y) < 5.0
        };
        let edges = (0u32..).zip(&all.edges).filter(|(_, edge)| at_foot(edge)).map(|(i, _)| i).collect();
        let round = Rounding { edges, radius: Radius::Constant(1.5), smooth: false };
        let other = fillet(&mut shapes, &plain, &all, &[round], false).unwrap();

        let [volume, area] = size(&shapes, &done);
        near("volume of both ways", volume, size(&shapes, &other)[0], 1e-6 * volume);
        near("area of both ways", area, size(&shapes, &other)[1], 1e-6 * area);
        assert_eq!(clean(&shapes, &done), clean(&shapes, &other));
        let wanted = PLATE + frustum(7.0, draft) + ring(7.0, draft, 1.5, &[]);
        near("volume by formula", volume, wanted, 2e-6 * wanted);
        if draft == 0.0 {
            let corner = 1.5 * 1.5 * (1.0 - PI / 4.0);
            let centre = 3.5 + 1.5 * (10.0 - 3.0 * PI) / (12.0 - 3.0 * PI);
            near("the ring by Pappus", ring(7.0, 0.0, 1.5, &[]), 2.0 * PI * centre * corner, 1e-6);
        }
    }
}

#[test]
fn a_rounded_foot_at_an_opening() {
    let post = Boss { foot: 1.0, ..Boss::new(7.0) };
    let found = check("one opening", &[(7.0, 0.0, 3.4)], 0.0, post, &[Gap::Round(7.0, 3.4)]);
    // Six faces of the plate, the wall of the opening, and side, end and rounding of the post
    assert_eq!(found[0], 10);
}

#[test]
fn a_rounded_foot_at_two_openings() {
    let post = Boss { foot: 2.0, ..Boss::new(7.0) };
    let holes = [(7.0, 0.0, 3.0), (-8.0, 0.0, 3.5)];
    let found = check("two openings", &holes, 0.0, post, &[Gap::Round(7.0, 3.0), Gap::Round(8.0, 3.5)]);
    assert_eq!(found[0], 11);
}

#[test]
fn a_rounded_foot_over_the_edge_of_the_plate() {
    let post = Boss { foot: 2.0, ..Boss::new(7.0) };
    let found = check("edge", &[], 16.0, post, &[Gap::Edge(4.0)]);
    assert_eq!(found[0], 9);
}

#[test]
fn a_rounded_foot_with_a_draft_at_an_opening() {
    let post = Boss { foot: 1.5, draft: 0.08, ..Boss::new(7.0) };
    let found = check("draft", &[(8.0, 0.0, 3.4)], 0.0, post, &[Gap::Round(8.0, 3.4)]);
    assert_eq!(found[0], 10);
}

#[test]
fn a_rounded_foot_at_an_angle_in_space() {
    let mut shapes = Shapes::default();
    let flat = plate(&mut shapes, &[(7.0, 0.0, 3.4)]);
    let post = Boss { foot: 1.0, ..Boss::new(7.0) };
    let done = boss(&mut shapes, &flat, &upper(0.0), &post).unwrap();
    let way = Vec3::new(1.0, 2.0, 3.0).unit().unwrap();
    let matrix = turn(&feature::Axis { origin: Vec3::new(3.0, -1.0, 2.0), direction: way }, 0.7).unwrap();
    let matrix = matrix.then(&Matrix { origin: Vec3::new(11.0, 5.0, -7.0), ..Matrix::IDENTITY });
    let flat = moved(&mut shapes, &flat, &matrix).unwrap();
    let place = upper(0.0);
    let [x, y, z] = [place.x, place.y, place.z].map(|v| matrix.vector(v));
    let place = Frame { origin: matrix.point(place.origin), x, y, z };
    let turned = boss(&mut shapes, &flat, &place, &post).unwrap();
    let [volume, area] = size(&shapes, &turned);
    near("volume", volume, size(&shapes, &done)[0], 1e-6 * volume);
    near("area", area, size(&shapes, &done)[1], 1e-6 * area);
    assert_eq!(clean(&shapes, &turned), clean(&shapes, &done));
}

#[test]
fn an_opening_below_the_post_stays_refused() {
    let mut shapes = Shapes::default();
    let plate = plate(&mut shapes, &[(6.5, 0.0, 3.4)]);
    let post = Boss { foot: 1.0, ..Boss::new(7.0) };
    let error = boss(&mut shapes, &plate, &upper(0.0), &post).unwrap_err();
    assert!(error.fault == Fault::Refused && error.to_string().contains("with its whole width"), "{error}");
}

/// A post on a lying round bar: nothing flat to turn a ring on, so the foot is left to `fillet`.
#[test]
fn a_rounded_foot_on_a_curved_body_is_left_to_fillet() {
    let mut shapes = Shapes::default();
    let side = Frame { origin: Vec3::ZERO, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let bar = raise(&mut shapes, side, &[circle(at(0.0, -8.0), 10.0)], -20.0, 20.0).unwrap();
    let post = Boss { foot: 1.0, ..Boss::new(7.0) };
    let done = boss(&mut shapes, &bar, &upper(0.0), &post).unwrap();
    let all = topology(&shapes, &done).unwrap();
    assert!(all.faces.iter().any(|face| matches!(shapes.surfaces[face.surface as usize], Surface::Spline(_))));
}

/// A wall within reach of the foot is not an opening: the rounding goes up to it and ends there.
#[test]
fn a_rounded_foot_goes_up_to_a_wall() {
    let mut shapes = Shapes::default();
    let plate = plate(&mut shapes, &[]);
    let wall = block(&mut shapes, v(4.0, -10.0, 1.0), v(6.0, 10.0, 8.0)).unwrap();
    let body = body::join(&shapes, &[&plate, &wall]).unwrap();
    let post = Boss { foot: 1.0, ..Boss::new(7.0) };
    let done = boss(&mut shapes, &body, &upper(0.0), &post).unwrap();
    clean(&shapes, &done);
    let wall = 2.0 * 20.0 * 6.0;
    let wanted = PLATE + wall + frustum(7.0, 0.0) + ring(7.0, 0.0, 1.0, &[Gap::Edge(4.0)]);
    near("volume", size(&shapes, &done)[0], wanted, 1e-6 * wanted);
}

/// The foot of a leaning boss touches the floor where a rib ends. The next boss reads that floor, so its border has to be
/// closed there. Each boss of a row adds the same.
#[test]
fn a_second_boss_beside_one_with_ribs_and_a_foot() {
    let mut shapes = Shapes::default();
    let plate = block(&mut shapes, Vec3::new(-20.0, -20.0, 0.0), Vec3::new(60.0, 20.0, 2.0)).unwrap();
    let ribs = BossRibs { count: 3, thickness: 1.4, below: 2.0, slope: 34f64.to_radians(), turn: 0.6 };
    let post = Boss { draft: 2f64.to_radians(), foot: 1.0, ribs: Some(ribs), ..Boss::new(7.0) };
    let mut body = plate;
    let mut sizes = vec![size(&shapes, &body)[0]];
    for x in [0.0, 40.0] {
        let place = Frame { origin: Vec3::new(x, 0.0, 12.0), ..Frame::WORLD };
        body = boss(&mut shapes, &body, &place, &post).unwrap();
        sizes.push(size(&shapes, &body)[0]);
    }
    near("the second boss", sizes[2] - sizes[1], sizes[1] - sizes[0], 1e-4);
    assert!(sizes[1] - sizes[0] > PI * 3.5 * 3.5 * 10.0);
}

/// The foot of a boss with ribs is the turned ring, less what lies in the ribs.
#[test]
fn a_rounded_foot_between_ribs() {
    let draft = 2f64.to_radians();
    let mut sizes = [0.0; 2];
    for (foot, found) in [0.0, 1.0].into_iter().zip(&mut sizes) {
        let mut shapes = Shapes::default();
        let plate = block(&mut shapes, Vec3::new(-20.0, -20.0, 0.0), Vec3::new(20.0, 20.0, 2.0)).unwrap();
        let ribs = BossRibs { count: 3, thickness: 1.4, below: 2.0, slope: 34f64.to_radians(), turn: 0.6 };
        let post = Boss { draft, foot, ribs: Some(ribs), ..Boss::new(7.0) };
        let place = Frame { origin: Vec3::new(0.0, 0.0, 12.0), ..Frame::WORLD };
        let body = boss(&mut shapes, &plate, &place, &post).unwrap();
        *found = size(&shapes, &body)[0];
    }
    let base = 3.5 + 10.0 * draft.tan();
    let outer = base + (1.0 - draft.sin()) / draft.cos();
    let inner = outer - draft.cos();
    let steps = 200_000;
    let step = (outer - inner) / f64::from(steps);
    let wanted: f64 = (0..steps)
        .map(|i| {
            let rho = inner + (f64::from(i) + 0.5) * step;
            let arc = 1.0 - (1.0 - (outer - rho).powi(2)).max(0.0).sqrt();
            let side = if rho < base { (base - rho) / draft.tan() } else { 0.0 };
            (arc - side) * (2.0 * PI * rho - 3.0 * 2.0 * rho * (0.7 / rho).asin()) * step
        })
        .sum();
    near("the foot between the ribs", sizes[1] - sizes[0], wanted, 1e-3);
}
