// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Spline surfaces without a seam, against `cases/judged/curves-2_periodic_surface.txt`.

mod curves_told;
#[path = "../../cases/judged.rs"]
mod judged;

use curves_told::{list, points};
use geom::{PeriodicSurface, SplineSurface, Surface};
use judged::Ours;
use num::{Error, Vec3};
use std::sync::Arc;

/// Places and shares of the rule of Gauss that is exact up to degree 9, over -1 to 1.
const PLACES: [(f64, f64); 5] = [
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.0, 0.568_888_888_888_888_9),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];

/// The places of a sum over all steps between knots, with their shares.
fn line(knots: &[f64]) -> Vec<(f64, f64)> {
    let parts = 12;
    let mut found = Vec::new();
    for pair in knots.windows(2).filter(|pair| pair[1] > pair[0]) {
        let half = (pair[1] - pair[0]) / f64::from(2 * parts);
        for i in 0..parts {
            found.extend(PLACES.map(|(x, share)| (pair[0] + half * (f64::from(2 * i + 1) + x), half * share)));
        }
    }
    found
}

/// The area, and half the integral of (x, y, 0) * normal: the volume inside, where flat covers at z = constant close it.
fn sums(surface: &SplineSurface) -> (f64, f64) {
    let whole = Surface::Spline(Arc::new(surface.clone()));
    let part = |knots: &[f64], degree: usize| knots[degree..knots.len() - degree].to_vec();
    let along = line(&part(&surface.knots_v, surface.degree_v));
    let (mut area, mut volume) = (0.0, 0.0);
    for (u, share_u) in line(&part(&surface.knots_u, surface.degree_u)) {
        for &(v, share_v) in &along {
            let d = whole.derivatives(u, v);
            let normal = d.u.cross(d.v);
            area += share_u * share_v * normal.length();
            volume += share_u * share_v * Vec3::new(d.point.x, d.point.y, 0.0).dot(normal) / 2.0;
        }
    }
    (area, volume.abs())
}

#[test]
fn curves_2_periodic_surface() {
    judged::compare("curves-2_periodic_surface", |case| {
        let number = |name: &str| case.number(name) as usize;
        let (degree_u, degree_v) = (number("degree_u"), number("degree_v"));
        let (knots_u, knots_v) = (case.list("knots_u"), case.list("knots_v"));
        let (points, weights) = (points(case, "points"), case.list("weights"));
        let closing = case.word("what") == "closing";
        let mut values = Vec::new();
        let round = if closing {
            let surface = SplineSurface { degree_u, degree_v, knots_u, knots_v, points, weights };
            surface.check().map_err(Error::refused)?;
            let Some(round) = PeriodicSurface::closing(&surface, case.number("limit")) else {
                return Ok(Ours { values: vec![("closed".into(), vec![0.0, 0.0])], ..Ours::default() });
            };
            values
                .push(("closed".into(), [round.closed_u, round.closed_v].map(|yes| f64::from(u8::from(yes))).to_vec()));
            round
        } else {
            let weights = Some(weights).filter(|list| !list.is_empty());
            let (closed_u, closed_v) = (number("closed_u") == 1, number("closed_v") == 1);
            PeriodicSurface { degree_u, degree_v, closed_u, closed_v, knots_u, knots_v, points, weights }
        };
        round.check()?;
        let ends = |knots: &[f64]| [knots[0], knots[knots.len() - 1]];
        let (u, v) = (ends(&round.knots_u), ends(&round.knots_v));
        let mut lattice = Vec::new();
        for i in 0..12 {
            for j in 0..12 {
                let share = |[a, b]: [f64; 2], i: i32| a + (b - a) * f64::from(i) / 11.0;
                lattice.extend(list(round.point(share(u, i), share(v, j))));
            }
        }
        let (area, volume) = sums(&round.opened());
        values.extend([("area".into(), vec![area]), ("volume".into(), vec![volume]), ("lattice".into(), lattice)]);
        Ok::<_, Error>(Ours { values, ..Ours::default() })
    });
}
