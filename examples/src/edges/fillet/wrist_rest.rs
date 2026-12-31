// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A wrist rest in front of a keyboard: only the edge under the hands is round, and it ends where the corners begin.

use super::{corner, edges, same};
use crate::draw::{arrow, at, block, level, raise, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Matrix, Mesh, Result, Vec3,
    edge::{Radius, Rounding, fillet, tangent_chain},
    measure, moved,
    surface::Surface,
    topology,
};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "wrist_rest",
    name: "Keyboard wrist rest",
    about: "A wooden rest for the wrists. Only its front edge, where the hands lie, shall be soft; the rounded corners stay \
            crisp. The top edge goes on from the front into the corners without a kink, so the usual choice would take \
            all of it. With the tangent chain switched off the rounding takes the named edge only and ends flat.",
    look_at: "In front lie two boards: on the left only the named edge is rounded, and the arrows point to the yellow \
              walls square to the edge that close the ends of the red rounding. On the right the whole chain is taken and \
              the rounding runs all around. The finished rest lies before the keyboard.",
    variants: &["without the edges that go on from it (tangent chain switched off)"],
    settings: &[
        Setting::length("radius", "Radius of the rounding", 13.0, 6.0, 14.0),
        Setting::length("corner", "Radius of the corners of the board", 22.0, 15.0, 30.0),
        Setting::length("thick", "Thickness of the board", 22.0, 18.0, 28.0),
    ],
    build,
};

/// Length and depth of the board.
const LONG: f64 = 160.0;
const DEEP: f64 = 70.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, turn, thick) = (values.number("radius")?, values.number("corner")?, values.number("thick")?);

    stage.step("Board", format!("{LONG} x {DEEP} x {thick} mm with corners of {turn} mm."));
    let outline = rounded_rectangle(at(0.0, 0.0), at(LONG, DEEP), turn)?;
    let sharp = raise(&mut stage.shapes, &level(0.0), &[outline], thick)?;
    stage.before("Board with sharp edges", sharp.clone())?;
    let full = measure(&stage.shapes, &sharp)?.volume;
    let faces = topology(&stage.shapes, &sharp)?;
    let front = edges(&faces, |p| same(p.z, thick) && same(p.y, 0.0));

    stage.step("Front edge only", format!("{radius} mm on the one edge that is named. It ends flat where it goes on."));
    let named = Rounding { edges: front.clone(), radius: Radius::Constant(radius), smooth: false };
    let alone = fillet(&mut stage.shapes, &sharp, &faces, &[named], true)?;
    let (section, middle) = corner(radius);
    let straight = LONG - 2.0 * turn;
    let lost = full - measure(&stage.shapes, &alone)?.volume;
    stage.proof("Material that the front edge alone loses", lost, "mm³", section * straight);
    let walls = end_walls(stage, &sharp, &alone)?;
    stage.proof("Area of the two flat ends", walls, "mm²", 2.0 * section);
    let place = turned(Vec3::ZERO);
    let shown = moved(&mut stage.shapes, &alone, &place)?;
    let twin = moved(&mut stage.shapes, &sharp, &place)?;
    painted(stage, "Only the named edge", &twin, &shown)?;
    let mut arrows = Vec::new();
    for x in [turn, LONG - turn] {
        let tip = place.point(Vec3::new(x, 0.3 * radius, thick - 0.3 * radius));
        arrows.push(arrow(&mut stage.shapes, tip + Vec3::Z * 32.0, tip + Vec3::Z * 3.0, 1.8)?);
    }
    stage.mark("Where the rounding ends", together(&arrows)?)?;

    stage.step("Whole chain", "The same edge with all that go on from it: around the whole board.");
    let chain = tangent_chain(&stage.shapes, &faces, &front)?;
    stage.note("Edges in the chain", chain.len() as f64, "");
    let chain = Rounding { edges: chain, radius: Radius::Constant(radius), smooth: false };
    let around = fillet(&mut stage.shapes, &sharp, &faces, &[chain], true)?;
    let way = 2.0 * straight + 2.0 * (DEEP - 2.0 * turn) + TAU * (turn - middle);
    let lost = full - measure(&stage.shapes, &around)?.volume;
    stage.proof("Material that the whole chain loses", lost, "mm³", section * way);
    let aside = turned(Vec3::X * (LONG + 25.0));
    let around = moved(&mut stage.shapes, &around, &aside)?;
    let twin = moved(&mut stage.shapes, &sharp, &aside)?;
    painted(stage, "Whole chain", &twin, &around)?;

    stage.step("At the desk", "The rest with only its front edge round, before a keyboard.");
    let back = Vec3::new(LONG / 2.0 + 12.5, 150.0, 0.0);
    let shift = Matrix { origin: back, ..Matrix::IDENTITY };
    let rest = moved(&mut stage.shapes, &alone, &shift)?;
    stage.show("Wrist rest", Look::Wood, rest)?;
    let low = back + Vec3::new(-12.0, DEEP + 8.0, 0.0);
    let board = block(&mut stage.shapes, low, low + Vec3::new(LONG + 24.0, 96.0, 12.0))?;
    stage.show("Keyboard", Look::Black, board)?;
    let mut keys = Vec::new();
    for row in 0..4 {
        for column in 0..9 {
            let key = low + Vec3::new(8.0 + 19.0 * f64::from(column), 8.0 + 21.0 * f64::from(row), 12.0);
            keys.push(block(&mut stage.shapes, key, key + Vec3::new(16.0, 17.0, 6.0))?);
        }
    }
    stage.show("Keys", Look::Grey, together(&keys)?)
}

/// Turns a board about its middle, so that one looks onto an end of the rounding, and puts it this far aside.
fn turned(aside: Vec3) -> Matrix {
    let (sine, cosine) = (-35f64).to_radians().sin_cos();
    let (x, y) = (Vec3::new(cosine, sine, 0.0), Vec3::new(-sine, cosine, 0.0));
    let middle = Vec3::new(LONG / 2.0, DEEP / 2.0, 0.0);
    let origin = middle + aside - x * middle.x - y * middle.y;
    Matrix { x, y, origin, ..Matrix::IDENTITY }
}

/// The area of the flat faces that the rounding has added.
fn end_walls(stage: &mut Stage, sharp: &Body, round: &Body) -> Result<f64> {
    let had: BTreeSet<u32> = sharp.mesh.surfaces.iter().copied().collect();
    let faces = topology(&stage.shapes, round)?;
    let new = faces.faces.iter().filter(|face| {
        !had.contains(&face.surface) && matches!(stage.shapes.surfaces[face.surface as usize], Surface::Plane { .. })
    });
    Ok(new.map(|face| face.area).sum())
}

/// Shows a rounded board as skins: what stayed, the round faces in red and new flat ends in yellow.
fn painted(stage: &mut Stage, name: &str, sharp: &Body, round: &Body) -> Result<()> {
    let had: BTreeSet<u32> = sharp.mesh.surfaces.iter().copied().collect();
    let kinds = [("faces that stayed", Look::Wood), ("round faces", Look::Red), ("flat ends", Look::Yellow)];
    let mut meshes: [(Mesh, BTreeMap<u32, u32>); 3] = Default::default();
    for (triangle, surface) in round.mesh.triangles.iter().zip(&round.mesh.surfaces) {
        let kind = if had.contains(surface) {
            0
        } else if matches!(stage.shapes.surfaces[*surface as usize], Surface::Plane { .. }) {
            2
        } else {
            1
        };
        let (mesh, numbers) = &mut meshes[kind];
        let own = triangle.map(|corner| {
            *numbers.entry(corner).or_insert_with(|| {
                mesh.points.push(round.mesh.points[corner as usize]);
                mesh.points.len() as u32 - 1
            })
        });
        mesh.triangles.push(own);
        mesh.surfaces.push(*surface);
    }
    for ((what, look), (mesh, _)) in kinds.into_iter().zip(meshes) {
        if !mesh.triangles.is_empty() {
            stage.show(format!("{name}: {what}"), look, Body { mesh, solid: false })?;
        }
    }
    Ok(())
}
