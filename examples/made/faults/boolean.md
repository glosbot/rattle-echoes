# Join, cut, intersect: faults of the kernel

## Joining many round bars that meet in balls is very slow

- In: the frame of the design `climbing_dome`: 65 cylinders of radius 21 and 26 balls of radius 42 around the points where
  five or six of them meet, given to `join` in one call.
- Out: the right body, but only after about two minutes (136 s on 30 December 2026; five minutes before). It has 7.6 million
  triangles, because the balls are large and every triangle has to lie within 0.002 mm of them.
- Should be: seconds; no bar touches more than its two balls and the bars beside it.
- The design shows bars and balls as bodies of their own.
