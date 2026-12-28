// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The light around a scene. A matt wall gets light that goes with the eye: a lamp behind it, one above the picture, and a
//! little from everywhere, more from above. So a wall that is turned to the eye is equally light from wherever one looks.
//! What a wall mirrors stands still in space: an even floor whose light reaches a little over the horizon, and above it a
//! dark sky with three soft lamps. So steel seen from above changes when the eye goes around it. All of it is formulas: what
//! comes back is worked out and not gathered from samples, so there is no grain, and the same picture every time.
//!
//! The numbers were fitted, all together, to pictures that a CAD program had drawn with cameras that are known: 32 flat walls
//! of wood and paint in eight pictures, whose values they meet within 3.8 of 255 (root of the mean square) and within 10
//! everywhere, and 210 places on walls of steel in pictures of two things, within 4.9 and within 18. The sky was seen in few
//! directions: at the back at a height of 20° to 45° and straight above. Elsewhere it is a guess.

use crate::camera::View;
use num::Vec3;
use num::functions::{exp, ln};

/// A lamp as one sees it from the scene: brightest in its middle, and softly darker around it.
struct Lamp {
    /// Its direction, with length 1.
    towards: Vec3,
    /// The light of its middle.
    light: f64,
    /// How small it looks: at an angle a from its middle its light is exp(narrow (cos a - 1)) times as strong.
    narrow: f64,
}

/// Lamps by their directions, which need not have length 1, their light, and how small they look.
type Lamps<const N: usize> = [([f64; 3], f64, f64); N];

/// For matt walls: the light from straight below and from straight above in the picture, and the lamps. Their directions go
/// to the right of the eye, above it, behind it.
const WITH_THE_EYE: [f64; 2] = [0.05, 0.279];
const EYE_LAMPS: Lamps<2> = [([-0.078, -0.034, 0.996], 1.857, 8.3), ([-0.248, 0.967, 0.053], 1.74, 9.4)];

/// For what is mirrored: the light of the floor and of the sky, and the lamps by their directions in space.
const IN_SPACE: [f64; 2] = [0.295, 0.066];
const SPACE_LAMPS: Lamps<3> = [
    ([-0.02, 0.785, 0.619], 2.613, 62.5),
    ([0.029, -0.064, 0.998], 1.259, 60.0),
    ([-0.671, 0.371, 0.642], 1.017, 29.4),
];
/// The floor's light goes over into that of the sky at the height whose sine is this, 13°, and there this fast at most.
const HORIZON: f64 = 0.221;
const STEEPEST: f64 = 8.7;

pub(crate) struct Room {
    /// Upwards in the picture, with length 1.
    up: Vec3,
    with_the_eye: [Lamp; 2],
    in_space: [Lamp; 3],
}

impl Room {
    pub fn new(view: &View) -> Room {
        Room {
            up: view.direction(0.0, 1.0, 0.0),
            with_the_eye: lamps(EYE_LAMPS, |[right, up, back]| view.direction(right, up, back)),
            in_space: lamps(SPACE_LAMPS, |[x, y, z]| Vec3::new(x, y, z)),
        }
    }

    /// The light that a white matt surface sends back.
    pub fn matt(&self, normal: Vec3) -> f64 {
        // From half of the room; two thirds is what the cosine leaves of an even change from below to above
        let mut sum = between(WITH_THE_EYE, 0.5 + normal.dot(self.up) / 3.0);
        for lamp in &self.with_the_eye {
            // A large lamp goes down softly behind the horizon. Within 0.005 of the integral over all directions
            let soft = 0.61 / lamp.narrow.sqrt();
            let reached = soft * ln(1.0 + exp(normal.dot(lamp.towards) / soft));
            sum += lamp.light * reached * 2.0 / lamp.narrow * (1.0 - 1.0 / lamp.narrow);
        }
        sum
    }

    /// The light that comes from around a direction to a surface of this roughness, which mirrors it towards the eye. The
    /// roughness is the width of the normals of its small mirrors, 0 for a polished one.
    pub fn mirrored(&self, towards: Vec3, width: f64) -> f64 {
        // The directions that a rough surface mirrors to the eye lie around the first one like the light of a lamp
        let narrow = 0.5 / (width * width).max(SHARPEST);
        let steep = narrow.sqrt().min(STEEPEST) * (towards.z - HORIZON);
        let mut sum = between(IN_SPACE, 0.5 + 0.5 * steep / (1.0 + steep * steep).sqrt());
        for lamp in &self.in_space {
            // The two together are such a lamp again
            let both = lamp.narrow * narrow / (lamp.narrow + narrow);
            sum += lamp.light * both / lamp.narrow * exp(both * (towards.dot(lamp.towards) - 1.0));
        }
        sum
    }
}

/// The square of the width below which no lamp looks any sharper.
const SHARPEST: f64 = 1e-4;

/// The light from below for 0, from above for 1.
fn between([below, above]: [f64; 2], share: f64) -> f64 {
    below + (above - below) * share
}

fn lamps<const N: usize>(lamps: Lamps<N>, direction: impl Fn([f64; 3]) -> Vec3) -> [Lamp; N] {
    lamps.map(|(towards, light, narrow)| {
        let towards = direction(towards);
        Lamp { towards: towards / towards.length(), light, narrow }
    })
}
