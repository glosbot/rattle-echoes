# Seen with `area_offset`

## The judge: OpenCascade measures a flat face bounded by two long splines differently from the kernel

Not a fault of the kernel as far as it was checked. Input: the coast of `area_offset_island` as it was first drawn, with
a round hole, pushed up by 5 mm.

```
south  Spline::through (-98,4) (-66,-48) (-22,-16) (14,-14) (62,-50) (98,-4), leaving (0,-1), arriving (0,1)
north  Spline::through (98,-4) (72,42) (28,30) (0,13) (-34,46) (-76,42) (-98,4), leaving (0,1), arriving (0,-1)
hole   circle around (-54,0), radius 11
```

| What | Kernel | OpenCascade, from the STEP file |
| --- | --- | --- |
| volume of the solid, mm3 | 62816.395997 | 62793.504 (valid solid) |
| area of the solid, mm2 | 28199.735707 | 28172.265 |
| area of one flat face, mm2 | 12563.279199 | 12549.5437 with a tolerance of 1e-4, 1e-6 or 1e-9; 12563.5689 without one |

A second way, Green's theorem along both splines with Simpson's rule less the disc, gives 12563.279199 mm2: the kernel's
number. OpenCascade gives two different areas for one face, so its measuring is taken to be the cause.

The island now has the same kind of coast as four shorter splines, and OpenCascade says EQUAL.
