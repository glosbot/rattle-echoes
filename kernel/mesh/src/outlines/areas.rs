// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Which outlines are holes in which others.

use super::Outline;
use geom::Frame;
use num::{Error, Result, Vec2, side_of_line};
use std::cmp::Ordering;

/// One area that hangs together: its border, and the borders of the holes in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Runs counter-clockwise, seen from the tip of the plane's z axis.
    pub outer: Outline,
    /// Run clockwise.
    pub holes: Vec<Outline>,
}

impl Region {
    /// The area without the holes, in square millimetres. `normal` is the z axis of the plane.
    pub fn area(&self, normal: num::Vec3) -> f64 {
        self.outer.area(normal) + self.holes.iter().map(|hole| hole.area(normal)).sum::<f64>()
    }
}

/// Puts the outlines of one plane together to areas, in the order of their outer borders. Refused: an open line, and a
/// hole that lies in no area, as an inside-out mesh has it. The lines must not cross each other, as those of a clean mesh
/// never do.
pub fn regions(outlines: &[Outline], plane: &Frame) -> Result<Vec<Region>> {
    if let Some(open) = outlines.iter().position(|line| !line.closed) {
        return Err(Error::refused(format!("outline {open} is open and encloses nothing; repair the mesh first")));
    }
    let flat = |line: &Outline| -> Vec<Vec2> {
        let local = line.points.iter().map(|p| plane.local(*p));
        local.map(|p| Vec2::new(p.x, p.y)).collect()
    };
    let level: Vec<Vec<Vec2>> = outlines.iter().map(flat).collect();
    let areas: Vec<f64> = outlines.iter().map(|line| line.area(plane.z)).collect();
    let mut made: Vec<Region> = Vec::new();
    let mut place = vec![usize::MAX; outlines.len()];
    for (i, line) in outlines.iter().enumerate().filter(|(i, _)| areas[*i] > 0.0) {
        place[i] = made.len();
        made.push(Region { outer: line.clone(), holes: Vec::new() });
    }
    for (i, line) in outlines.iter().enumerate().filter(|(i, _)| areas[*i] <= 0.0) {
        // The smallest border around it
        let around = (0..outlines.len())
            .filter(|&j| areas[j] > 0.0 && areas[j] >= -areas[i] && lies_in(&level[i], &level[j]))
            .min_by(|&a, &b| areas[a].total_cmp(&areas[b]));
        let Some(around) = around else {
            return Err(Error::refused(format!("outline {i} is a hole outside of every area: the mesh is inside out")));
        };
        made[place[around]].holes.push(line.clone());
    }
    Ok(made)
}

/// Whether a line lies in another. They do not cross, but may touch: most of the points decide.
fn lies_in(line: &[Vec2], around: &[Vec2]) -> bool {
    let mut votes = 0i64;
    for p in line {
        match turns(*p, around) {
            Some(true) => votes += 1,
            Some(false) => votes -= 1,
            None => {}
        }
        if votes.abs() > 2 {
            break;
        }
    }
    votes > 0
}

/// Whether the line goes around the point; `None` when the point lies on it.
fn turns(p: Vec2, around: &[Vec2]) -> Option<bool> {
    let mut inside = false;
    for (i, &a) in around.iter().enumerate() {
        let b = around[(i + 1) % around.len()];
        let side = side_of_line(a, b, p);
        let (low, high) = (a.y.min(b.y), a.y.max(b.y));
        let (left, right) = (a.x.min(b.x), a.x.max(b.x));
        if side == Ordering::Equal && low <= p.y && p.y <= high && left <= p.x && p.x <= right {
            return None;
        }
        if (a.y > p.y) != (b.y > p.y) && (side == Ordering::Greater) == (b.y > a.y) {
            inside = !inside;
        }
    }
    Some(inside)
}
