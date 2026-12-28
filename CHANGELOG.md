# Changes

What changed in the kernel is in [its own list](kernel/CHANGELOG.md).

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
