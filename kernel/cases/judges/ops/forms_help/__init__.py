# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Subdivision surfaces for the judges, written without a look at our kernel's way of doing it.

A net is a list of points, a list of faces, sharp edges as rows [a, b, sharpness] and sharp points as rows [a, sharpness];
100 stands for "sharp for ever". `refined` is the step of Catmull and Clark (1978) with the sharp edges of DeRose, Kass and
Truong (1998), told as they tell it: new points are means of old ones.

- For OpenSCAD the net is refined 3, 4 and 5 times, its points go to their places on the surface, and it becomes a
  `polyhedron` of flat triangles.
- For OpenCascade every face of the net becomes one spline face. The net around a face is refined until the places on the
  surface that belong to a small square lie on one cubic, which is tried and not derived from any rule, and this cubic goes
  into the face. In special points that never happens; there the squares get so small that it no longer matters.
"""
import itertools
import math

import numpy as np
from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
from OCP.BRepClass3d import BRepClass3d_SolidClassifier
from OCP.BRepLib import BRepLib
from OCP.Geom import Geom_BSplineSurface
from OCP.gp import gp_Pnt
from OCP.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_IN, TopAbs_SHELL, TopAbs_VERTEX
from OCP.TopoDS import TopoDS

import occt
from judge import Case

EVER = 100
NONE = [[0]]
DEEP = 8            # squares in special points: a side of 1/256 of the face, and what is wrong there falls with the square of the side
EXACT = 1e-9        # so near lie the places of one cubic to it, as a part of the size of the net


class Net:
    """Points by any names, faces as tuples of names, and what is sharp."""

    def __init__(self, points, faces, edges=None, corners=None, rim=None):
        self.points, self.faces = points, faces
        self.edges, self.corners = edges or {}, corners or {}
        self.sides, self.at = {}, {}
        for number, face in enumerate(faces):
            for a, b in zip(face, face[1:] + face[:1]):
                self.sides.setdefault(frozenset((a, b)), []).append(number)
                self.at.setdefault(a, []).append(number)
        self.ends = {}
        for pair in self.sides:
            a, b = pair
            self.ends.setdefault(a, []).append(b)
            self.ends.setdefault(b, []).append(a)
        # A net cut out of a larger one is told which of its edges are the real rim
        self.rim = {pair for pair, own in self.sides.items() if len(own) == 1} if rim is None else rim

    def sharpness(self, pair):
        return math.inf if pair in self.rim else self.edges.get(pair, 0)


def net(points, faces, edges=None, corners=None):
    ever = lambda s: math.inf if s >= EVER else s
    sharp = {frozenset((int(e[0]), int(e[1]))): ever(e[2]) for e in edges or [] if len(e) == 3}
    tips = {int(c[0]): ever(c[1]) for c in corners or [] if len(c) == 2}
    return Net(dict(enumerate(np.array(points, dtype=float))), [tuple(f) for f in faces], sharp, tips)


def mean(places):
    return sum(places) / len(places)


def moved(old, point, sharp):
    """Where a point goes when so many sharp edges end in it. `sharp` names their other ends, None is a corner."""
    p = old.points[point]
    if sharp is None or len(sharp) > 2:
        return p
    if len(sharp) == 2:
        return 0.75 * p + 0.125 * (old.points[sharp[0]] + old.points[sharp[1]])
    n = len(old.at[point])
    middles = mean([mean([old.points[q] for q in old.faces[f]]) for f in old.at[point]])
    halves = mean([0.5 * (p + old.points[q]) for q in old.ends[point]])
    return (middles + 2 * halves + (n - 3) * p) / n


def refined(old, only=None):
    """One step. `only` names points: then just the new faces that touch one of these are made, and all points that are
    needed for them. The new names are (point,), (edge) and (face) as tuples."""
    faces = range(len(old.faces)) if only is None else sorted({f for p in only for f in old.at[p]})
    points, made, edges, corners, rim = {}, [], {}, {}, set()

    def at_face(f):
        name = ('f', f)
        if name not in points:
            points[name] = mean([old.points[q] for q in old.faces[f]])
        return name

    def at_edge(a, b):
        pair = frozenset((a, b))
        name = ('e', pair)
        if name not in points:
            own, s = old.sides[pair], old.sharpness(pair)
            middle = 0.5 * (old.points[a] + old.points[b])
            smooth = middle
            if s < 1:
                if len(own) < 2:
                    return None
                smooth = mean([old.points[a], old.points[b], *(points[at_face(f)] for f in own)])
            points[name] = middle if s >= 1 else s * middle + (1 - s) * smooth
        return name

    def at_point(p):
        name = ('p', p)
        if name not in points:
            around = {q: old.sharpness(frozenset((p, q))) for q in old.ends[p]}
            own = old.corners.get(p, 0)
            now = [q for q, s in around.items() if s > 0]
            then = [q for q, s in around.items() if s > 1]
            one, two = moved(old, p, None if own > 0 else now), moved(old, p, None if own > 1 else then)
            ending = [s for s in [*around.values(), own] if 0 < s <= 1]
            share = np.mean(ending) if ending else 1.0
            points[name] = share * one + (1 - share) * two if ending else one
            if own > 1:
                corners[name] = own - 1
        return name
    for f in faces:
        face = old.faces[f]
        for k, p in enumerate(face):
            before, after = face[k - 1], face[(k + 1) % len(face)]
            four = (at_point(p), at_edge(p, after), at_face(f), at_edge(before, p))
            if None in four:
                continue
            made.append((four, f, k))
            for q in (after, before):
                pair, half = frozenset((p, q)), frozenset((('p', p), ('e', frozenset((p, q)))))
                if pair in old.rim:
                    rim.add(half)
                elif old.sharpness(pair) > 1:
                    edges[half] = old.sharpness(pair) - 1
    new = Net(points, [m[0] for m in made], edges, corners, rim)
    new.origin = [(m[1], m[2]) for m in made]
    return new


def near(whole, faces):
    """The part of a net around some faces: they and all that touch them in a point."""
    points = {p for f in faces for p in whole.faces[f]}
    keep = sorted({f for p in points for f in whole.at[p]})
    own = [whole.faces[f] for f in keep]
    used = {p for f in own for p in f}
    part = Net({p: whole.points[p] for p in used}, own,
               {e: s for e, s in whole.edges.items() if e <= used}, {p: s for p, s in whole.corners.items() if p in used},
               {e for e in whole.rim if e <= used})
    return part, [keep.index(f) for f in faces]


def place(whole, point):
    """Where a point comes to lie after endless steps."""
    around = {q: whole.sharpness(frozenset((point, q))) for q in whole.ends[point]}
    own = whole.corners.get(point, 0)
    finite = [s for s in [*around.values(), own] if 0 < s < math.inf]
    sharp = [q for q, s in around.items() if s > 0]
    p, faces = whole.points[point], [whole.faces[f] for f in whole.at[point]]
    if not finite and all(len(f) == 4 for f in faces) and len(sharp) != 1:
        if own or len(sharp) > 2:
            return p
        if len(sharp) == 2:
            return (4 * p + whole.points[sharp[0]] + whole.points[sharp[1]]) / 6
        n = len(faces)
        ends = sum(whole.points[q] for q in around)
        far = sum(whole.points[f[(f.index(point) + 2) % 4]] for f in faces)
        return (n * n * p + 4 * ends + far) / (n * (n + 5))
    # The end of a sharp edge, or something that is not sharp for ever: go on until it stands still
    part, name = near(whole, [whole.at[point][0]])[0], point
    part = Net({p: part.points[p] for f in whole.at[point] for p in whole.faces[f]}, faces, whole.edges, whole.corners,
               whole.rim)
    for _ in range(70):
        part = refined(part, [name])
        name = ('p', name)
        keep = [part.faces[f] for f in part.at[name]]
        part = Net({p: part.points[p] for f in keep for p in f}, keep, part.edges, part.corners, part.rim)
    return part.points[name]


def quads(whole):
    """The same surface as a net of faces with four corners only."""
    return whole if all(len(f) == 4 for f in whole.faces) else refined(whole)


SPOTS = [0, 1, 3, 4]                    # of 0..4, a quarter each
CUBIC = np.linalg.inv(np.array([[math.comb(3, k) * (t / 4) ** k * (1 - t / 4) ** (3 - k) for k in range(4)] for t in SPOTS]))


def grown(part, face, corner, steps):
    """The points of a face after some steps as a square table of names, from its corner `corner`, and the net there."""
    names = np.empty((2, 2), dtype=object)
    f = part.faces[face]
    f = f[corner:] + f[:corner]
    names[0, 0], names[1, 0], names[1, 1], names[0, 1] = f
    for _ in range(steps):
        n = len(names) - 1
        wide = np.empty((2 * n + 1, 2 * n + 1), dtype=object)
        known = {frozenset(q): k for k, q in enumerate(part.faces)}
        for i, j in itertools.product(range(n + 1), repeat=2):
            wide[2 * i, 2 * j] = ('p', names[i, j])
            if i < n:
                wide[2 * i + 1, 2 * j] = ('e', frozenset((names[i, j], names[i + 1, j])))
            if j < n:
                wide[2 * i, 2 * j + 1] = ('e', frozenset((names[i, j], names[i, j + 1])))
            if i < n and j < n:
                four = frozenset((names[i, j], names[i + 1, j], names[i + 1, j + 1], names[i, j + 1]))
                wide[2 * i + 1, 2 * j + 1] = ('f', known[four])
        part, names = refined(part), wide
    return part, names


def squares(part, face, size, step=0, at=(0, 0)):
    """Bezier points of all squares of a face: {(step, i, j): 4 x 4 points}."""
    deep, names = grown(part, face, 0, 2)
    spots = np.empty((5, 5, 3))
    for i, j in itertools.product(range(5), repeat=2):
        spots[i, j] = place(deep, names[i, j])
    four = spots[np.ix_(SPOTS, SPOTS)]
    bezier = np.einsum('ik,jl,klx->ijx', CUBIC, CUBIC, four)
    half = np.array([1, 3, 3, 1]) / 8
    off = [np.linalg.norm(np.einsum('i,j,ijx->x', half, half, bezier) - spots[2, 2])]
    for t, k in ((0, 0), (4, 3)):
        off += [np.linalg.norm(half @ bezier[k] - spots[t, 2]), np.linalg.norm(half @ bezier[:, k] - spots[2, t])]
    if max(off) < EXACT * size or step == DEEP:
        return {(step, *at): bezier}
    # The net after one step, and its four squares in the directions of this one
    found = {}
    next_, names = grown(part, face, 0, 1)
    known = {frozenset(q): k for k, q in enumerate(next_.faces)}
    for i, j in itertools.product(range(2), repeat=2):
        four = (names[i, j], names[i + 1, j], names[i + 1, j + 1], names[i, j + 1])
        own, (number,) = near(next_, [known[frozenset(four)]])
        own.faces[number] = four            # begins in the same corner
        own = Net(own.points, own.faces, own.edges, own.corners, own.rim)
        found.update(squares(own, number, size, step + 1, (2 * at[0] + i, 2 * at[1] + j)))
    return found


def piece(bezier, u, v):
    """The Bezier points of a part of a square, from u[0] to u[1] and v[0] to v[1]."""
    def cut(row, a, b):
        def polar(x, y, z):
            q = row
            for t in (x, y, z):
                q = q[:-1] * (1 - t) + q[1:] * t
            return q[0]
        return np.array([polar(a, a, a), polar(a, a, b), polar(a, b, b), polar(b, b, b)])
    return np.swapaxes(cut(np.swapaxes(cut(bezier, *u), 0, 1), *v), 0, 1)


def face_of(found):
    """One spline face out of the squares of a face."""
    deepest = max(k[0] for k in found)
    breaks = [sorted({x for (s, *at) in found for x in (at[way] * 2.0 ** -s, (at[way] + 1) * 2.0 ** -s)}) for way in (0, 1)]
    n, m = (len(b) - 1 for b in breaks)
    net_ = np.empty((3 * n + 1, 3 * m + 1, 3))
    for i, j in itertools.product(range(n), range(m)):
        (a, b), (c, d) = breaks[0][i:i + 2], breaks[1][j:j + 2]
        for s in range(deepest + 1):
            key = (s, int((a + b) / 2 * 2 ** s), int((c + d) / 2 * 2 ** s))
            if key in found:
                w = 2.0 ** s
                net_[3 * i:3 * i + 4, 3 * j:3 * j + 4] = piece(found[key], (a * w - key[1], b * w - key[1]),
                                                             (c * w - key[2], d * w - key[2]))
                break
    points = TColgp_Array2OfPnt(1, 3 * n + 1, 1, 3 * m + 1)
    for i, j in itertools.product(range(3 * n + 1), range(3 * m + 1)):
        points.SetValue(i + 1, j + 1, gp_Pnt(*map(float, net_[i, j])))
    knots, times = [], []
    for row in breaks:
        k, t = TColStd_Array1OfReal(1, len(row)), TColStd_Array1OfInteger(1, len(row))
        for i, x in enumerate(row):
            k.SetValue(i + 1, x)
            t.SetValue(i + 1, 4 if i in (0, len(row) - 1) else 3)
        knots.append(k)
        times.append(t)
    surface = Geom_BSplineSurface(points, knots[0], knots[1], times[0], times[1], 3, 3, False, False)
    # Knots at which the pieces go on evenly are not needed. Beside a special point they stay.
    size = float(np.ptp(net_.reshape(-1, 3), axis=0).max())
    for i in range(n, 1, -1):
        surface.RemoveUKnot(i, 1, 1e-8 * size) or surface.RemoveUKnot(i, 2, 1e-8 * size)
    for j in range(m, 1, -1):
        surface.RemoveVKnot(j, 1, 1e-8 * size) or surface.RemoveVKnot(j, 2, 1e-8 * size)
    flat = net_.reshape(-1, 3)
    normal = np.linalg.svd(flat - flat.mean(axis=0), full_matrices=False)[2][2]
    if abs((flat - flat.mean(axis=0)) @ normal).max() < 1e-8 * size:
        return flat_face(net_, breaks, surface)
    return BRepBuilderAPI_MakeFace(surface, 1e-7).Face()


def flat_face(net_, breaks, surface):
    """A flat face on a real plane, inside the same four curves."""
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeWire
    (u0, u1), (v0, v1) = ((b[0], b[-1]) for b in breaks)
    wire = BRepBuilderAPI_MakeWire()
    for curve, start, end in ((surface.VIso(v0), u0, u1), (surface.UIso(u1), v0, v1), (surface.VIso(v1), u0, u1),
                              (surface.UIso(u0), v0, v1)):
        wire.Add(BRepBuilderAPI_MakeEdge(curve, start, end).Edge())
    return occt.done(BRepBuilderAPI_MakeFace(wire.Wire(), True), 'a flat face')


def shape(whole):
    """The smooth surface of a net as a shape of OpenCascade: solids where it is closed, otherwise a sheet."""
    four = quads(whole)
    size = float(np.ptp(np.array(list(four.points.values())), axis=0).max())
    sewing = BRepBuilderAPI_Sewing(1e-6 * max(1.0, size / 100))
    for number in range(len(four.faces)):
        part, (own,) = near(four, [number])
        sewing.Add(face_of(squares(part, own, size)))
    sewing.Perform()
    sewn = sewing.SewedShape()
    shells = occt.parts(sewn, TopAbs_SHELL)
    if sewing.NbFreeEdges() or not shells:
        if not four.rim:
            occt.done(None, 'sewing')
        # The two borders of a face at a rounded corner of the net are one smooth curve
        joining = ShapeUpgrade_UnifySameDomain(sewn, True, False, True)
        joining.SetAngularTolerance(1e-3)
        joining.SetLinearTolerance(1e-6)
        joining.Build()
        return joining.Shape()
    solids = []
    for shell in shells:
        solid = BRepBuilderAPI_MakeSolid(shell).Solid()
        BRepLib.OrientClosedSolid_s(solid)
        solids.append(solid)
    # A shell inside another one is a cavity of it, one inside a cavity is a body again
    around = [[k for k, other in enumerate(solids) if k != i and inside(solid, other)] for i, solid in enumerate(solids)]
    bodies = []
    for i, solid in enumerate(solids):
        if len(around[i]) % 2 == 0:
            whole_ = BRepBuilderAPI_MakeSolid(occt.parts(solid, TopAbs_SHELL)[0])
            for k, inner in enumerate(solids):
                if i in around[k] and len(around[k]) == len(around[i]) + 1:
                    whole_.Add(TopoDS.Shell_s(occt.parts(inner, TopAbs_SHELL)[0].Reversed()))
            bodies.append(whole_.Solid())
    return bodies[0] if len(bodies) == 1 else occt.compound(bodies)


def inside(solid, other):
    """Whether a body whose skin does not meet that of the other one lies in it."""
    point = BRep_Tool.Pnt_s(occt.parts(solid, TopAbs_VERTEX)[0])
    return BRepClass3d_SolidClassifier(other, point, 1e-7).State() == TopAbs_IN


def triangles(whole, steps):
    """The net after some steps as flat triangles for OpenSCAD, each face from its middle. Its points are put where endless
    steps would lead them: only then the error falls evenly from step to step in special points too."""
    for _ in range(steps):
        whole = refined(whole)
    number = {p: i for i, p in enumerate(whole.points)}
    points, faces = [place(whole, p) for p in whole.points], []
    for face in whole.faces:
        points.append(mean([points[number[p]] for p in face]))
        for a, b in zip(face, face[1:] + face[:1]):
            faces.append([len(points) - 1, number[b], number[a]])       # OpenSCAD wants them clockwise
    row = lambda values: '[' + ','.join('%.17g' % x for x in values) + ']'
    return 'polyhedron(points=[%s], faces=[%s], convexity=10);' % (','.join(map(row, points)), ','.join(map(row, faces)))


def polyhedra(whole, fn):
    """The text for OpenSCAD: the net after so many steps that each edge has fn parts. With no
    `$fn`, as flat bodies are asked for, it is the net after one step."""
    texts = ['if ($fn == %d) { %s }' % (n, triangles(whole, round(math.log2(n)))) for n in fn]
    return '\n'.join([*texts, 'if (%s) { %s }' % (' && '.join('$fn != %d' % n for n in fn), triangles(whole, 1))])


def table(points):
    return [[float(x) for x in p] for p in points]


def case(name, why, given, make, fn=None, open_=False, **more):
    """A case whose answer is the smooth surface of the net that `make` works out from the parameters."""
    if open_:
        more['no_scad'] = 'OpenSCAD has no open skins'
    elif 'no_scad' not in more:
        # The box is met only as closely as the points come to its sides: coarse nets need more of them
        fn = fn or ((16, 32, 64) if len(given.get('faces', [])) <= 8 else (8, 16, 32))
        class P:
            pass
        p = P()
        p.__dict__.update(given)
        more.update(scad=lambda: polyhedra(make(p), fn), fn=fn)
    return Case(name, why, given, occt=lambda p: shape(make(p)), **more)
