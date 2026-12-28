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
