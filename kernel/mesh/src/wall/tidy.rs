// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Takes the needles out of a skin whose crossings were resolved.
//!
//! New corners lie where three planes cross and are rounded to numbers of a computer. In a triangle that is thinner than
//! this rounding they may change sides, and then the skin crosses itself by that little. So the ends of sides that are
//! almost nothing become one point, and the long side of a flat triangle turns to the corner across from it. Where a corner
//! still lies on another triangle, dividing the skin there again would only make the same place anew. So such corners move
//! a little first, and then the skins cross clearly or not at all.

use crate::reduce::ground::{long, nearest, normal};
use crate::reduce::net::{Keep, Net};
use crate::repair::reversed;
use crate::unclean::{Arranged, Touch, touches};
use body::Mesh;
use num::{Error, Result, Vec3};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// Triangles that are thinner than this part of the accuracy are needles.
const TINY: f64 = 5e-8;
/// Corners on another triangle move by about these parts of the accuracy, one after the other.
const PUSHES: [f64; 4] = [5e-4, 5e-5, 5e-3, 5e-6];
/// So many times the triangles are looked through. Each time clears all needles that do not lie at another one.
const PASSES: usize = 30;
/// So many times a skin that still touches itself is divided along its crossings again.
const ROUNDS: u32 = 16;

/// The same skin without any place where it touches itself. A point moves by a hundredth of `within` at most in each round,
/// and by a seventh of it in all.
pub fn clean(mesh: Mesh, within: f64) -> Result<Mesh> {
    let tiny = TINY * within;
    let mut mesh = without_needles(&mesh, tiny)?;
    let mut found = touches(&mesh)?;
    for round in 0..ROUNDS {
        if found.is_empty() {
            return Ok(mesh);
        }
        let mut next = mesh.clone();
        shake(&mut next, &found, PUSHES[round as usize % PUSHES.len()] * within, round);
        let turned = crate::unclean::six_volumes(next.triangles.iter().map(|t| t.map(|p| next.points[p as usize])));
        next = if turned < 0.0 {
            reversed(&Arranged::new(&[&next])?.solid(|turns| turns[0] < 0)?)
        } else {
            Arranged::new(&[&next])?.solid(|turns| turns[0] > 0)?
        };
        next = without_needles(&next, tiny)?;
        let left = touches(&next)?;
        // What did not get better is tried again from where it was, another way
        if left.len() < found.len() {
            (mesh, found) = (next, left);
        }
    }
    let Some(touch) = found.first() else { return Ok(mesh) };
    let p = mesh.points[mesh.triangles[touch.triangles[0] as usize][0] as usize];
    Err(Error::broken(format!(
        "a new skin still touches itself near ({}, {}, {}); another accuracy may help",
        p.x, p.y, p.z
    )))
}

/// Moves the corners that lie on another triangle a little, each its own way, so that the skins there cross clearly or not
/// at all.
fn shake(mesh: &mut Mesh, found: &[Touch], push: f64, round: u32) {
    let place = |t: u32| mesh.triangles[t as usize].map(|p| mesh.points[p as usize]);
    let mut on = BTreeSet::new();
    for touch in found {
        for [s, t] in [touch.triangles, [touch.triangles[1], touch.triangles[0]]] {
            let (own, other) = (mesh.triangles[s as usize], place(t));
            on.extend(own.into_iter().filter(|&p| {
                let here = mesh.points[p as usize];
                long(nearest(here, &other) - here) < push
            }));
        }
    }
    for p in on {
        let part = |k: u32| {
            let mut x = (4 * p + k).wrapping_mul(0x9e37_79b9) ^ round.wrapping_mul(0x85eb_ca6b);
            x = (x ^ (x >> 15)).wrapping_mul(0xc2b2_ae35);
            f64::from(x ^ (x >> 16)) / f64::from(u32::MAX) * 2.0 - 1.0
        };
        mesh.points[p as usize] = mesh.points[p as usize] + Vec3::new(part(0), part(1), part(2)) * push;
    }
}

/// How high a triangle stands over its longest side, and which one that is.
fn height(corners: &[Vec3; 3]) -> (f64, usize) {
    let sides = [0, 1, 2].map(|k| long(corners[(k + 1) % 3] - corners[k]));
    let k = (0..3).max_by(|&a, &b| sides[a].total_cmp(&sides[b])).unwrap_or(0);
    (if sides[k] > 0.0 { long(normal(*corners)) / sides[k] } else { 0.0 }, k)
}

fn without_needles(mesh: &Mesh, tiny: f64) -> Result<Mesh> {
    let mut net = Net::new(mesh, Keep { sharp: PI, groups: false })?;
    let mut moved = vec![0.0; net.points.len()];
    for _ in 0..PASSES {
        let mut is_done = true;
        for t in 0..net.triangles.len() as u32 {
            if net.gone[t as usize] {
                continue;
            }
            let (high, k) = height(&net.place(t));
            if high >= tiny {
                continue;
            }
            let own = net.triangles[t as usize];
            let [a, b, c] = [own[k], own[(k + 1) % 3], own[(k + 2) % 3]];
            let place = |p: u32| net.points[p as usize];
            let (one, two) = (long(place(c) - place(a)), long(place(c) - place(b)));
            let (near, short) = if one <= two { (a, one) } else { (b, two) };
            let changed =
                if short < tiny { join(&mut net, &mut moved, near, c, tiny) } else { turn(&mut net, a, b, tiny) };
            is_done &= !changed;
        }
        if is_done {
            break;
        }
    }
    Ok(net.mesh())
}

/// Makes two points one, at the place of either, if that turns no triangle over that is more than a needle.
fn join(net: &mut Net, moved: &mut [f64], a: u32, b: u32, tiny: f64) -> bool {
    if !net.may_join(a, b) {
        return false;
    }
    let [here, there] = [a, b].map(|p| net.points[p as usize]);
    let far = long(there - here);
    let is_sound = |p: u32, q: u32, to: Vec3| {
        net.around[p as usize].iter().filter(|&&t| !net.triangles[t as usize].contains(&q)).all(|&t| {
            let before = net.place(t);
            let mut after = before;
            (0..3).filter(|&k| net.triangles[t as usize][k] == p).for_each(|k| after[k] = to);
            height(&before).0 < tiny || normal(before).dot(normal(after)) > 0.0
        })
    };
    let may = |p: u32, q: u32, to: Vec3| moved[p as usize] + far <= 10.0 * tiny && is_sound(p, q, to);
    let to = if may(b, a, here) {
        moved[a as usize] = moved[a as usize].max(moved[b as usize] + far);
        here
    } else if may(a, b, there) {
        moved[a as usize] = moved[b as usize].max(moved[a as usize] + far);
        there
    } else {
        return false;
    };
    net.join(a, b);
    net.points[a as usize] = to;
    true
}

/// Turns the long side of a needle, if the triangle beside it is thereby divided and not turned over.
fn turn(net: &mut Net, a: u32, b: u32, tiny: f64) -> bool {
    let Some((sides, [c, d])) = net.across(a, b) else { return false };
    if c == d || !net.beside(c, d).is_empty() {
        return false;
    }
    // The needle may be either of the two
    let corners = sides.map(|t| net.place(t));
    let [p, q, r, s] = [a, b, c, d].map(|p| net.points[p as usize]);
    let up = corners.map(normal).into_iter().max_by(|n, m| long(*n).total_cmp(&long(*m))).unwrap_or(Vec3::ZERO);
    let new = [[p, s, r], [s, q, r]];
    if new.iter().any(|corners| height(corners).0 >= tiny && normal(*corners).dot(up) <= 0.0) {
        return false;
    }
    // It has to get better, so that no two needles turn for ever
    let least = |all: &[[Vec3; 3]; 2]| height(&all[0]).0.min(height(&all[1]).0);
    if least(&new) <= least(&corners) {
        return false;
    }
    net.turn(a, b, sides, [c, d]);
    true
}
