# Errors

A caller must be able to tell what to do about one. `num::Error` has a kind and a text for people.

| Kind | Means | The caller |
| --- | --- | --- |
| `Refused` | no program can do it with these inputs, such as a rounding larger than its edge | may try another size |
| `Missing` | nobody has written it yet | picks another way, or writes it |
| `Limit` | it makes sense, but is too large or too fine for this kernel | makes it simpler, or goes on as after `Missing`. It says nothing about the design |
| `Broken` | a check of the kernel failed: a fault in the kernel | reports it; `case` may hold what repeats it |
| `Argument`, `Name` | for layers above that call the kernel from a script | corrects the script |

- Never a result with something left out. Never a wider tolerance than asked for.
- No input may cause a crash. An `assert!` is only for a duty of the caller, and the comment has a sentence that begins with "Panics".
- `Missing` is honest and welcome. The README of the crate lists it.
