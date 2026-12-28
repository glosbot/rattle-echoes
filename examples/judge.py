# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: MIT

"""Lets OpenCascade look at the STEP files that `make` wrote: `python3 judge.py FOLDER [WORD]...`

For every file it reads the solids, asks whether each of them is valid and whether OpenCascade can fill all its faces with
triangles, and compares volume and area with those that the kernel measured, which stand in FOLDER/list.txt. It writes
FOLDER/judged.txt and ends with 1 when something differs.
"""
import multiprocessing
import os
import re
import sys

try:
    from OCP.BRepCheck import BRepCheck_Analyzer
except ImportError:
    # Any Python will do to start this: the one with the judge is known.
    import subprocess
    PYTHON = os.environ.get('JUDGES_PYTHON') or os.path.expanduser('~/judges/bin/python')
    if not os.path.exists(PYTHON) or os.path.samefile(sys.executable, PYTHON):
        raise SystemExit('OpenCascade is not here (cadquery-ocp); JUDGES_PYTHON names a Python that has it')
    raise SystemExit(subprocess.call([PYTHON, os.path.abspath(__file__), *sys.argv[1:]]))

from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.IFSelect import IFSelect_RetDone
from OCP.STEPControl import STEPControl_Reader
from OCP.TopAbs import TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer

import meshes
import pieces

NEAR = 1e-5         # of the value itself
# OpenCascade measures a round wall slightly wrong when its border is one whole loop around another round wall, although the
# edge in the file lies within 0.0000001 mm of both walls. So a difference is looked at a second time, with every face cut
# into pieces, by the planes for these numbers of parts along each axis. The measure counts as soon as two in a row agree
# with each other up to SAME, whatever the kernel says; without that, a difference up to EDGES is called NEAR.
PARTS = (3, 5, 8, 13)
SAME = 1e-6
EDGES = 1e-4
AT_ONCE = 4         # so many files are judged at the same time
PART = re.compile(r'^OK +(\w+) \| (.+) \| result solid, ([\d.]+) mm3, ([\d.]+) mm2,')


def ours(folder):
    """Volume and area of the visible solids of each example with the values at the start."""
    sums = {}
    with open(os.path.join(folder, 'list.txt'), encoding='utf-8') as lines:
        for line in lines:
            found = PART.match(line)
            if found:
                sums.setdefault(found[1], {})[found[2]] = (float(found[3]), float(found[4]))
    return sums


def solids(path):
    reader = STEPControl_Reader()
    if reader.ReadFile(path) != IFSelect_RetDone:
        raise ValueError('OpenCascade cannot read it')
    reader.TransferRoots()
    explorer = TopExp_Explorer(reader.OneShape(), TopAbs_SOLID)
    while explorer.More():
        yield explorer.Current()
        explorer.Next()


def measured(solid):
    volume, area = GProp_GProps(), GProp_GProps()
    BRepGProp.VolumeProperties_s(solid, volume, 1e-7)
    BRepGProp.SurfaceProperties_s(solid, area, 1e-7)
    return volume.Mass(), area.Mass()


def far(sums, wanted, limit):
    """Is one of the two sums further away than `limit`, of the value itself?"""
    return any(abs(a - b) > limit * max(b, 1.0) for a, b in zip(sums, wanted))


def in_pieces(path):
    """Volume and area of all solids of a file, measured in pieces; `None` when no two in a row of PARTS agree."""
    last = None
    for count in PARTS:
        try:
            now = [sum(values) for values in zip(*(pieces.measured(solid, count) for solid in solids(path)))]
        except ValueError:
            continue        # these planes cannot cut it; the next ones stand elsewhere
        if last and not far(now, last, SAME):
            return now
        last = now
    return None


def judge(path, parts):
    """EQUAL, NEAR or DIFFERS, and a line with the reasons."""
    count, sums, invalid, holes = 0, [0.0, 0.0], 0, []
    for solid in solids(path):
        count += 1
        invalid += not BRepCheck_Analyzer(solid).IsValid()
        sums = [a + b for a, b in zip(sums, measured(solid))]
        holes += meshes.holes(solid)
    wanted = [sum(values) for values in zip(*parts)]
    again = in_pieces(path) if not invalid and far(sums, wanted, NEAR) else None
    if again and not holes and not far(again, wanted, NEAR):
        whole = f'measured in pieces; whole faces gave {sums[0]:.6f} mm3, {sums[1]:.6f} mm2'
        return 'EQUAL', f'{count} solids, {again[0]:.6f} mm3, {again[1]:.6f} mm2 | {whole}'
    wrong = [f'{invalid} of {count} solids are not valid'] if invalid else []
    if holes:
        wrong.append(f'{len(holes)} faces without a whole mesh, the first: {holes[0]}')
    said = 'DIFFERS' if wrong else 'EQUAL'
    for name, value, own in zip(('volume', 'area'), sums, wanted):
        away = abs(value - own) / max(own, 1.0)
        if away > NEAR:
            wrong.append(f'{name} {value:.6f}, the kernel says {own:.6f}')
            said = 'NEAR' if away <= EDGES and said != 'DIFFERS' else 'DIFFERS'
    return said, ' | '.join([f'{count} solids, {sums[0]:.6f} mm3, {sums[1]:.6f} mm2', *wrong])


def one(work):
    """The line about one file, and whether it differs. Runs in a process of its own."""
    path, parts = work
    example = os.path.splitext(os.path.basename(path))[0]
    try:
        said, line = judge(path, parts) if parts else ('NONE', 'it shows no solids, so there is nothing to judge')
    except ValueError as error:
        said, line = 'DIFFERS', f'not judged: {error}'
    return f'{said:7} {example} | {line}', said == 'DIFFERS'


def main(folder, words):
    measures = ours(folder)
    works = []
    for name in sorted(os.listdir(folder)):
        example, kind = os.path.splitext(name)
        if kind == '.step' and (not words or any(word in example for word in words)):
            works.append((os.path.join(folder, name), list(measures.get(example, {}).values())))
    lines, faults = [], 0
    with multiprocessing.Pool(AT_ONCE) as pool:
        for line, differs in pool.imap(one, works):
            faults += differs
            lines.append(line)
            print(line, flush=True)
    with open(os.path.join(folder, 'judged.txt'), 'w', encoding='utf-8', newline='\n') as out:
        out.write('\n'.join(lines) + '\n')
    print(f'{len(lines)} files, {faults} differ')
    return 1 if faults or not lines else 0


if __name__ == '__main__':
    if len(sys.argv) < 2:
        raise SystemExit(__doc__)
    raise SystemExit(main(sys.argv[1], sys.argv[2:]))
