# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes the archive in tests/data with Python's own zipfile, which uses zlib: python -I make_archives.py FOLDER

Text that repeats, bytes that do not, nothing at all, and a name beyond ASCII. tests/zip.rs makes the same contents again.
"""
import pathlib
import shutil
import subprocess
import sys
import tempfile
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

# Python can not write Deflate64, 7-Zip can (23.01: apt-get install p7zip-full): 7z a -tzip -mm=Deflate64. The noise comes
# again 35000 bytes later, farther than deflate reaches, and the zeros between are longer than its longest repeat
far = bytes(noise[:1000]) + bytes(34000) + bytes(noise[:1000])
if shutil.which('7z'):
    with tempfile.TemporaryDirectory() as folder:
        (pathlib.Path(folder) / 'far').write_bytes(far)
        target = (pathlib.Path(sys.argv[1]) / 'deflate64.zip').resolve()
        target.unlink(missing_ok=True)
        subprocess.run(['7z', 'a', '-tzip', '-mm=Deflate64', '-mtc=off', str(target), 'far'], cwd=folder, check=True)
else:
    print('7z is not there: deflate64.zip was not made')


class Stream:
    """A file that can only be written from front to back, so zipfile puts the sizes behind the data (bit 3)."""

    def __init__(self, file):
        self.file = file

    def write(self, data):
        return self.file.write(data)

    def flush(self):
        self.file.flush()


# ZIP64 as Python writes it: "forced" with force_zip64, then, with its limit set below every value: the list, which is
# written last, moves sizes and places of all three files into further entries, and the two records at the end are there
with open(pathlib.Path(sys.argv[1]) / 'zip64.zip', 'wb') as file, zipfile.ZipFile(Stream(file), 'w') as archive:
    def entry(name):
        info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        return info

    archive.writestr(entry('plain'), b'plain')
    with archive.open(entry('forced'), 'w', force_zip64=True) as part:
        part.write(contents['3D/3dmodel.model'])
    zipfile.ZIP64_LIMIT = -1
    archive.writestr(entry('moved'), contents['noise'][:100])
