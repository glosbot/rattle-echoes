# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""OpenSCAD as a judge: runs a text and measures the answer without rounding.

OpenSCAD counts booleans with fractions (CGAL) and can write its answer as fractions too (format nef3). Before it
starts, it moves every corner to the next multiple of 1/1048576 mm. For flat bodies whose corners lie on that grid the
answer is exact, and everything measured here is exact until it is turned into a float.

OpenSCAD has no curves, only facets. `extrapolated` measures the same text with n, 2n and 4n facets and gives the value
that they run towards, with a limit for its error. That is never called exact. There the quick way is good enough: the
triangles of an STL file, whose corners are rounded to 24 bits.

It is used as a finished program. Do not read or copy its source code: this kernel gets its own licence.
"""
import collections
import functools
import math
import os
import re
import shutil
import subprocess
import tempfile
from fractions import Fraction as Q

import numpy as np

PLACES = (r'C:\Program Files\OpenSCAD-2025.02.01-x86-64\openscad.com', r'C:\Program Files\OpenSCAD\openscad.com',
          '/usr/bin/openscad', '/usr/local/bin/openscad')
GRID = 2.0 ** -21           # OpenSCAD moves a corner by no more than this
SECONDS = 300
# An answer that is empty, flat, or touches itself along an edge is what some cases ask for.
EXPECTED = ('WARNING: Object may not be a valid 2-manifold and may need repair!',)


class Refused(Exception):
    """OpenSCAD could not do it, or its answer is not what the case says."""


@functools.lru_cache
def program():
    for place in (os.environ.get('OPENSCAD'), shutil.which('openscad'), *PLACES):
        if place and os.path.exists(place):
            return place
    return None


def missing():
    """Why this judge says nothing on this computer, or None."""
    return None if program() else 'OpenSCAD is not on this computer'


@functools.lru_cache
def version():
    p = subprocess.run([program(), '--version'], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=60)
    return p.stdout.decode('utf-8', 'replace').split()[-1]


def is_new():
    """Since 2022 there are two ways to compute, and only the slow one counts with fractions."""
    return int(version().split('.')[0]) >= 2022


def literal(value):
    """A parameter in OpenSCAD's language."""
    if isinstance(value, bool):
        return 'true' if value else 'false'
    if isinstance(value, str):
        return '"%s"' % value.replace('\\', '\\\\').replace('"', '\\"')
    if isinstance(value, (list, tuple)):
        return '[%s]' % ', '.join(map(literal, value))
    return repr(float(value)) if isinstance(value, float) else str(value)


def run(code, given, fn, kind='nef3', exact=False):
    """The bytes of the answer in the format nef3, with fractions, or stl. None for nothing at all. `exact`: an stl too is
    counted with fractions, which takes longer."""
    # The wide cube makes OpenSCAD count with fractions also where the text alone holds no boolean.
    whole = 'answer_();' if kind == 'stl' else 'intersection() { answer_(); cube(65536, center = true); }'
    text = '%s\n$fn = %d;\nmodule answer_() {\n%s\n}\n%s\n' % (
        '\n'.join('%s = %s;' % (k, literal(v)) for k, v in given.items()), fn, code, whole)
    with tempfile.TemporaryDirectory(prefix='judges') as folder:
        scad, out = os.path.join(folder, 'a.scad'), os.path.join(folder, 'a.' + kind)
        with open(scad, 'w', encoding='utf-8') as f:
            f.write(text)
        try:
            backend = ['--backend=' + ('Manifold' if kind == 'stl' and not exact else 'CGAL')] if is_new() else []
            if kind == 'stl' and not is_new():      # as text, it writes no more than 6 digits
                backend += ['--export-format', 'binstl']
            fonts = {'OPENSCAD_FONT_PATH': os.environ['FONTS']} if os.environ.get('FONTS') else {}
            p = subprocess.run([program(), *backend, '-o', out, scad], env={**os.environ, **fonts},
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=SECONDS)
        except subprocess.TimeoutExpired:
            raise Refused('OpenSCAD needs more than %d s with $fn = %d; choose smaller `fn`' % (SECONDS, fn)) from None
        said = p.stdout.decode('utf-8', 'replace')
        bad = [x for x in said.splitlines() if re.match('(EXPORT-)?(WARNING|ERROR)', x) and x not in EXPECTED]
        if bad:
            raise Refused('OpenSCAD says: %s' % '; '.join(bad[:3]))
        if 'top level object is empty' in said:
            return None
        if not os.path.exists(out) or not os.path.getsize(out):
            raise Refused('OpenSCAD ended with code %d: %s' % (p.returncode, said.strip()[-300:]))
        with open(out, 'rb') as f:
            return f.read()


def sub(a, b):
    return a[0] - b[0], a[1] - b[1], a[2] - b[2]


def cross(a, b):
    return a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


PAIRS = ((0, 0), (1, 1), (2, 2), (0, 1), (1, 2), (2, 0))


class Sum:
    """The moments of the pyramids between the origin and triangles: 6 times the volume, 24 and 120 times the others."""

    def __init__(self):
        self.zero, self.first, self.second = 0, [0] * 3, [0] * 6

    def add(self, a, b, c):
        d = dot(a, cross(b, c))
        s = [a[i] + b[i] + c[i] for i in range(3)]
        self.zero += d
        self.first = [x + d * y for x, y in zip(self.first, s)]
        self.second = [x + d * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j])
                       for x, (i, j) in zip(self.second, PAIRS)]

    def __add__(self, other):
        both = Sum()
        both.zero = self.zero + other.zero
        both.first = [x + y for x, y in zip(self.first, other.first)]
        both.second = [x + y for x, y in zip(self.second, other.second)]
        return both


class Mesh:
    """The faces of an answer: for each its loops of points, as floats."""

    def __init__(self, faces):
        self.faces = [[np.array(loop, dtype=float) for loop in loops] for loops in faces]
        self.starts = np.concatenate([l for f in self.faces for l in f])
        self.steps = np.concatenate([np.roll(l, -1, axis=0) - l for f in self.faces for l in f])
        self.low = np.array([np.min([l.min(axis=0) for l in f], axis=0) for f in self.faces])
        self.high = np.array([np.max([l.max(axis=0) for l in f], axis=0) for f in self.faces])

    def distance(self, p):
        """From a point to the nearest place on the faces."""
        size = np.maximum(np.einsum('ij,ij->i', self.steps, self.steps), 1e-300)
        k = np.clip(np.einsum('ij,ij->i', p - self.starts, self.steps) / size, 0, 1)
        best = np.linalg.norm(p - self.starts - k[:, None] * self.steps, axis=1).min()
        for i in np.flatnonzero(((self.low <= p + best) & (self.high >= p - best)).all(axis=1)):
            best = min(best, over(self.faces[i], p))
        return float(best)


def over(loops, p):
    """The distance to a flat face when the point stands over it, otherwise infinity."""
    turn = sum(np.cross(l - l[0], np.roll(l, -1, axis=0) - l[0]).sum(axis=0) for l in loops)
    n = turn / np.linalg.norm(turn)
    x = np.cross(n, (1, 0, 0) if abs(n[0]) < 0.9 else (0, 1, 0))
    x /= np.linalg.norm(x)
    y, inside = np.cross(n, x), False
    for l in loops:
        a = np.stack([(l - p) @ x, (l - p) @ y], axis=1)
        b = np.roll(a, -1, axis=0)
        rises = (a[:, 1] > 0) != (b[:, 1] > 0)
        with np.errstate(divide='ignore', invalid='ignore'):
            at = a[:, 0] - a[:, 1] * (b[:, 0] - a[:, 0]) / (b[:, 1] - a[:, 1])
        inside ^= bool((rises & (at > 0)).sum() % 2)
    return abs((p - loops[0][0]) @ n) if inside else math.inf


Answer = collections.namedtuple('Answer', 'volume centre inertia box area bodies cavities faces edges sharp mesh')


def read(data):
    """Everything about an answer with fractions. A sheet without thickness or a slit in a body counts as nothing."""
    lines = data.decode('utf-8').splitlines()
    if lines[0] != 'Selective Nef Complex' or lines[1] != 'standard':
        raise Refused('an unknown format: %s' % lines[:2])
    at, tables = 9, []
    for n in (int(lines[i].split()[1]) for i in range(2, 9)):
        tables.append([x[x.index('{') + 1:].rsplit('}', 1) for x in lines[at:at + n]])
        at += n
    vertices, halfedges, facets, volumes, shalfedges, _loops, _sfaces = tables

    def point(x):
        a, b, c, w = map(int, x.split('|')[1].split())
        return Q(a, w), Q(b, w), Q(c, w)
    places = [point(v[0]) for v in vertices]
    source = [int(e[0].split(',')[1]) for e in halfedges]               # the corner where a half edge starts
    full = [v[1].strip() == '1' for v in volumes]
    fields = [e[0].split('|')[0].split(',') for e in shalfedges]
    start, following = [int(f[3]) for f in fields], [int(f[6]) for f in fields]
    twin = [int(f[0].split(',')[0]) for f in facets]
    beside = [int(f[0].split('|')[0].split(',')[3]) for f in facets]    # the space that a half face looks into
    sums, area, faces, lines_ = collections.defaultdict(Sum), [], [], collections.Counter()
    for i, f in enumerate(facets):
        behind = beside[twin[i]]
        if full[beside[i]] or not full[behind]:                         # only faces that look out of a body
            continue
        turn, loops = [0, 0, 0], []
        for first in f[0].split(',')[1].split():
            loop, e = [], int(first)
            while not loop or e != int(first):
                loop.append(source[start[e]])
                e = following[e]
            lines_.update(frozenset(x) for x in zip(loop, loop[1:] + loop[:1]))
            loop = [places[v] for v in loop]
            loops.append(loop)
            for b, c in zip(loop[1:], loop[2:]):
                sums[behind].add(loop[0], b, c)
                turn = [x + y for x, y in zip(turn, cross(sub(b, loop[0]), sub(c, loop[0])))]
        if dot(turn, tuple(map(int, f[0].split('|')[1].split()))[:3]) <= 0:
            raise Refused('a face of OpenSCAD looks the wrong way')
        area.append(math.sqrt(dot(turn, turn)) / 2)
        faces.append(loops)
    if not faces:
        raise Refused('the answer of OpenSCAD has no volume')
    if min(s.zero for s in sums.values()) <= 0:
        raise Refused('a body of OpenSCAD has no volume')
    used = [p for loops in faces for loop in loops for p in loop]
    sharp = math.fsum(math.sqrt(dot(d, d)) for d in (sub(*(places[v] for v in e)) for e in lines_))
    return Answer(*sizes(functools.reduce(Sum.__add__, sums.values()), used), math.fsum(area), len(sums),
                  full.count(False) - 1, len(faces), len(lines_), sharp, Mesh(faces))


def sizes(whole, used):
    """Volume, centre, moments of inertia and box from the sums and all corners."""
    volume = whole.zero / 6
    centre = [x / (24 * volume) for x in whole.first]
    xx, yy, zz, xy, yz, zx = (x / 120 - volume * centre[i] * centre[j] for x, (i, j) in zip(whole.second, PAIRS))
    return (float(volume), [float(x) for x in centre], [float(x) for x in (yy + zz, zz + xx, xx + yy, -xy, -yz, -zx)],
            [float(f(p[i] for p in used)) for f in (min, max) for i in range(3)])


def triangles(data):
    """The corners in an STL file, as text or not."""
    if data[:5] == b'solid' and b'vertex' in data[:400]:
        words = re.findall(rb'vertex\s+(\S+)\s+(\S+)\s+(\S+)', data)
        return np.array(words, dtype=float).reshape(-1, 3, 3)
    each = np.dtype([('normal', '<f4', 3), ('corners', '<f4', (3, 3)), ('more', '<u2')])
    return np.frombuffer(data[84:], each, int.from_bytes(data[80:84], 'little'))['corners'].astype(float)


def faceted(data):
    """Everything but faces and edges about the triangles of an answer with facets."""
    found = triangles(data)
    # OpenSCAD of 2025 for Windows writes some corners twice, with another last one of 16 digits. Corners are one when
    # they agree in the 24 bits that an stl without text has; their place keeps all digits.
    every = found.reshape(-1, 3)
    _, first, number = np.unique(every.astype(np.float32) + np.float32(0), axis=0, return_index=True, return_inverse=True)
    points = every[first]
    corners = number.reshape(-1, 3)
    corners = corners[(corners != np.roll(corners, 1, axis=1)).all(axis=1)]
    group, sides = list(range(len(corners))), collections.defaultdict(list)

    def top(i):
        while group[i] != i:
            group[i] = group[group[i]]
            i = group[i]
        return i
    for t, corner in enumerate(corners.tolist()):
        for a, b in zip(corner, corner[1:] + corner[:1]):
            sides[min(a, b), max(a, b)].append(t)
    if any(len(at) % 2 for at in sides.values()):
        raise Refused('the triangles of OpenSCAD are not closed')
    for at in sides.values():
        if len(at) == 2:                    # where four meet, two bodies touch each other in an edge
            group[top(at[0])] = top(at[1])
    # Counted from the middle, so that a body far away keeps its digits.
    middle = (points.min(axis=0) + points.max(axis=0)) / 2
    a, b, c = np.moveaxis(points[corners] - middle, 1, 0)
    turn = np.cross(b - a, c - a)
    d, s, whole = np.einsum('ij,ij->i', a, np.cross(b, c)), a + b + c, Sum()
    whole.zero = math.fsum(d)
    whole.first = [math.fsum(d * s[:, i]) for i in range(3)]
    whole.second = [math.fsum(d * (a[:, i] * a[:, j] + b[:, i] * b[:, j] + c[:, i] * c[:, j] + s[:, i] * s[:, j]))
                    for i, j in PAIRS]
    if whole.zero <= 0:
        raise Refused('the answer of OpenSCAD has no volume')
    shells = np.bincount([top(t) for t in range(len(corners))], d)
    shells[abs(shells) < 1e-12 * np.abs(d).sum()] = 0       # two triangles on each other are no body: `area` has them
    volume, centre, inertia, _box = sizes(whole, [(0, 0, 0)])
    return Answer(volume, [x + y for x, y in zip(centre, middle)], inertia, [*points.min(axis=0), *points.max(axis=0)],
                  math.fsum(np.linalg.norm(turn, axis=1)) / 2, int((shells > 0).sum()), int((shells < 0).sum()),
                  None, None, None, Mesh([[points[t]] for t in corners]))


NUMBERS = ('volume', 'area', 'centre', 'box', 'inertia')
COUNTS = ('bodies', 'cavities', 'faces', 'edges', 'sharp')


def values(answer, means):
    """The numbers of an answer as lists of floats, or what `means` makes of them."""
    found = means(answer) if means else {k: getattr(answer, k) for k in NUMBERS}
    return {k: np.atleast_1d(np.array(v, dtype=float)) for k, v in found.items()}


def measured(code, given, means=None, fn=8):
    """A flat body: ({name: (numbers, limit of their error)}, counts, meshes, how)."""
    data = run(code, given, fn)
    if data is None:
        return None
    answer = read(data)
    moved = {'volume': answer.area * GRID, 'area': 4 * answer.sharp * GRID, 'centre': GRID * 4, 'box': GRID,
             'inertia': answer.area * GRID * max(answer.box[i + 3] - answer.box[i] for i in range(3)) ** 2}
    found = {k: (v, moved.get(k, 0.0)) for k, v in values(answer, means).items()}
    return found, {k: getattr(answer, k) for k in COUNTS}, [answer.mesh], 'exact'


FLAT = 'flat'


def directions(mesh):
    """How many directions the triangles of a mesh look in, to a thousandth. Slivers have none."""
    corners = np.array([loops[0] for loops in mesh.faces], dtype=float)
    turn = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    size = np.linalg.norm(turn, axis=1)
    kept = size > 1e-9 * max(1e-9, size.max())
    return len(np.unique(np.round(turn[kept] / size[kept, None], 3) + 0.0, axis=0))


def extrapolated(code, given, means=None, fn=(48, 96, 192), exact=False):
    """A curved body, measured with n, 2n and 4n facets.

    The error of facets falls with the square of their number. Two measures give one better value without that part,
    three give two such values and from them the next better one. What the last step still changes, doubled, is the
    limit of the error. `FLAT` when the number of facets changes nothing: then `measured` gives the exact answer. The
    directions of the triangles have to stay too, because no number of a large plate shows its rounding of 0.1 mm.

    The number of bodies has to stay the same, except where `means` says which numbers are compared: OpenSCAD of 2025
    divides a flat `projection` into hundreds of slivers, and its area is right all the same.

    `exact` is for bodies that fit into each other along a slanted round face: when OpenSCAD of 2025 joins such ones in
    its quick way, a skin without thickness stays between them.
    """
    if len(fn) != 3 or fn[1] != 2 * fn[0] or fn[2] != 2 * fn[1]:
        raise ValueError('`fn` is three numbers, each twice the one before')
    files = [run(code, given, n, 'stl', exact) for n in fn]
    if None in files:
        return None
    answers = [faceted(f) for f in files]
    levels, found = [values(a, means) for a in answers], {}
    same = means is not None or len({directions(a.mesh) for a in answers}) == 1
    if same and all(abs(b[k] - a[k]).max() <= 1e-6 * max(1e-3, abs(a[k]).max()) for a, b in zip(levels, levels[1:])
                    for k in a):
        return FLAT
    for k in levels[0]:
        one, two, four = (level[k] for level in levels)
        rough, fine = (4 * two - one) / 3, (4 * four - two) / 3
        best = (16 * fine - rough) / 15
        # The second part is what the 24 bits of a corner can do.
        found[k] = best, 2 * float(abs(best - fine).max()) + 2.0 ** -23 * float(abs(best).max())
    counts = {k: getattr(answers[-1], k) for k in ('bodies', 'cavities')}
    if means is None and any(getattr(a, k) != counts[k] for a in answers for k in counts):
        raise Refused('the number of bodies changes with the number of facets')
    return found, counts, [a.mesh for a in answers], 'extrapolated from %d, %d and %d facets' % tuple(fn)
