// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A rack with three wire hooks: each hook is a circle and lines, trimmed, joined into one curve and split again.

use super::{BREAK, JOIN, TRIM, curve_at, curves, outside};
use crate::draw::{at, raise, rod, rounded_rectangle, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    sketch::{
        Drawing,
        edit::{join, split, trim},
        shapes::{arc_by_centre, circle, line as stroke},
    },
    solid::{PathCorners, Pipe, PipeSection, pipe},
};

pub(super) const EXAMPLE: Example = Example {
    key: "coat_rack",
    name: "Coat rack with wire hooks",
    about: "Three hooks bent from steel wire, their ends dipped in rubber. The side view of a hook was drawn with a \
            whole circle and two long lines. Trimming leaves the half circle and the lines above it; joining makes one \
            curve of them for the bending machine; splitting it at a point marks where the rubber begins.",
    look_at: "The orange curves beside the first hook are what was trimmed away. The hook itself is one smooth curve, \
              cut in two where the colour changes. Move that point, or bend wider hooks.",
    variants: &[TRIM, JOIN, BREAK],
    settings: &[
        Setting::length("reach", "Radius of the bend", 17.0, 12.0, 24.0),
        Setting::length("up", "Height of the front leg", 16.0, 8.0, 24.0),
        Setting::factor("dip", "Share of the front leg that is dipped", 0.6, 0.2, 0.9),
        Setting::count("hooks", "Hooks on the rack", 3, 2, 4),
    ],
    build,
};

/// How high the back leg goes, the radius of the tip, the radius of the wire, and the space between hooks.
const BACK: f64 = 48.0;
const TIP: f64 = 7.0;
const WIRE: f64 = 3.0;
const SPACE: f64 = 46.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (reach, up) = (values.number("reach")?, values.number("up")?);
    let (dip, hooks) = (values.number("dip")?, values.count("hooks")?);

    stage.step("Draw", "A back leg, a whole circle for the bend, a front leg and a quarter circle for the tip.");
    let mut drawing = Drawing::default();
    stroke(&mut drawing, at(0.0, BACK), at(0.0, -reach - 6.0))?;
    circle(&mut drawing, at(reach, 0.0), reach)?;
    stroke(&mut drawing, at(2.0 * reach, -reach - 6.0), at(2.0 * reach, up))?;
    let centre = at(2.0 * reach + TIP, up);
    arc_by_centre(&mut drawing, centre, centre + at(0.0, TIP), at(2.0 * reach, up))?;
    let raw = drawing.clone();

    stage.step("Trim", "The legs below the bend and the upper half of the circle are trimmed away.");
    for near in [at(0.0, -reach), at(reach, reach), at(2.0 * reach, -reach)] {
        let curve = curve_at(&drawing, near)?;
        trim(&mut drawing, curve, near)?;
    }
    let trimmed = drawing.clone();

    stage.step("Join", "The four pieces are joined one after the other into a single smooth curve.");
    let path = curve_at(&drawing, at(0.0, BACK / 2.0))?;
    for near in [at(reach, -reach), at(2.0 * reach, up / 2.0), centre + at(0.0, TIP)] {
        let next = curve_at(&drawing, near)?;
        join(&mut drawing, path, next)?;
    }
    let whole = drawing.segment(path)?;
    let length = BACK + std::f64::consts::PI * reach + up + std::f64::consts::FRAC_PI_2 * TIP;
    stage.proof("Length of the joined curve", whole.length(), "mm", length);

    stage.step("Split", format!("The curve is split in the front leg: {dip} of it gets rubber."));
    let mark = at(2.0 * reach, up * (1.0 - dip));
    let pieces = split(&mut drawing, path, mark)?.pieces;
    let [steel, rubber] = [0, 1].map(|k| pieces.get(k).copied().ok_or_else(|| Error::broken("a split in one piece")));
    let (steel, rubber) = (drawing.segment(steel?)?, drawing.segment(rubber?)?);
    stage.proof("Wire before the rubber", steel.length(), "mm", length - up * dip - std::f64::consts::FRAC_PI_2 * TIP);

    stage.step("Bend the hooks", format!("{hooks} hooks of wire, {} mm thick, side by side.", 2.0 * WIRE));
    // The side view stands upright, turned a little towards the front.
    let out = Vec3::new(0.9, -0.43, 0.0).unit().ok_or_else(|| Error::broken("a direction"))?;
    let along = Vec3::new(out.y, -out.x, 0.0);
    let side = out.cross(Vec3::Z);
    let place = |k: u32| -> Matrix {
        let origin = along * (-SPACE * f64::from(k));
        Matrix { x: out, y: Vec3::Z, z: side, origin }
    };
    let moved = |piece: &Segment, k: u32| piece.moved(&place(k)).ok_or_else(|| Error::broken("a hook without a plane"));
    for k in 0..hooks {
        for (name, piece, radius, look) in
            [("Hook", &steel, WIRE, Look::Steel), ("Rubber", &rubber, WIRE + 1.4, Look::Red)]
        {
            let path = [moved(piece, k)?];
            let shape = Pipe {
                path: &path,
                section: PipeSection::Round,
                size: 2.0 * radius,
                wall: None,
                corners: PathCorners::Cut,
                part: 1.0,
            };
            let body = pipe(&mut stage.shapes, &shape)?;
            stage.show(format!("{name} {}", k + 1), look, body)?;
        }
    }

    stage.step("Board", "A wooden board behind the back legs, with two screws.");
    let wall = Frame::new(out * (-WIRE - 0.1), out, -along).ok_or_else(|| Error::broken("a wall"))?;
    let first = SPACE * f64::from(hooks - 1);
    let edges = [at(-24.0, -14.0), at(first + 24.0, BACK + 14.0)];
    let board = [rounded_rectangle(edges[0], edges[1], 8.0)?];
    let back = Frame { origin: wall.origin - out * 12.0, ..wall };
    let board = raise(&mut stage.shapes, &back, &board, 12.0)?;
    stage.show("Board", Look::Wood, board)?;
    for (number, x) in [-13.0, first + 13.0].into_iter().enumerate() {
        let foot = wall.point(Vec3::new(x, BACK - 4.0, 0.05));
        let screw = rod(&mut stage.shapes, foot, foot + out * 2.0, 4.0)?;
        stage.show(format!("Screw {}", number + 1), Look::Brass, screw)?;
    }

    let gone: Vec<Segment> =
        outside(&curves(&raw)?, &curves(&trimmed)?).iter().map(|s| moved(s, 0)).collect::<Result<_>>()?;
    let marks = wires(&mut stage.shapes, &gone, 0.9)?;
    stage.mark("Pieces trimmed away", marks)?;
    let drawn = curves(&raw)?.iter().map(|s| moved(s, 0)).collect::<Result<Vec<_>>>()?;
    let drawn = wires(&mut stage.shapes, &drawn, 0.4)?;
    stage.before("Curves as drawn", drawn)?;
    Ok(())
}
