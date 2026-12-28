# Found while writing the designs of `inside`

## STEP file of a part that holds many separate balls: memory grows with the square of their number

`io::step::model` for one part whose body is `draw::together` of N balls that lie apart (radius 0.8 mm, a flat field 4 to 8 mm
apart), seen as the most memory of the program `make`:

| balls in the largest part | memory |
| ---: | ---: |
| 143 | 2.0 GB |
| 257 | 5.8 GB |
| about 440 | more than 13 GB, ended by the computer |

Expected: some megabytes, growing with N. The pictures and all sizes of the same bodies need about 0.3 GB. Where in the
writer it happens is NOT RUN. The designs go around it: no part has more than about 150 balls, and the blocks of the bear are one
part for each layer.
