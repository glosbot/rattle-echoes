# icefinder_v0: a round pendant with lights and a drawer

This page is the intent of the design, the source of truth: what the pendant is meant to be, and why. The code follows it,
and tests compare the table of the settings and the numbers below with the code. All lengths are in millimetres.

The design was written in Python first and is taken over here with its settings, texts and oddities; both build the same
parts. In the comments "the original" is that version. The design, the numbers in `data/contract` and the parts in
`data/base_parts` are under the MIT licence, see `THIRD_PARTY_NOTICES`.

**Nothing of it has been printed, measured or tested.** It is a model to look at and to check. `[D]` marks what was decided
for this design, `[BASE]` what comes from the base, `[SUP]` what a supplier's drawing says, `[EST]` an estimate.

## What it is

A pendant to wear: a round black case 77 across, a deep blue Face with a relief of an iceberg, and behind it a ring of lights
and 18 lights in the middle. In the case are two boards, one above the other, a flat battery, antennas for Wi-Fi and for
satellites, a push button, a slide switch and a USB-C socket. A small drawer slides out at the edge.

It starts from an older pendant with wired lights and buttons, the base. Ten printed parts of the base lie in
`data/base_parts` as STEP files, each with its hash in `data/contract/base_import.json`. A part with another hash is
refused.

The axis of the pendant is Z, and the Face is at the top. Angles are seen from the front: 0° points to 3 o'clock, 90° up to
the bail.

| Part | Made of | From | To | Where it comes from |
|---|---|---|---|---|
| `IF0 01 Holder Shell` | black PETG | -4.1 | 17.08 | the base, with windows for the two switches and an opening for the plug |
| `IF0 02 Face` | deep blue resin | 13.4 | 17.4 | the base, without its raised letters unless `face_text` is on |
| `IF0 03 Back Lid` | black PETG | -5.7 | 7.53 | the base, with a place for the battery, three posts for the boards, and a block behind each switch |
| `IF0 09 Drawer Body` | black PETG | -3.9 | 5.9 | the base |
| `IF0 13 Drawer Bolt A` | black PETG | -6.1 | -1.3 | the base; `include_bolt_b` adds the other bolt |
| `IF0 15 Mask Plate` | black PETG | 12.2 | 13.2 | new |
| `IF0 16 Diffuser` | clear PETG | 11.6 | 13.2 | new |

The other 26 bodies stand for what is bought: battery, foam tape, coil, spring, screws, inserts, antennas and cables. Their
names begin with `MOCK_`, and they are never printed. The two boards themselves are not here, only their screws.

## What must hold

- **The outside of the base stays.** Only the raised field around its button goes.
- **One solid piece each.** Every change of the Lid and of the shell has to add or take away something; one that misses its
  part stops the build with its name.
- **Two boards.** Their undersides are at 2.33 and 7.93, with 4.00 between the lower board and the upper one. Three screws
  M2.5 × 10 go through both into brass inserts in the Lid.
- **Buttons push against plastic.** Behind the button (194.5°) and the slide switch (265.6°) stands a post of the Lid, and
  under the USB socket (150°) a shelf, so that no finger and no plug pulls at the solder.
- **Light only where it belongs.** The clear diffuser is thicker at the ring and at the iceberg and rises there into the
  openings of the black mask. A web of 0.6 carries it, and three shoulders 12 wide are screwed to the shell from behind.
- **The numbers fit together.** The sizes of the enclosure for two boards are in `data/contract/cad_plan_v03.json`. It names
  the agreement between boards and enclosure from which it was computed, by its hash, and carries 67 checks that were made
  then. With another hash or a check that failed nothing is built.

## Three ways to build it

- `contract03`, the usual one, is what stands above.
- `s01_deltas` with `contract03` off is the arrangement before it: one board shaped like a D beside the drawer, on three
  posts. Its plan is worked out here, with the places of 66 small parts, and checked 44 times before anything is built, in
  every one of the three ways. The settings under "Plan" and "Derived" belong to it.
- With both off it is the base without the bed of its controller.

The older two keep the parts that carried the wired lights: `IF0 04 LED Sleeve`, `IF0 06 Centre LED Bridge`,
`IF0 07 Face Seat 3` and `IF0 08 Seat Diffuser 3`.

## Settings

### Plan

Numbers of the arrangement with one board. Every build checks them; they shape parts only with `s01_deltas`.

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `mode_boss_face_R` | 39.5 | 38.9 | 40.5 | 0.05 | MODE boss face R (boss height = R - 38.50), mm |
| `mode_boss_w` | 7 | 5.5 | 9.5 | 0.1 | MODE boss width (D), mm |
| `mode_backstop_gap` | 0.05 | 0 | 0.1 | 0.01 | MODE backstop gap to the housing, mm |
| `mode_holddown_gap` | 0.05 | 0 | 0.3 | 0.01 | MODE hold-down gap (sets the Lid recess depth), mm |
| `boss_od` | 5.8 | 5.8 | 8 | 0.1 | insert boss d, mm |
| `tongue_upper_r_in` | 33.43 | 33.43 | 33.8 | 0.01 | USB tongue upper block inner face R, mm |
| `deck_d0` | -24.8 | -25.75 | -23 | 0.05 | wire deck d start, mm |
| `deck_d1` | -21.65 | -23 | -20.55 | 0.05 | wire deck d end, mm |
| `edge_clear` | 0.3 | 0.2 | 0.6 | 0.05 | board edge to plastic, mm |

### Derived

What that plan gives with its usual numbers. Shown, not chosen: another value is refused.

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `mode_proud` | 1.5 |  |  |  | MODE stem tip proud of the boss, mm |
| `mode_slot_w` | 4.1 |  |  |  | MODE U-slot width, mm |
| `mode_crown_z` | 0.38 |  |  |  | MODE U-slot crown Z, mm |
| `mode_recess_depth` | 1.02 |  |  |  | Lid recess depth, mm |
| `mode_pocket_R1` | 35.65 |  |  |  | shell pocket outer R, mm |
| `insert_hole_d` | 3.2 |  |  |  | insert hole d, mm |
| `insert_hole_z0` | -1.67 |  |  |  | insert hole bottom Z (depth 4.0 from Z 2.33), mm |
| `deck_z0` | 3.5 |  |  |  | wire deck bottom Z, mm |
| `deck_z1` | 4.2 |  |  |  | wire deck top Z, mm |

### Front support

The frame of the diffuser. Shown, not chosen: another value is refused.

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `support_rim_thickness` | 1 |  |  |  | Structural perimeter rim thickness, mm |
| `support_shoulder_width` | 12 |  |  |  | Three mounting shoulders width, mm |
| `support_shoulder_thickness` | 1.6 |  |  |  | Screw clamp pad thickness, mm |
| `support_insert_od` | 3.2 |  |  |  | Review envelope: M2 brass insert OD, mm |

### Build

How it is built, and what of it.

| key | default | from | to | step | meaning |
|---|---|---|---|---|---|
| `mode_boss_chamfer_deg` | 45 | 45 | 60 | 1 | MODE boss +Z chamfer (base style), deg |
| `mode_boss_round` | 0.8 | 0 | 1.5 | 0.1 | MODE boss face edge round (base style), mm |
| `mode_slot_leadin` | 0.4 | 0 | 0.8 | 0.05 | U-slot 45-deg lead-in at the boss face, mm |
| `removal_margin` | 0.3 | 0.1 | 0.6 | 0.05 | removal / fill tool margin past the base feature, mm |
| `fuse_depth` | 0.2 | 0.05 | 0.5 | 0.05 | joins overlap into existing material, mm |
| `interference_tol_mm3` | 0.001 | 0 | 0.01 | 0.001 | interference volume threshold, mm3 |
| `drawer_step` | 2 | 0.5 | 5 | 0.5 | drawer sweep pose step, mm |
| `insertion_step` | 0.5 | 0.25 | 2 | 0.25 | chassis insertion pose step, mm |
| `insertion_depth` | 12 | 8 | 30 | 0.5 | chassis insertion start below home, mm |
| `include_bolt_b` | false |  |  |  | place the optional bolt B (alternative) as well |
| `face_text` | false |  |  |  | Face lettering (raised text around the iceberg) |
| `include_mocks` | true |  |  |  | build the MOCK bodies |
| `s01_deltas` | false |  |  |  | apply the superseded section 0.1 option-A Lid / shell deltas + their mocks |
| `contract03` | true |  |  |  | build the contract-0.3 two-board delta set (00_contract/cad_plan_v03.json) |
| `diffuser_t` | 1 | 0.6 | 1.2 | 0.1 | IF0 16 Diffuser optical thickness (ring + iceberg bosses), mm |

## What is still open

- How the two boards are held together before they are in the case, and how they are held to the Lid.
- The edge of the upper board needs a support from the Lid.
- The button stands out by 0.70, and by 0.30 when it is pressed. 1.0 was wanted.
- With the upper board at its lowest place, which its tolerances allow, it runs into the cable of the satellite antenna by
  2.31 mm³. This was measured with the boards, which are not here.
- Heights of bought parts come from data sheets or are estimates.

## What is not here

The original has more in files of its own: the mocks of the two boards, the views that show one area, the program that
computes the plan for two boards, and the checks of the finished design, which move the drawer, put the inside into the
shell and press the button. Only those checks use `drawer_step`, `insertion_step` and `insertion_depth`.
