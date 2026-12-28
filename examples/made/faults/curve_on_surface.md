# Curves on a face: what was noticed

Nothing came out wrong. One thing costs time:

- **A pipe along a loosely drawn curve has three times as many triangles.** `Surface::drawn` with a large limit gives a
  curve whose bend jumps at its knots, and the pipe divides itself again and again at each jump.
  Smallest input: a ring with the radii 16 and 5, the line from (0, 0) to (0.3, 6) in its parameters, and a round pipe
  of 1 mm along what `drawn` gives. With a limit of 0.01 mm the pipe has 113,852 triangles, with 0.001 mm 41,660, and
  with 0.0001 mm 37,052, although the curve then has more points. The designs therefore draw with 0.00001 mm.
- **OpenCascade reads a groove along a closed spline inside out.** Smallest input: a ball with the radius 20, cut by
  `pipe` (round, 1.5 mm) along one closed spline that lies on the ball. The kernel's solid is sound, and its volume
  agrees with a formula to 0.00005 mm³. In the STEP file OpenCascade 7.8.1 calls the face of the groove not valid and
  measures it with -2451 mm² instead of about 501. The line on which the tube closes around its section runs through the
  groove there. When the section begins on the outside of the ball (`sweep` with a circle that starts there), that
  line lies in the air, and the file is valid. The design does that. Whether the writer or the reader is at fault was
  NOT examined.
