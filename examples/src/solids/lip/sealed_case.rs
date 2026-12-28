// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A watertight case: the groove is cut deeper than the lip is high, and a soft seal lies in the room that is left.

use super::shared::{Round, enlarged, shared_volume, strip_volume, with_groove, with_lip};
use crate::draw::{at, block, level, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Body, Matrix, Result, Shapes, Vec3, cut, join, measure, moved, plastic::Lip, sketch::Border};

pub(super) const EXAMPLE: Example = Example {
    key: "sealed_case",
    name: "Watertight case with a seal",
    about: "A case for things that must stay dry. A lip runs along the opening of the lower half. The groove of the lid \
            is deeper than the lip is high, and in that room lies a soft seal that the lip presses on.",
    look_at: "The red seal floats above its lip. The lid lies turned over at the back, with its deep groove up. The \
              piece on the left is a slice through the closed joint with the seal, enlarged.",
    variants: &["lip along a rim", "groove for a lip, with clearance"],
    settings: &[
        Setting::length("seal", "Thickness of the seal", 1.5, 0.8, 2.0),
        Setting::length("beside", "Room beside the lip", 0.3, 0.1, 0.6),
        Setting::length("width", "Width of the lip", 2.4, 1.6, 3.0),
        Setting::length("lift", "How high the seal floats", 12.0, 0.0, 25.0),
    ],
    build,
};

const SIZE: [f64; 2] = [76.0, 50.0];
const CORNER: f64 = 12.0;
const WALL: f64 = 6.0;
const SPLIT: f64 = 18.0;
const TOP: f64 = 29.0;
const FLOOR: f64 = 3.0;
const HIGH: f64 = 3.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (seal, beside) = (values.number("seal")?, values.number("beside")?);
    let (width, lift) = (values.number("width")?, values.number("lift")?);
    let own = Lip { outside: false, edges: None, width, height: HIGH, draft: 0.0 };
    let [a, b] = SIZE;
    let (low, high) = (at(-a / 2.0, -b / 2.0), at(a / 2.0, b / 2.0));
    let inset = Vec3::new(WALL, WALL, 0.0);
    let opening = Round(a - 2.0 * WALL, b - 2.0 * WALL, CORNER - WALL);

    stage.step("Case", format!("Two shells of {a} x {b} mm with thick walls of {WALL} mm, for the lip and the seal."));
    let outline = rounded_rectangle(low, high, CORNER)?;
    let inner = rounded_rectangle(low + inset, high - inset, CORNER - WALL)?;
    let lower = shell(&mut stage.shapes, &outline, &inner, [0.0, SPLIT], [FLOOR, SPLIT + 1.0])?;
    let upper = shell(&mut stage.shapes, &outline, &inner, [SPLIT, TOP], [SPLIT - 1.0, TOP - FLOOR])?;
    // Ears for two latches at the front, one above the other.
    let lower = eared(&mut stage.shapes, lower, SPLIT - 6.0)?;
    let upper = eared(&mut stage.shapes, upper, SPLIT)?;

    stage.step("Lip", format!("{width} mm wide and {HIGH} mm high along the opening of the lower half."));
    let with = with_lip(&mut stage.shapes, &lower, SPLIT, &own)?;
    stage.before("Lower half without lip", lower.clone())?;
    let added = measure(&stage.shapes, &with)?.volume - measure(&stage.shapes, &lower)?.volume;
    stage.proof("Plastic in the lip", added, "mm³", strip_volume(opening, 1.0, width, HIGH, 0.0));

    stage.step("Groove", format!("In the lid: {beside} mm wider than the lip and {seal} mm deeper, for the seal."));
    let fitted = with_groove(&mut stage.shapes, &upper, SPLIT, &own, [beside, seal])?;
    let taken = measure(&stage.shapes, &upper)?.volume - measure(&stage.shapes, &fitted)?.volume;
    let expected = strip_volume(opening, 1.0, width + beside, HIGH + seal, 0.0);
    stage.proof("Plastic taken by the groove", taken, "mm³", expected);
    let groove = cut(&stage.shapes, &upper, &[&fitted])?;

    stage.step("Seal", format!("A soft ring as wide as the lip and {seal} mm thick. It rests on the end of the lip."));
    let grown = Vec3::new(width, width, 0.0);
    let around = rounded_rectangle(low + inset - grown, high - inset + grown, CORNER - WALL + width)?;
    let ring = shell(&mut stage.shapes, &around, &inner, [SPLIT + HIGH, SPLIT + HIGH + seal], [SPLIT, TOP])?;
    let volume = measure(&stage.shapes, &ring)?.volume;
    stage.proof("Rubber in the seal", volume, "mm³", (opening.grown(width) - opening.grown(0.0)) * seal);
    let shared = shared_volume(&stage.shapes, &fitted, &with)?;
    stage.proof("Room that lid and lower half both want", shared, "mm³", 0.0);
    let shared = shared_volume(&stage.shapes, &fitted, &ring)?;
    stage.proof("Room that lid and seal both want", shared, "mm³", 0.0);

    stage.step("Contents", "A foam insert in the lower half holds two lenses.");
    let gap = Vec3::new(0.5, 0.5, 0.0);
    let foam = rounded_rectangle(low + inset + gap, high - inset - gap, 5.5)?;
    let foam = raise(&mut stage.shapes, &level(FLOOR), &[foam], 9.0)?;
    let mut nests = Vec::new();
    let mut lenses = Vec::new();
    for x in [-15.0, 15.0] {
        let (from, to) = (Vec3::new(x, 0.0, FLOOR + 3.0), Vec3::new(x, 0.0, FLOOR + 14.0));
        nests.push(rod(&mut stage.shapes, from, to, 12.0)?);
        lenses.push(rod(&mut stage.shapes, from, from + Vec3::Z * 9.0, 11.5)?);
    }
    let foam = cut(&stage.shapes, &foam, &nests.iter().collect::<Vec<_>>())?;
    stage.show("Lower half", Look::Black, with.clone())?;
    stage.show("Foam", Look::Grey, foam)?;
    stage.show("Lenses", Look::Clear, together(&lenses)?)?;
    let up = Matrix { origin: Vec3::Z * lift, ..Matrix::IDENTITY };
    let floating = moved(&mut stage.shapes, &ring, &up)?;
    stage.show("Seal", Look::Red, floating)?;
    let flip = Matrix { x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z, origin: Vec3::new(0.0, b + 14.0, TOP) };
    let turned = moved(&mut stage.shapes, &fitted, &flip)?;
    stage.show("Lid, turned over", Look::Yellow, turned)?;
    let turned = moved(&mut stage.shapes, &groove, &flip)?;
    stage.tool("What the groove takes away", turned)?;

    stage.step(
        "Slice",
        "The closed joint at a side wall with the seal in it, cut out and made four and a half times as large.",
    );
    let x = a / 2.0;
    let window = [Vec3::new(x - WALL, -1.0, SPLIT - 2.0), Vec3::new(x, 1.0, SPLIT + HIGH + 3.5)];
    let to = Vec3::new(-x - 20.0, -6.0, 0.0);
    let slices = enlarged(&mut stage.shapes, &[&with, &ring, &fitted], window, 4.5, to)?;
    stage.show("Slice of the lower half", Look::Black, slices[0].clone())?;
    stage.show("Slice of the seal", Look::Red, slices[1].clone())?;
    stage.show("Slice of the lid", Look::Yellow, slices[2].clone())
}

/// A rounded box between two heights, hollow between two other heights.
fn shell(
    shapes: &mut Shapes,
    outline: &Border,
    inner: &Border,
    [from, to]: [f64; 2],
    [start, end]: [f64; 2],
) -> Result<Body> {
    let whole = raise(shapes, &level(from), std::slice::from_ref(outline), to - from)?;
    let hollow = raise(shapes, &level(start), std::slice::from_ref(inner), end - start)?;
    cut(shapes, &whole, &[&hollow])
}

/// The half with two small blocks on its front wall, from this height up.
fn eared(shapes: &mut Shapes, half: Body, z: f64) -> Result<Body> {
    let front = -SIZE[1] / 2.0;
    let mut pieces = vec![half];
    for x in [-20.0, 20.0] {
        pieces.push(block(shapes, Vec3::new(x - 6.0, front - 3.0, z), Vec3::new(x + 6.0, front + 1.0, z + 6.0))?);
    }
    join(shapes, &pieces.iter().collect::<Vec<_>>())
}
