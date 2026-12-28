# Kernel faults met while writing the designs of curve_properties

## A round pipe along a smooth closed spline is refused

Input: `Spline::through_with(points, true, &[None; 48])`, the whole domain as one segment, then `feature::pipe` with a
round section of 3.6 mm, no wall. The 48 points (mm):

(-178,-0.21,50) (-176.35,-21.49,44.82) (-171.97,-42.81,40.08) (-163.4,-63.89,37.67) (-148.88,-82.29,40.58)
(-130.5,-93.9,49.11) (-110.81,-99.73,59.06) (-89.75,-101.05,67.34) (-67.43,-97.59,69.95) (-47.49,-90.16,63.57)
(-30.88,-82.24,52.9) (-15.27,-75.68,41.7) (1.24,-73.05,34.87) (18.81,-77.24,39.17) (36.1,-84.59,47.75)
(54.52,-92.37,55.95) (75.9,-98.28,60.09) (98.56,-99.23,57.1) (119.88,-95.38,50.3) (139.91,-87.03,43.25)
(158.25,-73.14,39.96) (171.64,-54.62,44.25) (179.18,-35.14,53.16) (182.63,-15.76,63.65) (183.08,3.71,74.12)
(180.82,23.62,83.47) (175.5,43.58,91.94) (166.54,62.57,100.29) (153.52,79.11,109.38) (136.92,91.29,119.76)
(118.39,98.57,130.68) (98.49,101.87,140.62) (77.27,101.44,147.9) (55.31,96.97,149.84) (35.35,89.39,144.63)
(18.2,81.64,134.95) (2.74,75.56,123.1) (-11.95,72.67,110.63) (-26.99,74.76,99.7) (-44.09,81.79,91.83)
(-62.87,90.42,86.01) (-83.97,97.12,81.06) (-106.8,98.14,76.23) (-128.85,92.9,71.42) (-148.84,81.73,66.76)
(-164.49,64.31,62.43) (-173.54,43.22,58.48) (-177.4,21.36,54.5)

Came out: refused, "the way of the outline cannot be followed within 0.00001 mm".
Expected: a closed tube. The curve bends nowhere nearly as tightly as the section is wide.

With a section of 1 mm the same path works, and so does a path through 24 such points with 3.6 mm.
In the design `roller_coaster` the rails go through 84 points instead, which works.
