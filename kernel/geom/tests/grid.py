# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The table in grid.rs. Run it with the Python package cadquery-ocp 7.8.1 (OpenCascade 7.8.1)."""

from OCP.Approx import Approx_IsoParametric
from OCP.GeomAPI import GeomAPI_PointsToBSplineSurface
from OCP.gp import gp_Pnt
from OCP.TColgp import TColgp_Array2OfPnt

ROWS, COLUMNS = 12, 7


def height(i, j):
    return ((3 * i * i + 5 * i * j + 7 * j) % 11) / 4


for closed in (False, True):
    points = TColgp_Array2OfPnt(1, ROWS, 1, COLUMNS)
    for i in range(ROWS):
        for j in range(COLUMNS):
            points.SetValue(i + 1, j + 1, gp_Pnt(2.0 * i, 3.0 * j, height(i, j)))
    maker = GeomAPI_PointsToBSplineSurface()
    maker.Interpolate(points, Approx_IsoParametric, closed)
    surface = maker.Surface()
    print("closed along u" if closed else "open")
    for u, v in [(0.01, 0.02), (0.3, 0.45), (0.77, 0.99), (0.98, 0.5)]:
        p = surface.Value(u, v)
        print(f"    ([{u}, {v}], [{p.X()!r}, {p.Y()!r}, {p.Z()!r}]),")
