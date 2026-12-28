// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What a look makes of the light that falls on it.

use crate::light::{Light, Screen};
use crate::room::Room;
use material::Look;
use num::Vec3;
use num::functions::{exp, ln};

/// Width of the small mirrors of a clear coat, which is smooth.
const COAT: f64 = 0.0025;
/// What a clear coat mirrors when one looks straight at it: a refractive index of 1.5.
const COAT_MIRRORS: f64 = 0.04;

/// A look in amounts of light.
pub(crate) struct Paint {
    /// What comes back in all directions, of each colour.
    matt: Light,
    /// What is mirrored when one looks straight at the surface.
    mirror: Light,
    /// The same without metal.
    plain: f64,
    /// What is mirrored more at a flat angle: all light, but for what hardly mirrors any straight on.
    flat: f64,
    roughness: f64,
    coat: f64,
    sheen: f64,
    /// Light of its own.
    pub glow: Light,
    /// The share that goes through.
    pub clear: f64,
    /// For each millimetre of the way inside: the logarithm of what is left of the light.
    fades: Option<Light>,
}

impl Paint {
    pub fn new(look: &Look, screen: &Screen) -> Paint {
        let colour = screen.light(look.colour);
        let plain = ((look.ior - 1.0) / (look.ior + 1.0)) * ((look.ior - 1.0) / (look.ior + 1.0));
        let glow =
            look.emission.as_ref().map_or([0.0; 3], |own| screen.light(own.colour).map(|part| part * own.strength));
        let fades = look
            .absorption
            .get()
            .map(|way| screen.light(way.colour).map(|left| ln(left.max(DARKEST)) / way.distance_mm));
        Paint {
            matt: colour.map(|part| part * (1.0 - look.metalness)),
            mirror: colour.map(|part| plain + (part - plain) * look.metalness),
            plain,
            flat: (50.0 * (plain + look.metalness)).min(1.0),
            roughness: look.roughness,
            coat: look.coat,
            sheen: look.sheen,
            glow,
            clear: look.transmission,
            fades,
        }
    }

    /// The light of the room that a surface sends to the eye. `normal` and `eye`, the direction to the eye, have length 1.
    pub fn seen(&self, room: &Room, normal: Vec3, eye: Vec3) -> Light {
        let straight = normal.dot(eye).clamp(0.0, 1.0);
        let towards = normal * (2.0 * normal.dot(eye)) - eye;
        let [scale, more] = mirrors(self.roughness, straight);
        let more = more * self.flat;
        let matt = room.matt(normal);
        let mirrored = room.mirrored(towards, self.roughness * self.roughness);
        // What is mirrored does not get to the colour below
        let below = (1.0 - self.plain * scale - more) * (1.0 - self.clear);
        let rim = self.sheen * power(1.0 - straight, 3) * 0.5;
        let coat = self.coat * (COAT_MIRRORS + (1.0 - COAT_MIRRORS) * power(1.0 - straight, 5));
        let shine = if coat > 0.0 { room.mirrored(towards, COAT) } else { 0.0 };
        std::array::from_fn(|i| {
            let own = self.matt[i] * matt * below + (self.mirror[i] * scale + more) * mirrored;
            (own + rim * (0.3 + 0.7 * self.matt[i]) * matt) * (1.0 - coat) + coat * shine
        })
    }

    /// What is left of light from behind that goes this way inside, in millimetres, and leaves at a place whose normal has
    /// this cosine to the direction of the eye. Without an absorption the surface has the colour, whatever the way.
    pub fn left(&self, way: f64, straight: f64) -> Light {
        let clear = self.clear * (1.0 - BENT * power(1.0 - straight, 3));
        match self.fades {
            Some(fades) => fades.map(|fade| clear * exp(fade * way)),
            None => self.matt.map(|part| clear * part),
        }
    }
}

/// Towards its outline a clear body bends light so far that it comes from elsewhere, mostly from darker places: this share
/// is lost at the outline itself.
const BENT: f64 = 0.45;
/// Black takes all light away after a way of 0; this is as good as black.
const DARKEST: f64 = 1e-4;

/// How much a surface mirrors, `[times, plus]` for what it mirrors straight on: more at a flat angle, less when it is rough.
/// The formula was fitted by Karis to the microfacets of GGX (Physically Based Shading on Mobile, 2014).
fn mirrors(roughness: f64, straight: f64) -> [f64; 2] {
    let [x, y, z, w] =
        [1.0 - roughness, 0.0425 - 0.0275 * roughness, 1.04 - 0.572 * roughness, 0.022 * roughness - 0.04];
    let flat = (x * x).min(exp(-9.28 * std::f64::consts::LN_2 * straight)) * x + y;
    [z - 1.04 * flat, w + 1.04 * flat]
}

fn power(base: f64, exponent: usize) -> f64 {
    (0..exponent).fold(1.0, |product, _| product * base)
}
