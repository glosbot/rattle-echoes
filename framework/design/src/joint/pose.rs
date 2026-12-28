// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

use super::{Joint, Motion, MotionKind};
use crate::construction::SAME;
use crate::inverse;
use feature::{Axis, turn};
use num::{Error, Matrix, Result, Vec3};
use std::collections::VecDeque;

/// What adding up steps may cost: at a limit in radians or millimetres, in the length of an axis as a share of it.
const ROUNDING: f64 = 1e-9;

/// Where every part stands when all joints have their values. `parts` says where they are now, all seen from the same
/// component; `grounded` parts stay. A value beyond its limit is refused, and so are joints that contradict each other.
///
/// Parts that hang together without a grounded one need one that stays: the first that is the second part of no joint,
/// or else simply the first. Joints may form a ring, but then all their values must fit; none is worked out from the
/// others.
pub fn poses(parts: &[Matrix], grounded: &[u32], joints: &[Joint]) -> Result<Vec<Matrix>> {
    parts.iter().try_for_each(check_rigid)?;
    let mut ways = Vec::new();
    let mut held = vec![false; parts.len()];
    for joint in joints {
        let [a, b] = joint.parts.map(|part| part as usize);
        if a == b || a >= parts.len() || b >= parts.len() {
            return Err(joint.refused(format!("there are {} parts, and a joint needs two of them", parts.len())));
        }
        ways.push((a, b, joint.way()?));
        held[b] = true;
    }
    if let Some(part) = grounded.iter().find(|part| **part as usize >= parts.len()) {
        return Err(Error::refused(format!("part {part} cannot be grounded, there are {} parts", parts.len())));
    }

    let mut placed: Vec<Option<Matrix>> = vec![None; parts.len()];
    let mut next: VecDeque<usize> = grounded.iter().map(|part| *part as usize).collect();
    next.iter().for_each(|part| placed[*part] = Some(parts[*part]));
    let mut starts = (0..parts.len()).filter(|part| !held[*part]).chain(0..parts.len());
    loop {
        while let Some(part) = next.pop_front() {
            let here = placed[part].unwrap_or(parts[part]);
            for (joint, (a, b, way)) in joints.iter().zip(&ways) {
                let (other, there) = match part {
                    p if p == *a => (*b, way.then(&here)),
                    p if p == *b => (*a, inverse(way)?.then(&here)),
                    _ => continue,
                };
                match &placed[other] {
                    Some(stands) => joint.check_same(other, stands, &there)?,
                    None => {
                        placed[other] = Some(there);
                        next.push_back(other);
                    }
                }
            }
        }
        let Some(start) = starts.find(|part| placed[*part].is_none()) else { break };
        placed[start] = Some(parts[start]);
        next.push_back(start);
    }
    Ok(placed.into_iter().zip(parts).map(|(placed, part)| placed.unwrap_or(*part)).collect())
}

impl Joint {
    /// From the coordinates of the second part to those of the first.
    fn way(&self) -> Result<Matrix> {
        check_rigid(&self.rest)?;
        self.motions.iter().rev().try_fold(self.rest, |way, motion| {
            let moved = motion.matrix().map_err(|error| self.refused(error.text))?;
            Ok(way.then(&moved))
        })
    }

    /// Refuses two different places for the same part.
    fn check_same(&self, part: usize, a: &Matrix, b: &Matrix) -> Result<()> {
        // Points 100 mm out show a turn.
        let corners = [Vec3::ZERO, Vec3::X * 100.0, Vec3::Y * 100.0, Vec3::Z * 100.0];
        if corners.iter().all(|p| (a.point(*p) - b.point(*p)).length() < SAME) {
            return Ok(());
        }
        let apart = (a.origin - b.origin).length();
        let trace = a.x.dot(b.x) + a.y.dot(b.y) + a.z.dot(b.z);
        let turned = ((trace - 1.0) / 2.0).clamp(-1.0, 1.0).acos().to_degrees();
        Err(self.refused(format!(
            "it contradicts the other joints, part {part} would stand in two places, {apart:.6} mm and {turned:.6}° apart"
        )))
    }

    fn refused(&self, text: String) -> Error {
        let [a, b] = self.parts;
        Error::refused(format!("the joint of the parts {a} and {b}: {text}"))
    }
}

impl Motion {
    fn matrix(&self) -> Result<Matrix> {
        let (name, unit, size) = match self.kind {
            MotionKind::Turn => ("turn", "°", 180.0 / std::f64::consts::PI),
            MotionKind::Slide => ("slide", " mm", 1.0),
        };
        let shown = |value: f64| format!("{}{unit}", value * size);
        let value = self.value;
        if !value.is_finite() {
            return Err(Error::refused(format!("it cannot {name} by {value}")));
        }
        if let Some(low) = self.low.filter(|low| value < low - ROUNDING) {
            return Err(Error::refused(format!("a {name} of {} is below the limit of {}", shown(value), shown(low))));
        }
        if let Some(high) = self.high.filter(|high| value > high + ROUNDING) {
            return Err(Error::refused(format!("a {name} of {} is above the limit of {}", shown(value), shown(high))));
        }
        let direction = self.direction.unit().ok_or_else(|| Error::refused(format!("its {name} has no direction")))?;
        Ok(match self.kind {
            MotionKind::Turn => turn(&Axis { origin: self.origin, direction }, value)?,
            MotionKind::Slide => Matrix { origin: direction * value, ..Matrix::IDENTITY },
        })
    }
}

/// Occurrences only move and turn.
pub fn check_rigid(place: &Matrix) -> Result<()> {
    let origin = place.origin;
    let finite = origin.x.is_finite() && origin.y.is_finite() && origin.z.is_finite();
    if finite && place.even_scale().is_some_and(|scale| (scale - 1.0).abs() < ROUNDING) {
        return Ok(());
    }
    Err(Error::refused("a part with a joint can be moved and turned, but not scaled or mirrored"))
}
