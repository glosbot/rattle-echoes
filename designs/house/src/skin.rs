// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What covers the walls: plasterboard inside, boards, siding and stones outside.

use crate::frame::BEAM;
use crate::ground::offset;
use crate::kit::{Axis, Chance, House, Plan, Side, Stage, keep, tag};
use crate::looks::Look;
use crate::plan::{BOARD, CHIMNEY, HEIGHT, OUTLINE, ROOMS, WING, walls};
use echoes_kernel::Result;

/// The boards around the walls are so thick.
pub const SHEATHING: f64 = 12.0;
/// The siding ends so far outside the studs.
pub const SIDING: f64 = SHEATHING + 20.0;
/// The boards around the walls end here, below the tails of the rafters.
pub const TOP: f64 = 2_860.0;
/// The boards begin here, over the edge of the slab.
const FOOT: f64 = -60.0;
/// The height of the stones at the front.
const STONES: f64 = 640.0;
/// One row of siding.
const COURSE: f64 = 182.5;
/// The boards at the corners and around the openings.
pub const CASING: f64 = 90.0;

/// One layer on one side of an outline.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    /// The side; `out` points out of the house.
    pub side: Side,
    /// Where the layer begins and ends along it.
    pub along: (f64, f64),
}

/// A hole in a layer: from, to, lower edge, upper edge.
pub type Hole = (f64, f64, f64, f64);

/// The layer between two distances outside an outline that runs counter-clockwise, side by side, without overlaps at
/// the corners. Inside the outline the distances are negative.
pub fn layers(outline: &[(f64, f64)], (near, far): (f64, f64)) -> Vec<Layer> {
    let count = outline.len();
    let sides: Vec<(Side, f64)> = (0..count)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % count]);
            let length = (b.0 - a.0).hypot(b.1 - a.1);
            let along = ((b.0 - a.0) / length, (b.1 - a.1) / length);
            (Side { at: a, along, out: (along.1, -along.0) }, length)
        })
        .collect();
    let bulges = |i: usize| {
        let (before, after) = (sides[(i + count - 1) % count].0.along, sides[i % count].0.along);
        before.0 * after.1 - before.1 * after.0 > 0.0
    };
    let layer = |i: usize| {
        let (side, length) = sides[i];
        let from = if bulges(i) { -near } else { far };
        let to = if bulges(i + 1) { length + far } else { length - near };
        Layer { side, along: (from, to) }
    };
    (0..count).map(layer).collect()
}

/// The openings of all walls that lie at this side, each larger by `more` on every edge that is not on the floor.
pub fn holes(side: &Side, more: f64) -> Vec<Hole> {
    let mut found = Vec::new();
    for wall in walls() {
        for opening in wall.openings {
            let (low, high) = wall.area(wall.place(opening), (0.0, wall.depth));
            // Along the side and across it
            let place = |p: (f64, f64)| {
                let (x, y) = (p.0 - side.at.0, p.1 - side.at.1);
                (x * side.along.0 + y * side.along.1, x * side.out.0 + y * side.out.1)
            };
            let (a, b) = (place(low), place(high));
            let across = (a.1.min(b.1), a.1.max(b.1));
            if across.0 < 1.0 && across.1 > -1.0 {
                let below = if opening.sill > 0.0 { opening.sill - more } else { f64::MIN };
                found.push((a.0.min(b.0) - more, a.0.max(b.0) + more, below, opening.head + more));
            }
        }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

/// A piece of a layer between two places, and its free heights.
type Strip = (f64, f64, Vec<(f64, f64)>);

/// The rectangles, from, to, low, high, that cover a layer around its holes, none longer than `longest`. Holes may reach
/// into each other.
pub fn cover((from, to): (f64, f64), (low, high): (f64, f64), holes: &[Hole], longest: f64) -> Vec<Hole> {
    let mut places = vec![from, to];
    places.extend(holes.iter().flat_map(|hole| [hole.0, hole.1]).filter(|u| *u > from && *u < to));
    places.sort_by(f64::total_cmp);
    // Between two places the free heights are the same everywhere; neighbours with equal ones become one
    let mut strips: Vec<Strip> = Vec::new();
    for pair in places.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if b - a < 1e-6 {
            continue;
        }
        let middle = (a + b) / 2.0;
        let mut taken: Vec<(f64, f64)> =
            holes.iter().filter(|hole| hole.0 < middle && hole.1 > middle).map(|hole| (hole.2, hole.3)).collect();
        taken.sort_by(|one, two| one.0.total_cmp(&two.0));
        let (mut free, mut done) = (Vec::new(), low);
        for (sill, head) in taken {
            if sill.min(high) - done > 1.0 {
                free.push((done, sill.min(high)));
            }
            done = done.max(head);
        }
        if high - done > 1.0 {
            free.push((done, high));
        }
        match strips.last_mut() {
            Some(last) if last.2 == free => last.1 = b,
            _ => strips.push((a, b, free)),
        }
    }
    let mut found = Vec::new();
    for (a, b, free) in strips.into_iter().filter(|strip| strip.1 - strip.0 > 1.0) {
        let count = ((b - a) / longest).ceil();
        let at = |i: u32| a + (b - a) * f64::from(i) / count;
        for (low, high) in free {
            found.extend((0..count as u32).map(|i| (at(i), at(i + 1), low, high)));
        }
    }
    found
}

/// The plasterboard of all rooms.
pub fn drywall(house: &mut House) -> Result<()> {
    for room in ROOMS {
        for layer in layers(room.corners, (-BOARD, 0.0)) {
            let mut holes = holes(&layer.side, 0.0);
            // The beam between the wing and the main part lies in both side walls of bedroom 2.
            let x = layer.side.at.0;
            if room.name == "BEDROOM 2" && !layer.side.is_level() && (x == 140.0 || x == 4_460.0) {
                let (a, b) = (-layer.side.at.1 * layer.side.along.1, (89.0 - layer.side.at.1) * layer.side.along.1);
                holes.push((a.min(b), a.max(b), BEAM, f64::MAX));
                holes.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
            for (a, b, low, high) in cover(layer.along, (15.0, HEIGHT - BOARD), &holes, 1_200.0) {
                let plan = layer.side.area((a, b), (-BOARD, 0.0));
                house.over(tag("Plasterboard", Look::Drywall, Stage::Drywall, 0), plan, low, high)?;
            }
        }
        for part in room.parts {
            // The beam in bedroom 2 takes a strip of the ceiling.
            let strips = if room.name == "BEDROOM 2" && part[1] < 0.0 {
                vec![(part[1], 0.0), (89.0, part[3])]
            } else {
                vec![(part[1], part[3])]
            };
            let part = [part[0], part[1], part[2], part[3]];
            for (south, north) in strips {
                ceiling(house, [part[0], south, part[2], north])?;
            }
        }
    }
    Ok(())
}

fn ceiling(house: &mut House, [west, south, east, north]: [f64; 4]) -> Result<()> {
    let tag = tag("Ceiling board", Look::Drywall, Stage::Ceiling, 0);
    let (across, down) = (((east - west) / 2_400.0).ceil(), ((north - south) / 1_200.0).ceil());
    for i in 0..across as u32 {
        for j in 0..down as u32 {
            let x = |i: u32| west + (east - west) * f64::from(i) / across;
            let y = |j: u32| south + (north - south) * f64::from(j) / down;
            let whole = [(x(i), y(j)), (x(i + 1), y(j)), (x(i + 1), y(j + 1)), (x(i), y(j + 1))];
            let chimney = ((CHIMNEY[0] - 60.0, CHIMNEY[1]), (CHIMNEY[2], CHIMNEY[3]));
            for piece in crate::kit::without(&whole, chimney) {
                house.prism(tag, Axis::Z, &piece, HEIGHT - BOARD, HEIGHT)?;
            }
        }
    }
    Ok(())
}

/// Boards, siding and corner boards around the house.
pub fn siding(house: &mut House) -> Result<()> {
    for layer in layers(&OUTLINE, (0.0, SHEATHING)) {
        for (a, b, low, high) in cover(layer.along, (FOOT, TOP), &holes(&layer.side, 0.0), 1_220.0) {
            let plan = layer.side.area((a, b), (0.0, SHEATHING));
            house.over(tag("Wall board", Look::Osb, Stage::Sheathing, 0), plan, low, high)?;
        }
    }
    for (i, layer) in layers(&OUTLINE, (SHEATHING, SIDING)).into_iter().enumerate() {
        let (from, to) = layer.along;
        // Two of the corners bend inward; those need no board.
        let (from, to) = (if i == 2 { from } else { from + CASING }, if i == 1 { to } else { to - CASING });
        let holes = holes(&layer.side, CASING);
        match i {
            0 => {
                stones(house, &layer.side, (from - CASING, to + CASING), STONES)?;
                rows(house, &layer.side, (from, to), STONES + 40.0, &holes)?;
            }
            2 => {
                rows(house, &layer.side, (from, 5_000.0), crate::plan::PORCH + 5.0, &holes)?;
                stones(house, &layer.side, (5_000.0, to + CASING), STONES)?;
                rows(house, &layer.side, (5_000.0, to), STONES + 40.0, &holes)?;
            }
            1 => rows(house, &layer.side, (from, to), crate::plan::PORCH + 5.0, &holes)?,
            _ => rows(house, &layer.side, (from, to), FOOT, &holes)?,
        }
        // A corner is covered by a board on each of its two sides.
        let foot = |i: usize| if i == 0 || i == 2 { STONES + 40.0 } else { FOOT };
        let board = tag("Corner board", Look::White, Stage::Siding, 0);
        let reach = (SHEATHING, SHEATHING + 28.0);
        let whole = layers(&OUTLINE, reach)[i].along;
        if i != 2 {
            house.over(board, layer.side.area((whole.0, from), reach), foot(i), TOP)?;
        }
        if i != 1 {
            house.over(board, layer.side.area((to, whole.1), reach), foot(i), TOP)?;
        }
    }
    Ok(())
}

/// Rows of siding, each thicker at its lower edge.
fn rows(house: &mut House, side: &Side, along: (f64, f64), foot: f64, holes: &[Hole]) -> Result<()> {
    let count = ((TOP - foot) / COURSE).round();
    let height = (TOP - foot) / count;
    for i in 0..count as u32 {
        let low = foot + height * f64::from(i);
        for (a, b, z0, z1) in cover(along, (low, low + height), holes, 3_600.0) {
            // How thick the row is at a height
            let thick = |z: f64| SIDING - 13.0 * (z - low) / height;
            let profile = [(SHEATHING, z0), (thick(z0), z0), (thick(z1), z1), (SHEATHING, z1)];
            along_side(house, tag("Siding", Look::Siding, Stage::Siding, 0), side, &profile, (a, b))?;
        }
    }
    Ok(())
}

/// A convex profile, as distances from a side and heights, pushed along that side.
pub fn along_side(
    house: &mut House,
    tag: crate::kit::Tag,
    side: &Side,
    profile: &[(f64, f64)],
    (a, b): (f64, f64),
) -> Result<()> {
    let (from, to) = (side.point(a, 0.0), side.point(b, 0.0));
    if side.is_level() {
        let outline: Vec<_> = profile.iter().map(|(n, z)| (side.at.1 + side.out.1 * n, *z)).collect();
        house.prism(tag, Axis::X, &outline, from.0.min(to.0), from.0.max(to.0))
    } else {
        let outline: Vec<_> = profile.iter().map(|(n, z)| (side.at.0 + side.out.0 * n, *z)).collect();
        house.prism(tag, Axis::Y, &outline, from.1.min(to.1), from.1.max(to.1))
    }
}

/// Stones in rows with a cap on them.
fn stones(house: &mut House, side: &Side, (from, to): (f64, f64), top: f64) -> Result<()> {
    let bed = SHEATHING + 8.0;
    let foot = -140.0;
    house.over(tag("Mortar", Look::Concrete, Stage::Stones, 0), side.area((from, to), (SHEATHING, bed)), foot, top)?;
    wall_of_stones(house, side, (from, to), (foot, top), bed, |_, _| true, &[])?;
    let cap = side.area((from, to), (SHEATHING, 95.0));
    house.over(tag("Stone cap", Look::Cap, Stage::Stones, 0), cap, top, top + 40.0)
}

/// Stones of different sizes on a bed. `wanted` tells from the place and the height of a stone's lower corners whether
/// it is laid; `cuts` are half planes a u + b z + c >= 0 that every stone is cut to.
pub fn wall_of_stones(
    house: &mut House,
    side: &Side,
    (from, to): (f64, f64),
    (low, high): (f64, f64),
    bed: f64,
    wanted: impl Fn(f64, f64) -> bool,
    cuts: &[(f64, f64, f64)],
) -> Result<()> {
    let mut chance = Chance((from * 7.0 + side.at.0 * 3.0 + side.at.1 + 90_000.0) as u64);
    let mut z = low;
    while z < high - 60.0 {
        let mut height = chance.between(120.0, 210.0);
        if high - z - height < 90.0 {
            height = high - z;
        }
        let mut u = from;
        while u < to - 1.0 {
            let mut width = chance.between(190.0, 460.0);
            if to - u - width < 140.0 {
                width = to - u;
            }
            let thick = bed + chance.between(38.0, 62.0);
            if wanted(u + width / 2.0, z + height / 2.0) {
                let mut face = vec![
                    (u + 5.0, z + 5.0),
                    (u + width - 5.0, z + 5.0),
                    (u + width - 5.0, z + height - 5.0),
                    (u + 5.0, z + height - 5.0),
                ];
                for cut in cuts {
                    face = keep(&face, *cut);
                }
                if face.len() > 2 && crate::kit::size(&face) > 2_000.0 {
                    stone(house, side, &face, (bed, thick))?;
                }
            }
            u += width;
        }
        z += height;
    }
    Ok(())
}

/// One stone: its face, as places along a side and heights, between two distances from the side.
fn stone(house: &mut House, side: &Side, face: &[(f64, f64)], (near, far): (f64, f64)) -> Result<()> {
    let tag = tag("Stone", Look::Stone, Stage::Stones, 0);
    let (p, q) = (side.point(0.0, near), side.point(0.0, far));
    if side.is_level() {
        let outline: Vec<_> = face.iter().map(|(u, z)| (side.at.0 + side.along.0 * u, *z)).collect();
        house.prism(tag, Axis::Y, &outline, p.1.min(q.1), p.1.max(q.1))
    } else {
        let outline: Vec<_> = face.iter().map(|(u, z)| (side.at.1 + side.along.1 * u, *z)).collect();
        house.prism(tag, Axis::X, &outline, p.0.min(q.0), p.0.max(q.0))
    }
}

/// What stands against the walls without a baseboard behind it: west, south, east, north.
const BUILT_IN: [[f64; 4]; 13] = [
    CHIMNEY,
    // The kitchen, west and back
    [4_549.0, 4_420.0, 5_200.0, 7_860.0],
    [4_549.0, 7_200.0, 7_622.0, 7_860.0],
    // The books
    [4_549.0, 420.0, 4_862.0, 2_620.0],
    // Bath 2: tub and vanity
    [140.0, 2_699.0, 914.0, 4_301.0],
    [1_400.0, 4_300.0, 2_600.0, 4_905.5],
    // The primary bath: vanity and shower
    [11_644.5, 1_200.0, 12_300.0, 2_840.0],
    [12_919.0, 2_519.0, 13_860.0, 3_800.5],
    // The laundry: sink, bench
    [1_010.0, 7_200.0, 2_110.0, 7_860.0],
    [4_060.0, 5_400.0, 4_460.0, 6_900.0],
    // The closets
    [140.0, 2_077.0, 2_900.0, 2_410.5],
    [9_614.5, 179.0, 9_988.0, 2_941.0],
    [11_182.0, 179.0, 11_555.5, 3_681.0],
];

/// The boards at the foot of the walls inside.
pub fn baseboards(house: &mut House) -> Result<()> {
    for room in ROOMS {
        let reach = (-BOARD - 14.0, -BOARD);
        for layer in layers(room.corners, reach) {
            let mut holes = holes(&layer.side, 62.0);
            holes.retain(|hole| hole.2 < 0.0);
            let side = &layer.side;
            let place = |x: f64, y: f64| {
                let (x, y) = (x - side.at.0, y - side.at.1);
                (x * side.along.0 + y * side.along.1, x * side.out.0 + y * side.out.1)
            };
            for [west, south, east, north] in BUILT_IN {
                let (a, b) = (place(west, south), place(east, north));
                if a.1.max(b.1) > reach.0 + 0.1 && a.1.min(b.1) < reach.1 - 0.1 {
                    holes.push((a.0.min(b.0), a.0.max(b.0), f64::MIN, f64::MAX));
                }
            }
            for (a, b, low, high) in cover(layer.along, (15.0, 115.0), &holes, 9_000.0) {
                let plan: Plan = layer.side.area((a, b), reach);
                house.over(tag("Baseboard", Look::White, Stage::Openings, 90), plan, low, high)?;
            }
        }
    }
    Ok(())
}

/// The outline of the studs, moved outward: for whoever needs the edge of the house.
pub fn edge(by: f64) -> Vec<(f64, f64)> {
    offset(&OUTLINE, by)
}

/// The east side of the wing, where the porch begins.
pub const PORCH_WEST: f64 = WING + SIDING;
