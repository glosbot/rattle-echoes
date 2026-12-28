// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What this arrangement changes on the Lid. Every place comes from the plan.

use super::OneBoard;
use super::board::USB_DEGREES;
use super::catalogue::insert;
use crate::base::Base;
use crate::changes::{Change, Overlap, without_button_cradle};
use crate::flat::{DRAWER, Ray, both_sides};
use crate::shapes::Shape;
use cad::Result;
use cad::python::round;

impl OneBoard {
    /// All changes after the bed of the old controller is gone. First everything is taken away, then the new pieces are put on;
    /// the holes for the inserts go through post and rib.
    pub fn lid_changes(&self, base: &Base, tongue_from: f64, overlap: Overlap) -> Result<Vec<Change>> {
        let mut changes = without_button_cradle(base, overlap.margin)?.to_vec();
        changes.push(self.wider_lip_cut(base, overlap)?);
        changes.push(shorter_tongue(base, tongue_from, overlap)?);
        changes.push(self.recess(base, overlap)?);
        for mount in &self.mounts {
            let post = Shape::post(mount.at, mount.radius, [base.lid_face - overlap.fuse, mount.z[1]]);
            changes.push(Change::add(format!("insert boss {}", mount.name), post));
        }
        changes.push(self.rib(base, overlap)?);
        for mount in &self.mounts {
            let [bottom, top] = mount.hole();
            let hole = Shape::post(mount.at, insert::HOLE, [bottom, top + overlap.margin]);
            changes.push(Change::remove(format!("insert hole {}", mount.name), hole));
        }
        changes.push(self.bridge_for_wires(base, overlap)?);
        Ok(changes)
    }

    /// The housing of the switch is wider than the button of the base was.
    fn wider_lip_cut(&self, base: &Base, overlap: Overlap) -> Result<Change> {
        let cut = self.switch.lip_cut;
        let r = [cut.r[0] - 1.0, cut.r[1] + 1.0];
        let z = [base.lid_face, base.lip_top + overlap.margin];
        let block = Shape::block_within(self.switch.ray, r, both_sides(cut.half), z, Some(cut.r))?;
        Ok(Change::remove("widen the Lid lip cut", block))
    }

    /// The bracket of the switch lies in it, so the Lid holds the switch up against the board.
    fn recess(&self, base: &Base, overlap: Overlap) -> Result<Change> {
        let recess = self.switch.recess;
        let z = [recess.z[0], base.lid_face + overlap.margin];
        let block = Shape::block(self.switch.ray, recess.r, both_sides(recess.half), z)?;
        Ok(Change::remove("MODE Lid recess (hold-down)", block))
    }

    /// The rib reaches over the recess, so it has a root only behind it.
    fn rib(&self, base: &Base, overlap: Overlap) -> Result<Change> {
        let (ray, rib) = (self.switch.ray, self.switch.rib);
        let root = [rib.r[0], self.switch.recess.r[0]];
        let below = [base.lid_face - overlap.fuse, base.lid_face];
        let pieces = vec![rib.shape(ray)?, Shape::block(ray, root, both_sides(rib.half), below)?];
        Ok(Change::add("MODE backstop rib (merged with B2)", Shape::joined(pieces)?))
    }

    /// The bridge for the wires lies on two hooks of the drawer's guide, with a root inside each.
    fn bridge_for_wires(&self, base: &Base, overlap: Overlap) -> Result<Change> {
        let along = self.bridge.along.map(|d| round(d, 3));
        let mut pieces = vec![Shape::block(DRAWER, along, self.bridge.across, self.bridge.z)?];
        for hook in ["drawer.hook_T-", "drawer.hook_T+"] {
            let hook = base.at(hook)?;
            let top = hook.number("z_top")?;
            pieces.push(Shape::block(DRAWER, along, hook.span("t")?, [top - overlap.fuse, top])?);
        }
        Ok(Change::add("wire deck on hook columns T- / T+", Shape::joined(pieces)?))
    }
}

/// The new USB socket reaches farther out than the old one, so the block over the opening begins later.
fn shorter_tongue(base: &Base, from: f64, overlap: Overlap) -> Result<Change> {
    let tongue = base.at("lid.usb_tongue")?;
    let block = Shape::block(
        Ray::at(USB_DEGREES),
        [tongue.number("r_in")? - overlap.margin, round(from, 3)],
        both_sides(tongue.number("upper_s")? + overlap.margin),
        [tongue.number("wing_z_top")?, tongue.number("upper_z_top")? + overlap.margin],
    )?;
    Ok(Change::remove("trim the USB tongue upper block", block))
}
