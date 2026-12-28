// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Outlines pushed to surface bodies: walls without a floor and a roof.

use crate::outlines::*;
use body::{Body, Shapes};
use feature::{Extrude, extrude};
use geom::{Frame, Segment, Surface};
use num::{Fault, Result};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

fn wall(shapes: &mut Shapes, place: Frame, borders: &[Border], start: f64, end: f64) -> Result<Body> {
    let body = extrude(shapes, &Extrude { place, borders, start, end, taper: [0.0, 0.0], solid: false })?;
    assert!(!body.solid);
    Ok(body)
}

/// Up, a quarter turn to the right, on, and a sharp corner. The arc touches both lines.
fn way() -> Vec<Segment> {
    vec![
        line(v(0.0, 0.0), v(0.0, 7.0)),
        arc(v(3.0, 7.0), 3.0, PI, FRAC_PI_2),
        line(v(3.0, 10.0), v(12.0, 10.0)),
        line(v(12.0, 10.0), v(15.0, 6.0)),
    ]
}

#[test]
fn an_open_outline_becomes_a_wall() {
    let mut random = Random(50);
    for (start, end) in [(0.0, 4.0), (2.0, -2.0)] {
        let place = random.frame();
        let mut shapes = Shapes::default();
        let body = wall(&mut shapes, place, &[border(way())], start, end).unwrap();
        near(size(&body.mesh).area, 4.0 * (7.0 + 1.5 * PI + 9.0 + 5.0), 1e-3);
        near(body::measure(&shapes, &body).unwrap().area, 4.0 * (7.0 + 1.5 * PI + 9.0 + 5.0), 1e-6);
        assert_eq!(body::topology(&shapes, &body).unwrap().faces.len(), 4);
        assert_eq!(shapes.surfaces.iter().filter(|s| matches!(s, Surface::Cylinder { .. })).count(), 1);
        assert_eq!(shapes.surfaces.len(), 4);
        // Where the arc touches the lines, the border is stored. Nothing connects the end with the start.
        assert_eq!(shapes.borders.len(), 2);
        // The faces look to the right of the way: at its start along x.
        let [a, b, c] = body.mesh.triangles[0].map(|i| body.mesh.points[i as usize]);
        assert!((b - a).cross(c - a).dot(place.x) > 0.0);
    }
}

/// The wall of a closed outline is the skin of the solid without its ends, point by point.
#[test]
fn a_closed_outline_gives_the_sides_of_the_solid() {
    let mut shapes = Shapes::default();
    for outline in
        [circle(v(3.0, 1.0), 5.0), rounded(v(0.0, 0.0), v(9.0, 7.0), 2.0), rectangle(v(0.0, 0.0), v(1.0, 2.0))]
    {
        let borders = [outline];
        let solid = push(&mut shapes, Frame::WORLD, &borders, 0.0, 3.0).unwrap();
        let body = wall(&mut shapes, Frame::WORLD, &borders, 0.0, 3.0).unwrap();
        assert_eq!(body.mesh.points, solid.mesh.points);
        let caps = solid.mesh.triangles.len() - body.mesh.triangles.len();
        assert_eq!(body.mesh.triangles, solid.mesh.triangles[caps..]);
        assert_eq!(body.mesh.surfaces, solid.mesh.surfaces[caps..]);
    }
}

#[test]
fn walls_with_gaps_or_knots() {
    let mut shapes = Shapes::default();
    let mut fault = |way: Vec<Segment>, taper: f64| {
        let step = Extrude {
            place: Frame::WORLD,
            borders: &[border(way)],
            start: 0.0,
            end: 1.0,
            taper: [taper; 2],
            solid: false,
        };
        extrude(&mut shapes, &step).map(|body| body.mesh.points.len()).map_err(|error| error.fault)
    };
    let whole = fault(way(), 0.0).unwrap();
    let moved = |by: f64| apart(&border(way()), by).into_iter().map(|(_, piece)| piece).collect::<Vec<_>>();
    assert_eq!(fault(moved(1e-5), 0.0), Ok(whole));
    assert_eq!(fault(moved(1e-3), 0.0), Err(Fault::Refused));
    // A taper needs no more points than a straight wall, or finer facets where the walls get longer
    assert!(fault(way(), 0.1).unwrap() >= whole);
    assert_eq!(fault(Vec::new(), 0.0), Err(Fault::Refused));
    // The end leads back to a corner in the middle.
    let mut knot = way();
    knot.push(line(v(15.0, 6.0), v(3.0, 10.0)));
    assert_eq!(fault(knot, 0.0), Err(Fault::Refused));
}
