// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Snap hooks, lips, rests and grilles against OpenCascade and OpenSCAD: the cases of `kernel/cases/judged/holes_*.txt`.

#[path = "../../cases/judged.rs"]
mod judged;
#[path = "../../cases/ours.rs"]
mod ours;
mod parts;
mod scene;

use body::{Body, Shapes, Topology, cut, join, topology};
use feature::plastic::{
    Beam, Grid, Grille, Hook, Lip, Opening, Rest, grille, groove, lip, rest, snap_hook, snap_window,
};
use feature::{Extrude, extrude};
use geom::{Frame, Segment, Surface};
use judged::{Case, compare};
use num::{Result, Vec3};
use parts::{arc, block, edge_at, face_at, lines, polygon, raised, upright};
use scene::{rows, scene};
use sketch::Border;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[test]
fn snap_hooks() {
    compare("holes_snap", |case| {
        let mut shapes = Shapes::default();
        let body = scene(&mut shapes, case)?;
        let hook = Hook {
            beam: Beam { length: case.number("length"), thickness: case.two("thick"), width: case.two("wide") },
            undercut: case.number("undercut"),
            hold: case.number("hold").to_radians(),
            lead: case.number("lead").to_radians(),
            land: case.number("land"),
            tip: case.number("tip"),
            foot: case.number("foot"),
        };
        let made = if case.name.starts_with("window") {
            let [room, deep, _] = case.three("window");
            snap_window(&mut shapes, &body, &Frame::WORLD, &hook, room, (deep > 0.0).then_some(deep))?
        } else {
            let hook = snap_hook(&mut shapes, &Frame::WORLD, &hook)?;
            join(&shapes, &[&body, &hook])?
        };
        ours::body(&shapes, &made)
    });
}

/// A rectangle whose corners may be round.
fn plan(length: f64, width: f64, radius: f64, inside: f64) -> Border {
    let (i, r) = (inside, radius - inside);
    if r <= 0.0 {
        return polygon(&[[i, i], [length - i, i], [length - i, width - i], [i, width - i]]);
    }
    let [x, y] = [length - radius, width - radius];
    let mut pieces: Vec<Segment> = Vec::new();
    let turns = [(x, radius, -FRAC_PI_2), (x, y, 0.0), (radius, y, FRAC_PI_2), (radius, radius, PI)];
    for (k, (a, b, start)) in turns.into_iter().enumerate() {
        let next = turns[(k + 1) % 4];
        let round = arc(a, b, r, start, start + FRAC_PI_2);
        let [from, to] = [round.end_point(), arc(next.0, next.1, r, next.2, next.2 + FRAC_PI_2).start_point()];
        pieces.push(round);
        pieces.extend(lines(&[[from.x, from.y], [to.x, to.y]]).into_iter().map(|(_, piece)| piece));
    }
    (0..).zip(pieces).collect()
}

/// A tray that is open above, and the height of its rim.
fn tray(shapes: &mut Shapes, case: &Case) -> Result<(Body, f64)> {
    if let [cup] = &rows(case, "cup")[..] {
        let [radius, high, wall, floor] = cup[..] else { panic!("a cup has four sizes") };
        let whole = upright(shapes, radius, 0.0, high, [0.0; 2])?;
        let inner = upright(shapes, radius - wall, floor, high + 1.0, [0.0; 2])?;
        return Ok((cut(shapes, &whole, &[&inner])?, high));
    }
    let [length, width, high, radius, wall, floor] = case.list("tray")[..] else { panic!("a tray has six sizes") };
    let mut push = |inside: f64, start: f64, end: f64| {
        let borders = &[plan(length, width, radius, inside)];
        extrude(shapes, &Extrude { place: Frame::WORLD, borders, start, end, taper: [0.0; 2], solid: true })
    };
    let (whole, inner) = (push(0.0, 0.0, high)?, push(wall, floor, high + 1.0)?);
    Ok((cut(shapes, &whole, &[&inner])?, high))
}

fn rim(shapes: &Shapes, parts: &Topology, high: f64) -> u32 {
    face_at(
        shapes,
        parts,
        |s| matches!(s, Surface::Plane { frame } if frame.z.z.abs() > 0.9 && (frame.origin.z - high).abs() < 1e-6),
    )
}

#[test]
fn lips_and_grooves() {
    compare("holes_lip", |case| {
        let mut shapes = Shapes::default();
        let (body, high) = tray(&mut shapes, case)?;
        let parts = topology(&shapes, &body)?;
        let [outside, width, height, lean, beside, below] = case.list("own")[..] else { panic!("six sizes of a lip") };
        let edges = rows(case, "edges").first().map(|_| {
            vec![edge_at(&parts, |s| {
                let [a, b] = [s.start_point(), s.end_point()];
                a.z == high && b.z == high && a.y == 0.0 && b.y == 0.0
            })]
        });
        let own = Lip { outside: outside > 0.0, edges, width, height, draft: (lean / height).atan() };
        let face = rim(&shapes, &parts, high);
        let made = if case.number("rise") > 0.0 {
            lip(&mut shapes, &body, &parts, face, &own)?
        } else {
            groove(&mut shapes, &body, &parts, face, &own, [beside, below])?
        };
        ours::body(&shapes, &made)
    });
}

#[test]
fn rests() {
    compare("holes_rest", |case| {
        let mut shapes = Shapes::default();
        let [x, y, dx, dy] = case.list("at")[..] else { panic!("four sizes of a rest") };
        let body = if let [tube] = &rows(case, "tube")[..] {
            let end = |y: f64| Vec3::new(0.0, y, 0.0);
            let outer = parts::round(&mut shapes, tube[0], end(0.0), end(tube[2]))?;
            let low = block(&mut shapes, [200.0, 200.0, 100.0], [-100.0, -1.0, -100.0])?;
            if tube[1] > 0.0 {
                let inner = parts::round(&mut shapes, tube[1], end(-1.0), end(tube[2] + 1.0))?;
                cut(&shapes, &outer, &[&low, &inner])?
            } else {
                cut(&shapes, &outer, &[&low])?
            }
        } else {
            let [length, width, a, b, c, d] = case.list("slab")[..] else { panic!("six sizes of a plate") };
            let side = Frame { origin: Vec3::Y * width, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
            raised(&mut shapes, &side, &[[0.0, a], [length, c], [length, d], [0.0, b]], width)?
        };
        let wall = case.number("wall");
        let own = Rest {
            place: Frame { origin: Vec3::Z * case.number("top"), ..Frame::WORLD },
            borders: &[polygon(&[[x, y], [x + dx, y], [x + dx, y + dy], [x, y + dy]])],
            wall: (wall > 0.0).then_some(wall),
        };
        let made = rest(&mut shapes, &body, &own)?;
        ours::body(&shapes, &made)
    });
}

#[test]
fn grilles() {
    compare("holes_grille", |case| {
        let mut shapes = Shapes::default();
        let (body, high) = if let [disc] = &rows(case, "round")[..] {
            (upright(&mut shapes, disc[0], 0.0, disc[1], [0.0; 2])?, disc[1])
        } else {
            let size = case.three("size");
            (block(&mut shapes, size, [0.0; 3])?, size[2])
        };
        let own = case.list("own");
        let opening = match case.number("kind") as u32 {
            0 => Opening::Round(own[0]),
            1 => Opening::Square(own[0]),
            2 => Opening::Hexagon(own[0]),
            _ => Opening::Slot { length: own[0], width: own[1] },
        };
        let field = case.list("field");
        let outline = if let [a, b, c, d] = field[..] {
            polygon(&[[a, b], [c, b], [c, d], [a, d]])
        } else {
            vec![(0, arc(field[0], field[1], field[2], 0.0, TAU))]
        };
        let ([a, b], depth) = (case.two("start"), case.number("depth"));
        let own = Grille {
            opening,
            grid: Grid {
                start: Vec3::new(a, b, 0.0),
                step: case.two("step"),
                shifted: case.number("shifted") > 0.0,
                turn: case.number("turn").to_radians(),
            },
            margin: case.number("margin"),
            depth: (depth > 0.0).then_some(depth),
        };
        let place = Frame { origin: Vec3::Z * high, ..Frame::WORLD };
        let made = grille(&mut shapes, &body, &place, &[outline], &own)?;
        ours::body(&shapes, &made)
    });
}
