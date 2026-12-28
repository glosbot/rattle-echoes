// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The heights of all layers and the lengths of the screws, in millimetres.
//!
//! Z = 0 is the back of the back panel, and Z goes on towards the viewer. The outer wall is a stack of boards on the back
//! panel, so everything above it depends on how many boards there are:
//!
//! ```text
//! top design            glued on the flush plane, 3/4" birch plywood
//! ------------------    the flush plane: 114.3 with five wall layers
//! panels base           fills the groove, with the polycarbonate flush in its rebate
//! ------------------    the floor of the groove: 95.25
//! outer wall            five boards; the uppermost is only a narrow lip, so the step under it is the groove
//! back panel            0 to 19.05, carries the LEDs
//! ```

use crate::artwork::INCH;
use cad::python::{Value, text};
use cad::{Result, Stop};

/// Where something begins and ends in z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// Its end at the back.
    pub back: f64,
    /// Its end at the front.
    pub front: f64,
}

impl Span {
    /// Both heights, under the names of the original.
    pub fn facts(self) -> [(&'static str, Value); 2] {
        [("z0_mm", Value::Float(self.back)), ("z1_mm", Value::Float(self.front))]
    }
}

/// 3/4" plywood.
pub const BACK_PANEL_THICKNESS: f64 = 0.75 * INCH;
/// The back panel. The lights are on its front, and the wall stands on it.
pub const BACK_PANEL: Span = Span { back: 0.0, front: BACK_PANEL_THICKNESS };
/// How wide the wall is, seen from the front: a 2x6 as it really is, 1-1/2".
pub const WALL_WIDTH: f64 = 1.5 * INCH;
/// Along the seam each half of the sign has half of a wall, so that both together are a whole one, hidden under the strip
/// of the top design that covers the seam.
pub const SEAM_WALL_WIDTH: f64 = WALL_WIDTH / 2.0;
/// One board of the wall: 3/4" Baltic birch plywood. Real Baltic birch is metric: 3/4" is 18 mm. With
/// 18 mm here every height follows by itself, but no screw one can buy then reaches the whole insert.
pub const WALL_LAYER: f64 = 19.05;
/// How many boards the wall has when nobody says otherwise.
pub const WALL_LAYERS: i64 = 5;
/// 3/4" birch plywood, also the thinnest that is allowed. All wood of the sign is 3/4".
pub const TOP_DESIGN: f64 = 0.75 * INCH;
/// The thickest that is allowed.
const TOP_DESIGN_MOST: f64 = 1.5 * INCH;
/// B48 polycarbonate, 3/4": the front panel when there is no panels base.
pub const FRONT_PANEL: f64 = 0.75 * INCH;
/// The panels base is as thick as one board of the wall, so it fills the groove.
pub const PANELS_BASE: f64 = WALL_LAYER;
/// 1/4" polycarbonate. Its rebate must not go through the panels base.
pub const POLYCARBONATE: f64 = 0.25 * INCH;

/// What is lost to rounding.
const TINY: f64 = 1e-6;

/// How many boards the outer wall has: 1 to 6. One is allowed as a shape, but gives neither a groove nor hold for screws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallLayers(i64);

impl Default for WallLayers {
    /// The wall that is built when nobody says otherwise.
    fn default() -> WallLayers {
        WallLayers(WALL_LAYERS)
    }
}

impl WallLayers {
    /// Stops at a number out of range.
    pub fn new(count: i64) -> Result<WallLayers> {
        match count {
            1..=6 => Ok(WallLayers(count)),
            _ => Err(Stop::value(format!("wall_layer_count {count} out of range [1, 6]"))),
        }
    }

    /// The number itself.
    pub fn count(self) -> i64 {
        self.0
    }

    /// Whether there is a groove, and with it a place for the panels base and the screws.
    pub fn have_groove(self) -> bool {
        self.0 >= 2
    }

    /// The height of the whole wall.
    pub fn height(self) -> f64 {
        self.0 as f64 * WALL_LAYER
    }

    /// The flush plane: here the wall, the panels base and the polycarbonate end, and the top design lies on them.
    pub fn flush(self) -> f64 {
        BACK_PANEL.front + self.height()
    }

    /// Where a board begins and ends. The lowest is number 1.
    pub fn layer(self, number: i64) -> Span {
        let back = BACK_PANEL.front + (number - 1) as f64 * WALL_LAYER;
        Span { back, front: back + WALL_LAYER }
    }

    /// The floor of the groove: the top of the last board but one. The uppermost is only a lip.
    pub fn groove_floor(self) -> Result<f64> {
        if !self.have_groove() {
            return Err(Stop::value(format!(
                "wall_groove_z0_mm needs n>=2 (n={} has no lip layer above a seat layer); the panels_base groove is \
                 emergent from >=2 wall layers",
                self.0
            )));
        }
        Ok(BACK_PANEL.front + (self.0 - 1) as f64 * WALL_LAYER)
    }

    /// Where polycarbonate of this thickness lies in the rebate of the panels base: with its front in the flush plane.
    pub fn rebate(self, polycarbonate: f64) -> Result<Span> {
        check_polycarbonate(polycarbonate)?;
        let front = self.flush();
        Ok(Span { back: front - polycarbonate, front })
    }

    /// The front of a front panel that lies on the wall.
    pub fn front_panel_top(self, thickness: f64) -> Result<f64> {
        match thickness <= 0.0 {
            true => Err(Stop::value(format!("Front panel thickness must be positive, got {} mm", text(thickness)))),
            false => Ok(self.flush() + thickness),
        }
    }
}

/// Stops at polycarbonate whose rebate would go through the panels base.
pub fn check_polycarbonate(thickness: f64) -> Result<()> {
    if thickness <= 0.0 {
        return Err(Stop::value(format!("polycarb thickness must be positive, got {} mm", text(thickness))));
    }
    if thickness >= PANELS_BASE {
        return Err(Stop::value(format!(
            "polycarb thickness {} mm must be < panels_base thickness {} mm (rebate = polycarb thickness must not cut \
             through the base — flush rule)",
            text(thickness),
            text(PANELS_BASE)
        )));
    }
    Ok(())
}

/// Stops at a top design that is not 3/4" to 1-1/2" thick.
pub fn check_top_design(thickness: f64) -> Result<f64> {
    if thickness < TOP_DESIGN - TINY || thickness > TOP_DESIGN_MOST + TINY {
        return Err(Stop::value(format!(
            "top design thickness {} mm out of range [{}, {}] mm (3/4\"..1.5\"); adjust top_design_thickness_mm",
            text(thickness),
            text(TOP_DESIGN),
            text(TOP_DESIGN_MOST)
        )));
    }
    Ok(thickness)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn layers(count: i64) -> WallLayers {
        WallLayers::new(count).unwrap()
    }

    #[test]
    fn five_layers_end_at_114_3() {
        let wall = layers(5);
        assert!(near(wall.flush(), 114.3));
        assert!(near(wall.groove_floor().unwrap(), 95.25));
        let rebate = wall.rebate(POLYCARBONATE).unwrap();
        assert!(near(rebate.back, 107.95) && near(rebate.front, 114.3));
        assert!(near(wall.flush() + TOP_DESIGN, 133.35));
    }

    #[test]
    fn layers_lie_on_each_other() {
        let wall = layers(6);
        let mut below = BACK_PANEL.front;
        for number in 1..=6 {
            let board = wall.layer(number);
            assert!(near(board.back, below) && near(board.front - board.back, 19.05), "layer {number}");
            below = board.front;
        }
        assert!(near(below, wall.flush()));
    }

    /// A base screw goes through the back panel and all boards but the lip. Five layers need a 4" screw.
    #[test]
    fn the_base_screws_one_can_buy_fill_their_insert() {
        let length = |count: i64| (0.75 * count as f64 + 0.25) * INCH;
        assert!(near(length(5), 4.0 * INCH));
        for count in 2..=6 {
            // The head lies 6.35 mm deep, so that much more of the screw goes on into the insert, which is 12.7 mm long.
            let wood = layers(count).groove_floor().unwrap();
            assert!(near(length(count) + 6.35 - wood, 12.7), "{count} layers");
        }
    }

    #[test]
    fn what_cannot_be_built_is_refused() {
        assert!(WallLayers::new(0).is_err() && WallLayers::new(7).is_err());
        assert!(layers(1).groove_floor().is_err());
        assert!(layers(5).rebate(19.05).is_err() && layers(5).rebate(0.0).is_err());
        assert!(check_top_design(19.05).is_ok() && check_top_design(38.1).is_ok());
        assert!(check_top_design(19.0).is_err() && check_top_design(38.2).is_err());
    }
}
