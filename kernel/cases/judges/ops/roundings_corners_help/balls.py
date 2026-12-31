# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""The OpenSCAD texts of the cases of roundings-corners_balls."""
import itertools
import math

import numpy as np

from ops.roundings_corners_help import unit

# The hull of points on the rounded body itself: arcs across each edge and a fan of them over each corner. So the flat
# faces stay exactly where they are, and the error falls evenly with the number of facets.
CLOUD = '''
function unit(v) = v / norm(v);
function slerp(a, b, t) = let (w = acos(max(-1, min(1, a * b)))) w < 0.001 ? a : (a * sin((1 - t) * w) + b * sin(t * w)) / sin(w);
function steps(a, b) = max(2, ceil($fn * acos(max(-1, min(1, a * b))) / 360));
function across(E) = [for (e = E) let (m = steps(e[1], e[2])) for (k = [0 : m]) e[0] + r * slerp(e[1], e[2], k / m)];
function fans(V) = [for (v = V) let (n = v[1], mid = unit([for (i = [0 : len(n) - 1]) 1] * n))
    for (i = [0 : len(n) - 1]) let (a = n[i], b = n[(i + 1) % len(n)], m = steps(a, b), j = steps(mid, a))
        for (k = [0 : m]) for (l = [0 : j]) v[0] + r * slerp(mid, slerp(a, b, k / m), l / j)];
module cloud(P) hull() polyhedron(P, [for (i = [0 : len(P) - 1]) [i, (i + 1) % len(P), (i + 2) % len(P)]]);
'''

# The points of a half or a quarter of a cylinder moved inwards: `z = H + lean x - r` is the height of the upper middle.
SECTOR = CLOUD + '''
s = 10 - r; a = asin(r / s); w = s * cos(a); n = $fn / 2; b = quarter ? 90 - a : 180 - a;
function top(x) = H + lean * x - r * sqrt(1 + lean * lean);
up = unit([-lean, 0, 1]); down = [0, 0, -1]; side = [0, -1, 0]; left = [-1, 0, 0];
T = [for (k = [0 : n]) a + (b - a) * k / n];
function low(t) = [s * cos(t), s * sin(t), r];
function high(t) = [s * cos(t), s * sin(t), top(s * cos(t))];
function out(t) = [cos(t), sin(t), 0];
function up_edge(p, m, k) = [[[p[0], p[1], r], m, k], [[p[0], p[1], top(p[0])], m, k]];
P = quarter ? [[w, r], [r, r], [r, w]] : [[w, r], [-w, r]];
N = quarter ? [[side, out(a)], [left, side], [out(b), left]] : [[side, out(a)], [out(b), side]];
// The straight sides, from corner to corner, with the normal of each.
S = quarter ? [[P[0], P[1], side], [P[1], P[2], left]] : [[P[0], P[1], side]];
E = concat([for (t = T) [low(t), down, out(t)]], [for (t = T) [high(t), up, out(t)]],
    [for (q = S) for (c = [q[0], q[1]]) each [[[c[0], c[1], r], down, q[2]], [[c[0], c[1], top(c[0])], up, q[2]]]],
    [for (i = [0 : len(P) - 1]) each up_edge(P[i], N[i][0], N[i][1])]);
V = [for (i = [0 : len(P) - 1]) each [[[P[i][0], P[i][1], r], [down, N[i][0], N[i][1]]],
    [[P[i][0], P[i][1], top(P[i][0])], [up, N[i][0], N[i][1]]]]];
cloud(concat(across(E), fans(V)));
'''

def sector_scad(quarter, high, lean=0):
    """A half or a quarter of a cylinder of radius 10 and the height `high` with all edges round."""
    return 'quarter = %s; H = %r; lean = %r;\n' % ('true' if quarter else 'false', float(high), float(lean)) + SECTOR

def vector(p):
    return '[%r, %r, %r]' % tuple(map(float, p))

def hulled(planes, corners):
    """The corners of the body moved inwards with the normals of its faces, as `cloud` takes them."""
    on = [[n for n, d in planes if abs(n @ c - d) < 1e-6] for c in corners]
    edges_, fans = [], []
    for c, normals in zip(corners, on):
        mid = unit(sum(normals))
        x = unit(np.cross(mid, [1, 0, 0] if abs(mid[0]) < 0.9 else [0, 1, 0]))
        y = np.cross(mid, x)
        normals = sorted(normals, key=lambda n: math.atan2(n @ y, n @ x))
        fans.append('[%s, [%s]]' % (vector(c), ', '.join(map(vector, normals))))
    for i, j in itertools.combinations(range(len(corners)), 2):
        both = [n for n in on[i] if any(np.allclose(n, m) for m in on[j])]
        if len(both) == 2:
            edges_ += ['[%s, %s, %s]' % (vector(corners[k]), vector(both[0]), vector(both[1])) for k in (i, j)]
    return CLOUD + 'cloud(concat(across([%s]),\n    fans([%s])));' % (', '.join(edges_), ', '.join(fans))

# The air of the pocket is half a cylinder with all edges round, higher than the plate.
POCKET = sector_scad(False, 10).replace('cloud(concat(across(E), fans(V)));',
    'difference() { translate([-20, -20, -10]) cube([40, 40, 15]); cloud(concat(across(E), fans(V))); }')

# The inset prism, its outline grown by r between the heights r and H - r, and balls along the edges of both ends.
BITE = '''
H = 12; s = 6 + r; b = asin(r / s); w = s * cos(b); n = $fn / 2;
P = concat([[-15 + r, r], [15 - r, r], [15 - r, 20 - r]],
    [for (k = [0 : n]) let (t = 360 - b - (180 - 2 * b) * k / n) [s * cos(t), 20 + s * sin(t)]],
    [[-15 + r, 20 - r]]);
module knob() rotate_extrude() polygon([for (k = [0 : $fn / 2]) let (t = -90 + 360 * k / $fn) [r * cos(t), r * sin(t)]]);
module tube(a, c) let (d = c - a) translate(a) rotate([0, 0, atan2(d[1], d[0])]) rotate([0, 90, 0])
    cylinder(h = norm(d), r = r);
union() {
    linear_extrude(height = H) polygon(P);
    translate([0, 0, r]) linear_extrude(height = H - 2 * r) offset(r = r) polygon(P);
    for (z = [r, H - r]) {
        L = [[-15 + r, r], [15 - r, r], [15 - r, 20 - r], [w, 20 - r]];
        R = [[-w, 20 - r], [-15 + r, 20 - r], [-15 + r, r]];
        for (i = [0 : 2]) tube([L[i][0], L[i][1], z], [L[i + 1][0], L[i + 1][1], z]);
        for (i = [0 : 1]) tube([R[i][0], R[i][1], z], [R[i + 1][0], R[i + 1][1], z]);
        for (c = concat(L, R)) translate([c[0], c[1], z]) knob();
        translate([0, 20, z]) rotate([0, 0, 180 + b]) rotate_extrude(angle = 180 - 2 * b) translate([s, 0]) circle(r);
    }
}
'''

ONE = CLOUD + '''
H = 12; e = 0.2;
// What the rounding of a square edge takes, seen along it: the corner at the origin, the body towards -x and -y.
function sq() = concat([[e, e], [e, -r]], [for (k = [0 : $fn / 4]) let (t = 90 * k * 4 / $fn)
    [-r + r * cos(t), -r + r * sin(t)]], [[-r, e]]);
module half() linear_extrude(height = H) polygon([for (k = [0 : $fn / 2]) let (t = 360 * k / $fn)
    [10 * cos(t), 10 * sin(t)]]);
module tools() {
    translate([0, 0, H]) rotate_extrude(angle = 180) translate([10, 0]) polygon(sq());
    translate([-15, 0, H]) rotate([90, 0, 90]) linear_extrude(height = 30)
        polygon([for (q = sq()) [-q[0], q[1]]]);
}
intersection() {
    half();
    union() {
        difference() { translate([-20, -5, -1]) cube([20, 20, 30]); tools(); }
        intersection() { translate([-0.5, -5, -1]) cube([20, 20, 30]); translate([0, 0, -30]) whole(); }
    }
}
'''
# Half a cylinder with all edges round, 30 mm longer downwards, so that its lower edges lie outside of the body.
ONE = ONE.replace('module tools()', 'module whole() {\n' + sector_scad(False, 42).replace(CLOUD, '') + '\n}\nmodule tools()')
