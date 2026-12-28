// SPDX-FileCopyrightText: The RattleEchoes authors
// SPDX-License-Identifier: MIT

//! What can be set: the parts and layers, the pose and the build book.

use crate::poses::LivePose;
use crate::screws::TOP_HEAD;
use crate::stack::{FRONT_PANEL, POLYCARBONATE, TOP_DESIGN, WALL_LAYER, WALL_LAYERS};
use crate::walls::GROOVE;
use cad::Schema;
use cad::parameters::parameters;

/// All cards of the panel.
pub fn schema() -> Schema {
    let parts = vec![Parts::part(), LivePose::part(), BuildBook::part()];
    Schema { name: "TE Sign V3".to_string(), parts, more: Vec::new() }
}

parameters! {
    /// What is built, and how large it is.
    pub struct Parts: "generate", "Generate — Parts & Layers", enabled true;

    ["Ground Truth Size — drives every layer (feet + inches). DEFAULT = 95% of the measured sign (6'9.75\" x 8'8\") so both seam halves fit a 4x8 sheet when nested at an angle. Measured GT = 6'9.75\" x 8'8\"; set those to build full-size."]
    /// 95 % of the measured sign, 6' 9.75" by 8' 8", so that both halves fit on a sheet of 4 by 8 feet.
    width_feet: int = 6, "Width (feet)", 0..=30, step 1;
    width_inches: float = 5.6625, "Width (inches)", 0..=11.75, step 0.25;
    height_feet: int = 8, "Height (feet)", 0..=30, step 1;
    height_inches: float = 2.8, "Height (inches)", 0..=11.75, step 0.25;
    /// One seam for the whole sign.
    seam_mode: select = "custom", "Seam mode — ONE global seam for the whole fixture (custom = manually-chosen designer seam; jagged = auto welded node-path; vertical/horizontal = straight center)", options ["custom", "jagged", "vertical", "horizontal"];
    enable_sign: layer_enable = true, "Sign Map — GT centerline reference (z=0, no solids)", { tip: "The 73-segment centerline map + GT dimension annotations. Not a printed part." };
    ["Map Annotations"]
    enable_gt_annotations: bool = true, "GT Dimensions + Title Block";
    /// The number and the length of each stroke, for the workshop. It replaces the title of the map.
    /// A fault of the original: the switch of the part "Build Book" has this name too. It is on, so the page is drawn,
    /// although this setting says that it is off.
    enable_build_book: bool = false, "Build Book Layer (IDs, dims, sheet)";
    enable_back_panel: layer_enable = true, "Back Panel — 3/4\" plywood silhouette (+ rear splice braces)", { tip: "CNC-cut plywood back panel; optional 2-piece split with rear splice braces (5x10 fit)." };
    ["3/4\" plywood (19.05 mm), CNC cut from the 00_outline silhouette"]
    ["Split into 2 pieces (BP_A/BP_B) on the GLOBAL seam + rear splice plates"]
    back_panel_split: bool = true, "Split back panel (5x10 fit)";
    back_brace_count: int = 4, "Splice plate count (along the seam)", 1..=8, step 1;
    back_brace_width_mm: float = 160.0, "Splice plate width (mm, along seam / in y)", 30..=400, step 10;
    back_brace_thickness_mm: float = WALL_LAYER, "Splice plate thickness (mm, into rear)", 6..=40, step 1;
    back_brace_span_mm: float = 400.0, "Splice plate span (mm, across seam / in x)", 60..=2500, step 50;
    back_brace_inset_mm: float = 40.0, "Splice plate inset from silhouette edge (mm)", 0..=150, step 5;
    ["LED placement dips - small witness pockets on the LED-mount face, CNC-accurate positions (placement only, not a mount)"]
    enable_led_dips: bool = true, "Enable LED placement dips";
    /// Only marks where a light goes; the light is glued on.
    led_dip_diameter_mm: float = 6.35, "LED dip diameter (mm)", 2..=12, step 0.5;
    led_dip_depth_mm: float = 1.5, "LED dip depth (mm)", 0.5..=10, step 0.5;
    ["1/4\" dowel BLIND registration pockets (top face, guarded < back thickness) + invisible base-screw (F2) through-holes with rear head counterbores"]
    /// At most three for each piece of the wall.
    enable_dowel_pockets: bool = true, "Enable dowel registration pockets (blind, from the top face; <=3 per cut piece: start/mid/end)";
    enable_screw_holes: bool = true, "Enable base-screw (F2) through-holes + rear head counterbores";
    /// Of the base screws. The recess for a top screw is always 14 mm wide.
    screw_head_cb_dia_mm: float = TOP_HEAD, "Base-screw (F2) head counterbore diameter (mm, rear face)", 8..=24, step 0.5;
    ["Panel borders + LED path engrave - very thin visual guide (assembly aid, not structural)"]
    enable_panel_led_engrave: bool = true, "Enable panel border + LED path engrave";
    engrave_width_mm: float = 0.6, "Engrave line width (mm) - kept very thin", 0.3..=2, step 0.1;
    engrave_depth_mm: float = 0.3, "Engrave depth (mm) - shallow, thinner than the LED dips", 0.1..=2, step 0.1;
    ["Etched hole labels - a short unique id (D#/F#/B#) etched beside every dowel + fastener hole on the LED-mount face (glue-up aid)"]
    enable_hole_labels: bool = true, "Enable etched hole labels (D# dowels / F# top screws / B# base screws)";
    hole_label_char_mm: float = 10.0, "Hole label glyph height (mm)", 4..=20, step 1;
    hole_label_depth_mm: float = 0.3, "Hole label etch depth (mm)", 0.1..=2, step 0.1;
    enable_ribs: layer_enable = false, "Internal Ribs — 2x2 lumber on the back panel (optional)", { tip: "2x2 stiffening ribs from the designer JSON selection. Default OFF (the holder replaces their role)." };
    ["2x2 lumber on the back panel; selection from the designer JSON (00_gt), or explicit random fallback"]
    use_rib_json: bool = true, "Use designer JSON selection";
    rib_count: int = 8, "Rib count (random mode)", 1..=30, step 1;
    rib_seed: int = 42, "Random seed (random mode)", 1..=99999, step 1;
    enable_outer_wall: layer_enable = true, "Outer Wall — 2x6 boards on edge (+ inner-top groove)", { tip: "2x6 perimeter wall on edge; cuts the inner-top groove the panels_base seats flush into." };
    ["Layered outer wall: n flat 1\" plywood layers per seam half, flush top"]
    wall_layer_count: int = WALL_LAYERS, "Wall layer count (n) — stack height = n x 19.05 mm; wall top / flush plane is n-dependent", 1..=6, step 1;
    /// Only used without a panels base. With one its border and its play make the groove.
    wall_groove_width_mm: float = GROOVE, "Emergent-groove width (mm) — panels_base border + fit; lip = 38.1 - this must stay > 0", 4..=36, step 0.5;
    /// Has no effect: the original never builds such a disc.
    wall_boss_width_mm: float = 0.0, "Wall boss disc width (mm) — 0 = off; added only at fastener axes where the land is too narrow", 0..=40, step 0.5;
    enable_panels_base: layer_enable = true, "Panels Base — CNC holder recessed flush in the wall groove", { tip: "3/4\" ply holder (came strips + border ring) that seats the polycarb panels flush at the n-dependent flush plane (114.3 at n=5)." };
    ["3/4\" ply holder from panel_base trace + border ring, recessed FLUSH in the wall groove"]
    pb_strip_width_in: float = 1.5, "Strip width (in) — full came width per segment", 0.5..=4, step 0.25;
    pb_border_width_mm: float = 20.0, "Border ring width (mm) — border+fit_clearance must be < 38.1 (wall thk), so an outer lip remains", 6..=34, step 0.5;
    pb_fit_clearance_mm: float = 0.5, "Groove fit clearance (mm) — gap between border ring and groove walls (groove_width = border + this)", 0..=3, step 0.1;
    pb_rebate_width_in: float = 0.1875, "Rebate ledge width per side (3/16 in)", 0.125..=1.5, step 0.125;
    pb_poly_thickness_mm: float = POLYCARBONATE, "Polycarb thickness (mm) — rebate depth = this (< base thk)", 3..=15, step 0.5;
    /// Has no effect on what is built.
    pb_clearance_mm: float = 0.5, "Panel-edge clearance (mm)", 0..=3, step 0.1;
    ["Split holder on the shared node-path seam (5x10 fit) + hidden underside splices"]
    panels_base_split: bool = true, "Split panels_base (node-path seam)";
    pb_splice_span_mm: float = 300.0, "Underside splice span (mm, across the seam)", 60..=800, step 20;
    pb_splice_thickness_mm: float = 19.05, "Underside splice thickness (mm, below the holder)", 6..=40, step 1;
    pb_base_insert_pockets: bool = true, "Tier-2 base insert pockets (base->wall fastening)";
    ["Etched hole labels (F1 + T2) on the base BOTTOM face - mirrored so they read from below during glue-up"]
    pb_hole_labels: bool = true, "Enable etched hole labels (F1 top-sandwich clearance / T2 base-insert)";
    pb_hole_label_char_mm: float = 10.0, "Hole label glyph height (mm)", 4..=20, step 1;
    pb_hole_label_depth_mm: float = 0.3, "Hole label etch depth (mm) - shallow, guarded < the base web over the F1 counterbores", 0.1..=2, step 0.1;
    enable_front_panel: layer_enable = true, "Front Panels — cut polycarb in the holder rebates", { tip: "11 cut B48 polycarb panels seated top-flush in the holder rebates (v2 solid-sheet fallback if none)." };
    ["Polycarb PANELS (v3): 11 cut pieces in the panels_base rebates, TOP FLUSH at z 158.75; solid sheet fallback if panels[] is empty"]
    front_panel_thickness_mm: float = FRONT_PANEL, "Thickness (mm) — v2 solid-sheet fallback only (v3 uses the flush polycarb z)", 1..=25.4, step 0.5;
    panel_opacity: float = 0.35, "Panel display opacity (0-1)", 0.05..=1, step 0.05;
    panel_seat_clearance_mm: float = 0.5, "Panel seat clearance (mm) — inset beyond the land half-width so the edge sits on the ledge", 0..=3, step 0.1;
    panel_f1_clearance: bool = true, "F1 sandwich-screw clearance holes through the polycarb (a hole not touching a panel is a legal no-op)";
    enable_top_design: layer_enable = true, "Top Design — opaque full-trace face glued on the flush top", { tip: "3/4\"+ opaque plywood cut of the full 73-segment artwork, covering the holder + panel seams." };
    ["Full 73-segment artwork, opaque BIRCH cut on the flush top (v3: n-dependent, 114.3 at n=5) over panels_base + panels"]
    top_design_thickness_mm: float = TOP_DESIGN, "Thickness (mm) — 3/4\" default, tunable 3/4\"..1.5\" (19.05..38.1)", 19.049999999999997..=38.099999999999994, step 0.5;
    top_strip_width_in: float = 1.75, "Strip width (in) — floor; auto-raised to cover the panels_base strip", 0.25..=4, step 0.25;
    top_coverage_margin_in: float = 0.25, "Coverage margin over the panels_base strip (in) — overhang each side", 0..=2, step 0.125;
    top_border_strip: bool = true, "Perimeter border strip (v3.1) — cover the wall groove uniformly";
    top_clip_to_outline: bool = true, "Clip strips to sign outline";
    top_design_split: bool = true, "Split top on the GLOBAL seam (5x10 fit) — top_design_A/B";
    top_design_insert_pockets: bool = true, "Threaded-insert pockets (T7): blind Ø insert_od bores from the BACK face up, design face stays solid";
    ["Etched hole labels (T1) on the top-design BOTTOM face - mirrored so they read from below during glue-up"]
    td_hole_labels: bool = true, "Enable etched hole labels (T1 = the top-sandwich insert this piece receives)";
    td_hole_label_char_mm: float = 10.0, "Hole label glyph height (mm)", 4..=20, step 1;
    td_hole_label_depth_mm: float = 0.3, "Hole label etch depth (mm) - shallow, guarded < the top-design web", 0.1..=2, step 0.1;
    enable_latch_guides: layer_enable = true, "Latch Guides — side draw-latch position markers", { tip: "Marker-only positions where the side draw latches clamp the sandwich to the walls." };
    ["Side latch positions (markers only): strong latches clamp the polycarb + opaque top to the walls"]
    latch_count: int = 8, "Latch count", 2..=24, step 1;
}

parameters! {
    /// The build book: a PDF for the workshop. This crate builds the design and writes no PDF; `model` refuses the setting.
    pub struct BuildBook: "build_book", "Build Book", enabled true;

    ["Build Book — rebuild + extract data + compose the builder/CNC PDF"]
    build_book: bool = false, "Export build book PDF (the palette 📘 BOOK button forces this on)";
    force_rebuild: bool = false, "Force rebuild before book (ignore the params-hash cache)";
}
