// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! A bent bar: a loft between two circles that follows an arc. `cargo run --example rail`.

use echoes_kernel::{
    Body, Error, Frame, Result, Shapes, Vec3,
    curve::{Curve, Segment},
    solid::{Loft, Section, loft},
};
use std::f64::consts::TAU;

/// The radius of the bar and its height, in millimetres.
pub const RADIUS: f64 = 6.0;
pub const HEIGHT: f64 = 40.0;
/// The radius of the arc that the bar follows.
const BEND: f64 = 25.0;

/// The bar, from the plane z = 0 up to `HEIGHT`. Between its ends it bulges towards x.
pub fn bar(shapes: &mut Shapes) -> Result<Body> {
    let ring = Segment { curve: Curve::Circle { frame: Frame::WORLD, radius: RADIUS }, start: 0.0, end: TAU };
    let borders = [vec![(0, ring)]];
    let at = |height: f64| Section { place: Frame { origin: Vec3::Z * height, ..Frame::WORLD }, borders: &borders };

    // An arc from the lower circle to the upper one, in the plane y = 0.
    let half = HEIGHT / 2.0;
    let centre = Vec3::new(RADIUS - (BEND * BEND - half * half).sqrt(), 0.0, half);
    let frame = Frame::new(centre, -Vec3::Y, Vec3::X).ok_or(Error::broken("the axes of the arc"))?;
    let angle = (half / BEND).asin();
    let arc = Segment { curve: Curve::Circle { frame, radius: BEND }, start: -angle, end: angle };

    let sections = [at(0.0), at(HEIGHT)];
    loft(shapes, &Loft { sections: &sections, rails: &[vec![arc]], centre_line: None, closed: false, solid: true })
}

fn main() -> Result<()> {
    let mut shapes = Shapes::default();
    let bar = bar(&mut shapes)?;
    let size = echoes_kernel::measure(&shapes, &bar)?;
    println!("{:.3} mm³, from x = {:.3} to {:.3} mm", size.volume, size.low.x, size.high.x);
    Ok(())
}
