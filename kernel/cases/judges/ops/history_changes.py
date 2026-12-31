# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Which faces and edges a step left as they were, changed, lost and made: Modified, Generated and IsDeleted."""
from OCP.BRep import BRep_Tool
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepFilletAPI import BRepFilletAPI_MakeChamfer, BRepFilletAPI_MakeFillet
from OCP.TopAbs import TopAbs_EDGE, TopAbs_FACE
from OCP.TopTools import TopTools_ListOfShape

from judge import Case
from occt import box, cylinder, edges, faces, middle_of_edge, moved, near

NO_SCAD = 'it knows no faces and no edges'


def solids(p):
    """Rows of a kind, a place and sizes: 0 is a block, 1 an upright rod with radius and height."""
    return [cylinder(a, b, (x, y, z)) if kind else moved(box((a, b, c)), (x, y, z)) for kind, x, y, z, a, b, c in p.bodies]


def fates(maker, result, given, kind):
    """How many came through whole, were changed into how many, were lost, and how many are new."""
    all_ = (faces if kind == TopAbs_FACE else edges)
    seam = lambda edge, shape: any(BRep_Tool.IsClosed_s(edge, face) for face in faces(shape))
    of = lambda shape: [one for one in all_(shape) if kind == TopAbs_FACE or not seam(one, shape)]
    there, known = of(result), []
    whole = changed = parts = lost = 0
    for shape in given:
        for one in of(shape):
            left = [new for new in maker.Modified(one) if any(new.IsSame(other) for other in there)]
            if maker.IsDeleted(one):
                lost += 1
            elif left:
                changed, parts = changed + 1, parts + len(left)
                known += left
            else:
                whole += 1
                known.append(one)
    new = sum(not any(one.IsSame(other) for other in known) for one in there)
    return dict(whole=whole, changed=changed, parts=parts, lost=lost, new=new)


def told(maker, result, given, with_edges=True):
    out = fates(maker, result, given, TopAbs_FACE)
    if with_edges:
        out.update({'edge_' + name: value for name, value in fates(maker, result, given, TopAbs_EDGE).items()})
    return out


def combined(p):
    first, *others = given = solids(p)
    maker = {'join': BRepAlgoAPI_Fuse, 'cut': BRepAlgoAPI_Cut, 'common': BRepAlgoAPI_Common}[p.work]()
    lists = TopTools_ListOfShape(), TopTools_ListOfShape()
    lists[0].Append(first)
    [lists[1].Append(other) for other in others]
    maker.SetArguments(lists[0])
    maker.SetTools(lists[1])
    maker.Build()
    return told(maker, maker.Shape(), given)


def at_edges(p):
    """A rounding or bevel on the edges in whose middle the rows say; the grown faces are those of these edges."""
    body, = given = solids(p)
    maker = (BRepFilletAPI_MakeFillet if p.work == 'fillet' else BRepFilletAPI_MakeChamfer)(body)
    chosen = []
    for edge in edges(body):
        if any(all(near(a, b) for a, b in zip(middle_of_edge(edge), place)) for place in p.places):
            maker.Add(p.size, edge)
            chosen.append(edge)
    assert len(chosen) == len(p.places), 'an edge was not found'
    maker.Build()
    out = told(maker, maker.Shape(), given, with_edges=False)
    out['grown'] = sum(len(list(maker.Generated(edge))) for edge in chosen)
    return out


def block(x, y, z, a, b, c):
    return [0, x, y, z, a, b, c]


def rod(x, y, z, r, h):
    return [1, x, y, z, r, h, 0]


def counts(face, edge=None, grown=None):
    names = 'whole', 'changed', 'parts', 'lost', 'new'
    out = dict(zip(names, face))
    out.update({'edge_' + name: value for name, value in zip(names, edge or ())})
    if grown is not None:
        out['grown'] = grown
    return lambda p: out


def case(name, why, work, bodies, formula):
    return Case(name, why, dict(work=work, bodies=bodies), occt=combined, no_scad=NO_SCAD, formula=formula)


def edged(name, why, work, size, body, places, formula):
    return Case(name, why, dict(work=work, size=size, bodies=[body], places=places), occt=at_edges, no_scad=NO_SCAD,
                formula=formula)


PLATE = block(0, 0, 0, 40, 30, 10)

# Counted by hand: faces first, then edges, each as whole, changed, into so many, lost, new
CASES = [
    case('hole', 'A hole: the rod keeps its wall and loses both ends.', 'cut', [PLATE, rod(12, 15, -1, 4, 12)],
         counts((4, 3, 3, 2, 0), (12, 0, 0, 2, 2))),
    case('corner', 'A corner goes: three faces of the plate are smaller, three of the tool are new walls.', 'cut',
         [PLATE, block(30, 20, 5, 20, 20, 20)], counts((3, 6, 6, 3, 0), (9, 6, 6, 9, 6))),
    case('slot', 'A slot right through divides faces and edges in two.', 'cut',
         [PLATE, block(18, -1, 5, 4, 32, 10)], counts((3, 6, 7, 3, 0), (10, 4, 6, 10, 8))),
    case('apart', 'A slot that divides the body: everything along it is there twice.', 'cut',
         [PLATE, block(18, -1, -1, 4, 32, 12)], counts((2, 6, 10, 4, 0), (8, 4, 8, 12, 8))),
    case('misses', 'A tool that touches nothing: all is as before, and the tool is gone.', 'cut',
         [PLATE, block(60, 0, 0, 5, 5, 5)], counts((6, 0, 0, 6, 0), (12, 0, 0, 12, 0))),
    case('inside', 'A room inside: the tool gives all its faces and edges.', 'cut',
         [PLATE, block(10, 10, 3, 5, 5, 4)], counts((12, 0, 0, 0, 0), (24, 0, 0, 0, 0))),
    case('two_holes', 'Two tools in one step.', 'cut', [PLATE, rod(12, 15, -1, 4, 12), rod(28, 15, -1, 5, 12)],
         counts((4, 4, 4, 4, 0), (12, 0, 0, 4, 4))),
    case('pin', 'A pin joined through a plate: its wall falls into two pieces.', 'join', [PLATE, rod(12, 15, -5, 4, 20)],
         counts((6, 3, 4, 0, 0), (14, 0, 0, 0, 2))),
    case('common', 'What two blocks share has three faces of each.', 'common', [PLATE, block(30, 20, 5, 20, 20, 20)],
         counts((0, 6, 6, 6, 0), (0, 6, 6, 18, 6))),
    case('far', 'The same corner five metres from the origin.', 'cut',
         [block(5000, -4000, 0, 40, 30, 10), block(5030, -3980, 5, 20, 20, 20)],
         counts((3, 6, 6, 3, 0), (9, 6, 6, 9, 6))),
    case('tiny', 'A pocket of 0.1 mm in a block of a metre.', 'cut',
         [block(0, 0, 0, 1000, 1000, 500), block(500, 500, 499.9, 0.1, 0.1, 1)],
         counts((6, 5, 5, 1, 0), (16, 4, 4, 4, 4))),
    edged('rounding', 'A rounding on one upright edge: four faces are cut, one grew out of the edge.', 'fillet', 3, PLATE,
          [[40, 30, 5]], counts((2, 4, 4, 0, 1), grown=1)),
    edged('two_roundings', 'Two edges give two faces, each with its own edge.', 'fillet', 3, PLATE,
          [[40, 30, 5], [40, 0, 5]], counts((1, 5, 5, 0, 2), grown=2)),
    edged('rim', 'The round rim of a rod.', 'fillet', 1, rod(0, 0, 0, 8, 20), [[-8, 0, 20]],
          counts((1, 2, 2, 0, 1), grown=1)),
    edged('bevel', 'A bevel on an upper edge.', 'chamfer', 2, PLATE, [[20, 0, 10]], counts((2, 4, 4, 0, 1), grown=1)),
    edged('bevels', 'Bevels around the top meet at its corners.', 'chamfer', 2, PLATE,
          [[20, 0, 10], [20, 30, 10], [0, 15, 10], [40, 15, 10]], counts((1, 5, 5, 0, 4), grown=4)),
]
