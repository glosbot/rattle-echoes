// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A small chapel modelled as loose sheets whose seams do not meet, made into one solid.

use super::skin::{add, borders, placed, soup, volume};
use crate::draw::wires;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::repair::{Repair, faults, repair};
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::{Mesh, Result, Vec3};

pub(super) const EXAMPLE: Example = Example {
    key: "chapel",
    name: "Chapel built from loose sheets",
    about: "A model of a chapel drawn wall by wall: every wall and roof is a sheet of its own, cut into squares of its own \
            size, so the seams leave gaps and corners end on the sides of others. The repair sews them into one solid.",
    look_at: "Left the sheets with every open seam in orange and the sheets that look inwards in blue; right the solid, \
              where no orange is left and the tower has grown into the nave. Widen the gaps or cut the sheets finer.",
    variants: &["close holes, join points, turn triangles, remove doubles and self-crossings"],
    settings: &[
        Setting::length("gap", "Gap at the seams", 1.0, 0.5, 1.6),
        Setting::length("square", "Size of the squares", 8.0, 6.0, 11.0),
        Setting::switch("turned", "Some sheets look inwards", true),
        Setting::switch("doubled", "Some triangles are there twice", true),
    ],
    build,
};

/// The colours of the sheets: walls, roofs, door and windows.
const LOOKS: [(&str, Look); 3] = [("Walls", Look::White), ("Roofs", Look::Red), ("Door and windows", Look::Wood)];

/// One flat sheet with four corners, or three when the last two are equal.
struct Sheet {
    corners: [[f64; 3]; 4],
    colour: u32,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("Sheets", "Walls, gables, roofs and a floor for the nave and for the tower, each sheet by itself.");
    let (gap, square) = (values.number("gap")?, values.number("square")?);
    let (turned, doubled) = (values.is_on("turned")?, values.is_on("doubled")?);
    let file = file(&sheets(true), square, gap, turned, doubled);
    let found = faults(&file)?;
    stage.note("Triangles that look inwards", found.turned as f64, "");
    stage.note("Triangles there twice", found.doubled as f64, "");
    stage.note("Holes before sewing", found.holes.len() as f64, "");

    let left = placed(&file, Vec3::X * -95.0);
    let inwards = |i: usize| left.surfaces[i] >= 10;
    for (colour, (name, look)) in (0..).zip(LOOKS) {
        let sheet = soup(&mut stage.shapes, &left, 0.0, |i| !inwards(i) && left.surfaces[i] == colour)?;
        stage.show(format!("{name}, sheets"), look, sheet)?;
    }
    if turned {
        let sheet = soup(&mut stage.shapes, &left, 0.0, inwards)?;
        stage.show("Sheets that look inwards", Look::Blue, sheet)?;
    }
    let seams = wires(&mut stage.shapes, &borders(&left)?, 0.8)?;
    stage.mark("Open seams", seams)?;

    stage.step("Sew and close", "Borders that lie near each other are sewn, triangles turned, walls inside removed.");
    let how = Repair { gap: 1.8 * gap, ..Repair::default() };
    let (made, report) = repair(&file, &how)?;
    stage.note("Points sewn", report.sewn as f64, "");
    stage.note("Triangles turned", report.turned as f64, "");
    stage.proof("Holes that had to be filled", report.closed.len() as f64, "", 0.0);
    let after = faults(&made)?;
    stage.proof("Faults left", (after.crossings + after.turned + after.holes.len()) as f64, "", 0.0);
    let right = placed(&made, Vec3::X * 25.0);
    let body = flat(&mut stage.shapes, &right, 1e-6)?;
    stage.show("Chapel as one solid", Look::Aluminium, body)?;
    for (colour, (name, look)) in (0..).zip(LOOKS).skip(1) {
        // The triangles keep the number of their sheet, so the colours can be laid onto the solid. Any other number is that
        // of a closed hole and has no colour.
        let paint = soup(&mut stage.shapes, &right, 0.15, |i| [colour, colour + 10].contains(&right.surfaces[i]))?;
        stage.show(format!("{name}, on the solid"), look, paint)?;
    }

    // A proof by a formula: the same house with seams that meet, though the squares still do not.
    let house = self::file(&sheets(false), square, 0.0, turned, doubled);
    let (exact, _) = repair(&house, &Repair::default())?;
    let nave = 60.0 * 36.0 * 24.0 + 36.0 * 16.0 / 2.0 * 60.0;
    let tower = 18.0 * 20.0 * 52.0 + 18.0 * 20.0 * 22.0 / 3.0;
    let shared = 8.0 * (20.0 * 40.0 - 16.0 / 18.0 * 100.0);
    stage.proof("Nave and tower as one, without gaps", volume(&exact), "mm³", nave + tower - shared);
    Ok(())
}

/// The nave from x = -30 to 30, the tower from 22 to 40, and, if asked for, a door and windows stuck through the walls.
fn sheets(openings: bool) -> Vec<Sheet> {
    let mut all = Vec::new();
    let mut add = |colour: u32, corners: [[f64; 3]; 4]| all.push(Sheet { corners, colour });
    // Each box as floor, four walls and a lid; the ones of the house get gables or a spire instead of the lid.
    let boxed = |add: &mut dyn FnMut(u32, [[f64; 3]; 4]), colour, lid, a: [f64; 3], b: [f64; 3]| {
        let [p, q, r, s] = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]];
        let at = |xy: [f64; 2], z: f64| [xy[0], xy[1], z];
        add(colour, [at(p, a[2]), at(s, a[2]), at(r, a[2]), at(q, a[2])]);
        for (from, to) in [(p, q), (q, r), (r, s), (s, p)] {
            add(colour, [at(from, a[2]), at(to, a[2]), at(to, b[2]), at(from, b[2])]);
        }
        if lid {
            add(colour, [at(p, b[2]), at(q, b[2]), at(r, b[2]), at(s, b[2])]);
        }
    };
    boxed(&mut add, 0, false, [-30.0, -18.0, 0.0], [30.0, 18.0, 24.0]);
    boxed(&mut add, 0, false, [22.0, -10.0, 0.0], [40.0, 10.0, 52.0]);
    if openings {
        boxed(&mut add, 2, true, [37.0, -4.5, 2.0], [41.5, 4.5, 15.0]);
        for x in [-22.0, -8.0, 6.0] {
            boxed(&mut add, 2, true, [x, -19.5, 7.0], [x + 6.0, -16.0, 18.0]);
        }
        boxed(&mut add, 2, true, [28.0, -11.5, 34.0], [34.0, -8.0, 44.0]);
        boxed(&mut add, 2, true, [37.0, -3.0, 34.0], [41.5, 3.0, 44.0]);
    }
    for x in [-30.0, 30.0] {
        let (left, right) = if x < 0.0 { (18.0, -18.0) } else { (-18.0, 18.0) };
        add(0, [[x, left, 24.0], [x, right, 24.0], [x, 0.0, 40.0], [x, 0.0, 40.0]]);
    }
    add(1, [[-30.0, -18.0, 24.0], [30.0, -18.0, 24.0], [30.0, 0.0, 40.0], [-30.0, 0.0, 40.0]]);
    add(1, [[30.0, 18.0, 24.0], [-30.0, 18.0, 24.0], [-30.0, 0.0, 40.0], [30.0, 0.0, 40.0]]);
    let tip = [31.0, 0.0, 74.0];
    let corners = [[22.0, -10.0, 52.0], [40.0, -10.0, 52.0], [40.0, 10.0, 52.0], [22.0, 10.0, 52.0]];
    for i in 0..4 {
        add(1, [corners[i], corners[(i + 1) % 4], tip, tip]);
    }
    all
}

/// The sheets as a file of triangles: each cut into squares, shrunk by half the gap, some turned or doubled.
fn file(sheets: &[Sheet], square: f64, gap: f64, turned: bool, doubled: bool) -> Mesh {
    let mut mesh = Mesh::default();
    for (number, sheet) in sheets.iter().enumerate() {
        let c = sheet.corners.map(|p| Vec3::new(p[0], p[1], p[2]));
        let middle = (c[0] + c[1] + c[2] + c[3]) / 4.0;
        let c = c.map(|p| {
            let to = middle - p;
            p + to * (gap / 2.0 / to.length())
        });
        let [along, up] = [c[1] - c[0], c[3] - c[0]].map(|side| (side.length() / square).ceil().max(1.0) as u32);
        let at = |i: u32, j: u32| {
            let [u, v] = [f64::from(i) / f64::from(along), f64::from(j) / f64::from(up)];
            let (low, high) = (c[0] + (c[1] - c[0]) * u, c[3] + (c[2] - c[3]) * u);
            low + (high - low) * v
        };
        let inwards = turned && number % 4 == 2;
        let colour = sheet.colour + if inwards { 10 } else { 0 };
        for i in 0..along {
            for j in 0..up {
                for triangle in [[at(i, j), at(i + 1, j), at(i + 1, j + 1)], [at(i, j), at(i + 1, j + 1), at(i, j + 1)]]
                {
                    let [a, b, d] = triangle;
                    if (b - a).cross(d - a).length() < 1e-9 {
                        continue;
                    }
                    add(&mut mesh, if inwards { [a, d, b] } else { triangle }, colour);
                    if doubled && (i + 2 * j + number as u32) % 5 == 3 {
                        add(&mut mesh, [b, d, a], colour);
                    }
                }
            }
        }
    }
    mesh
}
