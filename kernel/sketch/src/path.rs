// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

use crate::plane::TOUCH;
use crate::{Border, Drawing};
use geom::Segment;
use num::{Error, Result, Vec3};

/// Where the direction turns by more than this angle, in radians, it jumps: a tenth of a degree.
const JUMP: f64 = 0.0017;

/// All curves that hang together with this one, end to end, with itself among them, in walking order. Ends hang together
/// when they are at most 1e-5 mm apart. With `tangent` the chain stops where the direction jumps by more than a tenth of
/// a degree. Construction curves hang together only with their own kind.
///
/// The walk goes the way in which the given curve was drawn. An open chain begins with whatever comes before that curve,
/// a closed one with the curve itself. Where it could go on along several curves it is refused.
pub fn chain(drawing: &Drawing, curve: u32, tangent: bool) -> Result<Vec<u32>> {
    let own = drawing.segment(curve)?;
    let construction = drawing.curves[curve as usize].construction;
    let mut pieces = vec![(curve, own)];
    for number in drawing.numbers().filter(|&number| number != curve) {
        if drawing.curves[number as usize].construction == construction {
            pieces.push((number, drawing.segment(number)?));
        }
    }
    Ok(walk(&pieces, 0, tangent)?.into_iter().map(|(place, _)| pieces[place].0).collect())
}

/// The given curves in walking order: one border, open or closed, for every run that hangs together. The first given
/// curve of a run is walked the way it was drawn, and a closed run begins with it. Other curves of the drawing do not
/// count. A curve that is given twice and a run that branches are refused; no curves make no borders.
pub fn paths(drawing: &Drawing, curves: &[u32]) -> Result<Vec<Border>> {
    if let Some(twice) = (1..curves.len()).find(|&i| curves[..i].contains(&curves[i])) {
        return Err(Error::refused(format!("curve {} is given twice", curves[twice])));
    }
    let pieces: Vec<(u32, Segment)> =
        curves.iter().map(|&number| Ok((number, drawing.segment(number)?))).collect::<Result<_>>()?;
    let mut used = vec![false; pieces.len()];
    let mut borders = Vec::new();
    for first in 0..pieces.len() {
        if used[first] {
            continue;
        }
        let mut border = Vec::new();
        for (place, backwards) in walk(&pieces, first, false)? {
            used[place] = true;
            let (number, piece) = &pieces[place];
            border.push((*number, if backwards { piece.reversed() } else { piece.clone() }));
        }
        borders.push(border);
    }
    Ok(borders)
}

/// The run of pieces around the first one: the places of its pieces, each with "walked backwards".
fn walk(pieces: &[(u32, Segment)], first: usize, tangent: bool) -> Result<Vec<(usize, bool)>> {
    let mut run = vec![(first, false)];
    if (pieces[first].1.end_point() - pieces[first].1.start_point()).length() <= TOUCH {
        return Ok(run);
    }
    let mut used = vec![false; pieces.len()];
    used[first] = true;
    // Forwards from the end of the first piece, then backwards from its start.
    for back in [false, true] {
        let mut last = (first, back);
        loop {
            let here = End::of(&pieces[last.0].1, !last.1);
            let mut next = Vec::new();
            for (place, (_, piece)) in pieces.iter().enumerate() {
                for backwards in [false, true] {
                    let other = End::of(piece, backwards);
                    // The first piece can close the run, but only with its other end.
                    let free = !used[place] || place == first && last.0 != first && backwards == back;
                    if free && (other.point - here.point).length() <= TOUCH && (!tangent || here.goes_on(&other)) {
                        next.push((place, backwards));
                    }
                }
            }
            match next[..] {
                [] => break,
                [(place, _)] if place == first => return Ok(run),
                [found] => {
                    used[found.0] = true;
                    if back {
                        run.insert(0, (found.0, !found.1))
                    } else {
                        run.push(found)
                    }
                    last = found;
                }
                _ => {
                    let p = here.point;
                    return Err(Error::refused(format!("the chain of curves branches at {} {} {}", p.x, p.y, p.z)));
                }
            }
        }
    }
    Ok(run)
}

/// One end of a piece, and the direction from it into the piece.
struct End {
    point: Vec3,
    inwards: Option<Vec3>,
}

impl End {
    /// The end where a walk begins that goes forwards or `backwards` along the piece.
    fn of(piece: &Segment, backwards: bool) -> End {
        let t = if backwards { piece.end } else { piece.start };
        let along = piece.curve.tangent(t);
        let against = backwards != (piece.end < piece.start);
        End { point: piece.curve.point(t), inwards: along.map(|way| if against { -way } else { way }) }
    }

    fn goes_on(&self, other: &End) -> bool {
        let (Some(a), Some(b)) = (self.inwards, other.inwards) else { return false };
        a.dot(b) < 0.0 && a.cross(b).length() <= JUMP
    }
}
