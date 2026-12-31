# How a result is checked

A geometry kernel that is wrong by a little looks right. So a picture does not count here, only numbers that somebody else worked out.

## Who says what is right

| | |
| --- | --- |
| **A formula** | where volume, area or faces can be worked out by hand |
| **OpenCascade** | another kernel, with exact surfaces |
| **OpenSCAD** | counts flat bodies with fractions. For round ones it gets more and more facets, and the error that is left is written down |
| **Fusion 360** | only for parts that are not public. You cannot repeat that here, so [the table](operations.md) says "compared elsewhere" |

OpenCascade and OpenSCAD are used as finished programs. Nobody reads their source for this kernel.

They have to agree with each other first, and with the formula. Then their answer goes into a text file, and our tests compare with that file. So you need neither program to run the tests. [`kernel/cases/judged`](../kernel/cases/judged) has 7274 cases with an answer. For 6707 of them two or three of the judges agree. 523 have one judge, and in 44 nothing is left over, so there is no number to compare.

652 more cases have to be refused. Our test passes only when the kernel says that the inputs are wrong, not when it reaches a limit or finds a fault of its own. In 35 of these OpenCascade does build a shape, but one that crosses itself by its own check. 31 were never put to a judge: they have no answer because nothing settles it, for example a circle that has to touch the same line three times.

## One case from beginning to end

**1. Somebody writes it down** for each judge, in [`cut.py`](../kernel/cases/judges/ops/cut.py): a square hole right through a plate.

```python from kernel/cases/judges/ops/cut.py
         dict(size=[40, 30, 10], hole=[10, 8, 12], at=[5, 5, -1]),
         occt=lambda p: cut(box(p.size), moved(box(p.hole), p.at)),
         scad='difference() { cube(size); translate(at) cube(hole); }',
         formula=lambda p: {'volume': 40 * 30 * 10 - 10 * 8 * 10, 'bodies': 1, 'faces': 10}),
```

**2. The judges answer**, in [`cut.txt`](../kernel/cases/judged/cut.txt). The number after the name is the largest error of that answer.

```text from kernel/cases/judged/cut.txt
value opencascade volume 0 11199.999999999998
value openscad volume 0.00191 11200.0
value formula volume 0 11200.0
count opencascade faces 10
```

**3. A test builds the same with this kernel**, in [`judged.rs`](../kernel/feature/tests/judged.rs), and compares.

**4. It prints how far apart they are**: sizes as parts of the value, places in millimetres. All ten faces have found their partner:

```
JUDGED operation=cut case=square_hole judge=opencascade box=0.0e0 area=2.3e-16 volume=1.6e-16 centre=3.6e-15 inertia=9.8e-16 counts=bodies:1,cavities:0,faces:10,edges:24 matched=10/10 points=0.0e0 normals=0.0e0 result=passes
```

## What has to agree

| | Largest difference |
| --- | --- |
| volume, area, length, inertia | 0.001 % |
| centre and box | 0.001 mm |
| number of bodies, cavities, faces and sharp edges | none |
| points of OpenCascade's surface, on every face, from ours | 0.002 mm, and 0.1 degrees between the normals |

150 cases have a wider limit for some of their numbers, nearly always because a judge itself is less exact there. The reason stands in the file and in what the test prints.

In 287 cases OpenSCAD is not sure of its own number to the limit in the table. It only knows flat facets, so a round body is measured with three numbers of facets, and what the last step still changes, doubled, is written down as its uncertainty. There that is the limit: at most 0.09 % of a volume, an area or a moment of inertia, 0.012 mm for a place, and 0.054 mm² or mm³ for the rest. The test prints it as `limit=`. Where OpenCascade answers too, its own comparison keeps the limit of the table.

## Look for yourself

In `kernel`:

```
cargo test --release -p feature --test judged -- --nocapture cut     # one operation, with its lines
cargo test --release --workspace --test 'judged*'                    # all of them, almost an hour
python3 cases/judges/judge.py check cut                              # ask the two programs again, if you have them
```

[The page about the judges](../kernel/cases/judges/README.md) says how to install them and how to add a case.

## The designs

Each has [a page](../README.md#the-designs) that says what was compared with what. The framework itself is tested with invented parts and with numbers worked out by hand. Where it follows a rule of its own because nobody has looked up what Fusion does, the build says so in a line that begins with `assumed`.

## What this does not show

- **Cases are examples.** Other sizes can still go wrong. If you find one, please [open an issue](https://github.com/glosbot/rattle-echoes/issues) with the smallest part that shows it.
- **"In the code"** in the table means that no test is named for it. Take it as not checked.
- **1 tests are left out on purpose**, because an answer is wrong, not understood yet, or counted in another way than the judges count. `grep -rn 'ignore = "open\|ignore = "known' --include='*.rs' .` shows them with the reason.
- **Letters** are compared only where the free fonts of the cases are installed. Without them the tests say NOT RUN for those cases.
- **Sizes of screws, holes, threads and inserts** come from published charts and formulas, those of threads in part from memory. Nobody compared them with the standards themselves. [The comment on threads](../kernel/feature/src/thread/mod.rs) names the least certain ones.
- **This is testing, not proof.** There are proofs too, but they say nothing about the shapes: [what they say](validation.md#proofs).
