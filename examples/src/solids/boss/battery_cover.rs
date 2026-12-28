// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The battery bay of a hand-held device, closed by a cover with one screw.

use super::shared::{disc, screw};
use crate::draw::{at, block, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut,
    hole::{Depth, Fit, ForScrew, Head, Hole, for_screw, for_thread},
    join, measure, moved,
    plastic::{Boss, BossRibs, ScrewBoss, Step, screw_boss},
};

pub(super) const EXAMPLE: Example = Example {
    key: "battery_cover",
    name: "Battery bay with a screwed cover",
    about: "The back of a hand-held device with room for two cells. One screw holds the cover. The step makes the boss \
            with its thread in the device and the matching boss under the cover, with a countersink for the head.",
    look_at: "The front wall is cut away, so that the ribbed boss with its collar is seen beside the cells. The cover \
              lies turned over behind, to show its boss with the recess. Switch the cut off for the whole device.",
    variants: &["two halves with holes, ribs and rounded foot"],
    settings: &[
        Setting::length("diameter", "Diameter of the boss", 8.0, 7.5, 10.0),
        Setting::count("ribs", "Ribs on each boss", 4, 2, 4),
        Setting::length("meet", "Height at which the bosses meet", 13.0, 11.0, 15.0),
        Setting::length("foot", "Rounding at the foot", 1.2, 0.0, 1.5),
        Setting::switch("open", "Front cut open", true),
    ],
    build,
};

/// Half the length and width of the device, its height and floor, and the height on which the cover rests.
const HALF: [f64; 2] = [52.0, 23.0];
const HIGH: f64 = 22.0;
const FLOOR: f64 = 3.0;
const LEDGE: f64 = 19.0;
/// Where the screw stands.
const SCREW: f64 = 32.0;
const COLLAR: [f64; 2] = [5.2, 1.5];
const RECESS: [f64; 2] = [5.6, 2.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (diameter, ribs) = (values.number("diameter")?, values.count("ribs")?);
    let (meet, foot) = (values.number("meet")?, values.number("foot")?);
    let [x, y] = HALF;

    stage.step("Device", "A rounded case with a bay for the cells and a ledge on which the cover rests.");
    let outline = rounded_rectangle(at(-x, -y), at(x, y), 9.0)?;
    let whole = raise(&mut stage.shapes, &level(0.0), &[outline], HIGH)?;
    let bay = rounded_rectangle(at(-46.0, -17.0), at(44.0, 17.0), 3.0)?;
    let bay = raise(&mut stage.shapes, &level(FLOOR), &[bay], HIGH)?;
    let ledge = rounded_rectangle(at(-48.0, -19.0), at(46.0, 19.0), 4.0)?;
    let ledge = raise(&mut stage.shapes, &level(LEDGE), &[ledge], HIGH)?;
    let device = cut(&stage.shapes, &whole, &[&bay, &ledge])?;
    stage.before("Device without boss", device.clone())?;

    stage.step("Cover", "A plate that fits the ledge with 0.3 mm room all around.");
    let plate = rounded_rectangle(at(-47.7, -18.7), at(45.7, 18.7), 3.7)?;
    let plate = raise(&mut stage.shapes, &level(LEDGE), &[plate], HIGH - LEDGE)?;
    stage.before("Cover without boss", plate.clone())?;

    stage.step("Screw boss", format!("Both bosses in one step. They meet {meet} mm above the floor's underside."));
    let thread = Hole { tip: None, ..for_thread("M3", Some(5.0))? };
    let head = for_screw(&ForScrew { size: "M3", fit: Fit::Normal, head: Some(Head::Flat), depth: Depth::Through })?;
    let post = Boss {
        foot,
        ribs: Some(BossRibs { count: ribs, thickness: 1.4, below: 2.5, slope: 30f64.to_radians(), turn: 0.785 }),
        ..Boss::new(diameter)
    };
    let joint = ScrewBoss {
        lower: Boss { step: Step::Collar { diameter: COLLAR[0], height: COLLAR[1] }, hole: Some(thread), ..post },
        upper: Boss { step: Step::Recess { diameter: RECESS[0], depth: RECESS[1] }, back: Some(head), ..post },
        gap: 0.2,
    };
    let place = Frame { origin: Vec3::new(SCREW, 0.0, meet), ..Frame::WORLD };
    let [body, cover] = screw_boss(&mut stage.shapes, [&device, &plate], &place, &joint)?;
    let plain = ScrewBoss { lower: Boss { foot: 0.0, ribs: None, ..joint.lower }, ..joint };
    let [alone, _] = screw_boss(&mut stage.shapes, [&device, &plate], &place, &plain)?;
    let Depth::Shoulder(deep) = thread.depth else { return Err(Error::broken("a thread without depth")) };
    let change = measure(&stage.shapes, &alone)?.volume - measure(&stage.shapes, &device)?.volume;
    // The hole for the thread begins at the end of the boss, so it goes through the collar too.
    let expected = disc(diameter, meet - FLOOR) + disc(COLLAR[0], COLLAR[1]) - disc(thread.diameter, deep + COLLAR[1]);
    stage.proof("One plain boss with collar and hole adds", change, "mm³", expected);
    let both = echoes_kernel::intersect(&stage.shapes, &body, &cover)?;
    let shared = if both.mesh.triangles.is_empty() { 0.0 } else { measure(&stage.shapes, &both)?.volume };
    stage.proof("Room that device and cover both want", shared, "mm³", 0.0);

    stage.step("Grip", "Ridges on the cover for the thumb.");
    let mut pieces = vec![cover];
    for number in 0..4 {
        let left = -20.0 + 6.0 * f64::from(number);
        pieces.push(block(&mut stage.shapes, Vec3::new(left, -9.0, HIGH), Vec3::new(left + 2.0, 9.0, HIGH + 1.0))?);
    }
    let cover = join(&stage.shapes, &pieces.iter().collect::<Vec<_>>())?;

    stage.step("Cells and screw", "Two cells lie in the bay. The cover is turned over to show its underside.");
    let body = if values.is_on("open")? {
        let front = block(
            &mut stage.shapes,
            Vec3::new(-x - 1.0, -y - 1.0, FLOOR + 1.0),
            Vec3::new(x + 1.0, -16.0, HIGH + 1.0),
        )?;
        cut(&stage.shapes, &body, &[&front])?
    } else {
        body
    };
    stage.show("Device", Look::Blue, body)?;
    let flip = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::new(0.0, 2.0 * y + 22.0, HIGH + 1.0) };
    let turned = moved(&mut stage.shapes, &cover, &flip)?;
    stage.show("Cover, turned over", Look::White, turned)?;
    let (cells, caps) = cells(&mut stage.shapes)?;
    stage.show("Cells", Look::Copper, cells)?;
    stage.show("Terminals", Look::Aluminium, caps)?;
    let one = screw(&mut stage.shapes, "M3", Head::Flat, 10.0)?;
    let place = Matrix { origin: Vec3::new(SCREW, 0.0, HIGH + 20.0), ..Matrix::IDENTITY };
    let one = moved(&mut stage.shapes, &one, &place)?;
    stage.show("Screw", Look::Steel, one)
}

/// Two cells of 14.5 mm, one the other way round, and the knobs at their ends.
fn cells(shapes: &mut Shapes) -> Result<(Body, Body)> {
    let (mut cells, mut caps) = (Vec::new(), Vec::new());
    for (row, way) in [(-8.0, 1.0), (8.0, -1.0)] {
        let (middle, z) = (-18.0, FLOOR + 7.4);
        let end = |side: f64| Vec3::new(middle + side * 24.0, row, z);
        cells.push(rod(shapes, end(-1.0), end(1.0), 7.25)?);
        let tip = end(way) + Vec3::X * (way * 1.8);
        caps.push(rod(shapes, end(way) + Vec3::X * (way * 0.01), tip, 2.6)?);
    }
    Ok((together(&cells)?, together(&caps)?))
}
