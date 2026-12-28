# coil

No body came out wrong. Two things are slow, and one measurement of OpenCascade is off.

## Springs of round wire are slow to measure

- Smallest input: `compression(shapes, &Spring { axis: Frame::WORLD, wire: 4.0, diameter: 40.0, left: false }, 3.0, 80.0, SpringEnd::Open, false)`, then `measure`.
- What came out: the right volume, but the body has 0.4 to 1.1 million triangles, depending on the ends; `measure` takes 11 to 29 s and `examine` about as long.
- What should have: a second or so. Square and triangular wire and flat spirals take less than 1 s.
- Way round: the designs have small springs (wire of 0.5 to 1.2 mm, 4 to 12 mm across), which are made in 4 to 6 s.

## `judge.py` says NEAR for the flat spirals of `coil_clock`

- The kernel and Pappus agree to seven digits: 603.185789 mm³ for the mainspring.
- The STEP file is right. The two long walls have 968.595 and 1043.895 mm² by the closed formula; OpenCascade measures 968.595 and 1043.895 with its plain `SurfaceProperties(face, props)`, but 968.511 and 1043.805 with the tolerance of 1e-7 that `judge.py` gives it. That way of measuring loses about 0.01 % on long narrow spiral walls, and 0.3 % on the flat sides.
- It is also slow there: several minutes for this one file.
- Checked on the second computer, solid by solid: the eight solids without a spiral with OpenCascade's plain integral, the two springs with its triangles, made finer from 0.004 to 0.00025 mm and carried on to 0. That gives 603.18576 mm³ and 2318.88352 mm² for the mainspring (kernel 603.185789 and 2318.883506), 87.65044 mm³ and 702.68962 mm² for the hairspring (kernel 87.650434 and 702.689629), and 19480.09665 mm³ for the whole clock (kernel 19480.09667).
