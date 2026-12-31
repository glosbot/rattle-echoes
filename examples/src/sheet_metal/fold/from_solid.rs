// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A parts bin drawn as a thick-walled solid, ripped at its corners, turned into sheet metal and unfolded.

use crate::draw::{block, line, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::sheet_metal::{Allowance, Rule, Sheet, rip_edge, wall_thickness};
use echoes_kernel::{Body, Error, Matrix, Result, Vec3, curve::Segment, cut, measure, moved, topology};

pub(super) const EXAMPLE: Example = Example {
    key: "from_solid",
    name: "Parts bin from a solid",
    about: "A bin with a low front for small parts is first drawn as a plain solid: a block, hollowed, with a lower front \
            and two holes to hang it up. Its four upright corners are ripped, and the solid becomes a bent sheet with a \
            flat pattern.",
    look_at: "Compare the three: the solid as drawn with sharp corners on the left, the bent sheet in the middle and its \
              flat pattern on the right. The K factor changes only the flat pattern, the bend radius both.",
    variants: &["unfold with K factor, fold back"],
    settings: &[
        Setting::length("thickness", "Thickness of the walls", 1.5, 1.0, 2.0),
        Setting::length("radius", "Inner radius of the bends", 2.0, 0.5, 4.0),
        Setting::factor("k", "K factor", 0.45, 0.3, 0.5),
        Setting::length("front", "Height of the front wall", 34.0, 24.0, 60.0),
        Setting::length("gap", "Width of the rips", 0.8, 0.3, 2.0),
    ],
    build,
};

/// Width, depth and height of the bin over its outer faces.
const W: f64 = 140.0;
const D: f64 = 100.0;
const H: f64 = 72.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (t, radius) = (values.number("thickness")?, values.number("radius")?);
    let (k, front, gap) = (values.number("k")?, values.number("front")?, values.number("gap")?);

    stage.step("Solid", "A block of 140 x 100 x 72 mm, hollowed, its front cut down, with two holes in the back.");
    let outer = block(&mut stage.shapes, Vec3::ZERO, Vec3::new(W, D, H))?;
    let inner = block(&mut stage.shapes, Vec3::new(t, t, t), Vec3::new(W - t, D - t, H + 5.0))?;
    let low = block(&mut stage.shapes, Vec3::new(-5.0, -5.0, front), Vec3::new(W + 5.0, t, H + 5.0))?;
    let mut tools = vec![inner, low];
    for x in [30.0, W - 30.0] {
        tools.push(rod(&mut stage.shapes, Vec3::new(x, D - 8.0, H - 14.0), Vec3::new(x, D + 8.0, H - 14.0), 4.0)?);
    }
    let solid = cut(&stage.shapes, &outer, &tools.iter().collect::<Vec<_>>())?;
    let aside = Matrix { origin: Vec3::X * -(W + 60.0), ..Matrix::IDENTITY };
    let drawn = moved(&mut stage.shapes, &solid, &aside)?;
    stage.show("Solid as drawn", Look::Grey, drawn)?;

    stage
        .step("Rip", "A seam along each upright corner: the side walls go through, front and back stop short of them.");
    let mut ripped = solid;
    for (x, y) in [(0.0, 0.0), (W, 0.0), (0.0, D), (W, D)] {
        let edge = corner(stage, &ripped, x, y)?;
        let side = side_of(stage, &ripped, edge)?;
        ripped = rip_edge(&mut stage.shapes, &ripped, edge, side, t, gap)?;
    }

    stage.step("Sheet", "From the floor the walls are followed: every sharp edge becomes a bend of the chosen radius.");
    let seed = floor(stage, &ripped)?;
    stage.proof("Thickness that is found", wall_thickness(&stage.shapes, &ripped, seed)?, "mm", t);
    let rule = Rule { radius, allowance: Allowance::K(k), ..Rule::new(t) };
    let sheet = Sheet::from_solid(&mut stage.shapes, &ripped, seed, &rule, Some(radius))?;
    let folded = sheet.body(&mut stage.shapes)?;
    let volume = measure(&stage.shapes, &folded)?.volume;
    stage.show("Bin of sheet metal", Look::Blue, folded)?;

    stage.step("Unfold", "The flat pattern with its bend lines. Its size follows from the K factor.");
    let pattern = sheet.flat_pattern()?;
    let flat = sheet.flat_body(&mut stage.shapes)?;
    // Folded, the sheet differs from the flat one only by what the bends stretch
    let strips: f64 = sheet.bends().iter().map(|bend| size(&bend.areas) / bend.width * bend.angle.abs()).sum();
    let expected = measure(&stage.shapes, &flat)?.volume + strips * t * t * (0.5 - k);
    stage.proof("Volume of the bent bin", volume, "mm³", expected);
    stage.note("Width of the flat pattern", pattern.high.x - pattern.low.x, "mm");
    stage.note("Depth of the flat pattern", pattern.high.y - pattern.low.y, "mm");
    let off = Vec3::new(W + 40.0 - pattern.low.x, -pattern.low.y - 60.0, 0.0);
    // The pattern lies in the plane of the floor panel; laid level again beside the bin
    let frame = sheet.panel_frame(sheet.standing())?;
    let level = Matrix {
        x: Vec3::new(frame.x.x, frame.y.x, frame.z.x),
        y: Vec3::new(frame.x.y, frame.y.y, frame.z.y),
        z: Vec3::new(frame.x.z, frame.y.z, frame.z.z),
        origin: Vec3::ZERO,
    };
    let back = -(level.x * frame.origin.x + level.y * frame.origin.y + level.z * frame.origin.z);
    let flat = moved(&mut stage.shapes, &flat, &Matrix { origin: back + off, ..level })?;
    stage.show("Flat pattern", Look::Aluminium, flat)?;
    let lift = off + Vec3::Z * (t + 0.4);
    let lines: Vec<Segment> = pattern
        .lines
        .iter()
        .flat_map(|bend| &bend.middle)
        .map(|piece| line(piece.start_point() + lift, piece.end_point() + lift))
        .collect::<Result<_>>()?;
    let lines = wires(&mut stage.shapes, &lines, 1.2)?;
    stage.show("Bend lines", Look::Red, lines)
}

/// The upright edge at this corner.
fn corner(stage: &Stage, body: &Body, x: f64, y: f64) -> Result<u32> {
    let edges = topology(&stage.shapes, body)?.edges;
    let on = |p: Vec3| (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6;
    let found = edges.iter().position(|edge| on(edge.curve.start_point()) && on(edge.curve.end_point()));
    found.map(|i| i as u32).ok_or_else(|| Error::argument("no upright edge at a corner"))
}

/// Of the two faces at an edge the one that looks to the left or to the right.
fn side_of(stage: &Stage, body: &Body, edge: u32) -> Result<u32> {
    let own = topology(&stage.shapes, body)?;
    let x = own.edges[edge as usize].curve.start_point().x;
    let flat = |face: &u32| (own.faces[*face as usize].centre.x - x).abs() < 1e-6;
    let found = own.edges[edge as usize].faces.iter().find(|face| flat(face));
    found.copied().ok_or_else(|| Error::argument("no side wall at a corner"))
}

/// The face under the bin.
fn floor(stage: &Stage, body: &Body) -> Result<u32> {
    let faces = topology(&stage.shapes, body)?.faces;
    let low = (0..faces.len()).min_by(|a, b| faces[*a].centre.z.total_cmp(&faces[*b].centre.z));
    low.map(|i| i as u32).ok_or_else(|| Error::argument("a solid without faces"))
}

/// The area inside of the borders, holes counting backwards.
fn size(areas: &[Vec<Vec<(u32, Segment)>>]) -> f64 {
    let pieces = areas.iter().flatten().flatten().map(|(_, piece)| (piece.start_point(), piece.end_point()));
    pieces.map(|(a, b)| (a.x * b.y - b.x * a.y) / 2.0).sum()
}
