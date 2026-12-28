# Prove something

Rattle can prove that code keeps a contract for all inputs. Without a contract it still proves that the code has no undefined behaviour. [The report](../../docs/validation.md#proofs) says for which crates that is done, and [what is left to prove](../../docs/validation.md#to-prove).

```
export RATTLE=/path/to/rattle
cd kernel
python3 proved.py              # which proofs still hold; needs neither Rattle nor Linux
python3 prove.py prove num     # one crate; the report has the time and the memory of each
python3 prove.py prove feature fillet    # a look while you work: only what begins with fillet, not noted
python3 prove.py prove         # all whose proof is missing or out of date
python3 ../tools/validation.py # write the report anew
```

- **Contracts stand in `.rt` files**, which Rust does not read. `num/src/digits.rt` is the source; `python3 prove.py rust` writes `digits.rs` from it, and `python3 prove.py same` says whether the two still agree. Never edit the written file.
- **Specs** are in `specs/`, proofs in `proofs/`, as in Rattle's own library.
- **What is worth it**: small functions on which much depends. [claims.toml](../../kernel/claims.toml) says what comes next.
- **When memory runs short**, `prove.py` ends the step and goes on from what is checked already. If it makes no progress, give the computer swap space on an SSD: most of what the prover holds it seldom reads again. `ROOM=1` lets it go down to 1 GB of free memory instead of 2.
- **When Rattle does not support a form of Rust**, write it more simply: a closure that returns a `Vec` instead of a borrowed iterator, a function instead of a constant that holds a type of another crate.
- **Say exactly what is proved, and from what it follows.** Never write "verified" about the kernel.
- A contract that cannot be proved stays as it is and is reported as open. Do not weaken it until it passes.
