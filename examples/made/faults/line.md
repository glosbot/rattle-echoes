# Faults met while building the examples of `line`

## Joining bodies that do not touch is very slow when they have curved faces

Input: rods of radius 1.4 mm, each already joined with a ball of radius 3 mm at both ends, along the outer lines of the
design `ruled_lamp` (lower ring 58 mm, upper ring 46 mm, turn 90 degrees, height 125 mm). The bodies do not touch each
other. `body::join` of all of them at once:

- 2 bodies: 0.25 s
- 4 bodies: 1.4 to 2.1 s
- 8 bodies: 1.3 to 9 s
- 14 rods and 28 balls as 42 separate bodies in one call: not ready after 10 minutes (stopped by hand)

Expected: bodies that lie apart are joined in about the time that it takes to put their meshes together.

The design joins each rod with its two balls and puts the results under one name with `draw::together`.
