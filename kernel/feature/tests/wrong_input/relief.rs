// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `relief`: letters straight and around a body.

use crate::fix::{Fix, NAN, PLACES, Table, either};
use body::Body;
use feature::{Ends, Relief, Seat, letters_straight, letters_wrapped};
use geom::{Curve, Frame, Segment};
use num::Vec3;
use sketch::Area;

fn one(body: &Body) -> Vec<&Body> {
    vec![body]
}

/// A square of 4 mm that stands for a letter.
fn mark(side: f64) -> Vec<Area> {
    let at = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)].map(|(x, y)| Vec3::new(x, y, 0.0));
    let border = (0..4)
        .map(|i| {
            let way = at[(i + 1) % 4] - at[i];
            let curve = Curve::Line { origin: at[i], direction: way / way.length() };
            (i as u32, Segment { curve, start: 0.0, end: way.length() })
        })
        .collect();
    vec![Area { place: Frame::WORLD, borders: vec![border], size: side * side, centre: (at[0] + at[2]) * 0.5 }]
}

const ABOVE: Frame = Frame { origin: Vec3::new(0.0, 0.0, 30.0), x: Vec3::X, y: Vec3::Y, z: Vec3::Z };

#[test]
fn letters() {
    let mut table = Table(Vec::new());
    let straight = |f: &mut Fix, areas: &[Area], place: Frame, height: f64, relief: Relief, end: Ends| {
        let body = letters_straight(&mut f.shapes, &f.block, areas, &place, height, relief, end);
        either(f, body, one)
    };
    table.add("ordinary", "", move |f| straight(f, &mark(4.0), ABOVE, 1.0, Relief::Raised, Ends::Flat));
    table.add("no letters", "?", move |f| straight(f, &[], ABOVE, 1.0, Relief::Raised, Ends::Flat));
    for number in [NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1.0, 0.0, 1e-300] {
        for relief in [Relief::Raised, Relief::Cut] {
            table.add(format!("height {number:e} {relief:?}"), "?", move |f| {
                straight(f, &mark(4.0), ABOVE, number, relief, Ends::Flat)?;
                straight(f, &mark(4.0), ABOVE, number, relief, Ends::Along)
            });
        }
        table.add(format!("size {number:e}"), "?", move |f| {
            straight(f, &mark(number), ABOVE, 1.0, Relief::Raised, Ends::Flat)
        });
        table.add(format!("place {number:e}"), "?", move |f| {
            let place = Frame { origin: Vec3::Z * number, ..ABOVE };
            straight(f, &mark(4.0), place, 1.0, Relief::Cut, Ends::Flat)
        });
    }
    table.add("place without axes", "?", move |f| {
        let place = Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..ABOVE };
        straight(f, &mark(4.0), place, 1.0, Relief::Raised, Ends::Flat)
    });
    let around = |f: &mut Fix, face: u32, areas: &[Area], seat: Seat, height: f64| {
        let body = letters_wrapped(&mut f.shapes, &f.bar, face, areas, &seat, height, Relief::Raised);
        either(f, body, one)
    };
    let seat = Seat { point: Vec3::new(5.0, 0.0, 0.0), direction: Vec3::Y };
    for face in PLACES {
        table.add(format!("wrapped on face {face}"), if face >= 3 { "face" } else { "?" }, move |f| {
            around(f, face, &mark(3.0), seat, 0.5)
        });
    }
    for number in [NAN, f64::INFINITY, 1e300, -1.0, 0.0, 1e-300] {
        table.add(format!("wrapped with {number:e}"), "?", move |f| {
            let side = (0..3)
                .max_by(|a, b| {
                    let area = |i: &usize| feature_area(f, *i);
                    area(a).total_cmp(&area(b))
                })
                .expect("three faces") as u32;
            around(f, side, &mark(3.0), seat, number)?;
            around(f, side, &mark(number), seat, 0.5)?;
            around(f, side, &mark(3.0), Seat { point: Vec3::X * number, ..seat }, 0.5)?;
            around(f, side, &mark(3.0), Seat { direction: Vec3::Y * number, ..seat }, 0.5)
        });
    }
    table.add("wrapped on a flat face", "?", move |f| {
        let body = letters_wrapped(&mut f.shapes, &f.block, 0, &mark(3.0), &seat, 0.5, Relief::Raised);
        either(f, body, one)
    });
    table.run();
}

/// The area of a face of the bar.
fn feature_area(f: &Fix, face: usize) -> f64 {
    body::topology(&f.shapes, &f.bar).map_or(0.0, |parts| parts.faces[face].area)
}
