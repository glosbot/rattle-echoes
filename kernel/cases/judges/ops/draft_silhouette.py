# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Faces divided along their silhouette, the line where the normal stands across a direction.

What is compared: the area of all faces that look along `pull`, of those that look against it, and the length of the lines
between two parts of one surface. `shadow` is the area that the body covers when somebody looks along the pull: the faces in front
of the line, each part times the slope of its normal; that is only the shadow where nothing hides behind something else.

OpenCascade finds the lines with the tool that it draws views with, HLRBRep_Algo, and its splitter divides the faces along them.
OpenSCAD finds the shadow with `projection()`. `part` is `post` with the radii r and r2 and the `height`, `ball`, `ring` with
the radii r and r2 around z, `bore`, a block of `size` around z with a hole of radius r along z, `rounding`, a block with a
rounding r at the edge x = size, z = size, `oval`, an ellipse r, r2 raised to `height`, or `barrel`: an ellipse with the half
axes r - 5 and r2 around (5, 0), turned around z and cut off at z = -h and z = h, where h is `height`.
"""
import math

import numpy as np

from judge import Case
from occt import (Refused, box, cone, cut, cylinder, edges, faces, fillet, middle_of_edge, near, normal_at, revolve, sphere,
                  torus, turned as turned_by)


def solid(p):
    if p.part == 'post':
        return cylinder(p.r, p.height) if p.r == p.r2 else cone(p.r, p.r2, p.height)
    if p.part == 'ball':
        return sphere(p.r)
    if p.part == 'ring':
        return torus(p.r, p.r2)
    if p.part == 'bore':
        x, y, z = p.size
        return cut(box(p.size, (-x / 2, -y / 2, 0)), cylinder(p.r, z + 2, (0, 0, -1)))
    if p.part == 'rounding':
        plain = box(p.size)
        return fillet(plain, p.r, edges(plain, lambda x, y, z: near(x, p.size[0]) and near(z, p.size[2])))
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
    from OCP.gp import gp_Ax2, gp_Dir, gp_Elips, gp_Pnt
    from occt import extrude, line
    if p.part == 'oval':
        ellipse = gp_Elips(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0)), p.r, p.r2)
        wire = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(ellipse).Edge()).Wire()
        return extrude(BRepBuilderAPI_MakeFace(wire).Face(), p.height)
    if p.part == 'barrel':
        # The longer half axis comes first
        ellipse = gp_Elips(gp_Ax2(gp_Pnt(5, 0, 0), gp_Dir(0, -1, 0), gp_Dir(0, 0, 1)), p.r2, p.r - 5)
        t = math.asin(p.height / p.r2)
        side = lambda s: (5 + (p.r - 5) * math.cos(t), 0, s * p.height)
        arc = BRepBuilderAPI_MakeEdge(ellipse, gp_Pnt(*side(-1)), gp_Pnt(*side(1))).Edge()
        if abs(middle_of_edge(arc)[0] - p.r) > 1e-6:
            arc = BRepBuilderAPI_MakeEdge(ellipse, gp_Pnt(*side(1)), gp_Pnt(*side(-1))).Edge()
        wire = BRepBuilderAPI_MakeWire()
        for edge in (arc, line(side(1), (0, 0, p.height)), line((0, 0, p.height), (0, 0, -p.height)),
                     line((0, 0, -p.height), side(-1))):
            wire.Add(edge)
        return revolve(BRepBuilderAPI_MakeFace(wire.Wire()).Face())
    raise ValueError(p.part)


def flux(face, way):
    """The area of a face as somebody sees it who looks along a direction, from its border: half the integral of
    (place x step) . direction, by Gauss's rule."""
    from OCP.BRep import BRep_Tool
    from OCP.BRepAdaptor import BRepAdaptor_Curve
    from OCP.TopAbs import TopAbs_EDGE, TopAbs_REVERSED
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    from OCP.gp import gp_Pnt, gp_Vec
    knots, weights = np.polynomial.legendre.leggauss(24)
    total, each = 0.0, TopExp_Explorer(face, TopAbs_EDGE)
    while each.More():
        edge = TopoDS.Edge_s(each.Current())
        each.Next()
        if BRep_Tool.Degenerated_s(edge):
            continue
        curve, sign = BRepAdaptor_Curve(edge), -1 if edge.Orientation() == TopAbs_REVERSED else 1
        ends = np.linspace(curve.FirstParameter(), curve.LastParameter(), 33)
        for low, high in zip(ends, ends[1:]):
            for x, w in zip(knots, weights):
                q, step = gp_Pnt(), gp_Vec()
                curve.D1(float((low + high) / 2 + x * (high - low) / 2), q, step)
                turn = np.cross([q.X(), q.Y(), q.Z()], [step.X(), step.Y(), step.Z()])
                total += sign * w * (high - low) / 4 * float(turn @ way)
    return total


def outlined(p):
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepGProp import BRepGProp
    from OCP.BRepTools import BRepTools
    from OCP.BRep import BRep_Tool
    from OCP.GProp import GProp_GProps
    from OCP.GeomAbs import GeomAbs_Plane
    from OCP.HLRAlgo import HLRAlgo_Projector
    from OCP.BRepAlgoAPI import BRepAlgoAPI_Splitter
    from OCP.BRepLib import BRepLib
    from OCP.HLRBRep import HLRBRep_Algo, HLRBRep_HLRToShape
    from OCP.TopTools import TopTools_ListOfShape
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt
    from occt import done, length_of
    shape, view = solid(p), HLRBRep_Algo()
    view.Add(shape, 0)
    view.Projector(HLRAlgo_Projector(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(*map(float, p.pull)))))
    view.Update()
    lines = HLRBRep_HLRToShape(view).OutLineVCompound3d()
    if lines is None or lines.IsNull():
        raise Refused('HLRBRep_Algo: no outline')
    BRepLib.BuildCurves3d_s(lines)
    maker, bodies, tools = BRepAlgoAPI_Splitter(), TopTools_ListOfShape(), TopTools_ListOfShape()
    if 'by' not in vars(p):
        bodies.Append(shape)
        for edge in edges(lines):
            tools.Append(edge)
    else:
        # Single faces, so that nothing closes the two halves
        for face in faces(shape):
            bodies.Append(face)
        # Its splitter does not take the lines on these surfaces. They lie in a plane or on a cylinder, which divides, too
        def oval():
            u = math.atan2(-p.pull[0] * p.r2, p.pull[1] * p.r)
            way = math.degrees(math.atan2(p.r2 * math.sin(u), p.r * math.cos(u)))
            return [turned_by(box((180, 90, 90), (-90, 0, -45)), way)]

        for tool in {'level': [box((90, 90, 50), (-45, -45, 0))], 'side': [box((50, 90, 90), (0, -45, -45))],
                     'ring': [box((50, 90, 90), (0, -45, -45)), cylinder(p.r, 90, (0, 0, -45))]}.get(p.by) or oval():
            tools.Append(tool)
    maker.SetArguments(bodies)
    maker.SetTools(tools)
    maker.Build()
    divided = done(maker, 'splitter')
    way = np.array(p.pull, float) / np.linalg.norm(p.pull)
    area, shadow, parts = {1: 0.0, 0: 0.0, -1: 0.0}, 0.0, []
    for face in faces(divided):
        props = GProp_GProps()
        # Its closer way, with a limit for the error, is wrong by 0.00001 on the wall of an ellipse
        BRepGProp.SurfaceProperties_s(face, props, *(() if p.part == 'oval' else (1e-10,)))
        u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
        places = [(u0 + (u1 - u0) * i / 12, v0 + (v1 - v0) * j / 12) for i in range(1, 12) for j in range(1, 12)]
        slopes = [float(np.dot(normal_at(face, uv)[1], way)) for uv in places if inside(face, uv)]
        most = max(slopes, key=abs)
        side = 0 if abs(most) < 1e-7 else 1 if most > 0 else -1
        area[side] += props.Mass()
        shadow += flux(face, way) if side == 1 else 0
        parts.append((face, side, BRepAdaptor_Surface(face).GetType()))
    # Parts of one surface that a seam divides are one; a line of the outline lies between front and back
    group, line = list(range(len(parts))), 0.0
    for i, (one, a, kind) in enumerate(parts):
        for k, (two, b, other) in enumerate(parts[:i]):
            shared = [e for e in edges(one) if any(e.IsSame(f) for f in edges(two)) and not BRep_Tool.Degenerated_s(e)]
            if shared and kind == other and (kind != GeomAbs_Plane or flat(one, two)):
                if a == b:
                    old, new = group[i], group[k]
                    group = [new if g == old else g for g in group]
                elif a and b:
                    line += sum(length_of(e).Mass() for e in shared)
    if not line:
        raise Refused('HLRBRep_Algo: no outline inside of the faces')
    return {'front': area[1], 'back': area[-1], 'shadow': shadow, 'line': line, 'pieces': len(set(group))}


def flat(one, two):
    """Whether two planes have the same direction."""
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    a, b = (BRepAdaptor_Surface(face).Plane().Axis() for face in (one, two))
    return a.IsParallel(b, 1e-9)


def inside(face, uv):
    from OCP.BRepClass import BRepClass_FaceClassifier
    from OCP.TopAbs import TopAbs_IN
    from OCP.gp import gp_Pnt2d
    return BRepClass_FaceClassifier(face, gp_Pnt2d(*uv), 1e-9).State() == TopAbs_IN


# What stands along `pull` is turned upright, and its shadow is a plate of 1 mm
SHADOW = '''module shadow() { q = pull / norm(pull); a = acos(q[2]);
  linear_extrude(1) projection() rotate(a = -a, v = norm([q[1], q[0]]) < 1e-9 ? [1, 0, 0] : [-q[1], q[0], 0]) children(); }
'''
SEEN = dict(scad_is=lambda m: {'shadow': m.volume})
POST = dict(part='post', r=10, r2=10, height=20, pull=[1, 0, 0])
CONE = dict(POST, r2=6)
BALL = dict(part='ball', r=10, pull=[0, 0, 1])
RING = dict(part='ring', r=20, r2=5, pull=[0, 0, 1], by='level')
PLAIN = SHADOW + 'shadow() cylinder(r1 = r, r2 = r2, h = height);'
BARREL = SHADOW + '''n = $fn / 2; e = asin(height / r2); shadow() rotate_extrude() polygon(concat([[0, -height]],
  [for (i = [0 : n]) let (t = -e + 2 * e * i / n) [5 + (r - 5) * cos(t), r2 * sin(t)]], [[0, height]]));'''
CLOSED = 'its splitter does not divide a ring or a barrel along a line that lies in no plane'
SHADE = lambda p: {'shadow': turned(p)['shadow']}
# An outermost line lies between two facets, so there have to be many of them
FINE = (768, 1536, 3072)
pi = math.pi


def cone_parts(p):
    """A cone, by the angle over which its normals look along the pull."""
    x, y, z = np.array(p.pull) / np.linalg.norm(p.pull)
    m = (p.r - p.r2) / p.height
    half = math.acos(max(-1, min(1, -m * z / math.hypot(x, y))))
    side = (p.r + p.r2) * p.height * math.sqrt(1 + m * m)     # times half the angle of a part, twice
    top, low = (pi * p.r2 ** 2, pi * p.r ** 2) if z > 1e-9 else (pi * p.r ** 2, pi * p.r2 ** 2) if z < -1e-9 else (0, 0)
    flat = math.sin(half) * math.hypot(x, y) + half * m * z   # the integral of the slope over half of the front
    return {'front': side * half + top, 'back': side * (pi - half) + low,
            'line': 2 * p.height * math.sqrt(1 + m * m), 'pieces': 4 if p.r2 else 3,
            'shadow': (p.r + p.r2) * p.height * flat + (top * abs(z))}


def turned(p):
    """A ring or a barrel, by Gauss's rule along the outline that is turned: at a place where its normal rises by b, the part
    over which somebody looks along the pull is 2 h wide with cos h = -tan b z / level."""
    x, y, z = np.array(p.pull) / np.linalg.norm(p.pull)
    level, ends = math.hypot(x, y), math.pi
    a, b, middle = (p.r2, p.r2, p.r) if p.part == 'ring' else (p.r - 5, p.r2, 5)
    if p.part == 'barrel':
        ends = math.asin(p.height / b)
    knots, weights = np.polynomial.legendre.leggauss(40)
    # The width has a bend where the whole turn begins to count
    steep = math.atan2(level, abs(z))       # the rise of such a normal
    bends = [math.atan2(b * math.sin(q), a * math.cos(q)) for q in (steep, -steep, math.pi - steep, steep - math.pi)]
    marks = sorted({-ends, ends, *(q for q in bends if -ends < q < ends), *(q for q in (-math.pi / 2, math.pi / 2) if abs(q) < ends)})
    front = back = shadow = 0.0
    for low, high in zip(marks, marks[1:]):
        for k, w in zip(knots, weights):
            # Closer places at both ends, where the width changes like a root
            t = low + (high - low) * (1 - math.cos(math.pi * (k + 1) / 2)) / 2
            w = w * math.pi / 2 * (high - low) / 2 * math.sin(math.pi * (k + 1) / 2)
            out, up = b * math.cos(t), a * math.sin(t)      # the normal; its length is that of the step along the outline
            far, size = middle + a * math.cos(t), math.hypot(out, up)
            if abs(up * z) >= abs(out) * level:
                half = math.pi if up * z > 0 else 0.0
            else:
                half = math.acos(-up * z / (abs(out) * level))
            side = 1 if out > 0 else -1
            front += w * far * size * 2 * half
            back += w * far * size * 2 * (math.pi - half)
            shadow += w * far * 2 * (side * out * level * math.sin(half) + up * z * half)
    if p.part == 'barrel':
        cap = math.pi * (middle + a * math.cos(ends)) ** 2 if abs(z) > 1e-9 else 0
        front, back, shadow = front + cap, back + cap, shadow + cap * abs(z)
    return {'front': front, 'back': back, 'shadow': shadow}


def oval_half(p):
    """Half the way around an ellipse, times the height."""
    t = np.arange(4096) * 2 * math.pi / 4096
    return float(np.hypot(p.r * np.sin(t), p.r2 * np.cos(t)).sum()) * math.pi / 4096 * p.height


CASES = [
    Case('post_from_the_side', 'Two straight lines along the axis.', POST, occt=outlined, scad=PLAIN, **SEEN, formula=cone_parts),
    Case('post_from_above_at_a_slope', 'The ends look along the pull and against it.', dict(POST, pull=[3, 1, 4]), occt=outlined,
         scad=PLAIN, **SEEN, formula=cone_parts),
    Case('cone_from_the_side', 'The lines lie across from each other only on a cylinder.', dict(CONE, pull=[1, 2, 0]),
         occt=outlined, scad=PLAIN, **SEEN, formula=cone_parts),
    Case('cone_from_below', 'Somebody sees more than half of it, or less.', dict(CONE, pull=[2, 0, -3]), occt=outlined,
         scad=PLAIN, **SEEN, fn=(192, 384, 768), formula=cone_parts),
    Case('cone_with_its_tip', 'Both lines end in the tip.', dict(CONE, r2=0, pull=[1, 0, 0.2]), occt=outlined, scad=PLAIN,
         **SEEN, fn=(192, 384, 768), formula=cone_parts),
    Case('ball', 'A circle around a ball that has no edge.', BALL, occt=outlined, scad=SHADOW + 'shadow() sphere(r);', **SEEN,
         formula=lambda p: {'front': 200 * pi, 'back': 200 * pi, 'shadow': 100 * pi, 'line': 20 * pi, 'pieces': 2}),
    Case('ball_aslant', 'The same from any other side.', dict(BALL, pull=[1, -2, 0.5]), occt=outlined,
         scad=SHADOW + 'shadow() sphere(r);', **SEEN, fn=(96, 192, 384),
         formula=lambda p: {'front': 200 * pi, 'back': 200 * pi, 'shadow': 100 * pi, 'line': 20 * pi, 'pieces': 2}),
    Case('ring_along_its_axis', 'The outer and the inner circle.', RING, occt=outlined,
         scad=SHADOW + 'shadow() rotate_extrude() translate([r, 0]) circle(r2);', **SEEN,
         formula=lambda p: dict(turned(p), line=80 * pi, pieces=2)),
    Case('ring_from_the_side', 'Four circles that cross each other.', dict(RING, pull=[1, 0, 0], by='ring'), occt=outlined, scad=None,
         no_scad='a part of the ring hides behind another one',
         formula=lambda p: dict(turned(p), line=80 * pi + 20 * pi, pieces=4)),
    Case('ring_aslant', 'Two closed lines that lie in no plane.',
         dict(part='ring', r=20, r2=5, pull=[1, 0.5, 2]), occt=None, no_occt=CLOSED,
         scad=SHADOW + 'shadow() rotate_extrude() translate([r, 0]) circle(r2);', **SEEN, formula=SHADE),
    Case('bore', 'Inside a hole the front is on the other side.', dict(part='bore', size=[40, 36, 15], r=8, pull=[1, 0, 0]),
         occt=outlined, scad=None, no_scad='the block hides the hole',
         formula=lambda p: {'front': 540 + 120 * pi, 'back': 540 + 120 * pi, 'line': 30, 'pieces': 8}),
    Case('rounding', 'The line runs along the middle of a rounding.',
         dict(part='rounding', size=[40, 30, 20], r=6, pull=[1, 0, -1]), occt=outlined, scad=None,
         no_scad='`projection()` of a rounding has facets that do not meet the line',
         formula=lambda p: {'front': 40 * 30 + 14 * 30 + 90 * pi / 2, 'back': 20 * 30 + 34 * 30 + 90 * pi / 2, 'line': 30,
                            'pieces': 8}),
    Case('oval', 'The straight walls over an ellipse.', dict(part='oval', r=15, r2=9, height=12, pull=[2, 3, 0], by='turn'), occt=outlined,
         scad=SHADOW + 'shadow() scale([r, r2, 1]) cylinder(r = 1, h = height);', **SEEN, fn=FINE,
         formula=lambda p: {'front': oval_half(p), 'back': oval_half(p), 'shadow': 2 * 12 * math.hypot(3 * 15, 2 * 9) / math.sqrt(13), 'line': 24, 'pieces': 4}),
    Case('barrel', 'A wall that bends in both directions.',
         dict(part='barrel', r=15, r2=20, height=12, pull=[1, 0, 0], by='side'), occt=outlined, scad=BARREL, **SEEN,
         formula=lambda p: dict(turned(p), pieces=4)),
    Case('barrel_aslant', 'There the line lies in no plane.',
         dict(part='barrel', r=15, r2=20, height=12, pull=[2, 1, 1]), occt=None, no_occt=CLOSED, scad=BARREL, **SEEN,
         formula=SHADE),
    Case('tiny', 'A ball of 0.01 mm.', dict(BALL, r=0.01, pull=[1, 1, 1]), occt=outlined, scad=None,
         no_scad='OpenSCAD has a grid of 0.000001 mm', formula=lambda p: {'front': 2e-4 * pi, 'back': 2e-4 * pi, 'pieces': 2}),
]
