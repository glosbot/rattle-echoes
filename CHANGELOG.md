# Changes

What changed in the kernel is in [its own list](kernel/CHANGELOG.md).

## 0.2.0

- The kernel: 672 of 674 things that full kernels can do, 491 of 630 before. [The table](docs/operations.md) says for each one how it was checked. New are sheet metal with flat patterns, sculpted forms, lattices and work on bodies made of triangles, bending and twisting, letters raised from round faces, drawings with dimensions, a history of steps, finding and repairing faults, and many more ways to round, bevel, loft, sweep and thicken.
- More files: IGES, BREP, OBJ, PLY and OFF in and out, SVG in and out, USD and PDF out, and STEP with tolerances, layers and materials.
- 7274 cases with an answer, 6707 of them from two or three of OpenCascade, OpenSCAD and a formula, and 652 cases that have to be refused.
- 629 designs for 157 operations, at least three for each one, with their pictures and sizes: [the catalog](examples/CATALOG.md).
- Precision: `examples/limits.py` measures the STEP files against the published limits of the car industry for files that go from one program to another. 616 of the 629 designs keep all of them. The other 13 have an edge or a face below 0.01 mm. No gap in any file is wider than 0.0005 mm. This counts the solids; the open surfaces of the designs were not measured.
- The framework: the box of a body, a face or an edge is given to 0.00000001 mm. A design that picks edges by their boxes, such as all those between two heights, no longer depends on the last digits of a number.

## 0.1.0, the first version

- The kernel: 491 of 630 things that full kernels can do. [The table](docs/operations.md) says for each one how it was checked.
- 3451 cases with an answer, 3220 of them from two or three of OpenCascade, OpenSCAD and a formula, and 252 cases that have to be refused, with the tests that compare with them: [how a result is checked](docs/checking.md).
- [A validation report](docs/validation.md): which operations are validated, what is proved, and what is left. For every crate of the kernel Rattle has shown that it has no undefined behaviour.
- The framework for designs with settings, the program `maker`, and three designs: [hello_box](docs/designs/hello_box.md), [te_sign_v3](docs/designs/te_sign_v3.md), [icefinder_v0](docs/designs/icefinder_v0.md).
- [A house](docs/designs/house.md) in which every stud and every shingle is a solid, [its film](docs/house.mp4), and [the tool](tools/film/README.md) that makes such a film of a design.
- [An electric SUV](docs/designs/electric_suv.md), from the cells of its battery to its paint, with [its film](docs/electric_suv.mp4).
- [A page](app/README.md) for the browser: the settings of a design, its 3D view, its files. The house and the SUV stand there under *Examples*, with a slider through the stages of their assembly.
- [Rattle's compiler](compiler/README.md), ready to use on Linux, with [a tool](tools/rattle.py) that builds, starts and tests everything with it.
- [The first time](docs/start.md), from an empty system on. [A first part](docs/first-part.md) and [your own design](docs/your-own-design.md), step by step.
