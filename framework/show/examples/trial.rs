// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Two pictures to try the crate: `cargo run --release -p show --example trial FOLDER`.

use body::Shapes;
use geom::Frame;
use num::Vec3;
use show::Show;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut show = Show::new()?;
    let mut shapes = Shapes::default();
    let plate = feature::cuboid(&mut shapes, &Frame::WORLD, Vec3::new(80.0, 60.0, 10.0))?;
    let ball = feature::sphere(&mut shapes, Vec3::new(10.0, 0.0, 14.0), 18.0)?;
    show.add("trial", "a plate and a ball", &shapes, &[&plate, &ball])?;
    let hollow = body::cut(&shapes, &plate, &[&ball])?;
    show.from(Vec3::new(-1.0, -1.2, 1.4)).add("trial", "the ball cut out of the plate", &shapes, &[&hollow])?;
    Ok(())
}
