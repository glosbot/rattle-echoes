# Surface at a distance: faults of the kernel found while writing the examples

All with `feature::offset(shapes, body, topology, faces, distance)`; sizes in mm. **1, 2 and 3 were repaired on 25 December** and have
tests against a formula (`feature/tests/sheet/main.rs`); 4, 5 and 6 are open.

1. **A sound offset is refused beside a rounded edge.** A slab of 40 x 30 x 9 with corner radius 8, all its top and bottom edges filleted
   with radius 1. Offset of all faces but the bottom one by 2. Came out: "a wall of 2 mm behind face 16 (flat) and face 5 (a ring) ...
   which leave only 1.99996 mm". Should be: the surface. The same happens with 140 x 70 x 9, corner 12, radius 1 or 4.
   The phone case has bevelled edges instead.
2. **A cone roof on a can is refused.** Turn the outline (0,0) (55,0) (55,120) (18,141.4) (0,141.4) (roof at 30 degrees) around the y axis
   of the outline (up). Offset of all faces by 15: "face 2 (a cone) vanishes". By 8 it works. Should be: the surface; the cone only
   becomes larger. With a neck of radius 16 and 32 long on the cone instead of the flat top, 20 gives "no longer meet".
3. **A wrong body comes out.** Outline (0,0) (20,0) (20,20) (10,30) (0,30), turned the same way. Offset of all faces by 20 returns a body, and
   `body::measure` then says "triangle 2302 is 1.76 mm away from the surface that it should lie on". Should be: a sound body or a
   refusal. With the roof at 55 degrees and radius 55, offsets from 28 on do this. The water tank keeps below 25.
4. **Very slow beside a bend.** A full round pipe of radius 24 (straight 130, quarter bend of radius 100, straight 190). Offset of all faces
   by 22 takes 44 s; `thicken` of its offset surface by 2 mm does not end in 5 minutes. A bent pipe of radius 6 takes 6 s for 6 mm.
   Cylinders and cones of the same size take 0.2 s. A third design, an insulated pipe, was left out for this.
5. **Very slow trim.** The boat hull (`rowing_boat.rs`) moved 5 mm inwards and then cut by a plane across it with `surface::trim`: 42 s,
   while the offset takes 7 s. The boat moves a shorter piece of the hull instead.
6. **An offset to the outer side is refused.** A surface lofted through 4 open arch-shaped splines, about 100 wide, 14 to 24 high, over 140.
   Offset by -3 (away from the arch): "a free border that comes to a sharp edge at a slant". By +6 it works. The borders lie in the
   planes of the sections, so there is no slant.
