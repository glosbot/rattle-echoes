# Mould: faults found

## A pawn joined from cones and a ball is not divided: "its borders cross each other"

Input: a join of cones along x, each from (x, radius) to the next of (-40, 18) (-35, 18) (-31, 14) (-27, 14) (-24, 12)
(5, 5.5) (7, 10) (9, 10) (11.57, 7.07), and a ball of radius 11 at (20, 0, 0), whose surface passes through the last
point. Then `parting` along z and `split_mould` with a block x -50..41, y and z from -28 to 28.

- Came out: refused with "face 23, on a plane: its borders cross each other".
- Should have come out: the two halves.

The same pawn made by one `revolve` of its outline, the head as an arc, is divided without complaint, and the chess
pawn example makes it so.

## Not a fault, but a limit to know

A flat ring between two diameters of a part that lies on its side is refused: "a wall along the pull that both halves
of a mould have to form is not written yet". The documentation of `parting` names this as missing. The pawn therefore
changes its diameter by slopes only.
