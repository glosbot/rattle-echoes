// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! Shows a body from any direction as exact lines, arcs and splines, visible and hidden, and writes them as SVG, DXF or PDF.
//! Lengths are in millimetres, angles in radians.

mod cropped;
mod exploded;
pub mod flat;
pub mod font;
mod hatch;
mod hidden;
mod ink;
pub mod notes;
mod quick;
mod sections;
pub mod sheet;
mod view;
mod write;

pub use cropped::{Along, BreakLine, Broken, Detail, Outline, Strip, broken, clipped, detail};
pub use exploded::{Exploded, Explosion, exploded};
pub use hatch::{Hatching, Pattern, hatch, neighbours, spacing_for};
pub use hidden::{Kind, Line, Shown, hidden_lines, hidden_lines_and_grid, hidden_lines_of, ink};
pub use ink::{Anchor, Fill, Ink, Page, Pen, Stroke, Words, arc, line};
pub use quick::{QUICK_TOLERANCE, QuickBody, QuickEdge, QuickLine, quick_ink, quick_lines};
pub use sections::{
    Cut, CutFace, Cutting, Section, Sectioned, cut_faces, cut_sign, removed_section, section_view, title,
};
pub use view::View;
pub use write::{dxf, pdf, svg};
