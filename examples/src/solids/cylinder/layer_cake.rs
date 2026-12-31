// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A round cake with a piece pulled out: every layer is a slice of a cylinder by an angle.

use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Frame, Result, Shapes, Vec3, cut, join, measure,
    solid::{End, cone, cone_slice, sphere},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "layer_cake",
    name: "Cake with a piece pulled out",
    about: "Sponge, cream and icing are cylinders of which only a slice is made, by an angle. The cake takes all of the \
            turn but one piece, and that piece is made by the same call with the rest of the angle.",
    look_at: "Change the angle of the piece: cake and piece always add up to the whole. The two flat cuts run exactly \
              through the axis.",
    variants: &["only a slice of it by an angle"],
    settings: &[
        Setting::angle("piece", "Angle of a piece", 45.0, 20.0, 180.0),
        Setting::length("radius", "Radius of the cake", 110.0, 85.0, 130.0),
        Setting::count("layers", "Layers of sponge", 3, 1, 5),
        Setting::length("out", "How far the piece is pulled out", 70.0, 0.5, 110.0),
    ],
    build,
};

/// Thickness of a layer of sponge, of the cream between two of them, and of the icing.
const SPONGE: f64 = 20.0;
const CREAM: f64 = 6.0;
const ICING: f64 = 5.0;

/// One part of the cake: where its axis stands, and which angle it takes.
struct Part {
    place: Frame,
    angle: f64,
    name: &'static str,
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (piece, radius) = (values.angle("piece")?, values.number("radius")?);
    let (layers, out) = (values.count("layers")?, values.number("out")?);
    let height = f64::from(layers) * (SPONGE + CREAM) - CREAM;

    stage.step("Plate", "A flat cone with its larger end on top, large enough for the piece as well.");
    let wide = radius + out + 25.0;
    let end = |z: f64, radius: f64| End { centre: Vec3::Z * z, radius };
    let plate = cone(&mut stage.shapes, end(-12.0, 0.6 * wide), end(0.0, wide))?;
    stage.show("Plate", Look::Blue, plate)?;

    // The gap looks to the right, so that one sees into it and onto one side of the piece.
    let ahead = -12f64.to_radians();
    let along = Vec3::new(ahead.cos(), ahead.sin(), 0.0);
    let cake = Part { place: turned(Vec3::ZERO, ahead + piece / 2.0), angle: TAU - piece, name: "cake" };
    let slice = Part { place: turned(along * out, ahead - piece / 2.0), angle: piece, name: "piece" };

    let mut sponge = 0.0;
    for part in [&cake, &slice] {
        stage.step(
            if part.name == "cake" { "Cake" } else { "Piece" },
            format!("Each layer is a cylinder over {:.0} degrees.", part.angle.to_degrees()),
        );
        let (mut light, mut white) = (Vec::new(), Vec::new());
        for layer in 0..layers {
            let low = f64::from(layer) * (SPONGE + CREAM);
            light.push(disc(&mut stage.shapes, part, low, radius, SPONGE)?);
            if layer + 1 < layers {
                white.push(disc(&mut stage.shapes, part, low + SPONGE, radius, CREAM)?);
            }
        }
        let layers = together(&light)?;
        sponge += measure(&stage.shapes, &layers)?.volume;
        stage.show(format!("Sponge of the {}", part.name), Look::Yellow, layers)?;
        if !white.is_empty() {
            stage.show(format!("Cream in the {}", part.name), Look::White, together(&white)?)?;
        }
        // The icing is a larger slice without the smaller one.
        let outside = disc(&mut stage.shapes, part, 0.0, radius + ICING, height + ICING)?;
        let inside = disc(&mut stage.shapes, part, 0.0, radius, height)?;
        let icing = cut(&stage.shapes, &outside, &[&inside])?;
        stage.show(format!("Icing of the {}", part.name), Look::Red, icing)?;
    }
    stage.proof("Sponge of cake and piece", sponge, "mm³", PI * radius * radius * SPONGE * f64::from(layers));

    stage.step("Cream and cherries", "One whirl of cream with a cherry for each piece that the cake still gives.");
    let pieces = ((cake.angle / piece + 1e-9).floor() as u32).min(16);
    let mut spots = vec![spot(&slice.place, piece / 2.0, 0.72 * radius)];
    let share = cake.angle / f64::from(pieces);
    spots.extend((0..pieces).map(|i| spot(&cake.place, (f64::from(i) + 0.5) * share, 0.72 * radius)));
    let (mut whirls, mut cherries) = (Vec::new(), Vec::new());
    let top = Vec3::Z * (height + ICING);
    let size = (0.72 * radius * (piece / 2.0).sin() * 0.8).min(13.0);
    for foot in spots.iter().map(|spot| *spot + top) {
        let bottom = End { centre: foot, radius: size };
        let upper = End { centre: foot + Vec3::Z * size, radius: 0.55 * size };
        let whirl = cone(&mut stage.shapes, bottom, upper)?;
        let middle = foot + Vec3::Z * (1.45 * size);
        let cherry = sphere(&mut stage.shapes, middle, 0.62 * size)?;
        let stalk = rod(&mut stage.shapes, middle, middle + Vec3::new(0.4, 0.0, 1.6) * size, 0.07 * size)?;
        whirls.push(cut(&stage.shapes, &whirl, &[&cherry])?);
        cherries.push(join(&stage.shapes, &[&cherry, &stalk])?);
    }
    stage.show("Whirls of cream", Look::White, together(&whirls)?)?;
    stage.show("Cherries", Look::Copper, together(&cherries)?)
}

/// An upright frame whose x axis points along this angle.
fn turned(origin: Vec3, angle: f64) -> Frame {
    let (sin, cos) = angle.sin_cos();
    Frame { origin, x: Vec3::new(cos, sin, 0.0), y: Vec3::new(-sin, cos, 0.0), z: Vec3::Z }
}

/// A place on a part of the cake, by its angle from the first cut and its distance from the axis.
fn spot(place: &Frame, angle: f64, radius: f64) -> Vec3 {
    place.point(Vec3::new(angle.cos(), angle.sin(), 0.0) * radius)
}

/// One layer of a part of the cake.
fn disc(shapes: &mut Shapes, part: &Part, low: f64, radius: f64, height: f64) -> Result<Body> {
    let place = Frame { origin: part.place.origin + Vec3::Z * low, ..part.place };
    cone_slice(shapes, &place, [radius; 2], height, part.angle)
}
