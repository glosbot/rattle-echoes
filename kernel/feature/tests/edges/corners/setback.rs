// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Soft corners of three roundings. The volumes come from a second program of the same formula, written apart from this
//! one: a program in Python that integrates the exact patch with 40 Gauss points in each direction. Whether the patch is
//! smooth is asked of the body itself.

use crate::parts::*;
use body::Shapes;
use feature::{Radius, Rounding, Setback, fillet, fillet_soft};
use geom::Surface;
use num::{Fault, Result, Vec3};

const HIGH: f64 = 16.0;
/// What the second program found between the corner, the patch and the three setbacks, in mm³.
const REMOVED: [f64; 6] =
    [9.593195204162534, 13.691745456037337, 5.683443863295358, 12.371318061202413, 7.9944574545025775, 0.5374920540706];

/// A block whose corner (0, 0, 16) is the one to round; its three edges have the radii along x, y and z.
fn block() -> Part {
    Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0, 18.0), (0.0, 18.0)])], 0.0, HIGH)
}

/// The three edges at a place, in the order of the directions in which they run.
fn at(part: &Part, corner: Vec3, ways: [Vec3; 3]) -> [u32; 3] {
    ways.map(|way| {
        let own = |edge: &body::Edge| {
            let ends = [edge.curve.start, edge.curve.end].map(|t| edge.curve.curve.point(t));
            let far = if (ends[0] - corner).length() < 1e-6 { ends[1] } else { ends[0] };
            ends.iter().any(|end| (*end - corner).length() < 1e-6)
                && (far - corner).unit().is_some_and(|own| (own - way).length() < 1e-6)
        };
        part.topology.edges.iter().position(own).expect("an edge") as u32
    })
}

fn soft(part: &mut Part, edges: [u32; 3], radii: [f64; 3], setbacks: &[Setback]) -> Result<Part> {
    let one = |k: usize| Rounding { edges: vec![edges[k]], radius: Radius::Constant(radii[k]), smooth: false };
    let body = fillet_soft(&mut part.shapes, &part.body, &part.topology, &[one(0), one(1), one(2)], setbacks)?;
    Ok(Part::new(part.shapes.clone(), body))
}

/// The normals of both faces agree along all edges of the patches, and there are so many of these edges.
#[track_caller]
fn smooth(part: &Part, edges: usize) {
    let patch = |face: usize| {
        let surface = &part.shapes.surfaces[part.topology.faces[face].surface as usize];
        matches!(surface, Surface::Spline(_)).then_some(surface)
    };
    let mut beside = vec![Vec::new(); part.topology.edges.len()];
    for (number, face) in part.topology.faces.iter().enumerate() {
        for (edge, _) in face.loops.iter().flat_map(|around| &around.edges) {
            beside[*edge as usize].push(number);
        }
    }
    let mut found = 0;
    for (edge, faces) in part.topology.edges.iter().zip(&beside) {
        if !faces.iter().any(|face| patch(*face).is_some()) {
            continue;
        }
        found += 1;
        for step in 0..=20 {
            let share = f64::from(step) / 20.0;
            let p = edge.curve.curve.point(edge.curve.start + (edge.curve.end - edge.curve.start) * share);
            let normals: Vec<Vec3> = faces
                .iter()
                .map(|face| {
                    let surface = &part.shapes.surfaces[part.topology.faces[*face].surface as usize];
                    let foot = surface.nearest(p);
                    assert!(foot.distance.abs() < 5e-4, "{} mm beside the edge", foot.distance);
                    let normal = surface.normal(foot.u, foot.v).expect("a normal");
                    if part.topology.faces[*face].reversed { -normal } else { normal }
                })
                .collect();
            let turned = normals[0].cross(normals[1]).length().asin().to_degrees();
            assert!(turned < 0.1 && normals[0].dot(normals[1]) > 0.0, "a kink of {turned} degrees at {p:?}");
        }
    }
    assert_eq!(found, edges);
}

/// The patch takes away a few mm³ of thousands, so the difference counts by itself.
#[track_caller]
fn same(got: f64, wanted: f64) {
    assert!((got - wanted).abs() < 1e-5, "{got}, wanted {wanted}");
}

/// What the roundings take away behind the patch, along `left` millimetres of a square edge.
fn beyond(radius: f64, left: f64) -> f64 {
    (1.0 - std::f64::consts::FRAC_PI_4) * radius * radius * left
}

const X: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const Y: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const DOWN: Vec3 = Vec3::new(0.0, 0.0, -1.0);

/// One corner of a block, with equal and different radii, and with setbacks of the caller.
#[test]
fn one_soft_corner_of_a_block() {
    let top = v(0.0, 0.0, HIGH);
    let cases: [([f64; 3], Option<[f64; 3]>, [f64; 3], f64); 4] = [
        ([2.0; 3], None, [4.0; 3], REMOVED[0]),
        ([1.0, 2.0, 3.0], None, [4.0, 5.0, 5.0], REMOVED[1]),
        ([2.0; 3], Some([2.6; 3]), [2.6; 3], REMOVED[2]),
        ([2.0; 3], Some([3.0, 5.0, 7.0]), [3.0, 5.0, 7.0], REMOVED[3]),
    ];
    for (radii, own, starts, corner) in cases {
        let mut part = block();
        let edges = at(&part, top, [X, Y, DOWN]);
        let number = part.topology.corners.iter().position(|p| (*p - top).length() < 1e-6).expect("a corner") as u32;
        let setbacks = own.map_or(Vec::new(), |own| {
            [0, 1, 2].map(|k| Setback { edge: edges[k], corner: number, distance: own[k] }).to_vec()
        });
        let done = soft(&mut part, edges, radii, &setbacks).expect("a soft corner");
        let left: f64 = [20.0, 18.0, HIGH].iter().zip(radii).zip(starts).map(|((l, r), s)| beyond(r, l - s)).sum();
        same(done.volume(), 20.0 * 18.0 * HIGH - left - corner);
        assert_eq!(done.topology.faces.len(), 6 + 3 + 1);
        smooth(&done, 6);
        // This takes seconds, so not for each case
        if own.is_none() {
            done.lies_on_its_surfaces();
        }
    }
}

/// Corners whose edges stand at 60 and 140 degrees to each other.
#[test]
fn soft_corners_of_other_angles() {
    for (degrees, radius, starts, corner) in
        [(60.0f64, 1.5, [4.098076211353317, 3.0], REMOVED[4]), (140.0, 1.0, [1.3639702342662026, 2.0], REMOVED[5])]
    {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let mut part = Part::prism(&[polygon(&[(0.0, 0.0), (20.0, 0.0), (20.0 * cos, 20.0 * sin)])], 0.0, HIGH);
        let edges = at(&part, v(0.0, 0.0, HIGH), [X, v(cos, sin, 0.0), DOWN]);
        let whole = part.volume();
        let done = soft(&mut part, edges, [radius; 3], &[]).expect("a soft corner");
        smooth(&done, 6);
        // The ends of the two upper edges lie in walls that are not square to them: only the corner is compared there
        // by what a cut 8 mm beside it leaves, and that is done by the same cut of a block without it.
        let half = degrees.to_radians() / 2.0;
        let upright = radius * radius * (1.0 / half.tan() - (std::f64::consts::FRAC_PI_2 - half));
        let turn = (std::f64::consts::PI - degrees.to_radians()) / 2.0;
        // Where the wall across cuts the rounding, its cross-section is moved along the edge by its depth times the slope.
        let slope = 1.0 / turn.tan();
        let q = 1.0 - std::f64::consts::FRAC_PI_4;
        let depth = radius.powi(3) * (5.0 / 6.0 - std::f64::consts::FRAC_PI_4);
        let along = q * radius * radius * (20.0 - starts[0]) - depth * slope;
        same(done.volume(), whole - 2.0 * along - upright * (HIGH - starts[1]) - corner);
    }
}

/// The inner corner of a pocket gets as much as an outer one loses.
#[test]
fn a_soft_inner_corner() {
    let mut shapes = Shapes::default();
    let whole = prism(&mut shapes, &[rectangle(60.0, 60.0)], -10.0, HIGH);
    let pocket = prism(&mut shapes, &[rectangle(40.0, 36.0)], 0.0, HIGH + 5.0);
    let body = body::cut(&shapes, &whole, &[&pocket]).expect("a pocket");
    let mut part = Part::new(shapes, body);
    let edges = at(&part, v(-20.0, -18.0, 0.0), [X, Y, v(0.0, 0.0, 1.0)]);
    let before = part.volume();
    let done = soft(&mut part, edges, [2.0; 3], &[]).expect("a soft corner");
    let left: f64 = [40.0, 36.0, HIGH].iter().map(|l| beyond(2.0, l - 4.0)).sum();
    same(done.volume(), before + left + REMOVED[0]);
    smooth(&done, 6);
}

/// All edges of a block: eight patches, twelve cylinders, and `ball` false of `fillet` is the same.
#[test]
fn all_soft_corners_of_a_block() {
    let mut part = block();
    let all = part.edges(|_| true);
    let rounding = [Rounding { edges: all, radius: Radius::Constant(2.0), smooth: false }];
    let body = fillet(&mut part.shapes, &part.body, &part.topology, &rounding, false).expect("soft corners");
    let done = Part::new(part.shapes.clone(), body);
    let left: f64 = [20.0, 18.0, HIGH].iter().map(|l| 4.0 * beyond(2.0, l - 8.0)).sum();
    same(done.volume(), 20.0 * 18.0 * HIGH - left - 8.0 * REMOVED[0]);
    assert_eq!(done.topology.faces.len(), 6 + 12 + 8);
    smooth(&done, 48);
}

/// With these numbers the patch takes off more than the ball, and the ball more than three mitred roundings: 9.593,
/// 8.962 and 8.465 mm³ between the corner and setbacks of 4 mm. In a corner of a block whose edges all have the radius r
/// the ball leaves (1 - π/6) r³ out of its cube.
#[test]
fn a_soft_corner_takes_more_than_the_ball() {
    let mut part = block();
    let edges = at(&part, v(0.0, 0.0, HIGH), [X, Y, DOWN]);
    let whole = part.volume();
    let ball = whole - part.round(edges.to_vec(), 2.0).volume();
    let soft = whole - soft(&mut part, edges, [2.0; 3], &[]).expect("a soft corner").volume();
    let wanted = 3.0 * beyond(2.0, 2.0) + 8.0 * (1.0 - std::f64::consts::PI / 6.0);
    same(soft - ball, REMOVED[0] - wanted);
    assert!(soft > ball);
}

#[test]
fn refused_soft_corners() {
    let top = v(0.0, 0.0, HIGH);
    let mut part = block();
    let edges = at(&part, top, [X, Y, DOWN]);
    let corner = part.topology.corners.iter().position(|p| (*p - top).length() < 1e-6).expect("a corner") as u32;
    let mut fault = |edge: u32, corner: u32, distance: f64| {
        soft(&mut part, edges, [2.0; 3], &[Setback { edge, corner, distance }]).err().map(|error| error.fault)
    };
    // Shorter than where the lines of contact cross, longer than the edge, no number
    for distance in [0.0, -1.0, 2.0, 2.05, 20.0, 50.0, f64::NAN, f64::INFINITY] {
        assert_eq!(fault(edges[0], corner, distance), Some(Fault::Refused), "{distance}");
    }
    // So uneven that the patch would bulge over its own border
    assert_eq!(fault(edges[0], corner, 19.0), Some(Fault::Missing));
    assert_eq!(fault(edges[0], corner, 8.0), None);
    // Not one of the corners
    assert_eq!(fault(edges[0], corner + 100, 5.0), Some(Fault::Argument));
    let other = (0..12).find(|edge| !edges.contains(edge)).expect("another edge");
    assert_eq!(fault(other, corner, 5.0), Some(Fault::Argument));
    // Two patches that need more of an edge than it has
    let mut low = Part::prism(&[rectangle(20.0, 20.0)], 0.0, 7.0);
    let all = low.edges(|_| true);
    let rounding = [Rounding { edges: all, radius: Radius::Constant(2.0), smooth: false }];
    let done = fillet_soft(&mut low.shapes, &low.body, &low.topology, &rounding, &[]);
    assert_eq!(done.err().map(|error| error.fault), Some(Fault::Refused));
}

#[test]
fn soft_corners_that_are_missing() {
    let mut part = Part::prism(&[half(10.0)], 0.0, 12.0);
    let rounding = [Rounding { edges: part.edges(|_| true), radius: Radius::Constant(1.0), smooth: false }];
    let done = fillet_soft(&mut part.shapes, &part.body, &part.topology, &rounding, &[]);
    assert_eq!(done.err().map(|error| error.fault), Some(Fault::Missing));
}
