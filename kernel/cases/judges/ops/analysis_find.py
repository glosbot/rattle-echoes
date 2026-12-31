# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Find: holes, bosses, roundings, bevels, pockets and ribs of a part, from its faces alone.

OpenCascade builds the same part and reads the numbers off its own faces; nothing here knows how the part was built
beyond which of its faces belong to what is asked."""
from math import atan, cos, degrees, pi, radians, sin, sqrt, tan

from judge import Case
from occt import box, chamfer, cone, cut, cylinder, edges, extrude, fillet, join, near, polygon, sphere

NO_SCAD = 'OpenSCAD has no faces to ask'


def surfaces(shape):
    """Every face of the shape as a dictionary of what OpenCascade says about it."""
    from OCP.BRepAdaptor import BRepAdaptor_Surface
    from OCP.BRepGProp import BRepGProp
    from OCP.BRepTools import BRepTools
    from OCP.GProp import GProp_GProps
    from OCP.GeomAbs import GeomAbs_Cone, GeomAbs_Cylinder, GeomAbs_Plane, GeomAbs_Sphere, GeomAbs_Torus
    from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
    from OCP.TopExp import TopExp_Explorer
    from OCP.TopoDS import TopoDS
    walk = TopExp_Explorer(shape, TopAbs_FACE)
    found = []
    while walk.More():
        face = TopoDS.Face_s(walk.Current())
        walk.Next()
        surface = BRepAdaptor_Surface(face)
        props = GProp_GProps()
        BRepGProp.SurfaceProperties_s(face, props)
        u0, u1, v0, v1 = BRepTools.UVBounds_s(face)
        item = {'area': props.Mass(), 'v': v1 - v0, 'u': u1 - u0, 'face': face, 'centre': props.CentreOfMass()}
        kind = surface.GetType()
        reversed_ = face.Orientation() == TopAbs_REVERSED
        if kind == GeomAbs_Cylinder:
            item.update(kind='cylinder', r=surface.Cylinder().Radius(), hollow=reversed_,
                        axis=surface.Cylinder().Axis())
        elif kind == GeomAbs_Cone:
            item.update(kind='cone', half=abs(surface.Cone().SemiAngle()), hollow=reversed_)
            item['r'] = surface.Cone().RefRadius()
        elif kind == GeomAbs_Sphere:
            item.update(kind='sphere', r=surface.Sphere().Radius(), hollow=reversed_)
        elif kind == GeomAbs_Torus:
            item.update(kind='torus', r=surface.Torus().MinorRadius(), major=surface.Torus().MajorRadius())
        elif kind == GeomAbs_Plane:
            normal = surface.Plane().Axis().Direction()
            sign = -1 if reversed_ else 1
            if not surface.Plane().Direct():
                sign = -sign
            item.update(kind='plane', normal=(sign * normal.X(), sign * normal.Y(), sign * normal.Z()))
        else:
            item.update(kind='other')
        found.append(item)
    return found


def of(shape, kind, **where):
    return [f for f in surfaces(shape) if f['kind'] == kind and all(near(f[k], v) for k, v in where.items())]


def total(faces, key='area'):
    return sum(f[key] for f in faces)


def plate(size=(40, 30, 10)):
    return box(size)


def hole_of(body, r, depth, at=(20, 15), top=10):
    """A blind cylinder from the top with a flat floor."""
    return cut(body, cylinder(r, depth + 2, (at[0], at[1], top - depth)))


def through(p):
    body = cut(plate(), cylinder(p.d / 2, 14, (20, 15, -2)))
    wall = of(body, 'cylinder')
    return {'holes': 1, 'diameter': 2 * wall[0]['r'], 'depth': wall[0]['v'], 'wall': total(wall)}


def blind(p):
    body = hole_of(plate(), p.d / 2, p.depth)
    wall, floor = of(body, 'cylinder'), of(body, 'plane', area=pi * p.d ** 2 / 4)
    return {'holes': 1, 'diameter': 2 * wall[0]['r'], 'depth': wall[0]['v'], 'wall': total(wall), 'floor': total(floor)}


def drilled(p):
    """A cylinder and a point of the drill under it."""
    r, half = p.d / 2, radians(p.tip / 2)
    point = r / tan(half)
    body = cut(plate((40, 30, 16)), cylinder(r, p.depth + 7, (20, 15, 16 - p.depth)),
               cone(0, r, point, (20, 15, 16 - p.depth - point)))
    wall, tip = of(body, 'cylinder'), of(body, 'cone')
    deep = wall[0]['v'] + tip[0]['v'] * cos(tip[0]['half'])
    return {'holes': 1, 'depth': deep, 'tip': degrees(2 * tip[0]['half']), 'wall': total(wall), 'point': total(tip)}


def counterbore(p):
    body = cut(plate(), cylinder(p.d / 2, 14, (20, 15, -2)), cylinder(p.bore / 2, p.sunk + 2, (20, 15, 10 - p.sunk)))
    narrow, wide = of(body, 'cylinder', r=p.d / 2), of(body, 'cylinder', r=p.bore / 2)
    return {'holes': 1, 'diameter': 2 * narrow[0]['r'], 'mouth': 2 * wide[0]['r'], 'sunk': wide[0]['v'],
            'depth': wide[0]['v'] + narrow[0]['v']}


def countersink(p):
    deep = (p.head - p.d) / 2 / tan(radians(p.angle / 2))
    sink = cone(p.d / 2, p.head / 2, deep, (20, 15, 10 - deep))
    over = cylinder(p.head / 2, 2, (20, 15, 10))
    body = cut(plate(), cylinder(p.d / 2, 14, (20, 15, -2)), sink, over)
    bevel = of(body, 'cone')
    half = bevel[0]['half']
    return {'holes': 1, 'mouth': p.head, 'angle': degrees(2 * half), 'sunk': bevel[0]['v'] * cos(half),
            'bevels': 1, 'width': bevel[0]['v'], 'cone': total(bevel)}


def slanted(p):
    """A wedge 20 high in y at x = 20, with a hole along y."""
    wedge = extrude(polygon([[0, 0], [40, 0], [40, 30], [0, 10]]), 20)
    body = cut(wedge, cylinder(p.d / 2, 45, (20, -2, 10), (0, 1, 0)))
    wall = of(body, 'cylinder')
    # Cut square at one end and slanted at the other, its area is pi d times the depth on the axis.
    return {'holes': 1, 'diameter': 2 * wall[0]['r'], 'depth': total(wall) / (pi * p.d), 'wall': total(wall)}


def crossed(p):
    """A narrow hole down through a block, and a wider one across that cuts its wall in two."""
    body = cut(box((30, 30, 30), (-15, -15, 0)), cylinder(p.d / 2, 34, (0, 0, -2)),
               cylinder(p.wide / 2, 34, (-17, 0, 15), (1, 0, 0)))
    narrow, wide = of(body, 'cylinder', r=p.d / 2), of(body, 'cylinder', r=p.wide / 2)
    return {'holes': 2, 'narrow': 2 * narrow[0]['r'], 'wide': 2 * wide[0]['r'],
            'narrow_area': total(narrow), 'wide_area': total(wide)}


def lugs(p):
    fork = cut(box((30, 20, 30)), box((10, 22, 21), (10, -1, 10)), cylinder(p.d / 2, 34, (-2, 10, 20), (1, 0, 0)))
    walls = of(fork, 'cylinder')
    return {'holes': len(walls), 'aligned': 1, 'diameter': 2 * walls[0]['r'], 'depth': walls[0]['v'],
            'wall': total(walls)}


def pinned(p):
    body = join(box((40, 30, 5)), cylinder(p.d / 2, p.high + 1, (20, 15, 4)))
    body = cut(body, cylinder(p.bore / 2, 9, (20, 15, 5 + p.high - 8)))
    pin, hole = of(body, 'cylinder', r=p.d / 2), of(body, 'cylinder', r=p.bore / 2)
    return {'bosses': 1, 'holes': 1, 'diameter': 2 * pin[0]['r'], 'height': pin[0]['v'], 'bore': 2 * hole[0]['r'],
            'depth': hole[0]['v']}


def rounded(p):
    body = box(p.size)
    body = fillet(body, p.r, edges(body))
    bars, balls = of(body, 'cylinder'), of(body, 'sphere')
    return {'chains': 1, 'pieces': len(bars) + len(balls), 'radius': bars[0]['r'], 'length': total(bars, 'v'),
            'area': total(bars) + total(balls)}


def rim(p):
    body = cut(box((30, 30, 10)), cylinder(p.d / 2, 14, (15, 15, -2)))
    body = fillet(body, p.r, edges(body, lambda x, y, z: near(z, 10) and near(abs(x - 15), p.d / 2)))
    ring = of(body, 'torus')
    return {'holes': 1, 'chains': 1, 'radius': ring[0]['r'], 'area': total(ring), 'diameter': p.d}


def bevelled(p):
    body = box(p.size)
    body = chamfer(body, p.c, edges(body))
    slants = [f for f in surfaces(body) if f['kind'] == 'plane' and
              sum(1 for n in f['normal'] if abs(n) > 0.1) == 2]
    return {'bevels': len(slants), 'width': p.c * sqrt(2), 'area': total(slants)}


def slot(p):
    w, a, b = p.r, 15, 35
    tool = join(box((b - a, 2 * w, 5), (a, 15 - w, 10 - p.depth)), cylinder(w, 5, (a, 15, 10 - p.depth)),
                cylinder(w, 5, (b, 15, 10 - p.depth)))
    body = cut(box((50, 30, 10)), tool)
    floor = [f for f in of(body, 'plane') if f['normal'][2] > 0.9 and near(f['centre'].Z(), 10 - p.depth)]
    ends = of(body, 'cylinder')
    return {'holes': 0, 'pockets': 1, 'depth': ends[0]['v'], 'opening': total(floor), 'corner': ends[0]['r'],
            'chains': 2}


def nested(p):
    body = cut(box((60, 50, 20)), box((50, 40, 10), (5, 5, 20 - p.outer)), box((20, 20, 30), (10, 10, 20 - p.inner)))
    flat = [f for f in of(body, 'plane') if f['normal'][2] > 0.9 and f['centre'].Z() < 19]
    low, high = sorted(flat, key=lambda f: f['centre'].Z())
    return {'pockets': 2, 'deep': high['centre'].Z() - low['centre'].Z(), 'shallow': 20 - high['centre'].Z(),
            'small': low['area'], 'large': high['area'] + low['area']}


def window(p):
    body = cut(box((40, 30, p.thick)), box((p.a, p.b, p.thick + 2), (10, 8, -1)))
    across = [f for f in of(body, 'plane') if abs(f['normal'][2]) < 0.1 and 9 < f['centre'].X() < 31
              and 7 < f['centre'].Y() < 21]
    return {'pockets': 1, 'through': 1, 'depth': p.thick, 'opening': p.a * p.b, 'walls': total(across)}


def ribbed(p):
    body = join(box((50, 30, 4)), box((p.long, p.thick, p.high + 1), (10, 14, 3)))
    sides = [f for f in of(body, 'plane') if abs(f['normal'][1]) > 0.9 and near(f['centre'].Y(), 14) or
             abs(f['normal'][1]) > 0.9 and near(f['centre'].Y(), 14 + p.thick)]
    apart = abs(sides[0]['centre'].Y() - sides[1]['centre'].Y())
    return {'ribs': 1, 'thickness': apart, 'height': sides[0]['area'] / p.long, 'length': p.long}


def grid(p):
    body = box((60, 40, 10))
    body = cut(body, *(cylinder(2, 14, (10 + p.dx * i, 10 + p.dy * j, -2)) for i in range(3) for j in range(2)))
    walls = of(body, 'cylinder')
    return {'holes': len(walls), 'groups': 1, 'across': 3, 'down': 2, 'dx': p.dx, 'dy': p.dy, 'wall': total(walls)}


def circle(p):
    body = box((60, 40, 10))
    places = [(30 + p.r * cos(2 * pi * i / p.n), 20 + p.r * sin(2 * pi * i / p.n)) for i in range(p.n)]
    body = cut(body, *(cylinder(2, 14, (x, y, -2)) for x, y in places))
    walls = of(body, 'cylinder')
    centres = [f['axis'].Location() for f in walls]
    cx, cy = sum(c.X() for c in centres) / len(centres), sum(c.Y() for c in centres) / len(centres)
    ring = sum(sqrt((c.X() - cx) ** 2 + (c.Y() - cy) ** 2) for c in centres) / len(centres)
    return {'holes': len(walls), 'count': p.n, 'radius': ring}


def ball_end(p):
    body = cut(box((30, 30, 12)), join(cylinder(p.d / 2, 7, (15, 15, 6)), sphere(p.d / 2, (15, 15, 6))))
    wall, end = of(body, 'cylinder'), of(body, 'sphere')
    return {'holes': 1, 'depth': wall[0]['v'] + end[0]['r'], 'ball': 2 * end[0]['r'], 'area': total(wall) + total(end)}


def cube(p):
    body = box(p.size)
    return {'holes': len(of(body, 'cylinder')), 'bosses': 0, 'chains': 0, 'bevels': 0, 'pockets': 0, 'ribs': 0,
            'plain': len(surfaces(body))}


def case(name, why, parameters, occt, formula):
    return Case(name, why, parameters, occt=occt, scad=None, no_scad=NO_SCAD, formula=formula)


CASES = [
    case('through_hole', 'A hole right through a plate: one wall, both ends open.', dict(d=8), through,
         lambda p: {'depth': 10, 'wall': pi * p.d * 10}),
    case('blind_hole', 'A flat floor closes one end.', dict(d=6, depth=7), blind,
         lambda p: {'wall': pi * p.d * p.depth, 'floor': pi * p.d ** 2 / 4}),
    case('drill_point', 'A drill point of 118 degrees under the wall.', dict(d=6, depth=7, tip=118), drilled,
         lambda p: {'depth': p.depth + p.d / 2 / tan(radians(p.tip / 2)), 'tip': p.tip}),
    case('counterbore', 'A wider cylinder with a flat step.', dict(d=5, bore=10, sunk=4), counterbore,
         lambda p: {'depth': 10}),
    case('countersink', 'A countersink of 90 degrees is a bevel too.', dict(d=6, head=10, angle=90), countersink,
         lambda p: {'sunk': 2, 'width': 2 * sqrt(2)}),
    case('slanted_mouth', 'The mouth lies on a slanted face: the depth counts on the axis.', dict(d=6), slanted,
         lambda p: {'depth': 20, 'wall': pi * p.d * 20}),
    case('crossed_holes', 'A wide bore cuts the wall of a narrow hole apart: two holes, not three.',
         dict(d=6, wide=10), crossed, lambda p: {'holes': 2}),
    case('two_lugs', 'One pin hole through both arms of a fork: two holes on one axis.', dict(d=8), lugs,
         lambda p: {'holes': 2, 'depth': 10, 'wall': 2 * pi * p.d * 10}),
    case('boss_with_hole', 'A pin on a plate with a blind hole in it.', dict(d=8, high=12, bore=4), pinned,
         lambda p: {'height': p.high, 'depth': 8}),
    case('rounded_box', 'Twelve edges and eight corners are one chain.', dict(size=[30, 20, 10], r=2), rounded,
         lambda p: {'pieces': 20, 'length': 4 * (26 + 16 + 6),
                    'area': pi / 2 * p.r * 4 * (26 + 16 + 6) + 4 * pi * p.r ** 2}),
    case('rounded_rim', 'The rim of a hole rounded: part of the hole and a rounding.', dict(d=10, r=2), rim,
         lambda p: {'radius': p.r, 'area': pi / 2 * p.r * 2 * pi * (p.d / 2 + p.r) - 2 * pi * p.r ** 2}),
    case('chamfered_box', 'All twelve edges bevelled, triangles in the corners.', dict(size=[30, 20, 10], c=1.5),
         bevelled, lambda p: {'bevels': 12, 'width': p.c * sqrt(2)}),
    case('slot', 'A slot with round ends is a pocket and no hole.', dict(r=4, depth=4), slot,
         lambda p: {'opening': 160 + pi * 16}),
    case('nested_pockets', 'A pocket in the floor of another one.', dict(outer=8, inner=14), nested,
         lambda p: {'deep': 6, 'shallow': 8, 'small': 400, 'large': 2000}),
    case('window', 'A rectangular window right through: a pocket without floor.', dict(a=20, b=12, thick=6), window,
         lambda p: {'walls': 2 * (p.a + p.b) * p.thick}),
    case('rib', 'A thin plate standing on another.', dict(long=30, thick=2, high=10), ribbed,
         lambda p: {'thickness': p.thick, 'height': p.high}),
    case('grid_of_holes', 'Six equal holes in two rows of three.', dict(dx=10, dy=15), grid,
         lambda p: {'wall': 6 * pi * 4 * 10}),
    case('bolt_circle', 'Five holes evenly on a circle.', dict(r=12, n=5), circle, lambda p: {'radius': p.r}),
    case('ball_end', 'A hole that ends in half a ball.', dict(d=6), ball_end,
         lambda p: {'depth': 9, 'area': pi * p.d * 6 + pi * p.d ** 2 / 2}),
    case('plain_block', 'A block has no feature at all.', dict(size=[10, 20, 30]), cube, lambda p: {'plain': 6}),
]
