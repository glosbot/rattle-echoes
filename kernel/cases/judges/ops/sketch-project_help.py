# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""What the cases `sketch-project_*` share; no cases of its own. Bodies and curves are rows of numbers as in
`sections_parts.py`, with two more kinds of curves: 4 piece of an ellipse: both half axes, middle, axis, direction of angle 0,
both angles in degrees. 5 coil around z: radius, pitch, turns, middle of its foot.
"""
import os
import sys
from math import cos, pi, radians, sin, sqrt

sys.path.insert(0, os.path.dirname(__file__))
import numpy as np
import occt
from OCP.BRep import BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepAlgoAPI import BRepAlgoAPI_BuilderAlgo
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeWire
from OCP.BRepGProp import BRepGProp
from OCP.Geom import Geom_BSplineCurve, Geom_Plane
from OCP.GeomProjLib import GeomProjLib
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopTools import TopTools_ListOfShape
from OCP.gp import gp_Ax3, gp_Dir, gp_Elips, gp_Pln, gp_Trsf
from sections_parts import body, edge, flat, lines, measured, outlines, real, through
from sections_parts import curve as simple
from sections_shadow import flattened

CASES = []
X, Y, Z = [1, 0, 0], [0, 1, 0], [0, 0, 1]


def curve(row):
    a = list(map(float, row[1:]))
    if row[0] == 4:
        oval = gp_Elips(occt.frame(a[2:5], a[5:8], a[8:11]), a[0], a[1])
        return edge(oval) if abs(a[12] - a[11]) == 360 else edge(oval, radians(a[11]), radians(a[12]))
    return simple(row)


def curves(rows):
    """The curves of rows. A coil comes in half turns: OpenCascade finds parts of two edges that lie on each other, but not
    those of one edge."""
    found = []
    for row in rows:
        if row[0] != 5:
            found.append(curve(row))
            continue
        r, pitch, turns, *at = map(float, row[1:])
        for i in range(round(2 * turns)):
            t = np.linspace(i * pi, (i + 1) * pi, 241)
            places = [(at[0] + r * cos(x), at[1] + r * sin(x), at[2] + pitch * x / 2 / pi) for x in t]
            found.append(through(places))
    return found


def axes(p):
    place = occt.frame(p.origin, p.up, p.along)
    return [np.array([v.X(), v.Y(), v.Z()]) for v in
            (place.Location(), place.XDirection(), place.YDirection(), place.Direction())]


def look(p):
    """The direction of the light, and the point from which it comes, if it does."""
    given = np.array(p.look, dtype=float)
    return (given - axes(p)[0], given) if p.from_point else (given / np.linalg.norm(given), None)


def thrown(e, p):
    """An edge as it falls onto the plane, in space: nothing where it is seen from its end."""
    at, x, y, z = axes(p)
    way, eye = look(p)
    if eye is not None:
        parts = flattened(e, at, x, y, z, eye)
        return [e for part in parts for e in lines(occt.placed(part, back(p)))]
    curve_ = BRepAdaptor_Curve(e)
    first, last = curve_.FirstParameter(), curve_.LastParameter()

    def fall(t):
        q = curve_.Value(float(t))
        q = np.array([q.X(), q.Y(), q.Z()])
        return q - way * ((q - at) @ z / (way @ z))
    places = [fall(t) for t in np.linspace(first, last, 721)]
    from_ = max(places, key=lambda q: np.linalg.norm(q - places[0]))
    to = max(places, key=lambda q: np.linalg.norm(q - from_))
    if np.linalg.norm(to - from_) < 1e-6:
        return []
    along = (to - from_) / np.linalg.norm(to - from_)
    if max(np.linalg.norm(np.cross(q - from_, along)) for q in places) < 1e-7:
        # It may turn back between two of the places
        return [occt.line(from_, to)] if curve_.GetType().name == 'GeomAbs_Line' else [turned(curve_, fall, along)]
    plane = Geom_Plane(gp_Pln(gp_Ax3(occt.frame(p.origin, p.up, p.along))))
    own = BRep_Tool.Curve_s(e, 0.0, 1.0)
    fallen = GeomProjLib.ProjectOnPlane_s(own, plane, gp_Dir(*way), True)
    halves = folded(fallen, first, last)
    if halves:
        return halves
    if fallen.IsPeriodic() and last - first >= fallen.Period() - 1e-9:
        return [edge(fallen)]
    return [edge(fallen, first, last)]


def folded(fallen, first, last):
    """A curve that turns back, divided where it does, so that the two ways can be seen to lie on each other."""
    if fallen.DynamicType().Name() != 'Geom_BSplineCurve':
        return None
    from OCP.gp import gp_Pnt, gp_Vec

    def way(t):
        p_, v = gp_Pnt(), gp_Vec()
        fallen.D1(float(t), p_, v)
        return np.array([v.X(), v.Y(), v.Z()])
    t = np.linspace(first, last, 2003)
    ways = [way(s) for s in t]
    fast = max(np.linalg.norm(w) for w in ways)
    stops, old = [first], None
    for s, w in zip(t, ways):
        if np.linalg.norm(w) <= 1e-6 * fast:
            continue
        if old is not None and old[1] @ w < 0:
            low, high = old[0], s
            for _ in range(60):
                m = (low + high) / 2
                low, high = (m, high) if way(m) @ old[1] > 0 else (low, m)
            stops.append((low + high) / 2)
        old = (s, w)
    if len(stops) == 1:
        return None
    # Pieces at the ends that are nothing but digits
    stops = [stops[0]] + [s for s in stops[1:] if min(s - first, last - s) > 1e-7 * (last - first)] + [last]
    return [edge(fallen, a, b) for a, b in zip(stops, stops[1:])]


def turned(curve_, fall, along):
    """The line that a curve covers to and fro, with the places where it turns back found by thirds."""
    first, last = curve_.FirstParameter(), curve_.LastParameter()
    t = np.linspace(first, last, 721)
    ends = []
    for sign in (-1, 1):
        value = [sign * (fall(s) @ along) for s in t]
        i = int(np.argmax(value))
        low, high = t[max(i - 1, 0)], t[min(i + 1, 720)]
        for _ in range(100):
            a, b = low + (high - low) / 3, high - (high - low) / 3
            if sign * (fall(a) @ along) < sign * (fall(b) @ along):
                low = a
            else:
                high = b
        ends.append(max((fall(s) for s in (low, high, first, last)), key=lambda q: sign * (q @ along)))
    return occt.line(*ends)


def back(p):
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(occt.frame(p.origin, p.up, p.along)))
    return change.Inverted()


def once(edges):
    """The edges with every place once: divided where they meet, each part one time."""
    if len(edges) < 2:
        return edges
    all_, build = TopTools_ListOfShape(), BRepAlgoAPI_BuilderAlgo()
    for e in edges:
        all_.Append(e)
    build.SetArguments(all_)
    build.SetFuzzyValue(2e-6)
    build.Build()
    return lines(occt.done(build, 'division'))


def middle(e):
    """The middle of an edge that is seen from its end."""
    curve_ = BRepAdaptor_Curve(e)
    q = curve_.Value((curve_.FirstParameter() + curve_.LastParameter()) / 2)
    return np.array([q.X(), q.Y(), q.Z()])


def taken(edges, p):
    """What edges leave on the plane: length, centre and box of the curves there, and how many points."""
    found, points = [], []
    at, _, _, z = axes(p)
    way, eye = look(p)
    for e in edges:
        own = thrown(e, p)
        found += own
        if not own:
            q = middle(e)
            on = way if eye is None else q - eye
            points.append(q - on * ((q - at) @ z / (on @ z)))
    return answer(found, points, p)


def answer(found, points, p):
    ends = []
    for e in found:
        curve_ = BRepAdaptor_Curve(e)
        for t in (curve_.FirstParameter(), curve_.LastParameter()):
            q = curve_.Value(t)
            ends.append(np.array([q.X(), q.Y(), q.Z()]))
    alone = []
    for q in points:
        if all(np.linalg.norm(q - other) > 1e-5 for other in ends + alone):
            alone.append(q)
    if not found:
        return {'single': len(alone)}
    values = measured(flat(occt.compound(once(found)), p.origin, p.up, p.along))
    values.pop('chains')
    return {**values, 'single': len(alone)}


def centre_of(face):
    about = GProp_GProps()
    BRepGProp.SurfaceProperties_s(face, about, 1e-9)
    q = about.CentreOfMass()
    return np.array([q.X(), q.Y(), q.Z()])


def chosen(shape, centres):
    """The faces of a body with these centres, or all."""
    faces = occt.parts(occt.merged(shape), TopAbs_FACE)
    if not centres:
        return faces
    kept = [f for f in faces if min(np.linalg.norm(centre_of(f) - np.array(c)) for c in centres) < 1e-3]
    assert len(kept) == len(centres), [centre_of(f) for f in faces]
    return kept


def rims(faces):
    """The edges around faces, each once and without the seams of round ones."""
    found = []
    for f in faces:
        for e in lines(f):
            if BRep_Tool.IsClosed_s(e, f):
                continue
            if not any(e.IsSame(other) for other in found):
                found.append(e)
    return found


def open_body(rows):
    """Surface bodies: each row is a height, then a curve that is pushed up by it."""
    walls = [occt.extrude(curve(row[1:]), row[0]) for row in rows]
    return walls[0] if len(walls) == 1 else occt.compound(walls)
