# Faults found while the designs of `general_fuse` were made

## Cylinders with flat ends in one plane are refused by the partition

1. Three discs: cylinders of radius 36 and height 10 standing on z = 0, their axes through the corners of an equilateral triangle of side 38 (at the angles 90, 210 and 330 degrees around the origin). `partition::divide` of the three.
2. Seven bars along x, all beginning at x = 0: radius 14 and 70 long; three of radius 5.5 and three of radius 3, both at 6.6 from the axis at 90, 210 and 330 degrees; `partition::select`. With radius 5 instead of 5.5 it works, with 5.25 and 5.5 it does not.

What came out: "partition: a line in a face leaves it between ...". What should have come out: seven cells, and seven solids.

The puzzle is made of balls instead, and the bars of the cable have their middles in one place, so that no two ends lie in one plane.

## `divide` of three balls is slow

Smallest input tried: three balls of radius 36 whose middles make an equilateral triangle of side 40.

What came out: the seven cells, after 9 to 15 s. With radius 18 and side 20 it takes about 5 s. What should have come out: the same in about a second, as for two cylinders and a ball.
