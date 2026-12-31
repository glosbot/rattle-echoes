// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

//! The last look at a surface body that was moved or made thick: do its parts keep clear of each other?
//!
//! Every place of a parallel surface has its distance from the old one by the way it is made, as long as nothing bends
//! more tightly than that distance, which `face` has looked at. So a skin can only come too near to another part of the
//! sheet, and between two parts lies either air, which is no wall, or the wall itself. In that case one goes through the
//! skin of the other, and the triangles cross.

use super::cross::{Crossing, crossing};
use super::thin::touches;
use super::{Moved, at, missing};
use num::Result;

/// Refuses a body whose skin runs through itself or lies on itself, with the place.
pub(crate) fn sound(moved: &Moved, name: &dyn Fn(usize) -> String) -> Result<()> {
    if let Some(Crossing { triangles, place }) = crossing(&moved.body.mesh) {
        let [a, b] = triangles.map(|triangle| name(moved.faces[triangle as usize] as usize));
        return Err(missing(&format!("a wall behind which {a} runs into {b}, near {}", at(place))));
    }
    touches(moved, name)
}
