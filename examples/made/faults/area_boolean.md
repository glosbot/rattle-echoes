# Faults found with `area_boolean`

## STEP: a wall that runs through the point where its ellipse or closed spline begins is not valid

The same fault as in `areas.md`, met through this operation, and with closed splines too. Smallest inputs: the common
part of a rectangle and one closed curve, pushed up by 2 mm, written with `io::step` and judged with OpenCascade.

```
rectangle (0, -30) to (40, 30): the start of the curve stays;   rectangle (-40, -30) to (0, 30): it is cut away
whole   Curve::Ellipse { frame: Frame::WORLD, major: 20.0, minor: 15.0 }, 0 .. TAU
halves  the same ellipse as two segments of one border, 0 .. PI and PI .. TAU
spline  Spline::through_closed of the 8 points (20 cos(i TAU / 8), 15 sin(i TAU / 8), 0), i = 0 .. 7
```

Expected: a valid solid of twice the area of `common`. Came:

| Input | area of `common`, mm2 | solid | volume in the file, mm3 | area in the file, mm2 |
| --- | --- | --- | --- | --- |
| whole, start stays | 471.238898 | not valid | -314.159581 | 1223.513043 |
| halves, start stays | 471.238898 | not valid | -314.159581 | 1223.513043 |
| spline, start stays | 471.161623 | not valid | -314.107749 | 1223.175903 |
| whole, start cut away | 471.238898 | valid | 942.477889 | 1112.995419 |
| spline, start cut away | 471.161623 | valid | 942.323246 | 1112.749575 |

In each of the three bad files one of the two B-spline faces of the round wall is the invalid one. Giving the ellipse as
two halves does not help, although `common` keeps the two pieces apart.

The jigsaw met it first: with the lake as two halves of an ellipse OpenCascade found 2 of 46 solids not valid, and with
the lake as one closed spline 2 of 46 again. The lake of `area_boolean_jigsaw` is now two open splines that meet in its
tips, and then all solids are valid. The other ellipses and closed splines in these designs stay whole, or are cut away
where they begin.
