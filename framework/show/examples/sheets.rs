// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Surface bodies: `cargo run --release -p show --example sheets FOLDER`.
//!
//! Where a body is taken apart, its parts are drawn a little away from each other. A sheet that was there before stands
//! on the left, what became of it on the right.

use body::faces::Piece;
use body::{Body, Shapes, topology};
use feature::surface::{
    Bend, Cutter, Keep, Lean, Meets, Ruled, Untrim, delete_faces, patch, patch_border, reverse, ruled, ruled_between,
    stitch, stitch_pieces, trim, unstitch, untrim,
};
use feature::{Axis, Extrude, Knife, extrude, mirror, moved, scale, split};
use geom::{Curve, Frame, Segment, Surface};
use num::{Error, Matrix, Result, Vec3};
use show::Show;
use sketch::Border;
use std::f64::consts::{PI, TAU};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    from_faces(&mut show)?;
    trims(&mut show)?;
    splits(&mut show)?;
    apart(&mut show)?;
    strips(&mut show)?;
    covers(&mut show)?;
    places(&mut show)?;
    Ok(())
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3::new(x, y, z)
}

fn level(x: f64, y: f64, z: f64) -> Frame {
    Frame { origin: at(x, y, z), ..Frame::WORLD }
}

fn plane(origin: Vec3, normal: Vec3) -> Result<Frame> {
    normal.unit().and_then(|z| Frame::around(origin, z)).ok_or(Error::argument("a normal without a length"))
}

fn line(a: Vec3, b: Vec3) -> Result<Segment> {
    let direction = (b - a).unit().ok_or(Error::argument("a line without a length"))?;
    Ok(Segment { curve: Curve::Line { origin: a, direction }, start: 0.0, end: (b - a).length() })
}

fn lines(corners: &[[f64; 2]], closed: bool) -> Result<Border> {
    let p = |i: usize| at(corners[i % corners.len()][0], corners[i % corners.len()][1], 0.0);
    let count = corners.len() - usize::from(!closed);
    (0..count).map(|i| Ok((i as u32, line(p(i), p(i + 1))?))).collect()
}

fn arc(x: f64, y: f64, radius: f64, start: f64, end: f64) -> Border {
    vec![(0, Segment { curve: Curve::Circle { frame: level(x, y, 0.0), radius }, start, end })]
}

fn circle(x: f64, y: f64, radius: f64) -> Border {
    arc(x, y, radius, 0.0, TAU)
}

fn raised(shapes: &mut Shapes, place: Frame, border: Border, height: f64, solid: bool) -> Result<Body> {
    let step = Extrude { place, borders: &[border], start: 0.0, end: height, taper: [0.0; 2], solid };
    extrude(shapes, &step)
}

fn flat(shapes: &mut Shapes, place: Frame, outline: &Border) -> Result<Body> {
    let curves: Vec<Segment> = outline.iter().map(|(_, curve)| curve.clone()).collect();
    let piece = Piece::outlined(Surface::Plane { frame: place }, &curves, &[])?;
    stitch_pieces(shapes, &[piece], 1e-6, false)?.bodies.pop().ok_or(Error::broken("no sheet"))
}

fn aside(shapes: &mut Shapes, body: &Body, x: f64, y: f64, z: f64) -> Result<Body> {
    moved(shapes, body, &Matrix { origin: at(x, y, z), ..Matrix::IDENTITY })
}

/// A wave of three arcs, as a sheet that stands upright.
fn wave(shapes: &mut Shapes, height: f64) -> Result<Body> {
    let mut way = arc(-24.0, 0.0, 12.0, PI, 0.0);
    way.extend(arc(0.0, 0.0, 12.0, PI, TAU));
    way.extend(arc(24.0, 0.0, 12.0, PI, 0.0));
    raised(shapes, Frame::WORLD, way, height, false)
}

fn from_faces(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let ring = |z: f64, start: f64, end: f64| Segment {
        curve: Curve::Circle { frame: level(0.0, 0.0, z), radius: 15.0 },
        start,
        end,
    };
    let half = |from: f64| -> Result<Piece> {
        let p = |t: f64, z: f64| at(15.0 * t.cos(), 15.0 * t.sin(), z);
        let to = from + PI;
        let sides = [line(p(to, 0.0), p(to, 25.0))?, line(p(from, 25.0), p(from, 0.0))?];
        let [up, down] = sides;
        let borders = vec![vec![ring(0.0, from, to), up, ring(25.0, to, from), down]];
        Ok(Piece { surface: Surface::Cylinder { frame: Frame::WORLD, radius: 15.0 }, borders })
    };
    let lid = |z: f64| Piece {
        surface: Surface::Plane { frame: level(0.0, 0.0, z) },
        borders: vec![vec![ring(z, 0.0, TAU)]],
    };
    let pieces = [half(0.6)?, half(0.6 + PI)?, lid(0.0), lid(25.0)];
    let mut bodies = Vec::new();
    for (piece, [x, y, z]) in
        pieces.iter().zip([[-9.0, 9.0, 0.0], [6.0, -9.0, 0.0], [0.0, 0.0, -14.0], [0.0, 0.0, 14.0]])
    {
        let alone = stitch_pieces(&mut shapes, std::slice::from_ref(piece), 1e-6, false)?;
        bodies.push(aside(&mut shapes, &alone.bodies[0], x - 30.0, y, z)?);
    }
    let whole = stitch_pieces(&mut shapes, &pieces, 1e-6, true)?;
    bodies.push(aside(&mut shapes, &whole.bodies[0], 30.0, 0.0, 0.0)?);
    let words = "faces whose borders are divided differently: a circle beside two halves of one";
    show.add("from_faces", words, &shapes, &bodies.iter().collect::<Vec<_>>())
}

fn trims(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let sheet = wave(&mut shapes, 30.0)?;
    // A plane at the top, a tube across the first arc, a star drawn in front of the last one
    let slope = plane(at(0.0, 0.0, 22.0), at(-0.25, 0.0, 1.0))?;
    let side = plane(at(-24.0, -40.0, 9.0), Vec3::Y)?;
    let tube = raised(&mut shapes, side, circle(0.0, 0.0, 6.0), 80.0, true)?;
    let front = Frame::new(at(24.0, -30.0, 13.0), -Vec3::Y, Vec3::X).ok_or(Error::argument("no frame"))?;
    let star: Vec<[f64; 2]> = (0..10)
        .map(|i| {
            let (radius, turn) = (if i % 2 == 0 { 8.0 } else { 3.5 }, f64::from(i) * PI / 5.0 + PI / 2.0);
            [radius * turn.cos(), radius * turn.sin()]
        })
        .collect();
    let star = [lines(&star, true)?];
    let less = trim(&mut shapes, &sheet, &[Cutter::Plane(&slope)], &Keep::Back)?;
    let less = trim(&mut shapes, &less, &[Cutter::Body(&tube)], &Keep::Outside)?;
    let less = trim(&mut shapes, &less, &[Cutter::Sketch { place: &front, chains: &star }], &Keep::Front)?;
    let before = aside(&mut shapes, &sheet, 0.0, 45.0, 0.0)?;
    show.from(at(0.35, -1.5, 0.8));
    let words = "trim by a plane, a surface, a body or a sketch, and pick the pieces";
    show.add("trim_surface", words, &shapes, &[&less, &before])?;

    let mut shapes = Shapes::default();
    let bent = raised(&mut shapes, Frame::WORLD, arc(0.0, 0.0, 25.0, -2.6, -0.5), 40.0, false)?;
    let round = plane(at(0.0, -40.0, 20.0), Vec3::Y)?;
    let hole = raised(&mut shapes, round, circle(0.0, 0.0, 7.0), 40.0, true)?;
    let edge = raised(&mut shapes, round, circle(0.0, 0.0, 17.0), 40.0, true)?;
    let trimmed = trim(&mut shapes, &bent, &[Cutter::Body(&edge)], &Keep::Inside)?;
    let trimmed = trim(&mut shapes, &trimmed, &[Cutter::Body(&hole)], &Keep::Outside)?;
    let parts = topology(&shapes, &trimmed)?;
    let filled = untrim(&mut shapes, &trimmed, &parts, 0, &Untrim::Holes)?;
    let whole = untrim(&mut shapes, &trimmed, &parts, 0, &Untrim::All { beyond: 0.0 })?;
    let filled = aside(&mut shapes, &filled, 50.0, 0.0, 0.0)?;
    let whole = aside(&mut shapes, &whole, 100.0, 0.0, 0.0)?;
    show.from(at(0.2, -1.5, 0.6));
    show.add("trim_surface", "take away holes and outer borders (untrim)", &shapes, &[&trimmed, &filled, &whole])
}

fn splits(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let sheet = wave(&mut shapes, 26.0)?;
    // The same wave lying down, with a straight piece at each end
    let mut way = lines(&[[-50.0, 0.0], [-36.0, 0.0]], false)?;
    way.extend(arc(-24.0, 0.0, 12.0, PI, 0.0));
    way.extend(arc(0.0, 0.0, 12.0, PI, TAU));
    way.extend(arc(24.0, 0.0, 12.0, PI, 0.0));
    way.extend(lines(&[[36.0, 0.0], [50.0, 0.0]], false)?);
    let lying = Frame::new(at(0.0, 45.0, 13.0), -Vec3::Y, Vec3::X).ok_or(Error::argument("no frame"))?;
    let knife = raised(&mut shapes, lying, way, 90.0, false)?;
    let parts = split(&mut shapes, &sheet, Knife::Body { body: &knife, extend: false })?;
    let mut apart = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        apart.push(aside(&mut shapes, part, 0.0, 0.0, if i * 2 < parts.len() { 5.0 } else { -5.0 })?);
    }
    show.from(at(0.35, -1.5, 0.8));
    show.add("split_body", "a surface body by a plane or another surface", &shapes, &apart.iter().collect::<Vec<_>>())
}

fn apart(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    // A bracket: a corner of two plates with a hole in each
    let outline = lines(&[[0.0, 0.0], [40.0, 0.0], [40.0, 6.0], [6.0, 6.0], [6.0, 30.0], [0.0, 30.0]], true)?;
    let upright = Frame::new(Vec3::ZERO, -Vec3::Y, Vec3::X).ok_or(Error::argument("no frame"))?;
    let solid = raised(&mut shapes, upright, outline, 24.0, true)?;
    let below = raised(&mut shapes, level(24.0, -12.0, -5.0), circle(0.0, 0.0, 6.0), 20.0, true)?;
    let solid = body::cut(&shapes, &solid, &[&below])?;
    let parts = topology(&shapes, &solid)?;
    let find = |x: f64, y: f64, z: f64| {
        let far = |i: &usize| (parts.faces[*i].centre - at(x, y, z)).length();
        let best = (0..parts.faces.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
        best.map(|i| i as u32).ok_or(Error::broken("a body without faces"))
    };
    let (inner, tall) = (find(24.0, -12.0, 6.0)?, find(6.0, -12.0, 18.0)?);
    show.from(at(1.0, -1.3, 0.9));

    let open = delete_faces(&mut shapes, &solid, &parts, &[inner, tall])?;
    let before = aside(&mut shapes, &solid, -50.0, 0.0, 0.0)?;
    show.add("delete_face", "without closing: gives a surface body", &shapes, &[&before, &open])?;

    let sheets = unstitch(&mut shapes, &solid, &parts, &[])?;
    let middle = at(18.0, -12.0, 12.0);
    let mut away = Vec::new();
    for (sheet, face) in sheets.iter().zip(&parts.faces) {
        let way = (face.centre - middle) * 0.7;
        away.push(aside(&mut shapes, sheet, way.x, way.y, way.z)?);
    }
    show.add("stitch", "single faces out of a body (unstitch)", &shapes, &away.iter().collect::<Vec<_>>())?;

    // The same faces but two, sewn together again
    let kept: Vec<&Body> = sheets
        .iter()
        .enumerate()
        .filter(|(i, _)| ![inner, tall].contains(&(*i as u32)))
        .map(|(_, sheet)| sheet)
        .collect();
    let sewn = stitch(&mut shapes, &kept, 1e-3, true)?;
    let mut all: Vec<Body> = Vec::new();
    for (_, sheet) in away.iter().enumerate().filter(|(i, _)| ![inner, tall].contains(&(*i as u32))) {
        all.push(aside(&mut shapes, sheet, -80.0, 0.0, 0.0)?);
    }
    all.extend(sewn.bodies);
    show.add("stitch", "to an open surface body", &shapes, &all.iter().collect::<Vec<_>>())?;

    // Pins show where the front is
    let mut shapes = Shapes::default();
    let sheet = flat(&mut shapes, Frame::WORLD, &lines(&[[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [0.0, 20.0]], true)?)?;
    let back = reverse(&sheet)?;
    let pinned = |shapes: &mut Shapes, sheet: &Body, x: f64| -> Result<Vec<Body>> {
        let normal = if topology(shapes, sheet)?.faces[0].reversed { -Vec3::Z } else { Vec3::Z };
        let mut result = vec![aside(shapes, sheet, x, 0.0, 0.0)?];
        for (a, b) in [(6.0, 5.0), (24.0, 5.0), (24.0, 15.0), (6.0, 15.0), (15.0, 10.0)] {
            result.push(raised(shapes, plane(at(x + a, b, 0.0), normal)?, circle(0.0, 0.0, 1.2), 9.0, true)?);
        }
        Ok(result)
    };
    let mut both = pinned(&mut shapes, &sheet, -20.0)?;
    both.extend(pinned(&mut shapes, &back, 20.0)?);
    show.from(at(0.6, -1.6, 0.35));
    show.add("reverse", "the other side becomes the front", &shapes, &both.iter().collect::<Vec<_>>())
}

/// A tongue: a rectangle with one round end.
fn tongue() -> Result<Border> {
    let mut outline = lines(&[[0.0, 10.0], [0.0, -10.0], [20.0, -10.0]], false)?;
    outline.extend(arc(20.0, 0.0, 10.0, -PI / 2.0, PI / 2.0));
    outline.extend(lines(&[[20.0, 10.0], [0.0, 10.0]], false)?);
    Ok(outline)
}

fn strips(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let sheet = flat(&mut shapes, Frame::WORLD, &tongue()?)?;
    let parts = topology(&shapes, &sheet)?;
    let edges: Vec<u32> = (0..parts.edges.len() as u32).collect();
    let mut all = Vec::new();
    let leans = [Lean::Along, Lean::Square, Lean::Direction(at(1.0, 1.0, 1.5)), Lean::Angle(PI / 3.0)];
    for (i, lean) in leans.into_iter().enumerate() {
        // The first one with sharp corners, the last one with round ones
        let bend = if i == 0 { Bend::Sharp } else { Bend::Round };
        let what = Ruled { face: 0, edges: &edges, lean, length: 8.0, bend };
        let (x, y) = (if i % 2 == 0 { 0.0 } else { 55.0 }, if i < 2 { 0.0 } else { -50.0 });
        for body in ruled(&mut shapes, &sheet, &parts, &what)?.iter().chain([&sheet]) {
            all.push(aside(&mut shapes, body, x, y, 0.0)?);
        }
    }
    show.from(at(0.5, -1.3, 1.3));
    let words = "from an edge: along its face, square to it, in a direction, at an angle";
    show.add("ruled", words, &shapes, &all.iter().collect::<Vec<_>>())?;

    let mut shapes = Shapes::default();
    let ring = |x: f64, z: f64, radius: f64, start: f64| Segment {
        curve: Curve::Circle { frame: level(x, 0.0, z), radius },
        start,
        end: start + TAU,
    };
    let twisted = ruled_between(&mut shapes, &ring(0.0, 0.0, 12.0, 0.0), &ring(0.0, 28.0, 12.0, 2.0))?;
    let aslant = ruled_between(&mut shapes, &ring(36.0, 0.0, 12.0, 0.0), &ring(42.0, 28.0, 7.0, 0.0))?;
    let saddle = ruled_between(
        &mut shapes,
        &line(at(62.0, -12.0, 0.0), at(86.0, -12.0, 20.0))?,
        &line(at(62.0, 12.0, 20.0), at(86.0, 12.0, 0.0))?,
    )?;
    show.from(at(0.5, -1.4, 0.8));
    show.add("ruled", "between two curves", &shapes, &[&twisted, &aslant, &saddle])
}

fn covers(show: &mut Show) -> Result<()> {
    let mut shapes = Shapes::default();
    let star: Vec<[f64; 2]> = (0..14)
        .map(|i| {
            let (radius, turn) = (if i % 2 == 0 { 16.0 } else { 9.0 }, f64::from(i) * PI / 7.0);
            [radius * turn.cos(), radius * turn.sin()]
        })
        .collect();
    let plain = |border: Border| border.into_iter().map(|(_, curve)| curve).collect::<Vec<_>>();
    let star = patch(&mut shapes, &plain(lines(&star, true)?), &[plain(circle(0.0, 0.0, 4.0))])?;
    let place = Matrix { origin: at(40.0, 0.0, 0.0), ..Matrix::IDENTITY };
    let tongue = patch(&mut shapes, &plain(tongue()?), &[])?;
    let tongue = moved(&mut shapes, &tongue, &place)?;
    show.from(at(0.4, -1.0, 1.4));
    show.add("patch", "flat border, any outline", &shapes, &[&star, &tongue])?;

    // Four arcs over the sides of a square
    let mut shapes = Shapes::default();
    let bow = |middle: Vec3, z: Vec3, x: Vec3, high: f64| -> Result<Segment> {
        let radius = (100.0 + high * high) / (2.0 * high);
        let half = (10.0 / radius).asin();
        let frame = Frame::new(middle - Vec3::Z * (radius - high), z, x).ok_or(Error::argument("no frame"))?;
        Ok(Segment { curve: Curve::Circle { frame, radius }, start: PI / 2.0 - half, end: PI / 2.0 + half })
    };
    let sides = [
        bow(at(0.0, -10.0, 0.0), -Vec3::Y, Vec3::X, 6.0)?,
        bow(at(10.0, 0.0, 0.0), Vec3::X, Vec3::Y, 2.0)?,
        bow(at(0.0, 10.0, 0.0), -Vec3::Y, Vec3::X, 4.0)?,
        bow(at(-10.0, 0.0, 0.0), Vec3::X, Vec3::Y, 7.0)?,
    ];
    let sail = patch(&mut shapes, &sides, &[])?;
    show.from(at(0.7, -1.4, 0.7));
    show.add("patch", "three or four sides in no plane", &shapes, &[&sail])?;

    // A tube is closed flat below and round above
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle(0.0, 0.0, 9.0), 18.0, false)?;
    let parts = topology(&shapes, &tube)?;
    let upper = parts.edges.iter().position(|edge| edge.curve.start_point().z > 9.0).unwrap_or(0) as u32;
    let dome = patch_border(&mut shapes, &tube, &parts, upper, Meets::Tangent)?;
    let lid = patch_border(&mut shapes, &tube, &parts, 1 - upper, Meets::Edge)?;
    let whole = stitch(&mut shapes, &[&tube, &dome, &lid], 1e-6, true)?;
    let whole = aside(&mut shapes, &whole.bodies[0], 32.0, 0.0, 0.0)?;
    let (dome, lid) = (aside(&mut shapes, &dome, 0.0, 0.0, 6.0)?, aside(&mut shapes, &lid, 0.0, 0.0, -9.0)?);
    show.from(at(0.5, -1.5, 0.5));
    show.add("patch", "a free border of a surface body, going on from it", &shapes, &[&tube, &dome, &lid, &whole])
}

fn places(show: &mut Show) -> Result<()> {
    // An open corner of three walls: itself, in a mirror, half as large, and six times around an axis
    let mut shapes = Shapes::default();
    let hook = lines(&[[0.0, 0.0], [12.0, 0.0], [12.0, 6.0], [7.0, 6.0]], false)?;
    let hook = raised(&mut shapes, Frame::WORLD, hook, 9.0, false)?;
    let glass = Frame::new(at(-4.0, 0.0, 0.0), Vec3::X, Vec3::Y).ok_or(Error::argument("no frame"))?;
    let twin = moved(&mut shapes, &hook, &mirror(&glass)?)?;
    let small = moved(&mut shapes, &hook, &scale(at(6.0, 30.0, 0.0), 0.5)?)?;
    let mut all = vec![hook.clone(), twin, small];
    let axis = Axis { origin: at(50.0, 0.0, 0.0), direction: Vec3::Z };
    let start = aside(&mut shapes, &hook, 58.0, 0.0, 0.0)?;
    for place in feature::circle(&axis, 6, TAU, false)? {
        all.push(moved(&mut shapes, &start, &place)?);
    }
    show.from(at(0.3, -1.0, 1.3));
    let words = "surface bodies: move, turn, mirror, scale, repeat";
    show.add("move", words, &shapes, &all.iter().collect::<Vec<_>>())?;

    // A tube loses a belt and gets a window through both walls
    let mut shapes = Shapes::default();
    let tube = raised(&mut shapes, Frame::WORLD, circle(0.0, 0.0, 10.0), 40.0, false)?;
    let square = lines(&[[-12.0, -12.0], [12.0, -12.0], [12.0, 12.0], [-12.0, 12.0]], true)?;
    let slab = raised(&mut shapes, level(0.0, 0.0, 24.0), square, 6.0, true)?;
    let across = Frame::new(at(0.0, 20.0, 12.0), -Vec3::Y, Vec3::X).ok_or(Error::argument("no frame"))?;
    let drill = raised(&mut shapes, across, circle(0.0, 0.0, 6.0), 40.0, true)?;
    let tools = [Cutter::Body(&slab), Cutter::Body(&drill)];
    let left = trim(&mut shapes, &tube, &tools, &Keep::Outside)?;
    let left = aside(&mut shapes, &left, 60.0, 0.0, 0.0)?;
    show.from(at(0.5, -1.4, 0.6));
    show.add("trim_surface", "cut by several solids, together or in turn", &shapes, &[&tube, &slab, &drill, &left])
}
