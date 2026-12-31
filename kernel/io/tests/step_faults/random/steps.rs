// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Bodies that are cut, joined and have a common part, and edges that are rounded or bevelled.

use super::Make;
use super::dice::Dice;
use super::{moving, simple};
use body::{Body, Shapes, common, cut, join};
use feature::{Bevel, BevelSize, Radius, Rounding};
use num::Result;

pub fn all() -> Vec<(&'static str, Make)> {
    vec![("cut", cut_of), ("join", join_of), ("common", common_of), ("round", round), ("chamfer", chamfer)]
}

const PARTS: [Make; 7] =
    [simple::cuboid, simple::cylinder, simple::sphere, simple::torus, simple::prism, moving::extrude, moving::revolve];

/// Two bodies of which the second is turned and has its origin inside the box of the first.
fn two(dice: &mut Dice, shapes: &mut Shapes) -> Result<[Body; 2]> {
    let first = PARTS[dice.whole(PARTS.len() as u32) as usize](dice, shapes)?;
    let second = PARTS[dice.whole(PARTS.len() as u32) as usize](dice, shapes)?;
    let size = body::measure(shapes, &first)?;
    let other = body::measure(shapes, &second)?;
    let mut matrix = if dice.coin() { dice.rotation() } else { num::Matrix::IDENTITY };
    let part = [dice.real(0.1, 0.9), dice.real(0.1, 0.9), dice.real(0.1, 0.9)];
    let wide = size.high - size.low;
    let target = size.low + num::Vec3::new(wide.x * part[0], wide.y * part[1], wide.z * part[2]);
    matrix.origin = target - matrix.vector((other.low + other.high) / 2.0);
    let second = feature::moved(shapes, &second, &matrix)?;
    Ok([first, second])
}

fn cut_of(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let [a, b] = two(dice, shapes)?;
    cut(shapes, &a, &[&b])
}

fn join_of(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let [a, b] = two(dice, shapes)?;
    join(shapes, &[&a, &b])
}

fn common_of(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let [a, b] = two(dice, shapes)?;
    common(shapes, &[&a, &b])
}

/// A body with straight and round edges to work on, and some of them: one, a few, or all.
fn chosen(dice: &mut Dice, shapes: &mut Shapes) -> Result<(Body, body::Topology, Vec<u32>, f64)> {
    const BASES: [Make; 6] =
        [simple::cuboid, simple::cylinder, simple::prism, moving::extrude, moving::extrude, moving::revolve];
    let base = dice.whole(BASES.len() as u32 + 1) as usize;
    let body = match BASES.get(base) {
        Some(make) => make(dice, shapes)?,
        None => {
            let [a, b] = two(dice, shapes)?;
            join(shapes, &[&a, &b])?
        }
    };
    let topology = body::topology(shapes, &body)?;
    let count = topology.edges.len() as u32;
    if count == 0 {
        return Err(num::Error::refused("a body without edges"));
    }
    let edges: Vec<u32> = match dice.whole(3) {
        0 => vec![dice.whole(count)],
        1 => {
            let first = dice.whole(count);
            (0..count).filter(|&edge| dice.whole(3) == 0 || edge == first).collect()
        }
        _ => (0..count).collect(),
    };
    let shortest = edges.iter().map(|&e| topology.edges[e as usize].length).fold(30.0 * dice.scale(), f64::min);
    let size = (dice.real(0.03, 0.25) * shortest).clamp(0.2, 8.0 * dice.scale());
    Ok((body, topology, edges, (size * 10.0).round() / 10.0))
}

fn round(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let (body, topology, edges, size) = chosen(dice, shapes)?;
    let step = Rounding { edges, radius: Radius::Constant(size), smooth: false };
    feature::fillet(shapes, &body, &topology, &[step], true)
}

fn chamfer(dice: &mut Dice, shapes: &mut Shapes) -> Result<Body> {
    let (body, topology, edges, size) = chosen(dice, shapes)?;
    let step = Bevel { edges, size: BevelSize::Equal(size) };
    feature::chamfer(shapes, &body, &topology, &[step])
}
