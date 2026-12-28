# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Shared faces: neighbouring solids that keep one common face wherever two of them touch."""
from math import pi, sqrt

from judge import Case
from occt import Refused, box, centre_of, common, cone, cut, cylinder, faces, solids, sphere, surface_of

try:
    from OCP.BRepAlgoAPI import BRepAlgoAPI_BuilderAlgo
    from OCP.BRepGProp import BRepGProp
    from OCP.GProp import GProp_GProps
    from OCP.TopTools import TopTools_ListOfShape
except ImportError:
    pass                            # the judge says itself that OpenCascade is missing


def build(kind, v):
    if kind == 'block':             # x y z a b c
        return box(v[3:], v[:3])
    if kind == 'pin':               # cx cy z0 r h
        return cylinder(v[3], v[4], v[:3])
    if kind == 'xpin':              # x0 cy cz r length, a pin along x
        return cylinder(v[3], v[4], v[:3], (1, 0, 0))
    if kind == 'orb':               # cx cy cz r
        return sphere(v[3], v[:3])
    if kind == 'frustum':           # cx cy z0 r1 r2 h
        return cone(v[3], v[4], v[5], v[:3])
    raise ValueError(kind)


def made(p):
    """Each body is one of these, and may have another one taken out of it (`a_less`)."""
    all_ = []
    for x in 'abcd'[:p.n]:
        body = build(getattr(p, x + '_kind'), getattr(p, x))
        if p.less['abcd'.index(x)]:
            body = cut(body, build(getattr(p, x + '_less_kind'), getattr(p, x + '_less')))
            body = solids(body)[0]
        all_.append(body)
    return all_


def volume_of(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props, 1e-9, False, False)
    return props.Mass()


def shared(p):
    bodies = made(p)
    # OpenCascade divides overlapping bodies too; with common faces only they may not overlap.
    for i, a in enumerate(bodies):
        for b in bodies[i + 1:]:
            both = common(a, b)
            if solids(both) and volume_of(both) > 1e-9 * min(volume_of(a), volume_of(b)):
                raise Refused('two bodies have %g mm3 in common' % volume_of(both))
    maker, list_ = BRepAlgoAPI_BuilderAlgo(), TopTools_ListOfShape()
    for s in bodies:
        list_.Append(s)
    maker.SetArguments(list_)
    maker.Build()
    if not maker.IsDone():
        raise Refused('OpenCascade does not finish')
    after = []
    for s in bodies:
        images = list(maker.Modified(s))
        if len(images) > 1:
            raise Refused('a body was divided')
        after.append(images[0] if images else s)
    found, pairs = [], []
    for i, a in enumerate(after):
        for j in range(i + 1, len(after)):
            for f in faces(a):
                if any(f.IsSame(g) for g in faces(after[j])):
                    props = surface_of(f)
                    found.append((props.Mass(), *centre_of(props)))
                    pairs.append((i, j))
    result = {'shared': len(found), 'unmatched': 0}
    for k, b in enumerate(after):
        result['volume%d' % (k + 1)] = volume_of(b)
        result['area%d' % (k + 1)] = surface_of(b).Mass()
        result['faces%d' % (k + 1)] = len(faces(b))
    for k, f in enumerate(sorted(found, key=lambda f: [round(x, 4) for x in f])):
        result['common%d' % (k + 1)] = f[0]
        result['middle%d' % (k + 1)] = list(f[1:])
    for k, (i, j) in enumerate(sorted(pairs)):
        result['pair%d' % (k + 1)] = 10 * (i + 1) + j + 1
    return result


def bodies(*all_):
    given = {'n': len(all_), 'less': [int(len(body) > 2) for body in all_]}
    for letter, body in zip('abcd', all_):
        given[letter + '_kind'], given[letter] = body[0], body[1]
        if len(body) > 2:
            given[letter + '_less_kind'], given[letter + '_less'] = body[2], body[3]
    return given


def primitive(x, kind):
    if kind == 'block':
        return 'translate([{0}[0], {0}[1], {0}[2]]) cube([{0}[3], {0}[4], {0}[5]]);'.format(x)
    if kind == 'pin':
        return 'translate([{0}[0], {0}[1], {0}[2]]) cylinder(r = {0}[3], h = {0}[4]);'.format(x)
    if kind == 'xpin':
        return 'translate([{0}[0], {0}[1], {0}[2]]) rotate([0, 90, 0]) cylinder(r = {0}[3], h = {0}[4]);'.format(x)
    if kind == 'orb':
        return 'translate([{0}[0], {0}[1], {0}[2]]) sphere(r = {0}[3]);'.format(x)
    return 'translate([{0}[0], {0}[1], {0}[2]]) cylinder(r1 = {0}[3], r2 = {0}[4], h = {0}[5]);'.format(x)


def whole(all_):
    """All bodies in one: they do not overlap, so the volume is the sum."""
    def one(letter, body):
        first = primitive(letter, body[0])
        if len(body) == 2:
            return first
        return 'difference() { %s %s }' % (first, primitive(letter + '_less', body[2]))
    return 'union() { %s }' % ' '.join(one(x, b) for x, b in zip('abcd', all_))


def no_faces(p):
    # OpenCascade may divide a round face where another body only touches it in a line: faces are not compared there.
    return {k: v for k, v in shared(p).items() if not k.startswith('faces')}


def case(name, why, all_, formula=None, scad=True, no_scad=None, judge=shared, **more):
    text = whole(all_) if scad and not more.get('refused') else None
    occt = judge
    if text is not None:
        # One number that both judges can know: the volume of everything together.
        def occt(p):
            found = judge(p)
            found['total'] = sum(found['volume%d' % (k + 1)] for k in range(p.n))
            return found
    return Case(name, why, bodies(*all_), occt=occt, scad=text, no_scad=no_scad,
                scad_is=(lambda m: {'total': m.volume}) if text else None, formula=formula, **more)


PLATE = ('block', [0, 0, 0, 20, 20, 10])
HOLED = ('block', [0, 0, 0, 20, 20, 10], 'pin', [10, 10, -1, 4, 12])
CUBE = ('block', [0, 0, 0, 10, 10, 10])

CASES = [
    case('block_on_block', 'A small block on a face of a large one, which gets a face in a face.',
         [PLATE, ('block', [3, 4, 10, 5, 5, 5])],
         formula=lambda p: {'shared': 1, 'common1': 25, 'volume1': 4000, 'volume2': 125, 'area1': 1600, 'area2': 150,
                            'faces1': 7, 'faces2': 6, 'middle1': [5.5, 6.5, 10]}),
    case('pin_on_block', 'A pin on a block: a round disc in a flat face.',
         [PLATE, ('pin', [8, 9, 10, 3, 6])],
         formula=lambda p: {'shared': 1, 'common1': 9 * pi, 'volume2': 54 * pi, 'middle1': [8, 9, 10]}),
    case('pin_in_hole', 'A pin that fills a hole: the common face is round.',
         [HOLED, ('pin', [10, 10, 0, 4, 10])],
         formula=lambda p: {'shared': 1, 'common1': 80 * pi, 'volume1': 4000 - 160 * pi, 'volume2': 160 * pi}),
    case('pin_proud_of_hole', 'A pin longer than the plate: its side is divided into three bands.',
         [HOLED, ('pin', [10, 10, -5, 4, 20])],
         formula=lambda p: {'shared': 1, 'common1': 80 * pi, 'volume2': 320 * pi, 'area2': 192 * pi, 'faces2': 5}),
    case('pin_in_a_blind_hole', 'A pin in a hole with a floor: a round band and a disc are shared.',
         [('block', [0, 0, 0, 20, 20, 10], 'pin', [10, 10, 4, 4, 8]), ('pin', [10, 10, 4, 4, 9])],
         formula=lambda p: {'shared': 2, 'common1': 16 * pi, 'common2': 48 * pi}),
    case('ball_in_a_hollow', 'A ball that fills a cavity: the whole ball surface is shared.',
         [('block', [0, 0, 0, 20, 20, 20], 'orb', [10, 10, 10, 5]), ('orb', [10, 10, 10, 5])],
         formula=lambda p: {'shared': 1, 'common1': 100 * pi, 'volume1': 8000 - 500 * pi / 3,
                            'volume2': 500 * pi / 3}),
    case('ball_in_a_dimple', 'A ball half sunk into a face: half of its surface is shared.',
         [('block', [0, 0, 0, 20, 20, 10], 'orb', [10, 10, 10, 5]), ('orb', [10, 10, 10, 5])],
         formula=lambda p: {'shared': 1, 'common1': 50 * pi, 'volume1': 4000 - 250 * pi / 3}),
    case('three_in_a_row', 'Three blocks in a row share two faces.',
         [CUBE, ('block', [10, 2, 2, 8, 6, 6]), ('block', [18, 0, 0, 4, 10, 10])],
         formula=lambda p: {'shared': 2, 'common1': 36, 'common2': 36, 'volume2': 288}),
    case('two_places', 'A bar across a U touches it in two places.',
         [('block', [0, 0, 0, 30, 10, 10], 'block', [10, -1, 4, 10, 12, 7]), ('block', [5, 2, 10, 20, 5, 4])],
         formula=lambda p: {'shared': 2, 'common1': 25, 'common2': 25, 'volume1': 2400, 'volume2': 400}),
    case('four_around_an_edge', 'Four blocks around one edge: four faces, and the diagonal pairs share only the edge.',
         [('block', [0, 0, 0, 10, 10, 10]), ('block', [-10, 0, 0, 10, 10, 10]),
          ('block', [-10, -10, 0, 10, 10, 10]), ('block', [0, -10, 0, 10, 10, 10])],
         formula=lambda p: {'shared': 4, 'common1': 100, 'common4': 100}),
    case('only_an_edge', 'Two blocks that touch along an edge share no face.',
         [CUBE, ('block', [10, 10, 0, 10, 10, 10])], scad=False,
         no_scad='two cubes that touch along an edge are no proper body for OpenSCAD',
         formula=lambda p: {'shared': 0, 'volume1': 1000, 'volume2': 1000, 'area1': 600, 'faces1': 6}),
    case('apart', 'Two blocks that do not touch share nothing.',
         [CUBE, ('block', [11, 0, 0, 10, 10, 10])], formula=lambda p: {'shared': 0, 'total': 2000}),
    case('different_size_in_one_plane', 'Two blocks side by side whose faces in one plane only partly cover each other.',
         [CUBE, ('block', [10, 6, -3, 5, 10, 8])],
         formula=lambda p: {'shared': 1, 'common1': 20, 'area1': 600, 'area2': 340, 'faces1': 7, 'faces2': 7}),
    case('cone_in_a_cone', 'A conical plug in its seat.',
         [('block', [-10, -10, 0, 20, 20, 10], 'frustum', [0, 0, -1, 2.6, 8.6, 12]),
          ('frustum', [0, 0, 0, 3.1, 8.1, 10])], scad=False,
         no_scad='the facets of the two cones are the same only where the judge of one body does not look',
         formula=lambda p: {'shared': 1, 'common1': pi * 11.2 * sqrt(125), 'volume2': pi * 10 / 3 *
                            (3.1 ** 2 + 3.1 * 8.1 + 8.1 ** 2)}),
    case('three_coaxial', 'A pin in a sleeve in a sleeve: round faces on round faces.',
         [('pin', [0, 0, 0, 3, 10]), ('pin', [0, 0, 0, 6, 10], 'pin', [0, 0, -1, 3, 12]),
          ('pin', [0, 0, 0, 9, 10], 'pin', [0, 0, -1, 6, 12])],
         formula=lambda p: {'shared': 2, 'common1': 60 * pi, 'common2': 120 * pi}),
    case('pins_side_by_side', 'Two pins that touch along a line share no face.',
         [('pin', [0, 0, 0, 5, 10]), ('pin', [10, 0, 0, 5, 10])], scad=False, judge=no_faces,
         no_scad='facets of two pins that touch are no judge of a line',
         formula=lambda p: {'shared': 0, 'volume1': 250 * pi, 'volume2': 250 * pi}),
    case('ball_on_a_block', 'A ball that rests on a face touches it in one point only.',
         [CUBE, ('orb', [5, 5, 13, 3])], formula=lambda p: {'shared': 0, 'volume2': 36 * pi}),
    case('pin_end_on_pin_end', 'Two pins end to end with different radii: the smaller disc is shared.',
         [('xpin', [0, 0, 0, 5, 10]), ('xpin', [10, 0, 0, 3, 8])],
         formula=lambda p: {'shared': 1, 'common1': 9 * pi, 'area1': 150 * pi, 'faces1': 4, 'faces2': 3}),
    case('far_away', 'A pin in a hole 5000 mm from the origin.',
         [('block', [5000, 5000, 5000, 20, 20, 10], 'pin', [5010, 5010, 4999, 4, 12]),
          ('pin', [5010, 5010, 5000, 4, 10])], scad=False,
         no_scad='facets 5000 mm from the origin lie in an STL file with too few digits',
         formula=lambda p: {'shared': 1, 'common1': 80 * pi}),
    case('tiny_on_huge', 'A block of 0.01 mm on a block of 1 m.',
         [('block', [0, 0, 0, 1000, 1000, 1000]), ('block', [300, 400, 1000, 0.01, 0.01, 0.01])],
         formula=lambda p: {'shared': 1, 'common1': 1e-4, 'volume2': 1e-6, 'faces1': 7, 'middle1': [300.005, 400.005,
                                                                                              1000]}),
    case('overlapping', 'Bodies that overlap have no common faces to share: wrong input.',
         [CUBE, ('block', [9, 2, 3, 5, 5, 5])], refused=True),
    case('one_inside_the_other', 'A block wholly inside another: wrong input.',
         [CUBE, ('block', [2, 2, 2, 3, 3, 3])], refused=True),
]
