// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A garden fence: the path is the chain of edges around the top of the lawn, and every picket faces outwards.

use crate::draw::{at, block, border, level, polygon, raise, rod, rounded_rectangle, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Error, Frame, Matrix, Result, Shapes, Vec3,
    curve::Segment,
    cut, join, measure, moved,
    pattern::{Along, Distance, along, copies, without},
    solid::{End, cone},
    topology, turn,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "garden_fence",
    name: "Garden fence",
    about: "A pointed picket stands at the edge of the lawn, and copies of it follow the whole edge: the path is not \
            drawn but taken from the lawn itself, as the chain of its edges. Each picket turns with the edge, so the \
            flat side faces out everywhere. Where the gate is, copies are left out.",
    look_at: "The yellow picket is the one that is drawn. Round the corners of the lawn more, change the space between \
              pickets, and open the gate.",
    variants: &["along a curve or a chain of edges, turning with it or not"],
    settings: &[
        Setting::length("corner", "Radius of the corners of the lawn", 220.0, 100.0, 330.0),
        Setting::length("spacing", "Wanted space between pickets", 52.0, 40.0, 80.0),
        Setting::length("gate", "Width of the gate", 220.0, 150.0, 320.0),
        Setting::angle("open", "How far the gate stands open", 50.0, 0.0, 100.0),
    ],
    build,
};

/// Half the width and half the depth of the garden, and the height of its lawn.
const WIDE: f64 = 500.0;
const DEEP: f64 = 350.0;
const LAWN: f64 = 24.0;
/// The height of a picket without its point.
const HIGH: f64 = 120.0;

/// The edges around the top of a body that was pushed up to `z`, in walking order.
fn top_edges(shapes: &Shapes, body: &Body, z: f64) -> Result<Vec<Segment>> {
    let parts = topology(shapes, body)?;
    let level = |p: Vec3| (p.z - z).abs() < 1e-6;
    for face in &parts.faces {
        let Some(around) = face.loops.first() else { continue };
        let edges = around.edges.iter().map(|(number, backwards)| {
            let edge = parts.edges[*number as usize].curve.clone();
            if *backwards { edge.reversed() } else { edge }
        });
        let edges: Vec<Segment> = edges.collect();
        if edges.iter().all(|edge| level(edge.start_point()) && level(edge.end_point())) {
            return Ok(edges);
        }
    }
    Err(Error::argument("the body has no face at that height"))
}

/// A board with a point, its width along x, standing at the origin.
fn picket(shapes: &mut Shapes) -> Result<Body> {
    let outline = polygon(&[at(-14.0, 0.0), at(14.0, 0.0), at(14.0, HIGH), at(0.0, HIGH + 24.0), at(-14.0, HIGH)])?;
    let upright = Frame { origin: Vec3::Y * 4.0, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    raise(shapes, &upright, &[outline], 8.0)
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (corner, spacing) = (values.number("corner")?, values.number("spacing")?);
    let (gate, open) = (values.number("gate")?, values.angle("open")?);

    stage.step("Lawn", "A slab with round corners; the fence will stand on its top edge.");
    let low = at(-WIDE, -DEEP);
    let outline = rounded_rectangle(low, -low, corner)?;
    let lawn = raise(&mut stage.shapes, &level(0.0), &[outline], LAWN)?;
    stage.show("Lawn", Look::Green, lawn.clone())?;
    let path = top_edges(&stage.shapes, &lawn, LAWN)?;
    let length: f64 = path.iter().map(Segment::length).sum();
    let formula = 4.0 * (WIDE - corner + DEEP - corner) + TAU * corner;
    stage.proof("Length of the chain of edges", length, "mm", formula);

    stage.step("One picket", "A pointed board on the first edge, its width along the edge.");
    let first = &path[0];
    let start = first.start_point();
    let way = first.curve.tangent(first.start).ok_or_else(|| Error::broken("an edge without a direction"))?;
    let way = if first.end >= first.start { way } else { -way };
    let stand = Matrix { x: way, y: Vec3::Z.cross(way), z: Vec3::Z, origin: start };
    let board = picket(&mut stage.shapes)?;
    let board = moved(&mut stage.shapes, &board, &stand)?;
    stage.show("The picket that is drawn", Look::Yellow, board.clone())?;

    let count = (length / spacing).round() as u32;
    stage.step("Fence", format!("{count} places along the whole edge, evenly; those in the gate are left out."));
    let all =
        along(&Along { path: &path, count, distance: Distance::Whole, start: 0.0, symmetric: false, turns: true })?;
    let in_gate = |place: &Matrix| {
        let p = place.point(start);
        p.y < 0.0 && p.x.abs() < gate / 2.0 + 20.0
    };
    let out: Vec<usize> = (1..all.len()).filter(|k| in_gate(&all[*k])).collect();
    let places = without(&all, &out)?;
    let made = copies(&mut stage.shapes, &board, &places[1..])?;
    // A second way: every picket stands on the outline of the lawn, at distance 0 from it.
    let mut off: f64 = 0.0;
    for body in &made {
        let c = measure(&stage.shapes, body)?.centre;
        let beyond = Vec3::new((c.x.abs() - WIDE + corner).max(0.0), (c.y.abs() - DEEP + corner).max(0.0), 0.0);
        let inside = (c.x.abs() - WIDE + corner).max(c.y.abs() - DEEP + corner).min(0.0);
        off = off.max((beyond.length() + inside - corner).abs());
    }
    stage.proof("Farthest picket from the edge of the lawn", off, "mm", 0.0);
    stage.note("Pickets", f64::from(u32::try_from(places.len()).unwrap_or(count)), "");
    stage.show("Pickets", Look::White, together(&made)?)?;

    stage.step("Rails", "Two thin rails run behind the pickets, rounded like the lawn and open at the gate.");
    rails(stage, corner, gate)?;

    stage.step("Gate", "Two leaves of pickets in the opening, each turned about its post.");
    leaves(stage, gate, open)?;

    stage.step("Posts and garden", "Two posts for the gate, a path of flat stones, a tree and a bed of flowers.");
    garden(stage, gate)
}

fn rails(stage: &mut Stage, corner: f64, gate: f64) -> Result<()> {
    let inset = |by: f64| -> Result<_> {
        let low = at(-WIDE + by, -DEEP + by);
        rounded_rectangle(low, -low, corner - by)
    };
    let mut rails = Vec::new();
    for z in [LAWN + 25.0, LAWN + 90.0] {
        let outer = inset(4.1)?;
        let inner = inset(10.0)?;
        let pieces: Vec<Segment> = inner.into_iter().map(|(_, edge)| edge.reversed()).rev().collect();
        let shapes = &mut stage.shapes;
        let ring = raise(shapes, &level(z), &[outer, border(pieces)], 10.0)?;
        let opening =
            block(shapes, Vec3::new(-gate / 2.0, -DEEP - 5.0, z - 1.0), Vec3::new(gate / 2.0, -DEEP + 20.0, z + 11.0))?;
        rails.push(cut(shapes, &ring, &[&opening])?);
    }
    stage.show("Rails", Look::Wood, together(&rails)?)
}

/// Both halves of the gate, each turned outwards about the post at its side.
fn leaves(stage: &mut Stage, gate: f64, open: f64) -> Result<()> {
    let half = gate / 2.0 - 8.0;
    let boards = (half / 34.0).floor() as u32;
    let mut all = Vec::new();
    for side in [-1.0, 1.0] {
        let hinge = Vec3::new(side * (gate / 2.0 - 6.0), -DEEP, LAWN);
        let shapes = &mut stage.shapes;
        let mut leaf = Vec::new();
        let step = half / f64::from(boards);
        for k in 0..boards {
            let board = picket(shapes)?;
            let place = hinge - Vec3::X * (side * (step * (f64::from(k) + 0.5)));
            let board = moved(shapes, &board, &Matrix { origin: place, ..Matrix::IDENTITY })?;
            leaf.push(board);
        }
        for z in [28.0, 92.0] {
            let (from, to) = (hinge.x.min(hinge.x - side * half), hinge.x.max(hinge.x - side * half));
            let (low, high) = (Vec3::new(from, -DEEP + 4.0, LAWN + z), Vec3::new(to, -DEEP + 9.0, LAWN + z + 9.0));
            leaf.push(block(shapes, low, high)?);
        }
        let leaf = join(shapes, &leaf.iter().collect::<Vec<_>>())?;
        let swing = turn(&Axis { origin: hinge, direction: Vec3::Z }, side * open.min(PI))?;
        all.push(moved(shapes, &leaf, &swing)?);
    }
    stage.show("Gate", Look::Red, together(&all)?)
}

fn garden(stage: &mut Stage, gate: f64) -> Result<()> {
    let shapes = &mut stage.shapes;
    let posts = [-gate / 2.0 - 8.0, gate / 2.0 + 8.0].map(|x| {
        let foot = Vec3::new(x, -DEEP, LAWN);
        block(shapes, foot - Vec3::new(10.0, 10.0, 0.0), foot + Vec3::new(10.0, 10.0, HIGH + 40.0))
    });
    let mut stones = Vec::new();
    for k in 0..6 {
        let y = -DEEP + 55.0 + 80.0 * f64::from(k);
        let outline = rounded_rectangle(at(-45.0, y - 30.0), at(45.0, y + 30.0), 20.0)?;
        stones.push(raise(shapes, &level(LAWN), &[outline], 4.0)?);
    }
    let trunk = rod(shapes, Vec3::new(-260.0, 90.0, LAWN), Vec3::new(-260.0, 90.0, LAWN + 110.0), 20.0)?;
    let mut crowns = Vec::new();
    for (z, radius) in [(90.0, 130.0), (170.0, 105.0), (250.0, 75.0)] {
        let low = End { centre: Vec3::new(-260.0, 90.0, LAWN + z), radius };
        let top = End { centre: Vec3::new(-260.0, 90.0, LAWN + z + 110.0), radius: 0.0 };
        crowns.push(cone(shapes, low, top)?);
    }
    let crown = join(shapes, &crowns.iter().collect::<Vec<_>>())?;
    let (mut red, mut yellow) = (Vec::new(), Vec::new());
    for k in 0..12 {
        let (column, row) = (f64::from(k % 4), f64::from(k / 4));
        let foot = Vec3::new(170.0 + 60.0 * column, 40.0 + 60.0 * row, LAWN);
        let bloom = rod(shapes, foot + Vec3::Z * 26.0, foot + Vec3::Z * 34.0, 17.0)?;
        let bed = if (k % 4 + k / 4) % 2 == 0 { &mut red } else { &mut yellow };
        bed.push(bloom);
    }
    stage.show("Gate posts", Look::Brass, together(&posts.into_iter().collect::<Result<Vec<_>>>()?)?)?;
    stage.show("Stone path", Look::Grey, together(&stones)?)?;
    stage.show("Trunk", Look::Wood, trunk)?;
    stage.show("Crown", Look::Green, crown)?;
    stage.show("Red flowers", Look::Red, together(&red)?)?;
    stage.show("Yellow flowers", Look::Yellow, together(&yellow)?)
}
