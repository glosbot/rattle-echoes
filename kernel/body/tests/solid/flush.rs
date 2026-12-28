// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A cut in the very plane in which facets of a bent surface lie. The new wall and the facets look the same way there, but
//! the facets are a part of the bent surface and the wall is not.

use crate::grid::Maker;
use crate::shapes::v;
use body::{Body, cut, rough, topology};
use geom::{Frame, Spline, SplineSurface, Surface};
use std::sync::Arc;

/// A bar whose upper side is a spline surface through some lines, between which its facets are. With the number of this
/// surface.
fn bar(make: &mut Maker, lines: &[(f64, f64)], upper: &Spline, long: f64) -> (Body, u32) {
    let base: Vec<(f64, f64)> = [(0.0, 0.0), (0.7, 0.0)].into_iter().chain(lines.iter().rev().copied()).collect();
    let mut bar = make.body(&base, 0.0, long);

    let upper = Spline { points: upper.points.iter().map(|&p| make.frame.point(p)).collect(), ..upper.clone() };
    let roof = make.shapes.number(Surface::Spline(Arc::new(SplineSurface::extruded(&upper, make.frame.z * long))));
    for (t, surface) in bar.mesh.triangles.iter().zip(&mut bar.mesh.surfaces) {
        if t.iter().all(|&corner| make.frame.local(bar.mesh.points[corner as usize]).y > 2.0 - 1e-6) {
            *surface = roof;
        }
    }
    (bar, roof)
}

/// Cuts such bars at the height at which they are level over the first 0.2 mm, and a little higher and lower. Tells how
/// much of the new wall and how much of the spline surface is left, per millimetre of the bar, and the number of faces.
fn all_cuts(lines: &[(f64, f64)], upper: &Spline) -> Vec<(String, [f64; 2], usize)> {
    let tilted = Frame::new(v(3.0, -7.0, 11.0), v(0.3, -0.5, 0.8), v(1.0, 0.2, 0.1)).unwrap();
    let mut found = Vec::new();
    for (frame, long) in [(Frame::WORLD, 0.4), (Frame::WORLD, 40.0), (tilted, 0.4), (tilted, 40.0)] {
        for off in [0.0, 1e-13, -1e-13, 1e-9, -1e-9] {
            // No side of these bodies is a round one.
            let mut make = Maker::new(frame, 1000.0, 0.0);
            let (bar, roof) = bar(&mut make, lines, upper, long);
            // Takes all that is higher than the level part.
            let tool = make.body(&[(-1.0, 2.0 + off), (2.0, 2.0 + off), (2.0, 4.0), (-1.0, 4.0)], -1.0, long + 1.0);
            let left = cut(&make.shapes, &bar, &[&tool]).unwrap();

            let [mut wall, mut level] = [0.0; 2];
            for (t, &surface) in left.mesh.triangles.iter().zip(&left.mesh.surfaces) {
                let corners = t.map(|corner| left.mesh.points[corner as usize]);
                for p in corners {
                    let far = make.shapes.surfaces[surface as usize].nearest(p).distance.abs();
                    assert!(far < 1e-6, "{p:?} lies {far} mm beside its surface, {long} mm long, {off} mm off");
                }
                if corners.iter().all(|&p| (frame.local(p).y - 2.0).abs() < 1e-6) {
                    let area = (corners[1] - corners[0]).cross(corners[2] - corners[0]).length() / 2.0;
                    *if surface == roof { &mut level } else { &mut wall } += area;
                }
            }
            assert_eq!(rough(&make.shapes, &[&bar, &tool], &left), None);
            let faces = topology(&make.shapes, &left).unwrap().faces.len();
            found.push((format!("{long} mm long, {off} mm off"), [wall / long, level / long], faces));
        }
    }
    found
}

fn check(lines: &[(f64, f64)], upper: &Spline, areas: [f64; 2], faces: usize) {
    let found = all_cuts(lines, upper);
    let is_right = |[wall, level]: [f64; 2]| (wall - areas[0]).abs() < 1e-6 && (level - areas[1]).abs() < 1e-6;
    let wrong: Vec<_> = found.into_iter().filter(|cut| !is_right(cut.1) || cut.2 != faces).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// 8 places, 0.1 mm from each other, on a line that lies so much higher than 2 mm.
fn lines(higher: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
    (0..8).map(|i| 0.1 * f64::from(i)).map(|x| (x, 2.0 + higher(x))).collect()
}

#[test]
fn a_wall_does_not_become_a_part_of_the_bent_surface_beside_it() {
    // Exactly level up to 0.2 mm, then 0.4 (x - 0.2)^3 higher
    let points = [(0.0, 2.0), (0.2 / 3.0, 2.0), (0.3, 2.0), (1.6 / 3.0, 2.0), (0.7, 2.05)];
    let upper = Spline {
        degree: 3,
        knots: vec![0.0, 0.0, 0.0, 0.0, 0.2, 0.7, 0.7, 0.7, 0.7],
        points: points.map(|(x, y)| v(x, y, 0.0)).to_vec(),
        weights: Vec::new(),
    };
    // Below, both sides, both ends, the wall and what is left of the bent surface
    check(&lines(|x| 0.4 * (x - 0.2).max(0.0).powi(3)), &upper, [0.5, 0.2], 7);
}

#[test]
fn where_the_bent_surface_is_level_in_its_facets_only_it_decides_itself() {
    // It goes through the points of a level line, but 0.0001 mm above it up to 0.1 mm, and as much below it up to 0.2 mm
    let lines = lines(|x| 0.2 * (x - 0.2).max(0.0).powi(2));
    let points: Vec<_> = lines.iter().map(|&(x, y)| v(x, y, 0.0)).collect();
    // There, the wall in two faces, and in the middle the spline surface
    check(&lines, &Spline::through(&points, None, None).unwrap(), [0.6, 0.1], 8);
}
