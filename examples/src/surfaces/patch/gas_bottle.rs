// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A gas bottle: an open tube, closed flat below and round above, then sewn together and made thick.

use crate::draw::{arc, block, circle, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Frame, Matrix, Result, Vec3,
    curve::Segment,
    cut, join, measure, moved,
    solid::{Extrude, extrude},
    surface::{Meets, patch, patch_border, stitch, thicken},
    topology,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "gas_bottle",
    name: "Gas bottle",
    about: "A bottle for gas, as for a camping stove, in half its size. It begins as an open tube without a thickness. Two \
            patches close its free borders: a flat one below, and one above that goes on from the wall without an edge, \
            which gives half a ball. The foot is a flat patch too, with an outline like a clover leaf and holes in it.",
    look_at: "The cut bottle shows how the round end goes on from the wall. The two patches stand beside it as they came \
              out of the step, before they were sewn to the tube.",
    variants: &["a free border of a surface body, going on from it", "flat border, any outline"],
    settings: &[
        Setting::length("radius", "Radius of the bottle", 36.0, 24.0, 44.0),
        Setting::length("height", "Height of the tube", 74.0, 40.0, 110.0),
        Setting::length("wall", "Thickness of the wall", 3.0, 1.0, 6.0),
        Setting::count("feet", "Lobes of the foot", 4, 3, 6),
    ],
    build,
};

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (radius, height, wall) = (values.number("radius")?, values.number("height")?, values.number("wall")?);

    stage.step(
        "Tube",
        format!("A round wall of {radius} mm radius and {height} mm height, without a thickness, open at both ends."),
    );
    let tube = Extrude {
        place: Frame::WORLD,
        borders: &[circle(Vec3::ZERO, radius)],
        start: 0.0,
        end: height,
        taper: [0.0; 2],
        solid: false,
    };
    let tube = extrude(&mut stage.shapes, &tube)?;
    stage.before("Open tube", tube.clone())?;

    stage.step(
        "Two patches",
        "Each closes one free border of the tube: the lower one flat, the upper one without an edge.",
    );
    let borders = topology(&stage.shapes, &tube)?;
    let upper = borders.edges.iter().position(|edge| edge.curve.start_point().z > height / 2.0);
    let upper = upper.ok_or_else(|| Error::broken("a tube without an upper border"))? as u32;
    let dome = patch_border(&mut stage.shapes, &tube, &borders, upper, Meets::Tangent)?;
    let bottom = patch_border(&mut stage.shapes, &tube, &borders, 1 - upper, Meets::Edge)?;
    let area = measure(&stage.shapes, &dome)?.area;
    stage.proof("Area of the round patch, half a ball", area, "mm²", TAU * radius * radius);
    let aside = |x: f64, z: f64| Matrix { origin: Vec3::new(x, 0.0, z), ..Matrix::IDENTITY };
    let seen = moved(&mut stage.shapes, &dome, &aside(-2.4 * radius, 14.0))?;
    stage.show("Upper patch", Look::Red, seen)?;
    let seen = moved(&mut stage.shapes, &bottom, &aside(-2.4 * radius, -8.0))?;
    stage.show("Lower patch", Look::Yellow, seen)?;

    stage.step(
        "Sewn and thick",
        format!("The three become one closed skin. Then it gets a wall of {wall} mm, inwards."),
    );
    let skin = stitch(&mut stage.shapes, &[&tube, &dome, &bottom], 1e-6, false)?.bodies.swap_remove(0);
    let bottle = thicken(&mut stage.shapes, &skin, -wall, false)?;
    let ball = |radius: f64, height: f64| PI * radius * radius * (height + radius * 2.0 / 3.0);
    let formula = ball(radius, height) - ball(radius - wall, height - wall);
    stage.proof("Volume of the steel", measure(&stage.shapes, &bottle)?.volume, "mm³", formula);
    stage.note("Volume of the gas", ball(radius - wall, height - wall), "mm³");

    stage.step("Mouth", "A thread piece on the top, with a hole through the wall for the gas.");
    let top = height + radius;
    let neck = rod(&mut stage.shapes, Vec3::Z * (top - 2.0 - wall / 2.0), Vec3::Z * (top + 14.0), 9.0)?;
    let ring = rod(&mut stage.shapes, Vec3::Z * (top + 3.0), Vec3::Z * (top + 6.0), 12.0)?;
    let drill = rod(&mut stage.shapes, Vec3::Z * (top - 2.0 * wall - 4.0), Vec3::Z * (top + 20.0), 4.5)?;
    let whole = join(&stage.shapes, &[&bottle, &neck, &ring])?;
    let whole = cut(&stage.shapes, &whole, &[&drill])?;
    stage.show("Bottle", Look::Green, whole.clone())?;

    let lobes = values.count("feet")?;
    stage.step(
        "Foot",
        format!("{lobes} lobes: arcs in one plane, closed by one flat patch with {} holes, 4 mm thick.", lobes + 1),
    );
    let clover = Clover::new(lobes, radius);
    let foot = patch(&mut stage.shapes, &clover.outline(), &clover.holes(radius * 0.25))?;
    stage.proof("Area of the foot", measure(&stage.shapes, &foot)?.area, "mm²", clover.area(radius * 0.25));
    let foot = thicken(&mut stage.shapes, &foot, -4.0, false)?;
    let foot = moved(&mut stage.shapes, &foot, &aside(0.0, -0.05))?;
    stage.show("Foot", Look::Black, foot)?;

    stage.step("Cut open", "The same bottle without its front half, beside it.");
    let far = 400.0;
    let front = block(&mut stage.shapes, Vec3::new(-far, -far, -far), Vec3::new(far, 0.0, far))?;
    let half = cut(&stage.shapes, &whole, &[&front])?;
    let half = moved(&mut stage.shapes, &half, &aside(2.5 * radius, 0.0))?;
    stage.show("Bottle, cut open", Look::Blue, half)
}

/// The outline of the foot: round lobes around the axis, and round valleys between them that touch them smoothly.
struct Clover {
    lobes: u32,
    /// Half of the angle from lobe to lobe.
    half: f64,
    /// The distances of the lobes and of the centres of the valleys from the axis.
    far: [f64; 2],
    /// Their radii.
    round: [f64; 2],
}

impl Clover {
    fn new(lobes: u32, radius: f64) -> Clover {
        let half = PI / f64::from(lobes);
        let (far, round) = (radius * 1.3, radius * 0.3);
        // Lobe and valley touch each other: their centres are as far apart as both radii together.
        let apart = far * half.sin() * 1.25;
        let valley = far * half.cos() + (apart * apart - (far * half.sin()).powi(2)).sqrt();
        Clover { lobes, half, far: [far, valley], round: [round, apart - round] }
    }

    /// The direction from the centre of a lobe to that of the next valley, beside the way outwards.
    fn way(&self) -> f64 {
        let [far, valley] = self.far;
        (valley * self.half.sin()).atan2(valley * self.half.cos() - far)
    }

    fn centre(&self, far: f64, angle: f64) -> Vec3 {
        Vec3::new(far * angle.cos(), far * angle.sin(), 0.0)
    }

    fn outline(&self) -> Vec<Segment> {
        let mut all = Vec::new();
        for lobe in 0..self.lobes {
            let angle = 2.0 * self.half * f64::from(lobe) + PI / 4.0;
            let (way, next) = (self.way(), angle + self.half);
            all.push(arc(self.centre(self.far[0], angle), self.round[0], angle - way, angle + way));
            // Seen from the valley the lobes lie at these angles; it is walked clockwise.
            let (from, to) = (angle + way + PI, angle + 2.0 * self.half - way + PI);
            all.push(arc(self.centre(self.far[1], next), self.round[1], from, to));
        }
        all
    }

    /// One hole in each lobe, and a large one in the middle.
    fn holes(&self, middle: f64) -> Vec<Vec<Segment>> {
        let hole = |centre: Vec3, radius: f64| vec![arc(centre, radius, TAU, 0.0)];
        let place = |lobe: u32| self.centre(self.far[0], 2.0 * self.half * f64::from(lobe) + PI / 4.0);
        let mut all = vec![hole(Vec3::ZERO, middle)];
        all.extend((0..self.lobes).map(|lobe| hole(place(lobe), self.round[0] * 0.45)));
        all
    }

    /// The area by hand: the star between all centres, with the pieces of the lobes and without those of the valleys.
    fn area(&self, middle: f64) -> f64 {
        let ([far, valley], [lobe, hollow]) = (self.far, self.round);
        let count = f64::from(self.lobes);
        let turned = 2.0 * (self.way() - self.half);
        let star = count * far * valley * self.half.sin();
        let lobes = count * lobe * lobe * self.way();
        let holes = PI * (middle * middle + count * (lobe * 0.45).powi(2));
        star + lobes - count * hollow * hollow * turned / 2.0 - holes
    }
}
