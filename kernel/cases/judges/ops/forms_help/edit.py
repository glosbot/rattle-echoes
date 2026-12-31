# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""A net that the cases of the edits change, and what they all need: its edges, rims and normals.

The edits are worked out here a second time, from what each operation says it does. Points keep any order: only the shape
counts. Sharpness 100 stands for "sharp for ever".
"""
import numpy as np

import occt
from ops.forms_help import EVER, NONE, net, table


def refuse(why):
    raise occt.Refused(why)


def key(a, b):
    return frozenset((int(a), int(b)))


class Mesh:
    def __init__(self, points, faces, edges=None, corners=None):
        self.points = [np.array(p, dtype=float) for p in points]
        self.faces = [[int(i) for i in f] for f in faces]
        self.edges, self.corners = dict(edges or {}), dict(corners or {})

    def sides(self, f):
        face = self.faces[f]
        return list(zip(face, face[1:] + face[:1]))

    def edge_faces(self):
        found = {}
        for f in range(len(self.faces)):
            for a, b in self.sides(f):
                found.setdefault(key(a, b), []).append(f)
        return found

    def rims(self):
        """Each rim as a chain of points, walked as the faces beside it walk; it begins with its smallest number, and the
        rims come in the order of these."""
        beside = self.edge_faces()
        next_ = {a: b for f in range(len(self.faces)) for a, b in self.sides(f) if len(beside[key(a, b)]) == 1}
        rims = []
        while next_:
            start = min(next_)
            chain, at = [], start
            while at in next_:
                chain.append(at)
                at = next_.pop(at)
            rims.append(chain)
        return rims

    def normal(self, f):
        """The direction out of a face, by the sum of Newell."""
        total = sum(np.cross(self.points[a], self.points[b]) for a, b in self.sides(f))
        return total / np.linalg.norm(total)

    def check(self):
        """No edge walked twice the same way, and the faces around each point hang together through edges."""
        walked = [s for f in range(len(self.faces)) for s in self.sides(f)]
        if len(set(walked)) != len(walked):
            refuse('two faces run the same way along an edge')
        beside = self.edge_faces()
        for p in {p for f in self.faces for p in f}:
            own = {f for f, face in enumerate(self.faces) if p in face}
            reached = {min(own)}
            while True:
                more = {g for f in reached for e, fs in beside.items() if f in fs and p in e for g in fs} - reached
                if not more:
                    break
                reached |= more
            if reached != own:
                refuse('faces meet in a point only')
        return self

    def net(self):
        """The net for the judges: points that no face uses are left out."""
        self.check()
        used = sorted({p for f in self.faces for p in f})
        new = {p: i for i, p in enumerate(used)}
        beside = self.edge_faces()
        edges = [[*sorted(new[p] for p in e), s] for e, s in self.edges.items() if e in beside]
        corners = [[new[p], s] for p, s in self.corners.items() if p in new]
        return net([self.points[p] for p in used], [[new[p] for p in f] for f in self.faces], edges, corners)


def mesh(p):
    edges = {key(e[0], e[1]): float(e[2]) for e in p.edges if len(e) == 3}
    corners = {int(c[0]): float(c[1]) for c in p.corners if len(c) == 2}
    return Mesh(p.points, p.faces, edges, corners)


def given(points, faces, edges=NONE, corners=NONE, **more):
    return dict(points=table(points), faces=[list(f) for f in faces], edges=edges, corners=corners, **more)


def raise_to(table_, at, sharpness):
    """Where two sharp things come together, the sharper one stays."""
    table_[at] = max(sharpness, table_.get(at, 0))


def best_shift(m, a, b):
    """The shift `k` for which the points a[i] and b[k - i], which face each other, are nearest by the sum of squares."""
    n = len(a)
    cost = [sum(float(np.sum((m.points[a[i]] - m.points[b[(k - i) % n]]) ** 2)) for i in range(n)) for k in range(n)]
    order = np.argsort(cost, kind='stable')
    if n > 1 and cost[order[1]] - cost[order[0]] < 1e-9 * (1 + cost[order[0]]):
        refuse('the case is no good: two turns are equally short')
    return int(order[0])


def all_sharp(faces):
    """Every edge of the faces sharp for ever, as rows of a case."""
    found = sorted({tuple(sorted((a, b))) for f in faces for a, b in zip(f, f[1:] + f[:1])})
    return [[a, b, EVER] for a, b in found]
