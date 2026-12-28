// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A low-poly fox: every limb is a row of rings of corners, joined by flat triangles.

use super::faceted::volume;
use super::low_poly::{Ring, block, gem, meadow, point, solid, tube};
use crate::draw::{dots, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{Result, Vec3, cut, intersect, join, measure};

pub(super) const EXAMPLE: Example = Example {
    key: "fox",
    name: "Low-poly fox",
    about: "A figure in the style of folded paper. Body, neck, head, legs, ears and tail are each given by rings of \
            corners; flat triangles between the rings are sewn into solids. Chest, tail tip and paws get their colours.",
    look_at: "Turn the head and lift the tail: every corner moves and the faces are sewn again. Switch on the corners to \
              see all that the operation was given.",
    variants: &["corners and faces given"],
    settings: &[
        Setting::angle("head", "Turn of the head towards you", 30.0, -10.0, 55.0),
        Setting::angle("tail", "Lift of the tail", 25.0, 0.0, 50.0),
        Setting::length("ears", "Height of the ears", 26.0, 16.0, 34.0),
        Setting::factor("width", "Width of the body", 1.0, 0.8, 1.25),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (turn, lift) = (-values.angle("head")?, values.number("tail")?);
    let (ears, wide) = (values.number("ears")?, values.number("width")?);
    // The head is drawn facing along x, then turned about the upright line through the end of the neck.
    let pivot = Vec3::new(60.0, 0.0, 124.0);
    let (s, c) = turn.sin_cos();
    let turned = |p: Vec3| pivot + Vec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z);
    let head_ring = |x: f64, z: f64, w: f64, h: f64| {
        let ring = Ring::across(x, z, 0.0, w, h);
        let side = Vec3::new(-s, c, 0.0) * w;
        Ring { centre: turned(ring.centre), side, up: ring.up }
    };

    stage.step("Body and neck", "Rings of six corners along the back and up to the head, sewn triangle by triangle.");
    let torso = [
        Ring::across(-60.0, 80.0, 0.0, 9.0 * wide, 11.0),
        Ring::across(-48.0, 82.0, 0.0, 22.0 * wide, 23.0),
        Ring::across(-20.0, 77.0, 0.0, 19.0 * wide, 19.0),
        Ring::across(14.0, 76.0, 0.0, 25.0 * wide, 28.0),
        Ring::across(36.0, 82.0, 15.0, 21.0 * wide, 27.0),
        Ring::across(50.0, 90.0, 35.0, 9.0 * wide, 14.0),
    ];
    let trunk = solid(&mut stage.shapes, &torso)?;
    let volume_trunk = measure(&stage.shapes, &trunk)?.volume;
    stage.proof("Body, against its faces", volume_trunk, "mm³", volume(&tube(&torso)));
    let neck = solid(
        &mut stage.shapes,
        &[
            Ring::across(30.0, 90.0, 50.0, 15.0, 17.0),
            Ring::across(48.0, 108.0, 55.0, 12.0, 14.0),
            Ring::across(62.0, 125.0, 40.0, 11.0, 12.0),
        ],
    )?;

    stage.step("Head", "Its rings are turned about the neck before they are sewn. The nose is a small black point.");
    let skull = [
        head_ring(-10.0, 2.0, 12.0, 12.0),
        head_ring(4.0, 6.0, 23.0, 19.0),
        head_ring(19.0, 3.0, 16.0, 13.0),
        head_ring(38.0, -3.0, 6.0, 6.0),
    ];
    let head = solid(&mut stage.shapes, &skull)?;
    let nose = [head_ring(38.0, -3.0, 6.0, 6.0), point(turned(Vec3::new(48.0, 0.0, -3.0)))];
    let nose = solid(&mut stage.shapes, &nose)?;
    let mut orange_parts = vec![trunk, neck, head];
    let mut black_parts = vec![nose];
    let mut eyes = Vec::new();
    for side in [1.0, -1.0] {
        let base = Vec3::new(3.0, 13.0 * side, 19.0);
        let tip = turned(Vec3::new(-6.0, 19.0 * side, 22.0 + ears));
        let middle = |share: f64| {
            let p = base + (Vec3::new(-6.0, 19.0 * side, 22.0 + ears) - base) * share;
            let size = 1.0 - share;
            (p, 9.0 * size, 9.0 * size)
        };
        let ring = |(p, x, y): (Vec3, f64, f64)| Ring {
            centre: turned(p),
            side: Vec3::new(c, s, 0.0) * x,
            up: Vec3::new(-s, c, 0.0) * y,
        };
        let lower = solid(&mut stage.shapes, &[ring((base, 9.0, 9.0)), ring(middle(0.65))])?;
        orange_parts.push(lower);
        black_parts.push(solid(&mut stage.shapes, &[ring(middle(0.65)), point(tip)])?);
        let eye = turned(Vec3::new(20.0, 13.0 * side, 11.0));
        eyes.push(gem(&mut stage.shapes, eye, 3.6)?);
    }

    stage.step("Legs", "Each leg is a tube of rings that lie flat: copper above, black below, with a paw.");
    for (x, y, back) in [(26.0, 13.0, 0.0), (26.0, -13.0, 8.0), (-38.0, 15.0, 0.0), (-38.0, -15.0, -6.0)] {
        let knee = Ring::flat(x + back * 0.4, y * wide, 44.0, 6.0, 5.5);
        let upper = [Ring::flat(x, y * wide, 78.0, 11.0, 9.0), knee];
        orange_parts.push(solid(&mut stage.shapes, &upper)?);
        let knee = Ring::flat(x + back * 0.4, y * wide, 44.0, 6.0, 5.5);
        let lower = [
            knee,
            Ring::flat(x + back, y * wide, 9.0, 4.0, 4.0),
            Ring::flat(x + back + 5.0, y * wide, 5.0, 9.0, 6.0),
            Ring::flat(x + back + 5.0, y * wide, 0.0, 10.0, 7.0),
        ];
        black_parts.push(solid(&mut stage.shapes, &lower)?);
    }

    stage.step("Tail", "It rises in three bends; the last ring carries the white tip.");
    let mut place = Vec3::new(-52.0, 0.0, 82.0);
    let mut rings = Vec::new();
    let sizes = [(0.0, 7.0), (24.0, 15.0), (24.0, 18.0), (20.0, 13.0)];
    for (number, (long, wide)) in (0..).zip(sizes) {
        let slope = (lift * f64::from(number) / 2.0).to_radians();
        place = place + Vec3::new(-slope.cos(), 0.0, slope.sin()) * long;
        rings.push(Ring::across(place.x, place.z, -slope.to_degrees(), wide, wide));
    }
    let tail = solid(&mut stage.shapes, &rings)?;
    let end = place + Vec3::new(-(lift * 1.8).to_radians().cos(), 0.0, (lift * 1.8).to_radians().sin()) * 28.0;
    let last = rings.pop().unwrap_or_else(|| point(place));
    let tip = [last, point(end)];
    let white_tip = solid(&mut stage.shapes, &tip)?;
    let tip_volume = measure(&stage.shapes, &white_tip)?.volume;
    stage.proof("Tail tip, against its faces", tip_volume, "mm³", volume(&tube(&tip)));
    orange_parts.push(tail);

    stage.step("Colours", "A block of corners takes the chest out of the copper body; the eyes are pressed in.");
    let orange = join(&stage.shapes, &orange_parts.iter().collect::<Vec<_>>())?;
    let bib = block(&mut stage.shapes, Vec3::new(38.0, -40.0, 50.0), Vec3::new(70.0, 40.0, 92.0))?;
    let chest = intersect(&stage.shapes, &orange, &bib)?;
    let fur = cut(&stage.shapes, &orange, &[&bib, &eyes[0], &eyes[1]])?;
    stage.show("Fur", Look::Copper, fur)?;
    stage.show("Chest", Look::White, chest)?;
    stage.show("Tail tip", Look::White, white_tip)?;
    stage.show("Paws, ear tips and nose", Look::Black, together(&black_parts)?)?;
    stage.show("Eyes", Look::Black, together(&eyes)?)?;

    stage.step("Meadow", "A flat stone of eight corners for the fox to stand on.");
    let ground = meadow(&mut stage.shapes)?;
    stage.show("Meadow", Look::Green, ground)?;
    let mut corners = Vec::new();
    for ring in torso.iter().chain(&skull).chain(&rings) {
        corners.extend(ring.corners());
    }
    let corners = dots(&mut stage.shapes, &corners, 2.5)?;
    stage.tool("Corners of body, head and tail", corners)
}
