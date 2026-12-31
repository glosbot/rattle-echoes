# SPDX-FileCopyrightText: The RattleEchoes authors
# SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0

"""Makes `tests/data/meshes/broken_*`: good files of that folder with one fault each. `python make_broken.py`."""
import os
import re

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'tests', 'data', 'meshes')


def change(source, target, how):
    with open(os.path.join(OUT, source), 'rb') as f:
        data = f.read()
    new = how(data)
    assert new != data, target
    with open(os.path.join(OUT, target), 'wb') as f:
        f.write(new)


def last(pattern, new):
    """Puts something else in the place of the last match."""
    def how(data):
        found = list(re.finditer(pattern, data))[-1]
        return data[:found.start()] + new + data[found.end():]
    return how


change('own_plate.stl', 'broken_plate.stl', lambda data: data[:len(data) // 2])
change('plate.off', 'broken_plate.off', last(rb'\d+(?=\s*$)', b'99'))
change('own_plate.ply', 'broken_plate.ply', lambda data: data[:-10])
change('own_wedge.obj', 'broken_wedge.obj', last(rb'\d+(?=\s*$)', b'99'))
change('own_plate.amf', 'broken_plate.amf', lambda data: data[:-20])
change('own_rod.3mf', 'broken_rod.3mf', lambda data: data[:len(data) // 2])
change('own_wedge.glb', 'broken_wedge.glb', lambda data: data[:-40])
