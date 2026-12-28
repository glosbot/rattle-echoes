// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings along an inner edge that almost fades away: there both faces almost go on into each other, and the rounding
//! is much narrower than a facet.

use crate::parts::*;
use body::exact::{self, Loop, Side};
use body::{Body, Shapes};
use geom::{Curve, Frame, Segment, Spline, SplineSurface, Surface};
use num::Fault;
use std::f64::consts::TAU;

/// Where the edge is, how far the lid inside of it reaches, and the lower side of the plate.
const EDGE: f64 = 3.0;
const HOLE: f64 = 2.0;
const LOW: f64 = -2.0;
/// The lid rises at most by this angle.
const MOST: f64 = 1.0;

/// How steeply the lid rises from the edge inwards at an angle around it.
fn rise(least: f64, around: f64) -> f64 {
    least + (MOST - least) * (1.0 - around.cos()) / 2.0
}

/// A round plate whose upper side rises towards a hole in its middle, at one end of it steeply and at the other one by
/// the `least` angle.
fn plate(least: f64) -> Part {
    const LINES: u32 = 96;
    let at = |radius: f64, around: f64, z: f64| v(radius * around.cos(), radius * around.sin(), z);
    let surface = |ends: &dyn Fn(f64) -> [num::Vec3; 2]| {
        let lines: Vec<Spline> = (0..LINES)
            .map(|i| ends(TAU * f64::from(i) / f64::from(LINES)))
            .map(|[from, to]| line(from, to).to_spline())
            .collect();
        SplineSurface::through_closed(&lines).expect("a surface")
    };
    let rim = |around: f64| at(HOLE, around, (EDGE - HOLE) * rise(least, around).tan());
    let lid = surface(&|around| [rim(around), at(EDGE, around, 0.0)]);
    let wall = surface(&|around| [at(HOLE, around, LOW), rim(around)]);
    let border = |surface: &SplineSurface, u: f64| {
        let line = surface.line_at_u(u);
        let (start, end) = line.domain();
        Segment { curve: Curve::Spline(line.into()), start, end }
    };
    let circle = |z: f64| {
        let frame = Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD };
        Segment { curve: Curve::Circle { frame, radius: 2.0 * EDGE }, start: 0.0, end: TAU }
    };
    let mut whole = exact::Body { solid: true, ..exact::Body::default() };
    for curve in [circle(LOW), circle(0.0), border(&lid, 1.0), border(&lid, 0.0), border(&wall, 0.0)] {
        let corner = whole.corners.len() as u32;
        whole.corners.push(curve.start_point());
        whole.edges.push(exact::Edge { curve, start: corner, end: corner });
    }
    let plane = |z: f64| Surface::Plane { frame: Frame { origin: v(0.0, 0.0, z), ..Frame::WORLD } };
    let faces: [(Surface, bool, [(u32, bool); 2]); 5] = [
        (plane(LOW), true, [(0, false), (4, true)]),
        (Surface::Cylinder { frame: Frame::WORLD, radius: 2.0 * EDGE }, false, [(0, true), (1, false)]),
        (plane(0.0), false, [(1, true), (2, false)]),
        (Surface::Spline(lid.into()), false, [(2, true), (3, false)]),
        (Surface::Spline(wall.into()), false, [(3, true), (4, false)]),
    ];
    for (surface, flipped, loops) in faces {
        let loops = loops.iter().map(|&(edge, forward)| Loop::Edges(vec![Side { edge, forward }])).collect();
        whole.faces.push(exact::Face { name: String::new(), color: None, surface, flipped, loops });
    }
    let mut shapes = Shapes::default();
    let body: Body = body::faces::body(&mut shapes, &whole).expect("a body");
    Part::new(shapes, body)
}

fn edge(part: &Part) -> Vec<u32> {
    let edges = part.edges(|p| p.z.abs() < 1e-9 && (p.x.hypot(p.y) - EDGE).abs() < 1e-3);
    assert_eq!(edges.len(), 1);
    edges
}

#[test]
fn an_edge_that_almost_fades_away() {
    const RADIUS: f64 = 0.25;
    for least in [0.02, 5e-4] {
        let mut part = plate(least);
        let (before, edges, volume) = (part.shapes.surfaces.len(), edge(&part), part.volume());
        let round = part.round(edges, RADIUS);
        assert_eq!((round.topology.faces.len(), round.topology.edges.len()), (6, 6), "from {least} on");
        let [Surface::Spline(band)] = &round.shapes.surfaces[before..] else { panic!("one new surface") };
        let lid = round.shapes.surfaces[..before].iter().find(|surface| {
            matches!(surface, Surface::Spline(_)) && surface.nearest(v(EDGE, 0.0, 0.0)).distance.abs() < 1e-9
        });
        let lid = lid.expect("the lid");
        // Everywhere the rounding belongs to a ball that rests on the plate and on the lid
        let ((from, to), mut narrowest) = (band.domain_v(), f64::INFINITY);
        for along in (0..=200).map(|i| from + (to - from) * f64::from(i) / 200.0) {
            let [from, to] = [0.0, 1.0].map(|across| band.point(across, along));
            let (middle, width) = ((from + to) / 2.0, (to - from).length());
            let wanted = 2.0 * RADIUS * (rise(least, middle.y.atan2(middle.x)) / 2.0).sin();
            assert!(
                (width / wanted - 1.0).abs() < 0.03,
                "from {least} on, at {along}: {width} mm wide, by hand {wanted}"
            );
            narrowest = narrowest.min(width);
            for across in [0.0, 0.3, 0.5, 0.8, 1.0] {
                let normal = band.normal(across, along).expect("a direction");
                let centre = band.point(across, along) + normal * (RADIUS * normal.z.signum());
                let off = [centre.z - RADIUS, lid.nearest(centre).distance.abs() - RADIUS];
                assert!(off.iter().all(|off| off.abs() < 5e-6), "from {least} on, at {along}: {off:?}");
            }
        }
        assert!(narrowest < 1.2 * RADIUS * least, "from {least} on: {narrowest} mm at its narrowest");
        // The ball leaves this area beside a straight edge. The edge bends and the lid is twisted, but only a little
        let area = |around: f64| {
            let half = rise(least, around) / 2.0;
            RADIUS * RADIUS * (half.tan() - half)
        };
        let (added, wanted) = (round.volume() - volume, sum(0.0, TAU, |around| area(around) * EDGE));
        assert!((added / wanted - 1.0).abs() < 0.03, "from {least} on it adds {added}, by hand {wanted}");
    }
}

#[test]
fn an_edge_that_fades_away() {
    let mut part = plate(5e-5);
    let edges = edge(&part);
    let error = part.try_round(edges, 0.25).err().expect("an error");
    assert_eq!(error.fault, Fault::Missing);
    assert!(error.text.contains("almost go on into each other"), "{error}");
}
