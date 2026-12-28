// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A waving flag printed on its front, once as drawn and once turned around.

use super::front::arrows;
use crate::draw::{arc, at, border, level, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, measure, moved,
    solid::{Extrude, extrude, sphere},
    surface::{reverse, thicken},
};
use std::f64::consts::FRAC_PI_3;

pub(super) const EXAMPLE: Example = Example {
    key: "flag",
    name: "Waving flag, printed on its front",
    about: "A flag is drawn as one waving surface. The red print is laid onto its front and the white cloth onto its \
            back, both as thin layers. Turning the surface around first swaps the two, without moving anything.",
    look_at: "The same waving surface twice. The arrows stand on its front, and the red layer follows them: left \
              towards you, right away behind the flag, so that the right flag shows its white side.",
    variants: &["the other side becomes the front"],
    settings: &[
        Setting::length("wave", "Radius of the waves", 70.0, 55.0, 95.0),
        Setting::length("height", "Height of the flag", 130.0, 90.0, 160.0),
        Setting::length("layer", "Thickness of each layer", 2.0, 1.0, 4.0),
        Setting::switch("turn", "Turn the left flag around too", false),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let wave = values.number("wave")?;
    let height = values.number("height")?;
    let layer = values.number("layer")?;
    let both = values.is_on("turn")?;

    stage.step("Draw the flag", "Three arcs that bulge in turn, pulled up to one waving surface without thickness.");
    // Each arc spans 60 degrees, so its ends lie one radius apart.
    let rise = wave * FRAC_PI_3.sin();
    let path = border((0..3).map(|i| {
        let middle = wave * (f64::from(i) + 0.5);
        if i == 1 {
            arc(at(middle, rise), wave, 4.0 * FRAC_PI_3, 5.0 * FRAC_PI_3)
        } else {
            arc(at(middle, -rise), wave, 2.0 * FRAC_PI_3, FRAC_PI_3)
        }
    }));
    let up = Extrude { place: level(100.0), borders: &[path], start: 0.0, end: height, taper: [0.0; 2], solid: false };
    let drawn = extrude(&mut stage.shapes, &up)?;

    stage.step("Turn it around", "A second flag gets the other side of the same surface as its front.");
    let turned = reverse(&drawn)?;
    let left = if both { &turned } else { &drawn };

    stage.step(
        "Print and cloth",
        "The print is thickened from the surface towards its front, the cloth from the surface turned once more.",
    );
    let angle = FRAC_PI_3 * wave * height * layer;
    // Two arcs bend one way and one the other way, so the two layers differ by one arc's worth of bend.
    let bend = FRAC_PI_3 * height * layer * layer / 2.0;
    let apart = 3.0 * wave + 110.0;
    for (name, x, sheet) in [("Left", 0.0, left), ("Right", apart, &turned)] {
        let print = thicken(&mut stage.shapes, sheet, layer, false)?;
        let cloth = reverse(sheet)?;
        let cloth = thicken(&mut stage.shapes, &cloth, layer, false)?;
        let size = measure(&stage.shapes, &print)?.volume;
        let is_drawn = name == "Left" && !both;
        // As drawn the front looks along -y, where the middle arc gets longer and the other two get shorter.
        let expected = 3.0 * angle + if is_drawn { -bend } else { bend };
        stage.proof(format!("Volume of the print, {} flag", name.to_lowercase()), size, "mm³", expected);
        let print = beside(stage, &print, x)?;
        stage.show(format!("{name} print"), Look::Red, print)?;
        let cloth = beside(stage, &cloth, x)?;
        stage.show(format!("{name} cloth"), Look::White, cloth)?;

        let shown = beside(stage, sheet, x)?;
        let places: Vec<Vec3> = [0.5, 1.5, 2.5]
            .iter()
            .flat_map(|i| [0.2, 0.96].map(|up| Vec3::new(x + wave * i, 0.0, 100.0 + height * up)))
            .collect();
        let points = arrows(&mut stage.shapes, &shown, &places, 80.0, 4.0)?;
        stage.show(format!("{name} front"), Look::Yellow, points)?;

        let pole = rod(&mut stage.shapes, Vec3::new(x - 6.0, 0.0, 0.0), Vec3::new(x - 6.0, 0.0, 112.0 + height), 4.5)?;
        let knob = sphere(&mut stage.shapes, Vec3::new(x - 6.0, 0.0, 119.0 + height), 8.0)?;
        let foot = rod(&mut stage.shapes, Vec3::new(x - 6.0, 0.0, -10.0), Vec3::new(x - 6.0, 0.0, 0.0), 32.0)?;
        stage.show(format!("{name} pole"), Look::Aluminium, together(&[pole])?)?;
        stage.show(format!("{name} knob"), Look::Brass, knob)?;
        stage.show(format!("{name} foot"), Look::Grey, foot)?;
    }
    Ok(())
}

fn beside(stage: &mut Stage, body: &Body, x: f64) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: Vec3::X * x, ..Matrix::IDENTITY })
}
