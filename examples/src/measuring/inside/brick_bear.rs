// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A toy bear built of blocks: a block goes wherever its place lies inside the round bear.

use crate::draw::{block, rod, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Matrix, Result, Shapes, Vec3, join, measure,
    measures::{Place, Thing, Tree, exact_place},
    moved,
    solid::sphere,
    topology,
};

pub(super) const EXAMPLE: Example = Example {
    key: "brick_bear",
    name: "Toy bear built of blocks",
    about: "A round toy bear stands beside the same bear built of small blocks. Space is divided into a grid, and the \
            operation is asked for every place of the grid: is it inside the bear? If yes, a block goes there. The \
            colours come from the same question, asked of the muzzle alone.",
    look_at: "Compare the two bears. Smaller blocks follow the round shape better. With the strict rule, that no corner of \
              a block may stick out, the bear gets thinner. Hide the layers from the top to look inside.",
    variants: &["in a body"],
    settings: &[
        Setting::length("size", "Size of a block", 10.0, 8.0, 16.0),
        Setting::choice("rule", "A block is set when", &["its middle is inside", "all its corners are inside"]),
        Setting::length("ears", "Radius of the ears", 13.0, 9.0, 16.0),
    ],
    build,
};

/// The middle and radius of the muzzle; the eyes, on the front of the head.
const MUZZLE: (Vec3, f64) = (Vec3::new(0.0, -25.0, 96.0), 14.0);
const EYES: [Vec3; 2] = [Vec3::new(-12.0, -26.0, 116.0), Vec3::new(12.0, -26.0, 116.0)];

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (size, strict) = (values.number("size")?, values.choice("rule")? != "its middle is inside");

    stage
        .step("Round bear", "Nine balls joined to one body: trunk, head, two ears, two arms, two legs and the muzzle.");
    let balls = balls(values.number("ears")?);
    let bear = joined(&mut stage.shapes, &balls)?;
    let aside = Matrix { origin: Vec3::X * -125.0, ..Matrix::IDENTITY };
    let shown = moved(&mut stage.shapes, &bear, &aside)?;
    stage.show("Round bear", Look::Wood, shown)?;
    let eyes = EYES.map(|eye| sphere(&mut stage.shapes, eye + aside.origin, 4.0));
    let eyes = eyes.into_iter().collect::<Result<Vec<_>>>()?;
    stage.show("Eyes of the round bear", Look::Black, together(&eyes)?)?;

    stage.step("Ask every place", format!("Places in a grid of {size} mm. Those inside the bear get a block."));
    let inside = Inside::new(&stage.shapes, &bear)?;
    let mut places = Vec::new();
    let (mut asked, mut expected) = (0, 0);
    let half = size / 2.0;
    let sideways = (70.0 / size) as i32;
    for z in 0..(150.0 / size) as i32 {
        for y in -sideways..=sideways {
            for x in -sideways..=sideways {
                let place = Vec3::new(f64::from(x), f64::from(y), f64::from(z)) * size + Vec3::Z * half;
                let corners = (0..8).map(|n| {
                    let side = |bit: i32| if n & bit == 0 { -half } else { half };
                    place + Vec3::new(side(1), side(2), side(4))
                });
                let tests: Vec<Vec3> = if strict { corners.collect() } else { vec![place] };
                asked += 1;
                if tests
                    .iter()
                    .map(|p| inside.has(&stage.shapes, *p))
                    .collect::<Result<Vec<_>>>()?
                    .iter()
                    .all(|yes| *yes)
                {
                    places.push(place);
                }
                // By hand: a place is in the bear when it is nearer to the middle of a ball than its radius.
                let in_a_ball = |p: &Vec3| balls.iter().any(|(middle, radius)| (*p - *middle).length() <= *radius);
                expected += u32::from(tests.iter().all(in_a_ball));
            }
        }
    }
    stage.note("Places asked", f64::from(asked), "");
    stage.proof("Blocks", places.len() as f64, "", f64::from(expected));
    stage.note("Volume of the round bear", measure(&stage.shapes, &bear)?.volume, "mm³");
    stage.note("Volume of the places that got a block", places.len() as f64 * size.powi(3), "mm³");

    stage.step(
        "Set the blocks",
        "Each block is a little smaller than its place. The muzzle is white, the eyes are black.",
    );
    let nearest = |eye: Vec3| {
        let far = |place: &Vec3| (*place - eye - Vec3::Y * -8.0).length();
        (0..places.len()).min_by(|a, b| far(&places[*a]).total_cmp(&far(&places[*b])))
    };
    let eyes = EYES.map(nearest);
    let ball = joined(&mut stage.shapes, &[MUZZLE])?;
    let muzzle = Inside::new(&stage.shapes, &ball)?;
    // One part for each layer, so that layers can be hidden one by one.
    let mut layers: Vec<Vec<Body>> = Vec::new();
    let (mut white, mut black) = (Vec::new(), Vec::new());
    let mut height = f64::NEG_INFINITY;
    for (number, place) in places.iter().enumerate() {
        if place.z > height {
            height = place.z;
            layers.push(Vec::new());
        }
        let side = Vec3::new(1.0, 1.0, 1.0) * (half - size * 0.03);
        let set = block(&mut stage.shapes, *place - side, *place + side)?;
        if eyes.contains(&Some(number)) {
            black.push(set);
        } else if muzzle.has(&stage.shapes, *place)? {
            white.push(set);
        } else if let Some(layer) = layers.last_mut() {
            layer.push(set);
        }
    }
    for (number, layer) in layers.iter().enumerate().filter(|(_, layer)| !layer.is_empty()) {
        stage.show(format!("Layer {}", number + 1), Look::Wood, together(layer)?)?;
    }
    for (name, look, blocks) in [("Muzzle", Look::White, white), ("Eyes", Look::Black, black)] {
        if !blocks.is_empty() {
            stage.show(name, look, together(&blocks)?)?;
        }
    }
    for (name, x) in [("Stand of the round bear", aside.origin.x), ("Stand of the blocks", 0.0)] {
        let stand = rod(&mut stage.shapes, Vec3::new(x, 0.0, -8.0), Vec3::new(x, 0.0, -0.1), 58.0)?;
        stage.show(name, Look::Green, stand)?;
    }
    Ok(())
}

/// Middle and radius of the balls of the bear. It looks to the front.
fn balls(ear: f64) -> Vec<(Vec3, f64)> {
    let mut balls = vec![(Vec3::new(0.0, 0.0, 44.0), 40.0), (Vec3::new(0.0, 0.0, 104.0), 32.0), MUZZLE];
    for side in [-1.0, 1.0] {
        balls.push((Vec3::new(side * 26.0, 0.0, 130.0), ear));
        balls.push((Vec3::new(side * 40.0, -10.0, 60.0), 15.0));
        balls.push((Vec3::new(side * 26.0, -28.0, 17.5), 17.0));
    }
    balls
}

fn joined(shapes: &mut Shapes, balls: &[(Vec3, f64)]) -> Result<Body> {
    let bodies = balls.iter().map(|(middle, radius)| sphere(shapes, *middle, *radius)).collect::<Result<Vec<_>>>()?;
    join(shapes, &bodies.iter().collect::<Vec<_>>())
}

/// A body made ready for many questions.
struct Inside<'a> {
    body: &'a Body,
    faces: echoes_kernel::Topology,
    tree: Tree,
}

impl<'a> Inside<'a> {
    fn new(shapes: &Shapes, body: &'a Body) -> Result<Inside<'a>> {
        Ok(Inside { body, faces: topology(shapes, body)?, tree: Tree::new(&body.mesh)? })
    }

    /// Whether a place lies in the body or on its skin.
    fn has(&self, shapes: &Shapes, place: Vec3) -> Result<bool> {
        let thing = Thing::Body { shapes, mesh: &self.body.mesh, topology: &self.faces, tree: &self.tree };
        let place = exact_place(&thing, place, 0.0)?.ok_or_else(|| Error::broken("a body without an inside"))?;
        Ok(place != Place::Outside)
    }
}
