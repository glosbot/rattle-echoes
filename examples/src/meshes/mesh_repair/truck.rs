// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A toy truck whose file is a heap of parts that go through each other, made into one skin for printing.

use super::skin::{borders, crossings, heap, opened, placed, soup, volume};
use crate::draw::wires;
use crate::meshes::mesh_boolean::facet::{block, ngon, prism};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::repair::{Repair, faults, repair, reversed};
use echoes_kernel::meshes::to_body::flat;
use echoes_kernel::meshes::unclean::{Inside, join};
use echoes_kernel::{Mesh, Result, Shapes, Vec3};

pub(super) const EXAMPLE: Example = Example {
    key: "truck",
    name: "Toy truck made ready to print",
    about: "A toy truck as a drawing program saved it: blocks, wheels and axles that simply go through each other, some \
            of them inside out. A printer would build all the walls inside; the repair leaves one skin around it all.",
    look_at: "At the back the file as it came, each part in its own colour, the crossings in orange. In front the repaired \
              truck. Both are also sawn open on the right: walls inside before, only the outline after.",
    variants: &["close holes, join points, turn triangles, remove doubles and self-crossings"],
    settings: &[
        Setting::length("wheel", "Radius of the wheels", 9.0, 7.0, 11.0),
        Setting::length("load", "Height of the load", 14.0, 8.0, 20.0),
        Setting::switch("inside_out", "Some parts are inside out", true),
        Setting::length("saw", "Saw plane across the truck", 0.0, -9.0, 9.0),
    ],
    build,
};

const LOOKS: [Look; 6] = [Look::Red, Look::Blue, Look::Black, Look::Yellow, Look::Steel, Look::Green];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    stage.step("The file", "Frame, cab, hood, load, axles, wheels, lamps and exhaust are closed meshes that overlap.");
    let (wheel, load) = (values.number("wheel")?, values.number("load")?);
    let mut parts = parts(&mut stage.shapes, wheel, load)?;
    let upright: Vec<&Mesh> = parts.iter().map(|part| &part.1).collect();
    let expected = volume(&join(&upright, Inside::Positive)?);
    if values.is_on("inside_out")? {
        // The load, the roof, the wheels and all that is small look inwards.
        for (name, mesh, _) in &mut parts {
            if ["bumper", "lamp", "exhaust", "load", "roof", "wheel"].iter().any(|word| name.starts_with(word)) {
                *mesh = reversed(mesh);
            }
        }
    }
    let file = heap(&parts.iter().map(|part| part.1.clone()).collect::<Vec<_>>());
    let found = faults(&file)?;
    stage.note("Triangles that look inwards", found.turned as f64, "");
    stage.note("Pairs of triangles that cross", found.crossings as f64, "");

    stage.step("Repair", "Points joined, parts turned outwards and divided by each other; all walls inside go.");
    let (made, report) = repair(&file, &Repair::default())?;
    stage.note("Points joined", report.joined as f64, "");
    stage.note("Triangles turned", report.turned as f64, "");
    stage.proof("Volume of the repaired truck", volume(&made), "mm³", expected);
    let after = faults(&made)?;
    stage.proof("Faults left", (after.crossings + after.turned + after.holes.len()) as f64, "", 0.0);

    stage.step("Saw both open", "A copy of each is cut off at a plane, to see what is inside.");
    let (back, aside, saw) = (Vec3::new(0.0, 62.0, 0.0), Vec3::X * 98.0, values.number("saw")?);
    for (number, look) in LOOKS.into_iter().enumerate() {
        let chosen = |i: usize| LOOKS[parts[file.surfaces[i] as usize].2] == look;
        let whole = soup(&mut stage.shapes, &placed(&file, back), 0.0, chosen)?;
        stage.show(format!("File, colour {}", number + 1), look, whole)?;
    }
    let cross = wires(&mut stage.shapes, &crossings(&placed(&file, back))?, 1.1)?;
    stage.mark("Where the parts cross", cross)?;
    for (name, mesh, by) in [("File", &file, back + aside), ("Repaired", &made, aside)] {
        let half = placed(&opened(mesh, saw), by);
        let inner = soup(&mut stage.shapes, &half, 0.0, |_| true)?;
        stage.show(format!("{name}, sawn open"), Look::Aluminium, inner)?;
        // Where the saw went: the sides that only one triangle has.
        let section = wires(&mut stage.shapes, &borders(&half)?, 1.0)?;
        stage.mark(format!("{name}, lines of the cut"), section)?;
    }
    let body = flat(&mut stage.shapes, &made, 1e-6)?;
    stage.show("Repaired truck", Look::Red, body)?;
    Ok(())
}

/// The parts of the truck with their names and the number of their colour.
fn parts(shapes: &mut Shapes, wheel: f64, load: f64) -> Result<Vec<(String, Mesh, usize)>> {
    let mut all = Vec::new();
    let mut boxed = |name: &str, look, low: [f64; 3], high: [f64; 3]| -> Result<()> {
        let [low, high] = [low, high].map(|p| Vec3::new(p[0], p[1], p[2]));
        all.push((name.to_string(), block(shapes, low, high)?.mesh, look));
        Ok(())
    };
    boxed("frame", 4, [-36.0, -9.0, 8.0], [34.0, 9.0, 13.0])?;
    boxed("cab", 0, [8.0, -14.0, 11.0], [26.5, 14.0, 34.0])?;
    boxed("roof", 3, [10.0, -10.0, 32.0], [22.0, 10.0, 37.0])?;
    boxed("hood", 0, [23.0, -10.0, 10.0], [38.0, 10.0, 22.0])?;
    boxed("bumper", 4, [35.0, -15.0, 7.0], [41.0, 15.0, 12.0])?;
    boxed("lamp right", 3, [36.0, -8.0, 15.0], [40.0, -4.0, 19.0])?;
    boxed("lamp left", 3, [36.0, 4.0, 15.0], [40.0, 8.0, 19.0])?;
    boxed("load bed", 1, [-40.0, -14.0, 11.5], [6.0, 14.0, 17.0])?;
    boxed("load", 5, [-35.0, -11.0, 15.0], [1.0, 11.0, 15.0 + load])?;
    let disc = |shapes: &mut Shapes, x: f64, y: f64, long: f64, radius: f64, sides| -> Result<Mesh> {
        let ring: Vec<Vec3> =
            ngon(Vec3::ZERO, radius, sides, 0.1).iter().map(|p| Vec3::new(x + p.x, y, 9.0 - p.y)).collect();
        Ok(prism(shapes, &ring, Vec3::Y * long)?.mesh)
    };
    for (end, x) in [("front", 25.0), ("rear", -25.0)] {
        all.push((format!("axle {end}"), disc(shapes, x, -18.0, 36.0, 2.5, 10)?, 4));
        for (side, y) in [("right", -19.0), ("left", 12.0)] {
            all.push((format!("wheel {side} {end}"), disc(shapes, x, y, 7.0, wheel, 20)?, 2));
            all.push((format!("hub {side} {end}"), disc(shapes, x, y - 1.0, 9.0, wheel * 0.45, 8)?, 3));
        }
    }
    let ring = |z: f64| ngon(Vec3::new(5.0, 9.0, z), 2.6, 10, 0.0);
    all.push(("exhaust".to_string(), prism(shapes, &ring(10.0), Vec3::Z * 34.0)?.mesh, 4));
    Ok(all)
}
