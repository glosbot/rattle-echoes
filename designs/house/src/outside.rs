// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The porch, the ground with its paths, and the plants.

use crate::kit::{Axis, House, Plan, Stage, raise, straight, tag};
use crate::looks::Look;
use crate::plan::{DEPTH, GROUND, LENGTH, OUT, OUTLINE, PORCH, WING};
use crate::roof::porch as porch_roof;
use crate::skin::SIDING;
use echoes_kernel::{Result, Vec3};

/// The lawn: west, south, east, north.
const LAWN: [f64; 4] = [-6_000.0, -8_500.0, 20_000.0, 13_500.0];
/// The path to the front door, from west to east.
const PATH: (f64, f64) = (5_700.0, 7_050.0);
/// The path from there to the parking place, from south to north.
const CROSS: (f64, f64) = (-4_250.0, -3_200.0);
/// The parking place.
const PARKING: Plan = ((10_600.0, -8_500.0), (13_600.0, -1_800.0));
/// The front edge of the porch, and its east end.
const EDGE: f64 = -OUT - 100.0;
const END: f64 = 9_600.0;
/// How far the porch roof's underside is below its upper side.
const RAFTER: f64 = 150.0;

/// The porch with its posts and its ceiling.
pub fn porch(house: &mut House) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Porch, 0);
    // The corner board of the wing and its stones stand between it and the porch
    let wall = WING + SIDING + 2.0;
    let west = WING + SIDING + 10.0;
    house.block(of("Porch base", Look::Concrete), (west, EDGE + 40.0, -400.0), (END, -13.0, PORCH - 28.0))?;
    let count = ((END - west) / 145.0).round();
    for i in 0..count as u32 {
        let x = |i: u32| west + (END - west) * f64::from(i) / count;
        let board = of("Porch board", Look::Cedar);
        house.block(board, (x(i), EDGE, PORCH - 26.0), (x(i + 1) - 4.0, -SIDING - 2.0, PORCH))?;
    }
    house.block(of("Porch edge", Look::Cedar), (west, EDGE - 28.0, -145.0), (END, EDGE, PORCH - 27.0))?;
    house.block(of("Step", Look::Paver), (PATH.0, EDGE - 390.0, -200.0), (PATH.1, EDGE - 30.0, -85.0))?;

    let under = |y: f64| porch_roof().at((0.0, y)) - RAFTER;
    let line = -1_500.0;
    for x in [4_860.0, 7_400.0, 9_390.0] {
        let square = |by: f64| ((x - by, line - by), (x + by, line + by));
        house.over(of("Pillar", Look::Stone), square(165.0), PORCH, 780.0)?;
        house.over(of("Pillar cap", Look::Cap), square(190.0), 780.0, 825.0)?;
        house.over(of("Post", Look::Cedar), square(95.0), 825.0, 2_500.0)?;
        house.over(of("Post head", Look::Cedar), square(125.0), 2_500.0, 2_530.0)?;
    }
    let (south, north) = (line - 70.0, line + 70.0);
    let beam = [(south, 2_530.0), (north, 2_530.0), (north, under(north)), (south, under(south))];
    house.prism(of("Porch beam", Look::Cedar), Axis::X, &beam, west + 20.0, END - 26.0)?;

    // Boards below the rafters, and what closes the gap above the walls
    let (from, to) = (north + 2.0, -SIDING - 2.0);
    let slope = porch_roof().up(-RAFTER);
    let count = ((to - from) / 140.0).round();
    for i in 0..count as u32 {
        let y = |i: u32| from + (to - from) * f64::from(i) / count;
        for (a, b) in [(west, 7_100.0), (7_102.0, END - 26.0)] {
            let outline = [(a, y(i)), (b, y(i)), (b, y(i + 1) - 3.0), (a, y(i + 1) - 3.0)];
            house.slab(of("Porch ceiling", Look::Cedar), &outline, slope.up(-14.0), slope)?;
        }
    }
    let white = of("Frieze", Look::White);
    house.block(white, (wall, -SIDING, 2_862.0), (END - 26.0, -14.0, under(-SIDING)))?;
    let gable = [(-1_160.0, 2_862.0), (-SIDING - 1.0, 2_862.0), (-SIDING - 1.0, under(-SIDING - 1.0) - 2.0)];
    house.prism(white, Axis::X, &gable, WING + 13.0, WING + SIDING)?;

    // Two lamps beside the front door
    for x in [5_640.0, 7_060.0] {
        let y = -SIDING;
        house.block(of("Lamp arm", Look::Black), (x - 40.0, y - 30.0, 1_830.0), (x + 40.0, y, 1_990.0))?;
        house.block(of("Lamp head", Look::Black), (x - 65.0, y - 160.0, 2_010.0), (x + 65.0, y - 30.0, 2_030.0))?;
        house.block(of("Lamp foot", Look::Black), (x - 65.0, y - 160.0, 1_790.0), (x + 65.0, y - 30.0, 1_805.0))?;
        house.block(of("Lamp", Look::Lamp), (x - 50.0, y - 145.0, 1_805.0), (x + 50.0, y - 45.0, 2_010.0))?;
    }
    house.block(of("Door mat", Look::Bark), (5_950.0, -720.0, PORCH), (6_800.0, -220.0, PORCH + 12.0))
}

/// Soil, lawn, paths, terrace and parking place.
pub fn ground(house: &mut House) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Ground, 0);
    let [west, south, east, north] = LAWN;
    let porch_end = END + 100.0;
    let house_hole =
        [OUTLINE[0], OUTLINE[5], OUTLINE[4], OUTLINE[3], (porch_end, 0.0), (porch_end, EDGE), (WING, EDGE), OUTLINE[1]];
    let flat = |house: &mut House, name, look, borders: &[&[(f64, f64)]], (low, high): (f64, f64)| {
        let middle = Vec3::new(0.0, 0.0, (low + high) / 2.0);
        let key = format!("{name} {}", borders[0].len());
        house.made(of(name, look), &key, middle, |shapes| {
            let borders = borders.iter().map(|border| straight(border)).collect::<Result<Vec<_>>>()?;
            raise(shapes, &borders, (low - high) / 2.0, (high - low) / 2.0)
        })
    };
    let top = GROUND - 50.0;
    let all = [(west, south), (east, south), (east, north), (west, north)];
    flat(house, "Soil", Look::Soil, &[&all, &house_hole], (-450.0, top))?;
    let terrace: Plan = ((7_000.0, DEPTH), (13_500.0, 10_860.0));
    let ((drive, _), (drive_end, drive_north)) = PARKING;
    let lawn = [
        (west, south),
        (PATH.0, south),
        (PATH.0, EDGE),
        (WING, EDGE),
        OUTLINE[1],
        OUTLINE[0],
        OUTLINE[5],
        terrace.0,
        (terrace.0.0, terrace.1.1),
        terrace.1,
        (terrace.1.0, terrace.0.1),
        OUTLINE[4],
        OUTLINE[3],
        (porch_end, 0.0),
        (porch_end, EDGE),
        (PATH.1, EDGE),
        (PATH.1, CROSS.1),
        (drive, CROSS.1),
        (drive, drive_north),
        (drive_end, drive_north),
        (drive_end, south),
        (east, south),
        (east, north),
        (west, north),
    ];
    flat(house, "Lawn", Look::Lawn, &[&lawn], (top, GROUND))?;
    let between = [(PATH.1, south), (drive, south), (drive, CROSS.0), (PATH.1, CROSS.0)];
    flat(house, "Lawn", Look::Lawn, &[&between], (top, GROUND))?;

    pavers(house, "Path", ((PATH.0, south), (PATH.1, EDGE - 400.0)), (2, 10))?;
    pavers(house, "Path", ((PATH.1, CROSS.0), (drive, CROSS.1)), (5, 2))?;
    pavers(house, "Parking place", PARKING, (3, 7))?;
    pavers(house, "Terrace", ((terrace.0.0, terrace.0.1 + 50.0), terrace.1), (8, 4))?;
    house.block(of("Step", Look::Paver), (3_000.0, DEPTH + 60.0, GROUND), (4_250.0, DEPTH + 900.0, -60.0))?;
    for (low, high) in
        [((200.0, -OUT - 900.0), (WING - 200.0, -OUT - 110.0)), ((porch_end + 100.0, -850.0), (LENGTH - 100.0, -110.0))]
    {
        house.over(of("Flower bed", Look::Soil), (low, high), GROUND, GROUND + 18.0)?;
    }
    garden(house)
}

fn pavers(house: &mut House, name: &'static str, (low, high): Plan, (columns, rows): (u32, u32)) -> Result<()> {
    let gap = 6.0;
    let x = |i: u32| low.0 + (high.0 - low.0) * f64::from(i) / f64::from(columns);
    let y = |i: u32| low.1 + (high.1 - low.1) * f64::from(i) / f64::from(rows);
    for i in 0..columns {
        for j in 0..rows {
            let plan = ((x(i) + gap, y(j) + gap), (x(i + 1) - gap, y(j + 1) - gap));
            house.over(tag(name, Look::Paver, Stage::Ground, 0), plan, GROUND - 50.0, GROUND + 6.0)?;
        }
    }
    Ok(())
}

/// A table with benches on the terrace.
fn garden(house: &mut House) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Ground, 1);
    let floor = GROUND + 6.0;
    let (x, y) = ((10_300.0, 12_300.0), 9_500.0);
    let mut table = |y: (f64, f64), z: f64, thick: f64, name| -> Result<()> {
        let wide = (y.1 - y.0) / ((y.1 - y.0) / 115.0).round();
        for i in 0..((y.1 - y.0) / wide).round() as u32 {
            let from = y.0 + wide * f64::from(i);
            house.block(of(name, Look::Cedar), (x.0, from, z - thick), (x.1, from + wide - 5.0, z))?;
        }
        for at in [x.0 + 200.0, x.1 - 290.0] {
            house.block(of("Leg", Look::Black), (at, y.0 + 20.0, floor), (at + 90.0, y.1 - 25.0, z - thick))?;
        }
        Ok(())
    };
    table((y - 450.0, y + 450.0), floor + 740.0, 40.0, "Garden table")?;
    table((y - 850.0, y - 500.0), floor + 450.0, 35.0, "Garden bench")?;
    table((y + 500.0, y + 850.0), floor + 450.0, 35.0, "Garden bench")
}

/// Trees and shrubs.
pub fn plants(house: &mut House) -> Result<()> {
    let mut group = 0;
    for (x, y, size, seed) in [
        (-3_300.0, -4_600.0, 1_750.0, 1),
        (17_400.0, -4_200.0, 1_550.0, 2),
        (-3_500.0, 5_200.0, 2_050.0, 3),
        (3_000.0, 11_600.0, 1_500.0, 4),
    ] {
        group += 1;
        let trunk = size * 1.15;
        let ground = GROUND + trunk;
        let of = |name, look| tag(name, look, Stage::Plants, group);
        let at = |z: f64| Vec3::new(x, y, z);
        house.rod(of("Trunk", Look::Bark), at(GROUND), at(ground), (size * 0.1, size * 0.065))?;
        blob(house, of("Crown", Look::Leaf), at(ground), size, 1.05, (2, seed))?;
    }
    for (x, y, size) in [(17_600.0, 8_800.0, 1_250.0), (-3_900.0, 11_300.0, 1_400.0), (15_900.0, 11_700.0, 1_000.0)] {
        group += 1;
        let of = |name, look| tag(name, look, Stage::Plants, group);
        let at = |z: f64| Vec3::new(x, y, z);
        let mut z = GROUND + size * 0.45;
        house.rod(of("Trunk", Look::Bark), at(GROUND), at(z), (size * 0.12, size * 0.12))?;
        for i in 0..4 {
            let part = f64::from(i);
            let (wide, tall) = (size * (1.0 - 0.21 * part), size * (0.95 - 0.08 * part));
            let next = if i == 3 { 0.0 } else { wide * 0.32 };
            skirt(house, of("Branches", Look::Leaf), at(z), (wide, next), tall)?;
            z += tall;
        }
    }
    let bed = GROUND + 18.0;
    let shrubs = [
        (650.0, -2_050.0, 330.0),
        (1_350.0, -2_120.0, 260.0),
        (2_000.0, -2_050.0, 290.0),
        (2_700.0, -2_130.0, 250.0),
        (3_330.0, -2_060.0, 270.0),
        (4_020.0, -2_080.0, 310.0),
        (10_180.0, -480.0, 300.0),
        (10_850.0, -440.0, 250.0),
        (11_480.0, -500.0, 310.0),
        (12_180.0, -450.0, 260.0),
        (12_820.0, -500.0, 300.0),
        (13_500.0, -470.0, 330.0),
    ];
    for (i, (x, y, size)) in shrubs.into_iter().enumerate() {
        group += 1;
        blob(
            house,
            tag("Shrub", Look::Leaf, Stage::Plants, group),
            Vec3::new(x, y, bed),
            size,
            0.9,
            (1, i as u32 % 3 + 5),
        )?;
    }
    for (x, y, size) in [
        (6_600.0, 8_500.0, 330.0),
        (13_950.0, 9_200.0, 380.0),
        (13_950.0, 10_300.0, 340.0),
        (14_700.0, 6_900.0, 350.0),
        (14_700.0, 2_600.0, 340.0),
    ] {
        group += 1;
        blob(
            house,
            tag("Shrub", Look::Leaf, Stage::Plants, group),
            Vec3::new(x, y, GROUND),
            size,
            0.9,
            (1, group % 3 + 5),
        )?;
    }
    Ok(())
}

/// A lump of leaves that stands on a point: a ball of triangles with bumps.
fn blob(
    house: &mut House,
    tag: crate::kit::Tag,
    foot: Vec3,
    size: f64,
    tall: f64,
    (fine, seed): (u32, u32),
) -> Result<()> {
    let golden = (1.0 + 5.0_f64.sqrt()) / 2.0;
    let mut points = Vec::new();
    for (a, b) in [(-1.0, golden), (1.0, golden), (-1.0, -golden), (1.0, -golden)] {
        points.extend([Vec3::new(a, b, 0.0), Vec3::new(0.0, a, b), Vec3::new(b, 0.0, a)]);
    }
    let edge = 2.0;
    let near = |points: &[Vec3], a: usize, b: usize| ((points[a] - points[b]).length() - edge).abs() < 1e-6;
    let mut faces = Vec::new();
    for a in 0..12 {
        for b in a + 1..12 {
            for c in b + 1..12 {
                if near(&points, a, b) && near(&points, b, c) && near(&points, a, c) {
                    let out = (points[b] - points[a]).cross(points[c] - points[a]).dot(points[a]) > 0.0;
                    faces.push(if out { [a, b, c] } else { [a, c, b] });
                }
            }
        }
    }
    for _ in 0..fine {
        let mut middle = std::collections::BTreeMap::new();
        let mut split = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let mut half = |a: usize, b: usize| {
                *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    points.push((points[a] + points[b]) / 2.0);
                    points.len() - 1
                })
            };
            let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
            split.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        }
        faces = split;
        for p in &mut points {
            *p = p.unit().unwrap_or(Vec3::Z) * (1.0 + golden * golden).sqrt();
        }
    }
    let turn = f64::from(seed);
    let bumps = |p: Vec3| {
        let waves = (3.1 * p.x + turn).sin() * (2.7 * p.y + 2.0 * turn).cos() + (3.7 * p.z + 3.0 * turn).sin();
        1.0 + 0.09 * waves + 0.05 * (7.0 * p.x + 5.0 * p.y + turn).sin() * (6.0 * p.z).cos()
    };
    let shaped: Vec<Vec3> = points
        .iter()
        .map(|p| {
            let p = p.unit().unwrap_or(Vec3::Z);
            let p = p * (bumps(p) * size);
            Vec3::new(p.x, p.y, p.z * tall)
        })
        .collect();
    // The lowest point comes to the foot
    let low = shaped.iter().copied().fold(Vec3::new(0.0, 0.0, f64::MAX), |low, p| if p.z < low.z { p } else { low });
    let placed: Vec<Vec3> = shaped.iter().map(|p| *p - low + foot).collect();
    house.facets(tag, &placed, &faces.iter().map(|face| face.to_vec()).collect::<Vec<_>>())
}

/// One storey of a fir: a pyramid with nine sides, or the lower part of one.
fn skirt(house: &mut House, tag: crate::kit::Tag, foot: Vec3, (wide, next): (f64, f64), tall: f64) -> Result<()> {
    let count = 9;
    let ring = |radius: f64, z: f64| {
        (0..count).map(move |i| {
            let angle = std::f64::consts::TAU * f64::from(i) / f64::from(count);
            foot + Vec3::new(radius * angle.cos(), radius * angle.sin(), z)
        })
    };
    let count = count as usize;
    let mut points: Vec<Vec3> = ring(wide, 0.0).collect();
    let mut faces = vec![(0..count).rev().collect::<Vec<_>>()];
    if next > 0.0 {
        points.extend(ring(next, tall));
        faces.push((count..2 * count).collect());
        faces.extend((0..count).map(|i| vec![i, (i + 1) % count, count + (i + 1) % count, count + i]));
    } else {
        points.push(foot + Vec3::Z * tall);
        faces.extend((0..count).map(|i| vec![i, (i + 1) % count, count]));
    }
    house.facets(tag, &points, &faces)
}
