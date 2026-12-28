// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The settings of the box, what they must allow, and its two bodies.

use echoes::shared::{Build, Extrude, Sketcher};
use echoes::*;

parameters! {
    /// The box and its lid, in millimetres.
    pub struct HelloBox: "hello_box", "Box and lid", enabled true, switch "enable_hello_box";

    /// Outside, along x.
    width: float = 60.0, "Width / mm", 20.0..=200.0, step 1.0;
    /// Outside, along y.
    depth: float = 40.0, "Depth / mm", 20.0..=200.0, step 1.0;
    /// Outside, of the base alone.
    height: float = 30.0, "Height / mm", 10.0..=100.0, step 1.0;
    /// Of the walls, the floor and the plate of the lid.
    wall: float = 2.0, "Wall thickness / mm", 1.0..=5.0, step 0.5;
    /// Whether there is a lid.
    lid_enabled: bool = true, "Build the lid";
    /// Between the lip of the lid and the cavity, on each side.
    lid_clearance: float = 0.2, "Lid clearance per side / mm", 0.0..=1.0, step 0.05;
}

/// From the base to the lid beside it.
const LID_GAP: f64 = 10.0;

/// The design, as a program lists and builds it.
pub const HELLO_BOX: Model = Model { id: "hello_box", schema: Some(schema), build };

fn schema() -> Schema {
    Schema { name: "Hello Box".to_string(), parts: vec![HelloBox::part()], more: Vec::new() }
}

fn build(root: &Component, settings: &Settings, _outside: &dyn Outside) -> Result<()> {
    let size = HelloBox::read(settings)?;
    if !size.enabled {
        return Ok(());
    }
    let mut build = Build::open(root)?;
    let component = build.start("HelloBox")?;
    size.check()?;
    size.make_base(&component)?;
    if size.lid_enabled {
        size.make_lid(&component)?;
    }
    build.finish()
}

impl HelloBox {
    /// Refuses walls that leave no cavity, a floor as high as the box, and a clearance that leaves no lip.
    fn check(&self) -> Result<()> {
        let HelloBox { width, depth, height, wall, lid_clearance, .. } = *self;
        let short = width.min(depth);
        if wall * 2.0 >= short {
            return Err(Stop::value(format!(
                "wall ({wall:.2}) leaves no cavity in a {width:.1} x {depth:.1} footprint"
            )));
        }
        if wall >= height {
            return Err(Stop::value(format!("wall ({wall:.2}) must be smaller than height ({height:.2})")));
        }
        if lid_clearance < 0.0 || 2.0 * lid_clearance >= short - 2.0 * wall {
            return Err(Stop::value(format!("lid_clearance {lid_clearance:.2} does not fit the cavity")));
        }
        Ok(())
    }

    fn make_base(&self, component: &Component) -> Result<()> {
        let sketches = Sketcher::new(component)?;
        let outline = rectangle(&sketches.on_xy("base_outline", 0.0)?, 0.0, self.width, self.depth)?;
        let base = component.extrude_mm(&outline, self.height, Extrude::body("base_block"))?.bodies()?.item(0)?;
        base.set_name("hello_box_base")?;

        let (width, depth) = (self.width - 2.0 * self.wall, self.depth - 2.0 * self.wall);
        let cavity = rectangle(&sketches.on_xy("cavity_outline", self.wall)?, 0.0, width, depth)?;
        // One millimetre further than the rim, so that the cut does not end in the plane of the top.
        let deep = self.height - self.wall + 1.0;
        component.extrude_mm(&cavity, deep, Extrude::cut("base_cavity").within(&[base]))?;
        Ok(())
    }

    fn make_lid(&self, component: &Component) -> Result<()> {
        let sketches = Sketcher::new(component)?;
        let centre = self.width + LID_GAP;
        let plate = rectangle(&sketches.on_xy("lid_plate_outline", 0.0)?, centre, self.width, self.depth)?;
        let lid = component.extrude_mm(&plate, self.wall, Extrude::body("lid_plate"))?.bodies()?.item(0)?;
        lid.set_name("hello_box_lid")?;

        let less = 2.0 * self.wall + 2.0 * self.lid_clearance;
        let sketch = sketches.on_xy("lid_lip_outline", self.wall)?;
        let lip = rectangle(&sketch, centre, self.width - less, self.depth - less)?;
        component.extrude_mm(&lip, self.wall, Extrude::join("lid_lip"))?;
        Ok(())
    }
}

/// Draws a rectangle around a point of the x axis, and gives the area in it.
fn rectangle(sketch: &Sketch, x: f64, width: f64, depth: f64) -> Result<Profile> {
    sketch.rectangle_center_mm(x, 0.0, width, depth)?;
    sketch.profile(0)?.ok_or_else(|| Stop::runtime("the rectangle encloses nothing"))
}
