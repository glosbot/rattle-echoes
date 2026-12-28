// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! Grow and shrink flat areas.

mod cookie_cutters;
mod island;
mod speaker;

use crate::Example;
use echoes_kernel::{
    Frame, Result, Vec3, area,
    sketch::{Area, Border, Corners, offset_areas},
};

pub(super) const ABOUT: &str = "Moves the border of flat areas outwards or inwards by a distance. Holes shrink or grow \
                                the other way, and an area may fall into pieces or vanish. At corners the new border \
                                can stay sharp, go round or be bevelled.";

pub(super) const EXAMPLES: &[Example] = &[cookie_cutters::EXAMPLE, island::EXAMPLE, speaker::EXAMPLE];

/// The areas inside of these borders (outer ones counter-clockwise, holes clockwise) after their border has moved.
fn moved_borders(borders: &[Border], distance: f64, corners: Corners) -> Result<Vec<Area>> {
    let area = Area { place: Frame::WORLD, borders: borders.to_vec(), size: 0.0, centre: Vec3::ZERO };
    if distance == 0.0 {
        let joined = area::join(borders)?;
        let flat = |a: area::Area| Area { borders: a.borders, size: a.size, ..area.clone() };
        return Ok(joined.into_iter().map(flat).collect());
    }
    offset_areas(&[area], distance, corners)
}
