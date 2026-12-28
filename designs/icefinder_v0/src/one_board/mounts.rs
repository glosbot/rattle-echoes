// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! The three posts on the Lid that carry the board. A screw M2 × 4 from the front goes through the board into a brass
//! insert in the post.

use super::board::Board;
use super::catalogue::{insert, screw};
use crate::base::Base;
use crate::clearance::Prism;
use crate::flat::{DRAWER, Span, Xy, area, circle, distance};
use crate::parameters::PlanNumbers;

use super::switch::Switch;

/// The hole in the board, as a radius [D].
pub const HOLE: f64 = 2.2 / 2.0;
/// Around the middle of a screw no part may be on the board [D].
const HEAD_ROOM: f64 = 5.0 / 2.0;
/// Between a post and a part next to it.
const BESIDE_POST: f64 = 0.3;
/// So many corners stand for a circle.
const CORNERS: usize = 36;
/// The second post is next to the USB socket, the third one where the drawer comes out: along the drawer and across.
/// They were found by a search for the largest triangle [D].
const OTHERS: [(&str, Xy); 2] = [("B1 USB", [11.55, 25.55]), ("B3 mouth", [18.60, 14.05])];

/// One of the posts.
#[derive(Clone, Debug)]
pub struct Mount {
    /// Its name in the plan.
    pub name: &'static str,
    /// Its middle.
    pub at: Xy,
    /// Its radius.
    pub radius: f64,
    /// From the Lid to the board.
    pub z: Span,
}

impl Mount {
    /// All three. The first stands behind the rib of the MODE button and touches it, so both hold each other.
    pub fn plan(numbers: &PlanNumbers, board: &Board, switch: &Switch, base: &Base) -> [Mount; 3] {
        let radius = numbers.boss_od / 2.0;
        let post = |name, at| Mount { name, at, radius, z: [base.lid_face, board.z[0]] };
        let [socket, mouth] = OTHERS.map(|(name, [d, t])| post(name, DRAWER.place(d, t)));
        [post("B2 MODE", switch.ray.place(switch.rib.r[0] - radius, 0.0)), socket, mouth]
    }

    /// Its short name.
    pub fn short_name(&self) -> &'static str {
        self.name.split(' ').next().unwrap_or(self.name)
    }

    /// The post as it stands on the Lid.
    pub fn post(&self) -> Prism {
        Prism::new(circle(self.at, self.radius, CORNERS), self.z)
    }

    /// Where no part may be under the board.
    pub fn room_below(&self) -> Vec<Xy> {
        circle(self.at, self.radius + BESIDE_POST, CORNERS)
    }

    /// Where no part may be on the board, up to the top of the screw's head.
    pub fn head(&self) -> Prism {
        let top = self.board_top();
        Prism::new(circle(self.at, HEAD_ROOM, CORNERS), [top, top + screw::HEAD_HEIGHT])
    }

    /// The hole for the insert, in height.
    pub fn hole(&self) -> Span {
        [self.z[1] - insert::HOLE_DEPTH, self.z[1]]
    }

    /// The insert, in height.
    pub fn insert(&self) -> Span {
        [self.z[1] - insert::LENGTH, self.z[1]]
    }

    /// The lower end of the screw.
    pub fn screw_tip(&self) -> f64 {
        self.board_top() - screw::LENGTH
    }

    fn board_top(&self) -> f64 {
        self.z[1] + super::board::THICKNESS
    }
}

/// How wide the three stand: the area between them, and the height of that triangle over its longest side.
pub fn stance(mounts: &[Mount; 3]) -> [f64; 2] {
    let [a, b, c] = mounts.each_ref().map(|mount| mount.at);
    let between = area(&[a, b, c]).abs();
    let longest = distance(a, b).max(distance(b, c)).max(distance(c, a));
    [between, 2.0 * between / longest]
}
