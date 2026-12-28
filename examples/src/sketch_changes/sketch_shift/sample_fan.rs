// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A fan of paint samples: one card drawn once, copied and turned around a rivet.

use super::{carried, copied, raised};
use crate::draw::{at, level, raise, rod, wires};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Result, Vec3, measure,
    sketch::{
        Drawing,
        shapes::{arc, circle, line},
    },
};
use std::f64::consts::FRAC_PI_2;

pub(super) const EXAMPLE: Example = Example {
    key: "sample_fan",
    name: "Fan of colour samples",
    about: "A painter keeps colour samples on a rivet and fans them out. One card with its hole is drawn once. Every \
            other card is a copy of that drawing, turned around the hole by one step more.",
    look_at: "The orange wire is the card as drawn. All cards have its shape and lie one on top of the other. Open the \
              fan wider or add cards: only the turn of each copy changes.",
    variants: &["copy", "turn and shift"],
    settings: &[
        Setting::count("cards", "Cards on the rivet", 7, 4, 9),
        Setting::angle("open", "Angle of the open fan", 100.0, 45.0, 150.0),
        Setting::length("long", "Length of a card", 60.0, 45.0, 75.0),
        Setting::length("wide", "Width of a card", 14.0, 11.0, 18.0),
    ],
    build,
};

/// Thickness of a card and the room between two.
const CARD: f64 = 1.4;
const ROOM: f64 = 0.2;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (cards, open) = (values.count("cards")?, values.angle("open")?);
    let (long, wide) = (values.number("long")?, values.number("wide")?);
    let half = wide / 2.0;

    stage.step("One card", format!("A strip {long} x {wide} mm with round ends and a hole of 5 mm for the rivet."));
    let mut drawing = Drawing::default();
    let end = long - half;
    let mut card = vec![line(&mut drawing, at(0.0, -half), at(end, -half))?];
    card.push(arc(&mut drawing, at(end, -half), at(long, 0.0), at(end, half))?);
    card.push(line(&mut drawing, at(end, half), at(0.0, half))?);
    card.push(arc(&mut drawing, at(0.0, half), at(-half, 0.0), at(0.0, -half))?);
    card.push(circle(&mut drawing, at(0.0, 0.0), 2.5)?);
    let flat = raised(&mut stage.shapes, &drawing, &card, None, [0.0, CARD])?;
    let one = measure(&stage.shapes, &flat)?.volume;
    stage.before("The card as drawn", flat)?;
    let wire = card.iter().map(|&curve| drawing.segment(curve)).collect::<Result<Vec<_>>>()?;
    let wire = wires(&mut stage.shapes, &wire, 0.9)?;
    stage.mark("Drawing of the card", wire)?;

    stage.step("Copies", format!("{cards} copies of the drawing, each turned a step further, one over the other."));
    let looks = [Look::Red, Look::Copper, Look::Yellow, Look::Green, Look::Blue, Look::White, Look::Grey, Look::Brass];
    let start = FRAC_PI_2 - open / 2.0;
    let mut tips = Vec::new();
    for number in 0..cards {
        let turn = start + open * f64::from(number) / f64::from(cards - 1);
        let new = copied(&mut drawing, &card, &carried(Vec3::ZERO, Vec3::ZERO, turn))?;
        let low = f64::from(number) * (CARD + ROOM);
        let body = raised(&mut stage.shapes, &drawing, &new, None, [low, low + CARD])?;
        let volume = measure(&stage.shapes, &body)?.volume;
        stage.proof(format!("Card {} is as large as the drawn one", number + 1), volume, "mm³", one);
        stage.show(format!("Card {}", number + 1), looks[number as usize % looks.len()], body)?;
        tips.push(drawing.segment(new[1])?);
    }
    let angle = |p: Vec3| p.y.atan2(p.x);
    let first = angle(tips[0].curve.point((tips[0].start + tips[0].end) / 2.0));
    let last = tips[tips.len() - 1].clone();
    let last = angle(last.curve.point((last.start + last.end) / 2.0));
    stage.proof("Angle between first and last card", (last - first).to_degrees(), "deg", open.to_degrees());

    stage.step("Rivet", "A brass rivet goes through all the holes, with a head below and above.");
    let top = f64::from(cards) * (CARD + ROOM);
    let pin = rod(&mut stage.shapes, at(0.0, 0.0) + up(-1.0), at(0.0, 0.0) + up(top + 1.0), 2.3)?;
    stage.show("Rivet", Look::Steel, pin)?;
    let cap = |z: f64, stage: &mut Stage, name: &str| -> Result<()> {
        let head = crate::draw::circle(Vec3::ZERO, 4.2);
        let head = raise(&mut stage.shapes, &level(z), &[head], 1.0)?;
        stage.show(name, Look::Aluminium, head)
    };
    cap(top + 1.0, stage, "Rivet head above")?;
    cap(-2.0, stage, "Rivet head below")
}

fn up(z: f64) -> Vec3 {
    Vec3::new(0.0, 0.0, z)
}
