# Faults of the kernel found while writing the designs of `shell`

## A rounding that stays in one skin beside a flat face: the wall is measured a little too thin

Input: a cylinder of 10 mm radius and 10 mm height (`draw::rod`), its bottom rim rounded with 2 mm (`fillet`), then `shell` with the top face open, `inside: 1.0`, `outside: 0.0`.

Came out: refused, "a wall of 1 mm behind face 2 (flat) and face 1 (a ring with the radius 2 mm), which leave only 0.99998 mm near (-3.71, 7.08, 1) is not written yet".

Should be: a sound shell. The inner skin of the rounding is a ring of 1 mm radius that goes on smoothly into the flat floor, so the wall is 1 mm everywhere. The missing 0.00002 mm lie within the fineness of the facets.

The same happens with 26 / 1.5 / 0.8 mm and 20 / 4 / 2 mm, and, for a turned body made with `revolve`, with walls that reach outwards (26 mm radius, rounding 1.5 mm, `outside: 2.0`). With a wall that is thicker than the rounding (10 / 2 / 3 mm) all is well. The design `bottle` therefore lets the wall grow inwards only and keeps it thicker than the rounding.
