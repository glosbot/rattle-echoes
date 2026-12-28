# Faults found with `medial_axis`

## Refused: "the two sides of the middle line of an area do not agree"

Smallest input: the area that two equal discs cover together, given to `sketch::medial_axis`.

```
area2d::join of two whole circles: radius 20 around (0, 0) and radius 20 around (30, 0); one area of 2 pieces
```

- Expected: its middle line. Came: refused with these words.
- The same two discs with radius 20 and 14 give one line. Three discs, radius 20 around (0, 0) and radius 14 around (30, 0)
  and (5, 28), are refused too.

It happens to outlines of splines as well. An oak leaf of two splines through these points (the right half; the left half
is its mirror image and runs back) is refused, and the same leaf with its bays less deep is not:

```
(0,-86) (6,-70) (18,-56) (42,-50) (40,-36) (18,-27) (52,-18) (62,-2) (50,8) (20,14) (49,30) (48,46) (30,48) (14,56) (24,72) (0,88)
```

With a grid of 5 depths of the two lower bays by 5 widths, 14 of the 25 mirrored leaves were refused.

The leaf design `medial_axis_maple_leaf` therefore has straight sides.
