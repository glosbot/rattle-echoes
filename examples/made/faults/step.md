# STEP

No body came out wrong. Notes from the designs:

- Valve body: the tubes of run and branch have the same radius, so it is proven by a closed formula (the branch shares
  8/3 R³ with the run, outside and in the bore), and OpenCascade says EQUAL. With a branch of radius 17 on a run of 20
  the two round walls cross in a whole loop, and OpenCascade said NEAR (342203.48 mm³ against 342195.75 mm³ of the kernel).
- Slow: `sweep` of five arcs (tips at 18 mm, valleys at 14 mm) along 48 mm with a twist of 75 degrees, written to STEP,
  read and measured, takes about 18 s. A ruled `loft_with` of the same arcs turned by 75 degrees with one `joined` line
  takes about 24 s; with straight sides instead of arcs it takes 5 s.
- A loft through three ellipses, read back from STEP, has its area 4e-6 off (5559.2838 against 5559.2630 mm², half
  axes 17/12, 14/10, 12/9 mm, 60 degrees of twist); its volume agrees. Expected within 1e-6.
