// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A picture without a ground, to lay it on a page of any colour.

use io::png::Picture;
use material::Colour;

/// A picture with nothing behind its scene: a dot covers what lies behind it as far as the scene fills it. `drawn` is
/// called twice, and draws the same scene from the same place before the colour that it gets.
///
/// That is black once and white once: where both pictures are the same the scene covers all, and what differs is ground.
/// Both have only 255 steps, so on a page a dot is up to two steps beside what `drawn` gives before that colour.
pub fn cut_out<E>(drawn: impl Fn(Colour) -> Result<Picture, E>) -> Result<Picture, E> {
    let (black, white) = (drawn(Colour([0; 3]))?, drawn(Colour([255; 3]))?);
    let dots = black.dots.iter().zip(&white.dots).map(|(&black, &white)| cover(black, white)).collect();
    Ok(Picture { dots, ..black })
}

/// The dot that looks like the first one before black and like the second one before white.
fn cover(black: [u8; 4], white: [u8; 4]) -> [u8; 4] {
    // How much of the white is left, in the colour that lets most of it through
    let left = (0..3).map(|i| white[i].saturating_sub(black[i])).max().unwrap_or(0);
    let covered = 255 - left;
    if covered == 0 {
        return [0; 4];
    }
    let own = |i: usize| (f64::from(black[i]) * 255.0 / f64::from(covered)).round().min(255.0) as u8;
    [own(0), own(1), own(2), covered]
}

#[cfg(test)]
mod tests {
    use super::cover;

    #[test]
    fn a_dot_is_the_same_before_every_ground() {
        assert_eq!(cover([0, 0, 0, 255], [255, 255, 255, 255]), [0; 4]);
        assert_eq!(cover([200, 100, 50, 255], [200, 100, 50, 255]), [200, 100, 50, 255]);
        for own in [[242.0, 140.0, 85.0], [0.0; 3], [255.0; 3]] {
            for covered in [0.1, 0.5, 0.9] {
                let on = |ground: f64| -> [u8; 4] {
                    let mix = |i: usize| (own[i] * covered + ground * (1.0 - covered)).round() as u8;
                    [mix(0), mix(1), mix(2), 255]
                };
                let [red, green, blue, share] = cover(on(0.0), on(255.0)).map(f64::from);
                for ground in [0.0, 90.0, 255.0] {
                    let seen = [red, green, blue].map(|c| (c * share + ground * (255.0 - share)) / 255.0);
                    let there = on(ground).map(f64::from);
                    (0..3).for_each(|i| assert!((seen[i] - there[i]).abs() <= 2.0, "{seen:?}, wanted {there:?}"));
                }
            }
        }
    }
}
