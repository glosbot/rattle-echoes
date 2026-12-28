// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What can be chosen.
//!
//! `[D]` marks what was decided for this design, `[BASE]` what is taken over from the base, `[SUP]` what a supplier's
//! drawing says.
#![allow(non_snake_case)] // the names of the parameters are those of the schema

use cad::parameters::parameters;
use cad::schema::{Parameter, Row};
use cad::{Result, Schema, Settings, Stop};
use io::json::Json;

parameters! {
    /// Numbers of the plan of the first arrangement. Each is checked by the gates of the plan. They shape
    /// the parts only together with `s01_deltas`; the enclosure for two boards takes its sizes from its contract.
    pub struct PlanNumbers: "plan", "Plan parameters (editable -> plan())", enabled true;

    /// Outer face of the raised field around the MODE button, as a radius. The shell itself ends at 38.50.
    mode_boss_face_R: float = 39.5, _, 38.9..=40.5, step 0.05, {
        name: "MODE boss face R (boss height = R - 38.50)", unit: "mm",
        plan_param: "mode_boss_face_R", plan_key: "mode_switch.boss.R.1", tag: "[D]"
    };
    /// Width of that field, which has the shape of a D.
    mode_boss_w: float = 7.0, _, 5.5..=9.5, step 0.1, {
        name: "MODE boss width (D)", unit: "mm", plan_param: "mode_boss_w", plan_key: "mode_switch.boss.w", tag: "[D]"
    };
    /// Air behind the switch. Its rib on the Lid takes the force of the finger, so that the solder does not.
    mode_backstop_gap: float = 0.05, _, 0..=0.1, step 0.01, {
        name: "MODE backstop gap to the housing", unit: "mm",
        plan_param: "mode_backstop_gap", plan_key: "params.mode_backstop_gap", tag: "[D]"
    };
    /// Air under the switch in its recess of the Lid.
    mode_holddown_gap: float = 0.05, _, 0..=0.3, step 0.01, {
        name: "MODE hold-down gap (sets the Lid recess depth)", unit: "mm",
        plan_param: "mode_holddown_gap", plan_key: "params.mode_holddown_gap", tag: "[D]"
    };
    /// Diameter of the three posts that carry the board. 5.8 is the least for an M2 insert.
    boss_od: float = 5.8, _, 5.8..=8, step 0.1, {
        name: "insert boss d", unit: "mm", plan_param: "boss_od", plan_key: "supports.bosses.0.boss.d", tag: "[SUP] insert min"
    };
    /// Where the block over the USB opening begins. The socket ends at 33.13, so 0.3 are left.
    tongue_upper_r_in: float = 33.43, _, 33.43..=33.8, step 0.01, {
        name: "USB tongue upper block inner face R", unit: "mm",
        plan_param: "tongue_upper_r_in", plan_key: "params.tongue_upper_r_in", tag: "[D]"
    };
    /// Beginning of the bridge that carries the wires over the drawer, along the drawer.
    deck_d0: float = -24.8, _, -25.75..=-23, step 0.05, {
        name: "wire deck d start", unit: "mm", plan_param: "channel_d.0", plan_key: "params.channel_d.0", tag: "[D]"
    };
    /// End of that bridge.
    deck_d1: float = -21.65, _, -23..=-20.55, step 0.05, {
        name: "wire deck d end", unit: "mm", plan_param: "channel_d.1", plan_key: "params.channel_d.1", tag: "[D]"
    };
    /// Air between the edge of the board and the plastic around it.
    edge_clear: float = 0.3, _, 0.2..=0.6, step 0.05, {
        name: "board edge to plastic", unit: "mm", plan_param: "edge_clear", plan_key: "params.edge_clear", tag: "[D]"
    };
}

parameters! {
    /// Shown, not chosen: what the plan gives with its default numbers. The build takes these from the plan itself.
    pub struct PlanResults: "derived", "Derived (read-only plan outputs)", enabled true;

    /// How far the button stands out of its field.
    mode_proud: float = 1.5, _, {
        name: "MODE stem tip proud of the boss", plan_key: "mode_switch.proud", unit: "mm", readonly: true
    };
    /// The slot in which the button moves.
    mode_slot_w: float = 4.1, _, {
        name: "MODE U-slot width", plan_key: "mode_switch.u_slot.w", unit: "mm", readonly: true
    };
    /// The top of that slot.
    mode_crown_z: float = 0.38, _, {
        name: "MODE U-slot crown Z", plan_key: "mode_switch.u_slot.crown_z", unit: "mm", readonly: true
    };
    /// How deep the switch lies in the Lid.
    mode_recess_depth: float = 1.02, _, {
        name: "Lid recess depth", plan_key: "mode_switch.lid_recess.depth", unit: "mm", readonly: true
    };
    /// How far the pocket for the switch goes into the shell.
    mode_pocket_R1: float = 35.65, _, {
        name: "shell pocket outer R", plan_key: "mode_switch.shell_pocket.R.1", unit: "mm", readonly: true
    };
    /// For an M2 insert of 3 mm.
    insert_hole_d: float = 3.2, _, {
        name: "insert hole d", plan_key: "supports.bosses.0.insert.hole_d", unit: "mm", readonly: true
    };
    /// 4 mm below the board.
    insert_hole_z0: float = -1.67, _, {
        name: "insert hole bottom Z (depth 4.0 from Z 2.33)", plan_key: "supports.bosses.0.insert.hole_z.0",
        unit: "mm", readonly: true
    };
    /// It lies on the hooks of the drawer's guide.
    deck_z0: float = 3.5, _, {
        name: "wire deck bottom Z", plan_key: "wires.deck.z.0", unit: "mm", readonly: true
    };
    /// 0.7 thick.
    deck_z1: float = 4.2, _, {
        name: "wire deck top Z", plan_key: "wires.deck.z.1", unit: "mm", readonly: true
    };
}

parameters! {
    /// Shown, not chosen: the frame of the diffuser that carries the Face. The build takes the same numbers from its
    /// contract.
    pub struct FrontSupport: "front_support", "Front support (contract review dimensions)", enabled true;

    /// From Z 11.6 to 12.6.
    support_rim_thickness: float = 1.0, _, { name: "Structural perimeter rim thickness", readonly: true, unit: "mm" };
    /// Across the ray on which the screw stands.
    support_shoulder_width: float = 12.0, _, { name: "Three mounting shoulders width", readonly: true, unit: "mm" };
    /// From Z 11.6 to 13.2, computed.
    support_shoulder_thickness: float = 13.2 - 11.6, _, {
        name: "Screw clamp pad thickness", readonly: true, unit: "mm"
    };
    /// Not a bought part yet, only the space for it.
    support_insert_od: float = 3.2, _, { name: "Review envelope: M2 brass insert OD", readonly: true, unit: "mm" };
}

parameters! {
    /// How it is built, and what of it.
    pub struct Build: "build", "Build / check", enabled true;

    /// Slope of the field's front side. It is printed with that side down.
    mode_boss_chamfer_deg: float = 45.0, _, 45..=60, step 1, {
        name: "MODE boss +Z chamfer (base style)", unit: "deg", x_key: "button_style.boss_chamfer_deg", tag: "[BASE]"
    };
    /// Rounding of the field's edges.
    mode_boss_round: float = 0.8, _, 0..=1.5, step 0.1, {
        name: "MODE boss face edge round (base style)", unit: "mm", x_key: "button_style.boss_round", tag: "[BASE]"
    };
    /// Widening of the button's slot at the outside.
    mode_slot_leadin: float = 0.4, _, 0..=0.8, step 0.05, {
        name: "U-slot 45-deg lead-in at the boss face", unit: "mm",
        x_key: "button_style.slot_leadin", tag: "[BASE] / plan boss.chamfer"
    };
    /// How far a cut reaches past what it takes away.
    removal_margin: float = 0.3, _, 0.1..=0.6, step 0.05, {
        name: "removal / fill tool margin past the base feature", unit: "mm", tag: "[D]"
    };
    /// How far a new piece reaches into what is there, so that both become one body.
    fuse_depth: float = 0.2, _, 0.05..=0.5, step 0.05, {
        name: "joins overlap into existing material", unit: "mm", tag: "[D]"
    };
    /// A step that changes the volume by less than this has missed.
    interference_tol_mm3: float = 0.001, _, 0..=0.01, step 0.001, {
        name: "interference volume threshold", unit: "mm3", tag: "[base practice: nonzero beyond 1e-3]"
    };
    /// Only the checks of the original use it, which are not here.
    drawer_step: float = 2.0, _, 0.5..=5, step 0.5, { name: "drawer sweep pose step", unit: "mm", tag: "[D]" };
    /// Only the checks of the original use it, which are not here.
    insertion_step: float = 0.5, _, 0.25..=2, step 0.25, {
        name: "chassis insertion pose step", unit: "mm", tag: "[D]"
    };
    /// Only the checks of the original use it, which are not here.
    insertion_depth: float = 12.0, _, 8..=30, step 0.5, {
        name: "chassis insertion start below home", unit: "mm",
        tag: "[D] > tallest chassis part (7.19 USB top) + shell rear 4.10"
    };
    /// The other bolt for the drawer's latch, to print instead of the first.
    include_bolt_b: bool = false, _, { name: "place the optional bolt B (alternative) as well", tag: "[D]" };
    /// Raised letters around the iceberg on the Face. Without them, the ring on which they stand is flat.
    face_text: bool = false, _, {
        name: "Face lettering (raised text around the iceberg)",
        tag: "[D] design decision: default off = the Face shows the iceberg only; on = the base Face solid as exported"
    };
    /// Battery, screws, antennas and the like: to see, never to print.
    include_mocks: bool = true, _, { name: "build the MOCK bodies", tag: "[D]" };
    /// The first arrangement, with one board shaped like a D. Not together with `contract03`.
    s01_deltas: bool = false, _, {
        name: "apply the superseded section 0.1 option-A Lid / shell deltas + their mocks",
        tag: "[D] design decision: 0.1 superseded by contract 0.3; off = base baseline + XIAO pad removal"
    };
    /// The arrangement with a board for the controller and one for the lights.
    contract03: bool = true, _, {
        name: "build the contract-0.3 two-board delta set (00_contract/cad_plan_v03.json)",
        tag: "[D] design decision: default on when the contract is >= 0.3; drops sleeve / bridge / seat 3 / diffuser 3"
    };
    /// Of the clear diffuser under the ring and the iceberg.
    diffuser_t: float = 1.0, _, 0.6..=1.2, step 0.1, {
        name: "IF0 16 Diffuser optical thickness (ring + iceberg bosses)", unit: "mm",
        tag: concat!(
            "[D] design decision: contract optics.diffuser.thickness 1.00, range 0.60..1.20 (1.4 was considered: ",
            "> 1.20 leaves the mask bridges < 0.40 under the 0.20 Face air); the build records a deviation when it ",
            "differs"
        )
    };
}

/// The panel.
pub fn schema() -> Schema {
    Schema {
        name: "IceFinder_v0 (base import + deltas)".to_string(),
        parts: vec![PlanNumbers::part(), PlanResults::part(), FrontSupport::part(), Build::part()],
        more: vec![("model_id", Json::text("icefinder_v0"))],
    }
}

/// Refuses other values for what is only shown.
pub fn refuse_changed_results(settings: &Settings) -> Result<()> {
    // What is no number is refused before anything is compared.
    PlanResults::read(settings)?;
    FrontSupport::read(settings)?;
    for part in [PlanResults::part(), FrontSupport::part()] {
        for row in &part.rows {
            let Row::Parameter(Parameter { key, default, .. }) = row else { continue };
            if Some(settings.get::<f64>(key)?) != default.as_number() {
                return Err(Stop::value(format!(
                    "{key} is read-only (derived from plan()); change its plan parameter instead"
                )));
            }
        }
    }
    Ok(())
}
