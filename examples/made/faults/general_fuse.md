# Faults found while the designs of `general_fuse` were made

## `divide` of three balls takes longer than a second

Smallest input tried: three balls of radius 36 whose middles make an equilateral triangle of side 40.

What came out: the seven cells, after about 4 s (9 to 15 s before). The three balls have 1.15 million triangles, because a facet
stays within 0.002 mm of its ball, and every step goes through all of them once. What should have come out: the same in
about a second.
