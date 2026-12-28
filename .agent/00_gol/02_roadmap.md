# How work is planned

**The list** is [docs/operations.md](../../docs/operations.md). Everyday operations come before special ones. [What is left](../../docs/validation.md#what-is-left) sorts it. Whoever starts one opens an issue with its name, so that two people do not write the same.

**A package of work** says in a few lines:

- what somebody can do afterwards that they cannot do now;
- which files it touches, and which it leaves alone;
- with what the result is compared.

**Handing over** says what was done, the counts of the tests, what is NOT RUN, and what was assumed.

**Accepted** is a package when somebody else has run its tests and seen the comparison. A picture that looks right is not a comparison.

## Next

1. The missing variants of the everyday operations, those of rounding first.
2. A named test for each line of the table that only says "in the code".
3. What the framework still says `missing` or `assumed` for.
4. More contracts. Only `num` has one that says what comes out. Next: that each solid an operation hands out is closed. [All claims](../../docs/validation.md#to-prove).
