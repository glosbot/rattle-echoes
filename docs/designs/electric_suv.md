# electric_suv

An electric adventure SUV with five seats and two drive units: 4,930 mm long, 2,002 mm wide without its mirrors, 1,818 mm high. Every cell, winding, gear, spring, pad, panel and lamp is a solid of its own: 3,388 parts of 1,153 shapes.

<img src="../pictures/electric_suv-apart.webp" width="800" alt="The electric SUV pulled apart: body panels, glass, seats, body frame, battery with its cells, drive units and wheels">

[The film](../electric_suv.mp4), one minute: the car is drawn, then every trade puts its parts in place, from the battery to the lamps.

```
cargo run --release -p electric_suv -- out/electric_suv       # electric_suv.glb, electric_suv.step, parts.txt. About 20 minutes and 4 GB of memory
```

Or without a command: start [the page](../../app/README.md) and choose the car under *Examples*. A slider there takes it apart down to its battery and builds it up again.

It uses the kernel alone. It has no settings; the sizes that several parts need stand in [one file](../../designs/electric_suv/src/plan.rs), and the outer form in [another](../../designs/electric_suv/src/form.rs): what lies under the skin is measured from it.

## Make the film

```
python3 tools/film/page.py out/electric_suv/electric_suv.glb designs/electric_suv/film/story.js out/electric_suv/film.html
node tools/film/video.mjs out/electric_suv/film.html out/electric_suv/film.mp4
```

[What they need, and how to film a design of your own](../../tools/film/README.md).

<img src="../pictures/electric_suv.webp" width="800" alt="The electric SUV from the front: dark green, a line of light across its nose, three square lamps on each side">

## What was compared

| With | What |
| --- | --- |
| itself | all pairs of parts that are near each other: none of them shares more than a cubic millimetre |
| the plan | length, width and height of the finished car, and the sizes that the film names |
| the outer form | inside a panel no step above 0.01 mm and no kink above 0.1°, from one panel to the next none above 0.3°; the seams are 4 mm wide, 5 mm at the most, but for the one above the front wings, in which the light runs out |
| its own movement | the front wheels turned to both stops, all wheels moved 45 mm up and 70 mm down: nothing is touched. Springs, dampers and boots, which change their shape, are left out |
| what holds it | every part hangs on others, each striker reaches into its latch, and both mirrors show the driver the road behind |
| the glass of the doors | lowered to nine heights, it touches neither frame, seals, window lifter nor lining |
| OpenCascade 7.8.1 | the STEP file: 3,388 solids, none invalid |

It is a study for an animation, not a vehicle that anybody may drive. Nobody has calculated its loads, its drive or its battery, and nobody has checked it for safety or for the road.

[Its page](../../designs/electric_suv/README.md) says which file has what. [The code](../../designs/electric_suv/src/lib.rs)
