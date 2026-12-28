# hello_box

A box with a lid. The smallest complete design, and the one to copy.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/hello_box-dark.png">
  <img src="../pictures/hello_box-light.png" width="800" alt="An open box, and beside it its lid with the lip upwards">
</picture>

```
cargo run --release -p maker -- build hello_box                              # files in out/hello_box
cargo run --release -p maker -- build hello_box width=80 lid_enabled=false
cargo run --release -p maker -- describe hello_box                           # its six settings
```

## What was compared

| With | What |
| --- | --- |
| numbers worked out by hand | volume, size and faces of base and lid, with the usual settings and with others; where there is material and where there is none |
| its own page | names, defaults, ranges and steps of all settings |

The box was written in Python first. That version was NOT RUN for a comparison.

[Its page](../../designs/hello_box/README.md) says what it is meant to be. [The code](../../designs/hello_box/src/hello_box.rs)
