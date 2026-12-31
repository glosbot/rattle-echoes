# Mould: faults found

## The outer edge of a parting surface has triangles that are too coarse

Input: `mould_grip_pad` with the values at the start, the part "Parting surface", a flat face whose outer border is made of
arcs of several hundred millimetres.

- Came out: the area of 1,056,976.88 mm² is right, but the triangles together have 43.9 mm² less: they cut off the
  outer arc coarser than elsewhere.
- The two halves of the mould are not touched by it, because that edge lies far outside of the block: their triangles
  agree with their areas to 0.01 mm².
- Should have come out: triangles within 0.002 mm of the border, as everywhere else.
