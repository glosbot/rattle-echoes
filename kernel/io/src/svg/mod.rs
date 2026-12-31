// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! SVG files as exact outlines, both ways: lines, arcs, ellipses and Bézier curves for sketches and for cutting machines.
//!
//! [`read`] takes a file of any drawing program and gives its shapes in millimetres with y up. `Drawn::areas` are the parts
//! that the file paints, by its rule of filling; `Svg::drawing` is a sketch of all curves. [`write`] makes a file of curves:
//! lines, arcs and Bézier curves stay what they are. After SVG 1.1 and 2 (W3C).
//!
//! ```
//! let text = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40mm" height="20mm" viewBox="0 0 40 20">
//!     <path d="M0 0h40v20h-40z M10 10a5 5 0 1 0 10 0a5 5 0 1 0-10 0z" fill-rule="evenodd"/></svg>"#;
//! let svg = io::svg::read(text.as_bytes(), &io::svg::Way::default())?;
//! let areas = svg.shapes[0].areas()?;
//! assert!((areas[0].size - (800.0 - 25.0 * std::f64::consts::PI)).abs() < 1e-6);
//! # Ok::<(), num::Error>(())
//! ```
//!
//! Words are left out, because a file does not hold their letters: a drawing program turns them into paths. So are
//! pictures, patterns, clipping and masks; `Svg::left_out` names what there was.

mod areas;
mod draw;
mod path;
mod style;
mod tree;
mod write;

use geom::Segment;
use num::Vec2;

pub use draw::read;
pub use write::write;

/// How a file is read.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    /// How many units of the file make an inch where it gives no size in millimetres or inches: 96 by the standard, 72 in
    /// some older programs.
    pub dpi: f64,
    /// Puts the middle of the page, not its lower left corner, at the origin.
    pub centre: bool,
    /// Only the element with this `id`, or the layer with this name, with all that is in it.
    pub only: Option<String>,
    /// What happens to the finished drawing: where x, y and the origin go. A scale, a turn, a mirror or a slant.
    pub place: [Vec2; 3],
}

impl Default for Way {
    fn default() -> Way {
        Way { dpi: 96.0, centre: false, only: None, place: [Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::ZERO] }
    }
}

/// The shapes of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Svg {
    /// The title.
    pub name: String,
    /// Width and height of the page in millimetres. It lies with its lower left corner at the origin.
    pub size: Option<Vec2>,
    /// What is drawn, the lowest first.
    pub shapes: Vec<Drawn>,
    /// What the file has and this has not, one sentence for each kind of thing.
    pub left_out: Vec<String>,
}

/// One shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    /// Its `id`, or an empty text.
    pub name: String,
    /// The name of the group or layer in which it lies, or an empty text.
    pub layer: String,
    /// The colour of its inside, and how much it covers what is behind; `None` where it is not painted.
    pub fill: Option<[u8; 4]>,
    /// What counts as inside.
    pub rule: Rule,
    /// The colour of its lines; `None` where they are not painted.
    pub stroke: Option<[u8; 4]>,
    /// How wide its lines are, in millimetres.
    pub width: f64,
    /// Its outlines.
    pub paths: Vec<Path>,
}

/// What is inside of outlines that lie in each other or cross.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    /// Where the outlines go around more often one way than the other.
    #[default]
    NonZero,
    /// Where a way out crosses the outlines an odd number of times.
    EvenOdd,
}

/// Curves end to end, in the plane z = 0 and in millimetres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    /// In walking order, at least one.
    pub pieces: Vec<Segment>,
    /// Whether the last one ends where the first one begins.
    pub closed: bool,
}
