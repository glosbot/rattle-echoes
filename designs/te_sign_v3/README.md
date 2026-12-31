# te_sign_v3: a large sign of plywood with light behind it

This page is the intent of the design, the source of truth: what the sign is meant to be, and why. The code follows it, and
tests compare the table of the settings and the numbers below with the code. All lengths are in millimetres unless a name
says something else.

The design was written in Python first and is taken over here with its settings, texts and oddities; both build the same
bodies. In the comments "the original" is that version. It is under the MIT licence, see `THIRD_PARTY_NOTICES`.

## What it is

The sign shows an iceberg, a drawing of 73 strokes within a silhouette of 32 corners. It is 1972.63 wide, 2509.52 high and
133.35 deep: 95 % of the sign that was measured (6'-9 3/4" by 8'-8"), so that each half fits on a sheet of 4 by 8 feet.
Every layer is cut on one seam into the halves A and B; A has the lowest corner on the left.

Z = 0 is the back of the back panel, and Z goes on towards the viewer. With five boards in the wall:

| Layer | Made of | From | To | Bodies |
|---|---|---|---|---|
| sign map | a drawing only | 0 | 0 | none |
| back panel | 3/4" plywood, carries the 74 lights | 0 | 19.05 | `BP_A`, `BP_B`, and four `back_brace_NN` behind it, to -19.05 |
| ribs, usually off | 2x2 lumber | 19.05 | 57.15 | one for each stroke that carries one |
| outer wall | five boards of 3/4" Baltic birch | 19.05 | 114.3 | `wall_L1_A` to `wall_L5_B` |
| panels base | 3/4" plywood | 95.25 | 114.3 | `panels_base_A`, `panels_base_B`, and six `pb_splice_NN` behind it |
| front panels | 1/4" polycarbonate | 107.95 | 114.3 | `panel_P1` to `panel_P11` |
| top design | 3/4" birch plywood, opaque | 114.3 | 133.35 | `top_design_A`, `top_design_B` |
| latch guides | marks, they are not made | 54.3 | 133.35 | `latch_guide_01` to `latch_guide_08` |

Those are 45 bodies. Every height follows from the number of boards in the wall, in `src/stack.rs` and nowhere else.

## What must hold

- **One flush plane.** Wall, panels base and panels all end at 114.3. The top design is glued on that plane, without a step.
- **The groove.** The uppermost board of the wall is only a lip, 17.6 wide. The step beside it is the groove, 20.5 wide and as
  deep as one board. The border of the panels base, 20 wide, lies in it with 0.5 of play.
- **The panels.** Along every strip and the border of the base goes a rebate, as deep as the panels are thick. Each panel is
  cut with the base and the wall themselves, so that it neither touches the high middle of a strip nor runs into the wall.
- **The top design hides everything.** Its strips are at least as wide as those of the base and the margin on both sides, and
  a strip along the outline covers the groove.
- **One seam.** `custom` goes over six nodes of the drawing that were chosen by hand. Plates behind the back panel and behind
  the base hold the halves together.
- **Screws that nobody sees**, 1/4"-20, each in a threaded insert 12.7 wide and long. Six top screws in each half hold the base
  and the top design together, from the back of the base. Four base screws in each half go from the back through the back
  panel and the boards into the border of the base. They keep 40 away from the seam, 15 from a light, 25.4 from a dowel and
  from each other; otherwise nothing is built.
- **Dowels** of 1/4", at most three for each piece of the wall, through all boards and into blind holes in the back panel.
- **Labels** beside the holes: `D1` dowel, `F1` and `T1` hole and insert of a top screw, `F2` and `T2` of a base screw. They
  are written in Arial. Without that font a build with labels stops and says so; `enable_hole_labels`, `pb_hole_labels`,
  `td_hole_labels` and, for the map, `enable_gt_annotations` and `enable_build_book` switch them off.
- **Nothing is made to fit in silence.** A setting that does not go together with the others stops the build with the numbers.

What was drawn by hand is in `data/te_sign_v3_ribs_panels.json`: the panels, the strokes that carry the base or a rib, the
seam, the boards of the wall and the lights.

## Settings

The table calls the panels base the holder, its strips the came, and the front panels polycarb.

### Generation

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `width_feet` | 6 | 0 | 30 | 1 | Overall sign width, whole feet (width = feet + inches). |
| `width_inches` | 5.6625 | 0 | 11.75 | 0.25 | Overall sign width, extra inches. The default is 1972.63 mm in all, 95 % of the measured 6'9.75". |
| `height_feet` | 8 | 0 | 30 | 1 | Overall sign height, whole feet. |
| `height_inches` | 2.8 | 0 | 11.75 | 0.25 | Overall sign height, extra inches. The default is 2509.52 mm in all, 95 % of the measured 8'8". |
| `seam_mode` | custom |  |  |  | The ONE global seam shared by back panel, holder, top design and wall: `custom` = the designer-chosen seam, `jagged` = automatic welded node path, `vertical` / `horizontal` = straight centre line. One of: custom, jagged, vertical, horizontal. |
| `enable_sign` | true |  |  |  | Build the 2D sign map (73 centerline segments, z = 0, no solids). |
| `enable_gt_annotations` | true |  |  |  | Sign map: draw the ground-truth dimensions and title block. |
| `enable_build_book` | false |  |  |  | Sign map: draw the page of the workshop, with the number and the length of each stroke. It is on until it is switched off, see below. |
| `enable_back_panel` | true |  |  |  | Build the back panel layer. |
| `back_panel_split` | true |  |  |  | Split the back panel into BP_A / BP_B on the global seam (so each half fits a sheet). |
| `back_brace_count` | 4 | 1 | 8 | 1 | Number of rear splice plates joining BP_A and BP_B. |
| `back_brace_width_mm` | 160 | 30 | 400 | 10 | Splice plate width along the seam. |
| `back_brace_thickness_mm` | 19.05 | 6 | 40 | 1 | Splice plate thickness (extends behind z = 0). |
| `back_brace_span_mm` | 400 | 60 | 2500 | 50 | Splice plate length across the seam. |
| `back_brace_inset_mm` | 40 | 0 | 150 | 5 | Splice plate inset from the silhouette edge. |
| `enable_led_dips` | true |  |  |  | Cut a shallow placement dip at every LED position on the LED-mount face. |
| `led_dip_diameter_mm` | 6.35 | 2 | 12 | 0.5 | LED dip diameter. |
| `led_dip_depth_mm` | 1.5 | 0.5 | 10 | 0.5 | LED dip depth. |
| `enable_dowel_pockets` | true |  |  |  | Cut the blind 1/4" dowel registration pockets in the back panel's top face (at most 3 per cut piece). |
| `enable_screw_holes` | true |  |  |  | Cut the base-screw (F2) through holes and their rear head counterbores. |
| `screw_head_cb_dia_mm` | 14 | 8 | 24 | 0.5 | Screw-head counterbore diameter (rear face). |
| `enable_panel_led_engrave` | true |  |  |  | Engrave the panel borders and the LED path as a thin visual assembly aid. |
| `engrave_width_mm` | 0.6 | 0.3 | 2 | 0.1 | Engrave line width. |
| `engrave_depth_mm` | 0.3 | 0.1 | 2 | 0.1 | Engrave depth. |
| `enable_hole_labels` | true |  |  |  | Etch a type tag (D1 / F2) beside every dowel and base-screw hole on the LED-mount face. |
| `hole_label_char_mm` | 10 | 4 | 20 | 1 | Hole-label glyph height. |
| `hole_label_depth_mm` | 0.3 | 0.1 | 2 | 0.1 | Hole-label etch depth. |
| `enable_ribs` | false |  |  |  | Build the optional 2x2 stiffening ribs on the back panel (off: the holder replaces their role). |
| `use_rib_json` | true |  |  |  | Take the strokes with a rib from the plan; off: some by lot. |
| `rib_count` | 8 | 1 | 30 | 1 | Rib count in random mode. |
| `rib_seed` | 42 | 1 | 99999 | 1 | Random seed in random mode. |
| `enable_outer_wall` | true |  |  |  | Build the layered outer wall. |
| `wall_layer_count` | 5 | 1 | 6 | 1 | Wall layer count n; the wall is n layers of 19.05 mm, so the wall top / flush plane is z = 19.05 + 19.05 n. |
| `wall_groove_width_mm` | 20.5 | 4 | 36 | 0.5 | Width of the emergent groove the holder border seats in; the build overrides it with `pb_border_width_mm + pb_fit_clearance_mm` when the holder is enabled. Lip = 38.1 - this, and must stay > 0. |
| `wall_boss_width_mm` | 0 | 0 | 40 | 0.5 | No effect: the original never builds such a disc. |
| `enable_panels_base` | true |  |  |  | Build the panels_base holder. |
| `pb_strip_width_in` | 1.5 | 0.5 | 4 | 0.25 | Holder came strip width (full width per segment). |
| `pb_border_width_mm` | 20 | 6 | 34 | 0.5 | Holder border-ring width; border + fit clearance must stay under the 38.1 mm wall thickness so an outer lip remains. |
| `pb_fit_clearance_mm` | 0.5 | 0 | 3 | 0.1 | Fit clearance between the border ring and the groove (groove width = border + this). |
| `pb_rebate_width_in` | 0.1875 | 0.125 | 1.5 | 0.125 | Rebate ledge width per side (3/16" default). |
| `pb_poly_thickness_mm` | 6.35 | 3 | 15 | 0.5 | Polycarb thickness; the rebate depth equals it and must stay below the holder thickness. |
| `pb_clearance_mm` | 0.5 | 0 | 3 | 0.1 | No effect on what is built. |
| `panels_base_split` | true |  |  |  | Split the holder into panels_base_A / _B on the global seam. |
| `pb_splice_span_mm` | 300 | 60 | 800 | 20 | Underside splice plate span across the seam. |
| `pb_splice_thickness_mm` | 19.05 | 6 | 40 | 1 | Underside splice plate thickness (below the holder). |
| `pb_base_insert_pockets` | true |  |  |  | Cut the Tier-2 (F2) insert pockets in the holder border (base-to-wall fastening). |
| `pb_hole_labels` | true |  |  |  | Etch F1 / T2 tags on the holder's bottom face (mirrored, readable from below). |
| `pb_hole_label_char_mm` | 10 | 4 | 20 | 1 | Holder hole-label glyph height. |
| `pb_hole_label_depth_mm` | 0.3 | 0.1 | 2 | 0.1 | Holder hole-label etch depth (guarded below the web over the F1 counterbores). |
| `enable_front_panel` | true |  |  |  | Build the polycarb front panels (11 cut pieces). |
| `front_panel_thickness_mm` | 19.05 | 1 | 25.4 | 0.5 | Thickness of the legacy v2 solid-sheet fallback only; the panelized build uses `pb_poly_thickness_mm`. |
| `panel_opacity` | 0.35 | 0.05 | 1 | 0.05 | How opaque the panels are shown (view only). |
| `panel_seat_clearance_mm` | 0.5 | 0 | 3 | 0.1 | Panel inset beyond the land half-width so the edge sits on the ledge. |
| `panel_f1_clearance` | true |  |  |  | Cut F1 shank clearance holes through the polycarb (a hole that touches no panel is a legal no-op). |
| `enable_top_design` | true |  |  |  | Build the opaque top design layer. |
| `top_design_thickness_mm` | 19.05 | 19.05 | 38.1 | 0.5 | Top design thickness; 3/4" to 1.5" (19.05 to 38.1 mm). |
| `top_strip_width_in` | 1.75 | 0.25 | 4 | 0.25 | Top strip width (floor; automatically raised to cover the holder strip). |
| `top_coverage_margin_in` | 0.25 | 0 | 2 | 0.125 | Overhang of the top strokes beyond the holder strip, each side. |
| `top_border_strip` | true |  |  |  | Add the perimeter border strip so the top covers the wall groove uniformly. |
| `top_clip_to_outline` | true |  |  |  | Clip the strokes to the sign outline. |
| `top_design_split` | true |  |  |  | Split the top design into top_design_A / _B on the global seam. |
| `top_design_insert_pockets` | true |  |  |  | Cut the blind T1 insert pockets from the back face (the design face stays solid). |
| `td_hole_labels` | true |  |  |  | Etch T1 tags on the top design's bottom face (mirrored). |
| `td_hole_label_char_mm` | 10 | 4 | 20 | 1 | Top-design hole-label glyph height. |
| `td_hole_label_depth_mm` | 0.3 | 0.1 | 2 | 0.1 | Top-design hole-label etch depth (guarded below the web). |
| `enable_latch_guides` | true |  |  |  | Build the side-latch position markers. |
| `latch_count` | 8 | 2 | 24 | 1 | Number of latch markers, evenly spaced by arc length around the perimeter. |

### Live pose

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `pose_only` | false |  |  |  | Move the layers of the sign that is there and build nothing (view only). |
| `pose_preset` | Assembled |  |  |  | Pose preset (view only): Assembled, Exploded, Fanned or Isolate layer. One of: Assembled, Exploded, Fanned, Isolate layer. |
| `pose_gap_in` | 8 | 0 | 24 | 1 | Gap between layers for the Exploded / Fanned / Isolate presets (in). |
| `isolate_layer` | top_design |  |  |  | Layer shown by the Isolate preset. One of: back_panel, ribs, outer_wall, panels_base, front_panel, top_design, latch_guides. |
| `pose_dz_back_panel` | 0 | -24 | 24 | 0.5 | Manual z nudge of the back panel (in), added to the preset. |
| `pose_dz_ribs` | 0 | -24 | 24 | 0.5 | Manual z nudge of the ribs (in). |
| `pose_dz_outer_wall` | 0 | -24 | 24 | 0.5 | Manual z nudge of the outer wall (in). |
| `pose_dz_panels_base` | 0 | -24 | 24 | 0.5 | Manual z nudge of the holder (in). |
| `pose_dz_front_panel` | 0 | -24 | 24 | 0.5 | Manual z nudge of the polycarb panels (in). |
| `pose_dz_top_design` | 0 | -24 | 24 | 0.5 | Manual z nudge of the top design (in). |
| `pose_dz_latch_guides` | 0 | -24 | 24 | 0.5 | Manual z nudge of the latch markers (in). |

### Build-book

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `build_book` | false |  |  |  | Refused with an error: the build book is not written here. |
| `force_rebuild` | false |  |  |  | No effect without the build book. |

## What is not here

The original also makes a build book as a PDF, files for the CNC mill, a cost estimate, and has a page on which the panels are
drawn. This crate has the model only.

A finished sign carries a mark, the attributes `build_params_hash` and `built_meta`. The original names their group
otherwise; everything else in them is the same but for one thing: it also writes the bodies as Python prints an object, with
its place in the memory, which is another one in every run.

## Faults of the original

They are kept, so that both build the same. A comment stands where each one is.

**A build stops**

- Only the seam `custom` leaves room for the screws. With `jagged`, `vertical` or `horizontal` the check of the screws stops
  every sign with a back panel, a panels base or a top design.
- A back panel, panels base or top design in one piece (`..._split` off) is built, and then the model stops, because it
  looks for the names of the halves.

**The parts do not fit**

- The back panel always has its dowel holes where they belong for a groove of 20.5. The wall has them where they belong for
  its real groove. With another `pb_border_width_mm` or `pb_fit_clearance_mm` they do not lie over each other.
- The panels always have the holes for the top screws where they belong for the seam `custom`.
- Panels, their borders on the back panel and the lights have the size of the plan and do not grow with the sign.
- Without a panels base the top design, and with it the front of the marks for the latches, lies where it belongs on a wall
  of five boards, however many there are.
- `screw_head_cb_dia_mm` only changes the recess of the base screws. The one of the top screws stays 14, but is checked with
  this number.

**Drawn wrongly**

- The page of the workshop is drawn although the default of `enable_build_book` is off: the part "Build Book" has a switch
  of the same name, and that one is on.
- The arrow in the middle of a string of lights stands behind the end of its last line, if no line is as long as half of the
  string.
- Labels on the underside are called mirrored and are not.
- Panel P5 crosses itself in the plan. It is untangled without a word, and then runs into P6 by 65 mm³.
- Some labels of the settings speak of an older sign: a wall of 2x6, sheets of 5 by 10 feet, a flush plane at 158.75.

## Checked

`tests/te_sign_v3.rs` builds the sign and compares names, heights, size, lights and the corners of the panels with the numbers
of this page and with the corners in `tests/te_sign_v3_panels_asbuilt.json`, which were read from the original's model. It also
counts the bodies that run into each other: 59 pairs. They are marks for latches, plates behind a seam, P5 with P6, and the
two halves of the wall in its lower four layers, which share a film of at most 0.00004 mm along their seam.
The tests need no font: they switch the labels off, but for one that expects the build to stop without Arial.

    cargo test -p te_sign_v3
