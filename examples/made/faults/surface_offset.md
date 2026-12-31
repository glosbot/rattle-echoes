# Surface at a distance: what is slow

With `feature::offset(shapes, body, topology, faces, distance)`; sizes in mm.

**Beside a bend.** A full round pipe of radius 24 (straight 130, quarter bend of radius 100, straight 190). `offset` of all faces by 22
took 44 s at first and takes 14 s now, `thicken` of its offset surface by 2 mm did not end in 5 minutes and takes 11 s. The rest of the time
goes into measuring the wall. A bent pipe of radius 6 takes 3 s for 6 mm, and 4 s for the thick sleeve.

Everything else that stood here is repaired: a rounded edge, a cone roof and an outline that folds have tests in `feature/tests/sheet/main.rs`,
the slow cut of a moved hull and the loft through arches in `feature/tests/walls/faults.rs`.
