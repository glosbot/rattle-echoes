// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A leaning vacuum flask, cut open. One half space makes the level of the tea, another one opens everything.

use crate::draw::{block, rod};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3, cut, intersect, join, measure,
    solid::{End, cone, cone_slice, half_space},
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "thermos",
    name: "Vacuum flask cut open",
    about: "Everything below a level plane is a body of its own here. The tea is what the room of the flask has in common \
            with it, so it stays level however the flask leans. A second half space opens flask, cup and tea at once.",
    look_at: "Lean the flask and watch the tea. The empty gap between the two walls keeps it hot: it is closed all \
              around, and only the cut shows it.",
    variants: &["as a body of its own in a cut"],
    settings: &[
        Setting::angle("lean", "Lean of the flask", 38.0, 0.0, 60.0),
        Setting::factor("filling", "Height of the tea below the mouth", 0.72, 0.2, 0.95),
        Setting::length("depth", "Cut before the middle", 0.0, 0.0, 25.0),
        Setting::length("body", "Length of the straight wall", 165.0, 130.0, 200.0),
    ],
    build,
};

/// From the straight wall to the neck, and the length of the neck.
const SHOULDER: f64 = 30.0;
const NECK: f64 = 28.0;

/// A round vessel: its radius and that of its neck, where it begins, where its shoulder begins, and where it ends.
struct Vessel {
    radii: [f64; 2],
    low: f64,
    shoulder: f64,
    top: f64,
}

impl Vessel {
    fn body(&self, shapes: &mut Shapes, place: &Frame) -> Result<Body> {
        let [wide, slim] = self.radii;
        let above = self.shoulder + SHOULDER;
        let mut piece = |radii: [f64; 2], from: f64, to: f64| {
            cone_slice(shapes, &Frame { origin: place.origin + place.z * from, ..*place }, radii, to - from, TAU)
        };
        let parts = [
            piece([wide; 2], self.low, self.shoulder)?,
            piece([wide, slim], self.shoulder, above)?,
            piece([slim; 2], above, self.top)?,
        ];
        join(shapes, &[&parts[0], &parts[1], &parts[2]])
    }

    fn volume(&self) -> f64 {
        let [wide, slim] = self.radii;
        let middle = SHOULDER / 3.0 * (wide * wide + wide * slim + slim * slim);
        PI * (wide * wide * (self.shoulder - self.low) + middle + slim * slim * (self.top - self.shoulder - SHOULDER))
    }
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (lean, filling) = (values.angle("lean")?, values.number("filling")?);
    let (depth, long) = (values.number("depth")?, values.number("body")?);
    let top = long + SHOULDER + NECK;
    let axis = Vec3::new(lean.sin(), 0.0, lean.cos());
    // The lowest edge of the flask is half a millimetre above the table.
    let origin = Vec3::Z * (40.0 * lean.sin() + 0.5);
    let place = Frame::new(origin, axis, Vec3::Y).ok_or_else(|| Error::argument("no axis"))?;

    stage.step(
        "Flask",
        "Two vessels, one in the other, that are joined at the neck only. The gap between them is empty.",
    );
    let outer = Vessel { radii: [40.0, 25.0], low: 0.0, shoulder: long, top };
    let outer = outer.body(&mut stage.shapes, &place)?;
    let gap = Vessel { radii: [37.5, 22.5], low: 2.5, shoulder: long, top: long + SHOULDER + 12.0 };
    let gap = gap.body(&mut stage.shapes, &place)?;
    let liner = Vessel { radii: [33.0, 18.5], low: 7.0, shoulder: long - 1.0, top };
    let liner = liner.body(&mut stage.shapes, &place)?;
    let room = Vessel { radii: [30.5, 16.0], low: 9.5, shoulder: long - 1.0, top };
    let formula = room.volume();
    let room = room.body(&mut stage.shapes, &place)?;
    let gap = cut(&stage.shapes, &gap, &[&liner])?;
    let flask = cut(&stage.shapes, &outer, &[&gap, &room])?;
    stage.before("Whole flask", flask.clone())?;

    stage.step("Tea", "What the room has in common with everything below a level plane.");
    let lowest = origin.z + 9.5 * lean.cos() - 30.5 * lean.sin();
    let lip = origin.z + top * lean.cos() - 16.0 * lean.sin();
    let level = Frame { origin: Vec3::Z * (lowest + filling * (lip - lowest)), ..Frame::WORLD };
    let below = half_space(&mut stage.shapes, &level, &[&room])?;
    let tea = intersect(&stage.shapes, &room, &below)?;
    let air = cut(&stage.shapes, &room, &[&below])?;
    stage.tool("Everything below the level", below)?;
    let volume = measure(&stage.shapes, &tea)?.volume;
    stage.note("Tea in the flask", volume, "mm³");
    stage.proof("Tea and air", volume + measure(&stage.shapes, &air)?.volume, "mm³", formula);

    stage.step("Cup", "It stands under the mouth, and a third of its height is empty.");
    let foot = Vec3::new(top * lean.sin() + 75.0, 0.0, 0.5);
    let bar = |z: f64, radius: f64| End { centre: foot + Vec3::Z * z, radius };
    let whole = cone(&mut stage.shapes, bar(0.0, 24.0), bar(60.0, 33.0))?;
    let hollow = cone(&mut stage.shapes, bar(4.0, 21.6), bar(60.0, 30.0))?;
    let cup = cut(&stage.shapes, &whole, &[&hollow])?;
    let level = Frame { origin: foot + Vec3::Z * 40.0, ..Frame::WORLD };
    let below = half_space(&mut stage.shapes, &level, &[&hollow])?;
    let sip = intersect(&stage.shapes, &hollow, &below)?;

    stage.step("Table and stopper", "The stopper stands on the table beside the cup and is not cut.");
    let table = block(&mut stage.shapes, Vec3::new(-70.0, -75.0, -14.0), foot + Vec3::new(65.0, 100.0, -0.5))?;
    stage.show("Table", Look::Wood, table)?;
    let from = foot + Vec3::new(-75.0, 62.0, 0.0);
    let thick = rod(&mut stage.shapes, from, from + Vec3::Z * 18.0, 24.0)?;
    let thin = rod(&mut stage.shapes, from + Vec3::Z * 17.0, from + Vec3::Z * 42.0, 15.5)?;
    let stopper = join(&stage.shapes, &[&thick, &thin])?;
    stage.show("Stopper", Look::Red, stopper)?;

    stage.step("Cut open", "One half space around all four bodies; of each one the common part with it stays.");
    let plane = Frame { origin: Vec3::Y * -depth, x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    let behind = half_space(&mut stage.shapes, &plane, &[&flask, &tea, &cup, &sip])?;
    let bodies = [
        ("Flask", Look::Steel, flask),
        ("Tea", Look::Copper, tea),
        ("Cup", Look::Blue, cup),
        ("Tea in the cup", Look::Copper, sip),
    ];
    for (name, look, body) in bodies {
        let half = intersect(&stage.shapes, &body, &behind)?;
        stage.show(name, look, half)?;
    }
    stage.tool("Everything behind the cut", behind)
}
