# Pipe

No wrong result was found. One thing is slow.

## A hollow round pipe along a path with many bends takes long

Input: `pipe` with a round section of 24 mm and a wall of 2.5 mm, corners cut, along one path in space of straight
pieces joined by quarter circles of 13 to 54 mm radius (a heating coil of 4 to 6 runs, about 3 to 4 m long).
Came out: a right body, but it took about 12 to 20 s to make, on a busy computer. The same path with a full section
took about 7 s less. Expected: a few seconds, as the parts are only cylinders and pieces of tori.
In the design `pipe_tank` the coil is therefore a full bar and only its two ends are hollow tube.
