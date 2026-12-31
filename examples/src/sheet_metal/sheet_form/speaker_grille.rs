// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The grille of a loudspeaker: a perforated disc of holes, a frame of beads, a dome and four sunk screws.

use crate::draw::{at, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Form, FormKind, Punch, Rule, Sheet, rows};
use echoes_kernel::solid::{End, cone};
use echoes_kernel::{Frame, Result, Vec2, Vec3, join, measure};
use std::f64::consts::{FRAC_PI_3, FRAC_PI_4, PI};

pub(super) const EXAMPLE: Example = Example {
    key: "speaker_grille",
    name: "Loudspeaker grille",
    about: "A square sheet covers a loudspeaker. Rows of holes in a round field let the sound through, a dome keeps the \
            middle away from the cone, four beads make a stiff frame, and the screws sit sunk in dimples.",
    look_at: "The grille floats above the loudspeaker: lower it with the last setting. Change the shape of the punch, the \
              step between the holes, and the height of the beads and of the dome.",
    variants: &["louvre, bead, dome, bridge, dimple, collar", "punches, one by one and in rows"],
    settings: &[
        Setting::choice("punch", "Shape of the holes", &["round", "hexagon", "square"]),
        Setting::length("step", "Step between the holes", 9.0, 8.0, 12.0),
        Setting::length("bead", "Height of the beads", 2.5, 1.5, 3.5),
        Setting::length("dome", "Height of the dome", 5.0, 3.0, 8.0),
        Setting::length("lift", "Lift of the grille", 45.0, 0.0, 70.0),
    ],
    build,
};

/// Half the width of the sheet, its thickness, the radius of the field of holes, and the place of the screws.
const HALF: f64 = 80.0;
const T: f64 = 1.0;
const FIELD: f64 = 54.0;
const SCREW: f64 = 66.0;
/// Radius of the dome where it leaves the sheet.
const DOME: f64 = 16.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let lift = values.number("lift")?;
    let place = Frame { origin: Vec3::Z * lift, ..Frame::WORLD };
    let x = Vec2::new(1.0, 0.0);

    stage.step("Sheet", "A flat square of 160 mm with round corners, 1 mm thick.");
    let outline = rounded_rectangle(at(-HALF, -HALF), at(HALF, HALF), 12.0)?;
    let flat = Sheet::flat(&Rule::new(T), &place, &[outline])?;

    stage.step("Punch", "Shifted rows of holes. Those outside of the round field and those in the dome are left out.");
    let step = values.number("step")?;
    let (punch, area) = match values.choice("punch")? {
        "hexagon" => (Punch::Regular { sides: 6, radius: 2.6 }, 6.0 * 2.6 * 2.6 * FRAC_PI_3.tan() / 3.0),
        "square" => (Punch::Rectangle { length: 4.8, width: 4.8, corner: 0.0 }, 4.8 * 4.8),
        _ => (Punch::Round { radius: 2.8 }, PI * 2.8 * 2.8),
    };
    let up = step * FRAC_PI_3.sin();
    // An even row goes through the middle
    let first = Vec2::new(-8.0 * step, -8.0 * up);
    let mut places = rows(first, x, [step, up], [17, 17], true)?;
    places.retain(|p| (DOME + 5.0..FIELD).contains(&p.length()));
    let punched = flat.punch(&punch, &places, x)?;
    let lost = flat.flat_pattern()?.area - punched.flat_pattern()?.area;
    stage.proof("Area punched out", lost, "mm²", places.len() as f64 * area);

    stage.step("Press", "Four beads and the dome rise from the sheet, four dimples with holes go down.");
    let (bead, dome) = (values.number("bead")?, values.number("dome")?);
    let mut forms = Vec::new();
    for (at, along) in [(Vec2::new(0.0, SCREW), x), (Vec2::new(SCREW, 0.0), Vec2::new(0.0, 1.0))] {
        for at in [at, -at] {
            let kind = FormKind::Bead { length: 100.0, width: 9.0, height: bead };
            forms.push(Form { panel: 0, at, along, up: true, kind });
        }
    }
    let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(x, y)| Vec2::new(x, y) * SCREW);
    for at in corners {
        let kind = FormKind::Dimple { radius: 6.5, height: 2.5, angle: FRAC_PI_4, hole: 2.2 };
        forms.push(Form { panel: 0, at, along: x, up: false, kind });
    }
    let rounded = FormKind::Bead { length: 2.0 * DOME, width: 2.0 * DOME, height: dome };
    let rounded = Form { panel: 0, at: Vec2::ZERO, along: x, up: true, kind: rounded };
    // The dome alone on the blank, to compare its volume with the formula
    let one = flat.press(&[rounded])?.body(&mut stage.shapes)?;
    let none = flat.body(&mut stage.shapes)?;
    let grown = measure(&stage.shapes, &one)?.volume - measure(&stage.shapes, &none)?.volume;
    stage.proof("Volume added by the dome", grown, "mm³", shell(dome));
    forms.push(rounded);
    let grille = punched.press(&forms)?.body(&mut stage.shapes)?;
    stage.show("Grille", Look::Steel, grille)?;

    stage.step("Loudspeaker", "The loudspeaker and the screws that hold the grille.");
    speaker(stage)?;
    let mut screws = Vec::new();
    for p in corners {
        // The head lies in the dimple, 0.3 mm above its inner side
        let z = lift + T - 2.5 + 0.3;
        let at = |z: f64| Vec3::new(p.x, p.y, z);
        let head =
            cone(&mut stage.shapes, End { centre: at(z), radius: 2.0 }, End { centre: at(z + 2.0), radius: 4.0 })?;
        let shank = rod(&mut stage.shapes, at(z - 12.0), at(z), 2.0)?;
        screws.push(join(&stage.shapes, &[&head, &shank])?);
    }
    let screws = together(&screws)?;
    stage.show("Screws", Look::Brass, screws)
}

/// What the dome adds: the cap of its outer ball above the sheet, less that of its inner ball above the far side.
fn shell(height: f64) -> f64 {
    let a = (DOME * DOME - height * height) / (2.0 * height);
    let r = a + height;
    let cap = |r: f64, a: f64| PI * (r - a).powi(2) * (2.0 * r + a) / 3.0;
    cap(r, a) - cap(r - T, a - T)
}

/// A basket with a cone, a cap in its middle and the magnet behind.
fn speaker(stage: &mut Stage) -> Result<()> {
    let up = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let shapes = &mut stage.shapes;
    let rim = rod(shapes, Vec3::Z * -12.0, Vec3::Z * -5.0, 60.0)?;
    let basket = cone(shapes, up(-45.0, 28.0), up(-12.0, 54.0))?;
    let hollow = cone(shapes, up(-32.0, 14.0), up(-4.0, 54.0))?;
    let basket = echoes_kernel::cut(shapes, &join(shapes, &[&rim, &basket])?, &[&hollow])?;
    let cap = cone(shapes, up(-32.0, 13.9), up(-22.0, 9.0))?;
    let magnet = rod(shapes, Vec3::Z * -65.0, Vec3::Z * -45.0, 36.0)?;
    stage.show("Basket and cone", Look::Black, basket)?;
    stage.show("Dust cap", Look::Red, cap)?;
    stage.show("Magnet", Look::Grey, magnet)
}
