// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The kitchen: two rows of cabinets in the corner of the great room, an island, and the appliances.

use crate::kit::{House, Side, Stage, Tag, raise, rounded, straight, tag};
use crate::looks::Look;
use echoes_kernel::{Result, Vec3, cut};

/// The heights of the counter: the cabinets end at the first, the stone at the second.
const TOP: (f64, f64) = (870.0, 900.0);
/// How deep a cabinet is without its doors, and the thickness of those.
const DEEP: f64 = 580.0;
const FRONT: f64 = 19.0;
/// The top of the floor.
const FLOOR: f64 = 12.0;

/// The west side of the kitchen, from the refrigerator to the corner.
const WEST: Side = Side { at: (4_561.5, 4_440.0), along: (0.0, 1.0), out: (1.0, 0.0) };
/// The back side, from the corner to the glass doors.
const BACK: Side = Side { at: (4_561.5, 7_847.5), along: (1.0, 0.0), out: (0.0, -1.0) };

fn of(name: &'static str, look: Look) -> Tag {
    tag(name, look, Stage::Fixtures, 1)
}

/// Doors or drawers before a cabinet, with their handles: as many columns and rows, in even sizes.
fn fronts(
    house: &mut House,
    side: &Side,
    (from, to): (f64, f64),
    depth: f64,
    (low, high): (f64, f64),
    (columns, rows): (u32, u32),
) -> Result<()> {
    let (wide, tall) = ((to - from) / f64::from(columns), (high - low) / f64::from(rows));
    for i in 0..columns {
        for j in 0..rows {
            let (a, z) = (from + wide * f64::from(i), low + tall * f64::from(j));
            let face = side.area((a + 2.0, a + wide - 2.0), (depth, depth + FRONT));
            house.over(of("Cabinet front", Look::Cabinet), face, z + 2.0, z + tall - 2.0)?;
            let grip = (depth + FRONT, depth + FRONT + 22.0);
            let handle = of("Handle", Look::Brass);
            if rows > 1 {
                let middle = a + wide / 2.0;
                house.over(
                    handle,
                    side.area((middle - 80.0, middle + 80.0), grip),
                    z + tall - 50.0,
                    z + tall - 38.0,
                )?;
            } else {
                let place = if columns == 2 && i == 0 { a + wide - 45.0 } else { a + 33.0 };
                let from = if low > 1_000.0 { low + 50.0 } else { high - 210.0 };
                house.over(handle, side.area((place, place + 12.0), grip), from, from + 160.0)?;
            }
        }
    }
    Ok(())
}

/// A cabinet that stands on the floor.
pub fn cabinet(house: &mut House, side: &Side, u: (f64, f64), parts: (u32, u32), top: f64) -> Result<()> {
    house.over(of("Plinth", Look::Black), side.area(u, (0.0, DEEP - 60.0)), FLOOR, 100.0)?;
    house.over(of("Cabinet", Look::Cabinet), side.area(u, (0.0, DEEP)), 100.0, top)?;
    if parts.0 > 0 {
        fronts(house, side, u, DEEP, (100.0, TOP.0 - 6.0), parts)?;
    }
    Ok(())
}

fn upper(house: &mut House, side: &Side, u: (f64, f64), columns: u32) -> Result<()> {
    house.over(of("Wall cabinet", Look::Cabinet), side.area(u, (0.0, 320.0)), 1_450.0, 2_250.0)?;
    fronts(house, side, u, 320.0, (1_450.0, 2_250.0), (columns, 1))
}

/// Everything in the kitchen.
pub fn build(house: &mut House) -> Result<()> {
    refrigerator(house)?;
    cabinet(house, &WEST, (930.0, 1_420.0), (1, 3), TOP.0)?;
    range(house, (1_424.0, 2_176.0))?;
    cabinet(house, &WEST, (2_180.0, 2_780.0), (1, 1), TOP.0)?;
    upper(house, &WEST, (930.0, 1_420.0), 1)?;
    upper(house, &WEST, (2_180.0, 3_060.0), 2)?;

    // The corner, then towards the glass doors
    cabinet(house, &BACK, (0.0, 620.0), (0, 0), TOP.0)?;
    cabinet(house, &BACK, (620.0, 1_236.0), (1, 3), TOP.0)?;
    cabinet(house, &BACK, (1_236.0, 2_140.0), (2, 1), 640.0)?;
    dishwasher(house, (2_144.0, 2_736.0))?;
    cabinet(house, &BACK, (2_740.0, 3_040.0), (1, 1), TOP.0)?;
    house.over(of("Side panel", Look::Cabinet), BACK.area((3_040.0, 3_060.0), (0.0, DEEP + FRONT)), FLOOR, TOP.0)?;
    upper(house, &BACK, (330.0, 940.0), 1)?;
    upper(house, &BACK, (2_430.0, 3_040.0), 1)?;
    counter(house)?;
    island(house)
}

fn refrigerator(house: &mut House) -> Result<()> {
    let steel = |name| of(name, Look::Stainless);
    house.over(steel("Refrigerator"), WEST.area((4.0, 904.0), (20.0, 680.0)), 30.0, 1_800.0)?;
    house.over(of("Plinth", Look::Black), WEST.area((4.0, 904.0), (20.0, 640.0)), FLOOR, 30.0)?;
    for (a, b, low, high) in [(4.0, 453.0, 720.0, 1_800.0), (455.0, 904.0, 720.0, 1_800.0), (4.0, 904.0, 34.0, 716.0)] {
        house.over(steel("Refrigerator door"), WEST.area((a, b), (682.0, 742.0)), low, high)?;
    }
    for (a, b, low, high) in
        [(415.0, 433.0, 900.0, 1_500.0), (475.0, 493.0, 900.0, 1_500.0), (200.0, 708.0, 640.0, 658.0)]
    {
        house.over(steel("Handle"), WEST.area((a, b), (742.0, 775.0)), low, high)?;
    }
    house.over(of("Side panel", Look::Cabinet), WEST.area((908.0, 928.0), (0.0, 700.0)), FLOOR, 2_250.0)?;
    house.over(of("Side panel", Look::Cabinet), WEST.area((-20.0, 0.0), (0.0, 700.0)), FLOOR, 2_250.0)?;
    house.over(of("Wall cabinet", Look::Cabinet), WEST.area((0.0, 908.0), (0.0, 580.0)), 1_830.0, 2_250.0)?;
    fronts(house, &WEST, (0.0, 908.0), 580.0, (1_830.0, 2_250.0), (2, 1))
}

fn range(house: &mut House, (a, b): (f64, f64)) -> Result<()> {
    let steel = |name| of(name, Look::Stainless);
    house.over(steel("Range"), WEST.area((a, b), (0.0, 600.0)), 90.0, 895.0)?;
    house.over(of("Plinth", Look::Black), WEST.area((a, b), (0.0, 540.0)), FLOOR, 90.0)?;
    house.over(of("Oven door", Look::Black), WEST.area((a + 10.0, b - 10.0), (600.0, 622.0)), 140.0, 740.0)?;
    house.over(steel("Handle"), WEST.area((a + 60.0, b - 60.0), (622.0, 652.0)), 690.0, 708.0)?;
    house.over(of("Cooktop", Look::Black), WEST.area((a + 10.0, b - 10.0), (30.0, 580.0)), 895.0, 905.0)?;
    for (u, n) in [(0.27, 180.0), (0.73, 180.0), (0.27, 430.0), (0.73, 430.0)] {
        let u = a + (b - a) * u;
        house.rod(steel("Burner"), WEST.over(u, n, 905.0), WEST.over(u, n, 922.0), (85.0, 70.0))?;
    }
    for i in 0..5 {
        let u = a + 110.0 + 133.0 * f64::from(i);
        house.rod(of("Knob", Look::Brass), WEST.over(u, 600.0, 815.0), WEST.over(u, 632.0, 815.0), (22.0, 18.0))?;
    }
    // The hood: a slanted case and a shaft up to the ceiling
    let hood = |z: f64, by: f64| {
        let (low, high) = WEST.area((a - 2.0 + by, b + 2.0 - by), (0.0, 480.0 - by));
        [(low.0, low.1, z), (high.0, low.1, z), (high.0, high.1, z), (low.0, high.1, z)]
            .map(|(x, y, z)| Vec3::new(x, y, z))
    };
    let points = [hood(1_620.0, 0.0), hood(1_660.0, 0.0)].concat();
    let faces = |n: usize| {
        let mut all: Vec<Vec<usize>> = vec![(0..n).rev().collect(), (n..2 * n).collect()];
        all.extend((0..n).map(|i| vec![i, (i + 1) % n, n + (i + 1) % n, n + i]));
        all
    };
    house.facets(of("Hood", Look::Cabinet), &points, &faces(4))?;
    let points = [hood(1_660.0, 0.0), hood(2_050.0, 190.0)].concat();
    house.facets(of("Hood", Look::Cabinet), &points, &faces(4))?;
    house.over(of("Hood shaft", Look::Cabinet), WEST.area((a + 190.0, b - 190.0), (0.0, 285.0)), 2_050.0, 2_887.0)
}

fn dishwasher(house: &mut House, u: (f64, f64)) -> Result<()> {
    house.over(of("Dishwasher", Look::Stainless), BACK.area(u, (0.0, 560.0)), 100.0, TOP.0 - 4.0)?;
    house.over(of("Plinth", Look::Black), BACK.area(u, (0.0, 520.0)), FLOOR, 100.0)?;
    house.over(of("Dishwasher door", Look::Stainless), BACK.area(u, (560.0, 599.0)), 102.0, TOP.0 - 8.0)?;
    let grip = BACK.area((u.0 + 60.0, u.1 - 60.0), (599.0, 628.0));
    house.over(of("Handle", Look::Stainless), grip, 790.0, 806.0)
}

/// The stone on the cabinets with the sink in it, and the tiles behind.
fn counter(house: &mut House) -> Result<()> {
    let edge = DEEP + FRONT + 22.0;
    let stone = of("Counter", Look::Quartz);
    house.over(stone, WEST.area((930.0, 1_422.0), (0.0, edge)), TOP.0, TOP.1)?;
    house.over(stone, WEST.area((2_178.0, 3_407.5), (0.0, edge)), TOP.0, TOP.1)?;
    let (from, to) = (edge, 3_074.0);
    let sink = 1_688.0;
    let middle = BACK.over((from + to) / 2.0, edge / 2.0, (TOP.0 + TOP.1) / 2.0);
    house.made(stone, "counter with the sink", middle, |shapes| {
        let (w, d, u) = ((to - from) / 2.0, edge / 2.0, sink - (from + to) / 2.0);
        let outer = straight(&[(-w, -d), (w, -d), (w, d), (-w, d)])?;
        // The wall is at larger y
        let hole = rounded((u - 370.0, d - 520.0), (u + 370.0, d - 120.0), 40.0, true)?;
        raise(shapes, &[outer, hole], (TOP.0 - TOP.1) / 2.0, (TOP.1 - TOP.0) / 2.0)
    })?;
    basin(house, BACK.over(sink, 320.0, TOP.0 - 110.0), (780.0, 440.0, 220.0), Look::Stainless, 1)?;
    faucet(house, &BACK, sink, 70.0, TOP.1, 1)?;

    let tile = of("Wall tiles", Look::Tile);
    house.over(tile, WEST.area((930.0, 1_420.0), (0.0, 9.0)), TOP.1, 1_450.0)?;
    house.over(tile, WEST.area((1_422.0, 2_178.0), (0.0, 9.0)), 924.0, 1_620.0)?;
    house.over(tile, WEST.area((2_180.0, 3_398.5), (0.0, 9.0)), TOP.1, 1_450.0)?;
    house.over(tile, BACK.area((0.0, 960.0), (0.0, 9.0)), TOP.1, 1_450.0)?;
    house.over(tile, BACK.area((960.0, 2_410.0), (0.0, 9.0)), TOP.1, 1_080.0)?;
    house.over(tile, BACK.area((2_410.0, 3_040.0), (0.0, 9.0)), TOP.1, 1_450.0)
}

/// An open bowl with round corners, by its middle and its outer size: a block from which the kernel takes the inside.
pub fn basin(house: &mut House, at: Vec3, (x, y, z): (f64, f64, f64), look: Look, group: u32) -> Result<()> {
    let key = format!("basin {x} {y} {z}");
    house.made(tag("Basin", look, Stage::Fixtures, group), &key, at, |shapes| {
        let (x, y, z) = (x / 2.0, y / 2.0, z / 2.0);
        let outer = raise(shapes, &[rounded((-x, -y), (x, y), 45.0, false)?], -z, z)?;
        let inner =
            raise(shapes, &[rounded((18.0 - x, 18.0 - y), (x - 18.0, y - 18.0), 30.0, false)?], 18.0 - z, z + 5.0)?;
        cut(shapes, &outer, &[&inner])
    })
}

/// A faucet that stands before a wall and reaches over a basin.
pub fn faucet(house: &mut House, side: &Side, u: f64, n: f64, z: f64, group: u32) -> Result<()> {
    let of = tag("Faucet", Look::Brass, Stage::Fixtures, group);
    let path = [(n, 0.0), (n, 300.0), (n + 180.0, 300.0), (n + 180.0, 230.0)];
    house.pipe(of, &path.map(|(n, up)| side.over(u, n, z + up)), 26.0)?;
    house.rod(of, side.over(u + 75.0, n, z), side.over(u + 75.0, n, z + 65.0), (15.0, 13.0))
}

fn island(house: &mut House) -> Result<()> {
    let (low, high) = ((5_950.0, 5_560.0), (7_450.0, 6_160.0));
    let north = Side { at: (low.0, low.1), along: (1.0, 0.0), out: (0.0, 1.0) };
    let wide = high.0 - low.0;
    for i in 0..3 {
        let u = (wide * f64::from(i) / 3.0, wide * f64::from(i + 1) / 3.0);
        cabinet(house, &north, u, if i == 1 { (2, 1) } else { (1, 3) }, TOP.0)?;
    }
    let mut panel = |a: (f64, f64), b: (f64, f64)| house.over(of("Side panel", Look::Walnut), (a, b), FLOOR, TOP.0);
    panel((low.0, low.1 - 20.0), (high.0, low.1))?;
    panel((low.0 - 20.0, low.1 - 20.0), (low.0, high.1))?;
    panel((high.0, low.1 - 20.0), (high.0 + 20.0, high.1))?;
    let stone = ((low.0 - 45.0, low.1 - 330.0), (high.0 + 45.0, high.1 + 30.0));
    house.soft(
        of("Counter", Look::Quartz),
        (stone.0.0, stone.0.1, TOP.0),
        (stone.1.0, stone.1.1, TOP.1 + 10.0),
        6.0,
    )?;
    for x in [6_300.0, 6_700.0, 7_100.0] {
        stool(house, (x, 5_060.0))?;
        hanging_lamp(house, (x, 5_720.0), 1_750.0)?;
    }
    Ok(())
}

fn stool(house: &mut House, (x, y): (f64, f64)) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Furniture, 2);
    house.rod(of("Stool seat", Look::Walnut), Vec3::new(x, y, 640.0), Vec3::new(x, y, 675.0), (170.0, 170.0))?;
    for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let (low, high) =
            (Vec3::new(x + 165.0 * dx, y + 165.0 * dy, 20.0), Vec3::new(x + 95.0 * dx, y + 95.0 * dy, 632.0));
        house.rod(of("Stool leg", Look::Black), low, high, (9.0, 9.0))?;
    }
    Ok(())
}

/// A lamp that hangs from the ceiling, by the height of the lower edge of its shade.
pub fn hanging_lamp(house: &mut House, (x, y): (f64, f64), z: f64) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Furniture, 3);
    let at = |z: f64| Vec3::new(x, y, z);
    house.rod(of("Lamp rose", Look::Black), at(2_867.0), at(2_887.0), (55.0, 55.0))?;
    house.rod(of("Lamp cable", Look::Black), at(z + 200.0), at(2_867.0), (4.0, 4.0))?;
    house.rod(of("Lamp shade", Look::Black), at(z + 45.0), at(z + 200.0), (120.0, 28.0))?;
    house.rod(of("Lamp", Look::Lamp), at(z + 12.0), at(z + 45.0), (95.0, 105.0))
}
