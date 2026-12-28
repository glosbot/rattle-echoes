// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! A whole design, a box with three settings: `cargo run --example test_box` builds it and writes its files.
//!
//! Everything down to `BOX` is the design, as it would stand in a crate for designs. Below it is what a program does.

use echoes::shared::{Extrude, Sketcher};
use echoes::*;

parameters! {
    /// The box, in millimetres.
    pub struct Size: "size", "Size", enabled true;

    /// Along x.
    width: float = 40.0, "Width / mm", 10.0..=200.0, step 0.5;
    /// Along y.
    depth: float = 30.0, "Depth / mm", 10.0..=200.0, step 0.5;
    /// Upward from the plane z = 0.
    height: float = 20.0, "Height / mm", 5.0..=100.0, step 0.5;
}

fn schema() -> Schema {
    Schema { name: "Test box".to_string(), parts: vec![Size::part()], more: Vec::new() }
}

fn build(root: &Component, settings: &Settings, _outside: &dyn Outside) -> Result<()> {
    let size = Size::read(settings)?;
    let sketch = Sketcher::new(root)?.on_xy("Outline", 0.0)?;
    sketch.rectangle_center_mm(0.0, 0.0, size.width, size.depth)?;
    let outline = sketch.profile(0)?.ok_or_else(|| Stop::runtime("the outline encloses nothing"))?;
    root.extrude_mm(&outline, size.height, Extrude::body("Box"))?.bodies()?.item(0)?.set_name("Box")
}

/// What a crate for designs puts into its list.
pub const BOX: Model = Model { id: "test_box", schema: Some(schema), build };

fn main() -> Result<()> {
    // Settings that are not named here keep their defaults.
    let made = make(&BOX, &[("width", 60.0.json())])?;
    let body = made.root.b_rep_bodies()?.item(0)?;
    println!("{}: {:.3} cm³, {} faces", body.name()?, body.volume()?, body.faces()?.count()?);
    for file in made.save(".")? {
        println!("{}", file.display());
    }
    Ok(())
}
