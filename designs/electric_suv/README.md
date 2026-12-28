# electric_suv

An electric adventure SUV with five seats and two drive units: 4,930 mm long, 2,002 mm wide without its mirrors and 2,189 mm with
them, 1,818 mm high at the middle of its glass roof, with 3,060 mm between its axles. Every part is a solid of its own: 936 battery cells,
windings, gears, arms, air springs, brake pads, tyres with their tread, seats, window lifters, panels, lamps. All bodies come from
`echoes_kernel`; nothing else is used.

It is an own design and a study for an animation, not a vehicle that anybody may drive. Nobody has calculated its loads, its
drive or its battery, and nobody has checked it for safety or for the road.

The program `electric_suv` takes a folder and writes into it

- `electric_suv.glb`: every part with its look, its stage of the assembly and its group,
- `electric_suv.step`: the same solids for another CAD program,
- `parts.txt`: how many parts, how many different shapes, their volumes, the size of the car, which parts share space, and every
  note about a shape that STEP cannot hold as it is.

It ends with an error when one of its checks finds a fault. What they do, and what they do not see:

| Check | What it does | Limit | What it leaves out |
| --- | --- | --- | --- |
| shared space | makes the common solid of all pairs that no plane keeps apart | 1 mm³ for a pair | overlaps up to that size; equal pairs are made once |
| one piece | counts the closed pieces of each part | 1 | |
| crumbs | adds up what a cut leaves behind beside a part and throws away | 1 % of the part | it is gone without a line in `parts.txt` |
| held | joins all parts near each other to one net | 0.6 mm | distances are taken on the triangles, and a part that only comes near counts as held; whether a joint carries is not asked |
| STEP file | reads each note of the kernel about a shape | an edge 0.005 mm beside its face or its corner | a face without a place for its seam is allowed and listed; other programs can read it differently. Every other note is a fault, also an unknown one |
| preview with `check` | the first two for the trades that were named | the same | the STEP file: it says `STEP: NOT RUN` |

The 0.005 mm are half of what is usual between the surfaces of a car body, and the file states the accuracy of each solid.

Words behind the folder build only the trades with that word in their name, for instance `electric_suv out battery drive`;
`src/trades.rs` lists them. This preview writes a scene for each trade. Four more words belong to it:

- `check` builds the named trades as one car and looks for shared space among them,
- `held` builds them as one car, too, names what hangs on nothing and ends with an error then: parts that come within 0.6 mm of each
  other count as joined,
- `surfaces` measures the outside: direction and bend across every edge of the panels, and the width of their seams,
- `fine` writes scenes with finer triangles, for pictures of reflections.

A word that fits no trade is an error, and a trade that fails writes no file. The whole car takes about twenty minutes.

| File | What is in it |
| --- | --- |
| `src/plan.rs` | all sizes that several parts need, in millimetres: x from the front axle to the rear, y to the right, z up from the ground |
| `src/kit.rs` | the list of parts, with name, look, stage and group, and the short ways to add one |
| `src/drawing.rs` | outlines in a plane |
| `src/solids.rs` | the few kinds of bodies the parts are made of |
| `src/looks.rs` | the materials |
| `src/form.rs` | the smooth outer form; what lies under the skin is measured from it, too |
| `src/seam.rs` | the lines on it where one panel ends and the next begins |
| `src/skin.rs` | how a sheet or a panel is made from the form |
| `src/lift.rs` | the way of a door glass down into its door |
| `src/surfaces.rs` | how smooth the finished panels are, and how wide their seams |
| `src/fairness.rs` | how calm each painted panel runs: its bend along level and upright cuts |
| `src/trades.rs` | the order of the work |
| `src/make.rs` | the whole way from the plan to the files, for the program and for others |
| `src/battery.rs`, `drive.rs`, `chassis.rs`, `knuckle.rs`, `wheels.rs`, `systems.rs`, `shell.rs`, `pillars.rs`, `boots.rs`, `cabin.rs`, `seats.rs`, `doors.rs`, `panels.rs`, `top.rs`, `ends.rs`, `plates.rs`, `trim.rs`, `ground.rs` | the parts, trade by trade |
| `src/check.rs` | volumes and shared space |
| `src/held.rs` | whether every part is held by others |
| `src/file.rs` | the files |
| `film/story.js` | what comes when in the film of it |

The piece of ground under the car is a part, too, so the program counts 3,388 parts and the car has 3,387.

`tests/suv.rs` looks at the plan, checks all trades that build in seconds, and compares every size in the film with the plan. Some
of its tests are asked for with `--ignored`, because they take minutes: they build and check the whole car, compare the length, the
width and the height of the finished parts with the plan, look for every part that the film names, whether all parts hang
together, whether both mirrors show the driver the road beside and behind the car and nothing stands in the way of that light,
whether each striker reaches into its latch, whether each place has one buckle, and whether each screw of the skid plates has
something to go into. `tests/motion.rs` turns the front wheels to both stops and moves all wheels up and down: nothing may be
touched, and 15 mm have to stay free between the tyre and the wheel house. Turned and pressed up at once, the tyre comes nearer,
but touches nothing. What bends or gets longer there is left out: springs, dampers, anti-roll bars, rubber boots. `tests/surfaces.rs`
measures the outside; it also builds two pieces with the formulas of before, which the check of the calm run has to refuse.
`tests/glass.rs` lowers the glass of both doors: closed, drawn in and at seven heights down to the end it may touch neither the
frames, the drive, the sheets nor the lining. `tests/check.rs` gives the check plates that touch, plates that overlap by 0.0002
mm, a part of two pieces, a pair on the left side, an open body and round cushions, and compares what it finds with what is there.
`tests/skin.rs` looks whether a skin that cannot be made says why, `tests/held.rs` whether a plate that stands 0.01 mm too far off
is named, and `tests/trades.rs` whether a trade that fails says so with its name.

Later, and not done yet:

- exact keys for pairs of parts that stand to each other in the same way more than once,
- distances from the exact surfaces instead of the triangles,
- names for the groups of the film that stay the same when a trade is added,
- a drawing that explains how a panel is made,
- a test that opens the doors, the bonnet and the tailgate: their hinges are plain blocks without an axis so far.
