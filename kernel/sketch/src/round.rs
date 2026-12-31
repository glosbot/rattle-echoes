// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::plane::{REACH, TOUCH, given};
use crate::{Curve, CurveKind, Drawing};
use num::{Error, Result, Vec3};

/// Two directions whose cross product is shorter than this run along each other. An arc between them would begin more
/// than a hundred metres away from the corner for every millimetre of its radius.
const ALONG: f64 = 1e-5;

/// Rounds the corner of two curves with an arc and trims both back to it. Returns the number of the arc, which is
/// an ordinary curve of the drawing and runs counter-clockwise like all arcs.
///
/// Each curve comes with a point near the part that stays. The point counts only where the curves cross; where they
/// meet in their ends, it can be the corner itself. Of several places where they meet the one nearest to both points
/// counts. Curves that stop before they meet go on: lines straight, arcs and ellipses around their centre, splines as
/// `edit::extend` says. Of several arcs that fit, the one counts whose curves keep the parts nearest to the points; it
/// always turns by less than half a turn. A closed curve, such as a whole circle, stays whole. The radius is in
/// millimetres.
///
/// The arc shares its ends with the curves. An end that nothing else hangs on moves there with its point; otherwise the
/// curve gets a new point, and the old one stays where it is.
///
/// Refused: a radius that leaves nothing of a curve, curves along each other, a reference, and a crossing whose point
/// lies on it. Curves that leave the plane of the sketch are missing. After an error the drawing is as it was.
pub fn round_corner(drawing: &mut Drawing, first: (u32, Vec3), second: (u32, Vec3), radius: f64) -> Result<u32> {
    if !(radius > 0.0 && radius <= REACH) {
        return Err(Error::refused(format!("a corner cannot be rounded with a radius of {radius} mm")));
    }
    if first.0 == second.0 {
        return Err(Error::refused("a corner needs two different curves"));
    }
    given(first.1)?;
    given(second.1)?;
    let straight =
        |curve: u32| matches!(drawing.curves.get(curve as usize), Some(Curve { kind: CurveKind::Line { .. }, .. }));
    if !(straight(first.0) && straight(second.0)) {
        return crate::edit::round(drawing, first, second, radius);
    }
    let lines = [Line::of(drawing, first.0)?, Line::of(drawing, second.0)?];
    let corner = corner(&lines)?;
    let sides = [lines[0].side(corner, first.1)?, lines[1].side(corner, second.1)?];
    let [u, v] = [sides[0].away, sides[1].away];
    let across = u.cross(v);
    // The cotangent of half the angle between the lines.
    let back = radius * (1.0 + u.dot(v)) / across.length();
    for side in &sides {
        if side.length - back <= TOUCH {
            let length = side.length;
            return Err(Error::refused(format!(
                "a radius of {radius} mm needs {back} mm of a line that has {length} mm"
            )));
        }
    }
    let touching = [corner + u * back, corner + v * back];
    let Some(inwards) = (v - u * u.dot(v)).unit() else {
        return Err(Error::broken("lines that cross have no direction from one to the other"));
    };
    let centre = drawing.point(touching[0] + inwards * radius);
    let on_first = drawing.pull(sides[0].curve, sides[0].at_end, touching[0])?;
    let on_second = drawing.pull(sides[1].curve, sides[1].at_end, touching[1])?;
    // The arc turns the other way than the corner does.
    let (start, end) = if across.z < 0.0 { (on_first, on_second) } else { (on_second, on_first) };
    drawing.curves.push(Curve { kind: CurveKind::Arc { centre, start, end }, construction: false, reference: false });
    Ok(drawing.curves.len() as u32 - 1)
}

struct Line {
    curve: u32,
    ends: [Vec3; 2],
}

/// The part of a line that stays.
struct Side {
    curve: u32,
    /// The direction from the corner along it, with length 1.
    away: Vec3,
    /// How far it reaches from the corner.
    length: f64,
    /// Whether the line ends in the corner. Otherwise it starts there.
    at_end: bool,
}

impl Line {
    fn of(drawing: &Drawing, curve: u32) -> Result<Line> {
        let segment = drawing.segment(curve)?;
        let drawn = &drawing.curves[curve as usize];
        if drawn.reference {
            return Err(Error::refused("a curve that follows a body cannot be trimmed"));
        }
        let CurveKind::Line { .. } = drawn.kind else {
            return Err(Error::missing("sketch::round_corner at a curve that is not straight", "sketch"));
        };
        let ends = [segment.start_point(), segment.end_point()];
        if (ends[1].z - ends[0].z).abs() > TOUCH {
            return Err(Error::missing("sketch::round_corner for lines that leave the plane of the sketch", "sketch"));
        }
        Ok(Line { curve, ends })
    }

    fn side(&self, corner: Vec3, near: Vec3) -> Result<Side> {
        let [start, end] = self.ends.map(|end| (end - corner).length());
        let crossed = start > TOUCH && end > TOUCH && (self.ends[0] - corner).dot(self.ends[1] - corner) < 0.0;
        let at_end = if crossed {
            let along = (near - corner).dot(self.ends[0] - corner) / start;
            if along.abs() <= TOUCH {
                return Err(Error::refused(
                    "two lines cross, and the point on their crossing does not say which part stays",
                ));
            }
            along > 0.0
        } else {
            start > end
        };
        let far = self.ends[usize::from(!at_end)] - corner;
        let Some(away) = far.unit() else {
            return Err(Error::broken("the corner lies on both ends of a line"));
        };
        Ok(Side { curve: self.curve, away, length: far.length(), at_end })
    }
}

/// Where two lines meet, or would meet if they were longer.
fn corner([first, second]: &[Line; 2]) -> Result<Vec3> {
    let ways = [first, second].map(|line| line.ends[1] - line.ends[0]);
    let across = ways[0].cross(ways[1]).z;
    if across.abs() <= ALONG * ways[0].length() * ways[1].length() {
        return Err(Error::refused("two lines along each other have no corner"));
    }
    // Ends that meet are the corner to the last digit.
    for p in first.ends {
        if second.ends.iter().any(|q| (*q - p).length() <= TOUCH) {
            return Ok(p);
        }
    }
    if (second.ends[0].z - first.ends[0].z).abs() > TOUCH {
        return Err(Error::refused("two lines in different heights have no corner"));
    }
    Ok(first.ends[0] + ways[0] * ((second.ends[0] - first.ends[0]).cross(ways[1]).z / across))
}
