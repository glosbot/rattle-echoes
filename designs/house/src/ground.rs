// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What stands below the floor: footings, stem wall, pipes, gravel and slab.

use crate::kit::{House, Stage, circle, raise, straight, tag};
use crate::looks::Look;
use crate::plan::OUTLINE;
use echoes_kernel::{Result, Vec3};

/// Where a pipe comes up through the slab: x, y, the size of its drain, and whether hot water comes too.
const FIXTURES: [(f64, f64, f64, bool); 9] = [
    (500.0, 2_900.0, 75.0, true),
    (1_500.0, 2_760.0, 100.0, false),
    (2_000.0, 4_640.0, 50.0, true),
    (300.0, 6_600.0, 50.0, true),
    (1_550.0, 7_600.0, 50.0, true),
    (6_250.0, 7_560.0, 50.0, true),
    (12_750.0, 650.0, 75.0, true),
    (13_330.0, 3_150.0, 75.0, true),
    (13_520.0, 1_900.0, 100.0, false),
];
/// The place of both basins of the primary bath.
const BASINS: (f64, f64) = (11_900.0, 2_000.0);
/// How wide and how high the footing is.
pub const FOOTING: (f64, f64) = (450.0, 200.0);
/// How thick the gravel is.
pub const GRAVEL: f64 = 150.0;
/// How thick the slab is.
pub const SLAB: f64 = 100.0;
/// The size of a water pipe.
const WATER: f64 = 22.0;
/// The main drain runs along x here.
const TRUNK: f64 = 4_450.0;

/// An outline with right angles, moved outward by so much.
pub fn offset(outline: &[(f64, f64)], by: f64) -> Vec<(f64, f64)> {
    let count = outline.len();
    let normal = |i: usize| {
        let (a, b) = (outline[i % count], outline[(i + 1) % count]);
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        ((b.1 - a.1) / length, (a.0 - b.0) / length)
    };
    let moved = |i: usize| {
        let (before, after) = (normal(i + count - 1), normal(i));
        (outline[i].0 + by * (before.0 + after.0), outline[i].1 + by * (before.1 + after.1))
    };
    (0..count).map(moved).collect()
}

/// Everything below the floor.
pub fn build(house: &mut House) -> Result<()> {
    let ring = |house: &mut House, name, outer: f64, inner: f64, low, high| -> Result<()> {
        let (out, back) = (offset(&OUTLINE, outer), offset(&OUTLINE, inner));
        for i in 0..out.len() {
            let next = (i + 1) % out.len();
            let piece = [out[i], out[next], back[next], back[i]];
            house.prism(tag(name, Look::Concrete, Stage::Footing, 0), crate::kit::Axis::Z, &piece, low, high)?;
        }
        Ok(())
    };
    ring(house, "Footing", 125.0, 125.0 - FOOTING.0, -700.0 - FOOTING.1, -700.0)?;
    ring(house, "Stem wall", 0.0, -200.0, -700.0, 0.0)?;

    let holes = pipes(house)?;
    let inside = offset(&OUTLINE, -200.0);
    for (name, look, low, high) in
        [("Gravel", Look::Gravel, -SLAB - GRAVEL, -SLAB), ("Floor slab", Look::Concrete, -SLAB, 0.0)]
    {
        let middle = Vec3::new(0.0, 0.0, (low + high) / 2.0);
        house.made(tag(name, look, Stage::Slab, 0), name, middle, |shapes| {
            let mut borders = vec![straight(&inside)?];
            borders.extend(holes.iter().map(|(x, y, size)| circle((*x, *y), size / 2.0 + 2.0, true)));
            raise(shapes, &borders, (low - high) / 2.0, (high - low) / 2.0)
        })?;
    }
    Ok(())
}

/// Drains and water pipes. The answer tells where the slab needs a hole and how large the pipe there is.
fn pipes(house: &mut House) -> Result<Vec<(f64, f64, f64)>> {
    let mut holes = Vec::new();
    let of = |name, look| tag(name, look, Stage::Pipes, 0);
    let trunk = |from: f64, to: f64, y: f64, z: f64| (Vec3::new(from, y, z), Vec3::new(to, y, z));

    let (from, to) = trunk(250.0, 13_640.0, TRUNK, -400.0);
    house.rod(of("Main drain", Look::Drain), from, to, (50.0, 50.0))?;
    let (from, to) = trunk(260.0, 13_600.0, 5_000.0, -280.0);
    house.rod(of("Hot water main", Look::Hot), from, to, (WATER / 2.0, WATER / 2.0))?;
    let (from, to) = trunk(260.0, 13_660.0, 5_060.0, -315.0);
    house.rod(of("Cold water main", Look::Cold), from, to, (WATER / 2.0, WATER / 2.0))?;

    let basins = (BASINS.0, BASINS.1, 50.0, true);
    for (x, y, size, hot) in FIXTURES.into_iter().chain([basins]) {
        let mut riser =
            |house: &mut House, name, look, x: f64, main: f64, z: f64, size: f64, reach: f64| -> Result<()> {
                holes.push((x, y, size));
                let end = if y < main { main - reach } else { main + reach };
                let path = [Vec3::new(x, y, 0.0), Vec3::new(x, y, z), Vec3::new(x, end, z)];
                house.pipe(of(name, look), &path, size)
            };
        riser(house, "Drain", Look::Drain, x, TRUNK, -400.0, size, 50.0)?;
        let beside = size / 2.0 + 35.0;
        riser(house, "Cold water", Look::Cold, x + beside, 5_060.0, -315.0, WATER, WATER / 2.0)?;
        if hot {
            riser(house, "Hot water", Look::Hot, x - beside, 5_000.0, -280.0, WATER, WATER / 2.0)?;
        }
    }
    Ok(holes)
}
