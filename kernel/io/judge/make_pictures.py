# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the pictures in tests/data with Pillow: python -I make_pictures.py FOLDER

One for each way to keep colours that io::png reads. Pillow takes the way "average" for none of their rows, so a fifth one
is put together here: its rows are written in all five ways by turns. tests/png.rs works out the same dots again.
"""
import pathlib
import struct
import sys
import zlib
from PIL import Image

WIDTH, HEIGHT = 31, 40


def dot(x, y):
    """Bands that suit each way to write a row, and some rows of noise."""
    if y >= 32:
        return [(x * x * 48271 + y * 977 + part * 131) % 251 for part in range(4)]
    return [(x * 7) % 256, (y * 9) % 256, (x * 5 + y * 3) % 256, 255 - (x + y) % 9 * 20]


for name, mode, parts in [('grey', 'L', [0]), ('grey_cover', 'LA', [0, 3]), ('colours', 'RGB', [0, 1, 2]), ('colours_cover', 'RGBA', [0, 1, 2, 3])]:
    picture = Image.new(mode, (WIDTH, HEIGHT))
    for y in range(HEIGHT):
        for x in range(WIDTH):
            values = tuple(dot(x, y)[part] for part in parts)
            picture.putpixel((x, y), values if len(values) > 1 else values[0])
    picture.save(pathlib.Path(sys.argv[1]) / f'{name}.png')


def guess(way, left, above, corner):
    paeth = min((left, above, corner), key=lambda near: abs(left + above - corner - near))
    return [0, left, above, (left + above) // 2, paeth][way]


data = b''
for y in range(HEIGHT):
    data += bytes([y % 5])
    for x in range(WIDTH):
        for part in range(3):
            near = [dot(x - a, y - b)[part] if x >= a and y >= b else 0 for a, b in [(1, 0), (0, 1), (1, 1)]]
            data += bytes([(dot(x, y)[part] - guess(y % 5, *near)) % 256])
file = b'\x89PNG\r\n\x1a\n'
for name, content in [(b'IHDR', struct.pack('>IIBBBBB', WIDTH, HEIGHT, 8, 2, 0, 0, 0)), (b'IDAT', zlib.compress(data)), (b'IEND', b'')]:
    file += struct.pack('>I', len(content)) + name + content + struct.pack('>I', zlib.crc32(name + content))
(pathlib.Path(sys.argv[1]) / 'ways.png').write_bytes(file)
assert Image.open(pathlib.Path(sys.argv[1]) / 'ways.png').tobytes() == picture.convert('RGB').tobytes()

# The other kinds, 11 x 10 dots each, made with Pillow 12 or later. tests/png.rs works out the same dots again
folder = pathlib.Path(sys.argv[1])
SIZE = (11, 10)
places = [(x, y) for y in range(SIZE[1]) for x in range(SIZE[0])]

picture = Image.new('1', SIZE)
for x, y in places:
    picture.putpixel((x, y), 1 if (x * y + x) % 3 == 0 else 0)
picture.save(folder / 'bits.png')

# A list of five colours, 4 bits for each dot, the first two partly clear
picture = Image.new('P', SIZE)
picture.putpalette([255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 8, 7, 200, 100, 50])
for x, y in places:
    picture.putpixel((x, y), (x + 2 * y) % 5)
picture.save(folder / 'list.png', bits=4, transparency=bytes([0, 128]))

picture = Image.new('I;16', SIZE)
for x, y in places:
    picture.putpixel((x, y), (x * 6007 + y * 257 * 3) % 65536)
picture.save(folder / 'deep.png')

# Pillow reads interlaced pictures and writes none, so this one is put together here after section 8.2
data = b''
for x0, y0, right, down in [(0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2)]:
    for y in range(y0, SIZE[1], down):
        row = bytes(v for x in range(x0, SIZE[0], right) for v in (x * 23, y * 25, (x + y) * 12))
        data += b'\0' + row if row else b''
file = b'\x89PNG\r\n\x1a\n'
for name, content in [(b'IHDR', struct.pack('>IIBBBBB', *SIZE, 8, 2, 0, 0, 1)), (b'IDAT', zlib.compress(data)), (b'IEND', b'')]:
    file += struct.pack('>I', len(content)) + name + content + struct.pack('>I', zlib.crc32(name + content))
(folder / 'laced.png').write_bytes(file)
assert Image.open(folder / 'laced.png').convert('RGB').tobytes() == bytes(v for x, y in places for v in (x * 23, y * 25, (x + y) * 12))
