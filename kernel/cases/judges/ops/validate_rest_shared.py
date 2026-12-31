# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the files validate-rest-*.py share: it has no cases of its own."""
import math

from occt import Refused, length_of
from ops.curves_near import solid

try:
    from OCP.Bnd import Bnd_Box
    from OCP.BRep import BRep_Tool
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Section
    from OCP.BRepBndLib import BRepBndLib
    from OCP.TopAbs import TopAbs_EDGE
    from OCP.TopExp import TopExp, TopExp_Explorer
    from OCP.TopoDS import TopoDS
except ImportError:
    pass        # occt.py says that OpenCascade is missing

PI = math.pi
TAU = 2 * math.pi


def ellipse_length(a, b):
    """The perimeter of an ellipse, as an integral over a quarter."""
    return 4 * integral(lambda t: math.hypot(a * math.sin(t), b * math.cos(t)), 0, PI / 2)


def integral(f, a, b, n=2000):
    """Gauss-Legendre with three places in each of n parts."""
    h = (b - a) / n
    return sum(w * h / 2 * f(a + h * (i + 0.5 + u / 2)) for i in range(n)
               for u, w in ((-math.sqrt(0.6), 5 / 9), (0.0, 8 / 9), (math.sqrt(0.6), 5 / 9)))


def section(a, b):
    """The edges that two faces have in common, measured."""
    search = BRepAlgoAPI_Section(solid(a), solid(b), False)
    search.Approximation(True)
    search.Build()
    if not search.IsDone():
        raise Refused('OpenCascade finds no section')
    shape = search.Shape()
    edges, walk = [], TopExp_Explorer(shape, TopAbs_EDGE)
    while walk.More():
        edge = TopoDS.Edge_s(walk.Current())
        if not BRep_Tool.Degenerated_s(edge):
            edges.append(edge)
        walk.Next()
    if not edges:
        return {'length': 0.0, 'chains': 0}
    total, centre, box = 0.0, [0.0, 0.0, 0.0], Bnd_Box()
    ends = []
    for edge in edges:
        props = length_of(edge)
        c = props.CentreOfMass()
        total += props.Mass()
        centre = [centre[0] + c.X() * props.Mass(), centre[1] + c.Y() * props.Mass(), centre[2] + c.Z() * props.Mass()]
        BRepBndLib.AddOptimal_s(edge, box, False, False)
        here = []
        for vertex in (TopExp.FirstVertex_s(edge), TopExp.LastVertex_s(edge)):
            p = BRep_Tool.Pnt_s(vertex)
            here.append([p.X(), p.Y(), p.Z()])
        ends.append(here)
    # Edges with an end in common are one chain
    group = list(range(len(edges)))

    def root(i):
        while group[i] != i:
            i = group[i]
        return i
    for i in range(len(edges)):
        for j in range(i):
            if any(math.dist(p, q) < 1e-5 for p in ends[i] for q in ends[j]):
                group[root(i)] = root(j)
    box.SetGap(0.0)
    return {'length': total, 'centre': [c / total for c in centre], 'box': list(box.Get()),
            'chains': len({root(i) for i in range(len(edges))})}
