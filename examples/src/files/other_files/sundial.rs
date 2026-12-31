// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A horizontal sundial: the hour lines for a latitude, engraved on a brass plate from the drawing file.

use super::lay;
use super::read::Drawn;
use crate::draw::{at, circle, polygon, raise};
use crate::{Example, Look, Setting, Stage, Values};
use echoes_kernel::drawing::{Anchor, Ink, Page, Pen, Words};
use echoes_kernel::{Frame, Matrix, Result, Vec2, Vec3};

pub(super) const EXAMPLE: Example = Example {
    key: "sundial",
    name: "Sundial dial plate",
    about: "A horizontal sundial for a garden. Where each hour line lies depends on the latitude of the garden, so the \
            plate is drawn for it and written as an SVG or a PDF file that the engraver feeds to the machine. The lines \
            and numerals on the brass are read back out of that file.",
    look_at: "The plate with its numerals stands on a stone column; the edge of the gnomon rises at the latitude. Change \
              the latitude and watch the hour lines fan out or close up, or ask for quarter hours.",
    variants: &["SVG and PDF out"],
    settings: &[
        Setting::angle("latitude", "Latitude of the garden", 52.0, 35.0, 62.0),
        Setting::choice("marks", "Marks between the hours", &["half hours", "quarter hours", "none"]),
        Setting::choice("format", "Written as", &["SVG", "PDF"]),
        Setting::switch("motto", "Motto below", true),
    ],
    build,
};

/// The radius of the plate, of the two circles round the numerals, and where the hour lines begin.
const PLATE: f64 = 100.0;
const OUTER: f64 = 93.0;
const INNER: f64 = 72.0;
const HUB: f64 = 12.0;
/// The numerals of the hours from five in the morning to seven in the evening.
const HOURS: [&str; 15] = ["V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "I", "II", "III", "IV", "V", "VI", "VII"];

/// How far the shadow has turned from the noon line, clockwise, so many hours after noon: tan of it is the sine of the
/// latitude times the tan of the hour angle.
fn shadow(latitude: f64, hours: f64) -> f64 {
    let hour = (15.0 * hours).to_radians();
    (latitude.sin() * hour.sin()).atan2(hour.cos())
}

/// The place so far from the middle of the plate, at an angle clockwise from north.
fn spot(angle: f64, radius: f64) -> Vec2 {
    Vec2::new(PLATE + radius * angle.sin(), PLATE + radius * angle.cos())
}

fn dial(latitude: f64, parts: u32, motto: bool) -> Ink {
    let mut ink = Ink::default();
    let middle = Vec2::new(PLATE, PLATE);
    ink.circle(middle, PLATE - 3.0, Pen::Visible);
    ink.circle(middle, OUTER, Pen::Thin);
    ink.circle(middle, INNER, Pen::Visible);
    ink.circle(middle, HUB, Pen::Thin);
    for (number, numeral) in (0..).zip(HOURS) {
        let hours = f64::from(number) - 7.0;
        let angle = shadow(latitude, hours);
        ink.line(spot(angle, HUB), spot(angle, INNER), Pen::Visible);
        let words = Words {
            at: spot(angle, INNER + 6.0),
            height: 7.0,
            angle: -angle,
            anchor: Anchor::Middle,
            text: numeral.to_string(),
        };
        ink.words.push(words);
        for part in 1..parts {
            if number == 14 {
                break;
            }
            let angle = shadow(latitude, hours + f64::from(part) / f64::from(parts));
            let long = if 2 * part == parts { 11.0 } else { 6.0 };
            ink.line(spot(angle, INNER - long), spot(angle, INNER), Pen::Thin);
        }
    }
    let mut say = |text: String, below: f64, height: f64| {
        ink.write(Vec2::new(PLATE, PLATE - below), height, Anchor::Middle, text);
    };
    if motto {
        say("I COUNT ONLY".to_string(), 34.0, 6.0);
        say("SUNNY HOURS".to_string(), 45.0, 6.0);
    }
    say(format!("LATITUDE {}°", (latitude.to_degrees() * 10.0).round() / 10.0), 60.0, 4.5);
    ink
}

/// How many of the fifteen hours have a line in the file at their angle, and the angle that the line of three o'clock
/// in the afternoon has there, in degrees.
fn found(drawn: &Drawn, latitude: f64) -> (u32, f64) {
    let middle = Vec2::new(PLATE, PLATE);
    let rays = drawn.lines.iter().filter_map(|line| {
        let (a, b) = (line.points[0] - middle, *line.points.last()? - middle);
        let is_ray = line.points.len() == 2 && (a.length() - HUB).abs() < 1e-3 && (b.length() - INNER).abs() < 1e-3;
        is_ray.then(|| b.x.atan2(b.y))
    });
    let rays: Vec<f64> = rays.collect();
    let near = |angle: f64| rays.iter().copied().find(|ray| (ray - angle).abs() < 1e-6);
    let count = (0..15).filter(|&n| near(shadow(latitude, f64::from(n) - 7.0)).is_some()).count();
    let three = near(shadow(latitude, 3.0)).unwrap_or(0.0);
    (count as u32, three.to_degrees())
}

fn build(stage: &mut Stage, values: &Values) -> Result<()> {
    let latitude = values.angle("latitude")?;
    let parts = match values.choice("marks")? {
        "half hours" => 2,
        "quarter hours" => 4,
        _ => 1,
    };

    stage.step(
        "Lay out the dial",
        "The shadow of the gnomon stands at noon to the north; an hour angle H later it has turned by the angle whose \
         tan is sin(latitude) tan(H).",
    );
    let page = Page {
        size: Vec2::new(2.0 * PLATE, 2.0 * PLATE),
        ink: dial(latitude, parts, values.is_on("motto")?),
        group: 0.8,
        title: "sundial".to_string(),
    };
    let drawn = lay::write(stage, &page, values.choice("format")?)?;
    let (count, three) = found(&drawn, latitude);
    stage.proof("Hour lines in the file at their angle", f64::from(count), "", 15.0);
    let expected = (latitude.sin() * 45f64.to_radians().tan()).atan().to_degrees();
    stage.proof("Angle of the line of III in the file", three, "deg", expected);

    // North points away from whoever looks, a little to the left, so that the side of the gnomon shows
    let x = Vec3::new(0.6, 0.8, 0.0);
    let y = Vec3::Z.cross(x);
    let place = Matrix { origin: (x + y) * -PLATE, x, y, z: Vec3::Z };

    stage.step("The plate", "A brass disc of 200 mm, 6 mm thick, on a stone column.");
    let under = |z: f64| Frame { origin: Vec3::Z * z, ..Frame::WORLD };
    let disc = raise(&mut stage.shapes, &under(-6.0), &[circle(Vec3::ZERO, PLATE)], 6.0)?;
    stage.show("Dial plate", Look::Brass, disc)?;
    let column = raise(&mut stage.shapes, &under(-76.0), &[circle(Vec3::ZERO, 45.0)], 60.0)?;
    stage.show("Column", Look::Grey, column)?;
    let cap = raise(&mut stage.shapes, &under(-16.0), &[circle(Vec3::ZERO, 70.0)], 10.0)?;
    stage.show("Cap of the column", Look::Grey, cap)?;

    stage.step("Engrave", "Every line and numeral is read out of the bytes of the file and laid on the face.");
    lay::ink(stage, &drawn, 1.4, &place)?;

    stage.step("The gnomon", "A triangle whose edge rises from the middle to the north at the angle of the latitude.");
    let long = 40.0;
    let corners = [at(0.0, 0.0), at(long, 0.0), at(long, long * latitude.tan())];
    // Its x runs to the north, its y up
    let upright = Frame { origin: place.y * 2.0 - place.x * 1.5 + Vec3::Z * 0.3, x: place.y, y: Vec3::Z, z: place.x };
    let gnomon = raise(&mut stage.shapes, &upright, &[polygon(&corners)?], 3.0)?;
    stage.show("Gnomon", Look::Copper, gnomon)
}
