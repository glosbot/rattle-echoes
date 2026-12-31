// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Open runs of lines and arcs and their offsets, in the plane of the sketch and on tilted ones.

use crate::judged_curves::exact;
use crate::offset_rows::{add, centre};
use geom::{Curve, Frame, Segment};
use num::{Result, Vec3};
use sketch::{CurveKind, Drawing, paths, shapes};

/// Draws rows `[kind, x, y, bulge]` as an open run in a plane: each row is a piece to the point of the next one. A level
/// plane gets ordinary arcs, another one exact curves. The last row is only the end point.
pub fn run(drawing: &mut Drawing, rows: &[Vec<f64>], frame: &Frame) -> Vec<u32> {
    let level = frame.z.cross(Vec3::Z).length() < 1e-12;
    let at = |row: &[f64]| Vec3::new(row[1], row[2], 0.0);
    let corners: Vec<u32> = rows.iter().map(|row| drawing.point(frame.point(at(row)))).collect();
    let mut curves = Vec::new();
    for (i, pair) in rows.windows(2).enumerate() {
        let (a, b) = (at(&pair[0]), at(&pair[1]));
        let (start, end) = (corners[i], corners[i + 1]);
        if pair[0][0] == 0.0 {
            curves.push(add(drawing, CurveKind::Line { start, end }));
            continue;
        }
        let bulge = pair[0][3];
        let middle = centre(a, b, bulge);
        if level {
            let middle = drawing.point(frame.point(middle));
            let (start, end) = if bulge > 0.0 { (start, end) } else { (end, start) };
            curves.push(add(drawing, CurveKind::Arc { centre: middle, start, end }));
        } else {
            let z = if bulge > 0.0 { frame.z } else { -frame.z };
            let way = frame.vector(a - middle);
            let circle = Frame::new(frame.point(middle), z, way).expect("an arc of a case");
            let sweep = 4.0 * bulge.abs().atan();
            let segment =
                Segment { curve: Curve::Circle { frame: circle, radius: way.length() }, start: 0.0, end: sweep };
            curves.push(exact(drawing, segment));
        }
    }
    curves
}

/// A point just beside the middle of the first piece, to its left when `side` is positive.
pub fn towards(rows: &[Vec<f64>], frame: &Frame, side: f64) -> Vec3 {
    let (a, b) = (Vec3::new(rows[0][1], rows[0][2], 0.0), Vec3::new(rows[1][1], rows[1][2], 0.0));
    let way = (b - a).unit().expect("a first piece with a length");
    let left = Vec3::new(-way.y, way.x, 0.0);
    let middle = (a + b) * 0.5;
    frame.point(middle + left * (0.01 * side.signum()))
}

/// Joins the ends of the old run to those of the new one with two lines, at a right angle to the run.
pub fn closed(drawing: &mut Drawing, old: &[u32], new: &[u32]) -> Result<()> {
    let ends = |drawing: &Drawing, curves: &[u32]| -> Result<[Vec3; 2]> {
        let mut borders = paths(drawing, curves)?;
        assert_eq!(borders.len(), 1, "one run");
        let border = borders.remove(0);
        Ok([border[0].1.start_point(), border[border.len() - 1].1.end_point()])
    };
    let (old, new) = (ends(drawing, old)?, ends(drawing, new)?);
    for a in old {
        let b = new[usize::from((new[0] - a).length() > (new[1] - a).length())];
        shapes::line(drawing, a, b)?;
    }
    Ok(())
}
