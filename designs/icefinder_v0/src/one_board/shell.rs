// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What this arrangement changes on the shell: the MODE button of the base goes, and one that is soldered to the board comes
//! in its place.

use super::OneBoard;
use crate::base::Base;
use crate::changes::{Change, Overlap, without_button_field};
use crate::flat::both_sides;
use crate::parameters::{Build, PlanNumbers};
use crate::shapes::{Field, Shape, Slot};
use cad::Result;

impl OneBoard {
    /// All changes in their order. The wall has to be whole again before the new field stands on it.
    pub fn shell_changes(
        &self,
        base: &Base,
        numbers: &PlanNumbers,
        chosen: &Build,
        overlap: Overlap,
    ) -> Result<Vec<Change>> {
        let switch = &self.switch;
        let (ray, pocket) = (switch.ray, switch.pocket);
        let into_wall = base.extra("button_style")?.number("boss_into_wall")?;
        let field = Shape::Field(Field {
            ray,
            r: [base.outer - into_wall, switch.field],
            radius: 0.5 * numbers.mode_boss_w,
            centre: switch.axis,
            foot: base.shell_rear,
            slope: chosen.mode_boss_chamfer_deg,
            rounding: chosen.mode_boss_round,
        });
        let inside = Shape::block(ray, [base.bore - 1.0, pocket.r[1]], both_sides(pocket.half), pocket.z)?;
        let slot = Shape::Slot(Slot {
            ray,
            r: [pocket.r[1] - overlap.margin, switch.field + 1.0],
            radius: switch.slot,
            centre: switch.axis,
            foot: pocket.z[0],
            face: switch.field,
            lead_in: chosen.mode_slot_leadin,
        });
        Ok(vec![
            without_button_field(base, overlap.margin)?,
            without_button_slot(base, overlap)?,
            Change::add("new MODE boss (D, 45-deg +Z chamfer, rounds)", field),
            Change::remove("MODE switch-body pocket (rear-open)", inside),
            Change::remove("MODE stem U-slot (rear-open) + lead-in", slot),
        ])
    }
}

/// Closes the slot of the old button.
fn without_button_slot(base: &Base, overlap: Overlap) -> Result<Change> {
    let button = base.extra("button_base_shell")?;
    let s = both_sides(0.5 * button.number("u_slot_w")? + overlap.margin);
    let z = [base.shell_rear, button.number("u_slot_crown_z")? + overlap.margin];
    let wall = [base.bore, base.outer];
    let block = Shape::block_within(base.mode, [wall[0] - 1.0, wall[1] + 1.0], s, z, Some(wall))?;
    Ok(Change::add("fill the base U-slot + overtravel step", block))
}
