// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Makes surfaces fit each other: axes that are parallel within what the points allow become parallel, axes that are
//! nearly one line become one, and sizes become whole thousandths of a millimetre when they are that near to them.

use super::groups::{Group, Skin};
use super::parts::Parts;
use super::planes::straight;
use super::round::{Kind, Round};
use num::Vec3;

/// Changes the round surfaces of the groups. One that would then lie farther from its points keeps its numbers.
pub fn tidy(parts: &Parts, groups: &mut [Group]) {
    let near = parts.near;
    let area = |group: &Group| group.patches.iter().map(|&p| parts.patches[p as usize].area).sum::<f64>();
    let mut order: Vec<(f64, usize)> = groups.iter().map(area).zip(0..).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let planes = order.iter().filter_map(|&(_, i)| match groups[i].skin {
        Skin::Flat(flat) => Some(flat.normal),
        _ => None,
    });
    // Many planes have nothing to say about an axis
    let mut ways: Vec<Vec3> = planes.take(200).collect();
    let mut lines: Vec<(Vec3, Vec3)> = Vec::new();
    let mut sizes: Vec<f64> = Vec::new();
    for (_, i) in order {
        let Skin::Round(old, hollow) = groups[i].skin else { continue };
        let points: Vec<Vec3> = groups[i].patches.iter().flat_map(|&p| parts.places(p)).collect();
        let points: Vec<Vec3> = points.into_iter().filter(|p| old.beside(*p).0.abs() <= near).collect();
        let (low, high) = points
            .iter()
            .map(|p| old.local(*p).2)
            .fold((f64::MAX, f64::MIN), |(low, high), h| (low.min(h), high.max(h)));
        let far = |round: &Round| points.iter().map(|p| round.beside(*p).0.abs()).fold(0.0, f64::max);
        let most = far(&old) + near / 4.0;
        let mut round = old;
        // Each step stays only when the points allow it
        let keep = |next: Round, round: &mut Round| {
            let fits = next.is_sound() && far(&next) <= most;
            if fits {
                *round = next;
            }
            fits
        };
        if round.kind != Kind::Ball {
            let middle = round.moved_along(low / 2.0 + high / 2.0);
            let angle = (2.0 * near / (high - low + round.radius).max(near)).min(1e-2);
            let axis = straight(middle.axis, angle);
            let parallel = |way: &&Vec3| way.cross(axis).length() <= angle;
            let known = ways.iter().find(parallel).map(|way| if way.dot(axis) < 0.0 { -*way } else { *way });
            let axis = if axis == middle.axis { known.unwrap_or(axis) } else { axis };
            keep(Round { axis, ..middle }, &mut round);
            let line = lines.iter().find(|(at, way)| {
                let d = round.at - *at;
                way.cross(round.axis).length() < 1e-12 && (d - *way * d.dot(*way)).length() <= 4.0 * near
            });
            match line {
                Some(&(at, way)) => {
                    let height = (round.at - at).dot(way);
                    keep(Round { at: at + way * height, ..round }, &mut round);
                }
                None => {
                    keep(Round { at: rounded(round.at, round.axis, near), ..round }, &mut round);
                    lines.push((round.at, round.axis));
                }
            }
            ways.push(round.axis);
        } else {
            keep(Round { at: rounded(round.at, Vec3::ZERO, near), ..round }, &mut round);
        }
        if round.kind == Kind::Ring {
            let height = round.at.dot(round.axis);
            let whole = thousandth(height, near);
            keep(Round { at: round.at + round.axis * (whole - height), ..round }, &mut round);
            keep(Round { second: size(&sizes, round.second, near), ..round }, &mut round);
            sizes.push(round.second);
        }
        if round.kind == Kind::Cone {
            let degrees = round.second.to_degrees();
            let whole = (degrees * 100.0).round() / 100.0;
            if (degrees - whole).to_radians().abs() * (high - low) <= near / 2.0 {
                keep(Round { second: whole.to_radians(), ..round }, &mut round);
            }
        } else {
            keep(Round { radius: size(&sizes, round.radius, near), ..round }, &mut round);
            sizes.push(round.radius);
        }
        groups[i].skin = Skin::Round(round, hollow);
    }
}

/// A size that is there already, or a whole number of thousandths.
fn size(sizes: &[f64], own: f64, near: f64) -> f64 {
    let whole = thousandth(own, near);
    if whole != own { whole } else { sizes.iter().copied().find(|s| (s - own).abs() <= near / 4.0).unwrap_or(own) }
}

/// The nearest whole number of thousandths, when that is no farther than a part of `near`.
fn thousandth(x: f64, near: f64) -> f64 {
    let whole = (x * 1000.0).round() / 1000.0;
    if (whole - x).abs() <= near / 8.0 { whole } else { x }
}

/// A place whose coordinates are whole thousandths; along an axis of space it stays.
fn rounded(p: Vec3, axis: Vec3, near: f64) -> Vec3 {
    let all = Vec3::new(thousandth(p.x, near), thousandth(p.y, near), thousandth(p.z, near));
    let d = all - p;
    p + (d - axis * d.dot(axis))
}
