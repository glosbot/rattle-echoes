# Rest: faults found

## A rest on a joined round body takes more than a minute

Smallest input that was tried: a cylinder of radius 18 mm along x from 0 to 120, joined with a ball of radius 18 mm
at (120, 0, 0) and a cone from radius 12 to 18 mm over x from -14 to 0. A rest without a wall on the plane z = 16
with the rectangle x 28..78, y -10..10.

- Came out: the right body, after 85 s.
- Should have come out: the same body within a second or so. On the plain cylinder the same rest takes 0.02 s.

The screwdriver handle therefore makes its flat places on the plain cylinder and joins the two ends afterwards.

## A wide outline also fills beside the flat

This is what the rest says it does, and no fault: on a shaft of 16 mm with a rectangle as wide as the shaft, the rest
fills the shoulders up to the plane, so the shaft gains material instead of losing it. A D-shaped seat needs an
outline exactly as wide as the flat.

## Two edges of the finished handle end beside their corner

Where: `rest_tool_handle`, the part Handle with the values at the start, near (120, -3.2, -17.7) and
(119.9085, -0.6214, -17.9890), where the round end is joined to the handle after the rests.

- Came out: a sound body with the right volume. In the STEP file one edge ended 0.0011 mm beside its corner and was bent
  to reach it, and two edges lie beside a face that they border.
- Should have come out: edges that lie on both of their faces and end in their corners.
