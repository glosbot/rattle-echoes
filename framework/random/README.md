# random: the numbers of Python's `random` and of numpy for the same seed

A model that draws the tilt of its lenses or the places of its ribs from `random.Random(seed)` in Python has the same tilts and places here:

```rust
let mut random = random::Random::new(42);
random.random();                // 0.6394267984578837
random.uniform(-15.0, 15.0);    // -14.249677343319991
random.sample(36, 3);           // Some([17, 15, 14]): places in a list of 36
```

It stands alone: only the standard library, and no other crate of ours.

| Here | In Python |
| --- | --- |
| `Random::new(seed)`, `Random::from_pieces(pieces)` | `random.Random(seed)` with a whole number, of up to 64 bits or of any size |
| `random()` | `random()` |
| `uniform(a, b)` | `uniform(a, b)` with floats |
| `below(limit)`, `below_pieces(limit)` | `randrange(limit)` |
| `whole(first, last)` | `randint(first, last)` |
| `choice(items)` | `choice(items)` |
| `shuffle(items)` | `shuffle(items)` |
| `sample(count, size)` | `sample(range(count), size)`; also the places that `sample(items, size)` takes |
| `bits(count)` | `getrandbits(count)` |

Where Python raises an error because there is nothing to draw from, the answer is `None`, and nothing is drawn.

`numpy.random.default_rng(seed)` is another generator with other numbers:

| Here | In numpy |
| --- | --- |
| `Pcg64::new(seed)`, `Pcg64::from_pieces(pieces)` | `default_rng(seed)` with a whole number, of up to 64 bits or of any size |
| `random()` | `random()` |
| `uniform(low, high)` | `uniform(low, high)`; with `size=n` it is the same as `n` calls |

## Which algorithm

The generator is the Mersenne Twister MT19937: M. Matsumoto and T. Nishimura, "Mersenne Twister: A 623-dimensionally equidistributed uniform pseudorandom number generator", ACM Transactions on Modeling and Computer Simulation 8 (1998), 3–30. The seed goes into it with `init_by_array`, which its authors published in 2002, and two words of 32 bits make a fraction of 53 bits, as in their `genrand_res53`.

How the numbers are used follows what CPython 3.11 does: a whole number below a limit takes as many bits as the limit has, and again until it is below it; a sample comes from a list of all things when these are few, and otherwise from numbers that are drawn again when they were drawn before.

`Pcg64` is PCG64 with its output function XSL-RR: M. E. O'Neill, "PCG: A Family of Simple Fast Space-Efficient Statistically Good Algorithms for Random Number Generation", Harvey Mudd College, HMC-CS-2014-0905 (2014). The seed is spread over it as in numpy's `SeedSequence`.

It is written anew. Nothing is copied from the source of CPython, of numpy or of the authors; only the constants of the algorithms are the same.

## Limits

- Not for secrets: whoever sees 624 words in a row can work out all that follow.
- Seeds are whole numbers. What Python makes of a float, a text or bytes as the seed is left to the caller.
- Python's other distributions (`gauss`, `triangular`, `choices` and more) are not here.
- Of numpy there are only `random` and `uniform`. `integers`, `normal`, `choice`, `shuffle` and children of a seed are not here.

## Tests

`cargo test -p random` runs them. `tests/cpython.txt` has 1,500 rows of draws with the numbers of CPython 3.11.1; `python -I tests/make.py` writes it. `src/twister.rs` has the first numbers of the authors' own list. `tests/numpy.txt` has 500 seeds with the numbers of numpy 2.4.6; `python -I tests/make_numpy.py` writes it.
