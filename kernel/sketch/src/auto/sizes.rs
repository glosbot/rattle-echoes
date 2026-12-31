// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The sizes that hold what the rules leave free, with round numbers.

use super::round::{angles, lengths, places, plain_angle, plain_length};
use super::trial::{Trial, Unit};
use crate::solver::{Along, Constraint, CurveId, Entity, Movement, PointId, Shape, Size, Sketch};
use num::{Result, Vec2};

/// A distance shorter than this, in millimetres, has no side.
const NONE: f64 = 1e-6;

pub fn find(trial: &mut Trial) -> Result<()> {
    anchor(trial);
    for kind in [plain_angles, radii, lengths_from_corners, between_lines, positions, all_lengths, other_angles] {
        if trial.is_done() {
            break;
        }
        kind(trial)?;
    }
    Ok(())
}

/// Where nothing is fixed, one point gets a place: one near the origin, or a centre, or the lowest one on the left.
fn anchor(trial: &mut Trial) {
    let now = &trial.now;
    let holds = |constraint: &Constraint| matches!(constraint, Constraint::Place(..));
    let is_fixed =
        |curve: CurveId| now.curves[curve].fixed && !matches!(now.curves[curve].shape, Shape::Unknown { .. });
    if now.in_plane().any(|point| now.points[point].fixed)
        || (0..now.curves.len()).any(is_fixed)
        || now.constraints.iter().any(holds)
    {
        return;
    }
    let near = trial.limits.place;
    let corner = |point: PointId| now.at(point).x + now.at(point).y;
    let whole = (0..now.curves.len()).filter_map(|curve| match now.curves[curve].shape {
        Shape::Circle { centre, radius } => Some((radius, centre)),
        _ => None,
    });
    let largest = whole.max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, centre)| centre);
    let mut order: Vec<PointId> = now.in_plane().collect();
    order.sort_by(|&a, &b| corner(a).total_cmp(&corner(b)));
    let origin = order.iter().copied().find(|&point| now.at(point).length() <= near);
    let order: Vec<PointId> = origin.into_iter().chain(largest).chain(order).collect();
    for point in order {
        let at = trial.now.at(point);
        let why = format!("nothing is fixed, and it lies at ({:.4}, {:.4})", at.x, at.y);
        for x in places(at.x, near) {
            for y in places(at.y, near) {
                if trial.constrain(Constraint::Place(point, Vec2::new(x, y)), why.clone()) {
                    return;
                }
            }
        }
    }
}

/// The curves that can still move.
fn loose(trial: &Trial) -> Vec<CurveId> {
    let curve = |entity: &Entity| match entity {
        Entity::Curve(curve) => Some(*curve),
        Entity::Point(_) => None,
    };
    trial.state.loose.iter().filter_map(curve).collect()
}

fn length(trial: &mut Trial, size: Size) -> bool {
    match trial.now.measure(&size) {
        Ok(value) if value > NONE => trial.dimension(size, &lengths(value, trial.limits.place), Unit::Length),
        _ => false,
    }
}

/// A length at a slant is given only when it has a plain number: otherwise two distances along x and y say more.
fn slanted(trial: &mut Trial, size: Size) -> bool {
    let value = trial.now.measure(&size).ok().and_then(|value| plain_length(value, trial.limits.place / 2.0));
    value.is_some_and(|value| trial.dimension(size, &[value], Unit::Length))
}

/// Whether a line runs along x or y.
fn is_level(now: &Sketch, line: CurveId) -> bool {
    now.way(line).is_some_and(|way| way.x.abs().min(way.y.abs()) < 1e-9)
}

/// The ways in which the direction of a line can be given: by a line that it meets, first of all, or by the x axis.
fn directions(now: &Sketch, line: CurveId) -> Vec<Size> {
    let mut found = Vec::new();
    if let Some((start, end)) = now.ends(line) {
        for other in now.lines().into_iter().filter(|&other| other != line) {
            let Some((a, b)) = now.ends(other) else { continue };
            // The angle of the corner: between the ways out of it
            let meets = |p: PointId| p == start || p == end;
            if meets(a) || meets(b) {
                let leaves = start == a || start == b;
                found.push(Size::Angle { one: other, two: line, turned: leaves != meets(a) });
            }
        }
    }
    found.push(Size::Slope(line));
    found
}

/// Angles that are multiples of 5 degrees, when the line hardly has to turn for that.
fn plain_angles(trial: &mut Trial) -> Result<()> {
    for curve in loose(trial) {
        for size in directions(&trial.now, curve) {
            let Ok(value) = trial.now.measure(&size) else { continue };
            let long = trial.now.long(curve);
            let room =
                if long > 0.0 { trial.limits.angle.min(trial.limits.place / 2.0 / long) } else { trial.limits.angle };
            if let Some(plain) = plain_angle(value, room)
                && trial.dimension(size, &[plain], Unit::Angle)
            {
                break;
            }
        }
    }
    Ok(())
}

/// Diameters of circles, radii of arcs and of ellipses.
fn radii(trial: &mut Trial) -> Result<()> {
    for curve in loose(trial) {
        match trial.now.curves[curve].shape {
            Shape::Circle { .. } => drop(length(trial, Size::Diameter(curve))),
            Shape::Arc { .. } => drop(length(trial, Size::Radius(curve))),
            Shape::Ellipse { .. } => {
                length(trial, Size::FirstRadius(curve));
                length(trial, Size::SecondRadius(curve));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The lines that can still move, the longest first.
fn long_ones(trial: &Trial) -> Vec<CurveId> {
    let mut lines: Vec<CurveId> = loose(trial).into_iter().filter(|&curve| trial.now.ends(curve).is_some()).collect();
    lines.sort_by(|&a, &b| trial.now.long(b).total_cmp(&trial.now.long(a)));
    lines
}

/// Lengths of the lines that end in corners. Beside an arc the length of a line is what the others leave.
fn lengths_from_corners(trial: &mut Trial) -> Result<()> {
    for line in long_ones(trial) {
        let now = &trial.now;
        let ends = now.tips(line);
        let at_arc = |curve: CurveId| now.wheel(curve).is_some() && ends.iter().any(|&end| now.owns(curve, end));
        if (0..now.curves.len()).any(at_arc) {
            continue;
        }
        if is_level(now, line) {
            length(trial, Size::Length(line));
        } else {
            slanted(trial, Size::Length(line));
        }
    }
    Ok(())
}

fn all_lengths(trial: &mut Trial) -> Result<()> {
    for line in long_ones(trial) {
        length(trial, Size::Length(line));
    }
    Ok(())
}

/// Distances between parallel lines, the largest first.
fn between_lines(trial: &mut Trial) -> Result<()> {
    let mut found = Vec::new();
    let now = &trial.now;
    let (lines, free) = (now.lines(), loose(trial));
    for (i, &one) in lines.iter().enumerate() {
        for &two in &lines[i + 1..] {
            let (Some(a), Some(b), Some((from, _)), Some((to, _))) =
                (now.way(one), now.way(two), now.ends(one), now.ends(two))
            else {
                continue;
            };
            let gap = (now.at(to) - now.at(from)).cross(a).abs();
            if a.cross(b).abs() < 1e-9 && gap > NONE && (free.contains(&one) || free.contains(&two)) {
                found.push((gap, one, two));
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, line, to) in found {
        if trial.is_done() {
            break;
        }
        let size = Size::Offset { line, to: Entity::Curve(to) };
        if is_level(&trial.now, line) {
            length(trial, size);
        } else {
            slanted(trial, size);
        }
    }
    Ok(())
}

/// Distances of points along x and y, from what is held already.
fn positions(trial: &mut Trial) -> Result<()> {
    // Each round holds at least one direction of one point
    for _ in 0..2 * trial.now.points.len() {
        let mut free: Vec<(PointId, Option<f64>)> = trial
            .now
            .movements()?
            .into_iter()
            .filter_map(|movement| match movement {
                Movement::Anywhere(point) => Some((point, None)),
                Movement::Along(point, angle) => Some((point, Some(angle))),
                Movement::Size(_) => None,
            })
            .collect();
        let now = &trial.now;
        let is_centre =
            |point: PointId| (0..now.curves.len()).any(|c| now.wheel(c).is_some_and(|(own, _)| own == point));
        free.sort_by_key(|&(point, _)| (!is_centre(point), point));
        let held: Vec<PointId> = now.in_plane().filter(|&point| free.iter().all(|&(own, _)| own != point)).collect();
        if !free.iter().any(|&(point, angle)| position(trial, point, angle, &held)) {
            break;
        }
    }
    Ok(())
}

/// Holds a point in one direction by its distance from one that is held, the nearest one that is in no line with it.
fn position(trial: &mut Trial, point: PointId, angle: Option<f64>, held: &[PointId]) -> bool {
    let at = trial.now.at(point);
    let mut near = held.to_vec();
    near.sort_by(|&a, &b| (trial.now.at(a) - at).length().total_cmp(&(trial.now.at(b) - at).length()));
    // Across the way that is left a distance holds nothing
    let first = angle.is_none_or(|angle| angle.cos().abs() >= angle.sin().abs());
    let ways = if first { [Along::Horizontal, Along::Vertical] } else { [Along::Vertical, Along::Horizontal] };
    for along in ways {
        for &from in near.iter().take(MOST) {
            if length(trial, Size::Distance { from, to: point, along }) {
                return true;
            }
        }
    }
    false
}

/// So many points are tried as the other end of a distance.
const MOST: usize = 16;

/// The angles that are left, with whatever number they have.
fn other_angles(trial: &mut Trial) -> Result<()> {
    for curve in loose(trial) {
        for size in directions(&trial.now, curve) {
            let Ok(value) = trial.now.measure(&size) else { continue };
            if trial.dimension(size, &angles(value, trial.limits.angle), Unit::Angle) {
                break;
            }
        }
    }
    Ok(())
}
