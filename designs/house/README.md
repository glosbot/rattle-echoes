# house

A house with two bedrooms and two baths on one floor, 14 by 9.6 m, 119 m² with its walls. Every part is a solid of its own: studs,
trusses, floor boards, rows of shingles, stones, cabinets. All bodies come from `echoes_kernel`; nothing else is used.

The program `house` takes a folder and writes into it

- `house.glb`: every part with its look, its stage of the building work and its group, and the plan in the notes of the file,
- `house.step`: the same solids for another CAD program,
- `parts.txt`: how many parts, how many different shapes, their volumes, and which parts share space.

It ends with an error if two parts share more than a cubic millimetre. Parts that reach less than 0.003 mm into each other count as
touching.

| File | What is in it |
| --- | --- |
| `src/plan.rs` | all sizes: outline, walls with their openings, rooms |
| `src/kit.rs` | the list of parts, and the few kinds of bodies the parts are made of |
| `src/looks.rs` | the materials |
| `src/trades.rs` | the order of the work |
| `src/ground.rs`, `frame.rs`, `skin.rs`, `openings.rs`, `roof.rs`, `trusses.rs`, `rooms.rs`, `kitchen.rs`, `baths.rs`, `outside.rs` | the parts, trade by trade |
| `src/check.rs` | volumes and shared space |
| `src/file.rs` | the files |
| `src/make.rs` | the whole build, from the plan to the checks, with a line said after each trade |
| `film/story.js` | what comes when in the film of it |

The tests look at the plan, build all trades but the kitchen, the baths and the furniture, whose soft edges take minutes, and
read the notes that the film needs. The program itself checks all parts.

It is a design study for an animation, not a building permit: nobody has calculated its loads.
