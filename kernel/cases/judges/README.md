# The two judges

Every operation of the kernel gives the same result as two programs that others wrote: **OpenCascade**, with exact surfaces, and **OpenSCAD**, which counts flat bodies with fractions. First the two have to agree with each other, and with a formula where there is one. Only then their answer goes into `../judged/NAME.txt`, and our tests compare with that file. So the tests need neither of the two programs.

**The judges are used as finished programs only. Nobody reads or copies their source code, so that nothing of them comes into the kernel.**

## Once on every computer

On Ubuntu or Debian `apt-get install openscad`, and `pip install cadquery-ocp==7.8.1.1.post1 numpy` in an environment of Python 3.10 to 3.13. The variables `JUDGES_PYTHON` (a Python with `cadquery-ocp` 7.8.1.1.post1 and `numpy`) and `OPENSCAD` (the program) name them, when they lie elsewhere. Any Python 3.10 or later can start `judge.py`: it finds the right one.

When one of the two cannot be installed, go on with the other: `judge.py` works with one judge, writes `NOT RUN` with the reason for the missing one, and never replaces a case that both have judged. The result is then only half proven, and your report says so. Without OpenCascade there are no points, faces and edges of round bodies, and nothing can be shown to be refused.

## An operation in six steps

1. **Write the cases** into `ops/NAME.py`. [`ops/cut.py`](ops/cut.py) is a model for flat and round bodies, `revolve.py` for turned ones, `extrude.py` for a sheet, `distance.py` for a number, `fillet.py` for what OpenSCAD cannot do and for what has to be refused.
2. **Ask the judges**: `python3 judge.py try NAME CASE` writes nothing, `python3 judge.py write NAME` writes all cases on which the judges agree and says for the others what is different. Behind the name you can give single cases. Find out who is wrong; never change a limit to make them agree.
3. **Build the same with our kernel** in a new file `tests/judged_NAME.rs` of your crate:

```rust
#[path = "../../cases/judged.rs"]
mod judged; // reads the file and compares
#[path = "../../cases/ours.rs"]
mod ours; // measures a `body::Body`; leave it out where there is none

#[test]
fn cut() {
    judged::compare("cut", |case| {
        let (size, at) = (case.three("size"), case.three("at")); // from the file, never written a second time
        // ... build it with our kernel; `?` passes an error on ...
        ours::body(&shapes, &body)
    });
}
```

4. **Run it**: `cargo test -p CRATE --test judged_NAME -- --nocapture`, and `python3 build.py test CRATE judged_NAME` for the same through Rattle. `JUDGED_CASE=square_hole` picks one case. The cases with letters name fonts as Debian keeps them; where they are not at their place, `FONTS=/some/folder` names one folder with all of them, for the tests and for `judge.py`.

   Two versions of a font differ in letters, widths and lines. A case with the parameter `font` therefore says in its file which version the judges had (`font Version 2.1.5`, out of the font file itself). Where the font is missing or has another version, `judge.py check` and the test print `NOT RUN` with the reason and leave the case out: neither a difference nor its absence would mean anything there. The test itself stays green, and its line also shows without `--nocapture`.
5. **The other way round**: with `JUDGED_OURS=/some/folder` the test writes points of our surface, and `python3 judge.py ours NAME /some/folder` measures how far they lie from OpenCascade's shape.

   **Skins that cross**: OpenCascade builds a case the way we do, so both can agree on a body whose faces go through each other. For offsets, shells, thick skins, pipes and sweeps `python3 judge.py crossings NAME` looks at the shape alone. Look at each case it names: loose faces that share their borders are named too. Where the search says `NOT RUN`, nobody knows.

6. **Keep the result**: put the lines that `grep -o 'JUDGED .*'` finds in the output into what you hand over, and say which variants of the operation the cases show. Give a case only to a variant that it really shows. A refusal proves no variant.

`python3 judge.py check` computes all cases again and compares them with the files.

## A case

`Case(name, why, parameters, occt=..., scad=..., ...)`. Parameters are numbers, words, lists of them, and lists of such lists, in millimetres and degrees. `occt` is a function of them that returns a shape; [`occt.py`](occt.py) has helpers, the rest is written with `OCP` in your file. `scad` is a text in which the parameters are variables with the same names; `$fn` is set. Give a function without parameters that returns the text, where writing it needs a file that is not on every computer.

| Word | For |
|---|---|
| `formula=lambda p: {...}` | whatever is known by hand: `volume`, `area`, `centre`, `box`, `bodies`, `cavities`, `faces`, `edges` |
| `no_scad='reason'`, `no_occt='reason'` | in place of `scad` or `occt`, when that judge cannot do it. Look for a way first: `hull()` of eight balls is a rounded block |
| `pieces='reason'` | OpenCascade has to cut a face of this body into pieces, because no face of it reaches around a cylinder more than once. Its faces and edges are not counted then; everything else still judges. Count the faces by hand in `formula` |
| `fn=(48, 96, 192)` | the numbers of facets, each twice the one before. More make the limit smaller; fewer are quicker, which many balls or rings on an old OpenSCAD may need. A part of a turn needs a whole number of facets: 48 make 36 for 270 degrees |
| `exact=True` | OpenSCAD of 2025 counts curved bodies with fractions too, as the older one always does. For bodies that fit into each other along a slanted round face: its quick way leaves a skin without thickness between them. Also for many pieces that meet in one line, between which it leaves crumbs |
| `refused=True` | our kernel has to refuse it, and OpenCascade does too. "Not written yet" does not count |
| `scad_is=lambda m: {'area': m.volume}` | what the OpenSCAD body stands for, here a sheet as a plate of 1 mm |
| `wider={'points': 0.01}, wider_why='...'` | an error of the judge itself, shown by a formula or a second way. It is printed with every result |

`occt` may return a dictionary, `{'distance': 3.5}`, for a result that is no shape; our side then returns `Ours::numbers(&[("distance", 3.5)])`. A curve is measured by `length`, `centre` and `box`, which our side puts into `Ours::values`.

## What is compared, and how closely

| Quantity | Difference that is allowed |
|---|---|
| volume, area, length, moments of inertia about the centre | 0.001 % |
| centre, box | 0.001 mm |
| other numbers | 0.001 %, at least 0.000001 |
| bodies, cavities, faces, sharp edges | none |
| 240 or more points of OpenCascade's surface, on every face | 0.002 mm from our exact surface, 0.1 degrees between the normals |
| every face of OpenCascade | one of ours with the same area at the same place |

- **Faces** are counted after neighbours on one surface have become one. **Edges** are counted without seams and without those where two faces pass smoothly into each other (less than 1 degree).
- **Bodies that touch themselves along a line**: the judges have one edge there with four faces, and it divides a face through which it runs. `body::topology` has two edges or none. `ours.rs` therefore finds such lines in the triangles and counts edges and faces anew as the judges do. OpenCascade also leaves a round wall in two halves there, cut by its own seam; `occt.one_face` counts them as the one face that they are.
- **Flat bodies**: OpenSCAD's fractions are exact, but it first moves every corner to a multiple of 1/1048576 mm. The limit in the file is what that can do.
- **Round bodies**: OpenSCAD has facets and is never exact. The body is measured with n, 2n and 4n facets. The error falls with the square of their number, so the three values lead to the one without facets. Twice what the last step still changes is written as the limit of the error. When it is larger than the difference that is allowed, the line shows it: `limit=` is that limit as a part of the difference that is allowed. A hundred times is too rough, and the case is not written.
- **Boxes**: OpenCascade's search for the highest place of a free face can end at a lower one, and not on every computer. Each side is therefore looked for a second time from a grid on the faces (`occt.highest`).
- **Meshes** made of a function in space have thousands of flat triangles and none of the judges' faces and edges. Their tests set `without`, the line says `without=faces,edges`, and everything else is compared as always.
- **Not covered**: OpenCascade alone gives points, faces and edges of round bodies. A case without OpenSCAD and without a formula rests on OpenCascade alone; then its shape is also searched for faces that cross each other.

## What the tests print

One line for each case and judge, made of `name=value` words, and one line for the operation:

```
JUDGED operation=cut case=square_hole judge=opencascade area=0.0e0 volume=1.6e-16 ... matched=10/10 points=0.0e0 normals=0.0e0 result=passes
JUDGED operation=fillet case=one_edge judge=openscad cannot="OpenSCAD has no roundings" result=none
JUDGED operation=cut cases=8 passes=8 differs=0 opencascade=8 openscad=8 formula=4
```

The last line also says how many of the cases each judge has judged. A program looks for `JUDGED ` anywhere in a line, because the test program puts a dot in front of some. Cases left out for want of their font have lines without `result=`: `JUDGED operation=text_lines case=left_top NOT RUN: ...`, and one with their number at the end.

Sizes are parts of the value, places are millimetres, `normals` degrees. `result` is `passes`, `differs` with `why="..."`, or `none` for a judge that cannot do it.
