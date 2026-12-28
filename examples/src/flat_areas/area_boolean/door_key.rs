// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! An old door key and its lock plate, each drawn as simple shapes that are joined, cut and intersected.

use super::{ellipse_loop, spline_loop, upright};
use crate::draw::{at, circle, raise, rectangle, round_hole, rounded_rectangle};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::{
    Error, Result, Vec3,
    area::{Area, common, cut, join},
    sketch::Border,
};
use std::f64::consts::{PI, TAU};

pub(super) const EXAMPLE: Example = Example {
    key: "door_key",
    name: "Door key with its lock plate",
    about: "An old iron key and the brass plate of its lock. Nobody has to trace either outline: the key is circles, an \
            ellipse and rectangles that are joined, with the ornament and the wards cut out of it. The rounded corners of \
            the bit and the shield shape of the plate are what two shapes have in common.",
    look_at: "On the left the ingredients as thin sheets: clear ones are joined or intersected, red ones are cut away. \
              Make the bit longer and the keyhole grows with it. Cut the wards deeper and watch the bit.",
    variants: &["outlines of lines, arcs, ellipses, splines"],
    settings: &[
        Setting::length("bit", "Length of the bit", 22.0, 16.0, 30.0),
        Setting::length("ward", "Depth of the ward slots", 9.0, 3.0, 13.0),
        Setting::length("bow", "Size of the bow ornament", 11.0, 8.0, 13.0),
        Setting::length("thick", "Thickness of the key", 7.0, 4.0, 9.0),
    ],
    build,
};

/// Half of the shaft, and the heights of the middle of the bit and of the keyhole.
const SHAFT: f64 = 5.0;
const BIT: f64 = -101.0;
const HOLE: f64 = 18.0;

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let (bit, ward) = (values.number("bit")?, values.number("ward")?);
    let (bow, thick) = (values.number("bow")?, values.number("thick")?);
    let tip = SHAFT + bit;

    stage.step("Ingredients", "An ellipse and circles for the bow, a shaft with a knob, and a rectangle for the bit.");
    let body = ellipse_loop(Vec3::ZERO, Vec3::X, 24.0, 19.0)?;
    let lobes = [at(-22.0, 0.0), at(22.0, 0.0), at(0.0, 19.0)];
    let mut added: Vec<Border> = vec![body];
    added.extend(lobes.iter().map(|place| circle(*place, 11.0)));
    added.push(rectangle(at(-SHAFT, -122.0), at(SHAFT, -10.0))?);
    for height in [-24.0, -31.0] {
        added.push(rounded_rectangle(at(-10.0, height - 2.5), at(10.0, height + 2.5), 2.4)?);
    }
    added.push(circle(at(0.0, -122.0), SHAFT));
    added.push(circle(at(0.0, -129.0), 4.0));

    stage.step(
        "Bit",
        "What a rectangle and a circle have in common: the rectangle with round outer corners, as long as set.",
    );
    let square = rectangle(at(0.0, BIT - 15.0), at(tip, BIT + 15.0))?;
    let around = tip + 2.0;
    let round = circle(at(0.0, BIT), around);
    let bitten = one(common(std::slice::from_ref(&square), std::slice::from_ref(&round))?, "the bit")?;
    // The part of a disc within a strip: straight up to where the circle comes down to the strip, then below the circle.
    let straight = (around * around - 225.0).sqrt().min(tip);
    let under = |x: f64| x * (around * around - x * x).sqrt() + around * around * (x / around).asin();
    stage.proof("Area of the bit", bitten.size, "mm²", 30.0 * straight + under(tip) - under(straight));
    added.extend(bitten.borders.iter().cloned());

    stage.step(
        "Join and cut",
        "All shapes joined, then a spline ornament, three round holes and the wards cut out: one outline for the key.",
    );
    // Four leaves: points out and in by turns, turned by an eighth so that the leaves lie on the slant.
    let leaves: Vec<Vec3> = (0..8)
        .map(|i| {
            let (angle, radius) = (TAU * (f64::from(i) + 1.0) / 8.0, if i % 2 == 0 { bow } else { bow * 0.45 });
            at(angle.cos() * radius * 1.15, angle.sin() * radius)
        })
        .collect();
    let mut removed: Vec<Border> = vec![spline_loop(&leaves)?];
    removed.extend(lobes.iter().map(|place| circle(*place, 5.0)));
    // A slot from the end of the bit, a notch above and a notch below.
    removed.push(rectangle(at(tip - ward, BIT - 2.5), at(tip + 8.0, BIT + 2.5))?);
    removed.push(rectangle(at(SHAFT + 0.25 * bit, BIT + 15.0 - ward * 0.7), at(SHAFT + 0.45 * bit, BIT + 24.0))?);
    removed.push(circle(at(SHAFT + 0.55 * bit, BIT - 15.0), 1.0 + ward * 0.45));
    let joined = one(join(&added)?, "the key")?;
    let key = one(cut(&joined.borders, &removed)?, "the key with its wards")?;
    stage.note("Area of the key", key.size, "mm²");
    let steel = raise(&mut stage.shapes, &upright(0.0, -8.0, 0.0), &key.borders, thick)?;
    stage.show("Key", Look::Steel, steel)?;

    stage.step(
        "Ingredients beside it",
        "Each shape of the key as a thin sheet of its own, one before the other: clear ones give, red ones take.",
    );
    let sheets = added[..9].iter().chain([&square, &round]).map(|shape| (shape, Look::Clear));
    let sheets = sheets.chain(removed.iter().map(|shape| (shape, Look::Red)));
    for (number, (shape, look)) in sheets.enumerate() {
        // The big circle of the bit only shows where it lies over the bit.
        let shown = if number == 10 {
            one(common(std::slice::from_ref(shape), &[rectangle(at(-6.0, BIT - 24.0), at(48.0, BIT + 24.0))?])?, "c")?
                .borders
        } else {
            vec![shape.clone()]
        };
        let place = upright(-92.0, 16.0 - 1.4 * number as f64, 0.0);
        let sheet = raise(&mut stage.shapes, &place, &shown, 0.8)?;
        stage.show(format!("Ingredient {}", number + 1), look, sheet)?;
    }

    stage.step(
        "Lock plate",
        "The shield is what a rectangle and a tall ellipse have in common, joined with two ears for the screws.",
    );
    let strip = rectangle(at(-25.0, -75.0), at(25.0, 75.0))?;
    let oval = ellipse_loop(Vec3::ZERO, Vec3::Y, 84.0, 34.0)?;
    let shield = one(common(&[strip], &[oval])?, "the shield")?;
    // Inside the strip the ellipse is cut off at its sides only.
    let (a, b, half) = (34.0_f64, 84.0_f64, 25.0_f64);
    let below = |x: f64| x * (a * a - x * x).sqrt() + a * a * (x / a).asin();
    let flank = (b * (1.0 - (half / a).powi(2)).sqrt()).min(75.0);
    // The ellipse is higher than the strip: two small caps are missing at its ends.
    let top = a * (1.0 - (75.0 / b).powi(2)).sqrt();
    let cap = b / a * below(top) - 150.0 * top;
    let inside = if flank < 75.0 { 2.0 * b / a * below(half) - 2.0 * cap } else { f64::NAN };
    stage.proof("Area of the shield", shield.size, "mm²", inside);
    let mut ears = shield.borders.clone();
    ears.extend([-78.0, 78.0].map(|height| circle(at(0.0, height), 13.0)));
    let plate = one(join(&ears)?, "the plate")?;

    stage.step("Keyhole", "A circle for the shaft joined with a slot for the bit, both a little wider than the key.");
    let (wide, barrel) = (thick / 2.0 + 0.5, SHAFT + 1.2);
    let long = tip + 2.0;
    let hole = [circle(at(0.0, HOLE), barrel), rectangle(at(-wide, HOLE - long), at(wide, HOLE))?];
    let keyhole = one(join(&hole)?, "the keyhole")?;
    // Circle and slot without what they share: a half strip of the disc.
    let shared = wide * (barrel * barrel - wide * wide).sqrt() + barrel * barrel * (wide / barrel).asin();
    let size = PI * barrel * barrel + 2.0 * wide * long - shared;
    stage.proof("Area of the keyhole", keyhole.size, "mm²", size);
    let screws = [-80.0, 80.0].map(|height| round_hole(at(0.0, height), 3.5));
    let drilled = one(cut(&plate.borders, &hole)?, "the plate with its keyhole")?;
    let mut borders = drilled.borders;
    borders.extend(screws);
    let brass = raise(&mut stage.shapes, &upright(92.0, 0.0, -28.0), &borders, 3.0)?;
    stage.show("Lock plate", Look::Brass, brass)?;

    stage.step("Door", "A board of the door, with the same keyhole cut through it.");
    let board = rounded_rectangle(at(-48.0, -105.0), at(48.0, 105.0), 6.0)?;
    let door = one(cut(&[board], &hole)?, "the board")?;
    let wood = raise(&mut stage.shapes, &upright(92.0, 9.0, -28.0), &door.borders, 8.9)?;
    stage.show("Door", Look::Wood, wood)
}

/// The only area of an answer.
fn one(mut areas: Vec<Area>, what: &str) -> Result<Area> {
    match (areas.pop(), areas.is_empty()) {
        (Some(area), true) => Ok(area),
        _ => Err(Error::broken(format!("{what} is not one area"))),
    }
}
