# house

A house with two bedrooms and two baths, 14 by 9.6 m, from the footings to the shingles. Every stud, board, tile, pipe and stone is a solid of its own: 5,962 parts of 1,969 shapes.

<img src="../pictures/house-apart.webp" width="800" alt="The house pulled apart by trade: footings, pipes, slab, walls, ceiling, trusses, roof boards, membrane and shingles float above each other, each with its number of parts">

[The film](../house.mp4), one minute: the plan is drawn, the walls rise from it, every trade puts its parts in place.

```
cargo run --release -p house -- out/house       # house.glb, house.step, parts.txt. It takes some minutes
```

Or without a command: start [the page](../../app/README.md) and choose the house under *Examples*. A slider there takes it down to its footing and builds it up again.

It uses the kernel alone. Unlike the other designs it has no settings; its sizes stand in [one file](../../designs/house/src/plan.rs).

## Make the film

```
python3 tools/film/page.py out/house/house.glb designs/house/film/story.js out/house/film.html
node tools/film/video.mjs out/house/film.html out/house/film.mp4
```

The first line writes one page that plays the film in a browser and lets you turn the house. The second makes the video. [What they need, and how to film a design of your own](../../tools/film/README.md).

<img src="../pictures/house-dusk.webp" width="800" alt="The finished house at dusk with lights in its windows: lap siding, a cedar gable, a stone foot and chimney, a porch">

## What was compared

| With | What |
| --- | --- |
| numbers worked out by hand | the area of the plan, and the rooms and walls that fill it; the 22 openings inside of their walls |
| itself | 11,067 pairs of parts that are near each other: none of them shares more than a cubic millimetre |
| OpenCascade 7.8.1 | the STEP file: 5,962 solids, all valid, 340.867 m³. The kernel says 340.868 m³ |

It is a study for an animation, not a building permit: nobody has calculated its loads or compared it with a building code.

[Its page](../../designs/house/README.md) says which file has what. [The code](../../designs/house/src/lib.rs)
