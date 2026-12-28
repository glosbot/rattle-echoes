# offset_face

## A free face made of several spline pieces is refused at a distance

- Input: the outline below a cubic B-spline with the control points (-30,58) (20,58) (80,46) (135,30) (195,55) (245,66)
  (305,66) in x and z, knots 0 0 0 0 1 2 3 4 4 4 4, extruded from y = -90 to 90, cut to an outline 270 mm long and 144 mm
  wide above z = 30. The curved top is pushed out by 9 mm.
- Came out: refused, "its free surface at the new distance bends too much to be followed".
- Should have: a body. The curve bends with radii far above 9 mm. At the inner knots the surface at a distance is only
  once smooth, and the one spline that is fitted through its places cannot come within 0.00002 mm there.
- The design uses one piece of degree 6 instead.
