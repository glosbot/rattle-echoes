// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Round numbers.

/// Steps for lengths, in millimetres, the roundest first.
const LENGTHS: [f64; 9] = [10.0, 5.0, 1.0, 0.5, 0.1, 0.05, 0.01, 0.001, 0.0001];
/// Steps for angles, in degrees.
const ANGLES: [f64; 8] = [15.0, 5.0, 1.0, 0.5, 0.1, 0.05, 0.01, 0.001];
/// An angle that is a multiple of this many degrees was meant so.
const PLAIN: f64 = 5.0;

/// The multiples of the steps that are nearest to a value and no farther from it than `room`, and at last the value.
fn nearest(value: f64, steps: &[f64], room: f64) -> Vec<f64> {
    let mut found: Vec<f64> = Vec::new();
    for &step in steps {
        // Written so that 0.1 times 3 is 0.3
        let count = (value / step).round();
        let number = if step < 1.0 { count / (1.0 / step).round() } else { count * step };
        // Not -0
        let number = number + 0.0;
        if (number - value).abs() <= room && !found.contains(&number) {
            found.push(number);
        }
    }
    found.push(value);
    found
}

/// Lengths near a measured one, the roundest first.
pub fn lengths(value: f64, room: f64) -> Vec<f64> {
    nearest(value, &LENGTHS, room).into_iter().filter(|&number| number > 0.0).collect()
}

/// Coordinates near a measured one, the roundest first.
pub fn places(value: f64, room: f64) -> Vec<f64> {
    nearest(value, &LENGTHS, room)
}

/// Angles in radians near a measured one, the roundest first.
pub fn angles(value: f64, room: f64) -> Vec<f64> {
    let mut found: Vec<f64> = nearest(value.to_degrees(), &ANGLES, room.to_degrees());
    found.retain(|&number| number > 0.0 && number < 180.0);
    let last = found.len();
    let radians = |(i, number): (usize, f64)| if i + 1 == last { value } else { number.to_radians() };
    found.into_iter().enumerate().map(radians).collect()
}

/// The multiple of 0.5 mm near a length.
pub fn plain_length(value: f64, room: f64) -> Option<f64> {
    let number = (value * 2.0).round() / 2.0;
    (number > 0.0 && (number - value).abs() <= room).then_some(number)
}

/// The multiple of 5 degrees near an angle, in radians, unless it is that of parallel or perpendicular lines.
pub fn plain_angle(value: f64, room: f64) -> Option<f64> {
    let number = (value.to_degrees() / PLAIN).round() * PLAIN;
    let is_plain = number > 0.0 && number < 180.0 && number != 90.0;
    (is_plain && (number.to_radians() - value).abs() <= room).then(|| number.to_radians())
}
