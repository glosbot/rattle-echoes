// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A panel of ten free faces is thick after two seconds.

use crate::inputs::{Sheet, at, sewn, whole};
use crate::measured::{from_areas, near, steiner, thick};
use body::faces::Piece;
use geom::SplineSurface;
use std::time::Duration;

pub fn joined(nets: &[SplineSurface]) -> Sheet {
    let piece = |net: &SplineSurface| Piece::whole(net.clone()).expect("a piece");
    sewn(&nets.iter().map(piece).collect::<Vec<_>>())
}

/// Two rows of five parts of one bent surface, 500 x 200 mm: they go on into each other.
fn smooth() -> Vec<SplineSurface> {
    let high = |x: f64, y: f64| 30.0 * (x / 160.0).sin() * (y / 120.0).cos() + 12.0 * (y / 70.0).sin();
    let net = SplineSurface::near_function((0.0, 500.0), (0.0, 200.0), [10, 4], |x, y| at(x, y, high(x, y)));
    let net = net.expect("a panel");
    let part = |i: usize| {
        let (u, v) = (100.0 * (i % 5) as f64, 100.0 * (i / 5) as f64);
        net.piece((u, u + 100.0), (v, v + 100.0))
    };
    (0..10).map(part).collect()
}

/// Five bent cushions with a sharp groove between each two, each of two faces that go on into each other.
fn grooved() -> Vec<SplineSurface> {
    cushions(5, 100.0, 14.0, 0.5, &|i, j| 9.0 * (0.7 * i as f64 + 1.3 * j as f64).sin())
}

/// So many cushions in a row, each divided in two at the share `at_share` of its length of 200 mm.
pub fn cushions(
    count: usize,
    wide: f64,
    high: f64,
    at_share: f64,
    more: &dyn Fn(usize, usize) -> f64,
) -> Vec<SplineSurface> {
    let part = |k: usize| {
        let place = |n: usize| {
            let (i, j) = (3 * (k / 2) + n / 4, n % 4);
            at(wide / 3.0 * i as f64, 200.0 / 3.0 * j as f64, more(i, j) + if i.is_multiple_of(3) { 0.0 } else { high })
        };
        let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        let cushion = SplineSurface {
            degree_u: 3,
            degree_v: 3,
            knots_u: knots.clone(),
            knots_v: knots,
            points: (0..16).map(place).collect(),
            weights: Vec::new(),
        };
        cushion.piece((0.0, 1.0), if k.is_multiple_of(2) { (0.0, at_share) } else { (at_share, 1.0) })
    };
    (0..2 * count).map(part).collect()
}

#[test]
fn a_panel_of_ten_free_faces() {
    for (name, nets) in [("smooth", smooth()), ("grooved", grooved())] {
        let (shapes, sheet) = joined(&nets);
        assert_eq!(body::topology(&shapes, &sheet).expect("faces").faces.len(), 10);
        for t in [2.0, -2.0] {
            let best = (0..3).map(|_| thick(&shapes, &sheet, t, false).expect("a thick panel"));
            let made = best.min_by_key(|made| made.took).expect("three");
            println!("SPEED {name} {t}: {:.2?}", made.took);
            if name == "smooth" {
                let wanted: f64 = nets.iter().map(|net| steiner(net, [t.min(0.0), t.max(0.0)])).sum();
                near(made.volume, wanted, 1e-6);
            } else {
                near(made.volume, from_areas(&shapes, &sheet, [t.min(0.0), t.max(0.0)]), 1e-6);
            }
            // The aim is two seconds; three times that leaves room for what else runs on the computer
            assert!(cfg!(debug_assertions) || made.took < Duration::from_secs(6), "{:?}", made.took);
        }
    }
    let (shapes, sheet) = whole(&smooth()[0]);
    println!("SPEED one of them: {:.2?}", thick(&shapes, &sheet, 2.0, false).expect("a thick part").took);
}
