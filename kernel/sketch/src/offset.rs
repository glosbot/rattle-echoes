// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Curves and areas at a distance from others.
//!
//! All of it is one thing: what the old curves sweep over when each of their places moves away at a right angle
//! ([`sweep`](self::sweep)). The new curves are pieces of its border. Which pieces is not decided along the curves, where
//! every way for one to vanish would need a rule, but in the plane: all curves on which a border can lie are cut where
//! they meet, and of each area between them it is asked whether it was swept ([`region`](self::region)).

mod area;
mod axis;
mod corner;
mod draw;
mod near;
mod parallel;
mod region;
mod roof;
mod sweep;

pub use area::offset_areas;
pub use axis::{AxisEdge, AxisNode, MedialAxis, Side, medial_axis};
pub(crate) use region::a_place_inside;
pub use roof::{Roof, RoofEdge, RoofFace, RoofNode, roof};

use crate::Drawing;
use crate::path::paths;
use crate::plane::{REACH, TOUCH, flat, given, seen_from};
use crate::planes::planes;
use area::moved;
use draw::{Chain, Given, New, OldCurve, goes_along};
use geom::{Frame, Segment};
use near::rounds;
use num::{Error, Result, Vec3};
use region::region;
use sweep::{Old, Origin, Run, Sweep};

/// What stands between two new curves in a corner that points to their side. On the inner side of a corner they just
/// meet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Corners {
    /// Lines go on straight and arcs on their circles until they meet. An ellipse or a spline goes on straight from its
    /// end, and so do both curves when they would not meet within half a turn of an arc.
    #[default]
    Sharp,
    /// The same, but arcs go on straight too.
    Straight,
    /// An arc around the old corner. Then every place of the new curves is just as far from the old ones as the others.
    Round,
    /// A straight line across the corner, at the distance from it, at the same angle to both sides.
    Cut,
}

/// How the outline around an open run ends.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Ends {
    /// Straight across the end of the curve.
    #[default]
    Flat,
    /// With half a circle across it: around the end itself when both sides are equally wide.
    Round,
    /// Straight across, half the whole width further out.
    Square,
}

/// Draws curves at a distance in millimetres from the given ones, which hang together end to end, with sharp corners:
/// [`offset_with`] and [`Corners::Sharp`]. That is how Fusion does it, measured at the 32 corners of an outline with
/// turns up to 131 degrees.
pub fn offset(drawing: &mut Drawing, curves: &[u32], towards: Vec3, distance: f64) -> Result<Vec<u32>> {
    offset_with(drawing, curves, towards, distance, Corners::Sharp)
}

/// Draws curves at a distance in millimetres from the given ones, which hang together end to end. They lie on the side
/// where `towards` is; a negative distance takes the other side. Returns the numbers of the new curves: those beside the
/// first given curve, then those beside the second and so on, then those that stand in corners.
///
/// Beside a line runs a line, beside an arc an arc with the same centre, and beside an ellipse or a spline a spline
/// within 0.0000001 mm of the true curve. New curves share their points. A new curve is a construction curve where the
/// old one is. Curves beside the plane of the sketch get their offset in the plane in which they lie themselves, level or
/// not, and `towards` counts as seen at a right angle to it. An arc on a plane that is not level comes as
/// [`CurveKind::Exact`](crate::CurveKind::Exact).
///
/// No new curve comes nearer to an old one than the distance. So one of the old curves can get none, or several, and the
/// new ones can make several outlines: where an outline falls apart, where the sides of a notch meet and leave a hole
/// behind them. When nothing is left the list is empty; that is no error. Corners that no longer have both of their sides
/// may still stick out: the outline is that of everything that the sides and the fillings of the corners sweep over.
///
/// New curves beside an open run begin and end at a right angle to its ends. There the distance counts only from places
/// of the run from which the new curve lies at a right angle.
///
/// Refused: a distance that is 0 or not a number, curves that do not hang together, that branch or that lie in no plane
/// together, a point on the curves, sharp corners between curves that come straight back on each other. After an error the drawing is as it
/// was.
pub fn offset_with(
    drawing: &mut Drawing,
    curves: &[u32],
    towards: Vec3,
    distance: f64,
    corners: Corners,
) -> Result<Vec<u32>> {
    checked(distance)?;
    given(towards)?;
    let walk = Walk::of(drawing, curves)?;
    let side = walk.side(towards)?;
    let side = if distance > 0.0 { side } else { 1 - side };
    let chains = walk.beside(side, distance.abs(), corners)?;
    draw(drawing, &walk.given, chains)
}

/// Draws curves on both sides of the given ones at once, each side with a distance of its own above 0, in millimetres.
/// The first list and the first distance belong to the side where `towards` is. Everything else is as
/// [`offset_with`] says.
pub fn offset_both(
    drawing: &mut Drawing,
    curves: &[u32],
    towards: Vec3,
    distances: [f64; 2],
    corners: Corners,
) -> Result<[Vec<u32>; 2]> {
    if let Some(wrong) = distances.into_iter().find(|&distance| checked(distance).is_err() || distance < 0.0) {
        return Err(Error::refused(format!("a side cannot get an offset of {wrong} mm")));
    }
    given(towards)?;
    let walk = Walk::of(drawing, curves)?;
    let side = walk.side(towards)?;
    let [one, other] = distances;
    let (one, other) = (walk.beside(side, one, corners)?, walk.beside(1 - side, other, corners)?);
    let mut changed = drawing.clone();
    let found = [walk.given.draw(&mut changed, one)?, walk.given.draw(&mut changed, other)?];
    *drawing = changed;
    Ok(found)
}

/// Draws the closed outline around the given curves, which hang together end to end: the border of everything that is not
/// further away from them than the distances to both sides, in millimetres. The first distance belongs to the side where
/// `towards` is. So a slot comes out of the line through its middle, whatever curve that is. One of the distances may be
/// 0; then the outline ends at the curves themselves.
///
/// `ends` counts for an open run. A closed one gets the outlines on both of its sides. The numbers of the new curves come
/// in the order of [`offset_with`], first both sides of the first given curve, and those across the ends come last.
///
/// Refused is what [`offset_with`] refuses. Missing: a flat end that cuts through a place in which a spline bends more
/// sharply than the distance.
pub fn outline_around(
    drawing: &mut Drawing,
    curves: &[u32],
    towards: Vec3,
    distances: [f64; 2],
    corners: Corners,
    ends: Ends,
) -> Result<Vec<u32>> {
    let [one, other] = distances;
    if !(one >= 0.0 && other >= 0.0 && one + other > 0.0 && one + other <= REACH) {
        return Err(Error::refused(format!(
            "an outline cannot be {one} mm wide on one side and {other} mm on the other"
        )));
    }
    given(towards)?;
    let walk = Walk::of(drawing, curves)?;
    let reach = if walk.side(towards)? == 0 { [one, other] } else { [other, one] };
    let sweep = Sweep::new(&walk.old, reach, [corners; 2], ends, true)?;
    let areas = region(&sweep.curves, |p| sweep.covers(p))?;
    draw(drawing, &walk.given, chains(areas, &sweep.curves, &sweep.origins, |_| true))
}

fn checked(distance: f64) -> Result<()> {
    if !(distance != 0.0 && distance.abs() <= REACH) {
        return Err(Error::refused(format!("curves cannot be offset by {distance} mm")));
    }
    Ok(())
}

fn draw(drawing: &mut Drawing, given: &Given, chains: Vec<Chain>) -> Result<Vec<u32>> {
    let mut changed = drawing.clone();
    let numbers = given.draw(&mut changed, chains)?;
    *drawing = changed;
    Ok(numbers)
}

/// The given curves in walking order.
struct Walk {
    given: Given,
    old: Old,
    /// The side on which the inside of a closed run lies. None for an open one and for one that crosses itself.
    inside: Option<usize>,
}

impl Walk {
    fn of(drawing: &Drawing, curves: &[u32]) -> Result<Walk> {
        let mut borders = paths(drawing, curves)?;
        let (Some(border), true) = (borders.pop(), borders.is_empty()) else {
            return Err(Error::refused("the curves for an offset have to hang together end to end"));
        };
        let place = place_of(&border)?;
        let mut old = Vec::new();
        for (number, segment) in border {
            let rank = curves.iter().position(|&curve| curve == number);
            let backwards = drawing.segment(number)?.start != segment.start;
            let (Some(segment), Some(rank)) = (flat(&seen_from(&place, &segment)), rank) else {
                return Err(Error::broken("a curve leaves the plane that was found for it"));
            };
            old.push(OldCurve { number, rank, backwards, segment });
        }
        let ends = [old[0].segment.start_point(), old[old.len() - 1].segment.end_point()];
        let closed = (ends[1] - ends[0]).length() <= TOUCH;
        if closed {
            let border: Vec<(u32, Segment)> = old.iter().map(|old| (old.number, old.segment.clone())).collect();
            let border = area2d::closed(&border)?;
            old.iter_mut().zip(border).for_each(|(old, (_, segment))| old.segment = segment);
        }
        let run = Run { pieces: old.iter().map(|old| old.segment.clone()).collect(), closed };
        let mut inside = None;
        if closed {
            let border: Vec<(u32, Segment)> = run.pieces.iter().map(|segment| (0, segment.clone())).collect();
            let areas = area2d::enclosed(&border)?;
            let Some(area) = areas.first() else {
                return Err(Error::refused("lines that fold back on each other enclose nothing and have no offset"));
            };
            if areas.len() == 1 {
                inside = Some(usize::from(rounds(&run.pieces, a_place_inside(area)?) < 0));
            }
        }
        let old_curves = Old::new(&[run])?;
        Ok(Walk { given: Given { curves: old, place }, old: old_curves, inside })
    }

    /// The side of the walk on which a point lies, seen at a right angle to the plane of the curves.
    fn side(&self, towards: Vec3) -> Result<usize> {
        self.old.side(Vec3 { z: 0.0, ..self.given.place.local(towards) })
    }

    /// The new curves on one side.
    fn beside(&self, side: usize, distance: f64, corners: Corners) -> Result<Vec<Chain>> {
        if let Some(inside) = self.inside {
            let distance = if side == inside { -distance } else { distance };
            let (areas, curves, origins) = moved(&self.old, inside, distance, corners)?;
            return Ok(chains(areas, &curves, &origins, |_| true));
        }
        // Everything that is too near, on both sides, and of its border what lies on this side.
        let mut both = [Corners::Round; 2];
        both[side] = corners;
        let sweep = Sweep::new(&self.old, [distance; 2], both, Ends::Flat, false)?;
        let areas = region(&sweep.curves, |p| sweep.covers(p))?;
        Ok(chains(areas, &sweep.curves, &sweep.origins, |origin| match origin {
            Origin::Beside { side: own, .. } | Origin::Corner { side: own, .. } => own == side,
            Origin::End { .. } => false,
        }))
    }
}

/// The plane in which all curves lie: level when they do, else the one in which they bend or meet.
fn place_of(border: &[(u32, Segment)]) -> Result<Frame> {
    if let Some((_, first)) = border.first() {
        let place = Frame { origin: Vec3::new(0.0, 0.0, first.start_point().z), ..Frame::WORLD };
        if border.iter().all(|(_, segment)| flat(&seen_from(&place, segment)).is_some()) {
            return Ok(place);
        }
    }
    let lies = |place: &Frame| border.iter().all(|(_, segment)| flat(&seen_from(place, segment)).is_some());
    planes(border).into_iter().find(lies).ok_or_else(|| {
        Error::refused("curves that lie in no plane together, or a line that goes up or down, have no offset")
    })
}

/// The borders of areas, or those pieces of them that are wanted, as far as they hang together.
fn chains(
    areas: Vec<area2d::Area>,
    curves: &[(u32, Segment)],
    origins: &[Origin],
    is_wanted: impl Fn(Origin) -> bool,
) -> Vec<Chain> {
    let mut found = Vec::new();
    for mut border in areas.into_iter().flat_map(|area| area.borders) {
        let wanted = |&(index, _): &(u32, Segment)| is_wanted(origins[index as usize]);
        let closed = border.iter().all(wanted);
        if !closed {
            // Begin behind a piece that is not wanted.
            let gap = border.iter().position(|piece| !wanted(piece)).unwrap_or(0);
            border.rotate_left(gap);
        }
        let new = |(index, segment): &(u32, Segment)| {
            // The curves come in the order of their numbers.
            let along = goes_along(segment, &curves[*index as usize].1);
            New { origin: origins[*index as usize], segment: segment.clone(), along }
        };
        for part in border.split(|piece| !wanted(piece)).filter(|part| !part.is_empty()) {
            found.push(Chain { closed, pieces: part.iter().map(new).collect() });
        }
    }
    found
}

/// To the left of a direction, as long as it.
fn left(way: Vec3) -> Vec3 {
    Vec3::new(-way.y, way.x, 0.0)
}
