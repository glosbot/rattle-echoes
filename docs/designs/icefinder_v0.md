# icefinder_v0

A round pendant, 77 mm across, with a relief of an iceberg, lights behind it, two circuit boards, a battery and a small drawer.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/icefinder_v0-dark.png">
  <img src="../pictures/icefinder_v0-light.png" width="800" alt="A round black case with a blue face that shows an iceberg, a bail at the top and a drawer at the edge">
</picture>

**Nothing of it has been printed, measured or worn.** It is a model to look at and to check.

```
cargo run --release -p maker -- build icefinder_v0
cargo run --release -p maker -- describe icefinder_v0
```

## What was compared

| With | What | Result |
| --- | --- | --- |
| its own page and the numbers it shares with its boards | parts, sizes, places, 67 checks of the plan | equal |
| files from Fusion 360 of three printed parts, made by the version in Python | faces, volume, places | mask plate and diffuser equal. The shell has 216 faces for 222: Fusion keeps borders in its round wall that are joined here |
| what Fusion 360 measured on that version | 95 numbers | 90 equal. Three steps differ by at most 0.12 mm³, two whole volumes by a millionth part |
| the other 30 bodies | | NOT RUN: there is no file of them from Fusion 360 |

The last two were compared for a version with the same bodies that is not public. You cannot repeat that here.

[Its page](../../designs/icefinder_v0/README.md) says what it is meant to be. Ten printed parts of an older pendant are the start, as [STEP files](../../designs/icefinder_v0/data/base_parts).
