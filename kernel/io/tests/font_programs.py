# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes font/moved.ttf, an invented font whose letters have programs that move their points. Both files are in git.

    python -I io/tests/font_programs.py         the font; it needs the package fontTools
    python -I io/tests/font_windows.py moved    font/moved.txt: how Windows draws it. font.rs compares with that

Between them the letters use every instruction but INSTCTRL and GETVARIATION, and most of the variants. All letters but the
last three have the same shape. Windows keeps what a letter writes into the list of distances and into the font's own points
for the letters after it, and a reader that starts every letter afresh would then differ: so each letter puts back the
distances that it changes, and places the own points that it uses.
"""
import array
import os

from fontTools.fontBuilder import FontBuilder
from fontTools.ttLib import newTable
from fontTools.ttLib.tables._g_l_y_f import Glyph, GlyphComponent, GlyphCoordinates
from fontTools.ttLib.tables.ttProgram import Program

FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'font', 'moved.ttf')

# Fourteen points in two contours, each with points beside its curve. The points 14 to 17 are the corners of the letter.
OUTER = [(100, 0, 1), (100, 1400, 1), (300, 1437, 0), (500, 1400, 1), (900, 1400, 1), (1000, 1100, 0), (905, 703, 1), (700, 0, 1), (401, -21, 0)]
INNER = [(250, 250, 1), (600, 263, 1), (611, 900, 1), (430, 1000, 0), (250, 900, 1)]
DISTANCES = [0, 100, 250, 1400, -21, 37, 800, 13]

# Function 0 adds 5 to a number. Function 1 doubles it, and calls 0. Function 2 moves point 3 up by the number on the stack
# and leaves it a little larger. Instruction 0xA2 is the font's own: it subtracts the other way round.
FUNCTIONS = '''
PUSH[] 0 FDEF[] PUSH[] 5 ADD[] ENDF[]
PUSH[] 1 FDEF[] DUP[] ADD[] PUSH[] 0 CALL[] ENDF[]
PUSH[] 2 FDEF[] DUP[] PUSH[] 3 SWAP[] SHPIX[] PUSH[] 7 ADD[] ENDF[]
PUSH[] 162 IDEF[] SWAP[] SUB[] ENDF[]
'''
# What it changes holds for every letter: exceptions count from size 2040 on and in quarters of a pixel, distances of the
# list may be 3 pixels off, and the last one gets a new value.
SIZE = '''
PUSH[] 2040 SDB[] PUSH[] 2 SDS[] PUSH[] 192 SCVTCI[] PUSH[] 7 850 WCVTP[] PUSH[] 5 40 WCVTF[] PUSH[] 3 77 WS[]
'''


def show(*numbers):
    """Each part of a program leaves a number: by so many 64ths of a pixel a point of its own moves, in x or in y."""
    out = []
    for i, number in enumerate(numbers):
        out.append(f'SVTCA[{i % 2}] PUSH[] {i // 2} {number} SHPIX[]')
    assert len(numbers) <= 36
    return ' '.join(out)


def rounded(*settings):
    return show(*(f'{setting} PUSH[] {value} ROUND[00]' for setting in settings for value in (75, -75, 32, -31)))


IUP = 'IUP[0] IUP[1]'
# Windows keeps the font's own points from letter to letter: a letter that uses them places them all first
OWN = 'PUSH[] 0 SZPS[] ' + ' '.join(f'SVTCA[{axis}] ' + ' '.join(f'PUSH[] {i} {at[1 - axis]} SCFS[]' for i, at in enumerate(
    [(6400, 1280), (31001, 17000), (-700, 29600), (25000, 33)])) for axis in (0, 1)) + ' PUSH[] 1 SZPS[] SVTCA[0]'
PROGRAMS = {
    # Numbers
    'sums': show('PUSH[] 200 37 ADD[]', 'PUSH[] 200 37 SUB[]', 'PUSH[] 200 37 DIV[]', 'PUSH[] -200 37 DIV[]', 'PUSH[] 201 37 MUL[]',
                 'PUSH[] -201 37 MUL[]', 'PUSH[] -91 ABS[]', 'PUSH[] 91 NEG[]', 'PUSH[] 91 FLOOR[]', 'PUSH[] -91 FLOOR[]',
                 'PUSH[] 91 CEILING[]', 'PUSH[] -91 CEILING[]', 'PUSH[] 91 17 MAX[]', 'PUSH[] 91 17 MIN[]', 'PUSH[] 91 NROUND[01]',
                 'PUSH[] 3 RS[]', 'PUSH[] 7 RCVT[]', 'PUSH[] 5 RCVT[]', 'PUSH[] 4 -51 WS[] PUSH[] 4 RS[]', 'MPPEM[] PUSH[] 2 MUL[]',
                 'PUSH[] 1 91 WCVTP[] PUSH[] 1 RCVT[] PUSH[] 1 100 WCVTF[]', 'MPS[]',
                 'RDTG[] PUSH[] 96 ODD[] PUSH[] 710 MUL[]', 'PUSH[] 96 EVEN[] PUSH[] 710 MUL[]', 'PUSH[] 65 SROUND[] PUSH[] 0 ROUND[00]'),
    'questions': show(*(f'PUSH[] {a} {b} {name}[] PUSH[] {1000 + 100 * i} MUL[]' for i, (name, a, b) in enumerate([
        ('LT', 3, 4), ('LT', 4, 4), ('LTEQ', 4, 4), ('GT', 4, 3), ('GT', 4, 4), ('GTEQ', 4, 4), ('GTEQ', -5, 4), ('EQ', 4, 4),
        ('NEQ', 4, 4), ('AND', 7, 8), ('AND', 7, 0), ('OR', 0, 8), ('OR', 0, 0)])),
        'PUSH[] 0 NOT[] PUSH[] 700 MUL[]', 'PUSH[] 7 NOT[] PUSH[] 700 MUL[]', 'PUSH[] 70 ODD[] PUSH[] 710 MUL[]',
        'PUSH[] 130 ODD[] PUSH[] 710 MUL[]', 'PUSH[] 70 EVEN[] PUSH[] 710 MUL[]', 'PUSH[] 130 EVEN[] PUSH[] 710 MUL[]',
        'PUSH[] 33 GETINFO[] PUSH[] 64 MUL[]'),
    'stack': show('PUSH[] 11 22 33 POP[] SWAP[] SUB[]', 'PUSH[] 50 60 DEPTH[] ADD[] ADD[]', 'PUSH[] 11 22 33 3 CINDEX[] ADD[] ADD[] SUB[]',
                  'PUSH[] 11 22 33 3 MINDEX[] SUB[] SUB[]', 'PUSH[] 11 22 34 ROLL[] SUB[] ADD[]', 'PUSH[] 45 90 INSTR162[]',
                  'PUSH[] 45 0 CALL[]', 'PUSH[] 45 1 CALL[]', 'PUSH[] 1 IF[] PUSH[] 80 ELSE[] PUSH[] 90 EIF[]',
                  'PUSH[] 0 IF[] PUSH[] 80 IF[] PUSH[] 1 EIF[] ELSE[] PUSH[] 90 EIF[]', 'PUSH[] 66 PUSH[] 0 IF[] PUSH[] 80 ADD[] EIF[]',
                  'PUSH[] 66 PUSH[] 3 JMPR[] NEG[] NEG[] ABS[]', 'PUSH[] 66 PUSH[] 2 1 JROT[] NEG[] ABS[]',
                  'PUSH[] 66 PUSH[] 2 1 JROF[] NEG[] ABS[] NEG[]', 'PUSH[] 66 PUSH[] 2 0 JROF[] NEG[] ABS[]')
    + ' SVTCA[0] PUSH[] 30 4 2 LOOPCALL[] POP[] PUSH[] 7 7 7 CLEAR[] PUSH[] 9 AA[] PUSH[] 9 SANGW[] PUSH[] 511 SCANCTRL[] PUSH[] 4 SCANTYPE[]',
    # The same numbers in every state of rounding, positive and negative
    'rounded': rounded('RTHG[]', 'RTG[]', 'RTDG[]', 'RDTG[]', 'RUTG[]', 'ROFF[]'),
    'described': rounded('PUSH[] 72 SROUND[]', 'PUSH[] 38 SROUND[]', 'PUSH[] 191 SROUND[]', 'PUSH[] 65 SROUND[]', 'PUSH[] 72 S45ROUND[]',
                         'PUSH[] 105 S45ROUND[]', 'PUSH[] 128 SROUND[]', 'PUSH[] 80 SROUND[]'),
    # Directions
    'along': f'''PUSH[] 6 7 SPVTL[0] SFVTCA[1] PUSH[] 4 -90 SHPIX[] PUSH[] 4 MDAP[1] PUSH[] 0 130 6 7 SFVTL[0] SHPIX[]
        PUSH[] 6 7 SPVTL[1] SFVTPV[] PUSH[] 1 150 SHPIX[] GPV[] SPVTCA[0] SFVFS[] PUSH[] 3 88 SHPIX[] PUSH[] 11 33 SHPIX[]
        PUSH[] 6 7 SFVTL[1] GFV[] SVTCA[1] SPVFS[] PUSH[] 7 MDAP[1] {IUP}''',
    'pushed_way': f'''PUSH[] 13107 9830 SPVFS[] PUSH[] 5734 -15348 SFVFS[] PUSH[] 0 99 SHPIX[] PUSH[] 3 MDAP[1] RTHG[] PUSH[] 6 MDAP[1]
        PUSH[] 1 MDRP[11100] PUSH[] 9 SRP0[] PUSH[] 10 MDRP[00100] PUSH[] 11 1 MIRP[01100] {IUP}''',
    'dual': f'''SVTCA[0] PUSH[] 6 300 SHPIX[] PUSH[] 7 -200 SHPIX[] PUSH[] 4 6 SDPVTL[0] SFVTCA[1] PUSH[] 7 SRP0[] PUSH[] 4 MDRP[00100]
        PUSH[] 3 6 SDPVTL[1] PUSH[] 3 MDRP[10110] PUSH[] 1 GC[0] PUSH[] 1 GC[1] SUB[] PUSH[] 10 SWAP[] SHPIX[]
        PUSH[] 3 1 MD[0] PUSH[] 3 1 MD[1] SUB[] PUSH[] 11 SWAP[] SHPIX[] {IUP}''',
    # Points
    'crossed': f'''PUSH[] 12 0 6 1 4 ISECT[] PUSH[] 13 9 1 0 1 ISECT[] PUSH[] 2 0 1 7 8 ISECT[] SVTCA[0] PUSH[] 3 6 ALIGNPTS[]
        SVTCA[1] PUSH[] 7 9 ALIGNPTS[] {IUP}''',
    'aligned': f'''SVTCA[0] PUSH[] 1 SRP0[] PUSH[] 3 4 2 SLOOP[] ALIGNRP[] SVTCA[1] PUSH[] 13 SRP0[] PUSH[] 1 ALIGNRP[]
        PUSH[] 1 UTP[] PUSH[] 0 55 SHPIX[] {IUP}''',
    'curves': 'PUSH[] 2 5 12 3 SLOOP[] FLIPPT[] PUSH[] 0 1 FLIPRGOFF[] PUSH[] 8 8 FLIPRGON[]',
    'shifted': f'''SVTCA[0] PUSH[] 0 77 SHPIX[] SVTCA[1] PUSH[] 9 -45 SHPIX[] PUSH[] 0 SRP1[] PUSH[] 9 SRP2[] SVTCA[0]
        PUSH[] 3 4 2 SLOOP[] SHP[1] SVTCA[1] PUSH[] 6 SHP[0] PUSH[] 1 SHC[0] SVTCA[0] PUSH[] 1 SHC[1] PUSH[] 13 MDAP[1] {IUP}''',
    'all_shifted': f'''SVTCA[0] PUSH[] 0 77 SHPIX[] PUSH[] 0 SRP1[] PUSH[] 1 SHZ[1] PUSH[] 1 33 SHPIX[] PUSH[] 1 SRP2[] SVTCA[0] PUSH[] 1 SHZ[0]
        PUSH[] 7 RTHG[] MDAP[1] {IUP}''',
    'between': f'''SVTCA[0] PUSH[] 0 77 SHPIX[] PUSH[] 4 -95 SHPIX[] PUSH[] 0 SRP1[] PUSH[] 4 SRP2[] PUSH[] 6 9 11 13 8 5 SLOOP[] IP[]
        SVTCA[1] PUSH[] 0 -40 SHPIX[] PUSH[] 6 9 2 SLOOP[] IP[] PUSH[] 7 IP[] {IUP}''',
    'untouched': f'''SVTCA[0] PUSH[] 1 200 SHPIX[] PUSH[] 6 -333 SHPIX[] SVTCA[1] PUSH[] 1 111 SHPIX[] PUSH[] 4 222 SHPIX[] PUSH[] 7 5 SHPIX[]
        PUSH[] 10 71 SHPIX[] {IUP}''',
    'apart': f'''SVTCA[1] PUSH[] 0 SRP0[] PUSH[] 7 31555 MSIRP[0] PUSH[] 6 32300 MSIRP[1] PUSH[] 4 700 MSIRP[1] SVTCA[0]
        PUSH[] 1 30001 SCFS[] PUSH[] 3 1 GC[0] SCFS[] PUSH[] 11 9 1 MD[1] SCFS[] {IUP}''',
    # Strokes: with and without a least distance, rounding, and a new reference point
    'strokes': f'''SVTCA[0] RTHG[] PUSH[] 0 MDAP[1] PUSH[] 9 MDRP[01101] PUSH[] 13 MDRP[10110] PUSH[] 3 MDRP[00000] PUSH[] 8 MDRP[01000]
        SVTCA[1] PUSH[] 1 MDAP[0] PUSH[] 700 SMD[] PUSH[] 9 MDRP[11110] PUSH[] 13 MDRP[01100] PUSH[] 6 MDRP[00100] {IUP}''',
    'listed': f'''SVTCA[0] PUSH[] 9 2 MIAP[1] PUSH[] 13 7 RTHG[] MIRP[01101] PUSH[] 1 3 MIAP[0] PUSH[] 3 5 MIRP[11110] PUSH[] 0 3 MIRP[00000]
        SVTCA[1] PUSH[] 1 1 MIAP[1] FLIPOFF[] PUSH[] 4 6 MIRP[01100] FLIPON[] PUSH[] 9 7 MIRP[11100] PUSH[] 10 5 MIRP[01000] {IUP}''',
    'single': f'''SVTCA[0] PUSH[] 800 SSW[] PUSH[] 640 SSWCI[] PUSH[] 9 MDAP[1] PUSH[] 13 MDRP[00100] PUSH[] 10 MDRP[00100]
        PUSH[] 7 810 WCVTF[] PUSH[] 11 7 MIRP[00100] PUSH[] 1 SRP0[] PUSH[] 6 6 MIRP[10000]
        PUSH[] 9 SRP0[] PUSH[] 7 MDRP[00000] PUSH[] 7 850 WCVTP[] {IUP}''',
    # Exceptions for one size: 2048 is 8 more than 2040. The others are for other sizes.
    'exceptions': f'''SVTCA[0] PUSH[] 143 1 128 3 120 4 3 DELTAP1[] PUSH[] 2032 SDB[] PUSH[] 13 6 1 DELTAP2[] PUSH[] 2016 SDB[] PUSH[] 2 7 1 DELTAP3[]
        PUSH[] 2040 SDB[] PUSH[] 4 SDS[] PUSH[] 141 1 129 2 2 DELTAC1[] PUSH[] 2032 SDB[] PUSH[] 13 1 1 DELTAC2[] PUSH[] 2016 SDB[] PUSH[] 2 2 1 DELTAC3[]
        PUSH[] 9 1 MIAP[0] PUSH[] 10 2 MIAP[0] PUSH[] 1 100 WCVTF[] PUSH[] 2 250 WCVTF[] PUSH[] 3 1400 WCVTF[] {IUP}''',
    # The font's own points
    'own_points': f'''{OWN} PUSH[] 0 SZPS[] PUSH[] 0 2 MIAP[1] PUSH[] 1 6 MIAP[0] SVTCA[1] PUSH[] 0 1 MIAP[0] SVTCA[0] PUSH[] 2 7 MIRP[01100]
        PUSH[] 3 200 MSIRP[1] PUSH[] 2 40 SHPIX[] PUSH[] 2 SRP0[] PUSH[] 1 SZP1[] PUSH[] 9 MDRP[01101] PUSH[] 1 SZP2[]
        PUSH[] 0 SRP0[] PUSH[] 7 6 MIRP[00100] PUSH[] 2 SRP1[] PUSH[] 6 SHP[1] PUSH[] 1 SRP1[] PUSH[] 13 SRP2[] PUSH[] 11 IP[]
        PUSH[] 1 SZP0[] PUSH[] 0 SZP1[] PUSH[] 3 1 ALIGNPTS[] PUSH[] 0 SZP2[] PUSH[] 1 GC[0] PUSH[] 1 SZPS[] PUSH[] 10 SWAP[] SCFS[] {IUP}''',
    # Distances from the font's own points to those of the letter, straight and along other directions
    'zones': f'''{OWN} PUSH[] 0 SZP0[] PUSH[] 10 2 4 MD[1] SVTCA[1] PUSH[] 1 SZPS[] SCFS[] SVTCA[0] PUSH[] 0 SZP1[] PUSH[] 11 3 1 MD[0]
        PUSH[] 1 SZPS[] SCFS[] PUSH[] 0 SZP0[] PUSH[] 0 SRP0[] PUSH[] 6 3 MIRP[01100] PUSH[] 1 SRP0[] PUSH[] 12 4 MIRP[00000]
        PUSH[] 3054 16097 SPVFS[] PUSH[] 5865 -15298 SFVFS[] PUSH[] 0 SZP1[] PUSH[] 2 382 MSIRP[1] PUSH[] 3 5 MIAP[0] PUSH[] 1 SZPS[]
        PUSH[] 0 SZP2[] PUSH[] 1 3 GC[0] PUSH[] 4 2 GC[1] PUSH[] 1 SZP2[] SCFS[] SCFS[] {IUP}''',
    # The way of a step stands nearly across the direction of measuring; and measuring where the letter was
    'skew': f'''PUSH[] 1 3 SPVTL[0] PUSH[] 4 6 SFVTL[1] PUSH[] 0 MDAP[1] PUSH[] 4 120 SHPIX[] PUSH[] 6 MDRP[10100] PUSH[] 4 77 SCFS[]
        PUSH[] 16384 0 SPVFS[] PUSH[] 1100 16347 SFVFS[] PUSH[] 7 MDAP[1] PUSH[] 1000 16353 SFVFS[] PUSH[] 1 MDAP[1]
        SFVTPV[] PUSH[] 3 0 SDPVTL[1] PUSH[] 9 -300 SHPIX[] PUSH[] 9 SRP1[] PUSH[] 11 SRP2[] PUSH[] 10 12 13 3 SLOOP[] IP[] {IUP}''',
    'corners': f'SVTCA[1] PUSH[] 14 100 SHPIX[] PUSH[] 15 300 SHPIX[] PUSH[] 0 50 SHPIX[] SVTCA[0] PUSH[] 16 50 SHPIX[] PUSH[] 1 20 SHPIX[] {IUP}',
}
# Letters made of others
COMPOSITE = 'SVTCA[0] PUSH[] 3 77 SHPIX[] PUSH[] 17 MDAP[0] PUSH[] 20 MDRP[01100] IUP[0]'
WIDTH = 1100


def program(text):
    out = Program()
    out.fromAssembly([text])
    return out


def letter(text):
    out = Glyph()
    points = OUTER + INNER
    out.numberOfContours, out.endPtsOfContours = 2, [len(OUTER) - 1, len(points) - 1]
    out.coordinates = GlyphCoordinates([point[:2] for point in points])
    out.flags = array.array('B', [point[2] for point in points])
    out.program = program(text)
    return out


def composite(text, *parts):
    out = Glyph()
    out.numberOfContours, out.components = -1, []
    for name, place, matrix, more in parts:
        part = GlyphComponent()
        part.glyphName, part.flags = name, more
        if len(place) == 3:
            part.firstPt, part.secondPt = place[:2]
        else:
            part.x, part.y = place
        if matrix:
            part.transform = matrix
        out.components.append(part)
    if text:
        out.program = program(text)
    return out


def main():
    order = ['.notdef', *PROGRAMS, 'pair', 'turned', 'hung']
    build = FontBuilder(2048, isTTF=True)
    build.setupGlyphOrder(order)
    build.setupCharacterMap({65 + i: name for i, name in enumerate(order[1:])})
    letters = {name: letter(PROGRAMS.get(name, '')) for name in order[:-3]}
    # 0x4: to the grid, 0x200: the width of this part, 0x800: the offset is scaled too
    letters['pair'] = composite(COMPOSITE, ('strokes', (0, 0), None, 0x204), ('shifted', (700, 100), None, 0x4))
    letters['turned'] = composite('', ('corners', (31, 17), [[.5, 0], [0, .7]], 0x4), ('listed', (31, 17), [[.7, 0], [0, .3]], 0x800),
                                  ('between', (35, 17), [[0, -.7], [.3, 0]], 0x804))
    letters['hung'] = composite(COMPOSITE, ('listed', (0, 0), None, 0x204), ('pair', (4, 0, 'points'), [[-1, 0], [0, 1]], 0))
    build.setupGlyf(letters)
    table = build.font['glyf']
    build.setupHorizontalMetrics({name: (WIDTH, getattr(table[name], 'xMin', 0)) for name in order})
    build.setupHorizontalHeader(ascent=1850, descent=-430)
    build.setupNameTable({'familyName': 'Invented Programs', 'styleName': 'Regular', 'uniqueFontIdentifier': 'Invented Programs 1',
                          'fullName': 'Invented Programs', 'version': 'Version 1.0', 'psName': 'InventedPrograms'})
    build.setupOS2(fsSelection=0x40, usWinAscent=3000, usWinDescent=430)        # Windows takes no font without them
    build.setupPost()
    font = build.font
    for tag, text in (('fpgm', FUNCTIONS), ('prep', SIZE)):
        font[tag] = newTable(tag)
        font[tag].program = program(text)
    font['cvt '] = newTable('cvt ')
    font['cvt '].values = array.array('h', DISTANCES)
    most = font['maxp']
    most.maxZones, most.maxTwilightPoints, most.maxStorage, most.maxFunctionDefs, most.maxInstructionDefs = 2, 8, 8, 8, 1
    most.maxStackElements, most.maxSizeOfInstructions = 200, 2000
    font['head'].created = font['head'].modified = 3_900_000_000
    font.recalcTimestamp = False
    build.save(FILE)
    print(FILE, len(order), 'letters,', os.path.getsize(FILE), 'bytes')


main()
