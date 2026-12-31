// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `hole`: the holes, their places and the tables.

use crate::fix::{BAD, Fix, NAN, PLACES, Table, either};
use body::Body;
use feature::Axis;
use feature::hole::{
    self, Depth, Fit, ForScrew, Head, Hole, Mouth, at_centre, at_points, clearance, drill, for_insert, for_pipe,
    for_screw, for_thread, from_edges, insert, on_edge, on_face, pipe, seat, thread,
};
use geom::Frame;
use num::{Error, Result, Vec3};

const DOWN: Axis = Axis { origin: Vec3::new(10.0, 5.0, 10.0), direction: Vec3::new(0.0, 0.0, -1.0) };

fn bore(f: &mut Fix, places: &[Axis], what: &Hole) -> Result<()> {
    let body = hole::hole(&mut f.shapes, &f.block, &f.parts, places, what);
    either(f, body, |body: &Body| vec![body])
}

const SIMPLE: Hole = Hole { diameter: 5.0, taper: 0.0, depth: Depth::Shoulder(6.0), tip: None, mouth: Mouth::Plain };

fn finite(axis: Result<Axis>) -> Result<()> {
    let axis = axis?;
    let ok = axis.origin.length().is_finite() && (axis.direction.length() - 1.0).abs() < 1e-9;
    if ok { Ok(()) } else { Err(Error::broken("an axis that is none")) }
}

#[test]
fn holes() {
    let mut table = Table(Vec::new());
    table.add("ordinary", "", |f| bore(f, &[DOWN], &SIMPLE));
    table.each("diameter", "?", &BAD, |f, diameter| bore(f, &[DOWN], &Hole { diameter, ..SIMPLE }));
    table.each("diameter nothing", "hole", &[NAN, -1.0, 0.0], |f, diameter| {
        bore(f, &[DOWN], &Hole { diameter, ..SIMPLE })
    });
    table.each("taper", "?", &BAD, |f, taper| bore(f, &[DOWN], &Hole { taper, ..SIMPLE }));
    table.each("shoulder", "?", &BAD, |f, d| bore(f, &[DOWN], &Hole { depth: Depth::Shoulder(d), ..SIMPLE }));
    table.each("tip depth", "?", &BAD, |f, d| bore(f, &[DOWN], &Hole { depth: Depth::Tip(d), ..SIMPLE }));
    table.each("tip angle", "?", &BAD, |f, a| bore(f, &[DOWN], &Hole { tip: Some(a), ..SIMPLE }));
    for number in BAD {
        for which in 0..5 {
            table.add(format!("mouth {which} with {number:e}"), "?", move |f| {
                let mouth = match which {
                    0 => Mouth::Bore { diameter: number, depth: 2.0 },
                    1 => Mouth::Bore { diameter: 9.0, depth: number },
                    2 => Mouth::Sink { diameter: number, angle: 1.5, recess: 0.0 },
                    3 => Mouth::Sink { diameter: 9.0, angle: number, recess: 0.0 },
                    _ => Mouth::Sink { diameter: 9.0, angle: 1.5, recess: number },
                };
                bore(f, &[DOWN], &Hole { mouth, ..SIMPLE })
            });
        }
    }
    table.add("no place", "place", |f| bore(f, &[], &SIMPLE));
    table.add("the same place twice", "?", |f| bore(f, &[DOWN, DOWN], &SIMPLE));
    for (name, origin, direction) in [
        ("no direction", DOWN.origin, Vec3::ZERO),
        ("NaN direction", DOWN.origin, Vec3::Z * NAN),
        ("NaN origin", Vec3::X * NAN, DOWN.direction),
        ("1e300 away", Vec3::Z * 1e300, DOWN.direction),
        ("pointing away", DOWN.origin, Vec3::Z),
    ] {
        table.add(name, "?", move |f| bore(f, &[Axis { origin, direction }], &SIMPLE));
        table.add(format!("drill, {name}"), "?", move |f| {
            let body = drill(&mut f.shapes, &Axis { origin, direction }, &SIMPLE);
            either(f, body, |body: &Body| vec![body])
        });
    }
    for face in PLACES {
        let word = if face >= 6 { "face" } else { "?" };
        table.add(format!("up to face {face}"), word, move |f| {
            bore(f, &[DOWN], &Hole { depth: Depth::Face(face), ..SIMPLE })
        });
        table.add(format!("on_face {face}"), if face >= 6 { "face" } else { "" }, move |f| {
            finite(on_face(&f.shapes, &f.parts, face, Vec3::ZERO))
        });
        table.add(format!("on_edge face {face}"), "?", move |f| finite(on_edge(&f.shapes, &f.parts, face, 0, 0.5)));
        table.add(format!("from_edges face {face}"), "?", move |f| {
            finite(from_edges(&f.shapes, &f.parts, face, [(0, 1.0), (1, 1.0)]))
        });
    }
    for edge in [12, 99, u32::MAX] {
        table.add(format!("on_edge edge {edge}"), "edge", move |f| finite(on_edge(&f.shapes, &f.parts, 0, edge, 0.5)));
        table.add(format!("at_centre edge {edge}"), "edge", move |f| finite(at_centre(&f.shapes, &f.parts, edge)));
        table.add(format!("from_edges edge {edge}"), "edge", move |f| {
            finite(from_edges(&f.shapes, &f.parts, 0, [(edge, 1.0), (1, 1.0)]))
        });
    }
    table.add("at_centre of a straight edge", "circle", |f| finite(at_centre(&f.shapes, &f.parts, 0)));
    table.each("on_edge share", "?", &BAD, |f, share| {
        let edge = f.parts.faces[0].loops[0].edges[0].0;
        finite(on_edge(&f.shapes, &f.parts, 0, edge, share))
    });
    table.each("from_edges distance", "?", &BAD, |f, distance| {
        let edges = &f.parts.faces[0].loops[0].edges;
        let (a, b) = (edges[0].0, edges[1].0);
        finite(from_edges(&f.shapes, &f.parts, 0, [(a, distance), (b, 1.0)]))
    });
    table.add("on_face near NaN", "?", |f| finite(on_face(&f.shapes, &f.parts, 0, Vec3::X * NAN)));
    table.add("on_face near 1e300", "?", |f| finite(on_face(&f.shapes, &f.parts, 0, Vec3::X * 1e300)));
    table.add("on_face of another table", "table", |f| finite(on_face(&f.shapes, &f.other_parts, 0, Vec3::ZERO)));
    table.add("at_points, none", "", |_| {
        if at_points(&Frame::WORLD, &[]).is_empty() { Ok(()) } else { Err(Error::broken("a place from nothing")) }
    });
    table.run();
}

#[test]
fn tables() {
    let mut table = Table(Vec::new());
    for name in ["", " ", "M", "M00", "M-6", "M6.0.0", "M1e300", "NaN", "1/0", "M6x", "M6x0", "bolt", "\u{2153}", "G"] {
        table.add(format!("clearance {name:?}"), "?", move |_| clearance(name, Fit::Normal).map(drop));
        table.add(format!("thread {name:?}"), "?", move |_| thread(name).map(drop));
        table.add(format!("pipe {name:?}"), "?", move |_| pipe(name).map(drop));
        table.add(format!("seat {name:?}"), "?", move |_| seat(name, Head::Flat).map(drop));
        table.add(format!("insert {name:?}"), "?", move |_| insert(name).map(drop));
        table.add(format!("for_thread {name:?}"), "?", move |_| for_thread(name, Some(10.0)).map(drop));
        table.add(format!("for_pipe {name:?}"), "?", move |_| for_pipe(name, Depth::Through).map(drop));
        table.add(format!("for_insert {name:?}"), "?", move |_| for_insert(name).map(drop));
        table.add(format!("for_screw {name:?}"), "?", move |_| {
            for_screw(&ForScrew { size: name, fit: Fit::Close, head: Some(Head::Socket), depth: Depth::Through })
                .map(drop)
        });
    }
    table.add("clearance of no size", "?", |_| clearance("M7777", Fit::Loose).map(drop));
    table.each("thread length", "long", &BAD, |_, length| for_thread("M10", Some(length)).map(drop));
    table.add("the sizes of the lists are found", "", |_| {
        hole::sizes().try_for_each(|size| clearance(&size, Fit::Normal).map(drop))?;
        hole::threads().try_for_each(|name| thread(&name).map(drop))
    });
    table.run();
}
