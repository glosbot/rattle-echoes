# Faults found while the designs of `contact` were made

## The area of a contact surface with a rounded outline is wrong by 0.4 %

Smallest input tried: a plate with a flange on it, 90 x 64 mm with corners rounded to 8 mm (four lines and four arcs, raised 7 mm), four round holes of 4.5 mm radius; under it a plate of 132 x 88 mm with four smaller holes and a round groove (mean radius 21, width 5) in its top face. `contact` of the two, then `measure` of the surface body.

What came out: an area of 4812.03 mm2. The facets of the same surface give 4790.92 mm2, and the true area is 4790.86 mm2. `topology` of the surface body reads the outer border as one spline of degree 3 through the lines and the arcs, not as the lines and arcs themselves (`contact` takes `&Shapes`, so it cannot store the borders). What should have come out: the area to a millionth, as for the solids.

The gearbox foot has cut corners instead of round ones: straight lines and whole circles are read well.
