// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Turns triangles until neighbours look to the same side and the solid lies behind them.

use super::sides::{Sides, key, parts, sides};
use crate::unclean::{Box3, solid_angle};
use body::Mesh;
use num::{Error, Result, Vec3};
use std::f64::consts::PI;

/// Neighbours at a side with two triangles look to the same side afterwards. Each part keeps the direction in which most
/// of its area looked. Gives back how many triangles were turned.
///
/// Refused: a part with only one side, like a ribbon that is turned by half before its ends meet.
pub fn agree(mesh: &mut Mesh) -> Result<usize> {
    let sides = sides(mesh);
    let mut turned: Vec<Option<bool>> = vec![None; mesh.triangles.len()];
    for first in 0..mesh.triangles.len() {
        if turned[first].is_some() {
            continue;
        }
        turned[first] = Some(false);
        let mut part = vec![first];
        let mut next = 0;
        while next < part.len() {
            let t = part[next];
            next += 1;
            spread(mesh, &sides, t, &mut turned, &mut part)?;
        }
        let area = |wanted: bool| -> f64 {
            part.iter().filter(|&&t| turned[t] == Some(wanted)).map(|&t| across(mesh, t).length()).sum()
        };
        if area(true) > area(false) {
            part.iter().for_each(|&t| turned[t] = turned[t].map(|is| !is));
        }
    }
    let mut count = 0;
    for (t, turned) in mesh.triangles.iter_mut().zip(&turned) {
        if *turned == Some(true) {
            t.swap(1, 2);
            count += 1;
        }
    }
    Ok(count)
}

/// Tells the neighbours of a triangle how they have to look.
fn spread(mesh: &Mesh, sides: &Sides, t: usize, turned: &mut [Option<bool>], part: &mut Vec<usize>) -> Result<()> {
    let corners = mesh.triangles[t];
    for k in 0..3 {
        let (a, b) = (corners[k], corners[(k + 1) % 3]);
        let [one, two] = sides[&key(a, b)][..] else { continue };
        let ((_, own), (other, theirs)) = if one.0 as usize == t { (one, two) } else { (two, one) };
        let wanted = turned[t].map(|is| is != (own == theirs));
        match turned[other as usize] {
            None => {
                turned[other as usize] = wanted;
                part.push(other as usize);
            }
            known if known != wanted => {
                let p = mesh.points[a as usize];
                return Err(Error::refused(format!(
                    "the mesh has only one side, like a twisted ribbon: at ({}, {}, {}) it comes back turned over",
                    p.x, p.y, p.z
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

fn across(mesh: &Mesh, t: usize) -> Vec3 {
    let [a, b, c] = mesh.triangles[t].map(|corner| mesh.points[corner as usize]);
    (b - a).cross(c - a)
}

/// At so many places of a part, at most, it is asked whether it lies inside another one.
const SAMPLES: usize = 40;

/// Turns whole parts that look inwards. A part that looks inwards and lies wholly inside another one stays: it is a
/// hollow. Gives back how
/// many triangles were turned. An open part counts as if its border were closed over the middle of its box, so close it
/// first.
pub fn outwards(mesh: &mut Mesh) -> usize {
    let sides = sides(mesh);
    let parts = parts(mesh, &sides);
    let place = |t: u32| mesh.triangles[t as usize].map(|corner| mesh.points[corner as usize]);
    let boxes: Vec<Box3> = parts
        .iter()
        .map(|part| Box3::of(&part.iter().flat_map(|&t| place(t)).map(|p| [p.x, p.y, p.z]).collect::<Vec<_>>()))
        .collect();
    let mut wrong: Vec<u32> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        let [low, high] = [boxes[i].low, boxes[i].high].map(|[x, y, z]| Vec3::new(x, y, z));
        let middle = (low + high) / 2.0;
        let mut volume = 0.0;
        for &t in part {
            let [a, b, c] = place(t).map(|p| p - middle);
            volume += a.dot(b.cross(c));
        }
        if volume >= 0.0 {
            continue;
        }
        // One that sticks out of the other only crosses it. Its box says most, places all over it the rest
        let samples = || {
            part.iter().step_by(part.len().div_ceil(SAMPLES)).map(|&t| {
                let [a, b, c] = place(t);
                a * 0.41 + b * 0.27 + c * 0.32
            })
        };
        let inside = parts.iter().zip(&boxes).enumerate().any(|(j, (other, bounds))| {
            let holds = |p: Vec3| bounds.holds(&[p.x, p.y, p.z]);
            j != i
                && holds(low)
                && holds(high)
                && samples().all(|p| other.iter().map(|&t| solid_angle(place(t), p)).sum::<f64>().abs() > 2.0 * PI)
        });
        if !inside {
            wrong.extend(part);
        }
    }
    for &t in &wrong {
        mesh.triangles[t as usize].swap(1, 2);
    }
    wrong.len()
}
