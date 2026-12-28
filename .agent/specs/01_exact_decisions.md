# Exact decisions

Geometry programs fail when two answers about the same points contradict each other: a point is left of a line, but the line is not right of the point. So every decision about a side or an order is computed **without rounding**. A result is a rounded number; a decision never depends on one.

1. **Quick first.** The plain formula, compared with the largest error that it can have. Nearly always that settles it.
2. **Exact if it is close.** The same formula as a sum of 64-bit numbers that loses nothing. Its sign counts.
3. **Zero means zero.** "In the plane" is exactly in the plane, not nearly.
4. **Ties are broken the same way each time**, as if one body were moved by an endlessly small step. So faces that lie on each other leave no skin and no gap.

`num::side_of_line`, `num::side_of_plane` and `num::sign_of_sum` do this. Nobody writes a second one.

**Tolerances** are for the input, not for decisions: faces up to 2e-6 mm apart count as touching (twice `body::solid::TOLERANCE`), and an outline may have gaps of 0.00005 mm (`area2d::closed`). Each is a named constant with its reason.

**Same input, same bits**, for one build on one system. No clock, no random seed, no order that depends on threads or on addresses.
