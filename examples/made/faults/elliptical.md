# Elliptical cylinder: faults seen while writing the designs

## A band cut by slanted elliptical cylinders gives invalid solids in STEP

Input, all in millimetres:

- band: `extrude` of the ellipse 221.8 x 170.1 (semi-axes, counter-clockwise) with the ellipse 205.8 x 154.1 as hole,
  from z = 170 to z = 186;
- tools: four elliptical cylinders of 30 x 17 (semi-axes), each leaning 9 degrees outwards along a diagonal, with feet
  near (+-171, +-134, 0) and tops near (+-112, +-75, 520), their long axes level and across the lean;
- `cut(band, legs)`.

What came out: the kernel gives one sound body of 244557 mm3 with 24 faces and no error. In the STEP file it becomes 4
solids which OpenCascade calls invalid, with a sum of about 112000 mm3 (one of them negative). `join` of the same band and
legs gives an invalid solid too.

What should have come out: four valid solids with the volume that the kernel reports.

The design (stool) uses straight elliptical rails between the legs instead, which are written correctly.
Not reduced to one leg: NOT RUN.
