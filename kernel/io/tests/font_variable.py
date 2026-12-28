# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes what fontTools and HarfBuzz (uharfbuzz) say about variable fonts, for font_variable.rs to compare with.

    python -I io/tests/font_variable.py            invented variable fonts and their table, in ../out/font_variable
    python -I io/tests/font_variable.py inter      every letter of Inter's variable font at several places
    python -I io/tests/font_variable.py hinted     what FreeType draws of the invented font with programs (freetype-py)

The fonts are never put into git. The table has a font, then places, then letters:

    font FILE
    place TAG=VALUE ...
    measures ASCENT DESCENT LINE_GAP AVERAGE_WIDTH CAPITALS SMALL UNDERLINE_MIDDLE THICKNESS STRIKE_MIDDLE THICKNESS
    letter NUMBER ADVANCE CONTOURS PIECES AREA | the x of all points of its pieces, sorted | their y, sorted
"""
import io
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(os.path.dirname(HERE), 'out', 'font_variable')
INTER = '/usr/share/fonts/truetype/inter-vf/InterVariable.ttf'
# HarfBuzz works in whole numbers for widths: with a font size of 256 units per unit they are fine enough.
FINE = 256

import uharfbuzz as hb
from fontTools.designspaceLib import AxisDescriptor, DesignSpaceDocument, InstanceDescriptor, SourceDescriptor
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.areaPen import AreaPen
from fontTools.pens.basePen import decomposeQuadraticSegment
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont, newTable
from fontTools.ttLib.tables import ttProgram
from fontTools.varLib import build
from fontTools.varLib.instancer import instantiateVariableFont


def pieces(recording):
    """(contours, pieces, all points, area) without lines of no length"""
    contours, count, points, start, at, some = 0, 0, [], None, None, False
    area = AreaPen()

    def add(*to):
        nonlocal at, count, some
        if len(to) > 1 or to[0] != at:
            points.extend(to)
            count, some = count + 1, True
        at = to[-1]
    for step, a in recording.value:
        getattr(area, step)(*a)
        if step == 'moveTo':
            start = at = a[0]
            some = False
        elif step == 'lineTo':
            add(a[0])
        elif step == 'curveTo':
            add(*a)
        elif step == 'qCurveTo':
            for control, end in decomposeQuadraticSegment(a):
                add(control, end)
        else:
            add(start)
            contours += some
    return contours, count, points, area.value


class Shaper:
    def __init__(self, path):
        self.font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))
        upem = self.font.face.upem
        self.font.scale = (upem * FINE, upem * FINE)

    def letter(self, gid):
        pen = RecordingPen()
        self.font.draw_glyph_with_pen(gid, pen)
        small = RecordingPen()
        small.value = [(step, tuple((p[0] / FINE, p[1] / FINE) for p in a)) for step, a in pen.value]
        return self.font.get_glyph_h_advance(gid) / FINE, pieces(small)


def measures(font, default, place):
    at = instantiateVariableFont(font, place, inplace=False) if place is not None else default
    base, os2, post = default['hhea'], at['OS/2'], at['post']
    usual = default['OS/2']
    ascent = base.ascent + os2.sTypoAscender - usual.sTypoAscender
    descent = -base.descent - (os2.sTypoDescender - usual.sTypoDescender)
    gap = base.lineGap + os2.sTypoLineGap - usual.sTypoLineGap
    return [ascent, descent, gap, usual.xAvgCharWidth, getattr(os2, 'sCapHeight', 0), getattr(os2, 'sxHeight', 0),
            post.underlinePosition - post.underlineThickness / 2, post.underlineThickness,
            os2.yStrikeoutPosition - os2.yStrikeoutSize / 2, os2.yStrikeoutSize]


def write_font(to, path, places, gids=None, say_measures=True):
    print('font', path, file=to)
    default = TTFont(path)
    shaper = Shaper(path)
    count = len(default.getGlyphOrder())
    for place in places:
        print('place', *(f'{k}={v}' for k, v in place.items()), file=to)
        shaper.font.set_variations(place)
        if say_measures:
            full = {axis.axisTag: axis.defaultValue for axis in default['fvar'].axes} if 'fvar' in default else None
            if full is not None:
                full.update(place)
            print('measures', *(repr(float(v)) for v in measures(default, default, full)), file=to)
        for gid in gids or range(count):
            advance, (contours, pieces_count, points, area) = shaper.letter(gid)
            print('letter', gid, repr(float(advance)), contours, pieces_count, repr(float(area)), '|',
                  *sorted(float(p[0]) for p in points), '|', *sorted(float(p[1]) for p in points), file=to)


# ---- The invented fonts. ----

NAMES = ['.notdef', 'space', 'A', 'O', 'comp', 'half', 'mine', 'steps', 'empty']
CHARS = {32: 'space', 65: 'A', 79: 'O', 0xC1: 'comp', 0xBD: 'half', 0xC2: 'mine', 0x21B3: 'steps', 0x2000: 'empty'}


def widths(w, n):
    base = {'.notdef': 500, 'space': 250, 'A': 700, 'O': 800, 'comp': 900, 'half': 450, 'mine': 700, 'steps': 1000,
            'empty': 300}
    return {k: v + w // 4 - n // 2 for k, v in base.items()}


def draw_shapes(pen, name, w, n, curves=2):
    """The letters at a place: `w` thickens, `n` narrows. With curves=3 the round ones are cubic."""
    def quad(a, b, c=None):
        pen.qCurveTo(a, b) if c is None else pen.qCurveTo(a, b, c)
    x = lambda v: v - n * v // 1000
    if name == 'A':
        pen.moveTo((x(50), 0))
        pen.lineTo((x(300 - w // 3), 700 + w // 5))
        pen.lineTo((x(400 + w // 3), 700 + w // 5))
        pen.lineTo((x(650), 0))
        pen.lineTo((x(520 - w // 2), 0))
        pen.lineTo((x(350), 420 - w // 7))
        pen.lineTo((x(180 + w // 2), 0))
        pen.closePath()
    elif name == 'O':
        outer = [(x(60), 350), (x(60), 720 + w // 9), (x(400), 720 + w // 9), (x(740 + w // 6), 720), (x(740 + w // 6), 350),
                 (x(740), -20 - w // 11), (x(400), -20 - w // 11), (x(60), -20)]
        inner = [(x(200 + w), 350), (x(200 + w), 90 + w // 3), (x(400), 90 + w // 3), (x(600 - w), 90),
                 (x(600 - w), 350), (x(600), 610 - w // 3), (x(400), 610 - w // 3), (x(200), 610)]
        for ring in (outer, inner):
            if curves == 2:
                pen.moveTo(ring[0])
                pen.qCurveTo(ring[1], ring[3], ring[4])
                pen.qCurveTo(ring[5], ring[7], ring[0])
            else:
                pen.moveTo(ring[0])
                pen.curveTo(ring[1], ring[2], (ring[4][0] - w // 8, ring[3][1]))
                pen.curveTo(ring[5], ring[6], ring[7])
                pen.lineTo((ring[0][0] + 1 + w // 13, ring[0][1]))
            pen.closePath()
    elif name == 'steps':
        # Many points of which only some move: the file keeps those, the others follow them.
        pts = [(100, 0), (100, 100), (100, 200), (200, 200), (200, 300), (300, 300), (300, 400), (400, 400), (400, 0)]
        moved = [(x(px + (w // 4 if px > 250 else 0)), py + (w // 5 if py > 250 else 0)) for px, py in pts]
        pen.moveTo(moved[0])
        for p in moved[1:]:
            pen.lineTo(p)
        pen.closePath()


def program(text):
    p = ttProgram.Program()
    p.fromAssembly(text)
    return p


def master(w, n, cubic, hinted):
    fb = FontBuilder(1000, isTTF=not cubic)
    fb.setupGlyphOrder(NAMES)
    fb.setupCharacterMap(CHARS)
    advance = widths(w, n)
    if cubic:
        strings = {}
        for name in NAMES:
            pen = T2CharStringPen(None, None)
            if name in ('A', 'O', 'steps'):
                draw_shapes(pen, name, w, n, 3)
            elif name in ('comp', 'mine'):
                draw_shapes(pen, 'A', w, n, 3)
            elif name == 'half':
                draw_shapes(pen, 'O', w, n, 3)
            strings[name] = pen.getCharString()
        fb.setupCFF('Invented-Variable', {}, strings, {})
        lsb = {}
        for name, s in strings.items():
            s.decompile()
            bounds = s.calcBounds(None)
            lsb[name] = 0 if bounds is None else int(bounds[0] // 1)
    else:
        glyphs = {}
        for name in NAMES:
            pen = TTGlyphPen({k: None for k in NAMES})
            if name in ('A', 'O', 'steps'):
                draw_shapes(pen, name, w, n)
            elif name == 'comp':
                pen.addComponent('A', (1, 0, 0, 1, 0, 0))
                pen.addComponent('O', (1, 0, 0, 1, 100 + w // 3, 150 - n // 5))
            elif name == 'half':
                pen.addComponent('O', (0.5, 0, 0, 0.5, 30 + w // 10, 10))
            elif name == 'mine':
                pen.addComponent('A', (1, 0, 0, 1, 0, 0))
            glyphs[name] = pen.glyph()
        if 'mine' in glyphs:
            glyphs['mine'].components[0].flags |= 0x0200     # USE_MY_METRICS
            advance['mine'] = advance['A']
        if hinted:
            # The top points of 'A' go to the distance of the list, and the right foot moves by the value of the axes.
            glyphs['A'].program = program(
                'SVTCA[0] PUSHB[] 0 MDAP[0] PUSHB[] 1 0 MIAP[0] '
                'SVTCA[1] PUSHB[] 3 GETVARIATION[] ADD[] PUSHB[] 4 MAX[] '
                'PUSHB[] 1 SWAP[] DIV[] SHPIX[] IUP[0] IUP[1]')
            glyphs['steps'].program = program('SVTCA[0] PUSHB[] 0 MDAP[0] PUSHB[] 7 0 RCVT[] SCFS[] IUP[0] IUP[1]')
        fb.setupGlyf(glyphs)
        lsb = {}
        for name in NAMES:
            g = fb.font['glyf'][name]
            g.recalcBounds(fb.font['glyf'])
            lsb[name] = getattr(g, 'xMin', 0)
    fb.setupHorizontalMetrics({k: (advance[k], lsb[k]) for k in NAMES})
    fb.setupHorizontalHeader(ascent=800 + w // 10, descent=-200 - w // 20, lineGap=0)
    fb.setupOS2(sTypoAscender=800 + w // 10, sTypoDescender=-200 - w // 20, sTypoLineGap=w // 30, usWeightClass=400,
                sCapHeight=700 + w // 5, sxHeight=500 + w // 7, yStrikeoutPosition=300 + w // 10,
                yStrikeoutSize=60 + w // 8, version=4)
    fb.setupPost(underlinePosition=-100 - w // 20, underlineThickness=50 + w // 6)
    fb.setupNameTable({'familyName': 'Invented Variable', 'styleName': 'Regular'})
    if hinted:
        font = fb.font
        cvt = newTable('cvt ')
        import array
        cvt.values = array.array('h', [710 + w // 3, 20 + w // 20])
        font['cvt '] = cvt
        font['fpgm'] = newTable('fpgm')
        font['fpgm'].program = program('PUSHB[] 0 FDEF[] ENDF[]')
        font['prep'] = newTable('prep')
        font['prep'].program = program('PUSHB[] 0 0 RCVT[] WCVTP[]')
        maxp = font['maxp']
        maxp.maxZones, maxp.maxTwilightPoints, maxp.maxStorage, maxp.maxFunctionDefs = 1, 0, 4, 1
        maxp.maxStackElements, maxp.maxSizeOfInstructions = 64, 200
        maxp.tableVersion = 0x00010000
    fb.save(out := io.BytesIO())
    out.seek(0)
    return TTFont(out)


def variable(name, cubic=False, hinted=False):
    doc = DesignSpaceDocument()
    for tag, label, low, usual, high, mapping in (('wght', 'Weight', 100, 400, 900, [(100, 100), (400, 400), (700, 780), (900, 900)]),
                                                  ('wdth', 'Width', 50, 100, 100, None)):
        axis = AxisDescriptor()
        axis.tag, axis.name, axis.minimum, axis.default, axis.maximum = tag, label, low, usual, high
        if mapping:
            axis.map = mapping
        doc.addAxis(axis)
    # (design weight, design width, how thick, how narrow)
    for weight, width, w, n in ((400, 100, 0, 0), (100, 100, -60, 0), (900, 100, 120, 0), (400, 50, 0, 300), (900, 50, 90, 320)):
        source = SourceDescriptor()
        source.font = master(w, n, cubic, hinted)
        source.location = {'Weight': weight, 'Width': width}
        doc.addSource(source)
    for style, weight in (('Regular', 400), ('Bold', 780), ('Black', 900)):
        instance = InstanceDescriptor()
        instance.styleName, instance.familyName = style, 'Invented Variable'
        instance.location = {'Weight': weight, 'Width': 100}
        doc.addInstance(instance)
    font, _, _ = build(doc)
    path = os.path.join(OUT, name)
    font.save(path)
    return path


PLACES = [{}, {'wght': 100}, {'wght': 900}, {'wght': 700}, {'wght': 251.5}, {'wdth': 50}, {'wdth': 73},
          {'wght': 900, 'wdth': 50}, {'wght': 640, 'wdth': 61}, {'wght': 100, 'wdth': 50}]


def built_from_two():
    """A font of PostScript outlines whose 'Aacute' is built from 'A' and 'acute' by the standard encoding."""
    from fontTools.misc.psCharStrings import T2CharString
    order = ['.notdef', 'A', 'acute', 'Aacute']
    programs = {'.notdef': ['endchar'], 'A': [10, 0, 'rmoveto', 100, 200, 50, -200, 'rlineto', 'endchar'],
                'acute': [20, 250, 'rmoveto', 30, 0, 20, 40, 'rlineto', 'endchar'],
                'Aacute': [600, 70, 30, 65, 194, 'endchar']}
    fb = FontBuilder(1000, isTTF=False)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({65: 'A', 0xB4: 'acute', 0xC1: 'Aacute'})
    fb.setupCFF('Invented-Accents', {}, {k: T2CharString(program=v) for k, v in programs.items()}, {})
    fb.setupHorizontalMetrics({k: (600, 0) for k in order})
    fb.setupHorizontalHeader(ascent=800, descent=-200)
    fb.setupOS2()
    fb.setupPost()
    fb.setupNameTable({'familyName': 'Invented Accents', 'styleName': 'Regular'})
    path = os.path.join(OUT, 'accents.otf')
    fb.save(path)
    return path


def invented():
    with open(os.path.join(OUT, 'invented.txt'), 'w') as to:
        for name, cubic in (('lines.ttf', False), ('curves.otf', True)):
            path = variable(name, cubic)
            write_font(to, path, PLACES)
            # The same font without 'HVAR': widths then come from the points at the sides.
            if not cubic:
                font = TTFont(path)
                del font['HVAR']
                without = os.path.join(OUT, 'no_hvar.ttf')
                font.save(without)
                write_font(to, without, PLACES)
        write_font(to, built_from_two(), [{}])
    print('wrote', os.path.join(OUT, 'invented.txt'))


def inter():
    places = [{}, {'wght': 100}, {'wght': 900}, {'wght': 537}, {'opsz': 32}, {'opsz': 32, 'wght': 700}, {'opsz': 21.3, 'wght': 222}]
    with open(os.path.join(OUT, 'inter.txt'), 'w') as to:
        write_font(to, INTER, places, say_measures=False)
    with open(os.path.join(OUT, 'inter_measures.txt'), 'w') as to:
        write_font(to, INTER, places[:4] + places[5:6], gids=[0, 1])
    print('wrote', os.path.join(OUT, 'inter.txt'))


def hinted():
    import freetype
    path = variable('hinted.ttf', hinted=True)
    face = freetype.Face(path)
    face.set_pixel_sizes(0, 1000)
    flags = freetype.FT_LOAD_NO_BITMAP | freetype.FT_LOAD_TARGET_MONO
    tags = [a.tag for a in face.get_variation_info().axes]
    usual = {a.tag: a.default for a in face.get_variation_info().axes}
    with open(os.path.join(OUT, 'hinted.txt'), 'w') as to:
        print('font', path, file=to)
        for place in PLACES:
            print('place', *(f'{k}={v}' for k, v in place.items()), file=to)
            face.set_var_design_coords([float({**usual, **place}[t]) for t in tags])
            for gid in range(face.num_glyphs):
                face.load_glyph(gid, flags)
                outline = face.glyph.outline
                xs = sorted(p[0] / 64 for p in outline.points)
                ys = sorted(p[1] / 64 for p in outline.points)
                print('points', gid, '|', *xs, '|', *ys, file=to)
    print('wrote', os.path.join(OUT, 'hinted.txt'))


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    what = sys.argv[1] if len(sys.argv) > 1 else 'invented'
    {'invented': invented, 'inter': inter, 'hinted': hinted}[what]()
