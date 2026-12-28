// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Rings that cross each other: a window grille with a rivet wherever two bars meet.

use crate::draw::{arc, at, circle, level, line, raise, rectangle, round_hole, together};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Body, Error, Result, Shapes, Vec3,
    curve::{Segment, crossing::curve_and_curve},
    join,
    solid::{End, cone},
};
use std::f64::consts::TAU;

pub(super) const EXAMPLE: Example = Example {
    key: "rosette",
    name: "Window grille with a rosette",
    about: "A grille of flat steel bars for a window: a square, a large ring in it, and a rosette of smaller rings that \
            touch the large one. Each bar is drawn as a line or a circle. The operation takes them two by two, finds all \
            places where they meet, and tells the crossings from the places where two only touch. A brass rivet goes on \
            every crossing, a copper one on every touch.",
    look_at: "Count the rivets: brass where bars cross, copper where they only touch. Change the number or the size of \
              the rings and the rivets find their new places.",
    variants: &["all points where two curves, or a curve and a surface meet"],
    settings: &[
        Setting::count("rings", "Rings in the rosette", 8, 5, 12),
        Setting::length("size", "Radius of these rings", 46.0, 34.0, 52.0),
        Setting::length("bar", "Width of the bars", 4.0, 2.0, 5.0),
        Setting::switch("rivets", "Rivets", true),
    ],
    build,
};

/// The radius of the large ring, which touches all four sides of the square, and the thickness of the bars.
const LARGE: f64 = 120.0;
const THICK: f64 = 5.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (count, size, bar) = (values.count("rings")?, values.number("size")?, values.number("bar")?);
    let away = LARGE - size;

    stage
        .step("Lines", "The square, the large ring, a ring in each corner, and the rosette, as lines without a width.");
    let corners = [at(-LARGE, -LARGE), at(LARGE, -LARGE), at(LARGE, LARGE), at(-LARGE, LARGE)];
    let mut lines: Vec<Segment> = Vec::new();
    for (from, to) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        lines.push(line(*from, *to)?);
    }
    // A corner ring touches two sides and the large ring.
    let small = LARGE * (2f64.sqrt() - 1.0) / (2f64.sqrt() + 1.0);
    let mut rings = vec![(Vec3::ZERO, LARGE), (Vec3::ZERO, away - size)];
    rings.extend(corners.map(|corner| (corner * ((LARGE - small) / LARGE), small)));
    let turned = |number: u32| TAU * (f64::from(number) + 0.5) / f64::from(count);
    rings.extend((0..count).map(|number| (at(turned(number).cos(), turned(number).sin()) * away, size)));
    lines.extend(rings.iter().map(|(centre, radius)| arc(*centre, *radius, 0.0, TAU)));
    let wires = crate::draw::wires(&mut stage.shapes, &lines, 0.8)?;
    stage.tool("Lines", wires)?;

    stage.step(
        "Where they meet",
        "Every line with every other one. The answer says for each place whether they only touch.",
    );
    let (mut crossings, mut touches, mut touching) = (Vec::new(), Vec::new(), 0);
    for (number, one) in lines.iter().enumerate() {
        for two in &lines[..number] {
            let places = curve_and_curve(one, two).map_err(Error::refused)?.places;
            touching += u32::from(places.iter().any(|place| place.touches));
            for place in places {
                let known = if place.touches { &mut touches } else { &mut crossings };
                // Three bars can meet in one place, which then needs one rivet.
                if known.iter().all(|other: &Vec3| (*other - place.point).length() > 1e-3) {
                    known.push(place.point);
                }
            }
        }
    }
    // Two neighbours of the rosette meet on the line between them, at both sides of the line through their centres.
    let half = TAU / 2.0 / f64::from(count);
    let farthest = crossings.iter().filter(|p| p.x.hypot(p.y) < LARGE - 1.0).map(|p| p.length()).fold(0.0, f64::max);
    let expected = away * half.cos() + (size.powi(2) - (away * half.sin()).powi(2)).sqrt();
    stage.proof("From the middle to the outermost crossing", farthest, "mm", expected);
    // The large ring touches the square 4 times, each corner ring 3 times, each ring of the rosette 2 times. One that
    // points at a side or a corner touches that side or the corner ring as well.
    let aimed = (0..count).filter(|number| (2 * number + 1) * 4 % count == 0).count() as f64;
    let expected = 4.0 + 12.0 + 2.0 * f64::from(count) + aimed;
    stage.proof("Pairs of bars that only touch", f64::from(touching), "", expected);
    stage.note("Crossings", crossings.len() as f64, "");

    stage.step(
        "Bars",
        format!("Each line gets a width of {bar} mm, those of the frame twice as much. All become one piece."),
    );
    let mut bars = vec![frame(&mut stage.shapes, bar)?];
    for (number, (centre, radius)) in rings.iter().enumerate() {
        // The wider bars hold the narrow ones where they touch.
        let wide = if number < 2 { bar } else { bar / 2.0 };
        let borders = [circle(*centre, radius + wide), round_hole(*centre, (radius - wide).max(0.5))];
        bars.push(raise(&mut stage.shapes, &level(0.0), &borders, THICK)?);
    }
    let grille = join(&stage.shapes, &bars.iter().collect::<Vec<_>>())?;
    stage.show("Grille", Look::Black, grille)?;

    if values.is_on("rivets")? {
        stage.step("Rivets", "A flat round head on each place that was found.");
        let all = [&crossings[..], &touches[..]].concat();
        let pairs = all.iter().enumerate().flat_map(|(i, a)| all[..i].iter().map(move |b| (*a - *b).length()));
        // As wide as the bar, but never so wide that two neighbours would meet.
        let wide = pairs.fold(bar * 0.9, |least, gap| least.min(gap * 0.45));
        for (name, look, places) in
            [("Rivets on crossings", Look::Brass, crossings), ("Rivets on touches", Look::Copper, touches)]
        {
            let heads =
                places.iter().map(|place| rivet(&mut stage.shapes, *place, wide)).collect::<Result<Vec<_>>>()?;
            stage.show(name, look, together(&heads)?)?;
        }
    }
    Ok(())
}

/// The square around the large ring.
fn frame(shapes: &mut Shapes, bar: f64) -> Result<Body> {
    let (outside, inside) = (at(LARGE + bar, LARGE + bar), at(LARGE - bar, LARGE - bar));
    let hole = rectangle(-inside, inside)?;
    let hole = hole.into_iter().rev().map(|(name, side)| (name, side.reversed())).collect();
    raise(shapes, &level(0.0), &[rectangle(-outside, outside)?, hole], THICK)
}

/// A head that stands on the grille and gets narrower towards its top.
fn rivet(shapes: &mut Shapes, place: Vec3, wide: f64) -> Result<Body> {
    let foot = place + Vec3::Z * THICK;
    let (low, high) =
        (End { centre: foot, radius: wide }, End { centre: foot + Vec3::Z * (wide * 0.8), radius: wide * 0.55 });
    cone(shapes, low, high)
}
