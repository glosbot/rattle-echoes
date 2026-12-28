# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Texts in frames and beside points. The other files of texts use the helpers here.

OpenCascade reads outlines, widths and heights of the letters itself (StdPrs_BRepFont, at a size where one pixel is one
unit of the font). Where each letter stands is counted twice, in Python beside OpenCascade and in OpenSCAD's own
language, with the rules of the page `sketch/src/letters/README.md`. OpenSCAD gets the outlines and widths that this file
reads from the font by the published description of TrueType; for its own `text()` see `text_order.py`.
"""
import math
import struct

from judge import Case, font as file_of
from occt import extrude, join, polygon
from ops.text_faces import DEJAVU, SANS, UNITS, outline, pieces

SERIF = '/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf'


# ---- What the font files say, read here for OpenSCAD

def tables(font):
    data = open(file_of(font), 'rb').read()
    count = struct.unpack_from('>H', data, 4)[0]
    found = {}
    for i in range(count):
        tag, _, at, size = struct.unpack_from('>4sIII', data, 12 + 16 * i)
        found[tag.decode()] = data[at:at + size]
    return found


def numbers(font):
    """Ascent, descent (above 0), gap and average width."""
    t = tables(font)
    up, down, gap = struct.unpack_from('>hhh', t['hhea'], 4)
    return up, -down, gap, struct.unpack_from('>h', t['OS/2'], 2)[0]


def bands(font):
    """Lower and upper edge of the lines under and through the letters."""
    t = tables(font)
    top, thick = struct.unpack_from('>hh', t['post'], 8)
    size, up = struct.unpack_from('>hh', t['OS/2'], 26)
    return [top - thick, top], [up - size, up]


def glyph(font, code):
    cmap = tables(font)['cmap']
    for k in range(struct.unpack_from('>H', cmap, 2)[0]):
        sub = cmap[struct.unpack_from('>I', cmap, 8 + 8 * k)[0]:]
        if struct.unpack_from('>H', sub)[0] != 4:
            continue
        n = struct.unpack_from('>H', sub, 6)[0] // 2
        part = lambda i, j: struct.unpack_from('>H', sub, 14 + 2 * n * i + (2 if i else 0) + 2 * j)[0]
        for i in range(n):
            if part(1, i) <= code <= part(0, i):
                offset, delta = part(3, i), part(2, i)
                if offset == 0:
                    return (code + delta) % 65536
                at = 16 + 6 * n + 2 * i + offset + 2 * (code - part(1, i))
                return (struct.unpack_from('>H', sub, at)[0] + delta) % 65536
    raise ValueError('no letter for %x' % code)


def width(font, code):
    t = tables(font)
    many = struct.unpack_from('>H', t['hhea'], 34)[0]
    return struct.unpack_from('>H', t['hmtx'], 4 * min(glyph(font, code), many - 1))[0]


def drawn(font, code):
    return outline(font, code) if code not in (32, 160) else []


def scad_font(font, codes):
    """What OpenSCAD gets of the font: `wide(c)`, `shape(c)`, `flat(c)` for each letter, and the heights."""
    text = ['units = %d; up_ = %d; down_ = %d; gap_ = %d; mean_ = %d; under_ = %r; through_ = %r;'
            % ((UNITS,) + numbers(font) + bands(font)),
            'function bend(q, n) = len(q) == 2 ? [q[0]] : [for (i = [0 : n - 1]) let (t = i / n)',
            '    (1 - t) * (1 - t) * q[0] + 2 * t * (1 - t) * q[1] + t * t * q[2]];',
            'function loop(c) = [for (q = c) each bend(q, max(2, floor($fn / 8)))];']
    codes = sorted((set(codes) | {65}) - {0, 9, 10})
    found = {c: [pieces(x) for x in drawn(font, c)] for c in codes}
    text.append('known_ = [%s];' % ', '.join('[%d, %d, %r]' % (c, width(font, c), found[c]) for c in codes))
    text.append('''
function row(c) = [for (k = known_) if (k[0] == c) k][0];
function wide(c) = row(c)[1];
function ends(c, k) = let (v = [for (l = row(c)[2]) for (q = l) for (p = q) p[k]]) len(v) ? [min(v), max(v)] : undef;
module flat(c) { if (len(row(c)[2])) { ls = [for (l = row(c)[2]) loop(l)];
    starts = [for (i = 0, s = 0; i <= len(ls); s = s + (i < len(ls) ? len(ls[i]) : 0), i = i + 1) s];
    polygon([for (l = ls) each l], [for (i = [0 : len(ls) - 1]) [for (k = [0 : len(ls[i]) - 1]) starts[i] + k]]); } }
module at2(o, r, u) { multmatrix([[r[0], u[0], 0, o[0]], [r[1], u[1], 0, o[1]], [0, 0, 1, 0], [0, 0, 0, 1]]) children(); }
// OpenSCAD rounds flat shapes to about 0.00001 mm: so they are drawn a thousand times as large.
module raised_() { scale(0.001) linear_extrude(1000) scale(1000) children(); }
function add(v, n) = n <= 0 ? 0 : v[n - 1] + add(v, n - 1);
''')
    return '\n'.join(text)


# ---- What OpenCascade says of the same

class Type:
    """A font as OpenCascade reads it, with lengths in units."""

    def __init__(self, font, number=0, units=UNITS):
        from OCP.NCollection import NCollection_Utf8String
        from OCP.StdPrs import StdPrs_BRepFont
        self.scale = 4800 / 72              # one unit is one pixel at 4800 dpi
        self.font = StdPrs_BRepFont()
        if not self.font.Init(NCollection_Utf8String(file_of(font)), units / self.scale, number):
            raise ValueError('no font at %s' % font)
        self.font.SetCompositeCurveMode(False)
        self.up, self.down = self.font.Ascender() * self.scale, -self.font.Descender() * self.scale
        self.line = self.font.LineSpacing() * self.scale

    def wide(self, code):
        # What the pen moves. It says so only together with the letter behind, and then kerned: the most is without it.
        return max(self.font.AdvanceX(chr(int(code)), c) for c in 'HNnoi.') * self.scale

    def face(self, code):
        """The letter in units, or None for a space."""
        from OCP.TopExp import TopExp_Explorer
        from OCP.TopAbs import TopAbs_FACE
        shape = self.font.RenderGlyph(chr(int(code)))
        return shape if not shape.IsNull() and TopExp_Explorer(shape, TopAbs_FACE).More() else None

    def ends(self, code, axis):
        from OCP.BRepBndLib import BRepBndLib
        from OCP.Bnd import Bnd_Box
        shape = self.face(code)
        if shape is None:
            return None
        found = Bnd_Box()
        BRepBndLib.AddOptimal_s(shape, found, False, False)
        found.SetGap(0.0)
        v = found.Get()
        return v[axis] * self.scale, v[axis + 3] * self.scale

    def solid(self, code, origin, right, up):
        """A letter raised by 1 mm, where a unit to the right and one upwards become these steps."""
        shape = self.face(code)
        if shape is None:
            return None
        return extrude(affine(shape, origin, [a * self.scale for a in right], [a * self.scale for a in up]), 1.0)


def affine(shape, origin, right, up):
    from OCP.BRepBuilderAPI import BRepBuilderAPI_GTransform, BRepBuilderAPI_Transform
    from OCP.gp import gp_GTrsf, gp_Trsf
    size = math.hypot(*right)
    # Plain turning and scaling keeps the curves as they are; anything else needs the general kind.
    if abs(size - math.hypot(*up)) < 1e-14 * size and abs(right[0] * up[0] + right[1] * up[1]) < 1e-14 * size ** 2:
        # A mirrored letter is turned about a line in its plane, so that its face still looks upwards.
        z = size if right[0] * up[1] - right[1] * up[0] > 0 else -size
        move = gp_Trsf()
        move.SetValues(right[0], up[0], 0, origin[0], right[1], up[1], 0, origin[1], 0, 0, z, 0)
        return BRepBuilderAPI_Transform(shape, move, True).Shape()
    move = gp_GTrsf()
    for row, line in enumerate(((right[0], up[0], 0, origin[0]), (right[1], up[1], 0, origin[1]), (0, 0, 1, 0))):
        for column, value in enumerate(line):
            move.SetValue(row + 1, column + 1, float(value))
    return BRepBuilderAPI_GTransform(shape, move, True).Shape()


# ---- Lines

SIDES = ('left', 'middle', 'right', 'drawn_left', 'drawn_middle', 'drawn_right')
LEVELS = ('baseline', 'last', 'capitals', 'top', 'middle', 'bottom', 'drawn_top', 'drawn_middle', 'drawn_bottom')


def places(p):
    """Every letter with its origin and its steps, counted in Python."""
    t = Type(p.font)
    high = t.ends(65, 1)[1]
    size = p.height / (high if p.size == 'capitals' else UNITS)
    wide = size * p.width
    room = p.spacing / 100 * numbers(p.font)[3]
    pitch = (t.line if p.gap else t.up + t.down) * p.pitch * size
    lean = math.tan(math.radians(p.slant))
    rows = [[c for c in row if c] for row in p.rows]
    found = []
    for n, row in enumerate(rows):
        x, line, low, top = 0.0, [], [], []
        for c in row:
            line.append((c, x))
            side = t.ends(c, 0)
            if side:
                low.append((x + side[0]) * wide)
                top.append((x + side[1]) * wide)
            x += t.wide(c) * p.spread + room
        found.append((line, (x - room) * wide, min(low or [0]), max(top or [0]), -n * pitch))
    last = found[-1][4]
    heights = [(y + v * size) for row, _, _, _, y in found for c, _ in row for v in (t.ends(c, 1) or ())]
    if p.place == 'box':
        middle = [(a + b) / 2 for a, b in zip(p.low, p.high)]
        block = high * size - last
        down = {'top': p.high[1], 'middle': middle[1] + block / 2, 'bottom': p.low[1] + block}[p.down] - high * size
        start = lambda w, a, b: {'left': p.low[0], 'middle': middle[0] - (a + b) / 2, 'right': p.high[0] - w}[p.across]
    else:
        middle = p.at
        down = middle[1] - {
            'baseline': 0, 'last': last, 'capitals': high * size, 'top': t.up * size,
            'middle': (t.up * size + last - t.down * size) / 2, 'bottom': last - t.down * size,
            'drawn_top': max(heights), 'drawn_middle': (max(heights) + min(heights)) / 2, 'drawn_bottom': min(heights),
        }[p.down]
        start = lambda w, a, b: middle[0] + {'left': 0, 'middle': -w / 2, 'right': -w, 'drawn_left': -a,
                                              'drawn_middle': -(a + b) / 2, 'drawn_right': -b}[p.across]
    turn = math.radians(p.angle)
    a, b = -1 if p.mirrored else 1, -1 if p.upside_down else 1
    right, up = (math.cos(turn) * a, math.sin(turn) * a), (-math.sin(turn) * b, math.cos(turn) * b)
    put = lambda x, y: [middle[i] + right[i] * (x - middle[0]) + up[i] * (y - middle[1]) for i in (0, 1)]
    out, strips = [], []
    for row, w, low, top, y in found:
        x0 = start(w, low, top)
        for c, x in row:
            out.append((c, put(x0 + x * wide, y + down), [v * wide for v in right],
                        [u * size + v * wide * lean for u, v in zip(up, right)]))
        for on, (under, over) in ((p.under, bands(p.font)[0]), (p.struck, bands(p.font)[1])):
            if on:
                strips.append([put(x0 + x, y + down + v * size) for x, v in ((0, under), (w, under), (w, over), (0, over))])
    return t, out, strips


def lines(p):
    t, letters, strips = places(p)
    solids = [t.solid(*letter) for letter in letters]
    return join(*[s for s in solids if s is not None], *[extrude(polygon(s), 1.0) for s in strips])


SCAD = '''
high = ends(65, 1)[1];
sy = height / (size == "capitals" ? high : units); sx = sy * width;
room = spacing / 100 * mean_;
pitch_ = (up_ + down_ + (gap ? gap_ : 0)) * pitch * sy;
rows_ = [for (r = rows) [for (c = r) if (c) c]];
function steps(r) = [for (c = r) wide(c) * spread + room];
function long(r) = (add(steps(r), len(r)) - room) * sx;
function starts(r) = [for (i = [0 : len(r) - 1]) add(steps(r), i)];
function ink(r) = let (s = starts(r), v = [for (i = [0 : len(r) - 1]) if (ends(r[i], 0)) (ends(r[i], 0) + [s[i], s[i]]) * sx])
    [min([for (w = v) w[0]]), max([for (w = v) w[1]])];
last = -(len(rows_) - 1) * pitch_;
tall = [for (n = [0 : len(rows_) - 1]) if (len(rows_[n])) for (c = rows_[n]) if (ends(c, 1)) ends(c, 1) * sy - [n * pitch_, n * pitch_]];
top_ = max([for (v = tall) v[1]]); low_ = min([for (v = tall) v[0]]);
mid = place == "box" ? (low + high_) / 2 : at;
block = high * sy - last;
drop = place == "box" ? (down == "top" ? high_[1] : down == "middle" ? mid[1] + block / 2 : low[1] + block) - high * sy
    : mid[1] - (down == "baseline" ? 0 : down == "last" ? last : down == "capitals" ? high * sy : down == "top" ? up_ * sy
        : down == "bottom" ? last - down_ * sy : down == "middle" ? (up_ * sy + last - down_ * sy) / 2
        : down == "drawn_top" ? top_ : down == "drawn_bottom" ? low_ : (top_ + low_) / 2);
function begin(r) = let (w = long(r), k = ink(r)) place == "box"
    ? (across == "left" ? low[0] : across == "right" ? high_[0] - w : mid[0] - (k[0] + k[1]) / 2)
    : mid[0] - (across == "left" ? 0 : across == "right" ? w : across == "middle" ? w / 2 : across == "drawn_left" ? k[0]
        : across == "drawn_right" ? k[1] : (k[0] + k[1]) / 2);
module set() { translate(mid) rotate(angle) scale([mirrored ? -1 : 1, upside_down ? -1 : 1]) translate(-mid) children(); }
raised_() set() for (n = [for (n = [0 : len(rows_) - 1]) if (len(rows_[n])) n]) let (r = rows_[n], s = starts(r), y = drop - n * pitch_) {
    for (i = [0 : len(r) - 1]) at2([begin(r) + s[i] * sx, y], [sx, 0], [sx * tan(slant), sy]) flat(r[i]);
    if (under) translate([begin(r), y + under_[0] * sy]) square([long(r), (under_[1] - under_[0]) * sy]);
    if (struck) translate([begin(r), y + through_[0] * sy]) square([long(r), (through_[1] - through_[0]) * sy]);
}
'''

ALL = dict(font=SANS, height=10.0, size='em', setting='fusion', spacing=0.0, bold=0.0, slant=0.0, width=1.0, under=0, struck=0,
           pitch=1.0, gap=0, spread=1.0, words='refuse', tab=0, place='point', across='left', down='baseline',
           mirrored=0, upside_down=0)


def codes(text):
    return [ord(c) for c in text]


def refusing(reason):
    def no(p):
        from occt import Refused
        raise Refused(reason)
    return no


def case(name, why, text, *, rows=None, refused=None, fn=(48, 96, 192), **given):
    p = dict(ALL, text=codes(text), at=[0.0, 0.0], angle=0.0)
    p['rows'] = [codes(r) or [0] for r in (rows or text.split('\n'))]
    if 'low' in given:
        p['place'] = 'box'
    p.update(given)
    if refused:
        return Case(name, why, p, occt=refusing(refused), refused=True)
    scad = 'high_ = %r;' % p['high'] if 'high' in p else 'low = [0, 0]; high_ = [0, 0];'
    # `high` is the height of the A in the text below, so the corner has another name there.
    own = {k: v for k, v in p.items() if k != 'high'}
    return Case(name, why, dict(own, corner=p['high']) if 'high' in p else own, occt=lambda q: lines(renamed(q)),
                scad=scad_font(p['font'], sum(p['rows'], [])) + scad + SCAD, fn=fn)


def renamed(q):
    if hasattr(q, 'corner'):
        q.high = q.corner
    return q


FRAME = dict(low=[5.0, 5.0], high=[65.0, 45.0], size='capitals', height=6.0)
CASES = [
    case('left_top', 'A frame with two lines that a word break makes, at the left and the top, as Fusion has it.',
         'Hombre said hidden', rows=['Hombre said', 'hidden'], **dict(FRAME, high=[55.0, 45.0]), across='left', down='top'),
    case('middle', 'What is drawn stands in the middle of the frame, not the widths of the letters.',
         'jib\nHim', **FRAME, across='middle', down='middle'),
    case('right_bottom', 'The widths end at the right, the last baseline lies on the lower edge.',
         'pedigree\nsun', **FRAME, across='right', down='bottom'),
    case('turned_mirrored', 'Mirrored about the middle of the frame, then turned about it.',
         'Quick\nbon', **FRAME, across='left', down='middle', angle=35.0, mirrored=1),
    case('upside_down', 'Top and bottom change places.', 'Bamu', **FRAME, across='right', down='top', upside_down=1),
    case('empty_line', 'An empty line counts, and room is added after every letter.',
         'on\n\nhid', **FRAME, across='left', down='top', spacing=20.0),
    case('baseline', 'Beside a point, with the size of the em.', 'Bump', at=[3.0, -2.0]),
    case('top_middle', 'Ascent of the font on the point, and the middle of the widths.',
         'hope\nman', across='middle', down='top', at=[1.0, 1.0]),
    case('middle_right', 'Halfway between ascent and descent; the lines end at the point.',
         'hope\nman\nis', across='right', down='middle', font=DEJAVU, fn=(96, 192, 384)),
    case('bottom_wide', 'The descent of the last line on the point; lines further apart, with the gap of the font.',
         'big\nJim', down='bottom', pitch=1.5, gap=1),
    case('drawn', 'The corner of what is drawn on the point.', 'jog', across='drawn_left', down='drawn_bottom', font=DEJAVU),
    case('drawn_middle', 'The middle of what is drawn on the point, turned.',
         'pun', across='drawn_middle', down='drawn_middle', angle=-20.0, at=[7.0, 2.0]),
    case('drawn_far', 'The other corner of what is drawn, very far away and mirrored.',
         'HEX', across='drawn_right', down='drawn_top', at=[20000.0, -10000.0], mirrored=1),
    case('serifs', 'Letters with many short curves, mirrored.', 'Rub', font=SERIF, mirrored=1, fn=(96, 192, 384)),
    case('capitals', 'The top of the A and the last baseline.', 'Ham\nHim', down='capitals', height=30.0),
    case('last', 'Small letters with wide steps.', 'sum\nmob', down='last', height=2.0, spread=1.5),
    case('tabs', 'A tab leads to the next multiple of four spaces.', 'n\tm\n\tn', rows=['n   m', '    n'], tab=4, spread=1.0,
         font='/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf'),
    case('running_out', 'A word wider than its frame gets a line of its own.', 'hi numbering on',
         rows=['hi', 'numbering', 'on'], **dict(FRAME, high=[25.0, 45.0]), across='left', down='top', words='run_out'),
    case('broken_word', 'The same word broken between two letters.', 'hi number on', rows=['hi', 'numb', 'er on'],
         **dict(FRAME, high=[27.5, 45.0]), across='left', down='top', words='break'),
    case('no_height', 'A text without a height is refused.', 'A', height=0.0, refused='a height of 0'),
    case('no_letter', 'A letter that the font does not have is refused, never replaced.', 'A\u4e2d',
         refused='OpenCascade draws the sign for a missing letter; our kernel may not'),
]
