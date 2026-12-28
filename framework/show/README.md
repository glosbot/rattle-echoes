# show: pictures of operations

A picture and the size of what each operation of the kernel makes, drawn from the bodies themselves by the crate [`picture`](../picture). Each group of operations has one program:

```
cargo run --release -p show --example patterns FOLDER
```

It writes `FOLDER/OPERATION--VARIANT.png` for each variant, and `FOLDER/list.txt` with volume, area and number of faces beside the name of each picture. The program calls the kernel as anybody else would: when it ends with an error, the operation does not work. [`examples/trial.rs`](examples/trial.rs) shows how one is written.

Pictures show that a variant is there and looks right. That it is exact is what the cases in [`kernel/cases/judged`](../../kernel/cases/judged) are for.
