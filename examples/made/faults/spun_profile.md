# Faults of the kernel met while making the designs of `spun_profile`

## A whole turn of two rational conics that meet is slow to measure

An outline of lines and two neighbouring rational splines of degree 2, turned by 360 degrees around the x axis. The first
has the points (-12.076456, 47.554276), (-10.244012, 49.758115), (-8.219730, 52.532714) and the weights 1, 1.0028636, 1;
the second goes on from there to (-5.9216, 52.8411). Lines lead from the axis to the first and from the second back.

Came out: `topology()` needs about 67 s, and `measure` and `examine` as long; with only the first of the two 0.4 s.
Expected: about the same time for both. The input was not made smaller, and the cause was not looked for.

The design `stirrer` gives its blades tips that lie on a ball, so that their outline is an arc.
