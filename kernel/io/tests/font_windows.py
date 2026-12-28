# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Writes the outlines that Windows draws, for font.rs to compare with. Only on Windows, and only with Python itself.

    python -I io/tests/font_windows.py [FACE ...]      a table in ../out/font/windows.txt (never in git: the fonts' licences)

    python -I io/tests/font_windows.py moved           font/moved.txt for the invented font that font_programs.py makes

A face is a family with `:bold` and `:italic` as they are wanted, and must be installed. Without a name it takes those below. Windows
draws every letter at one pixel for each unit of the font, in black and white, after running the font's programs. The table has

    face BOLD ITALIC FAMILY
    letter NUMBER [M X Y [L X Y] [Q X Y X Y] ...] ...

where M begins a contour, L is a line and Q a parabola with the point that pulls it. Every contour ends where it began.
"""
import ctypes
import ctypes.wintypes as win
import os
import struct
import sys

# At this size programs move points in about half of the letters of Impact, Arial Black and Georgia, in some of Calibri, and in
# few or none of the others.
FACES = ['Impact', 'Arial Black', 'Georgia', 'Calibri', 'Georgia:bold', 'Georgia:italic', 'Calibri:bold', 'Arial', 'Arial:bold',
         'Palatino Linotype', 'Franklin Gothic Medium', 'Times New Roman', 'Verdana', 'Segoe UI', 'Courier New', 'Tahoma']
HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(os.path.dirname(HERE), 'out', 'font', 'windows.txt')
MOVED = os.path.join(HERE, 'font', 'moved')

GGO_NATIVE, GGO_GLYPH_INDEX, FAILED = 2, 0x80, 0xFFFFFFFF
gdi = ctypes.WinDLL('gdi32')


class LogFont(ctypes.Structure):
    _fields_ = [(name, win.LONG) for name in ('height', 'width', 'escapement', 'orientation', 'weight')] + [
        (name, win.BYTE) for name in ('italic', 'underline', 'strike', 'charset', 'out', 'clip', 'quality', 'pitch')] + [
        ('face', win.WCHAR * 32)]


class GlyphMetrics(ctypes.Structure):
    _fields_ = [('width', win.UINT), ('height', win.UINT), ('left', win.LONG), ('top', win.LONG), ('step', ctypes.c_short),
                ('down', ctypes.c_short)]


gdi.CreateCompatibleDC.restype = gdi.CreateFontIndirectW.restype = gdi.SelectObject.restype = ctypes.c_void_p
gdi.CreateCompatibleDC.argtypes = [ctypes.c_void_p]
gdi.SelectObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
gdi.GetTextFaceW.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_wchar_p]
gdi.GetFontData.argtypes = [ctypes.c_void_p, win.DWORD, win.DWORD, ctypes.c_void_p, win.DWORD]
gdi.GetFontData.restype = gdi.GetGlyphOutlineW.restype = win.DWORD
gdi.GetGlyphOutlineW.argtypes = [ctypes.c_void_p, win.UINT, win.UINT, ctypes.c_void_p, win.DWORD, ctypes.c_void_p, ctypes.c_void_p]
AS_IT_IS = struct.pack('<HhHhHhHh', 0, 1, 0, 0, 0, 0, 0, 1)


def table(device, tag, size):
    data = ctypes.create_string_buffer(size)
    assert gdi.GetFontData(device, int.from_bytes(tag, 'little'), 0, data, size) != FAILED, tag
    return data.raw


def contours(device, letter):
    metrics = GlyphMetrics()

    def ask(size, data):
        return gdi.GetGlyphOutlineW(device, letter, GGO_NATIVE | GGO_GLYPH_INDEX, ctypes.byref(metrics), size, data, AS_IT_IS)
    size = ask(0, None)
    assert size != FAILED, letter
    if not size:
        return
    data = ctypes.create_string_buffer(size)
    assert ask(size, data) == size
    data, at = data.raw, 0

    def point(at):
        low, high = struct.unpack_from('<Hh', data, at)
        return high + low / 65536
    while at < size:
        end = at + struct.unpack_from('<I', data, at)[0]
        start = last = point(at + 8), point(at + 12)
        out, at = [('M', start)], at + 16
        while at < end:
            kind, count = struct.unpack_from('<HH', data, at)
            points = [(point(at + 4 + 8 * i), point(at + 8 + 8 * i)) for i in range(count)]
            at += 4 + 8 * count
            if kind == 1:
                out += [('L', p) for p in points]
                continue
            assert kind == 2, kind
            for i, pull in enumerate(points[:-1]):
                after = points[i + 1]
                # Between two points off the curve lies one on it.
                out.append(('Q', pull, after if i == count - 2 else ((pull[0] + after[0]) / 2, (pull[1] + after[1]) / 2)))
        out.append(('L', start))
        kept = []
        for piece in out:           # without lines of no length
            if piece[0] != 'L' or piece[1] != last:
                kept.append(piece)
            last = piece[-1]
        yield kept


def main():
    out, faces = OUT, sys.argv[1:] or FACES
    if faces == ['moved']:
        # Windows knows the font while this program runs, and nobody else sees it.
        assert gdi.AddFontResourceExW(MOVED + '.ttf', 0x10, None) == 1
        out, faces = MOVED + '.txt', ['Invented Programs']
    os.makedirs(os.path.dirname(out), exist_ok=True)
    device = gdi.CreateCompatibleDC(None)
    with open(out, 'w', encoding='utf-8', newline='\n') as to:
        for name in faces:
            family, *style = name.split(':')
            font = LogFont(height=-1000, weight=700 if 'bold' in style else 400, italic='italic' in style, charset=1, face=family)
            gdi.SelectObject(device, gdi.CreateFontIndirectW(ctypes.byref(font)))
            font.height = -struct.unpack('>H', table(device, b'head', 20)[18:])[0]
            gdi.SelectObject(device, gdi.CreateFontIndirectW(ctypes.byref(font)))
            got = ctypes.create_unicode_buffer(64)
            gdi.GetTextFaceW(device, 64, got)
            assert got.value.lower() == family.lower(), f'{family} is not installed: {got.value}'
            print('face', int('bold' in style), int('italic' in style), family, file=to)
            letters = struct.unpack('>H', table(device, b'maxp', 6)[4:])[0]
            for letter in range(letters):
                words = [f'{piece[0]} ' + ' '.join(repr(v) for p in piece[1:] for v in p) for c in contours(device, letter) for piece in c]
                print('letter', letter, *words, file=to)
            print(name, letters, 'letters')


main()
