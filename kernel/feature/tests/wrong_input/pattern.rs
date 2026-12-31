// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! `pattern`: places, copies and steps done again.

use crate::fix::{BAD, Fix, INF, NAN, Table, sound};
use body::Body;
use feature::{
    Along, Axis, Change, Distance, Operation, Row, Step, along, circle, circle_level, combined, copies, feature_of,
    grid, hexagonal, joined, mirrored, onto_frames, onto_points, random, repeated, repeated_faces, rows, screw, square,
    varied, without,
};
use geom::{Curve, Frame, Segment};
use num::{Error, Matrix, Result, Vec3};
use sketch::Border;

const Z: Axis = Axis { origin: Vec3::ZERO, direction: Vec3::Z };
const ROW: Row = Row { direction: Vec3::X, count: 3, spacing: 50.0, symmetric: false };

fn all_sound(f: &Fix, bodies: &[Body]) -> Result<()> {
    bodies.iter().try_for_each(|body| sound(&f.shapes, body).map_err(Error::broken))
}

fn line(from: Vec3, way: Vec3, length: f64) -> Segment {
    Segment { curve: Curve::Line { origin: from, direction: way }, start: 0.0, end: length }
}

fn border() -> Vec<Border> {
    let at = [Vec3::ZERO, Vec3::X * 20.0, Vec3::new(20.0, 20.0, 0.0), Vec3::Y * 20.0];
    vec![(0..4).map(|i| (i as u32, line(at[i], (at[(i + 1) % 4] - at[i]) * 0.05, 20.0))).collect()]
}

fn places(list: Result<Vec<Matrix>>) -> Result<()> {
    let list = list?;
    let finite = list.iter().all(|m| [m.x, m.y, m.z, m.origin].iter().all(|v| v.length().is_finite()));
    if finite { Ok(()) } else { Err(Error::broken("a place that is no number")) }
}

#[test]
fn places_in_rows_and_circles() {
    let mut table = Table(Vec::new());
    table.each("row spacing", "", &[1e-300, -1.0], |_, spacing| places(rows(&Row { spacing, ..ROW }, None)));
    table.each("row spacing", "pattern", &[NAN, INF, -INF, 0.0], |_, spacing| {
        places(rows(&Row { spacing, ..ROW }, None))
    });
    table.add("row spacing 1e300", "", |_| places(rows(&Row { spacing: 1e300, count: 2, ..ROW }, None)));
    table.add("row beyond the numbers", "beyond all numbers", |_| {
        places(rows(&Row { spacing: 1e308, count: 100, ..ROW }, None))
    });
    for (name, direction) in [("no", Vec3::ZERO), ("NaN", Vec3::X * NAN), ("endless", Vec3::X * INF)] {
        table
            .add(format!("row, {name} direction"), "direction", move |_| places(rows(&Row { direction, ..ROW }, None)));
    }
    table.add("row of none", "count", |_| places(rows(&Row { count: 0, ..ROW }, None)));
    table.add("row of too many", "cop", |_| places(rows(&Row { count: u32::MAX, ..ROW }, None)));
    table.add("two long rows", "cop", |_| {
        let long = Row { count: 100_000, ..ROW };
        places(rows(&long, Some(&Row { direction: Vec3::Y, ..long })))
    });
    table.add("grid of nothing", "", |_| places(grid(&[])));
    table.add("grid of many rows", "cop", |_| places(grid(&[Row { count: 100, ..ROW }; 8])));
    for number in BAD {
        let word = if number.is_finite() && number != 0.0 { "" } else { "pattern" };
        table.add(format!("row by total {number}"), word, move |_| {
            places(Row::over(Vec3::X, 3, number, false).and_then(|row| rows(&row, None)))
        });
    }
    table.each("circle angle", "angle", &[NAN, INF, -INF, 1e300], |_, total| places(circle(&Z, 4, total, false)));
    table.add("circle angle 0", "same place", |_| places(circle(&Z, 4, 0.0, false)));
    table.add("circle of none", "count", |_| places(circle(&Z, 0, 1.0, false)));
    table.add("circle of too many", "cop", |_| places(circle(&Z, u32::MAX, 1.0, false)));
    let axes = [
        ("no direction", Vec3::ZERO, Vec3::ZERO),
        ("NaN direction", Vec3::ZERO, Vec3::Z * NAN),
        ("NaN origin", Vec3::X * NAN, Vec3::Z),
    ];
    for (name, origin, direction) in axes {
        let axis = Axis { origin, direction };
        table.add(format!("circle, {name}"), "axis", move |_| places(circle(&axis, 4, 1.0, false)));
        table
            .add(format!("circle_level, {name}"), "axis", move |_| places(circle_level(&axis, Vec3::X, 4, 1.0, false)));
        table.add(format!("screw, {name}"), "axis", move |_| places(screw(&axis, 4, 1.0, 5.0, false)));
    }
    table.each("circle_level centre", "", &[NAN, INF], |_, x| {
        match circle_level(&Z, Vec3::new(x, 1.0, 0.0), 4, 1.0, false) {
            Ok(list) => places(Ok(list)),
            Err(_) => Ok(()),
        }
    });
    table.add("circle_level on the axis", "axis", |_| places(circle_level(&Z, Vec3::Z, 4, 1.0, false)));
    table.each("screw angle", "angle", &[NAN, INF, -INF], |_, angle| places(screw(&Z, 4, angle, 5.0, false)));
    table.each("screw rise", "rise", &[NAN, INF, -INF, 0.0], |_, rise| places(screw(&Z, 4, 1.0, rise, false)));
    table.add("screw of too many", "cop", |_| places(screw(&Z, u32::MAX, 1.0, 5.0, false)));
    table.add("screw beyond the numbers", "beyond all numbers", |_| places(screw(&Z, 100_000, 1.0, 1e308, false)));
    table.run();
}

#[test]
fn places_on_points_frames_and_areas() {
    let mut table = Table(Vec::new());
    table.add("no points", "", |_| places(onto_points(Vec3::ZERO, &[])));
    table.add("the same point twice", "two points", |_| places(onto_points(Vec3::ZERO, &[Vec3::X, Vec3::X])));
    for number in [NAN, INF] {
        table.add(format!("a point {number}"), "finite", move |_| places(onto_points(Vec3::ZERO, &[Vec3::X * number])));
        table.add(format!("from {number}"), "finite", move |_| places(onto_points(Vec3::X * number, &[Vec3::X])));
    }
    table.add("no frames", "", |_| places(onto_frames(&Frame::WORLD, &[])));
    let bad = [
        ("no axes", Frame { x: Vec3::ZERO, y: Vec3::ZERO, z: Vec3::ZERO, ..Frame::WORLD }),
        ("NaN origin", Frame { origin: Vec3::X * NAN, ..Frame::WORLD }),
        ("NaN axis", Frame { z: Vec3::Z * NAN, ..Frame::WORLD }),
        ("left-handed", Frame { z: -Vec3::Z, ..Frame::WORLD }),
    ];
    for (name, frame) in bad {
        table.add(format!("onto a frame: {name}"), "frame", move |_| places(onto_frames(&Frame::WORLD, &[frame])));
        table.add(format!("from a frame: {name}"), "frame", move |_| places(onto_frames(&frame, &[Frame::WORLD])));
    }
    table.add("combined, empty", "original", |_| places(combined(&[], &[Matrix::IDENTITY])));
    table.add("combined, no original", "original", |_| {
        let other = Matrix { origin: Vec3::X, ..Matrix::IDENTITY };
        places(combined(&[other], &[Matrix::IDENTITY]))
    });
    table.add("combined, too many", "cop", |_| {
        let list = rows(&Row { count: 1000, ..ROW }, None)?;
        places(combined(&list, &list))
    });
    table.add("without the original", "original", |_| places(without(&[Matrix::IDENTITY], &[0])));
    table.add("without number 7", "no copy 7", |_| places(without(&rows(&ROW, None)?, &[7])));
    table.add("without the largest number", "no copy", |_| places(without(&rows(&ROW, None)?, &[usize::MAX])));
    table.add("without of nothing", "no copy", |_| places(without(&[], &[1])));
    let change = Change { centre: Vec3::ZERO, growth: 0.0, axis: Vec3::Z, angle: 0.1 };
    table.each("varied growth", "scal", &[NAN, INF], move |_, growth| {
        places(varied(&rows(&ROW, None)?, &Change { growth, ..change }))
    });
    table.each("varied growth", "times the size", &[-INF, -1.0], move |_, growth| {
        places(varied(&rows(&ROW, None)?, &Change { growth, ..change }))
    });
    table.each("varied angle", "", &[NAN, INF], move |_, angle| {
        match varied(&rows(&ROW, None)?, &Change { angle, ..change }) {
            Ok(list) => places(Ok(list)),
            Err(_) => Ok(()),
        }
    });
    table.add("varied, NaN centre", "", move |_| {
        match varied(&rows(&ROW, None)?, &Change { centre: Vec3::X * NAN, ..change }) {
            Ok(list) => places(Ok(list)),
            Err(_) => Ok(()),
        }
    });
    table.add("varied, no axis", "", move |_| {
        match varied(&rows(&ROW, None)?, &Change { axis: Vec3::ZERO, ..change }) {
            Ok(list) => places(Ok(list)),
            Err(_) => Ok(()),
        }
    });
    for spacing in [NAN, INF, -INF, -1.0, 0.0, 1e-300, 1e-7] {
        table.add(format!("square spacing {spacing}"), "", move |_| {
            refused_or_finite(square(&Frame::WORLD, &border(), spacing, 0.0, 0.0))
        });
        table.add(format!("hexagonal spacing {spacing}"), "", move |_| {
            refused_or_finite(hexagonal(&Frame::WORLD, &border(), spacing, 0.0, 0.0))
        });
    }
    for number in BAD {
        table.add(format!("square angle and margin {number}"), "", move |_| {
            refused_or_finite(square(&Frame::WORLD, &border(), 5.0, number, 0.0))?;
            refused_or_finite(hexagonal(&Frame::WORLD, &border(), 5.0, 0.0, number))?;
            refused_or_finite(random(&Frame::WORLD, &border(), 5, 1.0, number, 1))?;
            refused_or_finite(random(&Frame::WORLD, &border(), 5, number, 0.0, 1))
        });
    }
    table.add("random, no outline", "outline", |_| random(&Frame::WORLD, &[], 3, 1.0, 0.0, 1).map(drop));
    table.add("random, far too many", "count", |_| random(&Frame::WORLD, &border(), usize::MAX, 0.0, 0.0, 1).map(drop));
    table.add("random, more than fit", "", |_| refused_or_finite(random(&Frame::WORLD, &border(), 1000, 15.0, 0.0, 1)));
    table.add("square, no outline", "outline", |_| square(&Frame::WORLD, &[], 5.0, 0.0, 0.0).map(drop));
    table.add("square, NaN place", "plane", |_| {
        let place = Frame { origin: Vec3::X * NAN, ..Frame::WORLD };
        square(&place, &border(), 5.0, 0.0, 0.0).map(drop)
    });
    table.run();
}

/// Either an error that is no fault of the kernel, or points that are numbers.
fn refused_or_finite(points: Result<Vec<Vec3>>) -> Result<()> {
    match points {
        Ok(points) if points.iter().all(|p| p.length().is_finite()) => Ok(()),
        Ok(_) => Err(Error::broken("a point that is no number")),
        Err(error) if error.fault == num::Fault::Broken => Err(error),
        Err(_) => Ok(()),
    }
}

#[test]
fn places_along_a_path() {
    let mut table = Table(Vec::new());
    let path = vec![line(Vec3::ZERO, Vec3::X, 100.0)];
    let step = move |path: &[Segment], count, distance, start| {
        places(along(&Along { path, count, distance, start, symmetric: false, turns: true }))
    };
    let p = path.clone();
    table.add("an ordinary path", "", move |_| step(&p, 3, Distance::Step(10.0), 0.0));
    table.add("no path", "path", move |_| step(&[], 3, Distance::Step(10.0), 0.0));
    let p = path.clone();
    table.add("no copy", "count", move |_| step(&p, 0, Distance::Step(10.0), 0.0));
    let p = path.clone();
    table.add("too many copies", "cop", move |_| step(&p, u32::MAX, Distance::Whole, 0.0));
    for number in [NAN, INF, -INF, 1e300, 0.0] {
        let p = path.clone();
        table.add(format!("step {number}"), "", move |_| refuse(step(&p, 3, Distance::Step(number), 0.0)));
        let p = path.clone();
        table.add(format!("total {number}"), "", move |_| refuse(step(&p, 3, Distance::Total(number), 0.0)));
        let p = path.clone();
        table.add(format!("start {number}"), "", move |_| refuse(step(&p, 3, Distance::Step(1.0), number)));
    }
    let pieces = [
        ("no length", line(Vec3::ZERO, Vec3::X, 0.0)),
        ("NaN length", line(Vec3::ZERO, Vec3::X, NAN)),
        ("endless", line(Vec3::ZERO, Vec3::X, INF)),
        ("no direction", line(Vec3::ZERO, Vec3::ZERO, 10.0)),
        ("NaN origin", line(Vec3::X * NAN, Vec3::X, 10.0)),
        ("1e300 long", line(Vec3::ZERO, Vec3::X, 1e300)),
        ("backwards", line(Vec3::ZERO, Vec3::X, -10.0)),
    ];
    for (name, piece) in pieces {
        let p = vec![piece];
        table.add(format!("path {name}"), "", move |_| refuse(step(&p, 3, Distance::Step(1.0), 0.0)));
    }
    let p = vec![path[0].clone(), line(Vec3::Y * 5.0, Vec3::X, 10.0)];
    table.add("a gap", "gap", move |_| step(&p, 3, Distance::Step(1.0), 0.0));
    table.run();
}

/// Taken or refused, but no fault of the kernel.
fn refuse(result: Result<()>) -> Result<()> {
    match result {
        Err(error) if error.fault == num::Fault::Broken => Err(error),
        _ => Ok(()),
    }
}

#[test]
fn copies_and_steps() {
    let mut table = Table(Vec::new());
    let shift = |x: f64| Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY };
    let flat = Matrix { z: Vec3::ZERO, ..Matrix::IDENTITY };
    table.add("copies, no place", "", |f| {
        let list = copies(&mut f.shapes, &f.block, &[])?;
        all_sound(f, &list)
    });
    table.add("copies of an empty body", "", |f| copies(&mut f.shapes, &f.empty, &[Matrix::IDENTITY]).map(drop));
    table.add("copies, flat", "move", move |f| copies(&mut f.shapes, &f.block, &[flat]).map(drop));
    table.add("copies, NaN", "move", move |f| copies(&mut f.shapes, &f.block, &[shift(NAN)]).map(drop));
    table.add("copies of another table", "table", move |f| copies(&mut f.shapes, &f.other, &[shift(1.0)]).map(drop));
    table.add("joined, nothing", "", |f| joined(&mut f.shapes, &[], &[Matrix::IDENTITY]).map(drop));
    table.add("joined, no place", "original", |f| joined(&mut f.shapes, &[&f.block], &[]).map(drop));
    table.add("joined, the same place twice", "", move |f| {
        let body = joined(&mut f.shapes, &[&f.block], &[shift(0.0), shift(0.0)])?;
        all_sound(f, &[body])
    });
    table.add("joined, NaN", "move", move |f| joined(&mut f.shapes, &[&f.block], &[shift(0.0), shift(NAN)]).map(drop));
    table.add("joined of another table", "surface", move |f| {
        joined(&mut f.shapes, &[&f.other], &[shift(0.0), shift(1.0)]).map(drop)
    });
    for (name, z) in [("no normal", Vec3::ZERO), ("NaN normal", Vec3::Z * NAN)] {
        table.add(format!("mirrored, {name}"), "mirror", move |f| {
            mirrored(&mut f.shapes, &f.block, &Frame { z, ..Frame::WORLD }).map(drop)
        });
    }
    table.add("mirrored onto itself", "", |f| {
        let body = mirrored(&mut f.shapes, &f.block, &Frame::WORLD)?;
        all_sound(f, &[body])
    });
    table.add("mirrored, empty", "", |f| mirrored(&mut f.shapes, &f.empty, &Frame::WORLD).map(drop));
    table.add("feature_of nothing", "faces", |f| feature_of(&mut f.shapes, &f.block, &f.parts, &[]).map(drop));
    table.add("feature_of face 99", "faces", |f| feature_of(&mut f.shapes, &f.block, &f.parts, &[99]).map(drop));
    table.add("feature_of a sheet", "solid", |f| feature_of(&mut f.shapes, &f.sheet, &f.sheet_parts, &[0]).map(drop));
    table.add("feature_of all faces", "", |f| {
        refuse(feature_of(&mut f.shapes, &f.block, &f.parts, &[0, 1, 2, 3, 4, 5]).map(drop))
    });
    table.add("feature_of a face twice", "", |f| {
        refuse(feature_of(&mut f.shapes, &f.block, &f.parts, &[0, 0]).map(drop))
    });
    table.add("feature_of, another body's faces", "", |f| {
        refuse(feature_of(&mut f.shapes, &f.bar, &f.parts, &[5]).map(drop))
    });
    table.add("repeated_faces 99", "faces", move |f| {
        repeated_faces(&mut f.shapes, &f.block, &f.parts, &[99], &[shift(1.0)]).map(drop)
    });
    table.add("repeated_faces, NaN", "", move |f| {
        refuse(repeated_faces(&mut f.shapes, &f.block, &f.parts, &[0], &[Matrix::IDENTITY, shift(NAN)]).map(drop))
    });
    table.add("repeated, no step", "", |f| {
        refuse(repeated(&mut f.shapes, &f.block, &[], &[Matrix::IDENTITY]).map(drop))
    });
    table.add("repeated, no place", "", |f| {
        let step = Step { tool: &f.bar, operation: Operation::Cut };
        refuse(repeated(&mut f.shapes, &f.block, &[step], &[]).map(drop))
    });
    table.add("repeated on a sheet", "solid", move |f| {
        let step = Step { tool: &f.bar, operation: Operation::Cut };
        repeated(&mut f.shapes, &f.sheet, &[step], &[Matrix::IDENTITY, shift(10.0)]).map(drop)
    });
    table.add("repeated, empty tool", "empty", move |f| {
        let step = Step { tool: &f.empty, operation: Operation::Cut };
        repeated(&mut f.shapes, &f.block, &[step], &[Matrix::IDENTITY, shift(10.0)]).map(drop)
    });
    table.add("repeated, tool of another table", "table", move |f| {
        let step = Step { tool: &f.other, operation: Operation::Cut };
        repeated(&mut f.shapes, &f.block, &[step], &[Matrix::IDENTITY, shift(10.0)]).map(drop)
    });
    table.add("repeated, NaN", "", move |f| {
        let step = Step { tool: &f.bar, operation: Operation::Cut };
        refuse(repeated(&mut f.shapes, &f.block, &[step], &[Matrix::IDENTITY, shift(NAN)]).map(drop))
    });
    table.run();
}
