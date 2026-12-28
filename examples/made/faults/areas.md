# Faults found with `areas`

## STEP: a wall behind a piece of an ellipse that crosses the angle 0 of its ellipse is not valid

Smallest input: the area between a piece of an ellipse and its chord, pushed up by 2 mm, written with `io::step`.

```
Curve::Ellipse { frame: Frame::WORLD, major: 20.0, minor: 15.0 }, from -1.0 to 1.0, and the line back to its start
```

- The body of the kernel is right: 327.21077 mm3, the area of the segment times 2 mm.
- OpenCascade 7.8.1 reads the STEP file as a solid that is not valid, with -929.43 mm3. One of the two faces of the wall
  (it lies on a closed spline surface that both share and is cut at its seam) covers the wrong part: 188.09 mm2.
- From 1.0 to 3.0, or from 0.0 to 2.0, the same body is EQUAL: the piece does not cross the seam. As a hole in a plate it
  is the same.

`areas_pump_gasket` had two round chambers that cross each other; on the slanted face each is a piece of an ellipse of more
than half a turn. It now has one oval chamber, whose pieces end at the seam.
