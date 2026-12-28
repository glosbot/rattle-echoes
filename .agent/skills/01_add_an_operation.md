# Add an operation

1. **Look first.** Is it in [the table](../../docs/operations.md)? Is a half of it there? Which crate does it belong to? [The order of the crates](../../kernel/README.md#crates) decides what it may use.
2. **Cases before code.** Invent small shapes and work out their volume, area and number of faces by hand. One ordinary case, then the limits: empty, touching, equal, far from the origin, too large.
3. **A judge**, where a hand cannot do it: the same shape in OpenCascade or OpenSCAD. Write down which version. Only results, never its source.
4. **The function**, with a comment that says units, sides and limits. What you do not do returns `Error::missing` with a sentence that says what.
5. **Look at how the neighbours do it.** `feature/src` has one module for each operation; `num`, `geom` and `area2d` have the tools. No second copy of one.
6. **Compare**, and say how near it is: "within 1e-6 of 1234.567 mm³, by hand".
7. **Tell it**: the README of the crate, [CHANGELOG.md](../../kernel/CHANGELOG.md), an example if it helps somebody to start, and [the validation report](../specs/04_validation_report.md).
8. **Check**: the commands in [CONTRIBUTING.md](../../CONTRIBUTING.md), and [with Rattle](02_check_with_rattle.md) if you have it. If you do not, write NOT RUN.
