# Faults of the kernel met with ellipses

## The STEP file of a cut, revolved elliptic wall panics

Input, in the plane x-z (sketch x along the axis, sketch y upwards):

1. `ellipse_between(centre (0, 0), major (0, 49), minor 26.5, [(1, 0), (0, 1)])`, the outer quarter.
2. `ellipse_between(centre (0, 0), major (0, 45), minor 22.5, [(1, 0), (0, 1)])`, the inner quarter.
3. A border of the outer quarter, a line to the end of the inner one, the inner one reversed, a line along the axis.
4. `revolve` of this border a full turn around the x axis.
5. `body::cut` with the box from (-90, -90, 0) to (90, 0, 90), which takes away a quarter.

Came out: the cut and the picture are made, then writing the STEP file panics:
`geom/src/spline/net.rs:136: a piece from -1.5707963267948966 to -1.5707963267948966` (the process dies).
Should be: a STEP file, or a refusal as an error.

## Slow or endless with the same kind of body (not reduced further)

A tank of two such heads (radius 45, depth 22.5, wall 4) on a cylinder of length 100, revolved only 270 degrees, with a
round socket joined to the cylinder and bored: about 33 s to build. The same tank with the major axis given as
(0, -45) instead of (0, 45), revolved a full turn and cut by a quarter box, did not finish within 8 minutes. The design
was replaced by the rolling wheels, which only push ellipses straight out.
