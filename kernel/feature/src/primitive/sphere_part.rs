// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Zones, caps and slices of a ball.

use super::{check, circle, line, turn};
use crate::outline::SAME;
use crate::turned::turned;
use body::{Body, Shapes};
use geom::{Frame, Segment};
use num::{Error, Result};

/// The part of a ball between two planes across the axis, and up to `angle` around it, above 0 and up to a whole turn, in
/// radians. The centre is the origin of the frame. The `heights` count from there along z in millimetres and may come in
/// any order: the radius itself, below 0 and above, gives a slice from pole to pole, one of them a cap, none a zone.
///
/// Refused: a radius below 1e-6 mm, heights beyond the ball or less than 1e-6 mm apart, and an angle of 0 or beyond a
/// turn.
pub fn sphere_part(shapes: &mut Shapes, place: &Frame, radius: f64, heights: [f64; 2], angle: f64) -> Result<Body> {
    check("a part of a sphere", place, &[radius, heights[0], heights[1]])?;
    let (low, high) = (heights[0].min(heights[1]), heights[0].max(heights[1]));
    if radius <= SAME || low < -radius || high > radius || high - low <= SAME {
        return Err(Error::refused(format!("a part of a sphere with the radius {radius} mm from {low} to {high} mm")));
    }
    // How far the rim lies from the axis. A rim that is hardly wider than a point is the pole.
    let rim = |height: f64| {
        let wide = ((radius - height) * (radius + height)).sqrt();
        if wide > SAME { (wide, height) } else { (0.0, radius.copysign(height)) }
    };
    let (below, above) = (rim(low), rim(high));
    let widest = if low < 0.0 && high > 0.0 { radius } else { below.0.max(above.0) };
    let angles = turn("a part of a sphere", angle, widest)?;
    let round = Segment { start: below.1.atan2(below.0), end: above.1.atan2(above.0), ..circle(0.0, radius) };
    let mut border = vec![(0, round)];
    let corners = [above, (0.0, above.1), (0.0, below.1), below];
    let ways = corners.windows(2).filter(|ends| ends[0] != ends[1]);
    border.extend(ways.zip(1..).map(|(ends, number)| (number, line(ends[0], ends[1]))));
    turned(shapes, place, &[border], angles, true)
}
