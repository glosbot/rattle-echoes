# Rattle's compiler, ready to use

`rattle-3237c149.tar.xz` is the compiler of [Rattle](https://github.com/anthropics/rattle), the language that this project is written in, with its library. It is here so that nobody has to build it first, which takes one to six hours. [`tools/rattle.py`](../tools/rattle.py) unpacks it by itself:

```
python3 tools/rattle.py run maker build hello_box
```

| | |
| --- | --- |
| Runs on | Linux on x86-64 with AVX2, also Ubuntu in WSL on Windows. Nothing has to be installed beside Python 3.11.4 or newer |
| Size | 31 MB, unpacked 123 MB |
| Made from | [commit `3237c1496bb7566637d2bacf51c67d8c984d4e56`](https://github.com/anthropics/rattle/commit/3237c1496bb7566637d2bacf51c67d8c984d4e56), with its own `bootstrap.sh`, without any change |
| SHA-256 of this file | `48c1ea42efe68014cc4c9a49f0b489fc902a481c4105ff72115eddf19970aec8` |
| SHA-256 of the compiler in it, `build/rattle` | `f33002fbf311d44a0c1d4df229dbcbed5bdb06e401a992fb12f615fdc35747e0` |
| Licence | Apache 2.0, copyright 2026 Anthropic PBC. `LICENSE`, `NOTICE` and the licences of all that is linked into it (`notices/`) are inside |

This is not an official release of Rattle, and Anthropic has nothing to do with this copy.

**You don't have to trust it.** Build the compiler yourself, as [docs/rattle.md](../docs/rattle.md#build-the-compiler-yourself) says, and compare. The build that this file comes from gave, byte for byte, the compiler that others had published for the same commit. `RATTLE=FOLDER` in front of a command then takes yours.
