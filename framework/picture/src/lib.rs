// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Pictures of solids: from bodies, their looks and a camera to coloured dots, without a graphics card. The same input
//! gives the same dots on every run.

mod camera;
mod corners;
mod draw;
mod free;
mod light;
mod line;
mod net;
mod normal;
mod paint;
mod raster;
mod room;
mod scene;

pub use camera::{Camera, Lens};
pub use draw::{Floor, Style, draw};
pub use free::cut_out;
pub use io::png::Picture;
pub use net::Net;
pub use scene::{Item, Scene};
