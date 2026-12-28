// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The two baths and the laundry.

use crate::kit::{House, Side, Stage, Tag, raise, round, rounded, tag};
use crate::kitchen::{basin, cabinet, faucet};
use crate::looks::Look;
use echoes_kernel::{Result, Vec3, cut, join};

const FLOOR: f64 = 12.0;

/// Both baths and the laundry.
pub fn build(house: &mut House) -> Result<()> {
    // Bath 2
    alcove(house)?;
    toilet(house, &Side { at: (1_500.0, 2_512.0), along: (1.0, 0.0), out: (0.0, 1.0) }, 2)?;
    vanity(house, &Side { at: (1_400.0, 4_893.0), along: (1.0, 0.0), out: (0.0, -1.0) }, 1_200.0, 1, 2)?;
    // The primary bath
    tub(house, Vec3::new(12_750.0, 720.0, FLOOR), 3)?;
    toilet(house, &Side { at: (13_847.5, 1_900.0), along: (0.0, 1.0), out: (-1.0, 0.0) }, 3)?;
    vanity(house, &Side { at: (11_657.0, 1_200.0), along: (0.0, 1.0), out: (1.0, 0.0) }, 1_640.0, 2, 3)?;
    shower(house)?;
    laundry(house)
}

fn of(name: &'static str, look: Look, group: u32) -> Tag {
    tag(name, look, Stage::Fixtures, group)
}

/// The tub in the corner of bath 2 with tiles above it and a glass screen.
fn alcove(house: &mut House) -> Result<()> {
    let (x, y) = ((153.0, 913.0), (2_700.0, 4_300.0));
    let middle = Vec3::new((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0, FLOOR + 270.0);
    house.made(of("Bath tub", Look::Ceramic, 2), "tub in the alcove", middle, |shapes| {
        let (w, d) = ((x.1 - x.0) / 2.0, (y.1 - y.0) / 2.0);
        let outer = raise(shapes, &[rounded((-w, -d), (w, d), 20.0, false)?], -270.0, 270.0)?;
        let inner =
            raise(shapes, &[rounded((70.0 - w, 80.0 - d), (w - 70.0, d - 80.0), 120.0, false)?], -190.0, 280.0)?;
        let inner = round(shapes, &inner, 60.0, |p| p.z < -189.0)?;
        cut(shapes, &outer, &[&inner])
    })?;
    let wall = Side { at: (152.5, 2_700.0), along: (0.0, 1.0), out: (1.0, 0.0) };
    let tile = of("Wall tiles", Look::Tile, 2);
    house.over(tile, wall.area((0.0, 530.0), (0.0, 9.0)), 555.0, 2_250.0)?;
    house.over(tile, wall.area((530.0, 1_470.0), (0.0, 9.0)), 555.0, 1_420.0)?;
    house.over(tile, wall.area((1_470.0, 1_600.0), (0.0, 9.0)), 555.0, 2_250.0)?;
    house.over(of("Glass screen", Look::Glass, 2), ((897.0, 2_720.0), (905.0, 3_500.0)), 555.0, 2_050.0)?;
    let end = Side { at: (520.0, 2_640.0), along: (1.0, 0.0), out: (0.0, 1.0) };
    faucet(house, &end, 0.0, 85.0, 552.0, 2)
}

/// A tub that stands free, by the middle of its foot.
fn tub(house: &mut House, foot: Vec3, group: u32) -> Result<()> {
    let middle = foot + Vec3::Z * 290.0;
    house.made(of("Bath tub", Look::Ceramic, group), "free tub", middle, |shapes| {
        let outer = raise(shapes, &[rounded((-850.0, -390.0), (850.0, 390.0), 380.0, false)?], -290.0, 290.0)?;
        let outer = round(shapes, &outer, 70.0, |p| p.z < -289.0)?;
        let inner = raise(shapes, &[rounded((-795.0, -335.0), (795.0, 335.0), 325.0, false)?], -210.0, 300.0)?;
        let inner = round(shapes, &inner, 90.0, |p| p.z < -209.0)?;
        cut(shapes, &outer, &[&inner])
    })?;
    let brass = of("Tub filler", Look::Brass, group);
    let at = |x: f64, y: f64, z: f64| foot + Vec3::new(x, y, z);
    house.pipe(brass, &[at(0.0, 480.0, 0.0), at(0.0, 480.0, 900.0), at(0.0, 250.0, 900.0), at(0.0, 250.0, 820.0)], 30.0)
}

/// A toilet at a wall; the side begins at its middle.
fn toilet(house: &mut House, wall: &Side, group: u32) -> Result<()> {
    let white = |name| of(name, Look::Ceramic, group);
    house.over(white("Cistern"), wall.area((-190.0, 190.0), (10.0, 175.0)), 400.0, 760.0)?;
    house.over(white("Cistern lid"), wall.area((-197.0, 197.0), (4.0, 182.0)), 760.0, 785.0)?;
    let level = wall.is_level();
    let (sx, sy) = wall.out;
    let place = |u: f64, n: f64| if level { (u, n * sy) } else { (n * sx, u) };
    let area = move |a: (f64, f64), b: (f64, f64)| {
        let (p, q) = (place(a.0, a.1), place(b.0, b.1));
        ((p.0.min(q.0), p.1.min(q.1)), (p.0.max(q.0), p.1.max(q.1)))
    };
    let key = format!("toilet {level} {sx} {sy}");
    house.made(white("Toilet"), &key, wall.over(0.0, 400.0, FLOOR + 194.0), |shapes| {
        let mut part = |a, b, radius, z: (f64, f64)| {
            let (low, high) = area(a, b);
            raise(shapes, &[rounded(low, high, radius, false)?], z.0, z.1)
        };
        let foot = part((-110.0, -382.0), (110.0, 200.0), 90.0, (-194.0, 60.0))?;
        let bowl = part((-185.0, -382.0), (185.0, 300.0), 170.0, (60.0, 194.0))?;
        let hollow = part((-130.0, -130.0), (130.0, 245.0), 125.0, (0.0, 200.0))?;
        let whole = join(shapes, &[&foot, &bowl])?;
        cut(shapes, &whole, &[&hollow])
    })?;
    let key = format!("toilet lid {level} {sx} {sy}");
    house.made(white("Toilet lid"), &key, wall.over(0.0, 400.0, FLOOR + 194.0 + 206.0), |shapes| {
        let (low, high) = area((-185.0, -190.0), (185.0, 300.0));
        let lid = raise(shapes, &[rounded(low, high, 160.0, false)?], -11.0, 14.0)?;
        round(shapes, &lid, 8.0, |p| p.z > 13.0)
    })
}

/// A cabinet with basins, a mirror and a lamp above each.
fn vanity(house: &mut House, wall: &Side, long: f64, basins: u32, group: u32) -> Result<()> {
    let shallow = Side { at: wall.at, ..*wall };
    let step = long / f64::from(basins);
    for i in 0..basins {
        let u = (step * f64::from(i), step * f64::from(i + 1));
        cabinet(house, &shallow, u, (2, 1), 700.0)?;
        let middle = (u.0 + u.1) / 2.0;
        let bowl = wall.over(middle, 320.0, 900.0 + 65.0);
        let size = if wall.is_level() { (480.0, 360.0, 130.0) } else { (360.0, 480.0, 130.0) };
        basin(house, bowl, size, Look::Ceramic, group)?;
        faucet(house, wall, middle, 70.0, 900.0, group)?;
        let mirror = wall.area((middle - 300.0, middle + 300.0), (0.0, 22.0));
        house.over(of("Mirror", Look::Mirror, group), mirror, 1_250.0, 2_100.0)?;
        house.over(
            of("Lamp arm", Look::Brass, group),
            wall.area((middle - 20.0, middle + 20.0), (0.0, 60.0)),
            2_170.0,
            2_200.0,
        )?;
        house.over(
            of("Lamp", Look::Lamp, group),
            wall.area((middle - 220.0, middle + 220.0), (60.0, 110.0)),
            2_160.0,
            2_210.0,
        )?;
    }
    house.over(of("Counter", Look::Quartz, group), wall.area((-12.0, long + 12.0), (0.0, 625.0)), 870.0, 900.0)
}

fn shower(house: &mut House) -> Result<()> {
    let (low, high) = ((12_920.0, 2_520.0), (13_847.5, 3_788.0));
    let group = 3;
    house.block(of("Shower tray", Look::Ceramic, group), (low.0, low.1, FLOOR), (high.0, high.1, 60.0))?;
    let glass = of("Shower glass", Look::Glass, group);
    house.block(glass, (low.0 + 20.0, low.1 + 20.0, 60.0), (low.0 + 28.0, high.1, 2_100.0))?;
    house.block(glass, (low.0 + 28.0, low.1 + 20.0, 60.0), (high.0, low.1 + 28.0, 2_100.0))?;
    let tile = of("Wall tiles", Look::Tile, group);
    house.block(tile, (high.0 - 9.0, low.1 + 28.0, 60.0), (high.0, high.1, 2_400.0))?;
    house.block(tile, (low.0 + 28.0, high.1 - 9.0, 60.0), (high.0 - 9.0, high.1, 2_400.0))?;
    let at = |x: f64, z: f64| Vec3::new(x, 3_200.0, z);
    let wall = high.0 - 9.0;
    let brass = of("Shower head", Look::Brass, group);
    house.pipe(brass, &[at(wall, 2_150.0), at(wall - 420.0, 2_150.0), at(wall - 420.0, 2_080.0)], 24.0)?;
    house.rod(brass, at(wall - 420.0, 2_065.0), at(wall - 420.0, 2_080.0), (130.0, 130.0))
}

fn laundry(house: &mut House) -> Result<()> {
    let group = 4;
    let west = Side { at: (153.0, 5_900.0), along: (0.0, 1.0), out: (1.0, 0.0) };
    for i in 0..2 {
        let u = 640.0 * f64::from(i);
        house.over(of("Washer", Look::White, group), west.area((u, u + 610.0), (30.0, 680.0)), FLOOR, 860.0)?;
        let door = |n: f64| west.over(u + 305.0, n, 440.0);
        house.rod(of("Washer door", Look::Stainless, group), door(680.0), door(700.0), (215.0, 215.0))?;
        house.rod(of("Washer window", Look::Black, group), door(700.0), door(712.0), (165.0, 150.0))?;
        house.over(
            of("Washer panel", Look::Black, group),
            west.area((u + 330.0, u + 580.0), (680.0, 684.0)),
            770.0,
            830.0,
        )?;
    }
    house.over(of("Shelf", Look::Oak, group), west.area((-20.0, 1_290.0), (0.0, 700.0)), 865.0, 895.0)?;
    house.over(
        of("Wall cabinet", Look::Cabinet, group),
        west.area((-20.0, 1_290.0), (0.0, 320.0)),
        1_450.0,
        2_250.0,
    )?;
    let tank = |z: f64| Vec3::new(480.0, 5_350.0, z);
    house.rod(of("Water heater", Look::White, group), tank(FLOOR), tank(1_560.0), (270.0, 270.0))?;
    house.rod(of("Water heater lid", Look::Stainless, group), tank(1_560.0), tank(1_590.0), (255.0, 230.0))?;

    let back = Side { at: (1_010.0, 7_847.5), along: (1.0, 0.0), out: (0.0, -1.0) };
    cabinet(house, &back, (0.0, 1_100.0), (2, 1), 640.0)?;
    let stone = back.over(550.0, 310.0, 885.0);
    house.made(of("Counter", Look::Quartz, group), "counter of the laundry", stone, |shapes| {
        let outer = rounded((-560.0, -310.0), (560.0, 310.0), 5.0, false)?;
        let hole = rounded((-290.0, -200.0), (290.0, 200.0), 40.0, true)?;
        raise(shapes, &[outer, hole], -15.0, 15.0)
    })?;
    basin(house, back.over(550.0, 310.0, 760.0), (620.0, 440.0, 220.0), Look::Ceramic, group)?;
    faucet(house, &back, 550.0, 76.0, 900.0, group)?;

    // The bench with hooks beside the back door
    let east = Side { at: (4_447.0, 5_400.0), along: (0.0, 1.0), out: (-1.0, 0.0) };
    let wood = |name| tag(name, Look::Oak, Stage::Furniture, 9);
    house.over(wood("Bench"), east.area((0.0, 1_500.0), (0.0, 380.0)), 430.0, 470.0)?;
    for u in [0.0, 740.0, 1_460.0] {
        house.over(wood("Bench side"), east.area((u, u + 40.0), (0.0, 370.0)), FLOOR, 430.0)?;
    }
    house.over(wood("Hook board"), east.area((0.0, 1_500.0), (0.0, 22.0)), 1_600.0, 1_740.0)?;
    for i in 0..6 {
        let u = 125.0 + 250.0 * f64::from(i);
        let hook = tag("Hook", Look::Black, Stage::Furniture, 9);
        house.rod(hook, east.over(u, 26.0, 1_650.0), east.over(u, 85.0, 1_675.0), (8.0, 11.0))?;
    }
    Ok(())
}
