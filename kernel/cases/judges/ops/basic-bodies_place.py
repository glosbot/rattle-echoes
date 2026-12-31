# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Places and formulas that the cases of the operations basic-bodies_* have in common. No cases are in here.

A place has the parameters `at`, the origin, `up`, the axis, and `along`, the direction from which angles count.
"""
from math import nan

import numpy as np

from occt import MISSING, Refused, frame

if not MISSING:
    from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt

PLAIN = dict(at=[0, 0, 0], up=[0, 0, 1], along=[1, 0, 0])
SLANTED = dict(at=[3, -7, 5], up=[1, 2, 3], along=[2, -1, 1])
FAR = dict(at=[5000, -3000, 4000], up=[0, 1, 2], along=[1, 1, 0])
NO_NUMBER = nan
SIX_DIGITS = 'it writes six digits, which is too rough 5 m from the origin and for sizes this different'

# Puts what stands behind it to its place.
SCAD = '''
z = up / norm(up); y = cross(z, along) / norm(cross(z, along)); x = cross(y, z);
module there() { multmatrix([for (i = [0:2]) [x[i], y[i], z[i], at[i]]]) children(); }
'''


def axes(p):
    """x, y, z and the origin of the place."""
    up = np.array(p.up, float)
    y = np.cross(up, np.array(p.along, float))
    x = np.cross(y, up)
    return [v / np.linalg.norm(v) for v in (x, y, up)] + [np.array(p.at, float)]


def ax2(p):
    return frame(p.at, p.up, p.along)


def other_ax2(p, corner, up, along):
    """Axes given in the ones of the place."""
    x, y, z, at = axes(p)

    def there(v):
        return x * v[0] + y * v[1] + z * v[2]
    return gp_Ax2(gp_Pnt(*map(float, at + there(corner))), gp_Dir(*map(float, there(up))),
                  gp_Dir(*map(float, there(along))))


def world(p, local):
    """A point given in the axes of the place."""
    x, y, z, at = axes(p)
    return [float(v) for v in at + x * local[0] + y * local[1] + z * local[2]]


def wanted(true, text):
    """OpenCascade makes an empty, a crossed or a turned body of some wrong sizes, and with a radius that is not a number
    it never ends; for them the refusal is made here."""
    if not true:
        raise Refused(text)


def rule(function, low, high, parts=64, order=12):
    """Gauss' rule over an interval, in many parts."""
    places, weights = np.polynomial.legendre.leggauss(order)
    half = (high - low) / (2 * parts)
    middles = low + half * (2 * np.arange(parts) + 1)
    return sum(w * half * sum(function(m + half * t) for m in middles) for t, w in zip(places, weights))


def without_counts(m):
    """OpenSCAD writes corners with six digits. Four of them do not lie in one plane any more, so it counts more faces."""
    return {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'box': m.box, 'inertia': m.inertia}


def without_box(m):
    """In a slanted place no corner of a facet lies where a round body reaches farthest, and the box of the facets does not
    run evenly to its end: it is 0.001 to 0.002 mm too small. OpenCascade alone judges it there."""
    return {'volume': m.volume, 'area': m.area, 'centre': m.centre, 'inertia': m.inertia}
