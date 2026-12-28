// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The outline of a drill in the half plane beside its axis: x is the distance from the axis, y the depth.

use super::{Depth, Hole, Mouth};
use crate::outline::SAME;
use crate::primitive::polygon;
use num::{Error, Result};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI};

/// What a hole consists of, checked: the radius at the top, the slope of the wall and the corners of the mouth.
struct Shape {
    radius: f64,
    slope: f64,
    /// From the edge of the mouth to where the wall begins, without the wall's own end.
    mouth: Vec<(f64, f64)>,
}

fn size(what: &str, value: f64) -> Result<f64> {
    if value > SAME && value.is_finite() {
        Ok(value)
    } else {
        Err(Error::refused(format!("a hole cannot have {what} of {value} mm")))
    }
}

/// Half of the full angle of a cone, as its slope away from the axis.
fn cone(what: &str, angle: f64) -> Result<f64> {
    if angle > 1e-6 && angle < PI - 1e-6 {
        Ok((angle / 2.0).tan())
    } else {
        Err(Error::refused(format!("{what} cannot have an angle of {} degrees", angle.to_degrees())))
    }
}

fn shape(hole: &Hole) -> Result<Shape> {
    let radius = size("a diameter", hole.diameter)? / 2.0;
    if !(hole.taper >= 0.0 && hole.taper < FRAC_PI_2 - 1e-6) {
        return Err(Error::refused(format!("the wall of a hole cannot lean by {} degrees", hole.taper.to_degrees())));
    }
    let slope = hole.taper.tan();
    let wide = |diameter: f64, what: &str| -> Result<f64> {
        let wide = size("a diameter", diameter)? / 2.0;
        if wide > radius + SAME {
            Ok(wide)
        } else {
            Err(Error::refused(format!("{what} of {diameter} mm is not wider than the hole of {} mm", hole.diameter)))
        }
    };
    let mouth = match hole.mouth {
        Mouth::Plain => vec![(radius, 0.0)],
        Mouth::Bore { diameter, depth } => {
            let (wide, depth) = (wide(diameter, "a counterbore")?, size("a counterbore with a depth", depth)?);
            vec![(wide, 0.0), (wide, depth), (radius - depth * slope, depth)]
        }
        Mouth::Sink { diameter, angle, recess } => {
            let (wide, cone) = (wide(diameter, "a countersink")?, cone("a countersink", angle)?);
            if !(recess >= 0.0 && recess.is_finite()) {
                return Err(Error::refused(format!("a countersink cannot begin {recess} mm deep")));
            }
            if cone <= slope {
                return Err(Error::refused("a countersink has to open wider than the wall of its hole"));
            }
            let depth = (wide + recess * cone - radius) / (cone - slope);
            let mut corners = vec![(wide, 0.0), (wide, recess), (radius - depth * slope, depth)];
            corners.dedup_by(|b, a| b.0 == a.0 && b.1 - a.1 <= SAME);
            corners
        }
    };
    Ok(Shape { radius, slope, mouth })
}

/// How deep the counterbore or countersink goes, in millimetres; 0 without one.
pub(super) fn mouth_depth(hole: &Hole) -> Result<f64> {
    let shape = shape(hole)?;
    Ok(shape.mouth[shape.mouth.len() - 1].1)
}

/// The whole tool from the place down. `far` is a depth below the body, for the holes without a depth of their own.
pub(super) fn outline(hole: &Hole, far: f64) -> Result<Border> {
    let Shape { radius, slope, mut mouth } = shape(hole)?;
    let begin = mouth[mouth.len() - 1].1;
    // What is left of the point is as high as its radius over the slope of its side.
    let tip = hole.tip.map(|angle| cone("the point of a hole", angle)).transpose()?;
    let (end, bottom) = match hole.depth {
        Depth::Shoulder(depth) => {
            let end = size("a depth", depth)?;
            (end, tip.map(|tip| end + (radius - end * slope) / tip))
        }
        Depth::Tip(depth) => {
            let bottom = size("a depth", depth)?;
            match tip {
                None => (bottom, None),
                // Where the leaning wall meets the cone of the point
                Some(tip) if tip > slope => ((bottom - radius / tip) / (1.0 - slope / tip), Some(bottom)),
                Some(_) => return Err(Error::refused("the point of a hole is sharper than its wall")),
            }
        }
        Depth::Through | Depth::Next | Depth::Face(_) => (far.max(begin + 1.0), None),
    };
    if end <= begin + SAME {
        return Err(Error::refused(if begin > 0.0 {
            format!(
                "a hole with its wall ending {end} mm deep ends above its counterbore or countersink, {begin} mm deep"
            )
        } else {
            format!("the point of the hole is higher than the hole is deep: its wall would end {end} mm deep")
        }));
    }
    let last = radius - end * slope;
    if last <= SAME {
        return Err(Error::refused(format!("the leaning walls of the hole meet {} mm deep", radius / slope)));
    }
    if let Some(tip) = tip
        && bottom.is_some()
        && tip <= slope
    {
        return Err(Error::refused("the point of a hole is sharper than its wall"));
    }
    mouth.push((last, end));
    mouth.push((0.0, bottom.unwrap_or(end)));
    // Counter-clockwise: down along the axis comes last.
    let mut corners = vec![(0.0, 0.0)];
    corners.extend(mouth);
    Ok(polygon(&corners))
}

/// The cylinder over the mouth, up to a height above the body; `top` is below 0.
pub(super) fn upwards(hole: &Hole, top: f64) -> Result<Border> {
    let wide = shape(hole)?.mouth[0].0;
    Ok(polygon(&[(0.0, top), (wide, top), (wide, 0.0), (0.0, 0.0)]))
}
