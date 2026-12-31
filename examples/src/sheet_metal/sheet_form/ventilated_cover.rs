// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The cover of a cabinet: four walls, rows of louvres, a bead, two collars and a perforated field, all from one sheet.

use crate::draw::{at, line, rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Corner, CornerRelief, Flange, Form, FormKind, Punch, Rule, Sheet, rows};
use echoes_kernel::{Frame, Matrix, Result, Vec2, Vec3, curve::Segment, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "ventilated_cover",
    name: "Ventilated cabinet cover",
    about: "The cover of a control cabinet, punched and pressed while flat and then bent: louvres let warm air out, a \
            bead stiffens the middle, two collars give a screw thread something to hold, and a perforated field lets the \
            air in.",
    look_at: "Change the number and the height of the louvres, and the angle and height of the four walls. The flat \
              pattern beside the cover shows the holes, the borders of the pressed forms and the bend lines.",
    variants: &["louvre, bead, dome, bridge, dimple, collar", "punches, one by one and in rows"],
    settings: &[
        Setting::count("louvres", "Number of louvres", 4, 3, 5),
        Setting::length("rise", "Height of the louvres", 4.5, 3.0, 6.0),
        Setting::length("height", "Height of the walls", 24.0, 14.0, 36.0),
        Setting::angle("angle", "Angle of the walls", 90.0, 60.0, 90.0),
    ],
    build,
};

const LONG: f64 = 240.0;
const WIDE: f64 = 170.0;
const T: f64 = 1.2;
const LOUVRE: [f64; 2] = [80.0, 10.0];
const BEAD: [f64; 3] = [140.0, 12.0, 3.0];
const COLLAR: [f64; 3] = [4.0, 1.2, 4.0];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, rise) = (values.count("louvres")?, values.number("rise")?);
    let rule = Rule::new(T);

    stage.step("Blank", "A flat sheet of 240 x 170 x 1.2 mm.");
    let flat = Sheet::flat(&rule, &Frame::WORLD, &[rectangle(at(0.0, 0.0), at(LONG, WIDE))?])?;

    stage.step("Punch", "A field of round holes in shifted rows lets air in.");
    let places = rows(Vec2::new(164.0, 82.0), Vec2::new(1.0, 0.0), [20.0, 17.0], [3, 4], true)?;
    let punched = flat.punch(&Punch::Round { radius: 5.5 }, &places, Vec2::new(1.0, 0.0))?;
    let lost = flat.flat_pattern()?.area - punched.flat_pattern()?.area;
    stage.proof("Area punched out", lost, "mm²", places.len() as f64 * PI * 30.25);

    stage.step("Press", "Louvres over slits, one long bead and two collars are pressed out of the upper side.");
    let gap = 112.0 / f64::from(count - 1);
    let mut forms: Vec<Form> = (0..count)
        .map(|i| Form {
            panel: 0,
            at: Vec2::new(66.0, 24.0 + gap * f64::from(i)),
            along: Vec2::new(1.0, 0.0),
            up: true,
            kind: FormKind::Louvre { length: LOUVRE[0], width: LOUVRE[1], height: rise },
        })
        .collect();
    let bead = FormKind::Bead { length: BEAD[0], width: BEAD[1], height: BEAD[2] };
    forms.push(Form { panel: 0, at: Vec2::new(132.0, 85.0), along: Vec2::new(0.0, 1.0), up: true, kind: bead });
    for x in [168.0, 208.0] {
        let kind = FormKind::Collar { radius: COLLAR[0], wall: COLLAR[1], height: COLLAR[2] };
        forms.push(Form { panel: 0, at: Vec2::new(x, 32.0), along: Vec2::new(1.0, 0.0), up: true, kind });
    }
    let pressed = punched.press(&forms)?;
    // One louvre alone on the blank, to compare its volume with the formula
    let one = flat.press(&forms[..1])?.body(&mut stage.shapes)?;
    let none = flat.body(&mut stage.shapes)?;
    let grown = measure(&stage.shapes, &one)?.volume - measure(&stage.shapes, &none)?.volume;
    stage.proof("Volume added by one louvre", grown, "mm³", louvre(rise));
    let plain = punched.body(&mut stage.shapes)?;
    stage.before("Punched blank", plain)?;

    stage.step(
        "Walls",
        "A flange at each of the four edges, turned down, with corners that meet and no extra cut at them.",
    );
    let wall = Flange { angle: -values.angle("angle")?, ..Flange::new(values.number("height")?) };
    let outer = [
        Vec2::new(LONG / 2.0, 0.0),
        Vec2::new(LONG, WIDE / 2.0),
        Vec2::new(LONG / 2.0, WIDE),
        Vec2::new(0.0, WIDE / 2.0),
    ];
    let chosen = outer.iter().map(|point| pressed.edge_at(*point)).collect::<Result<Vec<_>>>()?;
    let cover = pressed.flanges(&chosen, &wall, Some(Corner::Meet { gap: 0.5 }), CornerRelief::Plain)?;
    let body = cover.body(&mut stage.shapes)?;
    stage.show("Cover", Look::Blue, body)?;

    stage.step("Flat pattern", "The blank as it leaves the punching machine, with the lines where it is bent.");
    let off = Vec3::new(LONG + 90.0, 0.0, -30.0);
    let blank = cover.flat_body(&mut stage.shapes)?;
    let blank = moved(&mut stage.shapes, &blank, &Matrix { origin: off, ..Matrix::IDENTITY })?;
    stage.show("Flat pattern", Look::Aluminium, blank)?;
    let pattern = cover.flat_pattern()?;
    let lift = off + Vec3::Z * (T + 0.4);
    let bends: Vec<&Segment> = pattern.lines.iter().flat_map(|bend| &bend.middle).collect();
    let marks = |pieces: &[&Segment]| -> Result<Vec<Segment>> {
        pieces.iter().map(|piece| line(piece.start_point() + lift, piece.end_point() + lift)).collect()
    };
    let bends = wires(&mut stage.shapes, &marks(&bends)?, 1.2)?;
    stage.show("Bend lines", Look::Red, bends)?;
    // The straight pieces of the borders of the forms
    let straight = |piece: &&Segment| matches!(piece.curve, echoes_kernel::curve::Curve::Line { .. });
    let borders: Vec<&Segment> = pattern.forms.iter().flatten().map(|(_, piece)| piece).filter(straight).collect();
    let borders = wires(&mut stage.shapes, &marks(&borders)?, 1.0)?;
    stage.show("Borders of the forms", Look::Black, borders)
}

/// Part of a circle of radius r above the height a, and of a ball.
fn segment(r: f64, a: f64) -> f64 {
    r * r * (a / r).acos() - a * (r * r - a * a).sqrt()
}

fn cap(r: f64, a: f64) -> f64 {
    PI * (r - a).powi(2) * (2.0 * r + a) / 3.0
}

/// What a round shell of this half width and height adds: for each millimetre of its length, and at its two ends together.
fn arch(half: f64, height: f64) -> [f64; 2] {
    let a = (half * half - height * height) / (2.0 * height);
    let r = a + height;
    [segment(r, a) - segment(r - T, a - T), cap(r, a) - cap(r - T, a - T)]
}

/// A louvre is half of such a shell.
fn louvre(rise: f64) -> f64 {
    let [along, ends] = arch(LOUVRE[1], rise);
    (along * (LOUVRE[0] - 2.0 * LOUVRE[1]) + ends) / 2.0
}
