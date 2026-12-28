// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Holes for screws, threads and inserts, by the tables of `sizes`.

use super::{DRILL_TIP, Depth, Fit, Head, Hole, Mouth, clearance, insert, pipe, seat, thread};
use num::{Error, Result};

/// A hole through which a screw goes without touching the wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForScrew<'a> {
    /// The size of the screw: M6 or 1/4.
    pub size: &'a str,
    /// How much room it has.
    pub fit: Fit,
    /// The head that sinks into the material; none leaves the hole plain.
    pub head: Option<Head>,
    /// Where the hole ends, mostly `Depth::Through`.
    pub depth: Depth,
}

/// The clearance hole of a screw, with the counterbore or countersink of its head. Refused for a size that the tables do
/// not have.
pub fn for_screw(screw: &ForScrew) -> Result<Hole> {
    let diameter = clearance(screw.size, screw.fit)?;
    let mouth = match screw.head.map(|head| seat(screw.size, head)).transpose()? {
        None => Mouth::Plain,
        Some(seat) if seat.angle > 0.0 => Mouth::Sink { diameter: seat.diameter, angle: seat.angle, recess: 0.0 },
        Some(seat) => Mouth::Bore { diameter: seat.diameter, depth: seat.depth },
    };
    Ok(Hole { diameter, taper: 0.0, depth: screw.depth, tip: Some(DRILL_TIP), mouth })
}

/// The hole into which a thread like M6, M8x1 or 1/4-20 UNC is cut, with the diameter of the tapping drill. The
/// thread itself is not a part of the shape. `length` is how far the thread is of use; the hole goes three pitches further,
/// as much as the lead of a common tap needs. None goes through all.
pub fn for_thread(name: &str, length: Option<f64>) -> Result<Hole> {
    let thread = thread(name)?;
    let depth = match length {
        None => Depth::Through,
        Some(length) if length > 0.0 && length.is_finite() => Depth::Shoulder(length + 3.0 * thread.pitch),
        Some(length) => return Err(Error::refused(format!("a thread cannot be {length} mm long"))),
    };
    Ok(Hole { tip: Some(DRILL_TIP), ..Hole::new(thread.drill, depth) })
}

/// The hole for a pipe thread like G 1/4, Rc 1/4 or NPT 1/4. For the tapered ones the wall leans by 1 in 32, as a
/// reamer leaves it, and has the diameter of the drill at its upper end.
pub fn for_pipe(name: &str, depth: Depth) -> Result<Hole> {
    let pipe = pipe(name)?;
    let taper = if pipe.tapered { (1.0f64 / 32.0).atan() } else { 0.0 };
    Ok(Hole { taper, tip: Some(DRILL_TIP), ..Hole::new(pipe.drill, depth) })
}

/// The hole for a heat-set insert with a thread like M3, with a flat bottom and the least depth of the table.
pub fn for_insert(size: &str) -> Result<Hole> {
    let insert = insert(size)?;
    Ok(Hole::new(insert.hole, Depth::Shoulder(insert.depth)))
}
