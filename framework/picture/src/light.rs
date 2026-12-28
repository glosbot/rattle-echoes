// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Colours, and what light makes of them.

use material::Colour;
use num::functions::{exp, ln};

/// Red, green and blue as amounts of light: 1 is white paper in the light of the scene.
pub(crate) type Light = [f64; 3];

/// Red, green and blue as a screen takes them, from 0 to 255, but not only in whole steps.
pub(crate) type Values = [f64; 3];

/// Colours of a screen (sRGB, IEC 61966-2-1) as amounts of light, and back.
pub(crate) struct Screen {
    /// The light of each of the 256 values.
    light: [f64; 256],
}

impl Screen {
    pub fn new() -> Screen {
        let light = std::array::from_fn(|value| {
            let value = value as f64 / 255.0;
            if value <= 0.04045 { value / 12.92 } else { exp(ln((value + 0.055) / 1.055) * 2.4) }
        });
        Screen { light }
    }

    pub fn light(&self, colour: Colour) -> Light {
        colour.0.map(|value| self.light[usize::from(value)])
    }

    /// The light of values that need not be whole.
    pub fn light_of(&self, values: Values) -> Light {
        values.map(|value| {
            let below = value as usize;
            let above = (below + 1).min(255);
            self.light[below] + (self.light[above] - self.light[below]) * (value - below as f64)
        })
    }

    /// The light that is left when a screen shows only this share of its brightness.
    pub fn darker(&self, light: Light, share: f64) -> Light {
        self.light_of(self.values(light).map(|value| value * share))
    }

    /// The values that show this light, with an even change from one whole value to the next. Light above 1 is as bright
    /// as 1.
    pub fn values(&self, light: Light) -> Values {
        light.map(|light| {
            // The first value that is at least as bright, and the one before it
            let above = self.light.partition_point(|&known| known < light).clamp(1, 255);
            let [below, next] = [self.light[above - 1], self.light[above]];
            ((above - 1) as f64 + (light - below) / (next - below)).clamp(0.0, 255.0)
        })
    }
}

/// The values of a colour.
pub(crate) fn plain(colour: Colour) -> Values {
    colour.0.map(f64::from)
}

/// The nearest colour that there is.
pub(crate) fn nearest(values: Values) -> Colour {
    Colour(values.map(|value| value.round() as u8))
}
