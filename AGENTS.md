# For AI agents

CAD here means Coded Agentic Design: a person says what a part has to be, you write it as a program, and numbers show that it is right. Read [.agent/00_gol/00_codex.md](.agent/00_gol/00_codex.md) first. Its laws hold for all work here.

| You want to | Read |
| --- | --- |
| change the kernel | [kernel/CONTRIBUTING.md](kernel/CONTRIBUTING.md), then the README of the crate |
| understand how it decides | [.agent/specs/](.agent/specs/01_exact_decisions.md) |
| choose work, or say what works | [docs/validation.md](docs/validation.md), and [how to renew it](.agent/specs/04_validation_report.md) |
| see how an operation is called | [examples/CATALOG.md](examples/CATALOG.md), then the source of the nearest design |
| add an operation | [.agent/skills/01_add_an_operation.md](.agent/skills/01_add_an_operation.md) |
| change the framework or a design | the README of the crate; [cad](framework/cad/README.md) says how a design is written |
| make a film of a design | [.agent/skills/04_film_a_design.md](.agent/skills/04_film_a_design.md) |
| build it with Rattle | [docs/rattle.md](docs/rattle.md) |

There are two workspaces: `kernel/`, and the folder above it for `framework/` and `designs/`. Test in the right one: `cargo test --release -p CRATE`, and once at the end `--workspace` instead of `-p CRATE` (more than an hour in `kernel/`). Rules: `python3 tools/lint.py`.
