// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The frames of a small boat: a hull as a mesh, cut by a stack of planes into the outlines of its ribs.

use crate::draw::{block, line, polygon, raise, together, wires};
use crate::meshes::mesh_boolean::facet::rings;
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::meshes::outlines::{Outline, Skin, curves, regions, slices};
use echoes_kernel::{Body, Error, Frame, Matrix, Result, Shapes, Vec3, cut, measure, moved};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "hull",
    name: "Frames of a boat, lofted from its hull",
    about: "A boat builder has the hull as a mesh and needs the frames that carry the planks. A stack of planes cuts the \
            mesh into outlines, and each outline becomes a sketch of lines and splines that is pushed to the thickness of \
            the plywood.",
    look_at: "The hull rests in two cradles with the cut lines drawn on it. Behind it the frames stand on their deck \
              edge with the keel up, the way a boat is built upside down on a building board, each at its place. Change their number and the depth of the hull.",
    variants: &["as outlines"],
    settings: &[
        Setting::count("frames", "Frames", 7, 5, 11),
        Setting::length("plywood", "Thickness of the frames", 2.0, 1.5, 3.5),
        Setting::length("depth", "Depth of the hull", 24.0, 18.0, 30.0),
    ],
    build,
};

const LENGTH: f64 = 160.0;
/// Rings of the hull along its length, and the steps around the bottom and across the deck.
const RINGS: u32 = 24;
const BOTTOM: u32 = 20;
const DECK: u32 = 4;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let depth = values.number("depth")?;
    stage.step("Hull", "The hull as a mesh: rings of points from the flat stern to the bow.");
    // Built upright, with the length along z, so that the frames are cut by level planes.
    let upright = hull(&mut stage.shapes, depth)?;
    let along = Matrix { x: Vec3::Y, y: Vec3::Z, z: Vec3::X, origin: Vec3::ZERO };
    let boat = moved(&mut stage.shapes, &upright, &along)?;

    stage.step("Cut into outlines", "Level planes through the mesh give one closed line for each frame.");
    let count = values.count("frames")?;
    let places: Vec<f64> = (0..count).map(|i| LENGTH * (0.06 + 0.8 * f64::from(i) / f64::from(count - 1))).collect();
    let lines = slices(&upright.mesh, &Frame::WORLD, &places, Skin::Below)?;
    let mut drawn = Vec::new();
    let (mut length, mut area) = (0.0, 0.0);
    for outline in lines.iter().flatten() {
        length += outline.length();
        area += outline.area(Vec3::Z);
        let world: Vec<Vec3> = outline.points.iter().map(|p| along.point(*p)).collect();
        for i in 0..world.len() {
            drawn.push(line(world[i], world[(i + 1) % world.len()])?);
        }
    }
    stage.note("Outlines", lines.iter().flatten().count() as f64, "");
    stage.note("Length of all outlines", length, "mm");
    stage.note("Area inside all outlines", area, "mm²");
    // Between two rings the area of a slice is a parabola along the hull; two slices give its integral exactly.
    let step = LENGTH / f64::from(RINGS);
    let pairs: Vec<f64> =
        (0..RINGS).flat_map(|k| [-1.0, 1.0].map(|side| step * (f64::from(k) + 0.5 + side / 12f64.sqrt()))).collect();
    let sum: f64 = slices(&upright.mesh, &Frame::WORLD, &pairs, Skin::Below)?
        .iter()
        .flatten()
        .map(|outline| outline.area(Vec3::Z))
        .sum();
    let volume = measure(&stage.shapes, &upright)?.volume;
    stage.proof("Volume from the areas of 48 slices", sum * step / 2.0, "mm³", volume);
    stage.show("Hull", Look::Wood, boat.clone())?;
    let wire = wires(&mut stage.shapes, &drawn, 0.9)?;
    stage.mark("Outlines of the frames", wire)?;

    let ground = -depth - 8.0;
    let mut cradles = Vec::new();
    for x in [28.0, 110.0] {
        let low = Vec3::new(x - 4.0, -24.0, ground);
        let block = block(&mut stage.shapes, low, Vec3::new(x + 4.0, 24.0, -depth / 2.0))?;
        cradles.push(cut(&stage.shapes, &block, &[&boat])?);
    }
    stage.show("Cradles", Look::Black, together(&cradles)?)?;

    stage.step("Kit of frames", "Each outline is laid through with lines and splines and pushed to a plywood frame.");
    let thick = values.number("plywood")?;
    let mut frames = Vec::new();
    for (i, (outlines, place)) in lines.iter().zip(&places).enumerate() {
        // The outline moved down into the plane of the sketch.
        let flat: Vec<Outline> = outlines
            .iter()
            .map(|o| Outline { points: o.points.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect(), closed: o.closed })
            .collect();
        for region in regions(&flat, &Frame::WORLD)? {
            let sides = curves(&region.outer, &Frame::WORLD, 0.01, 0.5)?;
            let border = if sides.is_empty() { polygon(&region.outer.points)? } else { crate::draw::border(sides) };
            // Upside down on the board, as boats are built: the deck line down, the keel up.
            let stand =
                Frame { origin: Vec3::new(place + thick / 2.0, 100.0, ground), x: Vec3::Y, y: -Vec3::Z, z: -Vec3::X };
            let frame = raise(&mut stage.shapes, &stand, &[border], thick)?;
            if i == 0 {
                let drawn = region.outer.area(Vec3::Z) * thick;
                stage.note("Volume of the frame at the stern", measure(&stage.shapes, &frame)?.volume, "mm³");
                stage.note("Area of its outline times the thickness", drawn, "mm³");
            }
            frames.push(frame);
        }
    }
    if frames.len() != places.len() {
        return Err(Error::broken("a slice of the hull is not one area"));
    }
    stage.show("Frames", Look::Yellow, together(&frames)?)?;
    let low = Vec3::new(0.0, 62.0, ground - 4.0);
    let board = block(&mut stage.shapes, low, Vec3::new(160.0, 138.0, ground))?;
    stage.show("Building board", Look::Grey, board)
}

fn hull(shapes: &mut Shapes, depth: f64) -> Result<Body> {
    let mut all = Vec::new();
    for k in 0..RINGS {
        let u = f64::from(k) / f64::from(RINGS);
        let z = LENGTH * u;
        let half = if u < 0.35 { 1.0 - 0.25 * ((0.35 - u) / 0.35).powi(2) } else { 1.0 - ((u - 0.35) / 0.65).powi(2) };
        let (half, deep) = (30.0 * half, depth * (1.0 - 0.6 * u.powi(4)));
        let mut ring: Vec<Vec3> = (0..=BOTTOM)
            .map(|i| {
                let turn = PI + PI * f64::from(i) / f64::from(BOTTOM);
                let down = if i == 0 || i == BOTTOM { 0.0 } else { turn.sin().abs().powf(0.8) };
                Vec3::new(half * turn.cos(), -deep * down, z)
            })
            .collect();
        ring.extend((1..DECK).map(|i| Vec3::new(half * (1.0 - 2.0 * f64::from(i) / f64::from(DECK)), 0.0, z)));
        all.push(ring);
    }
    all.push(vec![Vec3::new(0.0, -depth * 0.2, LENGTH)]);
    rings(shapes, &all)
}
