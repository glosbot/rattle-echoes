// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Flat areas made larger or smaller.

use super::region::region;
use super::sweep::{Old, Origin, Run, Sweep};
use super::{Corners, Ends, checked};
use crate::area::{Area, in_space};
use crate::plane::given_plane;
use geom::Segment;
use num::{Error, Result, Vec3};

/// Areas whose border lies a distance in millimetres further out than that of the given ones, or further in when it is
/// negative. Holes get smaller where the area grows. All given areas grow together: what then overlaps or touches becomes
/// one area.
///
/// An area that falls apart comes back as several, one of which nothing is left is missing, and an empty list says that
/// nothing is left at all; that is no error. In corners that point to the side to which the border moves, `corners` says
/// what stands there. In the others the new sides just meet.
///
/// The result holds everything that the inside, the strips beside its sides and the fillings of its corners cover, or
/// what they leave of the inside. A side that vanishes on the way needs no rule of its own then.
///
/// The areas have to lie in one plane, and may touch and overlap. A piece of a new border has the number of the piece
/// that it runs beside, and one in a corner the number of the piece before the corner. Arcs stay arcs; beside an ellipse
/// or a spline runs a spline within 0.0000001 mm of the true curve. Where two areas only touch in a point, or an area
/// touches itself, they stay two or have a hole that touches the border.
///
/// Refused: a distance that is 0 or not a number, areas of different planes, sharp corners between curves that come
/// straight back on each other.
pub fn offset_areas(areas: &[Area], distance: f64, corners: Corners) -> Result<Vec<Area>> {
    checked(distance)?;
    areas.iter().try_for_each(|area| given_plane(&area.place))?;
    let Some(first) = areas.first() else { return Ok(Vec::new()) };
    if areas.iter().any(|area| area.place != first.place) {
        return Err(Error::refused("areas of different planes cannot get an offset together"));
    }
    let borders: Vec<_> = areas.iter().flat_map(|area| area.borders.iter().cloned()).collect();
    let borders = match areas {
        [_] => borders.iter().map(|border| area2d::closed(border)).collect::<Result<_>>()?,
        _ => {
            let joined = area2d::join(&borders)?;
            joined.into_iter().flat_map(|area| area.borders).collect::<Vec<_>>()
        }
    };
    let numbers: Vec<u32> = borders.iter().flatten().map(|(number, _)| *number).collect();
    let run = |border: &Vec<(u32, Segment)>| Run {
        pieces: border.iter().map(|(_, segment)| segment.clone()).collect(),
        closed: true,
    };
    let runs: Vec<Run> = borders.iter().map(run).collect();
    // The area lies to the left of its borders.
    let (found, _, origins) = moved(&Old::new(&runs)?, 0, distance, corners)?;
    let number = |(index, segment)| match origins[index as usize] {
        Origin::Beside { piece, .. } => (numbers[piece], segment),
        Origin::Corner { after, .. } | Origin::End { after } => (numbers[after], segment),
    };
    let area = |mut area: area2d::Area| {
        area.borders = area.borders.into_iter().map(|border| border.into_iter().map(number).collect()).collect();
        Area { place: first.place, ..in_space(area) }
    };
    Ok(found.into_iter().map(area).collect())
}

/// The areas, the curves whose numbers their borders name, and where each curve comes from.
type Moved = (Vec<area2d::Area>, Vec<(u32, Segment)>, Vec<Origin>);

/// The insides of closed curves, larger or smaller, with borders that name places in the list of origins. `inside` is the
/// side of the curves on which their inside lies.
pub(super) fn moved(old: &Old, inside: usize, distance: f64, corners: Corners) -> Result<Moved> {
    let grows = distance > 0.0;
    let mut reach = [0.0; 2];
    reach[if grows { 1 - inside } else { inside }] = distance.abs();
    let sweep = Sweep::new(old, reach, [corners; 2], Ends::Round, false)?;
    let is_in = |p: Vec3| {
        let is_inside = old.nearest(p).1 == inside;
        if grows { is_inside || sweep.covers(p) } else { is_inside && !sweep.covers(p) }
    };
    let areas = region(&sweep.curves, is_in)?;
    Ok((areas, sweep.curves, sweep.origins))
}
