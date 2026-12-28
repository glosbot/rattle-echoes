# Faults of the kernel found with `thread`

## The STEP file of a run-out can hold a face that is not valid (`io::step`)

Smallest input seen: M12x1.75 cut into a pin of 12 mm with a hexagon head, crest and root flat (`Tip::Flat`), gap 0.15 mm, thread from the tip for about 25 mm, `Finish::Through` at the tip and `Finish::RunOut(3.5)` towards the head; also `RunOut(5.25)` with the major diameter 0.35 mm smaller.

- What came out: OpenCascade calls the cone face of the run-out of the whole bolt not valid.
- What should have: a valid solid. The body cut in half by a plane through its axis is valid.
- `bolted_joint.rs` cuts its crests 0.2 pitches lower and runs out over 2 pitches, which is valid.

## OpenCascade measures a whole threaded rod with chamfers differently (cause not established)

`thread::rod` of 1/2-13 UNC, 20 mm, flat crest and root, gap 0.1 mm, chamfers 1.5 mm at both ends: the kernel says 1894.129 mm³, OpenCascade 1884.319 mm³ (the same rod of 38 mm: about 3.7 mm³ apart). Without chamfers the kernel agrees with the formula pi * (mean square radius) * length to 4e-9, and the half of the rod behind a plane through its axis measures the same in both (1818.628 and 1818.616 mm³). So `turnbuckle.rs` shows its eye bolts cut open where they have their thread.

## A long thread of two starts ended the program (not examined)

Tr 20x8 P4 cut into a pin over about 82 mm, with a second cut of the same length for a comparison, in `screw_press.rs`: the run was killed, probably for lack of memory. With a thread of about 43 mm and a comparison on 12 mm the design is made in about 4 s.

## OpenCascade measures a whole nut and a whole bolt differently

The nut of M12x1.75 of `bolted_joint.rs`, 10.2 mm high, thread through both faces, flat crest and root, gap 0.15 mm, with chamfers: the closed formula says 2161.075925 mm³, the kernel 2161.075928 mm³. OpenCascade reads the STEP file as valid and measures 2161.36 mm³ in one way and 2162.29 mm³ in another. Its edges hold tolerances of 0.0014 mm, so the long walls of the thread are written less exactly than those of a part that is cut open (0.000002 mm). The whole bolt is measured as 5944.42 and 5925.79 mm³, the kernel says 5944.73 mm³. With a quarter or a narrow groove cut away both agree to about 2e-5, so `bolted_joint.rs` shows them so.
