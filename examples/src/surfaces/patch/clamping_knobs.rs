// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Three clamping knobs whose tops are closed in three ways: G0, G1 and G2 side by side.

use super::cut_off;
use crate::draw::rod;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Matrix, Result, Vec3,
    curve::{Curve, Ends, Segment, Way},
    file::faces::Piece,
    measure, moved,
    surface::{
        SplineSurface, Surface, patch,
        patches::{Inside, Limits, Neighbour, Side, Smooth, filled},
        stitch, stitch_pieces,
    },
};
use std::f64::consts::TAU;
use std::sync::Arc;

pub(super) const EXAMPLE: Example = Example {
    key: "clamping_knobs",
    name: "Three clamping knobs",
    about: "Knobs with lobes for the fingers, as on tripods and saddles. All three have the same wall, open at the top. \
            Their tops are closed by patches with one side for each lobe: the first only touches the wall, the second \
            leaves it with the same slope, the third also with the same bend. A flat patch closes each knob below.",
    look_at: "Compare the three tops where they leave the wall: a sharp edge, a smooth one, and one where even reflections \
              go on. The same three patches float above their knobs.",
    variants: &["any number of sides, smooth, touching the neighbours (G0, G1, G2)", "flat border, any outline"],
    settings: &[
        Setting::count("lobes", "Lobes", 3, 3, 5),
        Setting::factor("depth", "Depth of the valleys", 1.0, 0.2, 1.0),
        Setting::angle("lean", "Lean of the wall at the top", 24.0, 10.0, 40.0),
        Setting::length("apart", "Distance of the patches", 22.0, 8.0, 40.0),
    ],
    build,
};

/// The radius of a knob without its lobes, the height of its wall, and the distance between two knobs.
const RADIUS: f64 = 22.0;
const HEIGHT: f64 = 24.0;
const GAP: f64 = 66.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lobes, depth, lean) = (values.count("lobes")?, values.number("depth")?, values.angle("lean")?);
    // The more lobes there are, the flatter they have to be: a patch follows a border of narrow waves less exactly.
    let depth = depth * 36.0 / f64::from(lobes).powi(2);
    let raised = values.number("apart")?;

    stage.step("Wall", format!("A round wall with {lobes} lobes, 24 mm high. It leans inwards at the top."));
    // A closed row of places around the axis, at several heights.
    let (around, up) = ((lobes * 12) as usize, 9);
    let mut places = Vec::new();
    for i in 0..around {
        let angle = TAU * i as f64 / around as f64;
        for k in 0..up {
            let share = k as f64 / (up - 1) as f64;
            // The wall grows wider first and then turns inwards towards its rim.
            let grown =
                13.0 * (1.0 - share) * share - 7.0 * (1.0 - share).powi(3) - lean.tan() * HEIGHT * share.powi(3) * 0.4;
            let radius = RADIUS + grown + depth / 2.0 * (f64::from(lobes) * angle).cos();
            places.push(Vec3::new(radius * angle.cos(), radius * angle.sin(), HEIGHT * share));
        }
    }
    let ways = [Way::even(around, 0.0, 1.0, Ends::Ring), Way::even(up, 0.0, 1.0, Ends::Open)];
    let wall = SplineSurface::through_grid(&places, &ways[0], &ways[1]).map_err(Error::refused)?;
    let rim = |v: f64| Arc::new(wall.line_at_v(v));
    let (low, high) = (rim(0.0), rim(1.0));
    let surface = Surface::Spline(Arc::new(wall.clone()));
    let wall = stitch_pieces(&mut stage.shapes, &[Piece::whole(wall)?], 1e-6, false)?.bodies.swap_remove(0);
    stage.before("Open wall", wall.clone())?;

    stage.step("Bottom", "The lower border lies in one plane: a flat patch closes it, whatever its outline is.");
    let border = Segment { curve: Curve::Spline(low), start: 0.0, end: 1.0 };
    let bottom = patch(&mut stage.shapes, &[border], &[])?;

    let kinds = [
        ("Only touching (G0)", None, Look::Red),
        ("Same slope (G1)", Some(Smooth::Tangent), Look::Yellow),
        ("Same bend (G2)", Some(Smooth::Curved), Look::Blue),
    ];
    for (number, (name, smooth, look)) in kinds.into_iter().enumerate() {
        stage.step(name, format!("The upper border is closed by a patch with {lobes} sides. {}", reason(smooth)));
        let side = |lobe: u32| {
            let at = |lobe: u32| f64::from(lobe) / f64::from(lobes);
            let curve = Segment { curve: Curve::Spline(high.clone()), start: at(lobe), end: at(lobe + 1) };
            let beside = smooth.map(|smooth| Neighbour { surface: surface.clone(), smooth, towards: Some(Vec3::Z) });
            Side { curve, beside }
        };
        let sides: Vec<Side> = (0..lobes).map(side).collect();
        let top = filled(&sides, &Inside::default(), None, &Limits { gap: 1e-3, angle: 5e-3, ..Limits::USUAL })?;
        stage.note(format!("{name}: largest angle to the wall that was asked for"), top.angle.to_degrees(), "deg");
        let border: Vec<Segment> = sides.into_iter().map(|side| side.curve).collect();
        let top = cut_off(&mut stage.shapes, top, &border, Vec3::Z)?;
        stage.note(format!("{name}: height of the top"), measure(&stage.shapes, &top)?.high.z - HEIGHT, "mm");
        let place = Matrix { origin: Vec3::X * (GAP * (number as f64 - 1.0)), ..Matrix::IDENTITY };
        let knob = stitch(&mut stage.shapes, &[&wall, &bottom, &top], 1e-3, true)?.bodies.swap_remove(0);
        let knob = moved(&mut stage.shapes, &knob, &place)?;
        stage.show(format!("Knob {}", number + 1), look, knob)?;
        let away = Matrix { origin: place.origin + Vec3::Z * raised, ..place };
        let top = moved(&mut stage.shapes, &top, &away)?;
        stage.show(format!("Patch {}", number + 1), look, top)?;
        let foot = place.origin;
        let collar = rod(&mut stage.shapes, foot - Vec3::Z * 6.0, foot, 11.0)?;
        let screw = rod(&mut stage.shapes, foot - Vec3::Z * 24.0, foot - Vec3::Z * 6.0, 4.0)?;
        let stud = echoes_kernel::join(&stage.shapes, &[&collar, &screw])?;
        stage.show(format!("Stud {}", number + 1), Look::Steel, stud)?;
    }
    Ok(())
}

fn reason(smooth: Option<Smooth>) -> &'static str {
    match smooth {
        None => "It knows nothing of the wall, so an edge stays that a finger feels.",
        Some(Smooth::Tangent) => "It begins with the slope of the wall, so the edge is gone.",
        Some(Smooth::Curved) => "It begins with the slope and the bend of the wall, so also the shine goes on.",
    }
}
