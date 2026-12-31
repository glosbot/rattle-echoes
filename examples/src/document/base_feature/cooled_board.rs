// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A circuit board whose three coolers are one step of our own with different settings.

use crate::draw::{at, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Frame, Result, Vec3,
    history::{Built, Design, Kind, Library, NewStep, Operation, Quantity, Setting as Given, Work, Workshop},
    measure,
};

pub(super) const EXAMPLE: Example = Example {
    key: "cooled_board",
    name: "Circuit board with coolers from a step of our own",
    about: "No kernel has a step that makes a cooler. This design brings one along: a name, seven settings with units, limits \
            and defaults, and a function. The board uses it three times, between ordinary blocks and rods. It \
            stands in the list of steps like any other, and is built again when a formula changes one of its settings.",
    look_at: "The three finned coolers are the same step with other numbers. The blue one always has half as many fins as \
              the large one, because a formula says so. Change the number of fins or their height: the chips below stay \
              as they are.",
    variants: &["a step of one's own with its own settings"],
    settings: &[
        Setting::count("fins", "Fins of the large cooler", 12, 6, 16),
        Setting::length("height", "Height of the large cooler", 26.0, 12.0, 40.0),
        Setting::length("fin", "Thickness of a fin", 1.2, 1.0, 1.5),
        Setting::count("capacitors", "Capacitors", 4, 2, 5),
    ],
    build,
};

/// Length, depth and thickness of the board.
const BOARD: Vec3 = Vec3::new(140.0, 90.0, 1.6);
/// How high the chips stand on the board, and how thick the foot of a cooler is.
const CHIP: f64 = 2.4;
const FOOT: f64 = 3.0;

/// The new step: a foot with fins along y, whose lower corner lies at a point.
fn cooler() -> Operation {
    Operation::new("cooler", "A foot with fins.", |work: &mut Work| {
        let [x, y, z] = ["x", "y", "z"].map(|key| work.number(key));
        let [size, height, fin] = ["size", "height", "fin"].map(|key| work.number(key));
        let (corner, size, height, fin, fins) = (Vec3::new(x?, y?, z?), size?, height?, fin?, work.count("fins")?);
        // The outline from the side, as a comb
        let step = (size - fin) / f64::from(fins - 1);
        let mut comb = vec![at(0.0, 0.0), at(size, 0.0)];
        for number in (0..fins).rev() {
            let left = step * f64::from(number);
            let right = left + fin;
            comb.extend([at(right, height), at(left, height)]);
            if number > 0 {
                comb.extend([at(left, FOOT), at(left - step + fin, FOOT)]);
            }
        }
        // It lies in x and z, and grows towards y
        let side = Frame { origin: corner + Vec3::Y * size, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
        let body = raise(&mut work.shapes, &side, &[polygon(&comb)?], size)?;
        let body = work.fresh(body, &[])?;
        let name = work.text("name")?.to_string();
        work.value("air", Quantity::length(step - fin))?;
        work.put(&name, body)
    })
    .with(Given::new("name", "Name of the body", Kind::New))
    .with(Given::length("x", "Corner along x", 0.0))
    .with(Given::length("y", "Corner along y", 0.0))
    .with(Given::length("z", "Corner along z", 0.0))
    .with(Given::length("size", "Length and depth", 30.0).between(10.0, 100.0))
    .with(Given::length("height", "Height with the foot", 20.0).between(5.0, 60.0))
    .with(Given::count("fins", "Fins", 8).between(2.0, 40.0))
    .with(Given::length("fin", "Thickness of a fin", 1.0).between(0.5, 5.0))
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let mut library = Library::standard();
    library.add(cooler())?;
    let design = board(values)?;
    let built = Workshop::new(library).build(&design);
    built.check()?;
    let mut show = |step: (&str, &str), parts: &[(&str, Look)]| -> Result<()> {
        stage.step(step.0, step.1);
        for (name, look) in parts {
            let body = built.body(name)?.put_on(&mut stage.shapes)?.body;
            stage.show(*name, *look, body)?;
        }
        Ok(())
    };
    show(
        ("Board and chips", "Ordinary steps: a board of 140 x 90 x 1.6 mm with four holes, and three chips."),
        &[("Board", Look::Green), ("Chips", Look::Black)],
    )?;
    show(
        ("Coolers", "The same step three times, with other places, sizes and numbers of fins."),
        &[("Large cooler", Look::Aluminium), ("Blue cooler", Look::Blue), ("Small cooler", Look::Copper)],
    )?;
    show(
        ("Plugs and capacitors", "Ordinary steps again; the capacitors are one rod in a row."),
        &[("Capacitors", Look::Steel), ("Sleeves", Look::Red), ("Socket", Look::White), ("Plug", Look::Grey)],
    )?;

    let (fins, height, fin) = (values.count("fins")?, values.number("height")?, values.number("fin")?);
    let large = built.body("Large cooler")?;
    let size = measure(&large.shapes, &large.body)?;
    let count = f64::from(fins);
    stage.proof("Volume of the large cooler", size.volume, "mm³", 46.0 * (46.0 * FOOT + count * fin * (height - FOOT)));
    stage.note("Its skin that meets the air", size.area - 46.0 * 46.0, "mm²");
    let air = built.value("Large", "air")?.value;
    stage.proof("Air between two of its fins", air, "mm", (46.0 - count * fin) / (count - 1.0));
    stage.proof("Fins of the blue cooler", blue_fins(&built)?, "", (count / 2.0).floor());
    Ok(())
}

/// The formula of the blue cooler, counted on the body: every fin has a top.
fn blue_fins(built: &Built) -> Result<f64> {
    let blue = built.body("Blue cooler")?;
    let top = measure(&blue.shapes, &blue.body)?.high.z;
    Ok(blue.topology.faces.iter().filter(|face| (face.centre.z - top).abs() < 1e-9).count() as f64)
}

fn board(values: &Values) -> Result<Design> {
    let mut design = Design::new("Board");
    design.parameter("fins", &values.count("fins")?.to_string(), "Fins of the large cooler")?;
    design.parameter("height", &format!("{} mm", values.number("height")?), "Height of the large cooler")?;
    design.parameter("fin", &format!("{} mm", values.number("fin")?), "Thickness of a fin")?;
    let block = |name: &str, corner: [f64; 3], size: [f64; 3]| {
        let step = NewStep::new("block", name).with("name", name);
        let step = step.with("x", corner[0]).with("y", corner[1]).with("z", corner[2]);
        step.with("width", size[0]).with("depth", size[1]).with("height", size[2])
    };
    let rod = |name: &str, diameter: f64, height: f64, corner: [f64; 3]| {
        let step = NewStep::new("cylinder", name).with("name", name).with("diameter", diameter).with("height", height);
        step.with("x", corner[0]).with("y", corner[1]).with("z", corner[2])
    };
    let row = |name: &str, body: &str, count: u32, x: f64| {
        NewStep::new("row", name).with("body", body).with("count", count).with("x", x)
    };
    let top = BOARD.z;
    design.add(block("Board", [0.0; 3], [BOARD.x, BOARD.y, BOARD.z]))?;
    design.add(rod("Drill", 4.0, 5.0, [5.0, 5.0, -1.0]))?;
    design.add(row("Drills", "Drill", 2, BOARD.x - 10.0).with("rows", 2_u32).with("row y", BOARD.y - 10.0))?;
    design.add(NewStep::new("cut", "Holes").with("body", "Board").with("tools", "Drill"))?;
    // The chips look out a little from under their coolers
    design.add(block("Chips", [12.0, 30.0, top], [50.0, 50.0, CHIP]))?;
    design.add(block("Chip 2", [72.0, 46.0, top], [32.0, 32.0, CHIP]))?;
    design.add(block("Chip 3", [74.0, 14.0, top], [22.0, 22.0, CHIP]))?;
    design.add(NewStep::new("join", "All chips").with("body", "Chips").with("tools", ["Chip 2", "Chip 3"]))?;

    let cooler = |step: &str, name: &str, x: f64, y: f64, size: f64| {
        let step = NewStep::new("cooler", step).with("name", name).with("x", x).with("y", y);
        step.with("z", top + CHIP).with("size", size).with("fin", "fin")
    };
    design.add(cooler("Large", "Large cooler", 14.0, 32.0, 46.0).with("fins", "fins").with("height", "height"))?;
    let half = cooler("Blue", "Blue cooler", 74.0, 48.0, 28.0).with("fins", "floor(fins / 2)");
    design.add(half.with("height", "Large.height * 0.6"))?;
    design.add(cooler("Small", "Small cooler", 76.0, 16.0, 18.0).with("fins", 5_u32).with("height", 9.0))?;

    let count = values.count("capacitors")?;
    design.add(rod("Capacitors", 8.0, 14.0, [16.0, 14.0, top]))?;
    design.add(row("Row", "Capacitors", count, 12.0))?;
    design.add(rod("Sleeves", 9.0, 11.0, [16.0, 14.0, top + 1.0]))?;
    design.add(row("Row of sleeves", "Sleeves", count, 12.0))?;
    design.add(rod("Core", 8.0, 14.0, [16.0, 14.0, top]))?;
    design.add(row("Row of cores", "Core", count, 12.0))?;
    design.add(NewStep::new("cut", "Hollow").with("body", "Sleeves").with("tools", "Core"))?;
    design.add(block("Socket", [118.0, 28.0, top], [24.0, 40.0, 13.0]))?;
    design.add(block("Mouth", [130.0, 31.0, top + 3.0], [20.0, 34.0, 7.0]))?;
    design.add(NewStep::new("cut", "Open").with("body", "Socket").with("tools", "Mouth"))?;
    design.add(block("Plug", [126.0, 33.0, top + 5.0], [20.0, 30.0, 3.0]))?;
    Ok(design)
}
