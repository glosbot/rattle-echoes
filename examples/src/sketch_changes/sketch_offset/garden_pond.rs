// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A model of a garden pond: water, a stone edge, a gravel path and an oval island.

use super::{OUTSIDE, drawn, nearest, plate};
use crate::draw::{at, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3,
    sketch::{Corners, Curve, CurveKind, Drawing, offset_both, offset_with},
    solid::sphere,
};

pub(super) const EXAMPLE: Example = Example {
    key: "garden_pond",
    name: "Garden pond model",
    about: "A small model for a garden plan. The bank of the pond is one smooth closed curve and the island an \
            ellipse. The stone edges and the gravel path are curves at a distance from these two.",
    look_at: "The orange wires above are the only curves that were drawn. Every edge of stone and path runs beside one \
              of them at the same distance all the way round.",
    variants: &["ellipses and splines", "to both sides at once"],
    settings: &[
        Setting::length("outside", "Stone edge outside the water line", 2.5, 1.0, 3.5),
        Setting::length("inside", "Stone edge over the water", 1.5, 0.5, 2.5),
        Setting::length("path", "Width of the gravel path", 5.0, 3.0, 7.0),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (outside, inside) = (values.number("outside")?, values.number("inside")?);
    let path = values.number("path")?;

    stage.step("Lawn", "A green base of 100 x 76 mm.");
    let ground = rounded_rectangle(at(-50.0, -38.0), at(50.0, 38.0), 8.0)?;
    let lawn = raise(&mut stage.shapes, &level(-4.0), &[ground], 4.0)?;
    stage.show("Lawn", Look::Green, lawn)?;

    stage.step("Drawing", "A closed smooth curve through eight places for the bank, and an ellipse for the island.");
    let mut drawing = Drawing::default();
    let places = [
        (-31.0, -6.0),
        (-18.0, -21.0),
        (4.0, -17.0),
        (24.0, -23.0),
        (33.0, -4.0),
        (22.0, 18.0),
        (0.0, 14.0),
        (-22.0, 22.0),
    ];
    let points = places.iter().map(|&(x, y)| drawing.point(at(x, y))).collect();
    let bank = add(&mut drawing, CurveKind::Fitted { points, closed: true, directions: [None, None] });
    let centre = drawing.point(at(11.0, -1.0));
    let island = add(&mut drawing, CurveKind::Ellipse { centre, major: at(9.0, 3.0), minor: 5.5, ends: None });
    let wire = drawn(&mut stage.shapes, &drawing, &[bank, island], 9.0, 0.6)?;
    stage.mark("Curves as drawn", wire)?;

    stage.step("Water", "The area between bank and island is water.");
    let water = plate(&mut stage.shapes, &drawing, &[bank, island], [0.0, 1.5])?;
    stage.show("Water", Look::Blue, water)?;

    stage.step("Stone edge", format!("Curves on both sides of the bank at once: {outside} mm out and {inside} mm in."));
    let [out, into] = offset_both(&mut drawing, &[bank], OUTSIDE, [outside, inside], Corners::Round)?;
    stage.proof("Stone edge outside the drawn bank", nearest(&drawing, &[bank], &out)?, "mm", outside);
    stage.proof("Stone edge inside the drawn bank", nearest(&drawing, &[bank], &into)?, "mm", inside);
    let stones = plate(&mut stage.shapes, &drawing, &[out.clone(), into].concat(), [0.0, 3.5])?;
    stage.show("Stone edge of the pond", Look::Grey, stones)?;

    stage.step("Path", format!("One more curve {path} mm further out bounds a gravel path."));
    let far = offset_with(&mut drawing, &[bank], OUTSIDE, outside + path, Corners::Round)?;
    stage.proof("Outer edge of the path", nearest(&drawing, &[bank], &far)?, "mm", outside + path);
    let gravel = plate(&mut stage.shapes, &drawing, &[out, far].concat(), [0.0, 1.0])?;
    stage.show("Gravel path", Look::Yellow, gravel)?;

    stage.step("Island", "A stone ring on both sides of the ellipse, and grass with a little tree inside.");
    let [around, inner] = offset_both(&mut drawing, &[island], OUTSIDE, [1.2, 1.2], Corners::Round)?;
    stage.proof("Island edge outside the ellipse", nearest(&drawing, &[island], &around)?, "mm", 1.2);
    let ring = plate(&mut stage.shapes, &drawing, &[around, inner.clone()].concat(), [1.5, 3.5])?;
    stage.show("Island edge", Look::White, ring)?;
    let grass = plate(&mut stage.shapes, &drawing, &inner, [1.5, 3.0])?;
    stage.show("Island grass", Look::Green, grass)?;
    let trunk = crate::draw::rod(&mut stage.shapes, at(11.0, -1.0) + up(3.0), at(11.0, -1.0) + up(6.0), 1.0)?;
    stage.show("Tree trunk", Look::Wood, trunk)?;
    let crown = sphere(&mut stage.shapes, at(11.0, -1.0) + up(8.5), 3.5)?;
    stage.show("Tree crown", Look::Green, crown)?;

    stage.step("Lilies", "Three lily leaves with a flower float on the water.");
    let mut leaves = Vec::new();
    let mut flowers = Vec::new();
    for (x, y) in [(-18.0, -6.0), (-12.0, 8.0), (-6.0, -8.0)] {
        leaves.push(crate::draw::rod(&mut stage.shapes, at(x, y) + up(1.5), at(x, y) + up(2.0), 3.0)?);
        flowers.push(sphere(&mut stage.shapes, at(x, y) + up(2.9), 0.9)?);
    }
    stage.show("Lily leaves", Look::Green, together(&leaves)?)?;
    stage.show("Flowers", Look::Red, together(&flowers)?)
}

fn up(z: f64) -> Vec3 {
    Vec3::new(0.0, 0.0, z)
}

fn add(drawing: &mut Drawing, kind: CurveKind) -> u32 {
    drawing.curves.push(Curve { kind, construction: false, reference: false });
    drawing.curves.len() as u32 - 1
}
