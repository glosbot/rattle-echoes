# With Rattle

[Rattle](https://github.com/anthropics/rattle) is a language close to Rust whose programs can be proved. The kernel, the framework, the designs and the page are written in the part that both understand. So there are two ways to build the same files: with Rust, or with Rattle's own compiler from beginning to end.

## The compiler is here

[`compiler/`](../compiler/README.md) holds it, ready to use. You need Linux on x86-64 with AVX2 (Ubuntu in WSL on Windows is one) and Python 3.11.4 or newer, and nothing else: no Rust, no download.

```
cd rattle-echoes
python3 tools/rattle.py run maker build hello_box       # a design into files, in out/hello_box
python3 tools/rattle.py run app                         # the page, http://127.0.0.1:4180
python3 tools/rattle.py run echoes --example test_box   # an example of a crate
python3 tools/rattle.py test num                        # the tests of one crate
```

The first call unpacks the compiler and compiles the crates that it needs; later ones take what is there. [`tools/rattle.py`](../tools/rattle.py) lists all commands and switches in its first lines. For the kernel alone there is [`kernel/build.py`](../kernel/build.py), which takes any checkout of Rattle: `RATTLE=FOLDER python3 build.py test`.

These builds are **not proofs**: they say that everything compiles with Rattle, and the tests say that it works.

## The same result as with Rust

On 26 December 2026 each design was built with both compilers, and the files were compared:

| | |
| --- | --- |
| hello_box | all four files are the same, byte for byte |
| te_sign_v3 | the same bodies and triangles. 209 of 149,586 numbers in the STEP file differ, by less than 0.000000000001 mm |
| icefinder_v0 | the same 33 bodies with the same numbers of faces, edges and corners. Numbers differ in their last digits, and one curve has 12 points more |

The reason: sine, square root and the like come from the library of each language and are rounded differently in the last digit.

## What is not Rattle

The page in the browser, with its 3D viewer, is JavaScript. The tools that build and check are Python. OpenCascade and OpenSCAD only judge results in tests; no program here contains them.

## Build the compiler yourself

You don't have to trust the file in `compiler/`. Building it takes one to six hours. Rattle's README says that it needs Linux on x86-64 with AVX2, 32 GB of memory, gcc, [rustup](https://rustup.rs) and Bash 4.4 or newer.

```
git clone https://github.com/anthropics/rattle
cd rattle
git checkout 3237c1496bb7566637d2bacf51c67d8c984d4e56
cd rattle                                                     # the folder with bootstrap.sh
(cd ../antt && rustup target add x86_64-unknown-linux-musl)
./bootstrap.sh                                                # gives build/rattle
sha256sum build/rattle                                        # compare it with the one in compiler/README.md
export RATTLE=$PWD                                            # from now on the tools take yours
```

That commit is the one that everything was tested with. If something there differs from this page, Rattle's README is right. Paths of folders can be written into the program, so another checksum alone does not say that something is wrong.

## What is proved

[The validation report](validation.md#proofs) says it for each crate, with the day and the time it took. No undefined behaviour is one thing, a right shape another: only the first is proved. [What a proof here says, and what it rests on](../kernel/README.md#what-is-proved).
