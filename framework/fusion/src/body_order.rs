// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! In which order Fusion numbers the bodies that one extrude makes of areas that do not touch. Models take such bodies
//! by their number.
//!
//! Nobody has written it down. Five STEP files that came out of Fusion show it in twelve extrudes of 20, 24, 60 and 72
//! equal rectangles, whose bodies got their numbers as names. In the order in which the areas were given, 24 of them are
//!
//! ```text
//! 23 21 19 17 15 13 12 10 8 6 4 2 3 5 7 9 11 1 14 16 18 20 22 24
//! ```
//!
//! and the others follow the same pattern: the first area is put off until the first half is through, and then they go
//! into a list in turn, one to its front, one to its back.
//!
//! Assumed is what the files do not show, and a design that needs it says so: areas of different sizes, which come from
//! large to small as the pieces of a cut do, and numbers of equal areas that four does not divide. That the areas are
//! given as they were drawn, so that all of the pattern comes from the extrude, cannot be told from the files either.
//! Letters are left in the order of their text.

use crate::apply::{SAME_SIZE, largest_first, volume};
use crate::loft::assume;
use ::body::Body;
use design::Session;
use std::collections::VecDeque;

/// The new bodies of an extrude, given in the order of its areas, in the order of their numbers.
pub(crate) fn numbered(session: &mut Session, bodies: Vec<Body>) -> Vec<Body> {
    let count = bodies.len();
    let mut left = VecDeque::from(largest_first(bodies));
    let mut numbered = Vec::with_capacity(count);
    while let Some(first) = left.front().map(|body| volume(&body.mesh)) {
        let is_equal = |body: &&Body| (volume(&body.mesh) - first).abs() <= SAME_SIZE * first;
        let equal = left.iter().take_while(is_equal).count().max(1);
        if count > 1 && (equal < count || equal % 4 != 0) {
            assume(
                session,
                "the order of the bodies of one extrude: seen only for equal areas, and for a multiple of four",
            );
        }
        let mut row = VecDeque::with_capacity(equal);
        let mut areas: Vec<Body> = left.drain(..equal).collect();
        let half = (equal / 2).max(1);
        areas[..half].rotate_left(1);
        for (turn, body) in areas.into_iter().enumerate() {
            if turn % 2 == 0 {
                row.push_front(body);
            } else {
                row.push_back(body);
            }
        }
        numbered.extend(row);
    }
    numbered
}
