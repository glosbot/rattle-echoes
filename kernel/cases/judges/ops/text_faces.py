# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Letters pushed straight onto the faces of a body, raised from them or cut into them.

The letters are those of fonts on this computer: Liberation Sans and DejaVu Sans. OpenCascade reads their outlines with
Font_BRepFont at a size where its raster of 4800 dpi has one pixel for each unit of the font, so nothing is rounded.
OpenSCAD gets them as `polygon()` of the outlines that `outline` below reads from the same font files, after the
published description of TrueType; so two programs read every letter, each in its own way. OpenSCAD's own `text()`
was tried and is not used: its outlines are smaller by about 6 parts in 100,000 than the files say (the box of the
Liberation "o" of 86 to 1053 units comes out as 58.32 to 714.07 at size 1000, not 58.32 to 714.11), and DejaVu's differ
by up to 2 parts in 10,000.
"""
import struct
from judge import Case, font as file_of
from occt import box, common, cut, done, frame, join, moved, sphere, turned

SANS = '/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf'
DEJAVU = '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'
UNITS = 2048        # of both fonts on their letter size



def outline(font, code):
    """The contours of a letter as the TrueType file has them, in font units: each a list of (x, y, on the curve)."""
    with open(file_of(font), 'rb') as f:
        data = f.read()
    u16 = lambda at: struct.unpack_from('>H', data, at)[0]
    i16 = lambda at: struct.unpack_from('>h', data, at)[0]
    u32 = lambda at: struct.unpack_from('>I', data, at)[0]
    tables = {data[12 + 16 * i:16 + 16 * i].decode(): u32(20 + 16 * i) for i in range(u16(4))}
    cmap = tables['cmap']
    glyph = None
    for k in range(u16(cmap + 2)):
        sub = cmap + u32(cmap + 8 + 8 * k)
        if u16(sub) != 4:
            continue
        n = u16(sub + 6) // 2
        for i in range(n):
            end, start = u16(sub + 14 + 2 * i), u16(sub + 16 + 2 * n + 2 * i)
            if start <= code <= end:
                delta, at = i16(sub + 16 + 4 * n + 2 * i), sub + 16 + 6 * n + 2 * i
                offset = u16(at)
                glyph = (code + delta) % 65536 if offset == 0 else (u16(at + offset + 2 * (code - start)) + delta) % 65536
    long = i16(tables['head'] + 50)

    def read(number):
        loca = tables['loca']
        start, end = ((u32(loca + 4 * number), u32(loca + 4 * number + 4)) if long else
                      (2 * u16(loca + 2 * number), 2 * u16(loca + 2 * number + 2)))
        if start == end:
            return []
        at = tables['glyf'] + start
        count = i16(at)
        if count < 0:                                   # made of other letters, only moved
            found, at = [], at + 10
            while True:
                flags, part = u16(at), u16(at + 2)
                words = flags & 1
                dx, dy = ((i16(at + 4), i16(at + 6)) if words else struct.unpack_from('>bb', data, at + 4))
                at += 8 if words else 6
                if not flags & 2 or flags & 0xc8:
                    raise ValueError('a composite letter that is scaled or joined at points')
                found += [[(x + dx, y + dy, on) for x, y, on in c] for c in read(part)]
                if not flags & 0x20:
                    return found
        ends = [u16(at + 10 + 2 * i) for i in range(count)]
        at += 10 + 2 * count
        at += 2 + u16(at)
        flags = []
        while len(flags) <= ends[-1]:
            flag = data[at]
            at += 1
            flags.append(flag)
            if flag & 8:
                flags += [flag] * data[at]
                at += 1
        axes = []
        for short, same in ((2, 16), (4, 32)):
            value, values = 0, []
            for flag in flags:
                if flag & short:
                    value += data[at] if flag & same else -data[at]
                    at += 1
                elif not flag & same:
                    value += i16(at)
                    at += 2
                values.append(value)
            axes.append(values)
        points = [(x, y, flag & 1) for x, y, flag in zip(*axes, flags)]
        return [points[a:b + 1] for a, b in zip([0] + [e + 1 for e in ends], ends)]

    return read(glyph)


def pieces(contour):
    """The lines and parabolas of a contour: lists of two or three points. Between two points beside the curve lies
    one on it."""
    n = len(contour)
    full = []
    for i, (x, y, on) in enumerate(contour):
        px, py, before = contour[i - 1]
        if not on and not before:
            full.append(((x + px) / 2, (y + py) / 2, 1))
        full.append((x, y, on))
    first = next(i for i, p in enumerate(full) if p[2])
    full = full[first:] + full[:first + 1]
    found, i = [], 0
    while i + 1 < len(full):
        step = 1 if full[i + 1][2] else 2
        found.append([list(p[:2]) for p in full[i:i + step + 1]])
        i += step
    return found


def scad_letters(font, codes, em, xs):
    """A module `flat()` with the letters as polygons; a parabola has $fn / 8 sides."""
    text = ['function bend(q, n) = len(q) == 2 ? [q[0]] : [for (i = [0 : n - 1]) let (t = i / n)',
            '    (1 - t) * (1 - t) * q[0] + 2 * t * (1 - t) * q[1] + t * t * q[2]];',
            'function loop(c) = [for (q = c) each bend(q, max(2, floor($fn / 8)))];',
            'module letter(cs) { ls = [for (c = cs) loop(c)];',
            '    starts = [for (i = 0, s = 0; i <= len(ls); s = s + (i < len(ls) ? len(ls[i]) : 0), i = i + 1) s];',
            '    polygon([for (l = ls) each l], [for (i = [0 : len(ls) - 1]) [for (k = [0 : len(ls[i]) - 1]) starts[i] + k]]); }',
            'module flat(which = -1) {']
    first = len(text)
    for code, x in zip(codes, xs):
        contours = [pieces(c) for c in outline(font, int(code))]
        placed = [[[[x + a * em / UNITS, b * em / UNITS] for a, b in q] for q in c] for c in contours]
        text.append('    if (which < 0 || which == %d) letter(%r);' % (len(text) - first, placed))
    return '\n'.join(text + ['}'])


def flat_letters(font, codes, em, xs):
    """The faces of the letters in the plane z = 0, one shape for each, with the origin of each at (x, 0)."""
    from OCP.NCollection import NCollection_Utf8String
    from OCP.StdPrs import StdPrs_BRepFont
    from OCP.gp import gp_Pnt, gp_Trsf, gp_Vec
    from occt import placed
    size = UNITS * 72 / 4800
    face = StdPrs_BRepFont()
    if not face.Init(NCollection_Utf8String(file_of(font)), size, 0):
        raise ValueError('no font at %s' % font)
    face.SetCompositeCurveMode(False)
    found = []
    for code, x in zip(codes, xs):
        scale = gp_Trsf()
        scale.SetScale(gp_Pnt(0, 0, 0), em / size)
        found.append(moved(placed(face.RenderGlyph(chr(int(code))), scale), (x, 0, 0)))
    return found


def framed(shape, origin, z, x):
    """A shape of the flat frame in the frame with this origin, z and x."""
    from OCP.gp import gp_Ax3, gp_Dir, gp_Pnt, gp_Trsf
    from occt import placed
    change = gp_Trsf()
    change.SetTransformation(gp_Ax3(gp_Pnt(*map(float, origin)), gp_Dir(*map(float, z)), gp_Dir(*map(float, x))),
                             gp_Ax3())
    return placed(shape, change)


def built(p):
    """The body of a case."""
    if p.body == 'box':             # corner, size, and turned about the x axis
        return turned(box(p.size, p.at), p.tilt, (1, 0, 0))
    if p.body == 'rod':             # lying along x, its axis through `at`
        # The seam of the wall is turned to the side, away from the letters: across a letter it would stay as an edge
        from OCP.BRepPrimAPI import BRepPrimAPI_MakeCylinder
        return BRepPrimAPI_MakeCylinder(frame(p.at, (1, 0, 0), (0, -1, 0)), p.size[0], p.size[1]).Shape()
    if p.body == 'ball':
        return sphere(p.size[0], p.at)
    raise ValueError(p.body)


def unit(v):
    size = sum(a * a for a in v) ** 0.5
    return [a / size for a in v]


def prisms(p, low, high):
    """The letters between two heights above the plane of their frame."""
    z = unit(p.z)
    for face in flat_letters(p.font, p.codes, p.em, p.xs):
        from occt import extrude
        solid = moved(extrude(face, high - low), (0, 0, low))
        yield framed(solid, p.origin, p.z, p.x)


def lettered(p):
    body = built(p)
    along = [p.h * a for a in unit(p.z)]
    far = p.far
    result = body
    if p.ends == 'along':
        for tool in prisms(p, -far, far):
            if p.relief == 'raised':
                result = join(result, common(tool, moved(body, along)))
            else:
                result = cut(result, cut(common(tool, body), moved(body, [-a for a in along])))
    else:
        for tool in prisms(p, -p.deep if p.relief == 'raised' else -p.h, p.h if p.relief == 'raised' else far):
            result = join(result, tool) if p.relief == 'raised' else cut(result, tool)
    return result


def refusing(p):
    if p.h != p.h:
        from occt import Refused
        raise Refused('the height is not a number')
    from occt import Refused, extrude
    for face in flat_letters(p.font, p.codes, p.em, p.xs):
        try:
            extrude(face, p.h)
        except Exception as error:
            raise Refused(type(error).__name__) from None


def scad(p):
    # The tool that cuts along the face stands out beyond the body. Were its skin a copy of the body's, OpenSCAD of 2025
    # would leave slivers of it on a round or a slanted face.
    return scad_letters(p['font'], p['codes'], p['em'], p['xs']) + '''
function unit(v) = v / norm(v);
ez = unit(z); ex = unit(x); ey = cross(ez, ex);
module placed() { multmatrix([[ex[0], ey[0], ez[0], origin[0]], [ex[1], ey[1], ez[1], origin[1]],
                              [ex[2], ey[2], ez[2], origin[2]], [0, 0, 0, 1]]) children(); }
module prism(low, high) { placed() translate([0, 0, low]) linear_extrude(high - low) flat(); }
module solid() {
    if (body == "box") rotate([tilt, 0, 0]) translate(at) cube(size);
    if (body == "rod") translate(at) rotate([0, 90, 0]) cylinder(r = size[0], h = size[1]);
    if (body == "ball") translate(at) sphere(r = size[0]);
}
if (ends == "along" && relief == "raised") union() { solid(); intersection() { prism(-far, far); translate(h * ez) solid(); } }
if (ends == "along" && relief == "cut")
    difference() { solid(); difference() { prism(-far, far); translate(-h * ez) solid(); } }
if (ends == "flat" && relief == "raised") union() { solid(); prism(-deep, h); }
if (ends == "flat" && relief == "cut") difference() { solid(); prism(-h, far); }
'''


def volume_on_a_face(p):
    """A letter pushed onto one flat face that is square to the push, or with ends along the skin, adds A h."""
    from occt import surface_of
    area = sum(surface_of(f).Mass() for f in flat_letters(p.font, p.codes, p.em, p.xs))
    if p.body == 'box':
        whole = p.size[0] * p.size[1] * p.size[2]
    else:
        whole = 4 / 3 * 3.141592653589793 * p.size[0] ** 3
    return {'volume': whole + (area if p.relief == 'raised' else -area) * p.h}


def case(name, why, *, formula=True, refused=False, font=SANS, no_scad=None, fn=(48, 96, 192), **given):
    p = dict(font=font, codes=[65], em=10.0, xs=[0.0], h=1.0, relief='raised', ends='along', body='box',
             size=[40.0, 20.0, 5.0], at=[-4.0, -6.0, -5.0], tilt=0.0, origin=[0.0, 0.0, 0.0], z=[0.0, 0.0, 1.0],
             x=[1.0, 0.0, 0.0], far=60.0, deep=1.0)
    p.update(given)
    p['codes'] = [ord(c) for c in p['codes']] if isinstance(p['codes'], str) else p['codes']
    return Case(name, why, p, occt=refusing if refused else lettered,
                scad=None if refused or no_scad else scad(p), no_scad=no_scad, refused=refused, fn=fn, formula=volume_on_a_face if formula and not refused else None)


CASES = [
    case('raised', 'Letters with curves and holes raised from the top of a box.',
         codes='Ab8', xs=[0.0, 7.5, 14.0]),
    case('cut', 'The same kind cut into the top, ending in one plane.',
         codes='Ro', xs=[0.0, 8.0], relief='cut', ends='flat'),
    case('dots_and_holes', 'An i with its dot, a per cent sign of five parts and a B with two holes.',
         codes='i%B', xs=[0.0, 4.0, 15.0], ends='flat', font=DEJAVU, h=0.6),
    case('cut_along', 'Cut letters that end in a copy of the face.',
         codes='Se', xs=[0.0, 8.0], relief='cut', h=1.5, font=DEJAVU),
    case('through', 'Cut letters deeper than the plate: they go right through.',
         codes='Oo', xs=[0.0, 9.0], relief='cut', h=3.0, size=[60.0, 30.0, 1.0], at=[-4.0, -4.0, -1.0], deep=0.5,
         formula=False),
    case('far_away', 'Body and letters far from the origin, where rounding shows.',
         codes='HE', xs=[0.0, 8.0], at=[9996.0, -20006.0, 4995.0], origin=[10000.0, -20000.0, 5000.0]),
    case('tiny_on_huge', 'Letters of 2 mm made of straight sides on a box of half a metre.',
         codes='LIT', xs=[0.0, 1.2, 2.4], em=2.0, h=0.1, size=[500.0, 500.0, 100.0], at=[-250.0, -250.0, -100.0],
         far=300.0),
    case('slanted_face', 'A face that leans by 25 degrees to the push.',
         codes='Ho', xs=[0.0, 8.0], tilt=25.0, at=[-4.0, -8.0, -5.0], origin=[0.0, 0.0, 20.0], formula=False),
    case('slanted_cut', 'The same face, cut to a depth along the push.',
         codes='Ho', xs=[0.0, 8.0], tilt=25.0, at=[-4.0, -8.0, -5.0], origin=[0.0, 0.0, 20.0], relief='cut',
         formula=False),
    case('tilted_frame', 'Letters in a tilted frame end in one tilted plane over a level face.',
         codes='Qd', xs=[0.0, 8.5], z=[0.0, -0.25, 1.0], origin=[0.0, 0.0, 0.5], ends='flat', h=2.0, deep=4.0,
         formula=False),
    case('on_a_ball', 'Letters on a ball that are equally high everywhere.',
         codes='Oe', xs=[-8.0, 1.0], body='ball', size=[15.0], at=[0.0, -3.0, -15.0], fn=(96, 192, 384), h=1.2),
    case('into_a_ball', 'Letters cut into a ball to an equal depth.',
         codes='Oe', xs=[-8.0, 1.0], body='ball', size=[15.0], at=[0.0, -3.0, -15.0], fn=(96, 192, 384), h=1.2, relief='cut'),
    case('on_a_rod', 'Letters that end in one plane above a lying rod.',
         codes='Up', xs=[0.0, 8.0], body='rod', size=[12.0, 40.0], at=[-10.0, 2.0, -12.0], ends='flat', h=1.0,
         deep=8.0, formula=False),
    case('into_a_rod', 'Letters cut into a lying rod to an equal depth.',
         codes='Up', xs=[0.0, 8.0], body='rod', size=[12.0, 40.0], at=[-10.0, 2.0, -12.0], relief='cut', h=0.8,
         formula=False),
    case('zero_height', 'Letters without height are refused.', h=0.0, refused=True),
    case('nan_height', 'A height that is no number is refused.', h=float('nan'), refused=True),
]
