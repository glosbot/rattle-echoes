# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes what fontTools reads from fonts, for font.rs to compare with.

    python -I io/tests/font.py                         the invented fonts in font/ and their table (both in git)
    python -I io/tests/font.py installed [FILE ...]    a table of this computer's fonts, in ../out/font (never in git: licences)

The files that are named get all their letters into the table, the others some. It needs the package fontTools. A table has one face
after the other:

    face FILE NUMBER BOLD ITALIC LETTERS FAMILY
    lengths UNITS_PER_EM ASCENT DESCENT LINE_GAP AVERAGE_WIDTH
    character CODE LETTER
    pair LEFT RIGHT VALUE
    letter NUMBER ADVANCE CONTOURS PIECES AREA X0 Y0 X1 Y1 SUM_X SUM_Y

The sums are those of every point that a letter's pieces name, so they also notice a wrong point inside a curve.
"""
import array
import os
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.misc.psCharStrings import T2CharString
from fontTools.pens.areaPen import AreaPen
from fontTools.pens.basePen import decomposeQuadraticSegment
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTCollection, TTFont, newTable
from fontTools.ttLib.tables._g_l_y_f import Glyph, GlyphComponent, GlyphCoordinates
from fontTools.ttLib.tables._k_e_r_n import KernTable_format_0
from fontTools.ttLib.tables.ttProgram import Program

HERE = os.path.dirname(os.path.abspath(__file__))
INVENTED = os.path.join(HERE, 'font')
OUT = os.path.join(os.path.dirname(HERE), 'out', 'font')
# So many letters are compared of a font whose file is not named.
SOME = 150


class Letters:
    """Draws the letters of a font. fontTools' own way passes over two rules for composite letters: parts that are joined at
    a point, and offsets that are scaled. Its function for coordinates knows both."""

    def __init__(self, font):
        self.set, self.glyf, self.widths = font.getGlyphSet(), font['glyf'] if 'glyf' in font else None, font['hmtx']

    def draw(self, name, pen):
        letter = self.glyf[name] if self.glyf else None
        if letter is None or not letter.isComposite():
            return self.set[name].draw(pen)
        flat = Glyph()
        flat.coordinates, flat.endPtsOfContours, flat.flags = letter.getCoordinates(self.glyf)
        flat.numberOfContours = len(flat.endPtsOfContours)
        if flat.numberOfContours:
            flat.draw(pen, self.glyf, self.widths[name][1] - letter.xMin)


def pieces(glyphs, name):
    """(contours, pieces, all points) without lines of no length"""
    pen = DecomposingRecordingPen(glyphs)
    glyphs.draw(name, pen)
    contours, count, points, start, at, some = 0, 0, [], None, None, False

    def add(*to):
        nonlocal at, count, some
        if len(to) > 1 or to[0] != at:
            points.extend(to)
            count, some = count + 1, True
        at = to[-1]
    for step, a in pen.value:
        if step == 'moveTo':
            start = at = a[0]
            some = False
        elif step == 'lineTo':
            add(a[0])
        elif step == 'curveTo':
            assert len(a) == 3
            add(*a)
        elif step == 'qCurveTo':
            if a[-1] is None:       # no point on the curve at all
                a = a[:-1]
                start = at = ((a[-1][0] + a[0][0]) / 2, (a[-1][1] + a[0][1]) / 2)
                a = a + (start,)
            for control, end in decomposeQuadraticSegment(a):
                add(control, end)
        else:
            add(start)
            contours += some
    return contours, count, points


def pairs(font):
    out = {}
    for table in font['kern'].kernTables if 'kern' in font else ():
        if hasattr(table, 'kernTable') and table.coverage & 7 == 1:
            for (left, right), value in table.kernTable.items():
                key = font.getGlyphID(left), font.getGlyphID(right)
                out[key] = out.get(key, 0) + value
    return out


def write_face(to, font, file, number, some=None):
    order, glyphs = font.getGlyphOrder(), Letters(font)
    characters = font.getBestCmap() or {}
    style = font['OS/2'].fsSelection
    print('face', file.replace(' ', '%20'), number, style >> 5 & 1, style & 1, len(order), font['name'].getDebugName(1), file=to)

    def box(name):
        pen = BoundsPen(glyphs, ignoreSinglePoints=True)       # some fonts have contours of one point, which draw nothing
        glyphs.draw(name, pen)
        return pen.bounds or (0, 0, 0, 0)
    hhea = font['hhea']
    print('lengths', font['head'].unitsPerEm, hhea.ascent, -hhea.descent, hhea.lineGap, font['OS/2'].xAvgCharWidth, file=to)
    for code, name in sorted(characters.items()):
        if font.getGlyphID(name):
            print('character', code, font.getGlyphID(name), file=to)
    for (left, right), value in sorted(pairs(font).items()):
        print('pair', left, right, value, file=to)
    step = 1 if some is None else max(1, len(order) // some)
    for i in range(0, len(order), step):
        pen = AreaPen(glyphs)
        glyphs.draw(order[i], pen)
        contours, count, points = pieces(glyphs, order[i])
        numbers = [pen.value, *box(order[i]), sum(p[0] for p in points), sum(p[1] for p in points)]
        print('letter', i, font['hmtx'][order[i]][0], contours, count, *(repr(float(n)) for n in numbers), file=to)


def faces(path):
    return TTCollection(path).fonts if path.lower().endswith('.ttc') else [TTFont(path)]


# ---- The invented fonts. Their shapes are ours: each one is there for a rule of the format. ----

ORDER = ['.notdef', 'space', 'H', 'O', 'A', 'V', 'acute', 'Aacute', 'turned', 'joined', 'nested', 'far', 'dot', 'x']
CHARACTERS = {32: 'space', 72: 'H', 79: 'O', 65: 'A', 86: 'V', 0xB4: 'acute', 0xC1: 'Aacute', 0x1D54F: 'x', 0x2C6F: 'turned',
              0x2229: 'joined', 0x222A: 'nested', 0x2192: 'far', 0x2E: 'dot', 0x78: 'x'}
WIDTHS = {'.notdef': 500, 'space': 280, 'H': 1400, 'O': 1500, 'A': 1300, 'V': 1300, 'acute': 600, 'Aacute': 1300, 'turned': 1300,
          'joined': 2000, 'nested': 1300, 'far': 9000, 'dot': 400, 'x': 400}


def polygon(pen, *points):
    pen.moveTo(points[0])
    for p in points[1:]:
        pen.lineTo(p)
    pen.closePath()


def shapes(pen, name):
    if name == 'H':
        polygon(pen, (150, 0), (150, 1433), (340, 1433), (340, 845), (1060, 845), (1060, 1433), (1250, 1433), (1250, 0), (1060, 0),
                (1060, 676), (340, 676), (340, 0))
    elif name == 'V':
        polygon(pen, (10, 1433), (210, 1433), (650, 200), (1090, 1433), (1290, 1433), (740, 0), (560, 0))
    elif name in ('A', '.notdef'):
        polygon(pen, (10, 0), (560, 1433), (740, 1433), (1290, 0), (1090, 0), (650, 1200), (210, 0))
    elif name == 'acute':
        polygon(pen, (100, 1500), (250, 1800), (480, 1800), (260, 1500))
    elif name == 'far':
        polygon(pen, (-20, -9000), (8000, 1), (8001, 9000), (300, 299))


def true_type(file, bold, long=False):
    build = FontBuilder(2048, isTTF=True)
    build.setupGlyphOrder(ORDER)
    build.setupCharacterMap(CHARACTERS)
    glyphs = {}
    for name in ORDER:
        pen = TTGlyphPen(None)
        shapes(pen, name)
        if name == 'x':             # two contours that overlap, one without an area, and a single point
            polygon(pen, (0, 0), (100, 0), (400, 700), (300, 700))
            polygon(pen, (0, 700), (300, 0), (400, 0), (100, 700))
            polygon(pen, (200, 200), (300, 300))
            polygon(pen, (900, 900))
        if name == 'dot':
            pen.moveTo((100, 100))
            pen.qCurveTo((200, 0), (300, 100))
            pen.qCurveTo((200, 200 + 50 * bold), (100, 100))
            pen.closePath()
        glyphs[name] = pen.glyph()
    # The outer curve has no point on it at all, the inner one begins with a point off it.
    glyphs['O'] = Glyph()
    glyphs['O'].numberOfContours, glyphs['O'].endPtsOfContours = 2, [5, 13]
    glyphs['O'].coordinates = GlyphCoordinates(
        [(750, 1460), (90, 1460), (90, -25), (750, -25), (1410, -25), (1410, 1460),
         (300, 1300), (750, 1300), (1210, 1300), (1210, 717), (1210, 130), (750, 130), (300, 140), (300, 717)])
    glyphs['O'].flags = array.array('B', [0] * 6 + [0, 1] * 4)
    glyphs['O'].program = Program()
    glyphs['O'].program.fromBytecode(b'')

    def composite(*parts):
        glyph = Glyph()
        glyph.numberOfContours, glyph.components = -1, []
        for name, place, matrix, more in parts:
            part = GlyphComponent()
            part.glyphName, part.flags = name, 0x4 | more
            if len(place) == 3:
                part.firstPt, part.secondPt = place[:2]
            else:
                part.x, part.y = place
            if matrix:
                part.transform = matrix
            glyph.components.append(part)
        return glyph
    glyphs['Aacute'] = composite(('A', (0, 0), None, 0x200), ('acute', (351, -40), None, 0))
    glyphs['turned'] = composite(('A', (1300, 1433), [[-1, 0], [0, -1]], 0), ('acute', (90, 100), [[.5, 0], [0, .5]], 0x800))
    # The first point of the second V goes onto the fifth point of the first one.
    glyphs['joined'] = composite(('V', (0, 0), None, 0), ('V', (4, 0, 'points'), [[.75, .25], [-.25, .75]], 0))
    glyphs['nested'] = composite(('Aacute', (-30, 300), [[.5, 0], [0, .25]], 0), ('H', (20, 30), None, 0))
    build.setupGlyf(glyphs)
    table = build.font['glyf']
    metrics = {name: (WIDTHS[name], getattr(table[name], 'xMin', 0)) for name in ORDER}
    metrics['V'] = (WIDTHS['V'], 60)        # stands elsewhere than its points say
    if long:
        build.font['head'].indexToLocFormat = 1
    return finish(build, metrics, file, 'Invented', bold)


def finish(build, metrics, file, family, bold):
    build.setupHorizontalMetrics(metrics)
    build.setupHorizontalHeader(ascent=1850, descent=-430)
    build.font['hhea'].lineGap = 67
    build.setupNameTable({'familyName': family, 'styleName': 'Bold' if bold else 'Regular', 'typographicFamily': family + ' Wide'})
    build.setupOS2(fsSelection=0x20 if bold else 0x40)
    build.setupPost()
    kern = newTable('kern')
    kern.version, kern.kernTables = 0, []
    # The third is for text from top to bottom and doesn't count.
    for coverage, values in ((1, {('A', 'V'): -152, ('V', 'A'): -113, ('H', 'O'): 4}), (1, {('A', 'V'): 2}), (0, {('A', 'V'): 1000})):
        part = KernTable_format_0(False)
        part.coverage, part.tupleIndex, part.kernTable = coverage, None, values
        kern.kernTables.append(part)
    build.font['kern'] = kern
    build.font['head'].created = build.font['head'].modified = 3_900_000_000
    build.font.recalcTimestamp = False
    build.save(os.path.join(INVENTED, file))
    return build.font


def post_script(file):
    build = FontBuilder(1000, isTTF=False)
    build.setupGlyphOrder(ORDER)
    build.setupCharacterMap(CHARACTERS)
    letters = {}
    for name in ORDER:
        pen = T2CharStringPen(WIDTHS[name], None)
        shapes(pen, name)
        letters[name] = pen.getCharString()
    programs = {
        # Hints, a mask without an instruction before it, all four kinds of curves in turn
        'O': [1500 - 500, -20, 20, 'hstemhm', 90, 100, 800, 100, 'hintmask', b'\xe0', 750, -25, 'rmoveto', 330, 330, 330, 400, 'hvcurveto',
              330, -330, 330, -330, -330, -330, -330, -330, -330, 330, -330, 330, 'vhcurveto', 0, 150, 'rmoveto', -250, -250, 250, 260, 250,
              250, 250, 250, 250, 250, -250, -250, -250, -270, -250, -250, 'vhcurveto', 'endchar'],
        'acute': [100, 1500, 'rmoveto', 10, 20, 30, 40, 50, 'vvcurveto', 7, 20, 30, 40, 50, 'hhcurveto', 5, 6, 7, 8, 9, 10, 11, 12,
                  'rcurveline', 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 'rlinecurve', 40, 'hlineto', -30, -20, 'vlineto', 'endchar'],
        # The four instructions for flat double curves
        'Aacute': [100, 200, 'rmoveto', 50, 40, 5, 60, 60, 40, 50, 'hflex', 10, 20, 30, 40, 50, 6, 70, 8, 90, 10, 110, -12, 50, 'flex',
                   10, 300, 20, 5, 30, 40, 50, -5, 60, 'hflex1', -50, 3, -60, 2, -70, 1, -80, -2, -90, 60, -100, 'flex1', 'endchar'],
        'turned': [100, 200, 'rmoveto', 3, 50, 2, 60, 1, 70, -2, 80, 60, 90, 100, 'flex1', 'endchar'],
        # Subroutines: one of the font calls one for all fonts, which ends the letter
        'joined': [400 - 500, 50, 'hmoveto', -107, 'callsubr'],
        'nested': [60.5, 'vmoveto', 100.25, 0.5, 200, -0.75, 'rlineto', -106, 'callgsubr', 'endchar'],
    }
    for name, program in programs.items():
        letters[name] = T2CharString(program=program)
    build.setupCFF('InventedCurves', {'FullName': 'Invented Curves'}, letters, {'nominalWidthX': 500, 'defaultWidthX': 0})
    font = build.font['CFF '].cff
    top = font.topDictIndex[0]
    from fontTools.cffLib import SubrsIndex
    top.Private.Subrs = SubrsIndex()
    top.Private.Subrs.append(T2CharString(program=[300, 400, -200, 'hlineto', -107, 'callgsubr']))
    font.GlobalSubrs.append(T2CharString(program=[-100, -50, 'rlineto', 'endchar']))
    font.GlobalSubrs.append(T2CharString(program=[-100, 50, 'rlineto', 'return']))
    for name in ('joined', 'nested'):
        letters[name].private, letters[name].globalSubrs = top.Private, font.GlobalSubrs
    return finish(build, {name: (WIDTHS[name], 0) for name in ORDER}, file, 'Invented Curves', False)


def invented():
    true_type('lines.ttf', False)
    true_type('bold.ttf', True, long=True)
    post_script('curves.otf')
    both = TTCollection()
    both.fonts = [TTFont(os.path.join(INVENTED, name)) for name in ('curves.otf', 'bold.ttf')]
    both.save(os.path.join(INVENTED, 'both.ttc'))
    with open(os.path.join(INVENTED, 'told.txt'), 'w', encoding='utf-8', newline='\n') as to:
        for file in ('lines.ttf', 'bold.ttf', 'curves.otf', 'both.ttc'):
            for number, font in enumerate(faces(os.path.join(INVENTED, file))):
                write_face(to, font, file, number)


def installed(complete):
    if os.name == 'nt':
        folders = [os.path.join(os.environ['WINDIR'], 'Fonts'), os.path.join(os.environ['LOCALAPPDATA'], 'Microsoft', 'Windows', 'Fonts')]
    else:
        folders = ['/usr/share/fonts', os.path.expanduser('~/.local/share/fonts')]
    # As the test sees them, which runs on Linux: from Windows the way through WSL.
    linux = lambda path: '/mnt/' + path[0].lower() + path[2:].replace('\\', '/') if os.name == 'nt' else path
    files = [os.path.join(place, name) for folder in folders for place, _, names in os.walk(folder) for name in sorted(names)]
    left_out = []
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, 'installed.txt'), 'w', encoding='utf-8', newline='\n') as to:
        for path in files:
            name = os.path.basename(path)
            if not name.lower().endswith(('.ttf', '.otf', '.ttc')):
                continue
            try:
                for number, font in enumerate(faces(path)):
                    if font.getBestCmap():
                        write_face(to, font, linux(path), number, None if name.lower() in complete else SOME)
                    else:
                        left_out.append(f'{name} {number}: no characters of Unicode')
            except Exception as e:
                left_out.append(f'{name}: {e!r}')
    print('left out:', *left_out, sep='\n  ')


if __name__ == '__main__':
    if sys.argv[1:2] == ['installed']:
        installed({name.lower() for name in sys.argv[2:]})
    else:
        os.makedirs(INVENTED, exist_ok=True)
        invented()
