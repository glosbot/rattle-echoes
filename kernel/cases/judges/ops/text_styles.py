# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Letters made bold, slanted, narrow or wide by computation, and lines under and through them.

A bold letter is everything that the plain one covers while it moves along a rectangle: to the right by the size, and up and
down by half of it. OpenSCAD has that sum of two shapes as `minkowski()`. OpenCascade gets it as the letter joined with
the area that each piece of its border sweeps, first to the right and then upwards.
"""
import math

from judge import Case
from occt import extrude, join
from ops.text_faces import DEJAVU, SANS, UNITS
from ops.text_lines import ALL, SERIF, Type, affine, codes, refusing, scad_font
from ops.text_lines import case as plain


def border(shape):
    """The edges of a flat shape, each cut where it turns along x or along y."""
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge
    from OCP.BRep import BRep_Tool
    from OCP.TopAbs import TopAbs_EDGE
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt, gp_Vec
    found, look = [], TopExp_Explorer(shape, TopAbs_EDGE)
    while look.More():
        edge = TopoDS.Edge_s(look.Current())
        look.Next()
        curve, seen = BRep_Tool.Curve_s(edge, 0.0, 0.0), BRepAdaptor_Curve(edge)
        a, b = seen.FirstParameter(), seen.LastParameter()

        def slope(t, axis):
            p, v = gp_Pnt(), gp_Vec()
            seen.D1(t, p, v)
            return v.Coord(axis) / (v.Magnitude() or 1.0)
        cuts = {a, b}
        for axis in (1, 2):
            low, high = a, b
            if slope(low, axis) * slope(high, axis) < 0 and min(abs(slope(t, axis)) for t in (a, b)) > 1e-9:
                for _ in range(80):
                    middle = (low + high) / 2
                    low, high = (middle, high) if slope(low, axis) * slope(middle, axis) > 0 else (low, middle)
                cuts.add(low)
        cuts = sorted(cuts)
        found += [(BRepBuilderAPI_MakeEdge(curve, s, e).Edge()) for s, e in zip(cuts, cuts[1:])]
    return found


def swept(face, step):
    """The face joined with what its border sweeps along a step."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
    from occt import moved
    parts = [face]
    for edge in border(face):
        seen = BRepAdaptor_Curve(edge)
        a, b = seen.Value(seen.FirstParameter()), seen.Value(seen.LastParameter())
        if abs((b.X() - a.X()) * step[1] - (b.Y() - a.Y()) * step[0]) < 1e-9:
            continue                                    # it lies along the step
        other = moved(edge, (*step, 0))
        wire = BRepBuilderAPI_MakeWire(edge)
        beside = lambda p: type(p)(p.X() + step[0], p.Y() + step[1], 0)
        wire.Add(BRepBuilderAPI_MakeEdge(b, beside(b)).Edge())
        from OCP.TopoDS import TopoDS
        wire.Add(TopoDS.Edge_s(other))
        wire.Add(BRepBuilderAPI_MakeEdge(beside(a), a).Edge())
        part = BRepBuilderAPI_MakeFace(wire.Wire(), True).Face()
        parts.append(part)
    one = ShapeUpgrade_UnifySameDomain(join(*parts), True, True, False)
    one.Build()
    return one.Shape()


def bold(p):
    from OCP.TopAbs import TopAbs_FACE
    from OCP.TopExp import TopExp_Explorer
    from occt import moved
    t = Type(p.font)
    size, more = p.height / UNITS, p.bold * UNITS
    lean, solids, x = math.tan(math.radians(p.slant)), [], 0.0
    for c in p.text:
        face = t.face(c)
        if face is not None:
            scale = affine(face, (0, 0), [t.scale, 0], [0, t.scale])
            wide = swept(scale, (more, 0.0))
            both = swept(moved(wide, (0, -more / 2, 0)), (0.0, more))
            right = [size * p.width, 0.0]
            both = affine(both, (x * right[0], 0.0), right, [lean * right[0], size])
            look = TopExp_Explorer(both, TopAbs_FACE)   # faces that were not made one are joined as solids
            while look.More():
                solids.append(extrude(look.Current(), 1.0))
                look.Next()
        x += t.wide(c) + more
    return join(*solids)


SCAD = '''
more = bold * units; sy = height / units; sx = sy * width;
w_ = [for (c = text) wide(c) + more];
raised_() for (i = [0 : len(text) - 1]) at2([add(w_, i) * sx, 0], [sx, 0], [sx * tan(slant), sy])
    minkowski() { flat(text[i]); translate([0, -more / 2]) square(more); }
'''


def case(name, why, text, **given):
    p = dict(ALL, text=codes(text), at=[0.0, 0.0], angle=0.0)
    p.update(given)
    return Case(name, why, p, occt=bold, scad=scad_font(p['font'], p['text']) + SCAD, fn=(96, 192, 384))


CASES = [
    case('bold_lines', 'Straight strokes: every one gets thicker by the same.', 'HET', bold=0.046875),
    case('bold_round', 'The curves of the new border are moved ones, with straight pieces between them.', 'so', bold=0.04),
    case('bold_hole', 'The openings of a and e get smaller.', 'age', bold=0.05, font=DEJAVU),
    case('bold_dot', 'Letters of two parts, i and the double point.', 'i:', bold=0.0625),
    case('bold_filled', 'So bold that the opening of the A is gone.', 'A', bold=0.25),
    case('bold_light', 'Hardly bolder: many short pieces.', 'S', bold=0.01),
    case('bold_serif', 'Letters with fine feet.', 'nk', bold=0.03, font=SERIF),
    case('bold_slanted', 'Bold first, then slanted and narrower.', 'Rob', bold=0.04, slant=12.0, width=0.8),
    plain('slanted', 'Computed slant: every height moves to the right by its part.', 'Slope', slant=12.0, fn=(384, 768, 1536)),
    plain('slanted_back', 'Slanted to the left, below and above the baseline.', 'jab', slant=-20.0, font=DEJAVU,
          fn=(96, 192, 384)),
    plain('narrow', 'Letters of 70 percent of their width.', 'narrow', width=0.7),
    plain('wide', 'Letters of twice their width.', 'wide', width=2.0, font=DEJAVU),
    plain('underlined', 'Where the letters reach into the line, both are one body.', 'jump', under=1),
    plain('struck', 'A line through the letters of two lines.', 'gone\nold', struck=1),
    plain('both_lines_slanted', 'Slanted, underlined, struck through and turned: the lines stay straight.', 'All of it',
          under=1, struck=1, slant=12.0, angle=30.0, at=[4.0, 4.0]),
    plain('bold_wrong', 'Letters cannot be thinner than they are.', 'A', bold=-0.1, refused='a size below 0'),
    plain('width_wrong', 'A width of nothing is refused.', 'A', width=0.0, refused='a width of 0'),
]
