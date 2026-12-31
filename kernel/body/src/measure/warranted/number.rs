// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Numbers of which is known how far they can be from the true ones, and what follows from them.

use crate::measure::Inertia;
use crate::measure::apart::back;
use geom::Frame;
use num::{Error, Matrix, Result, Vec3};
use std::f64::consts::FRAC_PI_2;

/// The part that one operation on 64-bit numbers can be off, with room for a few of them in a row.
const ROUNDING: f64 = 1e-15;

/// A number, and how far the true one can be from it at the most.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sure {
    /// The number.
    pub value: f64,
    /// The true number lies between `value - within` and `value + within`.
    pub within: f64,
}

impl Sure {
    /// Whether a number may be the true one.
    pub fn holds(&self, number: f64) -> bool {
        (number - self.value).abs() <= self.within
    }

    /// The square root, of what is not below 0.
    fn root(self) -> Sure {
        let value = self.value.max(0.0).sqrt();
        // The root of the lower end is the farther one.
        let low = (self.value - self.within).max(0.0).sqrt();
        let high = (self.value + self.within).max(0.0).sqrt();
        Sure { value, within: (value - low).max(high - value) + ROUNDING * value }
    }

    /// Divided by a number above 0; `None` when that may be 0.
    fn over(self, by: Sure) -> Option<Sure> {
        let least = by.value - by.within;
        let value = self.value / by.value;
        (least > 0.0)
            .then(|| Sure { value, within: (self.within + value.abs() * by.within) / least + ROUNDING * value.abs() })
    }
}

/// How much there is of something, where its centre is and how hard it is to spin: of a solid by its volume, of a
/// surface by its area, of a curve by its length, all for a density of 1; of a real part after
/// [`with_density`](Mass::with_density). Each number has a largest error.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mass {
    /// The volume in mm³, the area in mm² or the length in mm, times the density.
    pub amount: Sure,
    /// The centre of mass, in mm.
    pub centre: Vec3,
    /// The true centre is no farther than this from `centre`, in mm.
    pub centre_within: f64,
    /// The moments about the centre of mass, along x, y and z: `amount` times mm².
    pub inertia: Inertia,
    /// No entry of the true matrix is farther than this from that in `inertia`.
    pub inertia_within: f64,
}

/// One of the three axes through the centre of mass about which a body spins without wobbling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MainAxis {
    /// The moment about it.
    pub moment: Sure,
    /// Where it leads, with length 1.
    pub direction: Vec3,
    /// The true axis stands at no larger angle to `direction`, in radians. π/2 when it can be any axis, because two
    /// moments are equal as far as is known, as with a round body.
    pub within: f64,
}

impl Mass {
    /// The same with so much mass for each mm³, mm² or mm, for example 7.85e-6 kg/mm³ for steel. A density is above 0.
    pub fn with_density(&self, density: f64) -> Result<Mass> {
        if !(density > 0.0 && density.is_finite()) {
            return Err(Error::argument("a density is a number above 0"));
        }
        let Inertia { xx, yy, zz, xy, yz, zx } = self.inertia;
        let largest = largest(&self.inertia);
        Ok(Mass {
            amount: Sure {
                value: self.amount.value * density,
                within: (self.amount.within + ROUNDING * self.amount.value) * density,
            },
            inertia: Inertia {
                xx: xx * density,
                yy: yy * density,
                zz: zz * density,
                xy: xy * density,
                yz: yz * density,
                zx: zx * density,
            },
            inertia_within: (self.inertia_within + ROUNDING * largest) * density,
            ..*self
        })
    }

    /// The same where a matrix puts it that only moves and turns.
    pub fn placed(&self, place: &Matrix) -> Result<Mass> {
        if place.even_scale() != Some(1.0) {
            return Err(Error::refused("a mass is only moved and turned"));
        }
        let back = back(place);
        // Row i of the turned matrix is what the old one makes of the i-th axis, seen from there.
        let along = |to: Vec3| turned(&self.inertia, back.vector(to));
        let (x, y, z) = (place.x, place.y, place.z);
        // place.vector(w) for the vector w that the old matrix gives.
        let there = |w: Vec3| x * w.x + y * w.y + z * w.z;
        let (of_x, of_y, of_z) = (there(along(Vec3::X)), there(along(Vec3::Y)), there(along(Vec3::Z)));
        let centre = place.point(self.centre);
        let far = self.centre.length() + centre.length() + place.origin.length();
        // `even_scale` lets the axes be off by 1e-10 at the most; they are turned as they are.
        let off = [x.dot(x) - 1.0, y.dot(y) - 1.0, z.dot(z) - 1.0, x.dot(y), y.dot(z), z.dot(x)];
        let off = off.into_iter().fold(0.0f64, |most, off| most.max(off.abs()));
        Ok(Mass {
            amount: self.amount,
            centre,
            centre_within: self.centre_within * (1.0 + 3.0 * off) + 4.0 * ROUNDING * far,
            inertia: Inertia { xx: of_x.x, yy: of_y.y, zz: of_z.z, xy: of_x.y, yz: of_y.z, zx: of_z.x },
            // The entries of a matrix turned are at most three times as wrong as before.
            inertia_within: 3.0 * self.inertia_within + (20.0 * ROUNDING + 12.0 * off) * largest(&self.inertia),
        })
    }

    /// All of these as one body: amounts are added, with the centre and the moments of the whole. Parts that overlap
    /// count twice there. Refused without parts, or when they have no mass together.
    pub fn together(parts: &[Mass]) -> Result<Mass> {
        let Some(first) = parts.first() else { return Err(Error::refused("no part has a mass")) };
        let base = first.centre;
        let mut sum = Sums::default();
        for part in parts {
            sum.add_mass(part, base);
        }
        sum.mass(base)
    }

    /// The moment about any axis: a point on it and its direction with length 1.
    pub fn about(&self, origin: Vec3, direction: Vec3) -> Result<Sure> {
        let Some(along) = direction.unit().filter(|_| origin.is_finite()) else {
            return Err(Error::argument("an axis needs a direction"));
        };
        let own = along.dot(turned(&self.inertia, along));
        let beside = (self.centre - origin).cross(along).length();
        let value = own + self.amount.value * beside * beside;
        let far = self.centre.length() + origin.length();
        let off = self.centre_within + 4.0 * ROUNDING * far;
        let within = 3.0 * self.inertia_within
            + self.amount.within * beside * beside
            + (self.amount.value + self.amount.within) * off * (2.0 * beside + off)
            + 20.0 * ROUNDING * (largest(&self.inertia) + value.abs());
        Ok(Sure { value, within })
    }

    /// The three main axes through the centre of mass, the smallest moment first. They are right-handed.
    pub fn main_axes(&self) -> [MainAxis; 3] {
        let axes = self.inertia.main_axes();
        // Weyl: no moment changes by more than the matrix does. Its entries are off by `inertia_within`, so the matrix
        // is off by three times as much at the most, whatever the direction.
        let off = 3.0 * self.inertia_within + 20.0 * ROUNDING * largest(&self.inertia);
        [0, 1, 2].map(|i| {
            let (moment, direction) = axes[i];
            let others = [0, 1, 2].into_iter().filter(|&k| k != i).map(|k| (axes[k].0 - moment).abs());
            let gap = others.fold(f64::INFINITY, f64::min);
            // Davis and Kahan (1970), in the form that asks only for the gap between the moments found: Yu, Wang,
            // Samworth, "A useful variant of the Davis-Kahan theorem" (2015).
            let sine = 2.0 * off / gap;
            let within = if sine < 1.0 { sine.asin() } else { FRAC_PI_2 };
            MainAxis { moment: Sure { value: moment, within: off }, direction, within }
        })
    }

    /// The main axes as a frame at the centre of mass: x has the smallest moment, z the largest.
    pub fn main_frame(&self) -> Frame {
        let [x, y, z] = self.main_axes().map(|axis| axis.direction);
        Frame { origin: self.centre, x, y, z }
    }

    /// The radii of gyration about the main axes, in mm and in their order: at this distance from the axis the whole
    /// mass in one place is as hard to spin. Refused when there may be no mass.
    pub fn gyration(&self) -> Result<[Sure; 3]> {
        let one = |axis: MainAxis| axis.moment.over(self.amount).map(Sure::root);
        let [a, b, c] = self.main_axes().map(one);
        a.zip(b).zip(c).map(|((a, b), c)| [a, b, c]).ok_or_else(|| Error::refused("there may be no mass at all"))
    }
}

/// The largest entry of the matrix.
fn largest(inertia: &Inertia) -> f64 {
    let Inertia { xx, yy, zz, xy, yz, zx } = *inertia;
    [xx, yy, zz, xy, yz, zx].into_iter().fold(0.0f64, |most, entry| most.max(entry.abs()))
}

fn turned(inertia: &Inertia, v: Vec3) -> Vec3 {
    let Inertia { xx, yy, zz, xy, yz, zx } = *inertia;
    Vec3::new(xx * v.x + xy * v.y + zx * v.z, xy * v.x + yy * v.y + yz * v.z, zx * v.x + yz * v.y + zz * v.z)
}

/// What is added up over the pieces of a whole, seen from a point near it: the amount, the amount times the place, and
/// times the products of two coordinates: xx, yy, zz, xy, yz, zx.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sums {
    pub amount: f64,
    pub first: Vec3Sum,
    pub second: [f64; 6],
    /// How far each of the three can be off, each entry of them.
    pub off: [f64; 3],
}

/// Three numbers that begin at 0.
pub(super) type Vec3Sum = [f64; 3];

impl Sums {
    /// Adds another sum, times a factor. Over many pieces the rounding of the sums counts as well.
    pub fn add(&mut self, other: &Sums, factor: f64) {
        self.amount += other.amount * factor;
        for i in 0..3 {
            self.first[i] += other.first[i] * factor;
            self.off[i] += other.off[i] * factor.abs();
        }
        for i in 0..6 {
            self.second[i] += other.second[i] * factor;
        }
        let most = |sums: &[f64]| sums.iter().fold(0.0f64, |most, sum| most.max(sum.abs()));
        let sizes = [self.amount.abs(), most(&self.first), most(&self.second)];
        for (off, size) in self.off.iter_mut().zip(sizes) {
            *off += f64::EPSILON * size;
        }
    }

    /// Adds an amount in one place.
    pub fn put(&mut self, amount: f64, p: Vec3) {
        self.amount += amount;
        for (sum, c) in self.first.iter_mut().zip([p.x, p.y, p.z]) {
            *sum += amount * c;
        }
        let products = [p.x * p.x, p.y * p.y, p.z * p.z, p.x * p.y, p.y * p.z, p.z * p.x];
        for (sum, product) in self.second.iter_mut().zip(products) {
            *sum += amount * product;
        }
    }

    fn add_mass(&mut self, part: &Mass, base: Vec3) {
        let (m, d) = (part.amount.value, part.centre - base);
        self.put(m, d);
        let Inertia { xx, yy, zz, xy, yz, zx } = part.inertia;
        let own = [(yy + zz - xx) / 2.0, (zz + xx - yy) / 2.0, (xx + yy - zz) / 2.0, -xy, -yz, -zx];
        for (sum, own) in self.second.iter_mut().zip(own) {
            *sum += own;
        }
        let far = d.length();
        let slip = part.centre_within + 2.0 * ROUNDING * (part.centre.length() + base.length());
        let most = m.abs() + part.amount.within;
        self.off[0] += part.amount.within + ROUNDING * m.abs();
        self.off[1] += part.amount.within * far + most * slip + 4.0 * ROUNDING * m.abs() * far;
        self.off[2] += 1.5 * part.inertia_within
            + part.amount.within * far * far
            + most * slip * (2.0 * far + slip)
            + 8.0 * ROUNDING * (largest(&part.inertia) + m.abs() * far * far);
    }

    /// Amount, centre and moments about it. `base` is the point from which the places were counted. An amount that may
    /// be 0 has no centre and is refused.
    pub fn mass(&self, base: Vec3) -> Result<Mass> {
        let [d0, d1, d2] = self.off;
        let m = self.amount;
        if !m.is_finite() || !(d0 + d1 + d2).is_finite() {
            return Err(Error::broken("the sums over the body are no finite numbers"));
        }
        if m <= d0 {
            return Err(Error::refused("the body is so small that it may have no size at all"));
        }
        let first = Vec3::new(self.first[0], self.first[1], self.first[2]);
        let c = first / m;
        // Three entries that are off by d1 make a vector that is off by √3 d1.
        let slip = (1.75 * d1 + c.length() * d0) / (m - d0);
        let shift = [c.x * c.x, c.y * c.y, c.z * c.z, c.x * c.y, c.y * c.z, c.z * c.x];
        let about = |i: usize| self.second[i] - m * shift[i];
        let (x, y, z) = (about(0), about(1), about(2));
        let far = c.length();
        let size = self.second.iter().fold(0.0f64, |most, entry| most.max(entry.abs())) + m * far * far;
        // The true sum about the true centre: off by what the sum is off, and by what the centre is.
        let each = d2 + d0 * far * far + (m + d0) * slip * (2.0 * far + slip) + 8.0 * ROUNDING * size;
        Ok(Mass {
            amount: Sure { value: m, within: d0 },
            centre: base + c,
            centre_within: slip + 4.0 * ROUNDING * (base.length() + far),
            inertia: Inertia { xx: y + z, yy: z + x, zz: x + y, xy: -about(3), yz: -about(4), zx: -about(5) },
            inertia_within: 2.0 * each,
        })
    }
}
