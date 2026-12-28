// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A sensor box: four bosses on the floor carry a circuit board that is screwed on.

use super::shared::{disc, screw};
use crate::draw::{at, block, level, raise, rod, round_hole, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    hole::{self, Head, Hole, for_thread},
    measure, moved,
    plastic::{Boss, BossRibs, boss},
};

pub(super) const EXAMPLE: Example = Example {
    key: "sensor_box",
    name: "Sensor box with a screwed board",
    about: "A small box for a sensor. Four bosses grow out of its floor, each with ribs, a rounded foot and a hole for \
            the thread. The circuit board rests on them and is screwed down, so it never touches the floor.",
    look_at: "The board and its screws are taken out and put behind the box. Set the first setting to 0 to mount the \
              board, or make the bosses lean and watch their feet get wider.",
    variants: &["two halves with holes, ribs and rounded foot"],
    settings: &[
        Setting::length("out", "How far the board is taken out", 32.0, 0.0, 36.0),
        Setting::length("height", "Height of the bosses", 10.0, 7.0, 14.0),
        Setting::length("diameter", "Diameter at the top", 7.0, 6.0, 8.0),
        Setting::angle("lean", "Lean of the sides", 2.0, 0.0, 5.0),
        Setting::count("ribs", "Ribs on every boss", 3, 2, 4),
    ],
    build,
};

const HALF: [f64; 2] = [44.0, 32.0];
const HIGH: f64 = 10.0;
const WALL: f64 = 2.4;
const FLOOR: f64 = 2.4;
/// Where the four screws stand.
const SCREWS: [[f64; 2]; 4] = [[-30.0, -19.0], [30.0, -19.0], [-30.0, 19.0], [30.0, 19.0]];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (out, height) = (values.number("out")?, values.number("height")?);
    let (diameter, lean) = (values.number("diameter")?, values.angle("lean")?);
    let ribs = values.count("ribs")?;
    let [x, y] = HALF;

    stage.step("Box", format!("An open box of {} x {} x {HIGH} mm with walls of {WALL} mm.", 2.0 * x, 2.0 * y));
    let outline = rounded_rectangle(at(-x, -y), at(x, y), 7.0)?;
    let inner = rounded_rectangle(at(WALL - x, WALL - y), at(x - WALL, y - WALL), 7.0 - WALL)?;
    let whole = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    let hollow = raise(&mut stage.shapes, &level(FLOOR), &[inner], HIGH)?;
    let tray = cut(&stage.shapes, &whole, &[&hollow])?;
    // A round opening for the cable at the side.
    let gland = rod(&mut stage.shapes, Vec3::new(x - 5.0, 0.0, 6.0), Vec3::new(x + 5.0, 0.0, 6.0), 2.8)?;
    let tray = cut(&stage.shapes, &tray, &[&gland])?;
    stage.before("Box without bosses", tray.clone())?;

    let top = FLOOR + height;
    let thread = Hole { tip: None, ..for_thread("M3", Some(4.0))? };
    stage.step("Four bosses", format!("Each {height} mm high, with {ribs} ribs, a foot of 1 mm and a hole for M3."));
    let post = Boss {
        draft: lean,
        foot: 1.0,
        ribs: Some(BossRibs { count: ribs, thickness: 1.4, below: 2.0, slope: 34f64.to_radians(), turn: 0.6 }),
        hole: Some(thread),
        ..Boss::new(diameter)
    };
    let mut body = tray.clone();
    for [px, py] in SCREWS {
        let place = Frame { origin: Vec3::new(px, py, top), ..Frame::WORLD };
        body = boss(&mut stage.shapes, &body, &place, &post)?;
    }
    // The same boss without lean, ribs and foot, to compare with a disc less its hole.
    let place = Frame { origin: Vec3::new(30.0, 19.0, top), ..Frame::WORLD };
    let plain = Boss { hole: Some(thread), ..Boss::new(diameter) };
    let alone = boss(&mut stage.shapes, &tray, &place, &plain)?;
    let hole::Depth::Shoulder(deep) = thread.depth else {
        return Err(Error::broken("a thread without depth"));
    };
    let change = measure(&stage.shapes, &alone)?.volume - measure(&stage.shapes, &tray)?.volume;
    stage.proof("One plain boss adds", change, "mm³", disc(diameter, height) - disc(thread.diameter, deep));
    stage.show("Box", Look::Grey, body)?;

    stage.step("Board", "A board of 1.6 mm with a hole for each screw, and the parts on it.");
    // Up and back, so that it hides none of the bosses.
    let (back, z) = (2.0 * out, top + 0.6 * out);
    let mut holes = vec![rounded_rectangle(at(-35.0, -24.0), at(35.0, 24.0), 4.0)?];
    holes.extend(SCREWS.map(|[px, py]| round_hole(at(px, py), 1.7)));
    let board = raise(&mut stage.shapes, &level(z), &holes, 1.6)?;
    let away = Matrix { origin: Vec3::Y * back, ..Matrix::IDENTITY };
    let board = moved(&mut stage.shapes, &board, &away)?;
    stage.show("Board", Look::Green, board)?;
    let parts = fittings(&mut stage.shapes, z + 1.6)?;
    let chips = moved(&mut stage.shapes, &parts[0], &away)?;
    stage.show("Chips", Look::Black, chips)?;
    let can = moved(&mut stage.shapes, &parts[1], &away)?;
    stage.show("Sensor", Look::Aluminium, can)?;

    stage.step("Screws", "Four countersunk screws, above the holes of the board.");
    let one = screw(&mut stage.shapes, "M3", Head::Flat, 6.0)?;
    let mut screws = Vec::new();
    for [px, py] in SCREWS {
        let origin = Vec3::new(px, py + back, z + 1.6 + 8.0 + 0.25 * out);
        screws.push(moved(&mut stage.shapes, &one, &Matrix { origin, ..Matrix::IDENTITY })?);
    }
    stage.show("Screws", Look::Steel, together(&screws)?)
}

/// The electronics on the board, standing at this height: the chips, and the sensor in its round can.
fn fittings(shapes: &mut Shapes, z: f64) -> Result<[Body; 2]> {
    let chip = block(shapes, Vec3::new(-14.0, -10.0, z), Vec3::new(4.0, 8.0, z + 2.5))?;
    let plug = block(shapes, Vec3::new(22.0, -8.0, z), Vec3::new(34.0, 8.0, z + 5.0))?;
    let row = block(shapes, Vec3::new(-24.0, -10.0, z), Vec3::new(-20.0, 10.0, z + 3.0))?;
    let can = rod(shapes, Vec3::new(13.0, 8.0, z), Vec3::new(13.0, 8.0, z + 6.0), 5.0)?;
    Ok([together(&[chip, plug, row])?, can])
}
