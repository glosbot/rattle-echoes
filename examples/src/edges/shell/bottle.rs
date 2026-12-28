// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A bottle: a turned solid with shoulder and neck, hollowed out through its mouth.

use super::{back_half, chosen, turned};
use crate::draw::{arc, at, border, line};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Result, Vec3, cut,
    face::{Shell, shell},
    measure, moved,
    sketch::Border,
};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_3, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "bottle",
    name: "Bottle",
    about: "A bottle is first drawn and turned as a solid. Then the shell operation hollows it out in one step: the face \
            of the mouth is taken away and all others become a wall of the same thickness. The green bottle is cut open \
            so that you see the wall.",
    look_at: "Follow the wall from the base over the shoulder into the neck: flat, cylinder, ring, cone and ring again. \
              The small rounding at the base stays outside, but inside it has vanished into a sharp corner, because the \
              wall is thicker than its radius. Make the shoulder round or flat.",
    variants: &[
        "flat faces, one or more openings",
        "round faces: cylinder, cone, ball, ring",
        "roundings that vanish inside",
    ],
    settings: &[
        Setting::length("wall", "Thickness of the wall", 2.0, 1.6, 3.0),
        Setting::length("shoulder", "Radius of the shoulder", 14.0, 8.0, 18.0),
        Setting::length("height", "Height of the straight part", 55.0, 35.0, 70.0),
    ],
    build,
};

/// Radius of the body and of the neck, the small rounding at the base and the wide one below the neck.
const RADIUS: f64 = 26.0;
const NECK: f64 = 9.0;
const BASE: f64 = 1.5;
const THROAT: f64 = 9.0;
/// How steep the shoulder ends, as the angle of its normal, and the straight neck.
const STEEP: f64 = FRAC_PI_3;
const COLLAR: f64 = 14.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let wall = values.number("wall")?;
    let form = Form { shoulder: values.number("shoulder")?, straight: values.number("height")? };
    let top = form.top();

    stage.step("Solid bottle", "An outline of straight lines and arcs, turned all around. The base edge is rounded.");
    let solid = turned(&mut stage.shapes, form.outline(0.0, top)?)?;
    stage.before("Solid bottle", solid.clone())?;

    stage.step(
        "Hollow out",
        format!("The mouth is taken away, and all other faces become a wall of {wall} mm that reaches into the solid."),
    );
    let (parts, mouth) = chosen(&stage.shapes, &solid, |c| (c.z - top).abs() < 0.1)?;
    let step = Shell { open: &mouth, inside: wall, ..Shell::default() };
    let hollow = shell(&mut stage.shapes, &solid, &parts, &step)?;

    // The same wall drawn a second time, as two outlines moved by the thickness, gives the same volume.
    let inner = turned(&mut stage.shapes, form.outline(-wall, top + 5.0)?)?;
    let drawn = cut(&stage.shapes, &solid, &[&inner])?;
    let drawn = measure(&stage.shapes, &drawn)?.volume;
    stage.proof("Volume of the glass", measure(&stage.shapes, &hollow)?.volume, "mm³", drawn);

    stage.step("Cut open", "One bottle whole and, in front of it to the right, the back half of the same one.");
    let half = back_half(&mut stage.shapes, &hollow)?;
    let whole = placed(stage, &hollow, Vec3::new(-2.0 * RADIUS - 12.0, 0.0, 0.0))?;
    stage.show("Bottle", Look::Clear, whole)?;
    stage.show("Bottle, cut open", Look::Green, half)
}

fn placed(stage: &mut Stage, body: &Body, place: Vec3) -> Result<Body> {
    moved(&mut stage.shapes, body, &Matrix { origin: place, ..Matrix::IDENTITY })
}

struct Form {
    shoulder: f64,
    straight: f64,
}

impl Form {
    /// Height of the mouth.
    fn top(&self) -> f64 {
        self.neck().1 + COLLAR
    }

    /// Where the straight neck begins: the end of the wide rounding.
    fn neck(&self) -> (f64, f64) {
        let (sine, cosine) = STEEP.sin_cos();
        // The cone goes from the shoulder to the place where the rounding of the throat takes it over.
        let from = at(RADIUS - self.shoulder * (1.0 - cosine), self.straight + self.shoulder * sine);
        let to = NECK + THROAT * (1.0 - cosine);
        let rise = (from.x - to) / sine * cosine;
        (to, from.y + rise + THROAT * sine)
    }

    /// The outline moved by `by` outwards (inwards when it is negative), from the axis up to `top`.
    fn outline(&self, by: f64, top: f64) -> Result<Border> {
        let (sine, cosine) = STEEP.sin_cos();
        let shoulder = at(RADIUS - self.shoulder, self.straight);
        let (rise_to, throat_top) = self.neck();
        let throat = at(rise_to + THROAT * cosine, throat_top);
        let normal = at(cosine, sine);
        let cone_low = at(shoulder.x, shoulder.y) + normal * (self.shoulder + by);
        let cone_high = throat - normal * (THROAT - by);
        let rounded = BASE + by > 0.01;
        let corner = if rounded { at(RADIUS - BASE, -by) } else { at(RADIUS + by, -by) };
        let low = if rounded { at(RADIUS + by, BASE) } else { corner };
        let mut pieces = vec![line(at(0.0, -by), corner)?];
        if rounded {
            pieces.push(arc(at(RADIUS - BASE, BASE), BASE + by, -FRAC_PI_2, 0.0));
        }
        pieces.extend([
            line(low, at(RADIUS + by, self.straight))?,
            arc(shoulder, self.shoulder + by, 0.0, STEEP),
            line(cone_low, cone_high)?,
            arc(throat, THROAT - by, PI, PI + STEEP).reversed(),
            line(at(NECK + by, throat.y), at(NECK + by, top))?,
            line(at(NECK + by, top), at(0.0, top))?,
            line(at(0.0, top), at(0.0, -by))?,
        ]);
        Ok(border(pieces))
    }
}
