// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An oval tin for pastilles: a lip around the outer edge of the pot, a groove in the lid.

use super::shared::{Round, enlarged, shared_volume, strip_volume, with_groove, with_lip};
use crate::draw::{at, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Matrix, Result, Vec3, cut, measure, moved, plastic::Lip};

pub(super) const EXAMPLE: Example = Example {
    key: "oval_tin",
    name: "Oval tin",
    about: "A tin for pastilles with round ends. The lip runs along the outer edge of the pot and reaches up into a \
            groove of the lid. The groove is made from the same lip, so the two always fit.",
    look_at: "The lid lies turned over beside the pot. The piece on the left is a slice through the closed edge, five \
              times as large. Set the lean to 8 degrees to see how the lip gets thinner towards its end.",
    variants: &["lip along a rim", "groove for a lip, with clearance"],
    settings: &[
        Setting::length("length", "Length of the tin", 70.0, 60.0, 100.0),
        Setting::length("height", "Height of the lip", 3.0, 2.0, 5.0),
        Setting::angle("draft", "Lean of the free side", 4.0, 0.0, 8.0),
        Setting::length("room", "Room around the lip", 0.3, 0.0, 0.6),
        Setting::count("pieces", "Pastilles left", 13, 0, 20),
    ],
    build,
};

const WIDTH: f64 = 40.0;
const WALL: f64 = 3.0;
const STRIP: f64 = 1.5;
/// Where the pot ends and how high the closed tin is.
const SPLIT: f64 = 13.0;
const TOP: f64 = 20.0;
const FLOOR: f64 = 1.5;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (length, height) = (values.number("length")?, values.number("height")?);
    let (draft, room, pieces) = (values.angle("draft")?, values.number("room")?, values.count("pieces")?);
    let own = Lip { outside: true, edges: None, width: STRIP, height, draft };
    let (low, high) = (at(-length / 2.0, -WIDTH / 2.0), at(length / 2.0, WIDTH / 2.0));
    let inset = Vec3::new(WALL, WALL, 0.0);
    // Ends that are almost half circles.
    let (outer, inner) = (WIDTH / 2.0 - 0.5, WIDTH / 2.0 - 0.5 - WALL);

    stage.step("Pot", format!("An oval of {length} x {WIDTH} mm with a wall of {WALL} mm."));
    let outline = rounded_rectangle(low, high, outer)?;
    let hollow = rounded_rectangle(low + inset, high - inset, inner)?;
    let whole = raise(&mut stage.shapes, &level(0.0), std::slice::from_ref(&outline), SPLIT)?;
    let core = raise(&mut stage.shapes, &level(FLOOR), std::slice::from_ref(&hollow), SPLIT)?;
    let pot = cut(&stage.shapes, &whole, &[&core])?;
    stage.before("Pot without lip", pot.clone())?;

    stage.step("Lid", format!("The same oval, {} mm high.", TOP - SPLIT));
    let whole = raise(&mut stage.shapes, &level(SPLIT), &[outline], TOP - SPLIT)?;
    let core = raise(&mut stage.shapes, &level(SPLIT - 1.0), &[hollow], TOP - FLOOR - SPLIT + 1.0)?;
    let lid = cut(&stage.shapes, &whole, &[&core])?;
    let flip = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::new(length + 8.0, 0.0, TOP) };
    let turned = moved(&mut stage.shapes, &lid, &flip)?;
    stage.before("Lid without groove", turned)?;

    stage.step("Lip", format!("{STRIP} mm wide and {height} mm high, along the outer edge of the pot."));
    let with = with_lip(&mut stage.shapes, &pot, SPLIT, &own)?;
    let edge = Round(length, WIDTH, outer);
    let added = measure(&stage.shapes, &with)?.volume - measure(&stage.shapes, &pot)?.volume;
    stage.proof("Metal in the lip", added, "mm³", strip_volume(edge, -1.0, STRIP, height, draft));
    stage.tool("The lip alone", cut(&stage.shapes, &with, &[&pot])?)?;

    stage.step("Groove", format!("Cut into the rim of the lid with {room} mm room beside and above the lip."));
    let fitted = with_groove(&mut stage.shapes, &lid, SPLIT, &own, [room, room])?;
    let taken = measure(&stage.shapes, &lid)?.volume - measure(&stage.shapes, &fitted)?.volume;
    let wider = STRIP + room / draft.cos();
    stage.proof("Metal taken by the groove", taken, "mm³", strip_volume(edge, -1.0, wider, height + room, draft));
    let shared = shared_volume(&stage.shapes, &with, &fitted)?;
    stage.proof("Room that pot and lid both want", shared, "mm³", 0.0);
    stage.show("Pot", Look::Aluminium, with.clone())?;
    let turned = moved(&mut stage.shapes, &fitted, &flip)?;
    stage.show("Lid, turned over", Look::Red, turned)?;

    if pieces > 0 {
        stage.step("Pastilles", format!("{pieces} flat discs lie in the pot, in two layers."));
        let mut discs = Vec::new();
        for number in 0..pieces {
            let (column, row, layer) = (number % 5, number / 5 % 2, number / 10);
            let x = (f64::from(column) - 2.0) * 9.5 + 2.0 * f64::from(layer);
            let y = f64::from(row) * 10.0 - 5.0;
            let z = FLOOR + 4.5 * f64::from(layer);
            discs.push(rod(&mut stage.shapes, Vec3::new(x, y, z), Vec3::new(x, y, z + 4.0), 4.2)?);
        }
        stage.show("Pastilles", Look::Yellow, together(&discs)?)?;
    }

    stage.step("Slice", "The closed edge at the front, cut out and made five times as large.");
    // It is turned a quarter, so that its profile faces the front.
    let quarter = Matrix { x: Vec3::Y, y: -Vec3::X, z: Vec3::Z, origin: Vec3::ZERO };
    let with = moved(&mut stage.shapes, &with, &quarter)?;
    let fitted = moved(&mut stage.shapes, &fitted, &quarter)?;
    let edge = WIDTH / 2.0;
    let window = [Vec3::new(edge - WALL, -1.0, SPLIT - 2.0), Vec3::new(edge, 1.0, SPLIT + 7.0)];
    let slices =
        enlarged(&mut stage.shapes, &[&with, &fitted], window, 5.0, Vec3::new(-length / 2.0 - 15.0, -6.0, 0.0))?;
    stage.show("Slice of the pot", Look::Aluminium, slices[0].clone())?;
    stage.show("Slice of the lid", Look::Red, slices[1].clone())
}
