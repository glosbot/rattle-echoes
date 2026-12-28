# A hole in it

Please do not open a public issue. On GitHub choose **Security**, then **Report a vulnerability**, or write to admin@glosbot.ai. You get an answer there.

What counts: a file or an input that makes the kernel do more than return an error. The places to look first are the readers in [`kernel/io`](kernel/io/README.md): STEP, zip, PNG, JSON, fonts and the store.

What to know when you use it with files from strangers:

- The kernel has no `unsafe`. It gets bytes: it opens no connection, and no file except fonts when you ask it to look for them.
- The readers are tested with thousands of files with random damage, see `kernel/io/tests/damaged.rs`. That is no proof: a crash or an endless run is still possible.
- A design is a program: read one from strangers before you run it. `maker` itself writes only into the folder that you name.
- Give it a limit of time and memory from outside.

Only the newest version gets corrections.
