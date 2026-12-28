# STEP file of a ring with four rods through it: the holes are lost in OpenCascade

Input: `torus` around z with radius 34 and tube radius 5, joined (`body::join`) with a hub (a cylinder of radius 9 with a
bore of 5, from z = -10 to 10) and four `rod`s of radius 3 that run along +x, +y, -x and -y from radius 7 to radius 34.

Came out: the kernel gives an area of 10146.6 mm², which is the area worked out by hand. OpenCascade reads the STEP file
and gives 10266.8 mm²: the torus is read as three faces whose areas add up to the whole torus, as if the four places
where the rods go in were not cut out. The volumes agree when OpenCascade integrates with `VolumePropertiesGK`; with
`VolumeProperties` they differ by 0.05 %.

Should be: the same area in both. With one rod, or with one rod straight through (two places), it is right.

Way around in the design: the hand wheel has a flat rim instead of a round one.
