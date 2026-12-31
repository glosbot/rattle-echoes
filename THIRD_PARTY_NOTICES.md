# What comes from others

Everything else in this repository is under [our own licences](LICENSE.md). What is named here keeps the licence of those who wrote it.

## Source

[`kernel/num/src/functions`](kernel/num/src/functions) (sine, cosine, logarithm and so on) comes from the library of [Rattle](https://github.com/anthropics/rattle), copyright 2026 Anthropic PBC, Apache License 2.0, and was changed here. Only `pair.rs` in it is our own, under the licence of the kernel. Rattle took parts of the rest from others. [The notice](kernel/num/third_party/NOTICE) says which file has what from whom.

| From | Licence | Text |
| --- | --- | --- |
| Rattle | Apache-2.0 | [LICENSE](kernel/num/third_party/rattle/LICENSE) |
| LLVM's libc | Apache-2.0 with LLVM exceptions | [LICENSE.TXT](kernel/num/third_party/llvm-libc/LICENSE.TXT) |
| CORE-MATH | MIT | [LICENSE](kernel/num/third_party/core-math/LICENSE) |
| Arm's optimized routines | MIT, or Apache-2.0 with LLVM exceptions | [LICENSE](kernel/num/third_party/arm-optimized-routines/LICENSE) |
| Go | BSD-3-Clause | [LICENSE](kernel/num/third_party/go/LICENSE) |
| Julia | MIT | [LICENSE](kernel/num/third_party/julia/LICENSE) |
| musl | MIT | [COPYRIGHT](kernel/num/third_party/musl/COPYRIGHT) |
| SLEEF | BSL-1.0 | [LICENSE.txt](kernel/num/third_party/sleef/LICENSE.txt) |
| Unicode, Inc. | Unicode License v3 | [LICENSE](kernel/third_party/unicode/LICENSE) |

From Unicode are no programs, only [`tables.rs` for fonts](kernel/io/src/font/shape/tables.rs) and [`tables.rs` for the directions of writing](kernel/sketch/src/letters/bidi/tables.rs): what Unicode 15.1 says of its characters, put together by our own scripts.

These licences allow use inside a program under other terms. The files keep their own heads, and you may use them, all but `pair.rs`, under these licences alone.

## Rattle's compiler

[`compiler/rattle-3237c149.tar.xz`](compiler/README.md) is the compiler and the library of Rattle, copyright 2026 Anthropic PBC, Apache License 2.0. We built it, unchanged, from commit `3237c1496bb7566637d2bacf51c67d8c984d4e56`. The package holds its licence, its notice and those of all that it was built from. You may use it under these licences alone, for money too.

A program that Rattle builds contains parts of its library, under Apache-2.0 and the licences of those that it was built from.

## When you pass on a program

A compiled program holds the kernel and parts of others. Whoever passes one on, for a purpose that [the licence](LICENSE.md) or a contract allows, gives these texts along:

- `LICENSE.md`, `kernel/LICENSE`, `kernel/NOTICE` and this page;
- the folders `kernel/num/third_party` and `kernel/third_party`;
- `app/third_party/three/LICENSE`, when the page is in it;
- `LICENSE`, `NOTICE` and the files that they name out of the package in `compiler/`, when Rattle built it. With Rust: the notices of Rust's own library.

## The 3D view

[`app/third_party/three/`](app/third_party/three) is a part of [three.js](https://github.com/mrdoob/three.js) 0.180.0, unchanged, copyright 2010-2025 three.js authors, MIT License: [LICENSE](app/third_party/three/LICENSE). [`tools/film`](tools/film/README.md) puts it, with its licence, into each page that it makes, and our page gives the licence under `/vendor/three/LICENSE`.

## The example designs

[`designs/hello_box`](designs/hello_box), [`designs/te_sign_v3`](designs/te_sign_v3) and [`designs/icefinder_v0`](designs/icefinder_v0) were written in Python first, in Echoes, an earlier program of the same authors, copyright 2026 The Echoes authors, MIT License. Here they are rewritten in Rattle. Their settings, texts and numbers come from there, and so do these files as they are:

| Files | What |
| --- | --- |
| `designs/te_sign_v3/data/te_sign_v3_ribs_panels.json`, `designs/te_sign_v3/tests/te_sign_v3_panels_asbuilt.json` | the drawing of the sign: panels, strips, seam, lights |
| `designs/icefinder_v0/data/contract/` | the numbers that the pendant shares with its boards |
| `designs/icefinder_v0/data/base_parts/*.step` | the ten printed parts that it starts from |

[`designs/house`](designs/house), [`designs/electric_suv`](designs/electric_suv) and their films were made new for this repository. What was written new is under its own licence. For what comes from Echoes this notice stays:

```
MIT License

Copyright (c) 2026 The Echoes authors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Data of our own

Made for this repository, nearly all of it for tests. None of it is a font, a drawing or a part of somebody else:

| Files | What | Where from |
| --- | --- | --- |
| [`kernel/num/tests/functions`](kernel/num/tests/functions) | Values of sine, logarithm and the like | computed with 420 digits by kernel/num/tests/functions.py |
| [`kernel/num/tests/signs`](kernel/num/tests/signs) | Points and the side they are on | computed with fractions by kernel/num/tests/signs.py |
| [`kernel/geom/tests/occ`](kernel/geom/tests/occ) | Points, derivatives and nearest points of curves and surfaces | computed by OpenCascade 7.8.1 for random numbers, and with 60 digits by kernel/geom/tests/occ.py |
| [`kernel/area2d/tests/occ`](kernel/area2d/tests/occ) | Invented drawings and the areas in them | the areas were computed by OpenCascade 7.8.1; the script that made the tables is not in the repository |
| [`kernel/sketch/tests/data`](kernel/sketch/tests/data) | Random outlines and the same moved outwards or inwards | computed by OpenSCAD through kernel/sketch/tests/offset_table.py |
| [`kernel/io/tests/data`](kernel/io/tests/data) | Invented parts as STEP files | written by OpenCascade 7.8.1 through kernel/io/judge/make_examples.py |
| [`kernel/io/tests/iges/data/occt`](kernel/io/tests/iges/data/occt) | Invented parts as IGES files | written by OpenCascade 7.8.1 through kernel/cases/judges/ops/iges_help/make.py |
| [`kernel/io/tests/iges/data/made`](kernel/io/tests/iges/data/made) | Invented parts as IGES files, piece by piece | written after the standard by kernel/cases/judges/ops/iges_help/make.py |
| [`kernel/io/tests/brep/data/kinds`](kernel/io/tests/brep/data/kinds), [`kernel/io/tests/brep/data/occt`](kernel/io/tests/brep/data/occt) | Invented parts as BREP files | written by OpenCascade 7.8.1 through kernel/cases/judges/ops/iges_help/make.py |
| [`kernel/io/tests/brep/data/ours`](kernel/io/tests/brep/data/ours), [`kernel/io/tests/iges/data/ours`](kernel/io/tests/iges/data/ours) | The same parts as IGES and BREP files of this kernel | written by kernel/io (tests judged_iges and judged_brep) |
| [`kernel/io/tests/data/meshes`](kernel/io/tests/data/meshes) | Invented bodies as files of triangles | written by OpenSCAD 2021.01, OpenCascade 7.8.1, trimesh 5.2.6 and meshio 5.3.5 through kernel/io/judge/make_meshes.py; hand_stairs.obj by hand, the broken ones by make_broken.py |
| [`kernel/io/tests/data/meshes`](kernel/io/tests/data/meshes) | The same bodies as files of this kernel | written by kernel/io (test judged_mesh_files) |
| [`kernel/io/tests/data/outlines`](kernel/io/tests/data/outlines) | Drawings as SVG | written by hand in kernel/io/judge/make_outlines.py; those with own_ by kernel/io (test judged_mesh_files) |
| [`kernel/io/tests/data`](kernel/io/tests/data) | Small pictures of the rarer kinds | made with Pillow by kernel/io/judge/make_pictures.py |
| [`kernel/io/tests/data`](kernel/io/tests/data) | An archive packed with Deflate64 | made with 7-Zip 23.01 by kernel/io/judge/make_archives.py |
| [`kernel/io/tests/data`](kernel/io/tests/data) | An archive with the long records of ZIP64 | made with Python's zipfile by kernel/io/judge/make_archives.py |
| [`kernel/io/tests/dxf/files`](kernel/io/tests/dxf/files) | Everything that a DXF file can hold, drawn by numbers | written by ezdxf 1.4.5 through kernel/io/tests/dxf/files/make.py |
| [`kernel/cases/judged/dxf_files`](kernel/cases/judged/dxf_files) | Invented drawings as DXF files | written by ezdxf 1.4.5 through kernel/cases/judges/ops/dxf_files.py |
| [`kernel/cases/judged/dxf_files`](kernel/cases/judged/dxf_files) | The same drawings as DXF files of this kernel | written by kernel/io (test judged_dxf) |
| [`kernel/io/tests/step`](kernel/io/tests/step) | STEP files with every kind of curve, surface, assembly, layer, material and tolerance | written by OpenCascade 7.8.1 through kernel/io/judge/make_step_files.py, make_step_tips.py, random_step.py (trial_) and kernel/cases/judges/ops/step_extra_help/make.py |
| [`kernel/io/tests/step`](kernel/io/tests/step) | STEP files with what OpenCascade does not write | written or edited by hand after the standard |
| [`kernel/io/tests/step`](kernel/io/tests/step) | STEP files with layers, materials, points and wires | written by kernel/io (tests/step_extra) |
| [`kernel/io/tests/data`](kernel/io/tests/data) | Faces and edges of an invented plate | written by hand |
| [`kernel/io/tests/data`](kernel/io/tests/data) | Small pictures | made with Pillow 13.0.0 by kernel/io/judge/make_pictures.py |
| [`kernel/io/tests/data`](kernel/io/tests/data) | A small archive | made with Python's zipfile by kernel/io/judge/make_archives.py |
| [`kernel/io/tests/font`](kernel/io/tests/font) | Invented fonts, and what other programs read from them | drawn by kernel/io/tests/font.py and font_programs.py with fontTools; told.txt is what fontTools reads, moved.txt what Windows draws |
| [`framework/random/tests`](framework/random/tests) | Random numbers | drawn by CPython and numpy, with framework/random/tests/make.py and make_numpy.py |
| [`framework/material/library`](framework/material/library) | Looks and materials | written for this repository; the numbers of the materials have their sources beside them |

The sizes of screws, threads, pipes and inserts are numbers from published charts of the standards ISO 273, ISO 228-1, ASME B18.2.8 and others, and for inserts from what their makers publish. [The tables](kernel/feature/src/hole/sizes) name them. Nobody has compared our numbers with the printed standards, and a part of the thread sizes was typed from memory. Compare them before a part depends on them.

Results of OpenCascade and OpenSCAD are numbers that these programs computed for our own shapes. No source of theirs was read for this kernel, and none is in it.
