# Check a crate with Rattle

You need Linux on x86-64 and [a built Rattle](../../docs/rattle.md).

```
export RATTLE=/path/to/rattle
cd kernel
python3 build.py check feature          # compile it with its tests, start nothing
python3 build.py test feature           # run its tests
python3 build.py test feature round     # only tests with this word in the name
FAST=yes python3 build.py test feature  # with all optimizations: slower to compile, quicker to run
```

A step runs again only when something that it reads has changed.

- It compiles with Rust and not with Rattle? [What Rattle refuses, met so far](../../kernel/README.md#build-and-test).
- A test gives another last digit? Then two builds disagree, which must not happen. Find the function; do not widen the test.
- "Passed with Rattle" means compiled and tested. It does not mean proved.
