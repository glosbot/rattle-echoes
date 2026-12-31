// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Heights from the dots of a picture, counted as OpenSCAD's `surface()` counts a PNG picture.

use num::{Error, Result};

/// The dots of a picture, row by row from the top, each row from the left.
#[derive(Clone, Copy, Debug)]
pub enum Pixels<'a> {
    /// One grey value from 0 (black) to 255 (white) for each dot.
    Grey(&'a [u8]),
    /// One grey value from 0.0 (black) to 1.0 (white) for each dot.
    Shade(&'a [f64]),
    /// Red, green and blue from 0 to 255.
    Colours(&'a [[u8; 3]]),
    /// Red, green, blue and cover, as `io::png` reads them. The cover is not looked at.
    Dots(&'a [[u8; 4]]),
}

/// The brightness of a colour from 0.0 to 1.0, with the weights of ITU-R BT.709 (OpenSCAD counts so).
fn brightness(red: u8, green: u8, blue: u8) -> f64 {
    (0.2126 * f64::from(red) + 0.7152 * f64::from(green) + 0.0722 * f64::from(blue)) / 255.0
}

/// The table of heights of a picture, for [`Heights`](super::Heights): its row 0 is the lowest row of the picture, so
/// that the picture seen from above stands upright. White becomes `top` millimetres and black 0; OpenSCAD has 100.
///
/// `invert` turns it round as OpenSCAD does it: the height is `top / 255 - brightness * top`, so that white is the
/// lowest and black the highest.
///
/// Refused: a picture without dots, another number of dots than `width * height`, shades outside 0 to 1, a `top`
/// that is not above 0.
pub fn picture_heights(width: usize, height: usize, pixels: Pixels, top: f64, invert: bool) -> Result<Vec<Vec<f64>>> {
    if !(top.is_finite() && top > 0.0) {
        return Err(Error::refused("picture: the height of white is above 0"));
    }
    let count = width.checked_mul(height).filter(|&n| n > 0 && n <= 4 * super::MAX_CELLS);
    let Some(count) = count else {
        return Err(Error::refused("picture: it has no dots, or too many for a table of heights"));
    };
    let given = match pixels {
        Pixels::Grey(dots) => dots.len(),
        Pixels::Shade(dots) => dots.len(),
        Pixels::Colours(dots) => dots.len(),
        Pixels::Dots(dots) => dots.len(),
    };
    if given != count {
        return Err(Error::refused(format!("picture: {given} dots for {width} x {height}")));
    }
    if let Pixels::Shade(dots) = pixels
        && !dots.iter().all(|d| (0.0..=1.0).contains(d))
    {
        return Err(Error::refused("picture: a shade lies between 0 and 1"));
    }
    let shade = |i: usize| match pixels {
        Pixels::Grey(dots) => f64::from(dots[i]) / 255.0,
        Pixels::Shade(dots) => dots[i],
        Pixels::Colours(dots) => brightness(dots[i][0], dots[i][1], dots[i][2]),
        Pixels::Dots(dots) => brightness(dots[i][0], dots[i][1], dots[i][2]),
    };
    let base = if invert { top / 255.0 } else { 0.0 };
    let sign = if invert { -1.0 } else { 1.0 };
    Ok((0..height).rev().map(|y| (0..width).map(|x| base + sign * shade(y * width + x) * top).collect()).collect())
}
