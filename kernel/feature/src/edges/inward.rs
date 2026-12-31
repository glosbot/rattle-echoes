// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Roundings around a corner whose radius is smaller than their own.
//!
//! Above a certain depth the outline of the body, moved inwards, has a sharp corner there: the roundings of the two
//! edges beside the arc meet in a mitre. Below it the corner is a part of a torus whose tube reaches beyond its own
//! axis. So the cross-section of the arc's rounding ends on the axis, at a tip. This is chosen; not compared with
//! Fusion. A ball that rests against both walls instead would leave a step in the wall below.

use super::ball::Rest;
use super::corner::{Corners, Stop};
use super::cut::{Ball, Cut};
use super::path::Path;
use super::round::{on, sweep};
use super::site::Site;
use super::{SAME, missing};
use body::{Shapes, Topology};
use num::{Result, Vec2};

/// Refuses an arc around which its rounding cannot run although the centre of the ball lies beyond the axis.
pub(super) fn check(shapes: &Shapes, topology: &Topology, site: &Site, contact: [Vec2; 2]) -> Result<()> {
    let odd =
        || missing("a rounding larger than the radius of the corner that it runs around, beside faces of this shape");
    let beyond = [0, 1].map(|side| contact[side].x < 0.0);
    match beyond {
        [true, false] | [false, true] if site.flat(shapes, topology, usize::from(beyond[1])) => Ok(()),
        _ => Err(odd()),
    }
}

/// The place on the axis where such a cross-section ends, before the contact that lies beyond the axis.
pub(super) fn tip(ball: Ball, contact: Vec2) -> Vec2 {
    let high = (ball.radius * ball.radius - ball.centre.x * ball.centre.x).max(0.0).sqrt();
    let tip = ball.centre.y + high.copysign(contact.y - ball.centre.y);
    Vec2::new(0.0, if (tip - contact.y).abs() < SAME { contact.y } else { tip })
}

/// Where the radii differ so little that the tip is closer than `SAME` to the face, the cross-section ends in the axis on
/// that face, as with equal radii, and so do those of the whole chain. The border on the face moves by less than the
/// difference of the radii.
fn level(cuts: &mut [Cut], corners: &Corners, rests: &[Rest]) -> Result<()> {
    let mut moved = vec![false; cuts.len()];
    for number in 0..cuts.len() {
        let cut = &cuts[number];
        let (Path::Circle(_), Some(ball)) = (cut.site.path, cut.ball) else { continue };
        let near = |q: &Vec2| q.x != 0.0 && q.x < ball.radius && tip(ball, *q).y == q.y;
        let Some(side) = cut.contact.iter().position(near) else { continue };
        if moved[number] || cut.site.corners.is_none() || cut.site.out[side].x.abs() > 1e-9 {
            continue;
        }
        let further = cut.contact[side].x;
        let mut chain: Vec<(usize, usize)> = Vec::new();
        let mut open = vec![(number, side)];
        while let Some((number, side)) = open.pop() {
            if std::mem::replace(&mut moved[number], true) {
                continue;
            }
            chain.push((number, side));
            for joint in &corners.joints {
                let place = joint.ends.iter().position(|(other, _)| *other == number);
                let Some(place) = place else { continue };
                open.push((joint.ends[1 - place].0, if joint.crossed { 1 - side } else { side }));
            }
        }
        // A ball at the end of the chain has its place already
        if rests.iter().flat_map(|rest| rest.ends).any(|(end, _)| chain.iter().any(|(number, _)| *number == end)) {
            if further < 0.0 {
                return Err(missing(
                    "a rounding hardly larger than the radius of the corner that it runs around, beside a corner of three",
                ));
            }
            continue;
        }
        for (number, side) in chain {
            let (at, contact) = (cuts[number].site.at, &mut cuts[number].contact[side]);
            let way = *contact - at;
            *contact = *contact + way * (further / way.length());
            if contact.x.abs() < SAME && matches!(cuts[number].site.path, Path::Circle(_)) {
                contact.x = 0.0;
            }
        }
    }
    Ok(())
}

/// Gives the roundings beside such an arc a point at its tip, and cuts off the arc's own points there. Roundings that go
/// on into each other need the same points where they meet, so each point goes along the whole chain, and into the balls at its ends.
pub(super) fn tips(cuts: &mut [Cut], corners: &Corners, rests: &mut [Rest]) -> Result<()> {
    level(cuts, corners, rests)?;
    // As parts of the way from the first contact to the second
    let mut shares: Vec<Vec<f64>> = vec![Vec::new(); cuts.len()];
    let own: Vec<Option<(usize, Vec2, f64)>> = cuts.iter().map(own_tip).collect();
    for (number, tip) in own.iter().enumerate() {
        let Some((.., share)) = tip else { continue };
        let joined = |end: usize| corners.joints.iter().any(|joint| joint.ends.contains(&(number, end)));
        // A flat end goes through the axis itself, and there is no neighbour to agree with
        let fits = |end: usize| joined(end) || matches!(corners.stops[number][end], Stop::Flat(_));
        if !fits(0) || !fits(1) {
            return Err(missing(
                "a rounding larger than the radius of the corner that it runs around, without the edges beside it",
            ));
        }
        shares[number].push(*share);
    }
    let mut changed = shares.iter().any(|shares| !shares.is_empty());
    while changed {
        changed = false;
        for joint in &corners.joints {
            let [one, other] = joint.ends.map(|(number, _)| number);
            for (from, to) in [(one, other), (other, one)] {
                for share in shares[from].clone() {
                    let share = if joint.crossed { 1.0 - share } else { share };
                    if !shares[to].iter().any(|known| (known - share).abs() < 1e-9) {
                        shares[to].push(share);
                        changed = true;
                    }
                }
            }
        }
    }
    for (number, ((cut, shares), tip)) in cuts.iter_mut().zip(shares).zip(own).enumerate() {
        let Some(ball) = cut.ball.filter(|_| !shares.is_empty()) else { continue };
        let (start, width) = sweep(ball, cut.contact);
        let regular = cut.between.iter().map(|q| (sweep(ball, [cut.contact[0], *q]).1 / width, *q));
        let mut points: Vec<(f64, Vec2)> = regular.collect();
        for share in shares {
            let p = on(ball, start + width * share);
            if points.iter().all(|(_, q)| (p - *q).length() > SAME) {
                points.push((share, p));
                for rest in rests.iter_mut() {
                    for k in (0..3).filter(|k| rest.ends[*k].0 == number) {
                        rest.more[k].push(cut.site.path.point(rest.stops[k], p));
                    }
                }
            }
        }
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        points.retain(|(share, q)| match tip {
            // The tip itself is the end of the cross-section
            Some((side, tip, own)) => {
                (if side == 0 { *share > own } else { *share < own }) && q.x > SAME && (*q - tip).length() > SAME
            }
            None => cut.contact.iter().all(|end| (*q - *end).length() > SAME),
        });
        cut.between = points.into_iter().map(|(_, q)| q).collect();
    }
    Ok(())
}

/// The side on which a cross-section ends at the axis, the tip there and its part of the way.
fn own_tip(cut: &Cut) -> Option<(usize, Vec2, f64)> {
    let (Path::Circle(_), Some(ball)) = (cut.site.path, cut.ball) else { return None };
    let side = cut.contact.iter().position(|q| q.x < 0.0)?;
    let tip = tip(ball, cut.contact[side]);
    let (_, width) = sweep(ball, cut.contact);
    Some((side, tip, sweep(ball, [cut.contact[0], tip]).1 / width))
}

/// Does the rounding of such an edge end on the axis?
pub(super) fn needed(cut: &Cut) -> bool {
    own_tip(cut).is_some()
}
