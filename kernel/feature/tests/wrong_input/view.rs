// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `view`: curves thrown onto a body and wrapped around it.

use crate::fix::{Fix, NAN, PLACES, Table};
use feature::{Throw, project_on, wrap_on};
use geom::{Curve, Frame, Segment};
use num::{Error, Result, Vec3};

fn line(origin: Vec3, direction: Vec3, end: f64) -> Segment {
    Segment { curve: Curve::Line { origin, direction }, start: 0.0, end }
}

fn over() -> Vec<Segment> {
    vec![line(Vec3::new(-10.0, 0.0, 30.0), Vec3::X, 20.0)]
}

fn thrown(f: &mut Fix, faces: Option<&[u32]>, curves: &[Segment], how: Throw) -> Result<()> {
    project_on(&f.shapes, (&f.block, &f.parts), faces, curves, how).map(drop)
}

fn wrapped(f: &mut Fix, face: u32, curves: &[Segment], place: Frame) -> Result<()> {
    let parts = body::topology(&f.shapes, &f.bar)?;
    let wires = wrap_on(&f.shapes, (&f.bar, &parts), face, curves, &place)?;
    let finite = wires
        .iter()
        .flat_map(|wire| &wire.pieces)
        .all(|piece| piece.curve.start_point().length().is_finite() && piece.curve.end_point().length().is_finite());
    if finite { Ok(()) } else { Err(Error::broken("a wire that is no number")) }
}

#[test]
fn project_and_wrap() {
    let mut table = Table(Vec::new());
    table.add("ordinary", "", |f| thrown(f, None, &over(), Throw::Along(-Vec3::Z)));
    table.add("no curve", "?", |f| thrown(f, None, &[], Throw::Square));
    table.add("no face", "?", |f| thrown(f, Some(&[]), &over(), Throw::Square));
    for face in PLACES {
        table.add(format!("onto face {face}"), if face >= 6 { "face" } else { "?" }, move |f| {
            thrown(f, Some(&[face]), &over(), Throw::Nearest)
        });
        table.add(format!("wrap on face {face}"), if face >= 3 { "face" } else { "?" }, move |f| {
            wrapped(f, face, &over(), Frame::WORLD)
        });
    }
    for number in [NAN, f64::INFINITY, -f64::INFINITY, 1e300, -1e300, -1.0, 0.0, 1e-300] {
        for which in 0..4 {
            table.add(format!("curve {which} with {number:e}"), "?", move |f| {
                let curve = match which {
                    0 => line(Vec3::X * number, Vec3::X, 20.0),
                    1 => line(Vec3::Z * 30.0, Vec3::X * number, 20.0),
                    2 => line(Vec3::Z * 30.0, Vec3::X, number),
                    _ => Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: number }, start: 0.0, end: 3.0 },
                };
                thrown(f, None, std::slice::from_ref(&curve), Throw::Nearest)?;
                thrown(f, None, std::slice::from_ref(&curve), Throw::Along(-Vec3::Z))?;
                wrapped(f, 0, std::slice::from_ref(&curve), Frame::WORLD)
            });
        }
        table.add(format!("along {number:e}"), "?", move |f| thrown(f, None, &over(), Throw::Along(Vec3::Z * number)));
        table.add(format!("from {number:e}"), "?", move |f| thrown(f, None, &over(), Throw::From(Vec3::Z * number)));
        table.add(format!("wrap place {number:e}"), "?", move |f| {
            wrapped(f, 0, &over(), Frame { origin: Vec3::X * number, ..Frame::WORLD })
        });
    }
    table.add("another table", "belong", |f| {
        project_on(&f.shapes, (&f.other, &f.other_parts), None, &over(), Throw::Square).map(drop)
    });
    table.add("another table, wrapped", "belong", |f| {
        wrap_on(&f.shapes, (&f.other, &f.other_parts), 0, &over(), &Frame::WORLD).map(drop)
    });
    table.run();
}
