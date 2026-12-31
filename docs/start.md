# The first time

From nothing to a part in your own CAD program. Everything runs on your computer, and nothing is sent anywhere.

There are two ways, and both build the same source files:

| | [With Rattle](#with-rattle) | [With Rust](#with-rust) |
| --- | --- | --- |
| You need | Linux on x86-64 with AVX2, or Ubuntu in WSL on Windows | a computer that Rust runs on |
| To install | nothing beside git and Python 3.11.4 or newer: [the compiler is here](../compiler/README.md) | git, a C compiler, rustup |
| First design after | about 1 minute | about 2 minutes, and the download of Rust |
| Space on the disk | 0.7 GB | 1 GB |

## With Rattle

**1. The system.** On Windows, open PowerShell, install Ubuntu, restart if it asks for that, and open "Ubuntu" from the start menu. All other commands are typed there.

```powershell
wsl --install -d Ubuntu-24.04
```

On Linux you have it already. See whether all is there:

```sh
python3 --version                # 3.11.4 or newer
git --version
grep -c avx2 /proc/cpuinfo       # any number but 0
```

Something missing? `sudo apt update && sudo apt install -y git python3`

**2. This repository.**

```sh
git clone https://github.com/glosbot/rattle-echoes rattle-echoes
cd rattle-echoes
```

**3. A first design.**

```sh
python3 tools/rattle.py run maker build hello_box
```

The first call unpacks the compiler and compiles the kernel, the framework and the designs, which takes about a minute. The next ones take a second or two. You see:

```
hello_box_base               60.00 x 40.00 x 30.00 mm     15.552 cm³, 11 faces
hello_box_lid                60.00 x 40.00 x 4.00 mm      8.759 cm³, 11 faces
out/hello_box/hello_box.step (23075 bytes)
out/hello_box/hello_box.stl (2884 bytes)
out/hello_box/hello_box.3mf (1464 bytes)
out/hello_box/hello_box.glb (14240 bytes)
```

**4. The same with other values.** `list` names the designs, `describe` the settings of one.

```sh
python3 tools/rattle.py run maker list
python3 tools/rattle.py run maker describe hello_box
python3 tools/rattle.py run maker build hello_box width=80 lid_clearance=0.3
```

**5. The page.** The same designs with their settings and a 3D view, in your browser:

```sh
python3 tools/rattle.py run app
```

Open <http://127.0.0.1:4180>, also in the browser of Windows when it runs in WSL. Ctrl+C ends it. [More about it](../app/README.md)

<img src="pictures/page.png" width="800" alt="The page in a browser: settings on the left, a round black holder in 3D in the middle, files and parts on the right">

## With Rust

**1. The tools.** On Ubuntu and Debian:

```sh
sudo apt update && sudo apt install -y build-essential git curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain nightly-2026-08-15
. "$HOME/.cargo/env"
```

Elsewhere: [rustup.rs](https://rustup.rs) says how, and which C compiler it needs.

**2. This repository.** The first call of `cargo` in it installs the version of Rust that everything was tested with (nightly-2026-08-15).

```sh
git clone https://github.com/glosbot/rattle-echoes rattle-echoes
cd rattle-echoes
```

**3. Designs and the page.** The same words as above:

```sh
cargo run --release -p maker -- build hello_box
cargo run --release -p maker -- list
cargo run --release -p app
```

## Open the files

| File | Holds | For |
| --- | --- | --- |
| `.step` | exact faces, in mm | CAD programs: Fusion, FreeCAD, SolidWorks, Onshape and others |
| `.3mf` | triangles, in mm | slicers: Bambu Studio, PrusaSlicer, OrcaSlicer, Cura |
| `.stl` | triangles, without a unit (they are mm) | nearly everything |
| `.glb` | a scene with colours | Blender, web pages |

In WSL, `explorer.exe out` shows the folder in Windows.

## With glOS

This page is the small way: one design at a time, build, look, export. Full native support comes with glOS, the system that RattleEchoes was made for: designs, agents and the 3D view work together there. It will be released as source available soon.

## When something does not work

| You see | Do |
| --- | --- |
| `Illegal instruction` | The processor has no AVX2: take the way with Rust |
| The computer gets slow, or a step is `Killed` | Less at a time: `JOBS=2 python3 tools/rattle.py …`, or `cargo run -j 2 …`. A step needs up to 1 GB of memory |
| ``linker `cc` not found`` | `sudo apt install -y build-essential` |
| The address is in use | `run app --port 4181`, or `-p app -- --port 4181` |
| `Rattle needs Linux on x86-64` | Python runs on Windows or a Mac: type it in Ubuntu, or take the way with Rust |
| `te_sign_v3` asks for the font Arial | [Switch its labels off](designs/te_sign_v3.md), or name a folder that has the font: `--fonts FOLDER` |
| You want to start anew | Delete the folder `target`. Nothing is written outside this repository, but for Rust itself in `~/.cargo` and `~/.rustup` |

## What was tried

On 26 December 2026 a program typed the commands of this page, one after the other, in an empty home folder on Ubuntu 24.04 (WSL 2 on Windows 11), and compared what came.

| | |
| --- | --- |
| With Rattle | passed, without the network, and with the C compiler and linker of the system taken away |
| With Rust | passed, with the installer and packages of Rust 1.99 from a copy on that computer in place of the download |
| `wsl --install`, `sudo apt` | not tried by it: they change the system |
| Windows without WSL, macOS, Linux on ARM | not tried yet. The program uses nothing but Rust's own library, so the way with Rust should work; [tell us](https://github.com/glosbot/rattle-echoes/issues) |

## Next

- [Build a part](first-part.md): the kernel in a program of your own
- [Your own design](your-own-design.md): with settings, like those here
- [With Rattle](rattle.md): what is Rattle here, what is not, and how to build its compiler yourself
