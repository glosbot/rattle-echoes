# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the archive in tests/data with Python's own zipfile, which uses zlib: python -I make_archives.py FOLDER

Text that repeats, bytes that do not, nothing at all, and a name beyond ASCII. tests/zip.rs makes the same contents again.
"""
import pathlib
import sys
import zipfile

text = ''.join(f'<vertex x="{i * i % 977}" y="{i % 13}" z="0"/>\n' for i in range(3000))
state, noise = 1, bytearray()
for _ in range(5000):
    state = state * 48271 % 2147483647
    noise.append(state & 255)
contents = {'3D/3dmodel.model': text.encode(), 'noise': bytes(noise), 'leer': b'', 'Gehäuse Ω.txt': b'a'}
with zipfile.ZipFile(pathlib.Path(sys.argv[1]) / 'python.zip', 'w') as archive:
    for name, data in contents.items():
        archive.writestr(zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0)), data, zipfile.ZIP_DEFLATED, 9)
