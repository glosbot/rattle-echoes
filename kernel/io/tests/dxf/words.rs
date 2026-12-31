// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Words as areas, with an invented font: 100 units are 1 mm at the height 14.33, its H is 2 posts of 1.9 x 14.33 mm and a
//! bar of 7.2 x 1.69 mm that begin 1.5 mm behind its origin, and its descent and widths are the font's.

use super::*;
use io::font::Library;
use std::path::PathBuf;

const HIGH: f64 = 14.33;
const SIZE: f64 = 2.0 * 1.9 * HIGH + 7.2 * 1.69;

fn letters(text: &Text) -> Result<Vec<sketch::Area>, io::Error> {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/font");
    text.areas(&Library::read(&[folder]).unwrap().face("Invented", false, false).unwrap())
}

fn bounds(areas: &[sketch::Area]) -> (Vec3, Vec3) {
    let all: Vec<(Vec3, Vec3)> =
        areas.iter().flat_map(|area| area.borders.iter().flatten()).map(|(_, piece)| piece.bounds()).collect();
    let pick = |f: fn(f64, f64) -> f64, get: fn(&(Vec3, Vec3)) -> Vec3| {
        all.iter().map(get).reduce(|a, b| Vec3::new(f(a.x, b.x), f(a.y, b.y), f(a.z, b.z))).unwrap()
    };
    (pick(f64::min, |b| b.0), pick(f64::max, |b| b.1))
}

#[test]
fn one_line() {
    let plain = Text::new(Frame { origin: at(10.0, 20.0), ..Frame::WORLD }, "H", HIGH);
    let areas = letters(&plain).unwrap();
    assert!((areas[0].size - SIZE).abs() < 1e-9);
    let (low, high) = bounds(&areas);
    near(low, at(11.5, 20.0), 1e-9);
    near(high, at(11.5 + 11.0, 20.0 + HIGH), 1e-9);
    // Its place is the middle of its height, it is half as wide, and mirrored from left to right
    let other = Text { up: Up::Middle, stretch: 0.5, mirrored: [true, false], ..plain.clone() };
    let areas = letters(&other).unwrap();
    assert!((areas[0].size - SIZE / 2.0).abs() < 1e-9);
    let (low, high) = bounds(&areas);
    near(low, at(10.0 - 6.25, 20.0 - HIGH / 2.0), 1e-9);
    near(high, at(10.0 - 0.75, 20.0 + HIGH / 2.0), 1e-9);
    // Turned by 90 degrees, and seen from below
    let up = Text { place: turned(at(10.0, 20.0), 90.0), ..plain.clone() };
    near(bounds(&letters(&up).unwrap()).0, at(10.0 - HIGH, 21.5), 1e-9);
    let below = Frame { origin: at(10.0, 20.0), x: Vec3::X, y: -Vec3::Y, z: -Vec3::Z };
    near(bounds(&letters(&Text { place: below, ..plain.clone() }).unwrap()).0, at(11.5, 20.0 - HIGH), 1e-9);
    let standing = Frame { origin: at(0.0, 0.0), x: Vec3::X, y: Vec3::Z, z: -Vec3::Y };
    assert!(letters(&Text { place: standing, ..plain }).unwrap_err().to_string().contains("level"));
}

/// Lines lie 5/3 of their height below each other.
#[test]
fn several_lines() {
    let text =
        |up: Up, width: f64, words: &str| Text { up, box_width: Some(width), ..Text::new(Frame::WORLD, words, HIGH) };
    let rows = |text: &Text| {
        let mut lows: Vec<f64> =
            letters(text).unwrap().iter().map(|area| bounds(std::slice::from_ref(area)).0.y).collect();
        lows.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        lows
    };
    let step = HIGH * 5.0 / 3.0;
    let same = |found: Vec<f64>, wanted: &[f64]| {
        assert!(
            found.len() == wanted.len() && found.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 1e-9),
            "{found:?} {wanted:?}"
        );
    };
    same(rows(&text(Up::Top, 0.0, "HH\nH")), &[-HIGH, -HIGH - step]);
    same(rows(&text(Up::Middle, 0.0, "H\n\nH")), &[step - HIGH / 2.0, -step - HIGH / 2.0]);
    // Two letters and a blank fit into 40 mm, three do not
    same(rows(&text(Up::Top, 40.0, "H H H")), &[-HIGH, -HIGH - step]);
    same(rows(&text(Up::Top, 5.0, "HH H")), &[-HIGH, -HIGH - step]);
}
