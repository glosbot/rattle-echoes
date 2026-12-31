// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The rules that a sketch nearly keeps, each kind after the other.

use super::look::between;
use super::trial::Trial;
use crate::solver::{Constraint, CurveId, Entity, PointId, Shape, Sketch};
use num::{Result, Vec2};
use std::f64::consts::FRAC_PI_2;

/// Places closer than this, in millimetres, are one already.
const ONE: f64 = 1e-6;

/// First only what lies close together: what does so by chance lies farther apart than what was meant, and would take the
/// place of a rule that was meant.
pub fn find(trial: &mut Trial) -> Result<()> {
    for _ in 0..2 {
        for kind in [together, on_curves, mirrored, level, in_line, touching, parallel, equal, aligned] {
            kind(trial);
        }
        if !trial.look_farther() {
            break;
        }
    }
    Ok(())
}

/// Points on points, and circles with one centre.
fn together(trial: &mut Trial) {
    let near = trial.reach();
    let now = &trial.now;
    let mut pairs = Vec::new();
    let points: Vec<PointId> = now.in_plane().collect();
    let own = |a: PointId, b: PointId| (0..now.curves.len()).any(|curve| now.owns(curve, a) && now.owns(curve, b));
    for (i, &a) in points.iter().enumerate() {
        for &b in &points[i + 1..] {
            let gap = (now.at(a) - now.at(b)).length();
            if gap <= near && !(now.points[a].fixed && now.points[b].fixed) && !own(a, b) {
                pairs.push((gap, a, b));
            }
        }
    }
    pairs.sort_by(|one, two| one.0.total_cmp(&two.0));
    let centres: Vec<(CurveId, PointId)> = (0..now.curves.len())
        .filter_map(|curve| match now.curves[curve].shape {
            Shape::Ellipse { centre, .. } => Some((curve, centre)),
            _ => now.wheel(curve).map(|(centre, _)| (curve, centre)),
        })
        .collect();
    let around = |point: PointId| centres.iter().find(|(_, centre)| *centre == point).map(|&(curve, _)| curve);
    for (gap, a, b) in pairs {
        let (rule, what) = match (around(a), around(b)) {
            (Some(one), Some(two)) => (Constraint::Concentric(one, two), "centres"),
            _ => (Constraint::Coincident(a, Entity::Point(b)), "points"),
        };
        if trial.constrain(rule, format!("the {what} lie {gap:.4} mm apart")) {
            continue;
        }
        // Where one of the two directions holds already, the crossing of two curves says the same
        for curve in (0..trial.now.curves.len()).filter(|&curve| !trial.now.owns(curve, a)).collect::<Vec<_>>() {
            if trial.now.owns(curve, b)
                && trial
                    .constrain(Constraint::Coincident(a, Entity::Curve(curve)), format!("it lies {gap:.4} mm beside"))
            {
                break;
            }
        }
    }
}

/// Points in the middle of a curve, and points on it.
fn on_curves(trial: &mut Trial) {
    let near = trial.reach();
    let points: Vec<PointId> = trial.now.in_plane().collect();
    for curve in 0..trial.now.curves.len() {
        for &point in &points {
            let now = &trial.now;
            if now.owns(curve, point) || now.points[point].fixed && now.curves[curve].fixed {
                continue;
            }
            let Some(gap) = now.beside(point, curve, near).filter(|gap| *gap <= near) else { continue };
            let off = now.middle(curve).map(|middle| (middle - now.at(point)).length());
            if let Some(off) = off.filter(|off| *off <= near)
                && trial.constrain(
                    Constraint::MidPoint(point, curve),
                    format!("the point lies {off:.4} mm beside the middle"),
                )
            {
                continue;
            }
            let why = format!("the point lies {gap:.4} mm beside the curve");
            trial.constrain(Constraint::Coincident(point, Entity::Curve(curve)), why);
        }
    }
}

/// Points that lie on both sides of a line like a picture and its mirror image. The line with the most pairs comes first.
fn mirrored(trial: &mut Trial) {
    let near = trial.reach();
    let mut axes: Vec<(usize, CurveId)> = Vec::new();
    for line in trial.now.lines() {
        axes.push((pairs(&trial.now, line, near).len(), line));
    }
    axes.retain(|(count, _)| *count > 0);
    axes.sort_by_key(|&(count, line)| (std::cmp::Reverse(count), line));
    for (_, line) in axes {
        for (gap, a, b) in pairs(&trial.now, line, near) {
            let why = format!("the mirror image of one point lies {gap:.4} mm beside the other");
            trial.constrain(Constraint::Symmetric(Entity::Point(a), Entity::Point(b), line), why);
        }
    }
}

/// The pairs of points that mirror each other at a line, but for its own ends, and how far they are from that.
fn pairs(now: &Sketch, line: CurveId, near: f64) -> Vec<(f64, PointId, PointId)> {
    let (Some((start, _)), Some(way)) = (now.ends(line), now.way(line)) else { return Vec::new() };
    let origin = now.at(start);
    let mut points: Vec<PointId> = now.in_plane().collect();
    // What lies on the line is its own mirror image
    points.retain(|&point| (now.at(point) - origin).cross(way).abs() > near);
    let mut found = Vec::new();
    for (i, &a) in points.iter().enumerate() {
        let out = now.at(a) - origin;
        let image = origin + way * (2.0 * out.dot(way)) - out;
        let gap = |b: PointId| (now.at(b) - image).length();
        let free = |b: PointId| !(now.points[a].fixed && now.points[b].fixed);
        let best = points[i + 1..].iter().copied().filter(|&b| free(b)).min_by(|&b, &c| gap(b).total_cmp(&gap(c)));
        if let Some(b) = best.filter(|&b| gap(b) <= near) {
            found.push((gap(b), a, b));
        }
    }
    found
}

/// Horizontal and vertical lines and axes of ellipses.
fn level(trial: &mut Trial) {
    let mut found = Vec::new();
    for curve in 0..trial.now.curves.len() {
        if let Some(way) = trial.now.way(curve).filter(|_| !trial.now.curves[curve].fixed) {
            let (flat, steep) = (between(way, Vec2::new(1.0, 0.0)), between(way, Vec2::new(0.0, 1.0)));
            let (off, rule, name) = if flat < steep {
                (flat, Constraint::Horizontal(curve), "x")
            } else {
                (steep, Constraint::Vertical(curve), "y")
            };
            if off <= trial.limits.angle {
                found.push((off, rule, name));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (off, rule, name) in found {
        trial.constrain(rule, format!("it runs {:.3} degrees beside the {name} axis", off.to_degrees()));
    }
}

/// Lines that lie on one.
fn in_line(trial: &mut Trial) {
    let near = trial.reach();
    let lines = trial.now.lines();
    for (i, &one) in lines.iter().enumerate() {
        for &two in &lines[i + 1..] {
            let now = &trial.now;
            let (Some(a), Some(b), Some((from, _)), Some((start, end))) =
                (now.way(one), now.way(two), now.ends(one), now.ends(two))
            else {
                continue;
            };
            let aside = [start, end].map(|p| (now.at(p) - now.at(from)).cross(a).abs());
            let off = aside[0].max(aside[1]);
            if now.are_fixed(one, two) || between(a, b) > trial.limits.angle || off > near {
                continue;
            }
            let why = format!("one lies {off:.4} mm beside the other");
            if !trial.constrain(Constraint::Collinear(one, two), why.clone()) {
                for point in [start, end].into_iter().filter(|&p| !trial.now.owns(one, p)).collect::<Vec<_>>() {
                    trial.constrain(Constraint::Coincident(point, Entity::Curve(one)), why.clone());
                }
            }
        }
    }
}

/// Curves that run on into each other in a common point without a corner, and curves that nearly touch elsewhere.
fn touching(trial: &mut Trial) {
    let near = trial.reach();
    let count = trial.now.curves.len();
    let mut found = Vec::new();
    for one in 0..count {
        for two in one + 1..count {
            let now = &trial.now;
            let is_line = |curve: CurveId| now.ends(curve).is_some();
            if is_line(one) && is_line(two) || now.are_fixed(one, two) {
                continue;
            }
            match shared(now, one, two) {
                Some((a, b)) => {
                    if let (Some(u), Some(v)) = (now.heading(one, a), now.heading(two, b))
                        && between(u, v) <= trial.limits.angle
                    {
                        let why = format!("they meet with a corner of {:.3} degrees", between(u, v).to_degrees());
                        found.push((0, between(u, v), one, two, why));
                    }
                }
                None => {
                    if let Some(gap) = gap(now, one, two, near).filter(|gap| *gap <= near) {
                        found.push((1, gap, one, two, format!("they pass each other at {gap:.4} mm")));
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (_, _, one, two, why) in found {
        let (one, two) = if trial.now.ends(two).is_some() { (two, one) } else { (one, two) };
        trial.constrain(Constraint::Tangent(one, two), why);
    }
}

/// The ends in which two curves meet: one point, or two in one place.
pub fn shared(now: &Sketch, one: CurveId, two: CurveId) -> Option<(PointId, PointId)> {
    let (first, second) = (now.tips(one), now.tips(two));
    let pairs = first.iter().flat_map(|&a| second.iter().map(move |&b| (a, b)));
    pairs.into_iter().find(|&(a, b)| (now.at(a) - now.at(b)).length() <= ONE)
}

/// How far a line and a circle, or two circles, are from touching on the pieces that were drawn.
fn gap(now: &Sketch, one: CurveId, two: CurveId, near: f64) -> Option<f64> {
    for (line, other) in [(one, two), (two, one)] {
        if let (Some((start, _)), Some((centre, radius))) = (now.ends(line), now.wheel(other)) {
            let way = now.way(line)?;
            let out = now.at(centre) - now.at(start);
            let along = out.dot(way);
            let touch = now.at(start) + way * along;
            let is_on = along >= -near && along <= now.long(line) + near && covers(now, other, touch, near);
            return is_on.then(|| (out.cross(way).abs() - radius).abs());
        }
    }
    let ((a, first), (b, second)) = (now.wheel(one)?, now.wheel(two)?);
    let way = now.at(b) - now.at(a);
    let (span, apart) = (way.length(), first + second);
    let inside = (first - second).abs();
    // Two that are nearly one circle touch nowhere in particular
    if inside <= near || span <= near {
        return None;
    }
    let is_outside = (span - apart).abs() <= (span - inside).abs();
    let sign = if !is_outside && first < second { -1.0 } else { 1.0 };
    let touch = now.at(a) + way * (sign * first / span);
    let is_on = covers(now, one, touch, near) && covers(now, two, touch, near);
    is_on.then(|| (span - if is_outside { apart } else { inside }).abs())
}

/// Whether the drawn piece of a circle or an arc comes by a place on its circle.
fn covers(now: &Sketch, curve: CurveId, place: Vec2, near: f64) -> bool {
    let Shape::Arc { centre, start, end } = now.curves[curve].shape else { return true };
    let (from, to, own) = (now.at(start) - now.at(centre), now.at(end) - now.at(centre), place - now.at(centre));
    let turn = |a: Vec2| (a.y.atan2(a.x) - from.y.atan2(from.x)).rem_euclid(std::f64::consts::TAU);
    turn(own) <= turn(to) || (place - now.at(start)).length().min((place - now.at(end)).length()) <= near
}

/// Parallel and perpendicular lines: each is compared with the lines before it that have a direction of their own.
fn parallel(trial: &mut Trial) {
    let mut lines = trial.now.lines();
    lines.extend((0..trial.now.curves.len()).filter(|&c| matches!(trial.now.curves[c].shape, Shape::Ellipse { .. })));
    lines.sort_by(|&a, &b| trial.now.long(b).total_cmp(&trial.now.long(a)));
    let mut leaders: Vec<CurveId> = Vec::new();
    for line in lines {
        let mut follows = false;
        for &leader in &leaders {
            let (Some(a), Some(b)) = (trial.now.way(leader), trial.now.way(line)) else { continue };
            let off = between(a, b);
            let across = FRAC_PI_2 - off;
            let (off, rule, what) = if off < across {
                (off, Constraint::Parallel(leader, line), "parallel")
            } else {
                (across, Constraint::Perpendicular(leader, line), "perpendicular")
            };
            if off > trial.limits.angle || trial.now.are_fixed(leader, line) {
                continue;
            }
            // What is so already, by other rules, has no direction of its own either
            follows |= trial.constrain(rule, format!("they are {:.3} degrees from {what}", off.to_degrees()));
            follows |= off < 1e-9;
            if follows {
                break;
            }
        }
        if !follows {
            leaders.push(line);
        }
    }
}

/// Equal radii, equal lengths and equal ellipses.
fn equal(trial: &mut Trial) {
    let curves = || 0..trial.now.curves.len();
    let sizes = |of: &dyn Fn(CurveId) -> Option<[f64; 2]>| -> Vec<(CurveId, [f64; 2])> {
        curves().filter_map(|curve| Some((curve, of(curve)?))).collect()
    };
    let radii = sizes(&|curve| trial.now.wheel(curve).map(|(_, radius)| [radius; 2]));
    let ovals = sizes(&|curve| match trial.now.curves[curve].shape {
        Shape::Ellipse { first, second, .. } => Some([first, second]),
        _ => None,
    });
    let lengths = sizes(&|curve| trial.now.ends(curve).map(|_| [trial.now.long(curve); 2]));
    for (what, list) in [("radii", radii), ("radii", ovals), ("lengths", lengths)] {
        let mut leaders: Vec<CurveId> = Vec::new();
        for (curve, _) in list {
            let mut follows = false;
            for &leader in &leaders {
                let now = &trial.now;
                let size = |curve: CurveId| match now.curves[curve].shape {
                    Shape::Ellipse { first, second, .. } => [first, second],
                    Shape::Line { .. } => [now.long(curve); 2],
                    _ => [now.wheel(curve).map_or(f64::NAN, |(_, radius)| radius); 2],
                };
                let (a, b) = (size(leader), size(curve));
                let off = (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
                if off > trial.reach() || now.are_fixed(leader, curve) {
                    continue;
                }
                follows |=
                    trial.constrain(Constraint::Equal(leader, curve), format!("the {what} differ by {off:.4} mm"));
                follows |= off < 1e-9;
                if follows {
                    break;
                }
            }
            if !follows {
                leaders.push(curve);
            }
        }
    }
}

/// Points at one height, and points one above the other: what is fixed first, then centres, then all others.
fn aligned(trial: &mut Trial) {
    let near = trial.reach();
    let now = &trial.now;
    let is_centre = |point: PointId| (0..now.curves.len()).any(|c| now.wheel(c).is_some_and(|(own, _)| own == point));
    let mut points: Vec<(u8, PointId)> = now
        .in_plane()
        .map(|point| (if now.points[point].fixed { 0 } else { 1 + u8::from(!is_centre(point)) }, point))
        .collect();
    points.sort_unstable();
    for across in [false, true] {
        let mut leaders: Vec<PointId> = Vec::new();
        for &(rank, point) in &points {
            let mut follows = false;
            for &leader in &leaders {
                let way = trial.now.at(point) - trial.now.at(leader);
                let off = if across { way.x.abs() } else { way.y.abs() };
                if off > near || rank == 0 {
                    continue;
                }
                let (rule, what) = if across {
                    (Constraint::VerticalPoints(leader, point), "x")
                } else {
                    (Constraint::HorizontalPoints(leader, point), "y")
                };
                follows |= trial.constrain(rule, format!("their {what} differ by {off:.4} mm"));
                follows |= off < 1e-9;
                if follows {
                    break;
                }
            }
            if !follows {
                leaders.push(point);
            }
        }
    }
}
