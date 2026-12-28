// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Windows and doors with everything around them.

use crate::frame::side;
use crate::kit::{House, Side, Stage, Tag, tag};
use crate::looks::Look;
use crate::plan::{BOARD, Kind, Opening, Wall, walls};
use crate::skin::{CASING, SHEATHING};
use echoes_kernel::{Body, Result, Shapes, Vec3, cut, solid::sphere};

/// The thickness of the boards that line an opening.
const LINING: f64 = 18.0;
/// The thickness of a leaf.
const LEAF: f64 = 40.0;

/// All of them. The parts of an opening have its number as their group.
pub fn build(house: &mut House) -> Result<()> {
    let mut number = 0;
    for wall in walls() {
        for opening in wall.openings {
            number += 1;
            one(house, &wall, opening, number)?;
        }
    }
    crate::skin::baseboards(house)
}

/// A rectangle in an opening: from, to, low, high.
type Hole = (f64, f64, f64, f64);

/// Four boards of this width inside a rectangle, or three where `foot` is false. They lie between two depths.
fn ring(house: &mut House, tag: Tag, line: &Side, hole: Hole, width: f64, depth: (f64, f64), foot: bool) -> Result<()> {
    let (a, b, low, high) = hole;
    house.over(tag, line.area((a, a + width), depth), low, high)?;
    house.over(tag, line.area((b - width, b), depth), low, high)?;
    house.over(tag, line.area((a + width, b - width), depth), high - width, high)?;
    if foot {
        house.over(tag, line.area((a + width, b - width), depth), low, low + width)?;
    }
    Ok(())
}

fn inside((a, b, low, high): Hole, by: f64, foot: bool) -> Hole {
    (a + by, b - by, if foot { low + by } else { low }, high - by)
}

fn one(house: &mut House, wall: &Wall, opening: &Opening, number: u32) -> Result<()> {
    let line = side(wall);
    let of = |name, look| tag(name, look, Stage::Openings, number);
    let (a, b) = wall.place(opening);
    let hole = (a, b, opening.sill, opening.head);
    let foot = opening.sill > 0.0;
    let outer = wall.depth > 100.0;
    // From the wall boards outside, or the plasterboard, to the plasterboard inside
    let near = if outer { -SHEATHING } else { -BOARD };
    let far = wall.depth + BOARD;
    ring(house, of("Lining", Look::White), &line, hole, LINING, (near, far), foot)?;
    let around = |by: f64| (a - by, b + by, if foot { opening.sill - by } else { 15.0 }, opening.head + by);
    ring(house, of("Casing", Look::White), &line, around(62.0), 70.0, (far, far + 14.0), foot)?;
    if outer {
        let mut frame = around(CASING - 5.0);
        if !foot {
            frame.2 = 0.0;
        }
        ring(house, of("Outer casing", Look::White), &line, frame, CASING, (near - 32.0, near), foot)?;
        if !foot {
            house.over(of("Threshold", Look::Steel), line.area((a + LINING, b - LINING), (near, far)), 0.0, 14.0)?;
        }
    } else {
        ring(house, of("Casing", Look::White), &line, around(62.0), 70.0, (near - 14.0, near), foot)?;
        let floor = line.area((a + LINING, b - LINING), (near, far));
        house.over(of("Threshold", Look::Oak), floor, 0.0, 12.0)?;
    }

    let free = inside(hole, LINING, foot);
    let (a, b, _, high) = free;
    match opening.kind {
        Kind::Window(lights) => window(house, &line, number, free, lights, Look::Glass),
        Kind::Frosted => window(house, &line, number, free, 1, Look::Frosted),
        Kind::Front => front_door(house, &line, number, (a, b, 16.0, high)),
        Kind::Back => {
            let hole = (a + 3.0, b - 3.0, 17.0, high - 3.0);
            glass_leaf(house, &line, number, hole, (50.0, 94.0), Look::White, 110.0)?;
            handle(house, &line, number, (b - 58.0, 1_000.0), (50.0, 94.0))
        }
        Kind::Slider => {
            ring(house, of("Door frame", Look::Black), &line, (a, b, 14.0, high), 45.0, (14.0, 110.0), false)?;
            let (a, b, middle) = (a + 47.0, b - 47.0, (a + b) / 2.0);
            let (low, high) = (16.0, high - 47.0);
            glass_leaf(house, &line, number, (a, middle + 35.0, low, high), (20.0, 58.0), Look::Black, 70.0)?;
            glass_leaf(house, &line, number, (middle - 35.0, b, low, high), (64.0, 102.0), Look::Black, 70.0)?;
            let grip = line.area((middle + 65.0, middle + 85.0), (102.0, 130.0));
            house.over(of("Handle", Look::Black), grip, 850.0, 1_250.0)
        }
        Kind::Door(end, ahead) => {
            // `end` and `ahead` speak of larger coordinates; along the line they can be turned round
            let end = end == (line.along.0 + line.along.1 > 0.0);
            let ahead = ahead == (line.out.0 + line.out.1 > 0.0);
            open_door(house, &line, number, (a, b, high), (near, far), end, ahead)
        }
        Kind::Closet => {
            let middle = (a + b) / 2.0;
            let leaf = of("Closet door", Look::White);
            panelled(house, leaf, &line, (a + 4.0, middle + 40.0), (12.0, 42.0), (18.0, high - 4.0))?;
            panelled(house, leaf, &line, (middle - 40.0, b - 4.0), (48.0, 78.0), (18.0, high - 4.0))
        }
        Kind::Passage => Ok(()),
    }
}

fn window(house: &mut House, line: &Side, number: u32, hole: Hole, lights: u32, pane: Look) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Openings, number);
    ring(house, of("Window frame", Look::Black), line, hole, 45.0, (14.0, 90.0), true)?;
    let (a, b, low, high) = inside(hole, 45.0, true);
    let post = 40.0;
    let wide = (b - a - post * f64::from(lights - 1)) / f64::from(lights);
    for i in 0..lights {
        let from = a + f64::from(i) * (wide + post);
        if i > 0 {
            house.over(of("Post", Look::Black), line.area((from - post, from), (14.0, 90.0)), low, high)?;
        }
        // Two sashes, one above the other, each a little farther in
        let middle = (low + high) / 2.0;
        for (sash, depth) in [
            ((from, from + wide, middle - 18.0, high), (22.0, 50.0)),
            ((from, from + wide, low, middle + 18.0), (52.0, 80.0)),
        ] {
            glass_in(house, line, number, sash, depth, (Look::Black, pane), 36.0)?;
        }
    }
    // The sill inside
    let (a, b, low, _) = hole;
    let plan = line.area((a - 60.0, b + 60.0), (152.5 + 14.0, 152.5 + 50.0));
    house.over(of("Window sill", Look::White), plan, low - 18.0, low)
}

fn glass_in(
    house: &mut House,
    line: &Side,
    number: u32,
    hole: Hole,
    depth: (f64, f64),
    (frame, pane): (Look, Look),
    width: f64,
) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Openings, number);
    ring(house, of("Sash", frame), line, hole, width, depth, true)?;
    let (a, b, low, high) = inside(hole, width, true);
    let middle = (depth.0 + depth.1) / 2.0;
    house.over(of("Glass", pane), line.area((a, b), (middle - 3.0, middle + 3.0)), low, high)
}

fn glass_leaf(
    house: &mut House,
    line: &Side,
    number: u32,
    hole: Hole,
    depth: (f64, f64),
    look: Look,
    width: f64,
) -> Result<()> {
    glass_in(house, line, number, hole, depth, (look, Look::Glass), width)
}

fn front_door(house: &mut House, line: &Side, number: u32, (a, b, low, high): Hole) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Openings, number);
    let (a, b, high, depth) = (a + 3.0, b - 3.0, high - 3.0, (40.0, 84.0));
    // Three lights in the upper half, four boards below
    let (left, right, split) = (a + 130.0, b - 130.0, 1_250.0);
    let door = of("Front door", Look::Door);
    house.over(door, line.area((a, left), depth), low, high)?;
    house.over(door, line.area((right, b), depth), low, high)?;
    house.over(door, line.area((left, right), depth), low, low + 200.0)?;
    house.over(door, line.area((left, right), depth), split - 120.0, split)?;
    house.over(door, line.area((left, right), depth), high - 140.0, high)?;
    let wide = (right - left) / 4.0;
    for i in 0..4 {
        let from = left + wide * f64::from(i);
        let board = line.area((from + 2.0, from + wide - 2.0), (52.0, 72.0));
        house.over(door, board, low + 200.0, split - 120.0)?;
    }
    let tall = (high - 140.0 - split) / 3.0;
    for i in 0..3 {
        let from = split + tall * f64::from(i);
        if i > 0 {
            house.over(door, line.area((left, right), depth), from - 14.0, from + 14.0)?;
        }
        let (foot, top) =
            (if i > 0 { from + 14.0 } else { from }, if i < 2 { from + tall - 14.0 } else { from + tall });
        house.over(of("Glass", Look::Glass), line.area((left, right), (58.0, 64.0)), foot, top)?;
    }
    handle(house, line, number, (b - 65.0, 1_000.0), depth)
}

/// Two round knobs on a shaft beside each face of a leaf.
fn handle(house: &mut House, line: &Side, number: u32, (u, z): (f64, f64), depth: (f64, f64)) -> Result<()> {
    let of = tag("Knob", Look::Brass, Stage::Openings, number);
    for (face, way) in [(depth.0, -1.0), (depth.1, 1.0)] {
        house.rod(of, line.over(u, face, z), line.over(u, face + way * 28.8, z), (11.0, 11.0))?;
        let middle = line.over(u, face + way * 53.9, z);
        house.made(of, "knob", middle, |shapes| sphere(shapes, Vec3::ZERO, 25.0))?;
    }
    Ok(())
}

fn open_door(
    house: &mut House,
    line: &Side,
    number: u32,
    (a, b, high): (f64, f64, f64),
    (near, far): (f64, f64),
    end: bool,
    ahead: bool,
) -> Result<()> {
    let of = |name, look| tag(name, look, Stage::Openings, number);
    let wide = b - a - 6.0;
    let u = if end { (b - 4.0 - LEAF, b - 4.0) } else { (a + 4.0, a + 4.0 + LEAF) };
    let out = if ahead { (far + 4.0, far + 4.0 + wide) } else { (near - 4.0 - wide, near - 4.0) };
    // The leaf stands across the wall, so its own line is turned
    let turned = Side { at: line.point(u.0, out.0), along: line.out, out: line.along };
    panelled(house, of("Door", Look::White), &turned, (0.0, wide), (0.0, LEAF), (18.0, high - 4.0))?;
    let knob = if ahead { wide - 65.0 } else { 65.0 };
    handle(house, &turned, number, (knob, 1_000.0), (0.0, LEAF))
}

/// A leaf with two sunken panels on both faces, cut by the kernel.
pub fn panelled(
    house: &mut House,
    tag: Tag,
    line: &Side,
    u: (f64, f64),
    depth: (f64, f64),
    (low, high): (f64, f64),
) -> Result<()> {
    let (wide, thick, tall) = (u.1 - u.0, depth.1 - depth.0, high - low);
    let level = line.is_level();
    let key = format!("leaf {wide:.2} {thick:.2} {tall:.2} {level}");
    let middle = line.over((u.0 + u.1) / 2.0, (depth.0 + depth.1) / 2.0, (low + high) / 2.0);
    house.made(tag, &key, middle, |shapes| {
        let mut part =
            |a: (f64, f64), n: (f64, f64), z: (f64, f64)| -> Result<Body> { flat_box(shapes, level, a, n, z) };
        let (w, t, h) = (wide / 2.0, thick / 2.0, tall / 2.0);
        let leaf = part((-w, w), (-t, t), (-h, h))?;
        let rail = 105.0_f64.min(wide / 5.0);
        let mut cuts = Vec::new();
        for z in [(-h + 200.0, -h + 0.42 * tall), (-h + 0.42 * tall + 110.0, h - 120.0)] {
            cuts.push(part((-w + rail, w - rail), (-t - 5.0, -t + 9.0), z)?);
            cuts.push(part((-w + rail, w - rail), (t - 9.0, t + 5.0), z)?);
        }
        cut(shapes, &leaf, &cuts.iter().collect::<Vec<_>>())
    })
}

/// A box by its reach along a wall, across it and upward.
pub fn flat_box(shapes: &mut Shapes, level: bool, u: (f64, f64), n: (f64, f64), z: (f64, f64)) -> Result<Body> {
    let (x, y) = if level { (u, n) } else { (n, u) };
    let outline = crate::kit::straight(&[(x.0, y.0), (x.1, y.0), (x.1, y.1), (x.0, y.1)])?;
    crate::kit::raise(shapes, &[outline], z.0, z.1)
}
