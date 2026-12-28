// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A jewel ring and its gift box: the room in the box is the ring's own box, however the ring stands on show.

use super::exact::{around, cage};
use crate::draw::{at, block, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Frame, Matrix, Result, Shapes, Vec3, cut, join, moved,
    solid::{End, Extrude, cone, extrude, torus},
};
use std::f64::consts::{FRAC_PI_4, FRAC_PI_8};

pub(super) const EXAMPLE: Example = Example {
    key: "ring",
    name: "Gift box for a jewel ring",
    about: "A jeweller wants a gift box that is just large enough for a ring. On the left the ring stands tilted, and \
            the orange frame is its box along the axes of the room, which has much empty space. On the right the same \
            ring lies in the gift box, whose inside is the box along the axes of the ring itself, with a little play.",
    look_at: "Compare the orange frame with the gift box. Tilt and turn the ring on the left: the frame grows and \
              shrinks, but the measure along the ring's own axes, and so the gift box, stays the same.",
    variants: &["along the axes, exact", "along any given axes"],
    settings: &[
        Setting::angle("lean", "Lean of the ring on show", 30.0, 0.0, 60.0),
        Setting::angle("turn", "Turn of the ring on show", 25.0, -60.0, 60.0),
        Setting::length("finger", "Radius of the ring", 22.0, 17.0, 28.0),
        Setting::length("gem", "Radius of the gem", 10.0, 7.0, 13.0),
    ],
    build,
};

/// Thickness of the band, height of the setting above the band, play around the ring and wall of the gift box.
const BAND: f64 = 3.5;
const CUP: f64 = 4.0;
const PLAY: f64 = 1.0;
const WALL: f64 = 2.0;
/// How steeply the sides of the gem lean towards its flat top.
const FACET: f64 = 0.7;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, stone) = (values.number("finger")?, values.number("gem")?);
    let (lean, turn) = (values.angle("lean")?, values.angle("turn")?);
    // The ring stands in the x z plane with the gem at the top. The gem starts where the setting ends.
    let (seat, girdle, high) = (stone + 0.8, radius + BAND + CUP, 0.55 * stone);

    stage.step("Ring", "A round band, a cup that holds the stone, and a gem with eight flat sides.");
    let band = torus(&mut stage.shapes, &Axis { origin: Vec3::ZERO, direction: Vec3::Y }, radius, BAND)?;
    let low = End { centre: Vec3::Z * radius, radius: 4.0 };
    let up = End { centre: Vec3::Z * girdle, radius: seat };
    let cup = cone(&mut stage.shapes, low, up)?;
    let band = cut(&stage.shapes, &band, &[&cup])?;
    let corner =
        |k: i32| at((FRAC_PI_4 * f64::from(k) + FRAC_PI_8).cos(), (FRAC_PI_4 * f64::from(k) + FRAC_PI_8).sin());
    let octagon = polygon(&(0..8).map(|k| corner(k) * stone).collect::<Vec<_>>())?;
    let place = Frame { origin: Vec3::Z * girdle, ..Frame::WORLD };
    let cutting = Extrude { place, borders: &[octagon], start: 0.0, end: high, taper: [0.0, -FACET], solid: true };
    let gem = extrude(&mut stage.shapes, &cutting)?;
    let ring = [&band, &cup, &gem];

    stage.step("On show", "The ring stands tilted and turned. The frame is its box along x, y and z.");
    let turned = |angle: f64, a: Vec3, b: Vec3| {
        let (sin, cos) = angle.sin_cos();
        let spin = |v: Vec3| v + (a * cos + b * sin - a) * v.dot(a) + (b * cos - a * sin - b) * v.dot(b);
        Matrix { x: spin(Vec3::X), y: spin(Vec3::Y), z: spin(Vec3::Z), origin: Vec3::ZERO }
    };
    let roll = turned(0.6, Vec3::Z, Vec3::X);
    let pose = roll.then(&turned(lean, Vec3::Z, Vec3::Y)).then(&turned(turn, Vec3::X, Vec3::Y));
    // How far the ring reaches along a direction: its round band, the two rims of the cup and the corners of the gem.
    let reach = |way: Vec3| {
        let (u, v, w) = (pose.x.dot(way), pose.y.dot(way), pose.z.dot(way));
        let disc = |z: f64, wide: f64| z * w + wide * u.hypot(v);
        let top = stone - high * FACET.tan() / FRAC_PI_8.cos();
        let gem = (0..8).flat_map(|k| [(stone, girdle), (top, girdle + high)].map(|(r, z)| (corner(k) * r, z)));
        let gem = gem.map(|(p, z)| p.x * u + p.y * v + z * w).fold(f64::NEG_INFINITY, f64::max);
        (radius * u.hypot(w) + BAND).max(disc(radius, 4.0)).max(disc(girdle, seat)).max(gem)
    };
    let shown = Matrix { origin: Vec3::new(-radius - 32.0, 0.0, reach(-Vec3::Z)), ..pose };
    let show = put(stage, "On show", &ring, &shown)?;
    let room = around(&stage.shapes, &[&show[0], &show[1], &show[2]], &Frame::WORLD)?;
    for (axis, side, got) in
        [(Vec3::X, "width", room.size().x), (Vec3::Y, "depth", room.size().y), (Vec3::Z, "height", room.size().z)]
    {
        stage.proof(format!("Upright box: {side}"), got, "mm", reach(axis) + reach(-axis));
    }
    let frame = cage(&mut stage.shapes, room, &Frame::WORLD, 1.6)?;
    stage.mark("Box along the axes of the room", frame)?;
    let plate = Vec3::new(room.max.x - room.min.x, room.max.y - room.min.y, 0.0) / 2.0 + Vec3::new(8.0, 8.0, 0.0);
    let middle = Vec3::new(room.middle().x, room.middle().y, room.min.z - 1.6);
    let plinth = block(&mut stage.shapes, middle - plate - Vec3::Z * 4.0, middle + plate)?;
    stage.show("Plinth", Look::Black, plinth)?;

    stage.step("Own axes", "The same tilted ring, measured along the three axes it was built on.");
    let own = Frame { origin: shown.origin, x: shown.x, y: shown.y, z: shown.z };
    let fit = around(&stage.shapes, &[&show[0], &show[1], &show[2]], &own)?;
    let size = fit.size();
    stage.proof("Own box: width", size.x, "mm", 2.0 * (radius + BAND));
    stage.proof("Own box: thickness", size.y, "mm", 2.0 * seat.max(BAND));
    stage.proof("Own box: height", size.z, "mm", radius + BAND + girdle + high);
    let full = room.size();
    stage.note("The upright box holds this many times more", full.x * full.y * full.z / (size.x * size.y * size.z), "");

    stage.step("Gift box", format!("Its inside is the own box with {PLAY} mm of play. The ring lies flat in it."));
    // The measured sizes, laid down: the height of the ring runs to the right, its thickness goes up.
    let inside = Vec3::new(size.z, size.x, size.y) + Vec3::new(PLAY, PLAY, PLAY) * 2.0;
    let corner = Vec3::new(22.0, -inside.y / 2.0, 0.0);
    let flat = Matrix {
        x: Vec3::Y,
        y: Vec3::Z,
        z: Vec3::X,
        origin: corner + Vec3::new(PLAY + radius + BAND, inside.y / 2.0, size.y / 2.0),
    };
    put(stage, "Packed", &ring, &flat)?;
    gift_box(stage, corner, inside)
}

/// The three parts of the ring where the matrix puts them, shown under this name.
fn put(stage: &mut Stage, name: &str, [band, cup, gem]: &[&Body; 3], place: &Matrix) -> Result<[Body; 3]> {
    let band = moved(&mut stage.shapes, band, place)?;
    let cup = moved(&mut stage.shapes, cup, place)?;
    let gem = moved(&mut stage.shapes, gem, place)?;
    stage.show(format!("{name}: band"), Look::Brass, band.clone())?;
    stage.show(format!("{name}: setting"), Look::Steel, cup.clone())?;
    stage.show(format!("{name}: gem"), Look::Blue, gem.clone())?;
    Ok([band, cup, gem])
}

/// A floor under the room, four walls around it, and the lid leaning behind.
fn gift_box(stage: &mut Stage, corner: Vec3, inside: Vec3) -> Result<()> {
    let shapes: &mut Shapes = &mut stage.shapes;
    let out = Vec3::new(WALL, WALL, 0.0);
    let floor = block(shapes, corner - out - Vec3::Z * 3.0, corner + Vec3::new(inside.x, inside.y, 0.0) + out)?;
    let outer = block(shapes, corner - out, corner + inside + out)?;
    let hollow = block(shapes, corner - Vec3::Z, corner + inside + Vec3::Z)?;
    let walls = cut(shapes, &outer, &[&hollow])?;
    // The lid: a plate with a low rim, drawn flat, then stood up behind the box and leaned back.
    let size = Vec3::new(inside.x + 2.0 * WALL, inside.y * 0.75, 0.0);
    let plate = block(shapes, Vec3::ZERO, size + Vec3::Z * 3.0)?;
    let rim = [
        polygon(&[at(0.0, 0.0), at(size.x, 0.0), at(size.x, size.y), at(0.0, size.y)])?,
        polygon(&[at(2.0, 2.0), at(2.0, size.y - 2.0), at(size.x - 2.0, size.y - 2.0), at(size.x - 2.0, 2.0)])?,
    ];
    let rim = raise(shapes, &Frame { origin: Vec3::Z * 3.0, ..Frame::WORLD }, &rim, 4.0)?;
    let lid = join(shapes, &[&plate, &rim])?;
    let (sin, cos) = 1.25_f64.sin_cos();
    let stand = Matrix {
        x: Vec3::X,
        y: Vec3::new(0.0, cos, sin),
        z: Vec3::new(0.0, -sin, cos),
        origin: corner + Vec3::new(-WALL, inside.y + WALL + 9.0, -3.0),
    };
    let lid = moved(shapes, &lid, &stand)?;
    stage.show("Gift box: floor", Look::Black, floor)?;
    stage.show("Gift box: walls", Look::Clear, walls)?;
    stage.show("Gift box: lid", Look::Black, lid)
}
