# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Thicken: a surface body gets a wall thickness and becomes a solid.

`thickness` is positive to the side of the normals and negative to the other; with `symmetric` 1 it goes to EACH side.
Faces go to their parallel surfaces, sharp folds go on until those cross (never rounded), and the rims stand square to
the sheet along its free border. `shape` says what the sheet is:

polygons  `points` x y z one after the other; `faces` the corner numbers (from 0) of all faces one after the other,
          counter-clockwise seen from the side of the normal; `counts` the number of corners of each face.
cone      sector of a cone with its tip in the origin and the axis z: `half_angle` to the axis, `slant` length from the
          tip, `angle` of the sector from the x axis towards y. The normals point away from the axis.
spline    a B-spline surface: `degree` u v, `count` of control points u v, `knots_u`, `knots_v`, `points` x y z with u
          running fastest. The normal is d/du x d/dv.
oval      a spline surface, trimmed to the inside of an ellipse in (u, v): `oval` = centre u v and half axes u v.
zone      part of a ball around the origin: `radius`, `latitude` from and to, `angle` in longitude from the x axis
          towards y. The normals point away from the centre.
ring      flat face in z = 0, normal +z, between two rounded rectangles about the origin: `outer` and `inner` are width,
          height and corner radius.
cylinder  side of a cylinder about the z axis: `radius`, `height`, `angle`; normals away from the axis.
"""
from math import cos, pi, radians, sin, sqrt

import numpy as np

from judge import Case
from occt import Refused, check, extrude, line, polygon, revolve
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeSolid,
                                BRepBuilderAPI_MakeWire, BRepBuilderAPI_Sewing)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepFill import BRepFill
from OCP.BRepGProp import BRepGProp
from OCP.BRepLib import BRepLib
from OCP.BRepOffset import BRepOffset_MakeOffset, BRepOffset_Skin
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_BSplineSurface, Geom_CylindricalSurface, Geom_OffsetSurface
from OCP.Geom2d import Geom2d_Ellipse, Geom2d_Line
from OCP.GeomConvert import GeomConvert_ApproxSurface
from OCP.GeomAbs import GeomAbs_C1, GeomAbs_Intersection
from OCP.GProp import GProp_GProps
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TColStd import TColStd_Array1OfInteger, TColStd_Array1OfReal
from OCP.TopAbs import TopAbs_SHELL
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Ax22d, gp_Ax3, gp_Circ, gp_Dir, gp_Dir2d, gp_Pnt, gp_Pnt2d


def limits(p):
    """The two sides of the body, as distances along the normals."""
    t = p.thickness
    return (-abs(t), abs(t)) if p.symmetric else (min(t, 0), max(t, 0))


def solid_of(faces):
    """Sews faces that close a volume into a solid that looks outwards."""
    sew = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sew.Add(f)
    sew.Perform()
    found = TopExp_Explorer(sew.SewedShape(), TopAbs_SHELL)
    if not found.More():
        raise Refused('the faces do not close')
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(found.Current())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid


def by_offset(sheet, t):
    """OpenCascade's own way from a sheet to a solid with sharp folds, or None where its answer is not valid."""
    maker = BRepOffset_MakeOffset()
    maker.Initialize(sheet, float(t), 1e-7, BRepOffset_Skin, False, False, GeomAbs_Intersection, True)
    maker.MakeOffsetShape()
    if not maker.IsDone():
        return None
    found = TopExp_Explorer(maker.Shape(), TopAbs_SHELL)
    if not found.More():
        return None
    solid = BRepBuilderAPI_MakeSolid(TopoDS.Shell_s(found.Current())).Solid()
    BRepLib.OrientClosedSolid_s(solid)
    return solid if BRepCheck_Analyzer(solid).IsValid() else None


# Flat faces with sharp folds

def mesh(p):
    points = np.array(p.points, dtype=float).reshape(-1, 3)
    faces, at = [], 0
    for n in p.counts:
        faces.append(list(p.faces[at:at + n]))
        at += n
    assert at == len(p.faces)
    return points, faces


def normal_of(points, face):
    q = points[face]
    n = sum(np.cross(a, b) for a, b in zip(q, np.roll(q, -1, axis=0)))
    n = n / np.linalg.norm(n)
    assert np.abs((q - q[0]) @ n).max() < 1e-9, 'a face is not flat'
    return n


def border_of(faces):
    """The directed edges that only one face has: (from, to) -> face."""
    owner = {(a, b): i for i, f in enumerate(faces) for a, b in zip(f, f[1:] + f[:1])}
    return {(a, b): i for (a, b), i in owner.items() if (b, a) not in owner}


def moved_corners(points, faces, h, apart=None):
    """Where each corner goes when every face goes `h` along its normal."""
    if h == 0:
        return points.copy()
    normals = [normal_of(points, f) for f in faces]
    border = border_of(faces)
    result = points.copy()
    for v in range(len(points)):
        at = [i for i, f in enumerate(faces) if v in f]
        if not at:
            continue
        planes = []
        for i in at:
            if not any(np.linalg.norm(normals[i] - n) < 1e-9 for n in planes):
                planes.append(normals[i])
        if len(planes) == 1:
            result[v] = points[v] + h * planes[0]
            continue
        m = np.array(planes)
        rim = [(e, i) for e, i in border.items() if v in e]
        if len(planes) == 2 and rim:
            # A sharp fold ends at the border: each border edge, moved along its own normal, meets the moved fold line;
            # the corner is the middle of the two places.
            fold = np.cross(m[0], m[1])
            fold /= np.linalg.norm(fold)
            start = np.linalg.lstsq(m, m @ points[v] + h, rcond=None)[0]
            met = []
            for (a, b), i in rim:
                along = points[b] - points[a]
                from_ = points[v] + h * normals[i]
                s = np.linalg.lstsq(np.stack([fold, -along], axis=1), from_ - start, rcond=None)[0]
                there = start + s[0] * fold
                assert np.linalg.norm(there - (from_ + s[1] * along)) < 1e-8
                met.append(there)
            assert len(met) == 2
            result[v] = (met[0] + met[1]) / 2
            if apart is not None:
                apart.append(float(np.linalg.norm(met[0] - met[1])))
        else:
            x = np.linalg.lstsq(m, m @ points[v] + h, rcond=None)[0]
            assert np.abs(m @ (x - points[v]) - h).max() < 1e-8, 'the moved planes of a corner have no common point'
            result[v] = x
    return result


def skin(p):
    """The faces of the thick body as lists of corner places, counter-clockwise from outside; rims have four corners,
    and need not be flat: then they are the ruled faces between their two long edges."""
    points, faces = mesh(p)
    low, high = limits(p)
    a, b = moved_corners(points, faces, low), moved_corners(points, faces, high)
    for moved in (a, b):
        for f in faces:
            assert normal_of(moved, f) @ normal_of(points, f) > 0.999, 'a face turns over'
    flat = [b[f] for f in faces] + [a[f][::-1] for f in faces]
    rims = [np.array([a[i], a[j], b[j], b[i]]) for i, j in sorted(border_of(faces))]
    return flat, rims


def is_planar(q):
    return abs(np.linalg.det(q[1:] - q[0])) < 1e-9 * np.linalg.norm(q[2] - q[0]) * np.linalg.norm(q[3] - q[1])


def rims_meet_apart(p):
    """Whether at some corner the two square rims would end at two places of the fold line."""
    points, faces = mesh(p)
    apart = []
    for h in limits(p):
        moved_corners(points, faces, h, apart)
    return any(x > 1e-9 for x in apart)


def thick_polygons(p):
    """The solid: by BRepOffset where one side is thickened and the rims of every corner meet by themselves; otherwise
    from the corners, with plane faces and ruled faces. Where two rims end at different places BRepOffset keeps both
    places and hides the gap in the tolerance of one corner, so its solid is not the one asked for."""
    if not p.symmetric and not rims_meet_apart(p):
        points, faces = mesh(p)
        solid = by_offset(sewn([polygon(points[f]) for f in faces]), p.thickness)
        if solid is not None:
            return solid
    return built(p)


def sewn(faces):
    if len(faces) == 1:
        return faces[0]
    sew = BRepBuilderAPI_Sewing(1e-6)
    for f in faces:
        sew.Add(f)
    sew.Perform()
    return sew.SewedShape()


def built(p):
    flat, rims = skin(p)
    return solid_of([polygon(q) for q in flat] +
                    [polygon(q) if is_planar(q) else BRepFill.Face_s(line(q[0], q[1]), line(q[3], q[2]))
                     for q in rims])


def polygons_volume(p):
    """Exact also for ruled rims: the volume under a bilinear face is the mean of its two ways into triangles."""
    flat, rims = skin(p)

    def fan(q):
        return sum(np.linalg.det(np.array([q[0], q[i], q[i + 1]])) for i in range(1, len(q) - 1)) / 6
    return sum(map(fan, flat)) + sum((fan(q) + fan(np.roll(q, 1, axis=0))) / 2 for q in rims)


def polygons_scad(p):
    """One polyhedron. A rim that is not flat is four triangles about its middle: the volume under them is exactly that
    of the ruled face. A face with more than four corners is given as triangles: with CGAL, OpenSCAD 2025 refuses one
    whose corners lie beside their plane by a last digit."""
    flat, rims = skin(p)
    sides = []
    for q in flat:
        sides += [q] if len(q) <= 4 else [np.array([q[0], q[i], q[i + 1]]) for i in range(1, len(q) - 1)]
    for q in rims:
        if is_planar(q):
            sides.append(q)
        else:
            middle = q.mean(axis=0)
            sides += [np.array([q[i], q[(i + 1) % 4], middle]) for i in range(4)]
    places, loops = [], []
    for q in sides:
        loop = []
        for x in q:
            at = next((i for i, y in enumerate(places) if np.linalg.norm(x - y) < 1e-7), None)
            if at is None:
                at = len(places)
                places.append(x)
            loop.append(at)
        loops.append(loop[::-1])        # clockwise seen from outside, as OpenSCAD wants it
    return 'polyhedron([%s], %s, convexity = 10);' % (
        ', '.join('[%s]' % ', '.join(repr(float(c)) for c in x) for x in places), loops)


def polygons(name, why, points, faces, thickness, symmetric=0, split=False):
    given = dict(shape='polygons', points=[float(x) for p in points for x in p], faces=[i for f in faces for i in f],
                 counts=[len(f) for f in faces], thickness=thickness, symmetric=symmetric)
    p = type('P', (), given)
    more = {}
    if any(not is_planar(q) for q in skin(p)[1]):
        more['scad_is'] = lambda m: {'volume': m.volume, 'box': m.box}
        why += ' OpenSCAD has flat faces only: it judges volume and box.'
    elif split:
        more['scad_is'] = lambda m: {k: getattr(m, k) for k in ('volume', 'area', 'centre', 'box', 'inertia')}
        why += ' OpenSCAD moves corners to its grid and splits faces: its faces and edges are not counted.'
    return Case(name, why, given, occt=thick_polygons, scad=polygons_scad(p),
                formula=lambda p: {'volume': polygons_volume(p)}, **more)


def roof(name, why, starts, thickness, symmetric=0, split=False):
    """A ridge from (s, 0, 10) to (40, 0, 10) with feet at y = 15 and -15 that begin at x = a and b; `starts` is
    (s, a, b)."""
    s, a, b = starts
    points = [(s, 0, 10), (40, 0, 10), (a, 15, 0), (40, 15, 0), (b, -15, 0), (40, -15, 0)]
    return polygons(name, why, points, [[0, 1, 3, 2], [1, 0, 4, 5]], thickness, symmetric, split)


LOW = [(0, -80, 150), (260, -80, 150), (260, 80, 150), (0, 80, 150)]
HIGH = [(-36, -140, 270), (338, -140, 270), (338, 140, 270), (-36, 140, 270)]
TRAY = [[0, 1, 2, 3]] + [[(i + 1) % 4, i, 4 + i, 4 + (i + 1) % 4] for i in range(4)]


def tray(name, why, thickness, symmetric=0):
    return polygons(name, why, LOW + HIGH, TRAY, thickness, symmetric)


def football():
    """The truncated icosahedron of side 40: corners, and faces counter-clockwise from outside, hexagons first."""
    g = (1 + sqrt(5)) / 2
    turns = lambda v: [(v[0], v[1], v[2]), (v[2], v[0], v[1]), (v[1], v[2], v[0])]
    signs = lambda v: sorted({(v[0] * a, v[1] * b, v[2] * c) for a in (1, -1) for b in (1, -1) for c in (1, -1)})
    corners = np.array(sorted({q for v in ((0, 1, 3 * g), (1, 2 + g, 2 * g), (g, 2, g ** 3))
                               for t in turns(v) for q in signs(t)}), dtype=float) * 20
    assert len(corners) == 60
    hexagons = sorted(set(signs((1, 1, 1))) | {q for t in turns((0, g, 1 / g)) for q in signs(t)})
    pentagons = sorted({q for t in turns((0, 1, g)) for q in signs(t)})
    faces = []
    for centres, size in ((hexagons, 6), (pentagons, 5)):
        for n in np.array(centres, dtype=float):
            n = n / np.linalg.norm(n)
            height = corners @ n
            at = np.flatnonzero(height > height.max() - 1e-6)
            assert len(at) == size, len(at)
            middle = corners[at].mean(axis=0)
            x = corners[at[0]] - middle
            y = np.cross(n, x)
            # The first corner is at 0 degrees: its last digit must not decide whether it comes first or last.
            turn = lambda i: round(float(np.arctan2((corners[i] - middle) @ y, (corners[i] - middle) @ x)), 6) % 6.283185
            faces.append([int(i) for i in sorted(at, key=turn)])
    assert len(faces) == 32
    return corners, faces


def ball(name, why, missing, thickness):
    corners, faces = football()
    faces = [f for i, f in enumerate(faces) if i not in missing]
    # Corners that lost all their faces are left out.
    used = sorted({i for f in faces for i in f})
    return polygons(name, why, corners[used], [[used.index(i) for i in f] for f in faces], thickness, split=True)


FAN = [(0, 0, 40), (30, 0, 0), (18, 26, 0), (-14, 28, 0), (-32, 4, 0)]
FAN_FACES = [[0, 1, 2], [0, 2, 3], [0, 3, 4]]


# Cone

def cone_outline(p):
    """The cut through the wall in (distance from the axis, z)."""
    a = radians(p.half_angle)
    low, high = limits(p)
    tip = lambda h: (0.0, -h / sin(a))
    end = lambda h: (p.slant * sin(a) + h * cos(a), p.slant * cos(a) - h * sin(a))
    return [tip(low), end(low), end(high), tip(high)]


def cone_solid(p):
    face = polygon([(r, 0, z) for r, z in cone_outline(p)])
    return revolve(face, p.angle)


def cone_volume(p):
    """Pappus: the angle times the first moment of the cut about the axis."""
    q = cone_outline(p)
    moment = sum((r0 + r1) * (r0 * z1 - r1 * z0) for (r0, z0), (r1, z1) in zip(q, q[1:] + q[:1])) / 6
    return abs(moment) * radians(p.angle)


def cone(name, why, thickness, symmetric=0):
    given = dict(shape='cone', half_angle=30, slant=36, angle=90, thickness=thickness, symmetric=symmetric)
    p = type('P', (), given)
    outline = ', '.join('[%r, %r]' % (float(r), float(z)) for r, z in cone_outline(p))
    return Case(name, why, given, occt=cone_solid,
                scad='rotate_extrude(angle = angle, convexity = 4) polygon([%s]);' % outline,
                formula=lambda p: {'volume': cone_volume(p)})


# Splines

def basis(knots, degree, i, x):
    """B-spline basis function i and its first two derivatives at the places x, inside one span or at its ends."""
    def value(i, d):
        if d == 0:
            last = max(k for k in range(len(knots) - 1) if knots[k] < knots[k + 1])
            return ((x >= knots[i]) & (x < knots[i + 1]) | (i == last) & (x == knots[i + 1])).astype(float)
        out = np.zeros_like(x)
        if knots[i + d] > knots[i]:
            out = out + (x - knots[i]) / (knots[i + d] - knots[i]) * value(i, d - 1)
        if knots[i + d + 1] > knots[i + 1]:
            out = out + (knots[i + d + 1] - x) / (knots[i + d + 1] - knots[i + 1]) * value(i + 1, d - 1)
        return out

    def derivative(i, d, order):
        if order == 0:
            return value(i, d)
        out = np.zeros_like(x)
        if d == 0:
            return out
        if knots[i + d] > knots[i]:
            out = out + d / (knots[i + d] - knots[i]) * derivative(i, d - 1, order - 1)
        if knots[i + d + 1] > knots[i + 1]:
            out = out - d / (knots[i + d + 1] - knots[i + 1]) * derivative(i + 1, d - 1, order - 1)
        return out
    return [derivative(i, degree, k) for k in range(3)]


def evaluate(p, u, v):
    """The point and its derivatives (s, su, sv, suu, suv, svv) at equally long arrays u and v."""
    nu, nv = p.count
    grid = np.array(p.points, dtype=float).reshape(nv, nu, 3)
    bu = [basis(p.knots_u, p.degree[0], i, u) for i in range(nu)]
    bv = [basis(p.knots_v, p.degree[1], j, v) for j in range(nv)]
    out = []
    for a, b in ((0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (0, 2)):
        out.append(np.einsum('in,jn,jik->nk', np.array([x[a] for x in bu]), np.array([x[b] for x in bv]), grid))
    return out


def gauss(knots, n=24, pieces=2):
    x, w = np.polynomial.legendre.leggauss(n)
    cuts = sorted(set(knots))
    places, weights = [], []
    for a, b in zip(cuts, cuts[1:]):
        for k in range(pieces):
            lo, hi = a + (b - a) * k / pieces, a + (b - a) * (k + 1) / pieces
            places += list((lo + hi) / 2 + (hi - lo) / 2 * x)
            weights += list((hi - lo) / 2 * w)
    return np.array(places), np.array(weights)


def domain(p):
    """Places (u, v) and weights for an integral over the sheet's region in the parameters."""
    if p.shape == 'oval':
        cu, cv, ru, rv = p.oval
        r, wr = gauss([0, 1], 24, 4)
        t = np.arange(192) * 2 * pi / 192
        r2, t2 = np.meshgrid(r, t)
        w = np.outer(np.full(192, 2 * pi / 192), wr) * r2 * ru * rv
        return (cu + ru * r2 * np.cos(t2)).ravel(), (cv + rv * r2 * np.sin(t2)).ravel(), w.ravel()
    u, wu = gauss(p.knots_u)
    v, wv = gauss(p.knots_v)
    uu, vv = np.meshgrid(u, v)
    return uu.ravel(), vv.ravel(), np.outer(wv, wu).ravel()


def moments(p):
    """Area, integral of the mean and of the Gaussian curvature, and the largest curvatures of both signs."""
    u, v, w = domain(p)
    total, extremes = np.zeros(3), [0.0, 0.0]
    for at in range(0, len(u), 4096):
        s, su, sv, suu, suv, svv = evaluate(p, u[at:at + 4096], v[at:at + 4096])
        n = np.cross(su, sv)
        size = np.linalg.norm(n, axis=1)
        n = n / size[:, None]
        dot = lambda a, b: np.einsum('ij,ij->i', a, b)
        E, F, G, e, f, g = dot(su, su), dot(su, sv), dot(sv, sv), dot(suu, n), dot(suv, n), dot(svv, n)
        H = (e * G - 2 * f * F + g * E) / (2 * (E * G - F * F))
        K = (e * g - f * f) / (E * G - F * F)
        dA = size * w[at:at + 4096]
        total += [dA.sum(), (H * dA).sum(), (K * dA).sum()]
        root = np.sqrt(np.maximum(H * H - K, 0))
        extremes = [max(extremes[0], float((H + root).max())), min(extremes[1], float((H - root).min()))]
    return (*total, *extremes)


def steiner(p):
    """V = A t - t^2 int H + t^3/3 int K from 0 to t, H positive where the sheet bends towards its normal."""
    A, H, K, most, least = moments(p)
    low, high = limits(p)
    for h in (low, high):
        assert 1 - h * most > 0 and 1 - h * least > 0, 'the parallel surface folds over'
    V = lambda t: A * t - t * t * H + t ** 3 / 3 * K
    return V(high) - V(low)


def array1(values, kind):
    out = kind(1, len(values))
    for i, x in enumerate(values):
        out.SetValue(i + 1, x)
    return out


def surface(p):
    nu, nv = p.count
    poles = TColgp_Array2OfPnt(1, nu, 1, nv)
    grid = np.array(p.points, dtype=float).reshape(nv, nu, 3)
    for i in range(nu):
        for j in range(nv):
            poles.SetValue(i + 1, j + 1, gp_Pnt(*grid[j, i]))
    knots = []
    for k in (p.knots_u, p.knots_v):
        values = sorted(set(k))
        knots.append((array1([float(x) for x in values], TColStd_Array1OfReal),
                      array1([k.count(x) for x in values], TColStd_Array1OfInteger)))
    return Geom_BSplineSurface(poles, knots[0][0], knots[1][0], knots[0][1], knots[1][1], p.degree[0], p.degree[1])


def spline_face(p):
    s = surface(p)
    if p.shape != 'oval':
        return BRepBuilderAPI_MakeFace(s, 1e-7).Face()
    cu, cv, ru, rv = p.oval
    assert ru >= rv
    edge = BRepBuilderAPI_MakeEdge(Geom2d_Ellipse(gp_Ax22d(gp_Pnt2d(cu, cv), gp_Dir2d(1, 0), gp_Dir2d(0, 1)), ru, rv),
                                   s).Edge()
    BRepLib.BuildCurves3d_s(edge, 1e-9)
    face = BRepBuilderAPI_MakeFace(s, BRepBuilderAPI_MakeWire(edge).Wire(), True).Face()
    BRepLib.BuildCurves3d_s(face, 1e-9)
    return face


def thick_spline(p):
    """The whole sheet: the two parallel surfaces and ruled faces between their borders. Across knots inside,
    OpenCascade integrates its offset surface wrongly (30 % of the volume here, while its own triangles are right), so
    there the offset surface is first turned into a B-spline surface within 1e-8 mm. The oval panel goes through
    BRepOffset."""
    if p.shape == 'oval':
        solid = by_offset(spline_face(p), p.thickness)
        if solid is None:
            raise Refused('BRepOffset gives no valid solid')
        return solid
    sheet = surface(p)
    u0, u1, v0, v1 = p.knots_u[0], p.knots_u[-1], p.knots_v[0], p.knots_v[-1]
    inside = len(set(p.knots_u)) > 2 or len(set(p.knots_v)) > 2

    def parallel(h):
        if not h:
            return sheet
        offset = Geom_OffsetSurface(sheet, float(h))
        if not inside:
            return offset
        return GeomConvert_ApproxSurface(offset, 1e-8, GeomAbs_C1, GeomAbs_C1, 9, 9, 100, 1).Surface()
    skins = [parallel(h) for h in limits(p)]
    faces = [BRepBuilderAPI_MakeFace(s, u0, u1, v0, v1, 1e-7).Face() for s in skins]
    for start, way, length in (((u0, v0), (1, 0), u1 - u0), ((u1, v0), (0, 1), v1 - v0),
                               ((u0, v1), (1, 0), u1 - u0), ((u0, v0), (0, 1), v1 - v0)):
        ends = []
        for s in skins:
            edge = BRepBuilderAPI_MakeEdge(Geom2d_Line(gp_Pnt2d(*start), gp_Dir2d(*way)), s, 0.0, float(length)).Edge()
            BRepLib.BuildCurves3d_s(edge, 1e-9)
            ends.append(edge)
        faces.append(BRepFill.Face_s(*ends))
    return solid_of(faces)


SPLINE_SCAD = '''
function base(k, d, i, x, last) = d == 0 ?
    ((x >= k[i] && x < k[i + 1]) || (i == last && x == k[i + 1]) ? 1 : 0) :
    (k[i + d] > k[i] ? (x - k[i]) / (k[i + d] - k[i]) * base(k, d - 1, i, x, last) : 0) +
    (k[i + d + 1] > k[i + 1] ? (k[i + d + 1] - x) / (k[i + d + 1] - k[i + 1]) * base(k, d - 1, i + 1, x, last) : 0);
function slope(k, d, i, x, last) =
    (k[i + d] > k[i] ? d / (k[i + d] - k[i]) * base(k, d - 1, i, x, last) : 0) -
    (k[i + d + 1] > k[i + 1] ? d / (k[i + d + 1] - k[i + 1]) * base(k, d - 1, i + 1, x, last) : 0);
nu = count[0]; nv = count[1];
function pole(i, j) = let(a = 3 * (j * nu + i)) [points[a], points[a + 1], points[a + 2]];
function add(l, i = 0) = i == len(l) - 1 ? l[i] : l[i] + add(l, i + 1);
function at(u, v, a, b) = let(
    bu = [for (i = [0 : nu - 1]) a ? slope(knots_u, degree[0], i, u, nu - 1) : base(knots_u, degree[0], i, u, nu - 1)],
    bv = [for (j = [0 : nv - 1]) b ? slope(knots_v, degree[1], j, v, nv - 1) : base(knots_v, degree[1], j, v, nv - 1)])
    add([for (j = [0 : nv - 1]) add([for (i = [0 : nu - 1]) bu[i] * bv[j] * pole(i, j)])]);
function unit(x) = x / norm(x);
function normal(q) = unit(cross(at(q[0], q[1], true, false), at(q[0], q[1], false, true)));
n = $fn;
// Where in (u, v) the corner (i, j) of the grid lies.
function uv(i, j) = %s;
spots = [for (j = [0 : n], i = [0 : n]) let(q = uv(i, j)) [at(q[0], q[1], false, false), normal(q)]];
size = (n + 1) * (n + 1);
corners = concat([for (s = spots) s[0] + high * s[1]], [for (s = spots) s[0] + low * s[1]]);
function id(i, j) = j * (n + 1) + i;
// The border of the grid, counter-clockwise in (u, v).
ring = concat([for (i = [0 : n - 1]) id(i, 0)], [for (j = [0 : n - 1]) id(n, j)],
    [for (i = [n : -1 : 1]) id(i, n)], [for (j = [n : -1 : 1]) id(0, j)]);
// Clockwise seen from outside, as OpenSCAD wants it.
polyhedron(corners, concat(
    [for (j = [0 : n - 1], i = [0 : n - 1]) each [[id(i, j), id(i + 1, j + 1), id(i + 1, j)],
                                                 [id(i, j), id(i, j + 1), id(i + 1, j + 1)]]],
    [for (j = [0 : n - 1], i = [0 : n - 1]) each [[size + id(i, j), size + id(i + 1, j), size + id(i + 1, j + 1)],
                                                 [size + id(i, j), size + id(i + 1, j + 1), size + id(i, j + 1)]]],
    [for (k = [0 : len(ring) - 1]) let(a = ring[k], b = ring[(k + 1) %% len(ring)])
        each [[a, b, size + b], [a, size + b, size + a]]]), convexity = 10);
'''
SQUARE_UV = ('[knots_u[0] + (knots_u[len(knots_u) - 1] - knots_u[0]) * i / n,\n'
             '    knots_v[0] + (knots_v[len(knots_v) - 1] - knots_v[0]) * j / n]')
# The square [-1, 1]^2 laid onto the disc: x sqrt(1 - y^2/2), y sqrt(1 - x^2/2); its border is the circle.
OVAL_UV = ('let(x = 2 * i / n - 1, y = 2 * j / n - 1)\n'
           '    [oval[0] + oval[2] * x * sqrt(1 - y * y / 2), oval[1] + oval[3] * y * sqrt(1 - x * x / 2)]')


def spline(name, why, degree, count, knots_u, knots_v, points, thickness, symmetric=0, oval=None):
    given = dict(shape='oval' if oval else 'spline', degree=degree, count=count, knots_u=knots_u, knots_v=knots_v,
                 points=[float(x) for p in points for x in p], thickness=thickness, symmetric=symmetric)
    if oval:
        given['oval'] = oval
    low, high = limits(type('P', (), given))
    scad = 'low = %r; high = %r;\n' % (float(low), float(high)) + SPLINE_SCAD % (OVAL_UV if oval else SQUARE_UV)
    return Case(name, why, given, occt=thick_spline, scad=scad, formula=lambda p: {'volume': steiner(p)},
                fn=(16, 32, 64) if len(set(knots_u)) == 2 else (32, 64, 128))


def bowl(name, why, a, h, thickness, symmetric=0, oval=None):
    """z = -h (u^2 + v^2) over u, v from -1 to 1, x = a u, y = a v, as a Bezier patch of degree 2 x 2."""
    c = (1, -1, 1)
    points = [(a * (i - 1), a * (j - 1), -h * (c[i] + c[j])) for j in range(3) for i in range(3)]
    knots = [-1, -1, -1, 1, 1, 1]
    return spline(name, why, [2, 2], [3, 3], knots, knots, points, thickness, symmetric, oval)


def saddle(name, why, thickness, symmetric=0):
    heights = ((256, 320, 256), (200, 264, 200), (256, 320, 256))     # one row for each y
    points = [(x, y, heights[j][i]) for j, y in enumerate((-100, 0, 100)) for i, x in enumerate((-130, 0, 130))]
    knots = [0, 0, 0, 1, 1, 1]
    return spline(name, why, [2, 2], [3, 3], knots, knots, points, thickness, symmetric)


def corrugated(name, why, thickness, symmetric=0):
    """Waves along x of degree 3, straight along y, higher at one end than at the other."""
    points = [(10 * i, y, (amplitude if i % 2 else -amplitude)) for y, amplitude in ((0, 6), (60, 3))
              for i in range(9)]
    knots = [0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 6, 6, 6]
    return spline(name, why, [3, 1], [9, 2], knots, [0, 0, 1, 1], points, thickness, symmetric)


# Part of a ball

def zone_radii(p):
    low, high = limits(p)
    a, b = map(radians, p.latitude)
    return a, b, p.radius + low, p.radius + high


def zone_solid(p):
    """The cut through the wall, turned around the z axis."""
    a, b, r, s = zone_radii(p)
    circle = lambda radius: gp_Circ(gp_Ax2(gp_Pnt(0, 0, 0), gp_Dir(0, -1, 0), gp_Dir(1, 0, 0)), radius)
    at = lambda radius, t: (radius * cos(t), 0, radius * sin(t))
    arc = lambda radius: BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(circle(radius), a, b, True).Value()).Edge()
    wire = BRepBuilderAPI_MakeWire()
    for edge in (arc(s), line(at(s, b), at(r, b)), arc(r), line(at(r, a), at(s, a))):
        wire.Add(edge)
    return revolve(BRepBuilderAPI_MakeFace(wire.Wire(), True).Face(), p.angle)


def zone(name, why, thickness, symmetric=0):
    given = dict(shape='zone', radius=30, latitude=[-20, 50], angle=240, thickness=thickness, symmetric=symmetric)
    scad = ('low = %r; high = %r;\n'
            'n = $fn; a = latitude[0]; b = latitude[1];\n'
            'function at(r, t) = r * [cos(t), sin(t)];\n'
            'rotate_extrude(angle = angle, convexity = 4) polygon(concat(\n'
            '  [for (i = [0 : n]) at(radius + high, a + (b - a) * i / n)],\n'
            '  [for (i = [n : -1 : 0]) at(radius + low, a + (b - a) * i / n)]));')
    low, high = limits(type('P', (), given))

    def volume(p):
        a, b, r, s = zone_radii(p)
        return radians(p.angle) * (sin(b) - sin(a)) * (s ** 3 - r ** 3) / 3
    return Case(name, why, given, occt=zone_solid, scad=scad % (float(low), float(high)),
                formula=lambda p: {'volume': volume(p)}, fn=(48, 96, 192))


# Rounded rectangles

def rounded(w, h, r, z):
    """The wire of a rounded rectangle about the origin."""
    x, y = w / 2, h / 2
    wire = BRepBuilderAPI_MakeWire()
    corners = [(x - r, y - r, 0), (-x + r, y - r, 90), (-x + r, -y + r, 180), (x - r, -y + r, 270)]
    on = lambda c, a: (c[0] + r * cos(radians(a)), c[1] + r * sin(radians(a)), z)
    for k, c in enumerate(corners):
        a = c[2]
        arc = GC_MakeArcOfCircle(gp_Pnt(*on(c, a)), gp_Pnt(*on(c, a + 45)), gp_Pnt(*on(c, a + 90))).Value()
        wire.Add(BRepBuilderAPI_MakeEdge(arc).Edge())
        wire.Add(line(on(c, a + 90), on(corners[(k + 1) % 4], a + 90)))
    return wire.Wire()


def ring_solid(p):
    low, high = limits(p)
    maker = BRepBuilderAPI_MakeFace(rounded(*p.outer, low), True)
    maker.Add(TopoDS.Wire_s(rounded(*p.inner, low).Reversed()))
    return extrude(maker.Face(), high - low)


def ring_volume(p):
    area = lambda w, h, r: w * h - (4 - pi) * r * r
    low, high = limits(p)
    return (area(*p.outer) - area(*p.inner)) * (high - low)


RING_SCAD = ('module rounded(s) hull() for (x = [-1, 1], y = [-1, 1]) '
             'translate([x * (s[0] / 2 - s[2]), y * (s[1] / 2 - s[2])]) circle(s[2]);\n'
             'low = symmetric ? -abs(thickness) : min(thickness, 0); high = symmetric ? abs(thickness) : max(thickness, 0);\n'
             'translate([0, 0, low]) linear_extrude(high - low) difference() { rounded(outer); rounded(inner); }')


def too_thick(p):
    """A thickness larger than the radius, towards the axis: the parallel surface has no points left."""
    axis = gp_Ax3(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1), gp_Dir(1, 0, 0))
    face = BRepBuilderAPI_MakeFace(Geom_CylindricalSurface(axis, float(p.radius)), 0, radians(p.angle), 0,
                                   float(p.height), 1e-7).Face()
    solid = by_offset(face, p.thickness)
    if solid is None:
        raise Refused('BRepOffset gives no valid solid')
    check(solid, deep=True)
    return solid


CASES = [
    roof('roof_square', 'Two faces in a ridge, the ends square to it: the mitre goes on until the planes cross.',
         (0, 0, 0), 2),
    roof('roof_square_under', 'The same, thick to the other side.', (0, 0, 0), -2),
    roof('roof_slant_ends', 'The ridge comes to the border at a slant on both faces alike: one corner for both rims, '
         'the two square rims meet the moved fold line at one place.', (5, 0, 0), 2, split=True),
    roof('roof_slant_ends_both', 'The same, the thickness on each side.', (5, 0, 0), 1, 1, split=True),
    roof('roof_one_slant', 'Only one face comes to the fold at a slant: the two rims would meet the fold at different '
         'places and share the middle.', (0, 0, 10), 2),
    roof('roof_one_slant_under', 'The same, thick to the other side.', (0, 0, 10), -2),
    roof('roof_one_slant_both', 'The same, the thickness on each side.', (0, 0, 10), 1, 1),
    roof('roof_cut', 'The end is one straight cut in plan view that is not square to the ridge.', (5, 0, 10), 2),
    roof('roof_cut_under', 'The same, thick to the other side.', (5, 0, 10), -2),
    tray('tray', 'A floor and four walls that lean outwards, the upper border free: fold lines that end slanted at '
         'the border.', 2),
    tray('tray_under', 'The same, thick outwards.', -2),
    tray('tray_both', 'The same, the thickness on each side.', 1, 1),
    ball('ball_without_hexagon', 'A truncated icosahedron without one hexagon: folds end at the hole at 120 degrees.',
         {0}, 1.5),
    ball('ball_without_hexagon_under', 'The same, thick inwards.', {0}, -1.5),
    ball('ball_without_pentagon', 'A truncated icosahedron without one pentagon.', {20}, 1.5),
    ball('ball_without_three', 'A truncated icosahedron with three holes.', {0, 13, 25}, -1.5),
    polygons('fan_of_three', 'Three leaning faces around a corner on the border: the corner goes to the common point '
             'of the three moved planes.', FAN, FAN_FACES, 2),
    polygons('fan_of_three_under', 'The same, thick to the other side.', FAN, FAN_FACES, -2),
    cone('cone_sector', 'A quarter of a cone with its tip: the tip goes along the axis to the tip of the parallel '
         'cone.', 1.2),
    cone('cone_sector_under', 'The same, thick towards the axis.', -1.2),
    cone('cone_sector_both', 'The same, the thickness on each side.', 0.6, 1),
    bowl('bowl_small', 'A small bowed patch.', 10, 2, 1),
    bowl('bowl_small_under', 'The same, thick to the other side.', 10, 2, -1),
    bowl('bowl_large', 'A large bowed patch, the thickness on each side.', 40, 8, 1.5, 1),
    saddle('saddle_both', 'A large saddle patch, 4 mm to each side.', 4, 1),
    saddle('saddle', 'The same, 4 mm to the side of the normals.', 4),
    corrugated('corrugated', 'Waves of degree 3 with knots inside, higher at one end.', 1),
    corrugated('corrugated_under', 'The same, thick to the other side.', -1),
    zone('zone', 'Part of a ball between two latitudes, not closed around.', 2),
    zone('zone_both', 'The same, the thickness on each side.', 1.5, 1),
    bowl('oval_panel', 'A bowed panel with an oval outline cut out of its parameters.', 40, 8, 1.5,
         oval=[0, 0, 0.9, 0.6]),
    bowl('oval_panel_under', 'The same, thick to the other side.', 40, 8, -1.5, oval=[0, 0, 0.9, 0.6]),
    Case('rounded_ring', 'A flat face of lines and arcs with a hole, very thin.',
         dict(shape='ring', outer=[156, 80, 13], inner=[145, 69, 7.5], thickness=0.4, symmetric=0),
         occt=ring_solid, scad=RING_SCAD, formula=lambda p: {'volume': ring_volume(p)}),
    Case('cylinder_too_thick', 'A thickness larger than the radius of a bend, towards its axis: has to be refused.',
         dict(shape='cylinder', radius=3, height=20, angle=90, thickness=-4, symmetric=0),
         occt=too_thick, refused=True),
]
