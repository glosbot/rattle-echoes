// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Looking at a finished body: what a ray meets, how thick its walls are, how its faces lean and bend, how well they go on
//! into each other, how far two bodies are apart everywhere. Lengths are in millimetres, angles in radians.
//!
//! Everything begins with a [`Subject`]: a body, prepared once for many questions.

mod bands;
mod bend;
mod boxes;
mod climb;
mod find;
mod gap;
mod ground;
mod hull;
mod line;
mod map;
mod near;
mod rail;
mod ray;
mod seam;
mod slant;
mod spots;
mod stripes;
mod subject;
mod wall;
mod weak;

pub use bands::Bands;
pub use bend::Bend;
pub use climb::Toward;
pub use find::{
    Bevelled, Blend, Boss, Bottom, Features, Hole, HoleGroup, HoleKind, Pattern, Pocket, Rib, Step, aligned,
    hole_groups,
};
pub use gap::Away;
pub use hull::Hull;
pub use map::{Map, Reading};
pub use near::Near;
pub use ray::{Beside, Meet, Part, Passes};
pub use seam::{Border, Level, Seam, Smooth};
pub use spots::Spot;
pub use stripes::Stripes;
pub use subject::Subject;
pub use wall::{Wall, Walls};
pub use weak::{
    Chain, Checked, EdgeAngle, FaceWidth, Flaw, LONG, Limits, Smallness, Turn, Weak, free_borders_exact,
    free_borders_of_mesh, weak_spots, weak_spots_exact,
};
