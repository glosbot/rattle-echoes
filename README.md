# RattleEchoes

<img src="docs/pictures/letters.png" width="560" alt="The letters C, A and D as thick solid bodies with bevelled edges">

# [Open the web page](https://glosbot.github.io/rattle-echoes/)

**CAD here means Coded Agentic Design.** You say what a part has to be. An agent writes it as a short program that you can read, and the kernel turns it into an exact solid and answers with numbers.

**A geometry kernel**: sketch, extrude, revolve, loft, round, cut, measure, write STEP. **A framework on top of it**, in which a design is a program with settings, and **three designs** that show how. Without outside packages and without `unsafe`, in the part of the language that both [Rattle](https://github.com/anthropics/rattle) and Rust understand: either compiler is enough.

| `join` | `cut` | `edge::fillet` | `edge::chamfer` |
| :---: | :---: | :---: | :---: |
| <img src="docs/pictures/flange-1.png" width="200" alt="A round disc with a round neck on it"> | <img src="docs/pictures/flange-2.png" width="200" alt="The same with a bore and six holes"> | <img src="docs/pictures/flange-3.png" width="200" alt="The same with a rounded corner between disc and neck"> | <img src="docs/pictures/flange-4.png" width="200" alt="The same with two bevelled rims"> |

A flange in four calls, by [one short file](kernel/echoes_kernel/examples/flange.rs). [A test](kernel/echoes_kernel/tests/examples.rs) compares its volume with the one worked out by hand. The letters are [bodies too](kernel/echoes_kernel/examples/letters.rs).

**State: under construction.** Good for trying and for reading. Not good yet for a product: [what is not checked, and what we know to be wrong](docs/validation.md#what-is-left).

**Source available.** The kernel is free for hobby, learning, experiments and public research, and [the files that you make](LICENSE.md#the-files-that-you-make) that way are yours. Work for money needs [a contract](COMMERCIAL.md). Everything around the kernel is under the MIT licence.

## Try it

On Linux, or in Ubuntu on Windows (WSL), on a PC with an x86-64 processor that has AVX2 (most since 2015), nothing has to be installed beside Python 3.11.4 or newer: Rattle's compiler [is in here](compiler/README.md), ready to use.

```
git clone https://github.com/glosbot/rattle-echoes rattle-echoes
cd rattle-echoes
python3 tools/rattle.py run maker build hello_box   # writes STEP, STL, 3MF and GLB into out/hello_box
python3 tools/rattle.py run app                     # the page: settings, 3D view, files. http://127.0.0.1:4180
```

With [rustup](https://rustup.rs), on any system that Rust knows:

```
cargo run --release -p maker -- build hello_box width=80
cargo run --release -p app
```

**[The first time, step by step](docs/start.md)**: what to install, what you see, how long it takes, which programs open the files, and what to do when something does not work.

<img src="docs/pictures/page.png" width="800" alt="The page in a browser: settings on the left, the pendant in 3D in the middle, files and parts on the right">

The page is a small window: one design at a time, build, look, export. **Full native support comes with glOS**, the system that this was made for. It will be released as source available soon.

Then **[make your own design](docs/your-own-design.md)** with settings, or **[build a part](docs/first-part.md)** with the kernel alone, in a project of your own. [More examples](kernel/README.md#try-it). What is Rattle here, and what is not: [docs/rattle.md](docs/rattle.md).

## The designs

| [hello_box](docs/designs/hello_box.md) | [te_sign_v3](docs/designs/te_sign_v3.md) | [icefinder_v0](docs/designs/icefinder_v0.md) |
| :---: | :---: | :---: |
| <img src="docs/pictures/hello_box.png" width="260" alt="A small box with its lid beside it"> | <img src="docs/pictures/te_sign_v3.png" width="260" alt="A faceted sign, higher than wide: a net of struts with windows between them"> | <img src="docs/pictures/icefinder_v0.png" width="260" alt="A round black pendant with an eyelet and a faceted emblem on its blue face"> |
| a box with a lid, the one to copy | a sign of plywood, 2.5 m high, with light behind it: 45 bodies | a round pendant with lights, boards and a drawer. Only a model so far |

**[A house](docs/designs/house.md)**, two bedrooms and two baths, put together from 5,962 solids with the kernel alone. [The film](docs/house.mp4) is made from the same solids, by [a tool](tools/film/README.md) that works for other designs too.

<a href="docs/house.mp4"><img src="docs/pictures/house-film.webp" width="720" alt="The house comes together: the walls rise from the plan, then floors, windows, furniture, trusses, roof, siding and stones; it is pulled apart once and closed again, and its windows light up at dusk"></a>

**[An electric SUV](docs/designs/electric_suv.md)**, 3,388 solids, from the cells of its battery to its paint. [The film](docs/electric_suv.mp4).

<a href="docs/electric_suv.mp4"><img src="docs/pictures/electric_suv.webp" width="720" alt="The electric SUV from the front: dark green, a line of light across its nose, three square lamps on each side"></a>

[**629 designs for 157 operations**](examples/CATALOG.md), from a hole step to a surface through curves: small assemblies of real things, each with settings, steps and measured sizes. Look there first when you wonder what an operation does and how it is called.

## What the kernel can do, and what not

| | |
| --- | --- |
| **Works** | sketches with constraints and dimensions, curves at a distance, areas between curves |
| | extrude, revolve, loft, sweep, pipes, letters from fonts |
| | threads, springs, holes for screws, ribs, bosses, snap hooks, lips |
| | round, bevel, hollow out, draft, push or replace single faces |
| | bend, twist, taper, raised and sunk letters on round faces |
| | sheet metal with bends and flat patterns, sculpted forms, lattices, bodies made of triangles |
| | cut, join, intersect, split, patterns, surfaces without thickness |
| | volumes and distances, sections, silhouettes, drawings with dimensions |
| | find and repair faults, a history of steps that can be changed |
| | in and out: STEP, IGES, BREP, STL, 3MF, GLB, OBJ, PLY, OFF, DXF; out: USD, SVG, PDF; in: SVG |
| **Missing** | SAT out; Fusion's own archive (F3D) |

Of 674 things that full kernels can do, 672 are here and 2 are missing: [the whole table](docs/operations.md). Of those that are here:

| | |
| ---: | --- |
| 574 | are compared with OpenCascade or OpenSCAD, by tests in this repository |
| 17 | are checked by tests of our own only |
| 81 | were compared only with Fusion 360, for parts that are not public. You cannot repeat that here |
| 0 | have no test that is named for them. Take them as not checked |

**[The validation report](docs/validation.md)** has it by operation, with what is proved and what is left. **[How a result is checked](docs/checking.md)** shows one comparison from beginning to end, and says what it does not prove. The sizes of screws, holes and threads come from published charts, formulas and in part from memory. Nobody has checked them against the standards themselves.

What it cannot do, it says in an error of [its kind](kernel/num/README.md): `Refused`, no program can do it with these sizes; `Missing`, not written yet; `Limit`, too large or too fine for this kernel. A wrong body without an error is a bug: please [tell us](https://github.com/glosbot/rattle-echoes/issues).

## What is where

| | |
| --- | --- |
| [`kernel/`](kernel/README.md) | fourteen crates, and [`echoes_kernel`](kernel/echoes_kernel/README.md), the one that a program names, with the examples. It needs nothing of the rest |
| [`framework/`](framework/echoes/README.md) | what a design is written with: `echoes`, the one crate that a design names; behind it `cad`, the calls and settings, `fusion` and `design`, which answer them; `material`, `picture`, `random`; [`maker`](framework/maker/README.md), the program |
| [`designs/`](designs/hello_box/README.md) | the three designs, each with its intent, its settings and its tests, [the house](designs/house/README.md) and [the SUV](designs/electric_suv/README.md) |
| [`examples/`](examples/README.md) | 629 designs for 157 operations: [the catalog](examples/CATALOG.md), their sources, and what OpenCascade measured in their STEP files |
| [`app/`](app/README.md) | the page for your browser, with a 3D view on three.js |
| [`compiler/`](compiler/README.md) | Rattle's compiler, packed |
| [`tools/`](tools/rattle.py) | `rattle.py` builds, starts and tests everything with that compiler; `lint.py` checks the rules; [`film/`](tools/film/README.md) makes a film of a design |
| [`docs/`](docs/index.html) | the page of the project, [the first time](docs/start.md), a first part, your own design, how results are checked, the table, how to use Rattle |
| [`.agent/`](.agent/00_gol/00_codex.md) | the rules, for people and for AI agents; how the kernel thinks; how to add to it |

Joining in: [CONTRIBUTING.md](CONTRIBUTING.md). A hole in it: [SECURITY.md](SECURITY.md). What changed: [CHANGELOG.md](CHANGELOG.md).

## Licence

| | |
| --- | --- |
| `kernel/`, for everything that is not done for money | free: [PolyForm Noncommercial 1.0.0](kernel/LICENSE) |
| `kernel/`, for a company that tries it out | free for less than 32 days: [PolyForm Free Trial 1.0.0](kernel/LICENSE-TRIAL) |
| `kernel/`, for all other work, also inside of a company | paid: [a contract](COMMERCIAL.md) |
| everything else | free: [MIT](LICENSE.md#mit-license) |

[LICENSE.md](LICENSE.md) says it exactly.

A few files come from others, under licences that allow this: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The framework is independent work that follows the names and the order of Autodesk Fusion's programming interface. It does not belong to Autodesk, and Autodesk has neither made nor checked it. OpenCascade and OpenSCAD are named to say what results were compared with. This project has no connection with any of them.
