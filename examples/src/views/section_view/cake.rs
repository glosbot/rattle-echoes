// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A layer cake cut open: sponge full of air bubbles, cream, icing and cherries with their stones.

use super::cut::{sliced, wall_cut};
use crate::draw::{rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Axis, Body, Result, Shapes, Vec3, cut, join,
    solid::{End, cone, sphere, torus},
};
use std::f64::consts::PI;

pub(super) const EXAMPLE: Example = Example {
    key: "cake",
    name: "Layer cake with cherries, cut open",
    about: "A cake shows what it is made of only when it is cut. Layers of sponge with air bubbles, cream between them, a \
            coat of chocolate and cherries with their stones: the section gives the cut face of each of them, with a \
            hole wherever the plane goes through a bubble.",
    look_at: "Move the cut: the holes in the sponge grow and shrink as the plane goes through the bubbles, and the cake gets \
              narrower towards its rim. The cherries are cut as rings around their stones.",
    variants: &["flat areas with holes where a plane cuts bodies, exact curves"],
    settings: &[
        Setting::length("plane", "Cut in front of or behind the middle", 0.0, -5.0, 5.0),
        Setting::count("layers", "Layers of sponge", 3, 2, 4),
        Setting::length("pull", "Cut faces pulled forward", 0.0, 0.0, 80.0),
    ],
    build,
};

/// Radius of the cake, height of a layer of sponge and of cream, thickness of the chocolate.
const RADIUS: f64 = 62.0;
const SPONGE: f64 = 16.0;
const CREAM: f64 = 5.0;
const COAT: f64 = 3.0;
/// The bubbles of one layer: x, y, height over the bottom of the layer and radius. Each lies wholly in the sponge.
const BUBBLES: [(f64, f64, f64, f64); 11] = [
    (-50.0, 2.2, 7.0, 3.2),
    (-40.0, -3.3, 9.5, 4.3),
    (-28.0, 4.8, 6.0, 2.7),
    (-19.0, -1.2, 9.0, 5.2),
    (-6.0, 6.3, 7.5, 3.4),
    (4.0, -4.7, 10.0, 3.8),
    (14.0, 1.7, 6.5, 4.6),
    (27.0, -2.8, 9.0, 2.6),
    (35.0, 3.1, 8.0, 5.1),
    (46.0, -5.6, 7.0, 3.6),
    (53.0, 1.1, 11.0, 2.4),
];
/// Radius of a cherry and of its stone.
const CHERRY: (f64, f64) = (9.0, 4.0);

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (plane, layers, pull) = (values.number("plane")?, values.count("layers")?, values.number("pull")?);
    let place = (plane, pull);

    stage.step("Plate", "A cake plate on a foot.");
    let plate = plate(&mut stage.shapes)?;
    stage.step("Cake", "Sponge with air bubbles, cream between the layers, a coat of chocolate over side and top.");
    let mut sponges = Vec::new();
    let mut creams = Vec::new();
    for layer in 0..layers {
        let low = f64::from(layer) * (SPONGE + CREAM);
        sponges.push(sponge(&mut stage.shapes, low, layer)?);
        if layer + 1 < layers {
            creams.push(rod(&mut stage.shapes, Vec3::Z * (low + SPONGE), Vec3::Z * (low + SPONGE + CREAM), RADIUS)?);
        }
    }
    let top = f64::from(layers) * (SPONGE + CREAM) - CREAM;
    let coat = coat(&mut stage.shapes, top)?;

    stage.step("Section", "An upright plane through the cake. The half in front is taken away.");
    sliced(stage, "Plate", &plate, (Look::White, Look::Blue), place)?;
    let mut crumb = 0.0;
    for (number, body) in sponges.iter().enumerate() {
        let name = format!("Sponge {}", number + 1);
        crumb += sliced(stage, &name, body, (Look::Wood, Look::Yellow), place)?;
    }
    for (number, body) in creams.iter().enumerate() {
        sliced(stage, &format!("Cream {}", number + 1), body, (Look::White, Look::White), place)?;
    }
    let shell = sliced(stage, "Chocolate coat", &coat, (Look::Copper, Look::Black), place)?;
    cherries(stage, top + COAT, place)?;

    let chord = 2.0 * (RADIUS * RADIUS - plane * plane).sqrt();
    let holes: f64 = (0..layers)
        .flat_map(bubbles)
        .filter(|(centre, radius)| (centre.y - plane).abs() < *radius)
        .map(|(centre, radius)| PI * (radius * radius - (centre.y - plane).powi(2)))
        .sum();
    stage.proof("Cut area of the sponge, holes taken away", crumb, "mm²", f64::from(layers) * chord * SPONGE - holes);
    let sides = wall_cut(RADIUS + COAT, RADIUS, plane, top);
    let lid = 2.0 * ((RADIUS + COAT) * (RADIUS + COAT) - plane * plane).sqrt() * COAT;
    stage.proof("Cut area of the chocolate coat", shell, "mm²", sides + lid);
    stage.note("Area of all holes in the sponge", holes, "mm²");
    Ok(())
}

/// Where the bubbles of a layer lie. From layer to layer they are mirrored.
fn bubbles(layer: u32) -> impl Iterator<Item = (Vec3, f64)> {
    let flip = if layer.is_multiple_of(2) { 1.0 } else { -1.0 };
    let low = f64::from(layer) * (SPONGE + CREAM);
    BUBBLES.iter().map(move |&(x, y, z, radius)| (Vec3::new(flip * x, y * flip, low + z), radius))
}

fn sponge(shapes: &mut Shapes, low: f64, layer: u32) -> Result<Body> {
    let whole = rod(shapes, Vec3::Z * low, Vec3::Z * (low + SPONGE), RADIUS)?;
    let holes = bubbles(layer).map(|(centre, radius)| sphere(shapes, centre, radius)).collect::<Result<Vec<_>>>()?;
    cut(shapes, &whole, &holes.iter().collect::<Vec<_>>())
}

/// The chocolate: a shell over the side and the top.
fn coat(shapes: &mut Shapes, top: f64) -> Result<Body> {
    let whole = rod(shapes, Vec3::ZERO, Vec3::Z * (top + COAT), RADIUS + COAT)?;
    let inside = rod(shapes, Vec3::Z * -2.0, Vec3::Z * top, RADIUS)?;
    cut(shapes, &whole, &[&inside])
}

fn plate(shapes: &mut Shapes) -> Result<Body> {
    let up = |z: f64| Vec3::Z * z;
    let foot = cone(shapes, End { centre: up(-36.0), radius: 44.0 }, End { centre: up(-28.0), radius: 18.0 })?;
    let stem = rod(shapes, up(-29.0), up(-6.0), 16.0)?;
    let dish = rod(shapes, up(-7.0), up(0.0), 82.0)?;
    let rim = torus(shapes, &Axis { origin: up(-3.0), direction: Vec3::Z }, 82.0, 4.0)?;
    join(shapes, &[&foot, &stem, &dish, &rim])
}

/// Cherries on top: two on the cut line are cut, three stand behind them.
fn cherries(stage: &mut Stage, top: f64, place: (f64, f64)) -> Result<()> {
    // A cherry is flat where it sits on the chocolate.
    let ball = |shapes: &mut Shapes, x: f64, y: f64| -> Result<(Body, Vec3)> {
        let middle = Vec3::new(x, y, top + CHERRY.0 - 1.5);
        let round = sphere(shapes, middle, CHERRY.0)?;
        let under = rod(shapes, Vec3::new(x, y, top - 6.0), Vec3::new(x, y, top), CHERRY.0 + 2.0)?;
        Ok((cut(shapes, &round, &[&under])?, middle))
    };
    for (name, x) in [("Left cherry", -34.0), ("Right cherry", 34.0)] {
        let shapes = &mut stage.shapes;
        let (whole, middle) = ball(shapes, x, 1.3)?;
        let pit = sphere(shapes, middle, CHERRY.1)?;
        let flesh = cut(shapes, &whole, &[&pit])?;
        sliced(stage, name, &flesh, (Look::Red, Look::Red), place)?;
        sliced(stage, &format!("{name}: stone"), &pit, (Look::Wood, Look::White), place)?;
    }
    let shapes = &mut stage.shapes;
    let mut back = Vec::new();
    for (x, y) in [(-22.0, 36.0), (0.0, 44.0), (22.0, 36.0)] {
        back.push(ball(shapes, x, y)?.0);
    }
    let back = together(&back)?;
    stage.show("Cherries behind", Look::Red, back)
}
